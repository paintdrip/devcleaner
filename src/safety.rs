use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    hash: blake3::Hash,
    manual: bool,
    pub bytes: u64,
}
/// Metadata-only discovery evidence. Not an authorization to move data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetadataStamp {
    hash: blake3::Hash,
    pub bytes: u64,
}
fn hash_metadata(hash: &mut blake3::Hasher, p: &Path, m: &fs::Metadata) -> io::Result<()> {
    let raw = p.as_os_str().as_encoded_bytes();
    hash.update(&raw.len().to_le_bytes()).update(raw);
    hash.update(format!("{:?}:{}:{}", m.modified()?, m.len(), m.is_dir()).as_bytes());
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        hash.update(format!("{}:{}:{}:{}", m.dev(), m.ino(), m.ctime(), m.ctime_nsec()).as_bytes());
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        hash.update(format!("{}:{}", m.creation_time(), m.file_attributes()).as_bytes());
    }
    Ok(())
}
/// Check each path component before using deeper paths, including on Windows junctions.
pub(crate) fn check_directory_chain(path: &Path) -> io::Result<()> {
    let ancestors: Vec<_> = path
        .ancestors()
        .filter(|p| !p.as_os_str().is_empty())
        .collect();
    for ancestor in ancestors.into_iter().rev() {
        let meta = fs::symlink_metadata(ancestor)?;
        if link(&meta) || !meta.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Ссылка в родительском пути",
            ));
        }
    }
    Ok(())
}
/// Does not open file contents or follow symlinks.
pub fn metadata_with(path: &Path, cancel: &AtomicBool) -> io::Result<MetadataStamp> {
    let mut hash = blake3::Hasher::new();
    let mut stack = vec![path.to_owned()];
    let mut bytes = 0u64;
    if let Some(parent) = path.parent() {
        check_directory_chain(parent)?;
    }
    while let Some(p) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let m = fs::symlink_metadata(&p)?;
        let name = p
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if link(&m)
            || matches!(name.as_str(), ".git" | ".hg" | ".svn")
            || (!m.is_dir() && !m.is_file())
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Ссылка, репозиторий или специальный файл",
            ));
        }
        hash_metadata(&mut hash, &p, &m)?;
        if m.is_dir() {
            let mut children = fs::read_dir(&p)?
                .map(|e| e.map(|e| e.path()))
                .collect::<io::Result<Vec<_>>>()?;
            children.sort();
            stack.extend(children);
        } else {
            bytes = bytes
                .checked_add(m.len())
                .ok_or_else(|| io::Error::other("Размер переполнен"))?;
        }
    }
    Ok(MetadataStamp {
        hash: hash.finalize(),
        bytes,
    })
}

