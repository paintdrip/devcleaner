use devcleaner::safety::*;
use std::fs;
#[test]
fn changed_and_unavailable_stay_put() {
    let root = tempfile::tempdir().unwrap();
    let p = root.path().join("dist");
    fs::create_dir(&p).unwrap();
    let before = inspect(&p).unwrap();
    fs::write(p.join("mine.txt"), "important").unwrap();
    assert!(checked_move(&p, &before, |_| panic!("unexpected move")).is_err());
    let after = inspect(&p).unwrap();
    assert!(checked_move(&p, &after, |_| Err(std::io::Error::other("no trash"))).is_err());
    assert!(p.join("mine.txt").exists());
}
#[test]
fn bounded_log() {
    let mut s = String::new();
    for n in 0..501 {
        s = append_log(&s, &n.to_string());
    }
    assert_eq!(s.lines().count(), 500);
    assert_eq!(s.lines().next(), Some("1"));
}

#[test]
fn misleading_bytecode_never_recommended() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("__pycache__");
    fs::create_dir(&p).unwrap();
    fs::write(p.join("notes.pyc"), b"manual").unwrap();
    assert_ne!(risk(&p, "", Some(&inspect(&p).unwrap())).0, 0);
}
#[test]
fn mixed_batch_is_independent() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["one", "two"] {
        let p = dir.path().join(name);
        fs::create_dir(&p).unwrap();
        let before = inspect(&p).unwrap();
        if name == "one" {
            fs::write(p.join("new"), "local").unwrap();
        }
        let result = checked_move(&p, &before, |q| {
            fs::rename(q, dir.path().join("test-trash"))
        });
        assert_eq!(result.is_ok(), name == "two");
        assert_eq!(p.exists(), name == "one");
    }
}

#[test]
fn metadata_scan_requires_fresh_review_and_never_hashes_files() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path();
    let target = p.join("target");
    fs::create_dir(&target).unwrap();
    fs::write(p.join("Cargo.toml"), "").unwrap();
    fs::write(target.join("data"), "old").unwrap();
    let report = devcleaner::scan(p, &std::sync::atomic::AtomicBool::new(false), |_| {}).unwrap();
    assert!(report.stamps.is_empty());
    let meta = &report.metadata[&target];
    assert!(devcleaner::prepare(p, &target, meta).is_ok());
    fs::write(target.join("data"), "new length").unwrap();
    assert!(devcleaner::prepare(p, &target, meta).is_err());
}

#[cfg(unix)]
#[test]
fn pnpm_symlink_tree_remains_visible_without_following_links() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path();
    let dep = p.join("node_modules");
    fs::create_dir(&dep).unwrap();
    fs::write(p.join("package.json"), "{}").unwrap();
    fs::write(dep.join("private"), "abc").unwrap();
    fs::write(p.join("outside"), "outside123").unwrap();
    std::os::unix::fs::symlink(p.join("outside"), dep.join("link")).unwrap();
    let r = devcleaner::scan(p, &std::sync::atomic::AtomicBool::new(false), |_| {}).unwrap();
    assert_eq!(r.projects[0].items, vec![(dep.clone(), 3)]);
    assert!(r.blocked.contains_key(&dep));
    assert!(!r.metadata.contains_key(&dep));
}

#[test]
fn tracked_artifacts_are_protected() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path();
    let run = |args: &[&str]| {
        assert!(std::process::Command::new("git")
            .arg("-C")
            .arg(p)
            .args(args)
            .status()
            .unwrap()
            .success())
    };
    run(&["init", "-q"]);
    fs::write(p.join("package.json"), "{}").unwrap();
    let dist = p.join("dist");
    fs::create_dir(&dist).unwrap();
    fs::write(dist.join("index.html"), "tracked").unwrap();
    run(&["add", "--", "dist/index.html"]);
    fs::write(dist.join("index.html"), "edited before scan").unwrap();
    let r = devcleaner::scan(p, &std::sync::atomic::AtomicBool::new(false), |_| {}).unwrap();
    assert!(r.blocked.contains_key(&dist));
    assert!(devcleaner::validate(p, &dist).is_err());
}

