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
