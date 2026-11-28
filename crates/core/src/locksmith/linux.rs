// SPDX-License-Identifier: MIT
use super::*;
use std::{
    collections::BTreeSet,
    ffi::CStr,
    fs::{self, File},
    io::Read,
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::fs::MetadataExt,
    },
    path::Path,
};

const MAX_MAP_BYTES: usize = 512 * 1024;
const MAX_FDINFO_BYTES: usize = 16 * 1024;

pub(super) struct Reader;

fn allowed_uid() -> u32 {
    // SAFETY: queries the effective UID of this process and takes no arguments.
    unsafe { libc::geteuid() }
}

fn open_at(parent: &File, name: &CStr) -> io::Result<File> {
    // SAFETY: parent is live and name is a NUL-terminated internal procfs name.
    let fd = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            name.as_ptr(),
            libc::O_RDONLY | libc::O_CLOEXEC | libc::O_NOFOLLOW,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a successful openat returns a new, owned descriptor.
    Ok(File::from(unsafe { OwnedFd::from_raw_fd(fd) }))
}

fn read(file: File, max: usize) -> io::Result<(Vec<u8>, bool)> {
    let mut bytes = Vec::new();
    file.take((max + 1) as u64).read_to_end(&mut bytes)?;
    let limited = bytes.len() > max;
    bytes.truncate(max);
    Ok((bytes, limited))
}

fn stat(process: &File) -> Result<(String, Stamp), ProbeError> {
    let (bytes, limited) = read(open_at(process, c"stat")?, 4096)?;
    if limited {
        return Err(ProbeError::Incomplete);
    }
    parse_process(&bytes, process.metadata()?.ino()).ok_or(ProbeError::Incomplete)
}

fn parse_process(bytes: &[u8], inode: u64) -> Option<(String, Stamp)> {
    let left = bytes.iter().position(|&byte| byte == b'(')?;
    let right = bytes.iter().rposition(|&byte| byte == b')')?;
    let comm = bytes.get(left + 1..right)?;
    // The suffix starts at field 3 (state); process starttime is field 22.
    let start = std::str::from_utf8(bytes.get(right + 1..)?)
        .ok()?
        .split_whitespace()
        .nth(19)?
        .parse()
        .ok()?;
    Some((
        display_name(&String::from_utf8_lossy(comm)),
        Stamp(inode, start),
    ))
}

fn device(major: &str, minor: &str) -> Option<u64> {
    let major = u32::from_str_radix(major, 16).ok()?;
    let minor = u32::from_str_radix(minor, 16).ok()?;
    Some(libc::makedev(major, minor))
}

fn map_id(line: &[u8]) -> Option<FileId> {
    let mut fields = line
        .split(|byte| byte.is_ascii_whitespace())
        .filter(|field| !field.is_empty());
    let pair = std::str::from_utf8(fields.nth(3)?).ok()?;
    let (major, minor) = pair.split_once(':')?;
    let inode = std::str::from_utf8(fields.next()?).ok()?.parse().ok()?;
    (inode != 0).then_some(FileId {
        device: device(major, minor)?,
        inode,
    })
}

#[derive(Eq, Ord, PartialEq, PartialOrd)]
struct LockRange {
    kind: u8,
    write: bool,
    start: u64,
    end: u64,
}

fn lock_range(line: &[u8], pid: i32, id: FileId) -> Option<LockRange> {
    let mut fields = std::str::from_utf8(line).ok()?.split_whitespace();
    if fields.next()? != "lock:" {
        return None;
    }
    let _index = fields.next()?;
    let kind = match fields.next()? {
        "FLOCK" => 1,
        "POSIX" => 2,
        _ => return None,
    };
    if fields.next()? != "ADVISORY" {
        return None;
    }
    let write = match fields.next()? {
        "WRITE" => true,
        "READ" => false,
        _ => return None,
    };
    if fields.next()?.parse::<i32>().ok()? != pid {
        return None;
    }
    let mut lock_id = fields.next()?.split(':');
    if device(lock_id.next()?, lock_id.next()?)? != id.device
        || lock_id.next()?.parse::<u64>().ok()? != id.inode
        || lock_id.next().is_some()
    {
        return None;
    }
    let start = fields.next()?.parse().ok()?;
    let end = match fields.next()? {
        "EOF" => u64::MAX,
        value => value.parse().ok()?,
    };
    Some(LockRange {
        kind,
        write,
        start,
        end,
    })
}

fn complete_lines(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes
        .split_inclusive(|&byte| byte == b'\n')
        .filter(|line| line.last() == Some(&b'\n'))
}

