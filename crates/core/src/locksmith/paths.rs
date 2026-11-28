// SPDX-License-Identifier: MIT
use super::*;
use std::{
    ffi::{CStr, CString, OsStr},
    fs::File,
    mem::MaybeUninit,
    os::{
        fd::{AsRawFd, FromRawFd, RawFd},
        unix::ffi::OsStrExt,
    },
    path::{Component, Path},
    ptr::NonNull,
};

#[cfg(target_os = "macos")]
fn device(stat: &libc::stat) -> u64 {
    u64::from(stat.st_dev as u32)
}
#[cfg(target_os = "linux")]
fn device(stat: &libc::stat) -> u64 {
    stat.st_dev
}

fn identity(stat: &libc::stat) -> FileId {
    FileId {
        device: device(stat),
        inode: stat.st_ino,
    }
}

fn entry(parent: RawFd, name: &CStr) -> io::Result<libc::stat> {
    let mut stat = MaybeUninit::uninit();
    // SAFETY: name is a valid C string and stat is writable storage for one struct.
    if unsafe {
        libc::fstatat(
            parent,
            name.as_ptr(),
            stat.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    } == 0
    {
        // SAFETY: fstatat succeeded.
        Ok(unsafe { stat.assume_init() })
    } else {
        Err(io::Error::last_os_error())
    }
}

fn open_dir(parent: RawFd, name: &CStr) -> io::Result<File> {
    // SAFETY: the live parent fd and C path remain valid during the call.
    let fd = unsafe {
        libc::openat(
            parent,
            name.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: successful openat returned a newly owned descriptor.
    Ok(unsafe { File::from_raw_fd(fd) })
}

struct Directory {
    inner: NonNull<libc::DIR>,
    fd: RawFd,
}

impl Directory {
    fn from_file(file: File) -> io::Result<Self> {
        let fd = file.as_raw_fd();
        // SAFETY: the valid descriptor is transferred to the stream only on success.
        let inner =
            NonNull::new(unsafe { libc::fdopendir(fd) }).ok_or_else(io::Error::last_os_error)?;
        std::mem::forget(file);
        Ok(Self { inner, fd })
    }

    fn next(&mut self) -> io::Result<Option<&CStr>> {
        // SAFETY: errno points to the live thread-local cell. readdir owns the stream and leaves
        // returned storage valid until the next call for this stream.
        unsafe {
            #[cfg(target_os = "macos")]
            let errno = libc::__error();
            #[cfg(target_os = "linux")]
            let errno = libc::__errno_location();
            *errno = 0;
            let item = libc::readdir(self.inner.as_ptr());
            if item.is_null() {
                return if *errno == 0 {
                    Ok(None)
                } else {
                    Err(io::Error::last_os_error())
                };
            }
            Ok(Some(CStr::from_ptr((*item).d_name.as_ptr())))
        }
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        // SAFETY: the stream owns its descriptor and is closed once.
        unsafe { libc::closedir(self.inner.as_ptr()) };
    }
}

struct Collector<'a> {
    targets: BTreeMap<FileId, Target>,
    coverage: Coverage,
    entries: usize,
    control: &'a Control,
}

impl Collector<'_> {
    fn root(&mut self, path: &Path) -> io::Result<()> {
        if path.as_os_str().as_bytes().len() > 4096 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut components = path.components().peekable();
        if components.next() != Some(Component::RootDir) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut dir = File::open("/")?;
        if components.peek().is_none() {
            return self.item(dir.as_raw_fd(), c".", "", 0, None);
        }
        for _ in 0..128 {
            let Some(Component::Normal(name)) = components.next() else {
                return Err(io::ErrorKind::InvalidInput.into());
            };
            let name = CString::new(name.as_bytes()).map_err(|_| io::ErrorKind::InvalidInput)?;
            if components.peek().is_none() {
                return self.item(dir.as_raw_fd(), &name, "", 0, None);
            }
            dir = open_dir(dir.as_raw_fd(), &name)?;
        }
        Err(io::ErrorKind::InvalidInput.into())
    }

    fn item(
        &mut self,
        parent: RawFd,
        name: &CStr,
        label: &str,
        depth: usize,
        root: Option<u64>,
    ) -> io::Result<()> {
        if self.control.check().is_err() {
            return Ok(());
        }
        if self.entries >= MAX_ENTRIES || self.targets.len() >= MAX_TARGETS {
            self.coverage.selection_limited = true;
            return Ok(());
        }
        self.entries += 1;
        let stat = entry(parent, name)?;
        let kind = stat.st_mode & libc::S_IFMT;
        let id = identity(&stat);
        if !matches!(kind, libc::S_IFREG | libc::S_IFDIR)
            || root.is_some_and(|dev| dev != id.device)
        {
            self.coverage.skipped_items += 1;
            return Ok(());
        }
        if self.targets.contains_key(&id) {
            return Ok(());
        }
        let leaf = OsStr::from_bytes(name.to_bytes()).to_string_lossy();
        let label = match (label, leaf.as_ref()) {
            ("", ".") => "Filesystem root".to_owned(),
            ("", _) => leaf.into_owned(),
            _ => format!("{label}/{leaf}"),
        };
        let number = self.targets.len();
        self.targets.insert(
            id,
            Target {
                number,
                name: display_name(&label),
            },
        );

        if kind != libc::S_IFDIR {
            return Ok(());
        }
        if depth == MAX_DEPTH {
            self.coverage.selection_limited = true;
            return Ok(());
        }
        let directory = open_dir(parent, name)?;
        let current = entry(directory.as_raw_fd(), c".")?;
        if identity(&current) != id {
            self.coverage.skipped_items += 1;
            return Ok(());
        }
        let mut directory = Directory::from_file(directory)?;
        while self.entries < MAX_ENTRIES
            && self.targets.len() < MAX_TARGETS
            && self.control.check().is_ok()
        {
            let fd = directory.fd;
            let Some(child) = directory.next()? else {
                return Ok(());
            };
            if child == c"." || child == c".." {
                continue;
            }
            if self
                .item(fd, child, &label, depth + 1, Some(id.device))
                .is_err()
            {
                self.coverage.inaccessible_items += 1;
            }
        }
        if self.control.check().is_ok() {
            self.coverage.selection_limited = true;
        }
        Ok(())
    }
}

pub(super) fn collect(
    selection: &[PathBuf],
    control: &Control,
) -> Result<(BTreeMap<FileId, Target>, Coverage), Error> {
    let mut reader = Collector {
        targets: BTreeMap::new(),
        coverage: Coverage::default(),
        entries: 0,
        control,
    };
    for path in selection {
        if control.check().is_err() {
            break;
        }
        if reader.root(path).is_err() {
            reader.coverage.inaccessible_items += 1;
        }
    }
    match control.check() {
        Ok(()) => {}
        Err(Error::TimedOut) => reader.coverage.timed_out = true,
        Err(error) => return Err(error),
    }
    reader.coverage.targets = reader.targets.len();
    Ok((reader.targets, reader.coverage))
}
