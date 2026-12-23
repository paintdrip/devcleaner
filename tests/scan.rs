use devcleaner::scan;
use std::{fs, io, path::Path, sync::atomic::AtomicBool};

const ROOT: &str = "tests/fixtures";
const RUN: AtomicBool = AtomicBool::new(false);

#[test]
fn separates_projects_and_counts_nested_dependencies_once() {
    let report = scan(Path::new(ROOT), &RUN, |_| {}).unwrap();
    assert_eq!(report.projects.len(), 2);
    assert_eq!(report.errors, 0);
    let js = report
        .projects
        .iter()
        .find(|p| p.path.ends_with("web"))
        .unwrap();
    assert_eq!(js.items.len(), 1);
    let bytes = |s| fs::metadata(js.path.join(s)).unwrap().len();
    assert_eq!(
        js.bytes(),
        bytes("node_modules/pkg/package.json") + bytes("node_modules/pkg/node_modules/data")
    );
    assert_eq!(
        js.latest,
        fs::metadata(js.path.join("package.json"))
            .unwrap()
            .modified()
            .ok()
    );
    assert!(report
        .projects
        .iter()
        .any(|p| p.items.iter().any(|(path, _)| path.ends_with("target"))));
}

#[test]
fn cancels_and_rejects_files() {
    assert_eq!(
        scan(Path::new(ROOT), &AtomicBool::new(true), |_| {})
            .err()
            .unwrap()
            .kind(),
        io::ErrorKind::Interrupted
    );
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

#[test]
fn cleanup_requires_a_live_matching_project() {
    use devcleaner::validate;
    let dir = std::env::temp_dir().join(format!("devcleaner-guard-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let manifest = dir.join("Cargo.toml");
    let target = dir.join("target");
    let nested = dir.join("src/target");
    fs::create_dir(&target).unwrap();
    fs::create_dir_all(&nested).unwrap();
    fs::write(&manifest, "").unwrap();
    let report = scan(&dir, &RUN, |_| {}).unwrap();
    assert_eq!(report.projects[0].items, vec![(target.clone(), 0)]);
    assert!(validate(&dir, &target).is_ok());
    assert!(validate(&dir, &nested).is_err());
    assert!(validate(&dir, &dir).is_err());
    assert!(validate(&dir, &dir.join("src/../target")).is_err());
    assert!(validate(&nested, &target).is_err());
    fs::create_dir(target.join(".git")).unwrap();
    assert!(validate(&dir, &target).is_err());
    fs::remove_dir(target.join(".git")).unwrap();
    fs::remove_file(manifest).unwrap();
    assert!(validate(&dir, &target).is_err());
    fs::remove_dir(nested).unwrap();
    fs::remove_dir(dir.join("src")).unwrap();
    fs::remove_dir(target).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn rejects_a_replaced_parent_even_if_manifest_matches() {
    let dir = std::env::temp_dir().join(format!("devcleaner-link-{}", std::process::id()));
    let real = Path::new(ROOT).join("web").canonicalize().unwrap();
    std::os::unix::fs::symlink(&real, &dir).unwrap();
    assert!(devcleaner::validate(&dir, &dir.join("node_modules")).is_err());
    fs::remove_file(dir).unwrap();
}
