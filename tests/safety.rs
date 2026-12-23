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
