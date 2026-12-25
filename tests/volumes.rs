use devcleaner::volumes::measure;
use std::fs;

#[test]
fn paths_on_same_volume_are_counted_once() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("project-a");
    let b = dir.path().join("project-b");
    fs::create_dir(&a).unwrap();
    fs::create_dir(&b).unwrap();
    let rows = measure([a.clone(), b, a]);
    assert_eq!(rows.len(), 1);
    assert!(rows[0].total.unwrap() > 0);
    assert!(rows[0].available.unwrap() <= rows[0].total.unwrap());
}

#[test]
fn missing_paths_report_unknown_not_zero() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing");
    let rows = measure([missing.clone(), missing]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].available, None);
    assert_eq!(rows[0].total, None);
}

#[cfg(unix)]
#[test]
fn linked_ancestor_is_not_measured() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real");
    let linked = dir.path().join("alias");
    fs::create_dir_all(real.join("project")).unwrap();
    std::os::unix::fs::symlink(&real, &linked).unwrap();
    let rows = measure([linked.join("project")]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].available, None);
    assert_eq!(rows[0].total, None);
}

#[cfg(target_os = "linux")]
#[test]
fn distinct_devices_are_not_combined() {
    use std::os::unix::fs::MetadataExt;
    let Ok(a) = tempfile::tempdir() else { return };
    let Ok(b) = tempfile::tempdir_in("/dev/shm") else {
        return;
    };
    if fs::metadata(a.path()).unwrap().dev() != fs::metadata(b.path()).unwrap().dev() {
        let rows = measure([a.path().to_owned(), b.path().to_owned()]);
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|row| row.available.is_some()));
    }
}
