// SPDX-License-Identifier: MIT
use super::*;
use std::mem::{size_of, MaybeUninit};

// Layouts and flavor values from the macOS SDK sys/proc_info.h. The libc crate does not
// expose these two records. Only the vnode identity and mapped address/length are used.
const PROC_UID_ONLY: u32 = 4;
const PROC_PIDFDVNODEINFO: i32 = 1;
const PROC_PIDREGIONPATHINFO: i32 = 8;

#[repr(C)]
struct VnodeFd {
    openflags: u32,
    status: u32,
    offset: i64,
    kind: i32,
    guardflags: u32,
    vnode: libc::vnode_info,
}

#[repr(C)]
struct Region {
    protection: [u32; 4],
    offset: u64,
    counters: [u32; 14],
    address: u64,
    size: u64,
    vnode: libc::vnode_info_path,
}

pub(super) struct Reader;

fn status() -> io::Error {
    io::Error::last_os_error()
}

fn uid() -> u32 {
    // SAFETY: gets the effective UID of this process and takes no arguments.
    unsafe { libc::geteuid() }
}

fn stamp(info: &libc::proc_bsdinfo) -> Stamp {
    Stamp(info.pbi_start_tvsec, info.pbi_start_tvusec)
}

fn read_bsd(pid: i32) -> Result<libc::proc_bsdinfo, ProbeError> {
    let mut info = MaybeUninit::<libc::proc_bsdinfo>::uninit();
    let size = size_of::<libc::proc_bsdinfo>() as i32;
    // SAFETY: the documented flavor writes a proc_bsdinfo to the provided storage.
    let length = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    if length != size {
        return Err(status().into());
    }
    // SAFETY: accepted the complete structure.
    let info = unsafe { info.assume_init() };
    if info.pbi_uid != uid() {
        return Err(ProbeError::OutOfScope);
    }
    if info.pbi_pid != pid as u32 {
        return Err(ProbeError::Changed);
    }
    Ok(info)
}

fn proc_name(name: &[libc::c_char]) -> Vec<u8> {
    name.iter()
        .take_while(|&&value| value != 0)
        .map(|&value| value as u8)
        .collect()
}

fn vnode(stat: &libc::vinfo_stat, reference: Reference, probe: &mut Probe<'_>) {
    if matches!(stat.vst_mode & libc::S_IFMT, libc::S_IFREG | libc::S_IFDIR) {
        probe.record(
            FileId {
                device: u64::from(stat.vst_dev),
                inode: stat.vst_ino,
            },
            reference,
        );
    }
}

fn descriptors(pid: i32, control: &Control, probe: &mut Probe<'_>) {
    let mut buffer = vec![MaybeUninit::<libc::proc_fdinfo>::uninit(); MAX_REFERENCES + 1];
    let size = (buffer.len() * size_of::<libc::proc_fdinfo>()) as i32;
    // SAFETY: reset this thread’s errno to distinguish an empty list from failure.
    unsafe { *libc::__error() = 0 };
    // SAFETY: the documented flavor writes no more than size bytes into the fd records.
    let bytes = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDLISTFDS,
            0,
            buffer.as_mut_ptr().cast(),
            size,
        )
    };
    if bytes <= 0 {
        let error = status();
        if error.raw_os_error().is_some_and(|errno| errno != 0) {
            probe.gap(error.into());
        }
        return;
    }
    let bytes = bytes as usize;
    let record = size_of::<libc::proc_fdinfo>();
    if bytes > size as usize || !bytes.is_multiple_of(record) {
        probe.gap(ProbeError::Incomplete);
        return;
    }
    let count = bytes / record;
    if count > MAX_REFERENCES {
        probe.gap(ProbeError::Incomplete);
    }
    for fd in buffer.iter().take(count.min(MAX_REFERENCES)) {
        if control.check().is_err() {
            probe.gap(ProbeError::Incomplete);
            return;
        }
        // SAFETY: these entries are within the complete records written by the call.
        let fd = unsafe { fd.assume_init_ref() };
        if fd.proc_fdtype != libc::PROX_FDTYPE_VNODE as u32 {
            continue;
        }
        let mut info = MaybeUninit::<VnodeFd>::uninit();
        let size = size_of::<VnodeFd>() as i32;
        // SAFETY: the documented vnode flavor writes at most size bytes into VnodeFd.
        let length = unsafe {
            libc::proc_pidfdinfo(
                pid,
                fd.proc_fd,
                PROC_PIDFDVNODEINFO,
                info.as_mut_ptr().cast(),
                size,
            )
        };
        if length != size {
            let error = status();
            if error.raw_os_error() == Some(libc::EBADF) {
                probe.gap(ProbeError::Changed);
            } else {
                probe.gap(error.into());
            }
            continue;
        }
        // SAFETY: accepted a complete SDK record.
        vnode(
            &unsafe { info.assume_init() }.vnode.vi_stat,
            Reference::OpenHandle,
            probe,
        );
    }
}

