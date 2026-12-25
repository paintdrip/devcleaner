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

use serde_json::{json, Value};
use std::collections::BTreeSet;

const HISTORY_LIMIT: usize = 20;
fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Invalid or incompatible snapshot",
    )
}

// Paths are serialized with a platform-independent separator. Reject ambiguous paths
// rather than accidentally comparing two different paths after lossy conversion.
fn portable(path: &Path) -> io::Result<String> {
    let parts: Option<Vec<_>> = path
        .components()
        .map(|component| match component {
            std::path::Component::Normal(s) => {
                s.to_str().filter(|s| !s.contains('\\') && !s.contains(':'))
            }
            _ => None,
        })
        .collect();
    let parts = parts.ok_or_else(invalid)?;
    if parts.is_empty() {
        return Err(invalid());
    }
    Ok(parts.join("/"))
}
fn relative(path: &Path, roots: &[PathBuf]) -> io::Result<PathBuf> {
    if roots.is_empty() {
        let root = path.ancestors().last().ok_or_else(invalid)?;
        let mut result = PathBuf::new();
        // Keep different Windows volumes distinct without storing absolute paths.
        if let Some(std::path::Component::Prefix(prefix)) = path.components().next() {
            result.push(format!(
                "volume-{}",
                blake3::hash(prefix.as_os_str().as_encoded_bytes()).to_hex()
            ));
        }
        let rel = path.strip_prefix(root).map_err(|_| invalid())?;
        result.push(rel);
        return Ok(result);
    }
    for (i, root) in roots.iter().enumerate() {
        if let Ok(rel) = path.strip_prefix(root) {
            let prefix = if roots.len() == 1 {
                PathBuf::new()
            } else {
                PathBuf::from(format!("root-{}", i + 1))
            };
            return Ok(prefix.join(rel));
        }
    }
    Err(invalid())
}

