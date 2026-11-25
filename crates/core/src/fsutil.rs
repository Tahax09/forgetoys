// SPDX-License-Identifier: MIT
//! No-clobber filesystem primitives shared by Batch Rename and Image Resizer.

use std::{
    ffi::CString,
    fs::{File, OpenOptions},
    io::{self, Write},
    os::unix::ffi::OsStrExt,
    path::Path,
};

fn c_path(path: &Path) -> io::Result<CString> {
    CString::new(path.as_os_str().as_bytes())
        .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))
}

/// Renames `from` to `to` atomically, failing with `AlreadyExists` instead of replacing.
/// macOS uses `renamex_np(RENAME_EXCL)`; Linux uses `renameat2(RENAME_NOREPLACE)` and, where
/// the filesystem lacks it, a hard link plus unlink for regular files. Other cases fail with
/// `Unsupported` rather than risk replacing data.
pub fn rename_noreplace(from: &Path, to: &Path) -> io::Result<()> {
    let (source, target) = (c_path(from)?, c_path(to)?);
    #[cfg(target_os = "macos")]
    {
        // SAFETY: both pointers are valid NUL-terminated strings for the duration of the call.
        let result =
            unsafe { libc::renamex_np(source.as_ptr(), target.as_ptr(), libc::RENAME_EXCL) };
        if result == 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        return match error.raw_os_error() {
            Some(libc::ENOTSUP) | Some(libc::EINVAL) => Err(io::ErrorKind::Unsupported.into()),
            _ => Err(error),
        };
    }
    #[cfg(target_os = "linux")]
    {
        // SAFETY: both pointers are valid NUL-terminated strings; AT_FDCWD resolves relative to
        // the working directory but callers pass absolute paths.
        let result = unsafe {
            libc::renameat2(
                libc::AT_FDCWD,
                source.as_ptr(),
                libc::AT_FDCWD,
                target.as_ptr(),
                libc::RENAME_NOREPLACE,
            )
        };
        if result == 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        return match error.raw_os_error() {
            Some(libc::EINVAL) | Some(libc::ENOSYS) | Some(libc::ENOTSUP) => {
                let meta = std::fs::symlink_metadata(from)?;
                if !meta.file_type().is_file() {
                    return Err(io::ErrorKind::Unsupported.into());
                }
                // link(2) never replaces an existing name.
                std::fs::hard_link(from, to).map_err(|e| match e.raw_os_error() {
                    Some(libc::EPERM) | Some(libc::EXDEV) => io::ErrorKind::Unsupported.into(),
                    _ => e,
                })?;
                std::fs::remove_file(from)
            }
            _ => Err(error),
        };
    }
    #[allow(unreachable_code)]
    {
        let _ = (source, target);
        Err(io::ErrorKind::Unsupported.into())
    }
}

/// Creates `path` exclusively (never replacing), writes `bytes`, and flushes the file and its
/// directory entry to stable storage.
pub fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = create_new(path)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    if let Err(error) = written {
        let _ = std::fs::remove_file(path);
        return Err(error);
    }
    sync_parent(path);
    Ok(())
}

/// Opens a new file with owner-only permissions, failing if any entry already has the name.
pub fn create_new(path: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)
}

/// Best-effort fsync of the directory containing `path` so a new name survives a crash.
pub fn sync_parent(path: &Path) {
    if let Some(parent) = path.parent() {
        if let Ok(dir) = File::open(parent) {
            let _ = dir.sync_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rename_never_replaces_and_write_new_is_exclusive() {
        let dir = std::env::temp_dir().join(format!("ldu-fsutil-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a"), dir.join("b"));
        write_new(&a, b"a").unwrap();
        write_new(&b, b"b").unwrap();
        assert_eq!(
            write_new(&a, b"x").unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(
            rename_noreplace(&a, &b).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(std::fs::read(&b).unwrap(), b"b");
        rename_noreplace(&a, &dir.join("c")).unwrap();
        assert!(!a.exists());
        // Symlinks are never followed when creating files.
        std::os::unix::fs::symlink(&b, dir.join("link")).unwrap();
        assert!(create_new(&dir.join("link")).is_err());
        assert_eq!(std::fs::read(&b).unwrap(), b"b");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
