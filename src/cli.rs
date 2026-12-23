use devcleaner::{scan, size};
use std::{env, path::PathBuf, process::ExitCode, sync::atomic::AtomicBool};
fn run() -> Result<(), String> {
    let mut args = env::args_os().skip(1);
    if args.next().is_none_or(|v| v != "scan") {
        return Err("Expected scan".into());
    }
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
                items.push(serde_json::json!({"project":p.path.to_string_lossy(),"path":path.to_string_lossy(),"bytes":bytes,"age_days":days}));
            } else {
                println!(
                    "{}  {}  {}",
                    size(*bytes),
                    days.map_or("unknown".to_owned(), |d| format!("{d}d")),
                    path.display()
                );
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
fn main() -> ExitCode {
    if env::args_os().nth(1).is_some_and(|s| s == "--help") {
        println!("devcleaner-cli scan [directory] [--json] [--min-size bytes] [--older-than days]");
        return ExitCode::SUCCESS;
    }
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