#[derive(Clone, Debug)]
pub struct StoredSnapshot {
    pub scope: String,
    pub captured_at: String,
    pub complete: bool,
    pub items: Snapshot,
    pub uncertain: BTreeSet<PathBuf>,
}
impl StoredSnapshot {
    pub fn capture(scope: &str, roots: &[PathBuf], report: &Report) -> io::Result<Self> {
        let roots = normalize(roots.to_vec());
        let mut items = Snapshot::new();
        let mut uncertain = BTreeSet::new();
        let mut complete = report.errors == 0
            && report.links == 0
            && report.excluded == 0
            && report.blocked.is_empty();
        for (path, bytes) in report.projects.iter().flat_map(|project| &project.items) {
            let key = relative(path, &roots)?;
            // A selected scan root itself can be a Python environment.
            let key = if key.as_os_str().is_empty() {
                PathBuf::from(".root")
            } else {
                key
            };
            portable(&key)?;
            if report.blocked.contains_key(path)
                || (!complete && !report.metadata.contains_key(path))
            {
                uncertain.insert(key.clone());
            }
            if items.insert(key.clone(), *bytes).is_some() {
                uncertain.insert(key);
                complete = false;
            }
        }
        Ok(Self {
            scope: scope.to_owned(),
            captured_at: chrono::Utc::now().to_rfc3339(),
            complete,
            items,
            uncertain,
        })
    }
    pub fn to_json(&self) -> Value {
        json!({"schema":1,"scope":self.scope,"captured_at":self.captured_at,"complete":self.complete,
            "items":self.items.iter().map(|(p,n)| json!({"path":portable(p).expect("validated snapshot path"),"bytes":n,"uncertain":self.uncertain.contains(p)})).collect::<Vec<_>>()})
    }
    pub fn from_json(v: &Value) -> io::Result<Self> {
        if v["schema"].as_u64() != Some(1) {
            return Err(invalid());
        }
        let scope = v["scope"].as_str().ok_or_else(invalid)?.to_owned();
        let captured_at = v["captured_at"].as_str().ok_or_else(invalid)?.to_owned();
        chrono::DateTime::parse_from_rfc3339(&captured_at).map_err(|_| invalid())?;
        let complete = v["complete"].as_bool().ok_or_else(invalid)?;
        let mut uncertain = BTreeSet::new();
        let mut items = Snapshot::new();
        for row in v["items"].as_array().ok_or_else(invalid)? {
            let raw = row["path"].as_str().ok_or_else(invalid)?;
            let path = PathBuf::from(raw);
            if portable(&path)? != raw
                || items
                    .insert(path.clone(), row["bytes"].as_u64().ok_or_else(invalid)?)
                    .is_some()
            {
                return Err(invalid());
            }
            if row["uncertain"].as_bool().ok_or_else(invalid)? {
                uncertain.insert(path);
            }
        }
        if complete && !uncertain.is_empty() {
            return Err(invalid());
        }
        Ok(Self {
            scope,
            captured_at,
            complete,
            items,
            uncertain,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Grown,
    Shrunk,
    Missing,
    Unknown,
}
impl ChangeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Grown => "grown",
            Self::Shrunk => "shrunk",
            Self::Missing => "missing",
            Self::Unknown => "unknown",
        }
    }
}
#[derive(Clone, Debug)]
pub struct Change {
    pub path: PathBuf,
    pub kind: ChangeKind,
    pub before: Option<u64>,
    pub after: Option<u64>,
}
impl Change {
    pub fn to_json(&self) -> Value {
        json!({"path":portable(&self.path).expect("validated snapshot path"),"kind":self.kind.as_str(),"before":self.before,"after":self.after})
    }
    pub fn growth_bytes(&self) -> u64 {
        match self.kind {
            ChangeKind::Added | ChangeKind::Grown => self
                .after
                .unwrap_or_default()
                .saturating_sub(self.before.unwrap_or_default()),
            _ => 0,
        }
    }
}
pub fn compare_versions(
    before: &StoredSnapshot,
    after: &StoredSnapshot,
) -> io::Result<Vec<Change>> {
    if before.scope != after.scope {
        return Err(invalid());
    }
    let paths = before
        .items
        .keys()
        .chain(after.items.keys())
        .collect::<BTreeSet<_>>();
    let mut changes = Vec::new();
    for path in paths {
        let (a, b) = (
            before.items.get(path).copied(),
            after.items.get(path).copied(),
        );
        if a == b {
            continue;
        }
        let kind = if before.uncertain.contains(path)
            || after.uncertain.contains(path)
            || (a.is_none() && !before.complete)
            || (b.is_none() && !after.complete)
        {
            ChangeKind::Unknown
        } else {
            match (a, b) {
                (None, Some(_)) => ChangeKind::Added,
                (Some(_), None) => ChangeKind::Missing,
                (Some(a), Some(b)) if a < b => ChangeKind::Grown,
                (Some(_), Some(_)) => ChangeKind::Shrunk,
                _ => continue,
            }
        };
        changes.push(Change {
            path: path.clone(),
            kind,
            before: a,
            after: b,
        });
    }
    changes.sort_by_key(|c| std::cmp::Reverse(c.growth_bytes()));
    Ok(changes)
}
#[derive(Default)]
pub struct History {
    pub versions: Vec<StoredSnapshot>,
}
impl History {
    pub fn push(&mut self, version: StoredSnapshot) -> io::Result<()> {
        if self
            .versions
            .first()
            .is_some_and(|v| v.scope != version.scope)
        {
            return Err(invalid());
        }
        self.versions.push(version);
        if self.versions.len() > HISTORY_LIMIT {
            self.versions.drain(..self.versions.len() - HISTORY_LIMIT);
        }
        Ok(())
    }
    pub fn to_json(&self) -> Value {
        json!({"schema":1,"versions":self.versions.iter().map(StoredSnapshot::to_json).collect::<Vec<_>>()})
    }
    pub fn from_json(value: &Value) -> io::Result<Self> {
        if value["schema"].as_u64() != Some(1) {
            return Err(invalid());
        }
        let mut history = Self::default();
        for v in value["versions"].as_array().ok_or_else(invalid)? {
            history.push(StoredSnapshot::from_json(v)?)?;
        }
        Ok(history)
    }
}
