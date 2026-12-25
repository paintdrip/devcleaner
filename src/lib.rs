pub mod docker;
pub mod safety;
pub mod snapshots;
pub mod view;
pub mod volumes;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::SystemTime,
};

pub mod cache;

#[derive(Clone, Default)]
pub struct Project {
    pub path: PathBuf,
    pub stack: String,
    pub kind: &'static str,
    pub modified: std::collections::HashMap<PathBuf, SystemTime>,
    pub latest: Option<SystemTime>,
    pub items: Vec<(PathBuf, u64)>,
}

impl Project {
    pub fn bytes(&self) -> u64 {
        self.items.iter().map(|(_, size)| size).sum()
    }

    pub fn days(&self) -> Option<u64> {
        self.latest
            .map(|t| t.elapsed().unwrap_or_default().as_secs() / 86400)
    }
}

#[derive(Default)]
pub struct Report {
    pub projects: Vec<Project>,
    pub errors: usize,
    pub links: usize,
    pub visited: usize,
    pub excluded: usize,
    pub stamps: std::collections::HashMap<PathBuf, safety::Stamp>,
    pub metadata: std::collections::HashMap<PathBuf, safety::MetadataStamp>,
    pub blocked: std::collections::HashMap<PathBuf, String>,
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
    python: bool,
    gradle: bool,
    venv: bool,
}

impl Markers {
    fn observe(&mut self, name: &str, directory: bool) {
        match name {
            ".git" => self.other = true,
            _ if directory => (),
            "package.json" => self.js = true,
            "Cargo.toml" | "pom.xml" => self.target = true,
            "composer.json" => self.php = true,
            "pyproject.toml" | "requirements.txt" | "setup.py" => {
                self.python = true;
                self.other = true;
            }
            "build.gradle" | "build.gradle.kts" => {
                self.gradle = true;
                self.other = true;
            }
            "go.mod" => self.other = true,
            "pyvenv.cfg" => self.venv = true,
            _ if name.ends_with(".csproj") => self.other = true,
            _ => (),
        }
    }

