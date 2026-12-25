use devcleaner::{
    scan, size,
    snapshots::{compare_versions, StoredSnapshot},
};
use std::{env, path::PathBuf, process::ExitCode, sync::atomic::AtomicBool};
fn scan_command(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<(), String> {
    let (mut root, mut json, mut min, mut age) = (None, false, 0u64, 0u64);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--json") => json = true,
            Some("--min-size" | "--older-than") => {
                let n = args
                    .next()
                    .and_then(|v| v.to_str()?.parse::<u64>().ok())
                    .ok_or("Expected a non-negative integer")?;
                if arg == "--min-size" {
                    min = n
                } else {
                    age = n
                }
            }
            _ if root.is_none() && !arg.to_string_lossy().starts_with('-') => {
                root = Some(PathBuf::from(arg))
            }
            _ => return Err("Invalid option".into()),
        }
    }
    let r = scan(
        &root.unwrap_or_else(|| ".".into()),
        &AtomicBool::new(false),
        |_| {},
    )
    .map_err(|e| e.to_string())?;
    let mut items = Vec::new();
    let mut total = 0;
    for p in &r.projects {
        if !json && min == 0 && age == 0 {
            println!("{}  {}", size(p.bytes()), p.path.display());
        }
        for (path, bytes) in &p.items {
            let days = p
                .modified
                .get(path)
                .map(|t| t.elapsed().unwrap_or_default().as_secs() / 86400);
            if *bytes < min || age > 0 && days.is_none_or(|d| d < age) {
                continue;
            }
            total += *bytes;
            if json {
                items.push(serde_json::json!({"project":p.path.to_string_lossy(),"path":path.to_string_lossy(),"bytes":bytes,"age_days":days,"blocked_reason":r.blocked.get(path)}));
            } else {
                println!(
                    "{}  {}  {}",
                    size(*bytes),
                    days.map_or("unknown".to_owned(), |d| format!("{d}d")),
                    path.display()
                );
                if let Some(reason) = r.blocked.get(path) {
                    println!("  Read-only: {reason}");
                }
            }
        }
    }
    if json {
        println!(
            "{}",
            serde_json::json!({"items":items,"logical_bytes":total,"visited":r.visited,"errors":r.errors,"excluded":r.excluded,"links":r.links})
        )
    } else {
        println!(
            "{} logical size | {} skipped links | {} errors",
            size(total),
            r.links,
            r.errors
        )
    }
    Ok(())
}

fn snapshot_command(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<u8, String> {
    let (mut root, mut scope, mut output) = (None, None, None);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--scope") if scope.is_none() => {
                scope = Some(
                    args.next()
                        .ok_or("Missing scope")?
                        .into_string()
                        .map_err(|_| "Invalid scope")?,
                )
            }
            Some("--output") if output.is_none() => {
                output = Some(PathBuf::from(args.next().ok_or("Missing output path")?))
            }
            _ if root.is_none() && !arg.to_string_lossy().starts_with('-') => {
                root = Some(PathBuf::from(arg))
            }
            _ => return Err("Invalid option".into()),
        }
    }
    let root = root.unwrap_or_else(|| ".".into());
    // Preserve the scanner's own link protection; never resolve a symlink root before scanning.
    let root = std::path::absolute(root).map_err(|e| e.to_string())?;
    let report = scan(&root, &AtomicBool::new(false), |_| {}).map_err(|e| e.to_string())?;
    let key = match scope {
        Some(s) if !s.is_empty() => blake3::hash(s.as_bytes()),
        Some(_) => return Err("Empty scope".into()),
        None => blake3::hash(root.as_os_str().as_encoded_bytes()),
    };
    let snapshot =
        StoredSnapshot::capture(&key.to_hex(), &[root], &report).map_err(|e| e.to_string())?;
    let contents = serde_json::to_string_pretty(&snapshot.to_json()).map_err(|e| e.to_string())?;
    if let Some(path) = output {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        writeln!(file, "{contents}").map_err(|e| e.to_string())?;
    } else {
        println!("{contents}");
    }
    Ok(0)
}
fn diff_command(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<u8, String> {
    let old = args.next().ok_or("Missing before snapshot")?;
    let new = args.next().ok_or("Missing after snapshot")?;
    let threshold = match args.next() {
        None => None,
        Some(a) if a == "--max-growth" => Some(
            args.next()
                .and_then(|v| v.to_str()?.parse::<u64>().ok())
                .ok_or("Expected non-negative growth threshold in bytes")?,
        ),
        _ => return Err("Invalid option".into()),
    };
    if args.next().is_some() {
        return Err("Invalid option".into());
    }
    let read = |file| -> Result<StoredSnapshot, String> {
        let data = std::fs::read(file).map_err(|e| e.to_string())?;
        let value = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
        StoredSnapshot::from_json(&value).map_err(|e| e.to_string())
    };
    let (a, b) = (read(old)?, read(new)?);
    let changes = compare_versions(&a, &b).map_err(|e| e.to_string())?;
    let complete = a.complete && b.complete;
    let growth = changes
        .iter()
        .map(|c| c.growth_bytes())
        .try_fold(0u64, u64::checked_add)
        .ok_or("Growth overflow")?;
    println!(
        "{}",
        serde_json::json!({"complete":complete,"growth_bytes":if complete {Some(growth)}else{None},"changes":changes.iter().map(|c|c.to_json()).collect::<Vec<_>>()})
    );
    Ok(match threshold {
        Some(_) if !complete => 1,
        Some(t) if growth > t => 2,
        _ => 0,
    })
}
fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let result = match args.next().as_deref().and_then(|s| s.to_str()) {
        Some("scan") => scan_command(args).map(|_| 0),
        Some("snapshot") => snapshot_command(args),
        Some("diff") => diff_command(args),
        Some("--help") => {
            println!("devcleaner-cli scan [directory] [--json] [--min-size bytes] [--older-than days]\ndevcleaner-cli snapshot [directory] [--scope ID] [--output new.json]\ndevcleaner-cli diff before.json after.json [--max-growth bytes]");
            Ok(0)
        }
        _ => Err("Expected scan, snapshot or diff".into()),
    };
    match result {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
