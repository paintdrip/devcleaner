use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    hash: blake3::Hash,
    manual: bool,
    pub bytes: u64,
}
pub fn inspect(path: &Path) -> io::Result<Stamp> {
    inspect_with(path, &AtomicBool::new(false))
}
pub fn inspect_with(path: &Path, cancel: &AtomicBool) -> io::Result<Stamp> {
    use std::io::Read;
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
        let raw = p.as_os_str().as_encoded_bytes();
        hash.update(&raw.len().to_le_bytes()).update(raw);
        hash.update(format!("{:?}:{}:{}", m.modified()?, m.len(), m.is_dir()).as_bytes());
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