    fn artifact(&self, name: &str) -> bool {
        match name {
            "node_modules" | ".next" | ".nuxt" | ".vite" => self.js,
            "dist" => self.js || self.python,
            "build" => self.js || self.gradle || self.python,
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

pub fn scan(
    root: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(usize),
) -> io::Result<Report> {
    scan_roots(
        vec![root.to_owned()],
        false,
        false,
        cancel,
        &mut progress,
        &mut |_| {},
        &[],
        &mut |_, _| {},
    )
}

#[cfg(windows)]
fn system_roots() -> Vec<PathBuf> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDriveTypeW(root: *const u16) -> u32;
    }
    (b'A'..=b'Z')
        .filter_map(|drive| {
            let path = format!("{}:\\", drive as char);
            let wide: Vec<_> = path.encode_utf16().chain([0]).collect();
            // DRIVE_FIXED only. The buffer is NUL terminated and lives through the call.
            (unsafe { GetDriveTypeW(wide.as_ptr()) } == 3).then(|| path.into())
        })
        .collect()
}

#[cfg(not(windows))]
fn system_roots() -> Vec<PathBuf> {
    vec![PathBuf::from("/")]
}

pub fn scan_system(cancel: &AtomicBool, progress: impl FnMut(usize)) -> io::Result<Report> {
    scan_roots(
        system_roots(),
        true,
        true,
        cancel,
        progress,
        &mut |_| {},
        &[],
        &mut |_, _| {},
    )
}

fn excluded(path: &Path) -> bool {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    if matches!(
        name.as_str(),
        "$recycle.bin"
            | "system volume information"
            | ".trash"
            | "appdata"
            | ".cargo"
            | ".rustup"
            | ".npm"
            | ".cache"
            | ".vscode"
            | ".gradle"
            | ".m2"
            | ".yarn"
    ) || name.starts_with(".trash-")
        || path.ends_with(".local/share/Trash")
    {
        return true;
    }
    #[cfg(windows)]
    return path.parent().is_some_and(|p| p.parent().is_none())
        && matches!(
            name.as_str(),
            "windows" | "program files" | "program files (x86)" | "programdata" | "recovery"
        );
    #[cfg(not(windows))]
    matches!(
        path.to_str(),
        Some(
            "/dev"
                | "/sys"
                | "/proc"
                | "/run"
                | "/usr"
                | "/boot"
                | "/etc"
                | "/var/lib"
                | "/snap"
                | "/opt"
        )
    )
}

#[cfg(target_os = "linux")]
fn blocked_mounts() -> io::Result<std::collections::HashSet<PathBuf>> {
    let mut blocked = std::collections::HashSet::new();
    for line in fs::read_to_string("/proc/self/mountinfo")?.lines() {
        let Some((info, device)) = line.split_once(" - ") else {
            continue;
        };
        let Some(mount) = info.split_whitespace().nth(4) else {
            continue;
        };
        if mount != "/"
            && !matches!(
                device.split_whitespace().next(),
                Some(
                    "ext2" | "ext3" | "ext4" | "xfs" | "btrfs" | "zfs" | "ntfs3" | "exfat" | "f2fs"
                )
            )
        {
            blocked.insert(PathBuf::from(
                mount.replace("\\040", " ").replace("\\134", "\\"),
            ));
        }
    }
    Ok(blocked)
}

pub fn scan_caches(cancel: &AtomicBool, progress: impl FnMut(usize)) -> io::Result<Report> {
    scan_roots(
        vec![],
        false,
        true,
        cancel,
        progress,
        &mut |_| {},
        &[],
        &mut |_, _| {},
    )
}

pub fn observe(
    scope: Option<&Path>,
    caches_only: bool,
    cancel: &AtomicBool,
    progress: impl FnMut(usize),
    mut current: impl FnMut(&Path),
) -> io::Result<Report> {
    let roots = match scope {
        Some(p) => vec![p.to_owned()],
        None if caches_only => vec![],
        None => system_roots(),
    };
    scan_roots(
        roots,
        scope.is_none() && !caches_only,
        scope.is_none(),
        cancel,
        progress,
        &mut current,
        &[],
        &mut |_, _| {},
    )
}
pub fn workspace(
    roots: Vec<PathBuf>,
    system: bool,
    caches: bool,
    excluded: &[PathBuf],
    cancel: &AtomicBool,
    progress: impl FnMut(usize),
    mut current: impl FnMut(&Path),
    mut found: impl FnMut(&Path, u64),
) -> io::Result<Report> {
    let roots = if system {
        system_roots()
    } else {
        snapshots::normalize(roots)
    };
    scan_roots(
        roots,
        system,
        caches,
        cancel,
        progress,
        &mut current,
        excluded,
        &mut found,
    )
}
fn scan_roots(
    roots: Vec<PathBuf>,
    system: bool,
    caches: bool,
    cancel: &AtomicBool,
    mut progress: impl FnMut(usize),
    current: &mut dyn FnMut(&Path),
    skip: &[PathBuf],
    found: &mut dyn FnMut(&Path, u64),
) -> io::Result<Report> {
    #[cfg(target_os = "linux")]
    let blocked = if system {
        blocked_mounts()?
    } else {
        Default::default()
    };
    let mut report = Report::default();
    let mut stack = Vec::new();
    for root in &roots {
        if snapshots::inside(root, skip) {
            report.excluded += 1;
            continue;
        }
        if let Some(parent) = root.parent() {
            safety::check_directory_chain(parent)?;
        }
        let meta = match fs::symlink_metadata(root) {
            Ok(m) => m,
            Err(_) if system => {
                report.errors += 1;
                continue;
            }
            Err(e) => return Err(e),
        };
        if !meta.is_dir() || link(&meta) {
            if system {
                report.errors += 1;
                continue;
            }
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Select a real directory",
            ));
        }
        stack.push((root.clone(), Scope::Outside));
    }
    let mut unsafe_items = std::collections::HashMap::new();
    let mut cache_roots = std::collections::HashSet::new();
    if caches {
        for (kind, path) in cache::locations() {
            if snapshots::inside(&path, skip) || !cache_roots.insert(path.clone()) {
                continue;
            }
            if !path.is_absolute() || safety::check_directory_chain(&path).is_err() {
                continue;
            }
            let mut queue = vec![path.clone()];
            let mut project = Project {
                path: path.parent().unwrap().to_owned(),
                kind,
                ..Default::default()
            };
            while let Some(dir) = queue.pop() {
                if cancel.load(Ordering::Relaxed) {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                if snapshots::inside(&dir, skip) {
                    continue;
                }
                if kind == "Maven" && !cache::maven_download_scoped(&dir, skip) {
                    let marker = dir.join("_remote.repositories");
                    if snapshots::inside(&marker, skip) || fs::symlink_metadata(&marker).is_ok() {
                        continue;
                    }
                    if let Ok(entries) = fs::read_dir(dir) {
                        for e in entries.flatten() {
                            if !snapshots::inside(&e.path(), skip)
                                && e.metadata().is_ok_and(|m| m.is_dir() && !link(&m))
                            {
                                queue.push(e.path());
                            }
                        }
                    }
                    continue;
                }
                stack.push((
                    dir.clone(),
                    Scope::Artifact(report.projects.len(), project.items.len()),
                ));
                project.items.push((dir, 0));
            }
            if !project.items.is_empty() {
                report.projects.push(project);
            }
        }
    }
    if stack.is_empty() && !roots.is_empty() && report.excluded == 0 {
        return Err(io::Error::other("Нет доступных дисков"));
    }
    while let Some((dir, mut scope)) = stack.pop() {
        if snapshots::inside(&dir, skip) {
            continue;
        }
        current(&dir);
        let check = || {
            if cancel.load(Ordering::Relaxed) {
                Err(io::Error::from(io::ErrorKind::Interrupted))
            } else {
                Ok(())
            }
        };
        check()?;
        let mut mark_incomplete = |reason: &str| {
            if let Scope::Artifact(id, index) = scope {
                unsafe_items
                    .entry(report.projects[id].items[index].0.clone())
                    .or_insert_with(|| reason.to_owned());
            }
        };
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if !system && roots.contains(&dir) => return Err(e),
            Err(_) => {
                mark_incomplete("Ошибка чтения");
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
            let Ok(entry) = entry else {
                mark_incomplete("Ошибка чтения");
                report.errors += 1;
                continue;
            };
            let path = entry.path();
            if snapshots::inside(&path, skip) {
                mark_incomplete("Пользовательское исключение");
                report.excluded += 1;
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                mark_incomplete("Ошибка чтения");
                report.errors += 1;
                continue;
            };
            if link(&meta) {
                mark_incomplete("Символическая ссылка или reparse point");
                report.links += 1;
                continue;
            }
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if system && meta.is_dir() {
                #[cfg(target_os = "linux")]
                if blocked.contains(&path) {
                    mark_incomplete("Точка монтирования");
                    report.excluded += 1;
                    continue;
                }
                if !matches!(scope, Scope::Artifact(..))
                    && (cache_roots.contains(&path) || excluded(&path))
                {
                    report.excluded += 1;
                    continue;
                }
            }
            if matches!(name.as_ref(), ".git" | ".hg" | ".svn") {
                mark_incomplete("Вложенный репозиторий");
            }
            markers.observe(&name, meta.is_dir());
            if !matches!(name.as_ref(), ".git" | ".hg" | ".svn") {
                children.push((path, meta));
            }
        }
        // Classify siblings only after seeing every manifest, regardless of iteration order.
        if !matches!(scope, Scope::Artifact(..))
            && markers.venv
            && !skip.iter().any(|e| {
                cache::overlaps(e, &dir.join("bin")) || cache::overlaps(e, &dir.join("Scripts"))
            })
            && cache::environment(&dir)
        {
            if cache::active(&dir) {
                report.excluded += 1;
                continue;
            }
            let Some(parent) = dir.parent() else { continue };
            scope = Scope::Artifact(report.projects.len(), 0);
            report.projects.push(Project {
                path: parent.to_owned(),
                kind: "Python venv",
                items: vec![(dir.clone(), 0)],
                ..Default::default()
            });
        } else if !matches!(scope, Scope::Artifact(..))
            && (markers.js || markers.target || markers.php || markers.other)
        {
            scope = Scope::Source(report.projects.len(), markers);
            report.projects.push(Project {
                stack: children
                    .iter()
                    .filter_map(|(p, _)| view::stack(p))
                    .collect::<Vec<_>>()
                    .join(" + "),
                path: dir.clone(),
                ..Default::default()
            });
        }
        if let Scope::Artifact(id, index) = scope {
            let p = &mut report.projects[id];
            let key = p.items[index].0.clone();
            let stamp = fs::symlink_metadata(&dir)
                .and_then(|m| m.modified())
                .ok()
                .into_iter()
                .chain(children.iter().filter_map(|(_, m)| m.modified().ok()))
                .max();
            if let Some(t) = stamp {
                p.modified
                    .entry(key)
                    .and_modify(|v| *v = (*v).max(t))
                    .or_insert(t);
                if !p.kind.is_empty() {
                    p.latest = p.latest.max(Some(t));
                }
            }
        }
        for (path, meta) in children {
            check()?;
            if meta.is_dir() {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let mut next = scope;
                if let Scope::Source(id, rules) = scope {
                    if rules.artifact(&name)
                        && (name == "__pycache__"
                            || path.parent() == Some(report.projects[id].path.as_path()))
                    {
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
                    Scope::Artifact(id, index) => {
                        let item = &mut report.projects[id].items[index];
                        let first = item.1 == 0;
                        item.1 += meta.len();
                        if first || report.visited % 128 == 0 {
                            found(&item.0, item.1)
                        }
                    }
                    Scope::Outside => (),
                }
            }
        }
        if let Scope::Artifact(id, index) = scope {
            let item = &report.projects[id].items[index];
            found(&item.0, item.1);
        }
    }
    report.excluded += unsafe_items.len();
    report.blocked = unsafe_items;
    for project in &mut report.projects {
        project
            .items
            .retain(|(path, _)| !snapshots::inside(path, skip));
        for (path, n) in &project.items {
            if skip.iter().any(|e| cache::overlaps(e, path)) {
                report
                    .blocked
                    .insert(path.clone(), "Пользовательское исключение".into());
            }
            if report.blocked.contains_key(path) {
                continue;
            }
            let result = safety::guard_git(path).and_then(|_| safety::metadata_with(path, cancel));
            match result {
                Ok(stamp) if stamp.bytes == *n => {
                    found(path, *n);
                    report.metadata.insert(path.clone(), stamp);
                }
                Ok(_) => {
                    report.errors += 1;
                    report
                        .blocked
                        .insert(path.clone(), "Каталог изменился при сканировании".into());
                }
                Err(e) => {
                    if e.kind() == io::ErrorKind::InvalidData
                        || e.kind() == io::ErrorKind::PermissionDenied
                    {
                        report.excluded += 1;
                    } else {
                        report.errors += 1;
                    }
                    report.blocked.insert(path.clone(), e.to_string());
                }
            }
        }
    }
    if cancel.load(Ordering::Relaxed) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    progress(report.visited);
    report
        .projects
        .sort_by_cached_key(|p| std::cmp::Reverse(p.bytes()));
    Ok(report)
}

// Validate the project boundary again immediately before moving a directory.
pub fn validate(project: &Path, path: &Path) -> io::Result<()> {
    let invalid = || io::Error::other("Путь изменился или каталог не подходит для очистки");
    if !path.is_absolute()
        || !path.starts_with(project)
        || path == project
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(invalid());
    }
    #[cfg(target_os = "linux")]
    {
        let mounts = fs::read_to_string("/proc/self/mountinfo")?;
        if mounts
            .lines()
            .filter_map(|line| line.split_whitespace().nth(4))
            .map(|s| PathBuf::from(s.replace("\\040", " ").replace("\\134", "\\")))
            .any(|mount| mount.starts_with(path))
        {
            return Err(invalid());
        }
    }
    safety::check_directory_chain(path)?;
    if path.ancestors().any(|parent| parent.ends_with(".git")) {
        return Err(invalid());
    }
    safety::guard_git(path)?;
    if cache::active(path) || path.join(".git").try_exists()? {
        return Err(invalid());
    }
    if path.parent() == Some(project) && cache::environment(path) {
        return Ok(());
    }
    for (kind, root) in cache::locations() {
        if root.parent() != Some(project) {
            continue;
        }
        if kind == "Maven" && path.starts_with(&root) && cache::maven_download(path) {
            return Ok(());
        }
        if kind != "Maven" && path == root {
            return Ok(());
        }
    }
    let mut markers = Markers::default();
    for entry in fs::read_dir(project)? {
        let entry = entry?;
        let meta = entry.metadata()?;
        if !link(&meta) {
            markers.observe(&entry.file_name().to_string_lossy(), meta.is_dir());
        }
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(invalid)?;
    if !(markers.js || markers.target || markers.php || markers.other)
        || !markers.artifact(name)
        || (name != "__pycache__" && path.parent() != Some(project))
        || path.join(".git").try_exists()?
    {
        return Err(invalid());
    }
    Ok(())
}

/// Take the full-content fingerprint only for an explicitly reviewed candidate.
pub fn prepare(
    project: &Path,
    path: &Path,
    expected: &safety::MetadataStamp,
) -> io::Result<safety::Stamp> {
    validate(project, path)?;
    let cancel = AtomicBool::new(false);
    let changed = || io::Error::other("Каталог изменился после сканирования. Повторите поиск");
    if &safety::metadata_with(path, &cancel)? != expected {
        return Err(changed());
    }
    let stamp = safety::inspect(path)?;
    if &safety::metadata_with(path, &cancel)? != expected || stamp.bytes != expected.bytes {
        return Err(changed());
    }
    validate(project, path)?;
    Ok(stamp)
}
