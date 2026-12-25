//! Read-only filesystem capacity; never a prediction of reclaimable bytes.
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Component, Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Volume {
    pub label: String,
    pub available: Option<u64>,
    pub total: Option<u64>,
}

/// Measure one row per identified filesystem. Pass only already-authorized scan roots
/// or discovered paths; this routine neither traverses nor enumerates directory contents.
/// Missing paths, unsupported volume types and metadata errors remain unknown.
/// Do not sum these values: filesystems may share physical allocation pools.
pub fn measure(paths: impl IntoIterator<Item = PathBuf>) -> Vec<Volume> {
    let mut rows = BTreeMap::new();
    for input in paths {
        let identity = resolve(&input);
        match identity {
            Ok((key, label, path)) => {
                rows.entry((true, key)).or_insert_with(|| {
                    let stats = fs2::statvfs(&path).ok();
                    let available = stats.as_ref().map(|value| value.available_space());
                    let total = stats.as_ref().map(|value| value.total_space());
                    Volume {
                        label,
                        available,
                        total,
                    }
                });
            }
            Err(_) => {
                rows.entry((false, input.clone()))
                    .or_insert_with(|| Volume {
                        label: input.display().to_string(),
                        available: None,
                        total: None,
                    });
            }
        }
    }
    let mut results: Vec<_> = rows.into_values().collect();
    results.sort_by(|a, b| a.label.cmp(&b.label));
    results
}

// Check ancestors starting at the root before reading anything below them.
fn resolve(input: &Path) -> io::Result<(PathBuf, String, PathBuf)> {
    if input.components().any(|c| c == Component::ParentDir) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "parent component",
        ));
    }
    let path = std::path::absolute(input)?;
    let ancestors: Vec<_> = path.ancestors().collect();
    let mut entries = Vec::new();
    for entry in ancestors.into_iter().rev() {
        let metadata = fs::symlink_metadata(entry)?;
        if crate::link(&metadata) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "linked path"));
        }
        entries.push((entry.to_owned(), metadata));
    }
    identify(&path, &entries)
}

#[cfg(unix)]
fn identify(
    path: &Path,
    entries: &[(PathBuf, fs::Metadata)],
) -> io::Result<(PathBuf, String, PathBuf)> {
    use std::os::unix::fs::MetadataExt;
    // MetadataExt::dev returns the device containing each file. Group by that identity,
    // not equal free-space values or names; name the closest filesystem root.
    let device = entries.last().ok_or(io::ErrorKind::NotFound)?.1.dev();
    let label = entries
        .iter()
        .rev()
        .take_while(|(_, metadata)| metadata.dev() == device)
        .last()
        .ok_or(io::ErrorKind::NotFound)?
        .0
        .display()
        .to_string();
    Ok((PathBuf::from(device.to_string()), label, path.to_owned()))
}

#[cfg(windows)]
fn identify(path: &Path, _: &[(PathBuf, fs::Metadata)]) -> io::Result<(PathBuf, String, PathBuf)> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    #[link(name = "kernel32")]
    extern "system" {
        fn GetVolumePathNameW(file: *const u16, volume: *mut u16, length: u32) -> i32;
        fn GetVolumeNameForVolumeMountPointW(mount: *const u16, name: *mut u16, length: u32)
            -> i32;
    }
    let mut input: Vec<u16> = path.as_os_str().encode_wide().collect();
    if input.contains(&0) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "embedded NUL"));
    }
    input.push(0);
    let mut mount = vec![0u16; 32768];
    let mut name = vec![0u16; 128];
    // Microsoft APIs return a volume root and a volume GUID. Buffers are writable,
    // NUL-terminated inputs are live for the duration of both synchronous calls.
    if unsafe { GetVolumePathNameW(input.as_ptr(), mount.as_mut_ptr(), mount.len() as u32) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if unsafe {
        GetVolumeNameForVolumeMountPointW(mount.as_ptr(), name.as_mut_ptr(), name.len() as u32)
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let decode = |buffer: &[u16]| -> io::Result<std::ffi::OsString> {
        let end = buffer
            .iter()
            .position(|v| *v == 0)
            .ok_or(io::ErrorKind::InvalidData)?;
        Ok(std::ffi::OsString::from_wide(&buffer[..end]))
    };
    let root = PathBuf::from(decode(&mount)?);
    let key = PathBuf::from(decode(&name)?);
    Ok((key, root.display().to_string(), root))
}
