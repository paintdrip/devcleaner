use devcleaner::snapshots::*;
use std::{fs, sync::atomic::AtomicBool};
#[test]
fn nested_roots_exclusions_and_growth() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let app = root.join("app");
    let skip = root.join("private");
    for p in [&app, &skip] {
        fs::create_dir_all(p.join("dist")).unwrap();
        fs::write(p.join("package.json"), "{}").unwrap();
        fs::write(p.join("dist/file"), "hello").unwrap();
    }
    let roots = normalize(vec![app.clone(), root.to_owned()]);
    assert_eq!(roots.len(), 1);
    let scan = || {
        devcleaner::workspace(
            roots.clone(),
            false,
            false,
            &[skip.clone()],
            &AtomicBool::new(false),
            |_| {},
            |dir| assert!(!dir.starts_with(&skip)),
            |_, _| {},
        )
        .unwrap()
    };
    let a = scan();
    assert_eq!(a.projects.len(), 1);
    fs::write(app.join("dist/file"), "hello123").unwrap();
    assert_eq!(growth(&snapshot(&a), &snapshot(&scan()))[0].1, 3);
}
#[test]
fn filtered_json() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_devcleaner-cli"))
        .args([
            "scan",
            "tests/fixtures",
            "--json",
            "--min-size",
            "1",
            "--older-than",
            "0",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let items = v["items"].as_array().unwrap();
    assert!(!items.is_empty());
    assert!(items.iter().all(|i| i["bytes"].as_u64().unwrap() >= 1));
    assert_eq!(
        v["logical_bytes"].as_u64().unwrap(),
        items
            .iter()
            .map(|i| i["bytes"].as_u64().unwrap())
            .sum::<u64>()
    );
}

#[test]
fn cli_relative_snapshots_and_ci_threshold() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("project");
    fs::create_dir_all(root.join("dist")).unwrap();
    fs::write(root.join("package.json"), "{}").unwrap();
    fs::write(root.join("dist/file"), "abcd").unwrap();
    let bin = env!("CARGO_BIN_EXE_devcleaner-cli");
    let before = std::process::Command::new(bin)
        .arg("snapshot")
        .arg(&root)
        .output()
        .unwrap();
    assert!(
        before.status.success(),
        "{}",
        String::from_utf8_lossy(&before.stderr)
    );
    assert!(!String::from_utf8_lossy(&before.stdout).contains(&*root.to_string_lossy()));
    let old = tmp.path().join("before.json");
    fs::write(&old, before.stdout).unwrap();
    fs::write(root.join("dist/file"), "abcdefgh").unwrap();
    let after = std::process::Command::new(bin)
        .arg("snapshot")
        .arg(&root)
        .output()
        .unwrap();
    assert!(after.status.success());
    let new = tmp.path().join("after.json");
    fs::write(&new, after.stdout).unwrap();
    let diff = std::process::Command::new(bin)
        .arg("diff")
        .arg(&old)
        .arg(&new)
        .args(["--max-growth", "3"])
        .output()
        .unwrap();
    assert_eq!(diff.status.code(), Some(2));
    let value: serde_json::Value = serde_json::from_slice(&diff.stdout).unwrap();
    assert_eq!(value["changes"][0]["kind"], "grown");
    assert_eq!(value["growth_bytes"], 4);
}

#[test]
fn diff_history_uncertainty_and_retention() {
    use devcleaner::{Project, Report};
    use std::path::PathBuf;
    let root = PathBuf::from("workspace");
    let report = |items: &[(&str, u64)], errors| Report {
        projects: vec![Project {
            items: items.iter().map(|(p, n)| (root.join(p), *n)).collect(),
            ..Default::default()
        }],
        errors,
        ..Default::default()
    };
    let capture =
        |r: &Report| StoredSnapshot::capture("demo", std::slice::from_ref(&root), r).unwrap();
    let a = capture(&report(&[("grow", 2), ("shrink", 8), ("gone", 7)], 0));
    let b = capture(&report(&[("grow", 4), ("shrink", 3), ("new", 5)], 0));
    let changes = compare_versions(&a, &b).unwrap();
    for (p, kind) in [
        ("grow", ChangeKind::Grown),
        ("shrink", ChangeKind::Shrunk),
        ("gone", ChangeKind::Missing),
        ("new", ChangeKind::Added),
    ] {
        assert_eq!(
            changes
                .iter()
                .find(|c| c.path == PathBuf::from(p))
                .unwrap()
                .kind,
            kind
        );
    }
    let partial = capture(&report(&[("grow", 1)], 1));
    assert!(compare_versions(&a, &partial)
        .unwrap()
        .iter()
        .all(|c| c.kind == ChangeKind::Unknown));
    let incompatible =
        StoredSnapshot::capture("different", std::slice::from_ref(&root), &report(&[], 0)).unwrap();
    assert!(compare_versions(&a, &incompatible).is_err());
    let mut history = History::default();
    for _ in 0..21 {
        history.push(a.clone()).unwrap();
    }
    assert_eq!(history.versions.len(), 20);
    assert_eq!(
        History::from_json(&history.to_json())
            .unwrap()
            .versions
            .len(),
        20
    );
    assert_eq!(
        StoredSnapshot::from_json(&b.to_json()).unwrap().items,
        b.items
    );
}

#[test]
fn known_candidate_delta_survives_unknown_coverage() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("dist")).unwrap();
    fs::write(root.join("package.json"), "{}").unwrap();
    fs::write(root.join("dist/output"), "a").unwrap();
    let a = devcleaner::scan(root, &AtomicBool::new(false), |_| {}).unwrap();
    fs::write(root.join("dist/output"), "ab").unwrap();
    let mut b = devcleaner::scan(root, &AtomicBool::new(false), |_| {}).unwrap();
    b.errors = 1; // unrelated inaccessible directory
    let capture = |r| StoredSnapshot::capture("demo", &[root.to_owned()], r).unwrap();
    let changes = compare_versions(&capture(&a), &capture(&b)).unwrap();
    assert_eq!(changes[0].kind, ChangeKind::Grown);
}

#[test]
fn newly_skipped_candidate_is_not_reported_missing() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("dist")).unwrap();
    fs::write(root.join("package.json"), "{}").unwrap();
    fs::write(root.join("dist/output"), "keep").unwrap();
    let a = devcleaner::scan(root, &AtomicBool::new(false), |_| {}).unwrap();
    let b = devcleaner::workspace(
        vec![root.to_owned()],
        false,
        false,
        &[root.join("dist")],
        &AtomicBool::new(false),
        |_| {},
        |_| {},
        |_, _| {},
    )
    .unwrap();
    assert!(b.excluded > 0);
    assert!(root.join("dist/output").exists());
    let capture = |r| StoredSnapshot::capture("demo", &[root.to_owned()], r).unwrap();
    let changes = compare_versions(&capture(&a), &capture(&b)).unwrap();
    assert_eq!(changes[0].kind, ChangeKind::Unknown);
}
