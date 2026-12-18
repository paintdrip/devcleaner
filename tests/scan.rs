use devcleaner::scan;
use std::{fs, io, path::Path, sync::atomic::AtomicBool};

const ROOT: &str = "tests/fixtures";
const RUN: AtomicBool = AtomicBool::new(false);

#[test]
fn separates_projects_and_counts_nested_dependencies_once() {
    let report = scan(Path::new(ROOT), &RUN, |_| {}).unwrap();
    assert_eq!(report.projects.len(), 2);
    assert_eq!(report.errors, 0);
    let js = report.projects.iter().find(|p| p.path.ends_with("web")).unwrap();
    assert_eq!(js.items.len(), 1);
    let bytes = |s| fs::metadata(js.path.join(s)).unwrap().len();
    assert_eq!(js.bytes(), bytes("node_modules/pkg/package.json") + bytes("node_modules/pkg/node_modules/data"));
    assert_eq!(js.latest, fs::metadata(js.path.join("package.json")).unwrap().modified().ok());
    assert!(report.projects.iter().any(|p| p.items.iter().any(|(path, _)| path.ends_with("target"))));
}

#[test]
fn cancels_and_rejects_files() {
    assert_eq!(scan(Path::new(ROOT), &AtomicBool::new(true), |_| {}).err().unwrap().kind(),
        io::ErrorKind::Interrupted);
    assert!(scan(Path::new("Cargo.toml"), &RUN, |_| {}).is_err());
}

#[cfg(unix)]
#[test]
fn skips_cycles() {
    let dir = std::env::temp_dir().join(format!("devcleaner-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let link = dir.join("loop");
    std::os::unix::fs::symlink(&dir, &link).unwrap();
    assert_eq!(scan(&dir, &RUN, |_| {}).unwrap().links, 1);
    fs::remove_file(link).unwrap();
    fs::remove_dir(dir).unwrap();
}