/// Refuse to move tracked files. Use Git only to read its index, never execute a repository action.
pub fn guard_git(path: &Path) -> io::Result<()> {
    let path = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()?.join(path)
    };
    if let Some(parent) = path.parent() {
        check_directory_chain(parent)?;
    }
    let ancestors: Vec<_> = path.ancestors().skip(1).collect();
    for parent in ancestors.into_iter().rev() {
        let marker = parent.join(".git");
        match fs::symlink_metadata(&marker) {
            Ok(m) if link(&m) || (!m.is_dir() && !m.is_file()) => {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Неизвестный индекс Git",
                ))
            }
            Ok(_) => {
                let rel = path.strip_prefix(parent).map_err(io::Error::other)?;
                let mut cmd = std::process::Command::new("git");
                for (key, _) in std::env::vars_os()
                    .filter(|(k, _)| k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_"))
                {
                    cmd.env_remove(key);
                }
                let out = cmd
                    .env("GIT_OPTIONAL_LOCKS", "0")
                    .env("GIT_CONFIG_NOSYSTEM", "1")
                    .env(
                        "GIT_CONFIG_GLOBAL",
                        if cfg!(windows) { "NUL" } else { "/dev/null" },
                    )
                    .args(["-c", "core.fsmonitor=false", "-c", "core.hooksPath="])
                    .arg("-C")
                    .arg(parent)
                    .args(["--literal-pathspecs", "ls-files", "-z", "--cached", "--"])
                    .arg(rel)
                    .output();
                match out {
                    Ok(out) if out.status.success() && out.stdout.is_empty() => {}
                    Ok(out) if out.status.success() => {
                        return Err(io::Error::new(
                            io::ErrorKind::PermissionDenied,
                            "В каталоге есть отслеживаемые Git файлы",
                        ))
                    }
                    _ => {
                        return Err(io::Error::new(
                            io::ErrorKind::PermissionDenied,
                            "Не удалось проверить индекс Git",
                        ))
                    }
                }
                // An outer repository can also track files inside a nested worktree.
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub fn metadata_risk(
    path: &Path,
    kind: &str,
    stamp: Option<&MetadataStamp>,
) -> (usize, &'static str) {
    if stamp.is_none() {
        return (2, "Проверка не завершена. Очистка заблокирована");
    }
    if path.ends_with("__pycache__") {
        return (1, "Состав байткода будет проверен перед подтверждением");
    }
    risk(
        path,
        kind,
        Some(&Stamp {
            hash: blake3::hash(b"unprepared"),
            manual: true,
            bytes: 0,
        }),
    )
}
pub fn inspect(path: &Path) -> io::Result<Stamp> {
    inspect_with(path, &AtomicBool::new(false))
}
pub fn inspect_with(path: &Path, cancel: &AtomicBool) -> io::Result<Stamp> {
    use std::io::Read;
    if let Some(parent) = path.parent() {
        check_directory_chain(parent)?;
    }
    let mut hash = blake3::Hasher::new();
    let mut stack = vec![path.to_owned()];
    let mut manual = false;
    let mut bytes = 0;
    let mut buf = vec![0; 65536];
    while let Some(p) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let m = fs::symlink_metadata(&p)?;
        let name = p
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        if link(&m)
            || matches!(name.as_str(), ".git" | ".hg" | ".svn")
            || (!m.is_dir() && !m.is_file())
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Ссылка, репозиторий или специальный файл",
            ));
        }
        hash_metadata(&mut hash, &p, &m)?;
        if m.is_dir() {
            let mut children = fs::read_dir(&p)?
                .map(|e| e.map(|e| e.path()))
                .collect::<io::Result<Vec<_>>>()?;
            children.sort();
            stack.extend(children);
        } else {
            let mut valid = false;
            if path.ends_with("__pycache__") && p.parent() == Some(path) && name.ends_with(".pyc") {
                if let Some((stem, _)) = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .and_then(|n| n.split_once(".cpython-"))
                {
                    let source = path.parent().unwrap().join(format!("{stem}.py"));
                    let mut header = [0u8; 16];
                    valid = fs::symlink_metadata(source).is_ok_and(|s| s.is_file() && !link(&s))
                        && fs::File::open(&p)?.read_exact(&mut header).is_ok()
                        && header[2..4] == [13, 10]
                        && m.len() > 16;
                }
            }
            manual |= !valid;
            let mut input = fs::File::open(&p)?;
            let mut file = blake3::Hasher::new();
            loop {
                if cancel.load(Ordering::Relaxed) {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                let n = input.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                bytes += n as u64;
                file.update(&buf[..n]);
            }
            hash.update(file.finalize().as_bytes());
        }
    }
    Ok(Stamp {
        hash: hash.finalize(),
        manual,
        bytes,
    })
}
pub fn risk(path: &Path, kind: &str, stamp: Option<&Stamp>) -> (usize, &'static str) {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    if stamp.is_none() {
        return (2, "Проверка не завершена. Очистка заблокирована");
    }
    if kind == "Python venv" {
        return (
            2,
            "pyvenv.cfg и активация. Возможны локальные пакеты. Нужны зависимости и интернет",
        );
    }
    if matches!(name, "build" | "dist") {
        return (2,"Выход сборки рядом с манифестом. Возможны ручные правки. Восстановление не гарантировано");
    }
    if name == "__pycache__" && stamp.is_some_and(|s| !s.manual && s.bytes > 0) {
        return (
            0,
            "Только байткод Python. При наличии исходников создаётся повторно без интернета",
        );
    }
    if name == "__pycache__" {
        return (
            2,
            "Нет подтверждения состава кэша. Восстановление не гарантировано",
        );
    }
    if !kind.is_empty() {
        return (1,"Кэш менеджера пакетов. Повторное скачивание требует сети, возможны локальные изменения");
    }
    (1,"Каталог зависимостей или сборки рядом с манифестом. Для пересборки может понадобиться интернет. Правки могут потеряться")
}
pub fn checked_move(
    path: &Path,
    before: &Stamp,
    mover: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<()> {
    if &inspect(path)? != before {
        return Err(io::Error::other(
            "Содержимое изменилось после сканирования. Повторите поиск",
        ));
    }
    mover(path)
}
pub fn append_log(log: &str, line: &str) -> String {
    let mut lines: Vec<_> = log.lines().rev().take(499).collect();
    lines.reverse();
    lines.push(line);
    lines.join("\n") + "\n"
}
pub fn bounded(log: &str) -> String {
    let mut lines: Vec<_> = log.lines().rev().take(500).collect();
    lines.reverse();
    lines.join("\n")
}
