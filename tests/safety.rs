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