#[test]
fn git_index_change_after_review_blocks_transfer() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path();
    let git = |args: &[&str]| {
        assert!(std::process::Command::new("git")
            .arg("-C")
            .arg(p)
            .args(args)
            .status()
            .unwrap()
            .success())
    };
    git(&["init", "-q"]);
    fs::write(p.join("package.json"), "{}").unwrap();
    let dist = p.join("dist");
    fs::create_dir(&dist).unwrap();
    fs::write(dist.join("index.html"), "important").unwrap();
    let r = devcleaner::scan(p, &std::sync::atomic::AtomicBool::new(false), |_| {}).unwrap();
    let stamp = devcleaner::prepare(p, &dist, &r.metadata[&dist]).unwrap();
    git(&["add", "--", "dist/index.html"]);
    assert!(checked_move(&dist, &stamp, |path| {
        devcleaner::validate(p, path)?;
        panic!("transfer should be blocked")
    })
    .is_err());
    assert!(dist.join("index.html").exists());
}

#[test]
fn exclusion_inside_output_blocks_and_does_not_count_private_bytes() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path();
    let dist = p.join("dist");
    let private = dist.join("private");
    fs::create_dir_all(&private).unwrap();
    fs::write(p.join("package.json"), "{}").unwrap();
    fs::write(dist.join("ok"), "123").unwrap();
    fs::write(private.join("secret"), "123456789").unwrap();
    let r = devcleaner::workspace(
        vec![p.to_owned()],
        false,
        false,
        &[private.clone()],
        &std::sync::atomic::AtomicBool::new(false),
        |_| {},
        |dir| assert!(!dir.starts_with(&private)),
        |_, _| {},
    )
    .unwrap();
    assert_eq!(r.projects[0].items, vec![(dist.clone(), 3)]);
    assert!(r.blocked.contains_key(&dist));
    assert!(!r.metadata.contains_key(&dist));
}

#[test]
fn nested_git_repository_cannot_hide_outer_tracked_files() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path();
    let nested = p.join("nested");
    let dist = nested.join("dist");
    fs::create_dir_all(&dist).unwrap();
    fs::write(nested.join("package.json"), "{}").unwrap();
    fs::write(dist.join("index.html"), "outer tracked data").unwrap();
    let git = |dir: &std::path::Path, args: &[&str]| {
        assert!(std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .status()
            .unwrap()
            .success())
    };
    git(p, &["init", "-q"]);
    git(p, &["add", "--", "nested/dist/index.html"]);
    git(&nested, &["init", "-q"]);
    assert!(devcleaner::safety::guard_git(&dist).is_err());
    assert!(devcleaner::validate(&nested, &dist).is_err());
}

#[cfg(unix)]
#[test]
fn reject_symlink_ancestor_before_examining_any_deeper_path() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path();
    let outside = p.join("outside");
    fs::create_dir_all(outside.join("nested/artifact")).unwrap();
    fs::write(outside.join("nested/artifact/content"), "not in scope").unwrap();
    std::os::unix::fs::symlink(&outside, p.join("linked")).unwrap();
    let linked = p.join("linked/nested/artifact");
    let missing = p.join("linked/missing/artifact");
    let cancel = std::sync::atomic::AtomicBool::new(false);
    for path in [&linked, &missing] {
        assert_eq!(
            devcleaner::safety::metadata_with(path, &cancel)
                .unwrap_err()
                .kind(),
            std::io::ErrorKind::InvalidData
        );
        assert_eq!(
            devcleaner::safety::inspect(path).unwrap_err().kind(),
            std::io::ErrorKind::InvalidData
        );
        assert_eq!(
            devcleaner::safety::guard_git(path).unwrap_err().kind(),
            std::io::ErrorKind::InvalidData
        );
    }
}
