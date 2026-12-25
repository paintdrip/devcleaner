use devcleaner::{cache, scan, validate};
use std::{fs, sync::atomic::AtomicBool};

#[test]
fn collects_only_project_outputs_and_tracks_each_age() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("package.json"), "{}").unwrap();
    for dir in [
        "dist",
        "build",
        ".next",
        "node_modules",
        "src/dist",
        "target",
    ] {
        fs::create_dir_all(root.join(dir)).unwrap();
        fs::write(root.join(dir).join("file"), "abc").unwrap();
    }
    let report = scan(root, &AtomicBool::new(false), |_| {}).unwrap();
    let row = &report.projects[0];
    assert_eq!(row.items.len(), 4);
    assert_eq!(row.bytes(), 12);
    for (path, _) in &row.items {
        assert!(row.modified.contains_key(path));
        validate(root, path).unwrap();
    }
    assert!(validate(root, &root.join("src/dist")).is_err());
    assert!(validate(root, &root.join("target")).is_err());
}

#[test]
fn discovers_custom_venvs_and_rechecks_the_marker() {
    let tmp = tempfile::tempdir().unwrap();
    let env = tmp.path().join("custom");
    fs::create_dir_all(env.join("bin")).unwrap();
    fs::write(env.join("bin/activate"), "test").unwrap();
    fs::write(env.join("pyvenv.cfg"), "home = python").unwrap();
    let report = scan(tmp.path(), &AtomicBool::new(false), |_| {}).unwrap();
    assert_eq!(report.projects[0].kind, "Python venv");
    assert_eq!(report.projects[0].items[0].0, env);
    validate(tmp.path(), &env).unwrap();
    fs::remove_file(env.join("pyvenv.cfg")).unwrap();
    assert!(validate(tmp.path(), &env).is_err());
}

#[test]
fn protects_ancestors_and_descendants_without_matching_sibling_prefixes() {
    let dir = tempfile::tempdir().unwrap();
    let important = dir.path().join("work");
    let list = vec![important.clone()];
    assert!(cache::protected(dir.path(), &list));
    assert!(cache::protected(&important.join("target"), &list));
    assert!(!cache::protected(&dir.path().join("work2"), &list));
}

#[test]
fn maven_does_not_offer_local_or_mixed_artifacts() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let marker = root.join("_remote.repositories");
    fs::write(root.join("lib.jar"), "data").unwrap();
    fs::write(&marker, "lib.jar>=\n").unwrap();
    assert!(!cache::maven_download(root));
    fs::write(marker, "# remote\nlib.jar>central=\n").unwrap();
    assert!(cache::maven_download(root));
    fs::write(root.join("custom.jar"), "local").unwrap();
    assert!(!cache::maven_download(root));
}

#[test]
fn seven_package_managers_have_scoped_cache_locations() {
    let paths = cache::locations();
    for tool in ["npm", "Yarn", "pnpm", "pip", "Cargo", "Gradle", "Maven"] {
        assert!(paths
            .iter()
            .any(|(name, path)| *name == tool && path.is_absolute() && path.parent().is_some()));
    }
}

#[test]
fn protects_nested_repositories_inside_output() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("package.json"), "{}").unwrap();
    fs::create_dir_all(dir.path().join("build/work/.git")).unwrap();
    let report = scan(dir.path(), &AtomicBool::new(false), |_| {}).unwrap();
    assert_eq!(report.projects[0].items.len(), 1);
    assert!(report.blocked.contains_key(&dir.path().join("build")));
    assert_eq!(report.excluded, 1);
}

#[test]
fn maven_provenance_never_reads_an_excluded_marker_or_version_child() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let marker = root.join("_remote.repositories");
    let jar = root.join("lib.jar");
    fs::write(&jar, "data").unwrap();
    fs::write(&marker, "lib.jar>central=\n").unwrap();
    assert!(cache::maven_download_scoped(root, &[]));
    assert!(!cache::maven_download_scoped(root, &[marker]));
    assert!(!cache::maven_download_scoped(root, &[jar]));
}
