use super::*;
use std::env;

fn home_or(key: &str, fallback: PathBuf) -> PathBuf {
    env::var_os(key)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or(fallback)
}

pub fn locations() -> Vec<(&'static str, PathBuf)> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    let cache = dirs::cache_dir().unwrap_or_else(|| home.join(".cache"));
    let data = dirs::data_local_dir().unwrap_or_else(|| home.join(".local/share"));
    let npm = if cfg!(windows) {
        data.join("npm-cache")
    } else {
        home.join(".npm")
    };
    let yarn = if cfg!(windows) {
        data.join("Yarn/Cache")
    } else {
        cache.join("yarn")
    };
    let pnpm = home_or("PNPM_HOME", data.join("pnpm"));
    let pip = home_or(
        "PIP_CACHE_DIR",
        if cfg!(windows) {
            data.join("pip/Cache")
        } else {
            cache.join("pip")
        },
    );
    let cargo = home_or("CARGO_HOME", home.join(".cargo"));
    let gradle = home_or("GRADLE_USER_HOME", home.join(".gradle"));
    vec![
        ("npm", home_or("npm_config_cache", npm).join("_cacache")),
        ("Yarn", home_or("YARN_CACHE_FOLDER", yarn).join("v6")),
        ("Yarn", home.join(".yarn/berry/cache")),
        ("pnpm", pnpm.join("store")),
        ("pnpm", cache.join("pnpm")),
        ("pip", pip.join("http-v2")),
        ("pip", pip.join("http")),
        ("pip", pip.join("wheels")),
        ("Cargo", cargo.join("registry/cache")),
        ("Gradle", gradle.join("caches")),
        ("Maven", home.join(".m2/repository")),
    ]
}

/// Provenance is read only when the entire candidate lies outside user exclusions.
pub fn maven_download_scoped(dir: &Path, excluded: &[PathBuf]) -> bool {
    !excluded.iter().any(|e| overlaps(dir, e)) && maven_download(dir)
}

pub fn maven_download(dir: &Path) -> bool {
    let marker = dir.join("_remote.repositories");
    if !fs::symlink_metadata(&marker).is_ok_and(|m| m.is_file() && !link(&m)) {
        return false;
    }
    let Ok(data) = fs::read_to_string(marker) else {
        return false;
    };
    let mut files = std::collections::HashSet::new();
    for line in data
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
    {
        let Some((file, remote)) = line.split_once('>') else {
            return false;
        };
        if remote.trim_end_matches('=').is_empty() {
            return false;
        }
        files.insert(file);
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    !files.is_empty()
        && entries.into_iter().all(|e| {
            let Ok(entry) = e else { return false };
            if !entry.metadata().is_ok_and(|m| m.is_file() && !link(&m)) {
                return false;
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let base = name
                .strip_suffix(".sha1")
                .or_else(|| name.strip_suffix(".md5"))
                .unwrap_or(&name);
            name == "_remote.repositories" || files.contains(base)
        })
}

pub fn environment(dir: &Path) -> bool {
    let cfg = dir.join("pyvenv.cfg");
    fs::symlink_metadata(cfg).is_ok_and(|m| m.is_file() && !link(&m))
        && [("bin", "activate"), ("Scripts", "activate.bat")]
            .into_iter()
            .any(|(folder, script)| {
                let parent = dir.join(folder);
                fs::symlink_metadata(&parent).is_ok_and(|m| m.is_dir() && !link(&m))
                    && fs::symlink_metadata(parent.join(script))
                        .is_ok_and(|m| m.is_file() && !link(&m))
            })
}

pub fn active(dir: &Path) -> bool {
    env::var_os("VIRTUAL_ENV")
        .map(PathBuf::from)
        .is_some_and(|p| overlaps(&p, dir))
}

pub fn overlaps(a: &Path, b: &Path) -> bool {
    fn key(p: &Path) -> PathBuf {
        #[cfg(windows)]
        return PathBuf::from(
            p.to_string_lossy()
                .trim_start_matches(r"\\?\")
                .to_lowercase(),
        );
        #[cfg(not(windows))]
        p.to_owned()
    }
    let (a, b) = (key(a), key(b));
    a.starts_with(&b) || b.starts_with(&a)
}

pub fn protected(path: &Path, exclusions: &[PathBuf]) -> bool {
    exclusions.iter().any(|e| overlaps(e, path)) || active(path)
}