fn mappings(pid: i32, control: &Control, probe: &mut Probe<'_>) {
    let mut address = 0;
    for _ in 0..MAX_REFERENCES {
        if control.check().is_err() {
            break;
        }
        let mut info = MaybeUninit::<Region>::uninit();
        let size = size_of::<Region>() as i32;
        // SAFETY: the region+path flavor writes at most size bytes into the SDK layout.
        let length = unsafe {
            libc::proc_pidinfo(
                pid,
                PROC_PIDREGIONPATHINFO,
                address,
                info.as_mut_ptr().cast(),
                size,
            )
        };
        if length != size {
            let error = status();
            if error.raw_os_error() != Some(libc::EINVAL) {
                probe.gap(error.into());
            }
            return;
        }
        // SAFETY: accepted a complete SDK record.
        let info = unsafe { info.assume_init() };
        let Some(next) = info
            .address
            .checked_add(info.size)
            .filter(|&next| next > address)
        else {
            break;
        };
        address = next;
        vnode(&info.vnode.vip_vi.vi_stat, Reference::MappedFile, probe);
    }
    probe.gap(ProbeError::Incomplete);
}

impl Inspector for Reader {
    type Handle = ();
    const LOCK_OBSERVATION: bool = false;

    fn pids(&self, control: &Control) -> Result<(Vec<i32>, bool), Error> {
        control.check()?;
        let mut pids = vec![0_i32; MAX_PROCESSES + 1];
        let size = (pids.len() * size_of::<i32>()) as i32;
        // SAFETY: proc_listpids writes at most size bytes into the pid array.
        let length =
            unsafe { libc::proc_listpids(PROC_UID_ONLY, uid(), pids.as_mut_ptr().cast(), size) };
        if length <= 0 || length > size || length % (size_of::<i32>() as i32) != 0 {
            return Err(if status().kind() == io::ErrorKind::PermissionDenied {
                Error::PermissionDenied
            } else {
                Error::Unavailable
            });
        }
        let count = length as usize / size_of::<i32>();
        pids.truncate(count.min(MAX_PROCESSES));
        pids.retain(|&pid| pid > 0);
        Ok((pids, count > MAX_PROCESSES))
    }

    fn identify(&self, pid: i32) -> Result<(Process, Self::Handle), ProbeError> {
        let info = read_bsd(pid)?;
        let mut name = proc_name(&info.pbi_name);
        if name.is_empty() {
            name = proc_name(&info.pbi_comm);
        }
        Ok((
            Process {
                stamp: stamp(&info),
                name: display_name(&String::from_utf8_lossy(&name)),
                uid: info.pbi_uid,
            },
            (),
        ))
    }

    fn inspect(&self, pid: i32, _: &(), control: &Control, probe: &mut Probe<'_>) {
        descriptors(pid, control, probe);
        mappings(pid, control, probe);
    }

    fn validate(&self, pid: i32, _: &()) -> Result<Stamp, ProbeError> {
        Ok(stamp(&read_bsd(pid)?))
    }
}
