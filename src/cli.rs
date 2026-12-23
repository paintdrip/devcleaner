use devcleaner::{scan, size};
use std::{env, path::PathBuf, process::ExitCode, sync::atomic::AtomicBool};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let command = args.next().unwrap_or_default();
    let root = PathBuf::from(args.next().unwrap_or_else(|| ".".into()));
    if command != "scan" || args.next().is_some() {
        eprintln!("Usage: devcleaner-cli scan [directory]");
        return if command == "--help" {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(2)
        };
    }
    let report = match scan(&root, &AtomicBool::new(false), |_| {}) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{}: {e}", root.display());
            return ExitCode::FAILURE;
        }
    };
    for p in &report.projects {
        let age = p
            .days()
            .map_or_else(|| "unknown".into(), |d| format!("{d}d"));
        println!("{}  {age}  {}", size(p.bytes()), p.path.display());
        for (path, bytes) in &p.items {
            println!("    {}  {}", size(*bytes), path.display());
        }
    }
    println!(
        "{} projects | {} logical size | {} skipped links | {} errors",
        report.projects.len(),
        size(report.projects.iter().map(|p| p.bytes()).sum()),
        report.links,
        report.errors
    );
    ExitCode::SUCCESS
}
