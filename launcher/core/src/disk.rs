use std::fs;
use std::path::Path;

use crate::{Context, Result, known};

/// Refuse to start work that `folder`'s disk has no room for.
pub fn ensure_room(folder: &Path, needed: u64) -> Result<()> {
    // Leave something for the system and for what the database writes meanwhile...
    let needed = needed + 200 * 1024 * 1024;

    match free(folder) {
        Some(free) if free < needed => known(
            "There is not enough disk space. {} MB is needed and {} MB is free.",
            [megabytes(needed), megabytes(free)],
        ),
        _ => Ok(()),
    }
}

/// The size of every file below `folder`, or 0 when it doesn't exist.
pub fn size(folder: &Path) -> Result<u64> {
    if !folder.exists() {
        return Ok(0);
    }

    let mut total = 0;
    for entry in fs::read_dir(folder).context(format!("{} cannot be read", folder.display()))? {
        let entry = entry.context(format!("{} cannot be read", folder.display()))?;
        let kind = entry.file_type().context("A file cannot be read")?;
        if kind.is_dir() {
            total += size(&entry.path())?;
        } else if kind.is_file() {
            // A running database can remove a temporary file at any moment...
            total += entry.metadata().map_or(0, |file| file.len());
        }
    }

    Ok(total)
}

fn megabytes(bytes: u64) -> String {
    bytes.div_ceil(1024 * 1024).to_string()
}

#[cfg(windows)]
fn free(folder: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null_mut;

    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let path: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0;
    // SAFETY: the path ends with a zero, and the unused results may be null.
    let found = unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, null_mut(), null_mut()) };

    (found != 0).then_some(free)
}

#[cfg(unix)]
#[allow(clippy::unnecessary_cast)] // The sizes of these fields differ between macOS and Linux.
fn free(folder: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;

    let path = std::ffi::CString::new(folder.as_os_str().as_bytes()).ok()?;
    // SAFETY: the structure only holds integers, and the path ends with a zero.
    unsafe {
        let mut disk: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(path.as_ptr(), &mut disk) == 0).then(|| disk.f_bavail as u64 * disk.f_frsize as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn impossible_sizes_are_refused() {
        let folder = tempfile::tempdir().unwrap();

        assert!(free(folder.path()).unwrap() > 0);
        assert!(ensure_room(folder.path(), u64::MAX / 2).is_err());
    }
}