fn descriptors(pid: i32, dir: &Path, control: &Control, probe: &mut Probe<'_>) -> io::Result<()> {
    let mut locks = BTreeSet::new();
    for (index, item) in fs::read_dir(dir.join("fd"))?.enumerate() {
        if index == MAX_REFERENCES || control.check().is_err() {
            probe.gap(ProbeError::Incomplete);
            break;
        }
        let item = item?;
        let path = item.path();
        let meta = match fs::metadata(&path) {
            Ok(meta) => meta,
            Err(error) => {
                probe.gap(error.into());
                continue;
            }
        };
        if !meta.is_file() && !meta.is_dir() {
            continue;
        }
        let id = FileId {
            device: meta.dev(),
            inode: meta.ino(),
        };
        if !probe.targets.contains_key(&id) {
            continue;
        }
        probe.record(id, Reference::OpenHandle);
        let info = File::open(dir.join("fdinfo").join(item.file_name()))
            .and_then(|file| read(file, MAX_FDINFO_BYTES));
        let (info, limited) = match info {
            Ok(info) => info,
            Err(error) => {
                probe.gap(error.into());
                continue;
            }
        };
        if limited {
            probe.gap(ProbeError::Incomplete);
        }
        for line in complete_lines(&info) {
            if locks.len() == MAX_REFERENCES {
                probe.gap(ProbeError::Incomplete);
                break;
            }
            if let Some(range) = lock_range(line, pid, id) {
                if locks.insert((id, range)) {
                    probe.record(id, Reference::AdvisoryLock);
                }
            }
        }
    }
    Ok(())
}

fn mappings(process: &File, control: &Control, probe: &mut Probe<'_>) -> io::Result<()> {
    let (bytes, limited) = read(open_at(process, c"maps")?, MAX_MAP_BYTES)?;
    if limited {
        probe.gap(ProbeError::Incomplete);
    }
    for (index, line) in complete_lines(&bytes).enumerate() {
        if index == MAX_REFERENCES || control.check().is_err() {
            probe.gap(ProbeError::Incomplete);
            break;
        }
        if let Some(id) = map_id(line) {
            probe.record(id, Reference::MappedFile);
        }
    }
    Ok(())
}

impl Inspector for Reader {
    type Handle = File;
    const LOCK_OBSERVATION: bool = true;

    fn pids(&self, control: &Control) -> Result<(Vec<i32>, bool), Error> {
        let mut pids = Vec::new();
        let dir = fs::read_dir("/proc").map_err(|error| {
            if error.kind() == io::ErrorKind::PermissionDenied {
                Error::PermissionDenied
            } else {
                Error::Unavailable
            }
        })?;
        let mut limited = false;
        for entry in dir {
            match control.check() {
                Ok(()) => {}
                Err(Error::TimedOut) => {
                    limited = true;
                    break;
                }
                Err(error) => return Err(error),
            }
            let Ok(entry) = entry else {
                limited = true;
                continue;
            };
            let name = entry.file_name();
            let Some(pid) = name
                .to_str()
                .and_then(|name| name.parse::<i32>().ok())
                .filter(|&pid| pid > 0)
            else {
                continue;
            };
            if pids.len() == MAX_PROCESSES {
                limited = true;
                break;
            }
            pids.push(pid);
        }
        Ok((pids, limited))
    }

    fn identify(&self, pid: i32) -> Result<(Process, File), ProbeError> {
        let process = File::open(format!("/proc/{pid}"))?;
        let uid = process.metadata()?.uid();
        if uid != allowed_uid() {
            return Err(ProbeError::OutOfScope);
        }
        let (name, stamp) = stat(&process)?;
        Ok((Process { stamp, name, uid }, process))
    }

    fn inspect(&self, pid: i32, process: &File, control: &Control, probe: &mut Probe<'_>) {
        if let Err(error) = descriptors(pid, Path::new(&format!("/proc/{pid}")), control, probe) {
            probe.gap(error.into());
        }
        if control.check().is_ok() {
            if let Err(error) = mappings(process, control, probe) {
                probe.gap(error.into());
            }
        }
    }

    fn validate(&self, _: i32, process: &File) -> Result<Stamp, ProbeError> {
        if process.metadata()?.uid() != allowed_uid() {
            return Err(ProbeError::Changed);
        }
        Ok(stat(process)?.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernel_identity_fields_are_exact() {
        let id = FileId {
            device: libc::makedev(8, 10),
            inode: 432,
        };
        assert_eq!(
            map_id(b"720000-721000 r--p 0000 08:0a 432 /any name"),
            Some(id)
        );
        assert_eq!(map_id(b"720000-721000 r--p 0000 00:00 0 [heap]"), None);
        assert!(lock_range(b"lock: 1: FLOCK ADVISORY WRITE 14 08:0a:432 0 EOF", 14, id).is_some());
        assert!(lock_range(b"lock: 1: POSIX ADVISORY READ 14 08:0a:432 0 12", 14, id).is_some());
        assert!(lock_range(b"lock: 1: OFDLCK ADVISORY WRITE -1 08:0a:432 0 EOF", 14, id).is_none());
        assert!(lock_range(b"lock: 1: FLOCK ADVISORY WRITE 15 08:0a:432 0 EOF", 14, id).is_none());
        assert!(lock_range(b"lock: 1: FLOCK ADVISORY WRITE 14 08:0b:432 0 EOF", 14, id).is_none());
        let stat = b"10 (name ) with parens) S 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1234\n";
        assert_eq!(
            parse_process(stat, 500),
            Some(("name ) with parens".into(), Stamp(500, 1234)))
        );
    }
}
