use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::SystemTime,
};

#[derive(Default)]
pub struct Project {
    pub path: PathBuf,
    pub latest: Option<SystemTime>,
    pub items: Vec<(PathBuf, u64)>,
}

impl Project {
    pub fn bytes(&self) -> u64 {
        self.items.iter().map(|(_, size)| size).sum()
    }

    pub fn days(&self) -> Option<u64> {
        self.latest.map(|t| t.elapsed().unwrap_or_default().as_secs() / 86400)
    }
}

#[derive(Default)]
pub struct Report {
    pub projects: Vec<Project>,
    pub errors: usize,
    pub links: usize,
    pub visited: usize,
}

pub fn size(bytes: u64) -> String {
    let mut value = bytes as f64;
    for unit in ["B", "KiB", "MiB", "GiB", "TiB"] {
        if value < 1024.0 || unit == "TiB" {
            return format!("{value:.1} {unit}");
        }
        value /= 1024.0;
    }
    unreachable!()
}

fn link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Reparse points include junctions.
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}

#[derive(Clone, Copy, Default)]
struct Markers {
    js: bool,
    target: bool,
    php: bool,
    other: bool,
}

impl Markers {
    fn observe(&mut self, name: &str, directory: bool) {
        match name {
            ".git" => self.other = true,
            _ if directory => (),
            "package.json" => self.js = true,
            "Cargo.toml" | "pom.xml" => self.target = true,
            "composer.json" => self.php = true,
            "pyproject.toml" | "requirements.txt" | "setup.py" | "go.mod" |
            "build.gradle" | "build.gradle.kts" => self.other = true,
            _ if name.ends_with(".csproj") => self.other = true,
            _ => (),
        }
    }

    fn artifact(&self, name: &str) -> bool {
        match name {
            "node_modules" | ".next" | ".nuxt" | ".vite" => self.js,
            "target" => self.target,
            "vendor" => self.php,
            "__pycache__" => true,
            _ => false,
        }
    }
}

#[derive(Clone, Copy)]
enum Scope {
    Outside,
    Source(usize, Markers),
    Artifact(usize, usize),
}

pub fn scan(root: &Path, cancel: &AtomicBool, mut progress: impl FnMut(usize)) -> io::Result<Report> {
    let meta = fs::symlink_metadata(root)?;
    if !meta.is_dir() || link(&meta) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Select a real directory"));
    }
    let mut stack = vec![(root.to_owned(), Scope::Outside)];
    let mut report = Report::default();
    while let Some((dir, mut scope)) = stack.pop() {
        let check = || {
            if cancel.load(Ordering::Relaxed) {
                Err(io::Error::from(io::ErrorKind::Interrupted))
            } else {
                Ok(())
            }
        };
        check()?;
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if dir == root => return Err(e),
            Err(_) => {
                report.errors += 1;
                continue;
            }
        };
        let mut children = Vec::new();
        let mut markers = Markers::default();
        for entry in entries {
            check()?;
            report.visited += 1;
            if report.visited % 512 == 0 {
                progress(report.visited);
            }
            let Ok((path, meta)) = entry.and_then(|e| Ok((e.path(), e.metadata()?))) else {
                report.errors += 1;
                continue;
            };
            if link(&meta) {
                report.links += 1;
                continue;
            }
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            markers.observe(&name, meta.is_dir());
            if name != ".git" {
                children.push((path, meta));
            }
        }
        // Classify siblings only after seeing every manifest, regardless of iteration order.
        if !matches!(scope, Scope::Artifact(..))
            && (markers.js || markers.target || markers.php || markers.other)
        {
            scope = Scope::Source(report.projects.len(), markers);
            report.projects.push(Project { path: dir, ..Default::default() });
        }
        for (path, meta) in children {
            check()?;
            if meta.is_dir() {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let mut next = scope;
                if let Scope::Source(id, rules) = scope {
                    if rules.artifact(&name) {
                        let items = &mut report.projects[id].items;
                        next = Scope::Artifact(id, items.len());
                        items.push((path.clone(), 0));
                    }
                }
                stack.push((path, next));
            } else if meta.is_file() {
                match scope {
                    Scope::Source(id, _) => {
                        let project = &mut report.projects[id];
                        project.latest = project.latest.max(meta.modified().ok());
                    }
                    Scope::Artifact(id, index) => report.projects[id].items[index].1 += meta.len(),
                    Scope::Outside => (),
                }
            }
        }
    }
    report.projects.sort_by_cached_key(|p| std::cmp::Reverse(p.bytes()));
    Ok(report)
}
