use super::*;
use std::collections::BTreeMap;
pub type Snapshot = BTreeMap<PathBuf, u64>;
pub fn inside(path: &Path, skip: &[PathBuf]) -> bool {
    skip.iter()
        .any(|e| path.components().count() >= e.components().count() && cache::overlaps(e, path))
}
pub fn normalize(mut roots: Vec<PathBuf>) -> Vec<PathBuf> {
    roots.sort_by_key(|p| p.components().count());
    let mut out = vec![];
    for p in roots {
        if !inside(&p, &out) {
            out.push(p)
        }
    }
    out.sort();
    out
}
pub fn snapshot(r: &Report) -> Snapshot {
    r.projects
        .iter()
        .flat_map(|p| p.items.iter().cloned())
        .collect()
}
pub fn growth(before: &Snapshot, after: &Snapshot) -> Vec<(PathBuf, u64)> {
    let mut changes: Vec<_> = after
        .iter()
        .filter_map(|(path, n)| {
            let old = before.get(path).copied().unwrap_or_default();
            if *n > old {
                Some((path.clone(), n - old))
            } else {
                None
            }
        })
        .collect();
    changes.sort_by_key(|i| std::cmp::Reverse(i.1));
    changes
}
