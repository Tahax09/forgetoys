// SPDX-License-Identifier: MIT
//! A bounded, read-only snapshot of observable file references.
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod paths;
#[cfg(target_os = "linux")]
use linux as native;
#[cfg(target_os = "macos")]
use macos as native;

use serde::Serialize;
use std::{
    collections::BTreeMap,
    io,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub const MAX_SELECTION: usize = 32;
pub const MAX_TARGETS: usize = 1024;
pub const MAX_ENTRIES: usize = 2048;
pub const MAX_DEPTH: usize = 4;
pub const SCAN_TIME: Duration = Duration::from_secs(4);
const MAX_PROCESSES: usize = 1024;
const MAX_REFERENCES: usize = 4096;
const MAX_ROWS: usize = 512;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct FileId {
    device: u64,
    inode: u64,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reference {
    OpenHandle,
    MappedFile,
    AdvisoryLock,
}

#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub target: usize,
    pub file: String,
    pub pid: i32,
    pub process: String,
    pub uid: u32,
    pub reference: Reference,
    pub count: u32,
}

#[derive(Clone, Default, Debug, Serialize)]
pub struct Coverage {
    pub targets: usize,
    pub skipped_items: usize,
    pub inaccessible_items: usize,
    pub selection_limited: bool,
    pub processes_checked: usize,
    pub restricted_processes: usize,
    pub changed_processes: usize,
    pub incomplete_processes: usize,
    pub process_limit: bool,
    pub result_limit: bool,
    pub timed_out: bool,
    pub lock_observation: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub rows: Vec<Row>,
    pub coverage: Coverage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Error {
    MissingSelection,
    TooManyItems,
    Unavailable,
    PermissionDenied,
    Cancelled,
    TimedOut,
    Busy,
}

pub struct Control {
    cancelled: AtomicBool,
    deadline: Instant,
}

impl Control {
    pub fn new(limit: Duration) -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            deadline: Instant::now() + limit,
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn check(&self) -> Result<(), Error> {
        if self.cancelled.load(Ordering::Acquire) {
            Err(Error::Cancelled)
        } else if Instant::now() >= self.deadline {
            Err(Error::TimedOut)
        } else {
            Ok(())
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Stamp(u64, u64);

struct Process {
    stamp: Stamp,
    name: String,
    uid: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ProbeError {
    OutOfScope,
    Restricted,
    Changed,
    Incomplete,
}

impl From<io::Error> for ProbeError {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::PermissionDenied => Self::Restricted,
            io::ErrorKind::NotFound => Self::Changed,
            _ if error.raw_os_error() == Some(libc::ESRCH) => Self::Changed,
            _ => Self::Incomplete,
        }
    }
}

struct Target {
    number: usize,
    name: String,
}

struct Probe<'a> {
    targets: &'a BTreeMap<FileId, Target>,
    hits: BTreeMap<(FileId, Reference), u32>,
    restricted: bool,
    changed: bool,
    incomplete: bool,
}

impl Probe<'_> {
    fn record(&mut self, id: FileId, reference: Reference) {
        if self.targets.contains_key(&id) {
            *self.hits.entry((id, reference)).or_default() += 1;
        }
    }

    fn gap(&mut self, error: ProbeError) {
        match error {
            ProbeError::Restricted => self.restricted = true,
            ProbeError::Changed => self.changed = true,
            ProbeError::Incomplete => self.incomplete = true,
            ProbeError::OutOfScope => {}
        }
    }
}

trait Inspector {
    type Handle;
    const LOCK_OBSERVATION: bool;
    fn pids(&self, control: &Control) -> Result<(Vec<i32>, bool), Error>;
    fn identify(&self, pid: i32) -> Result<(Process, Self::Handle), ProbeError>;
    fn inspect(&self, pid: i32, handle: &Self::Handle, control: &Control, probe: &mut Probe<'_>);
    fn validate(&self, pid: i32, handle: &Self::Handle) -> Result<Stamp, ProbeError>;
}

fn summarize(coverage: &mut Coverage, error: ProbeError) {
    match error {
        ProbeError::Restricted => coverage.restricted_processes += 1,
        ProbeError::Changed => coverage.changed_processes += 1,
        ProbeError::Incomplete => coverage.incomplete_processes += 1,
        ProbeError::OutOfScope => {}
    }
}

fn report<I: Inspector>(
    inspector: &I,
    targets: &BTreeMap<FileId, Target>,
    coverage: Coverage,
    control: &Control,
) -> Result<Report, Error> {
    let mut report = Report {
        rows: Vec::new(),
        coverage,
    };
    report.coverage.lock_observation = I::LOCK_OBSERVATION;
    if targets.is_empty() || report.coverage.timed_out {
        return Ok(report);
    }
    let (mut pids, limited) = inspector.pids(control)?;
    report.coverage.process_limit = limited;
    pids.sort_unstable();
    pids.dedup();
    for pid in pids {
        match control.check() {
            Ok(()) => {}
            Err(Error::TimedOut) => {
                report.coverage.timed_out = true;
                break;
            }
            Err(error) => return Err(error),
        }
        let (process, handle) = match inspector.identify(pid) {
            Ok(process) => process,
            Err(error) => {
                summarize(&mut report.coverage, error);
                continue;
            }
        };
        report.coverage.processes_checked += 1;
        let mut probe = Probe {
            targets,
            hits: BTreeMap::new(),
            restricted: false,
            changed: false,
            incomplete: false,
        };
        inspector.inspect(pid, &handle, control, &mut probe);
        match inspector.validate(pid, &handle) {
            Ok(stamp) if stamp == process.stamp => {}
            Ok(_) => {
                summarize(&mut report.coverage, ProbeError::Changed);
                continue;
            }
            Err(error) => {
                summarize(&mut report.coverage, error);
                continue;
            }
        }
        report.coverage.restricted_processes += usize::from(probe.restricted);
        report.coverage.changed_processes += usize::from(probe.changed);
        report.coverage.incomplete_processes += usize::from(probe.incomplete);
        for ((id, reference), count) in probe.hits {
            if report.rows.len() == MAX_ROWS {
                report.coverage.result_limit = true;
                break;
            }
            let target = &targets[&id];
            report.rows.push(Row {
                target: target.number,
                file: target.name.clone(),
                pid,
                process: process.name.clone(),
                uid: process.uid,
                reference,
                count,
            });
        }
        if report.coverage.result_limit {
            break;
        }
    }
    match control.check() {
        Ok(()) => {}
        Err(Error::TimedOut) => report.coverage.timed_out = true,
        Err(error) => return Err(error),
    }
    Ok(report)
}

pub fn scan(selection: &[PathBuf], control: &Control) -> Result<Report, Error> {
    control.check()?;
    if selection.is_empty() {
        return Err(Error::MissingSelection);
    }
    if selection.len() > MAX_SELECTION {
        return Err(Error::TooManyItems);
    }
    let (targets, coverage) = paths::collect(selection, control)?;
    report(&native::Reader, &targets, coverage, control)
}

pub fn display_name(value: &str) -> String {
    let mut characters = value.chars().map(|c| if c.is_control() { '�' } else { c });
    let mut name: String = characters.by_ref().take(180).collect();
    if characters.next().is_some() {
        name.push('…');
    }
    if name.is_empty() {
        name.push_str("Unnamed item");
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs::{self, File},
        io::{BufRead, BufReader, Read, Write},
        os::{fd::AsRawFd, unix::fs::symlink},
        path::Path,
        process::{Child, ChildStdout, Command, Stdio},
        sync::atomic::AtomicUsize,
    };

    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "forgetoys-locksmith-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn chosen_paths_bound_depth_entries_and_do_not_follow_symlinks() {
        let fixture = Scratch::new();
        let root = fixture.0.join("tree");
        let child = root.join("1/2/3/4/5");
        fs::create_dir_all(&child).unwrap();
        fs::write(child.join("too-deep"), b"").unwrap();
        let outside = fixture.0.join("outside");
        fs::write(&outside, b"").unwrap();
        symlink(&outside, root.join("link")).unwrap();
        symlink(&root, fixture.0.join("alias")).unwrap();

        let (_, selected) = paths::collect(
            &[
                root.clone(),
                fixture.0.join("alias/1"),
                root.join("../outside"),
            ],
            &Control::new(SCAN_TIME),
        )
        .unwrap();
        assert_eq!(selected.targets, 5);
        assert_eq!(selected.skipped_items, 1);
        assert_eq!(selected.inaccessible_items, 2);
        assert!(selected.selection_limited);

        let broad = fixture.0.join("broad");
        fs::create_dir(&broad).unwrap();
        for index in 0..MAX_TARGETS {
            File::create(broad.join(index.to_string())).unwrap();
        }
        let (_, selected) = paths::collect(&[broad], &Control::new(SCAN_TIME)).unwrap();
        assert_eq!(selected.targets, MAX_TARGETS);
        assert!(selected.selection_limited);
    }

    struct Fake(FileId);
    impl Inspector for Fake {
        type Handle = ();
        const LOCK_OBSERVATION: bool = true;
        fn pids(&self, _: &Control) -> Result<(Vec<i32>, bool), Error> {
            Ok((vec![1, 2, 3, 4], false))
        }
        fn identify(&self, pid: i32) -> Result<(Process, ()), ProbeError> {
            if pid == 3 {
                return Err(ProbeError::Restricted);
            }
            Ok((
                Process {
                    stamp: Stamp(pid as u64, 1),
                    name: "fixture".into(),
                    uid: 501,
                },
                (),
            ))
        }
        fn inspect(&self, pid: i32, _: &(), _: &Control, probe: &mut Probe<'_>) {
            probe.record(self.0, Reference::OpenHandle);
            probe.record(self.0, Reference::OpenHandle);
            probe.record(self.0, Reference::MappedFile);
            if pid == 1 {
                probe.gap(ProbeError::Restricted);
            }
        }
        fn validate(&self, pid: i32, _: &()) -> Result<Stamp, ProbeError> {
            if pid == 4 {
                return Err(ProbeError::Changed);
            }
            Ok(Stamp(pid as u64, u64::from(pid == 1)))
        }
    }

    #[test]
    fn snapshot_drops_exited_or_reused_pids_and_keeps_partial_evidence() {
        let id = FileId {
            device: 1,
            inode: 7,
        };
        let targets = BTreeMap::from([(
            id,
            Target {
                number: 0,
                name: "t".into(),
            },
        )]);
        let result = report(
            &Fake(id),
            &targets,
            Coverage::default(),
            &Control::new(SCAN_TIME),
        )
        .unwrap();
        assert_eq!(result.rows.len(), 2);
        assert!(result.rows.iter().all(|row| row.pid == 1 && row.uid == 501));
        assert_eq!(result.rows[0].reference, Reference::OpenHandle);
        assert_eq!(result.rows[0].count, 2);
        assert_eq!(result.rows[1].reference, Reference::MappedFile);
        assert_eq!(result.coverage.changed_processes, 2);
        assert_eq!(result.coverage.restricted_processes, 2);

        let control = Control::new(SCAN_TIME);
        control.cancel();
        assert!(matches!(
            scan(&[PathBuf::from("/unused")], &control),
            Err(Error::Cancelled)
        ));
        let control = Control::new(Duration::ZERO);
        assert!(matches!(
            scan(&[PathBuf::from("/unused")], &control),
            Err(Error::TimedOut)
        ));
    }

    #[test]
    #[ignore = "spawned by native fixture test"]
    fn holder() {
        let Some(root) = std::env::var_os("FORGETOYS_LOCKSMITH_FIXTURE") else {
            return;
        };
        let root = PathBuf::from(root);
        let first = File::open(root.join("open.txt")).unwrap();
        let _second = File::open(root.join("open.txt")).unwrap();
        let mapped = File::open(root.join("mapped.txt")).unwrap();
        // SAFETY: fixture file has at least one byte and mmap is released below.
        let region = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                1,
                libc::PROT_READ,
                libc::MAP_PRIVATE,
                mapped.as_raw_fd(),
                0,
            )
        };
        assert_ne!(region, libc::MAP_FAILED);
        drop(mapped);
        // SAFETY: acquire a non-blocking advisory lock on this test fixture only.
        assert_eq!(
            unsafe { libc::flock(first.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) },
            0
        );
        println!("locksmith holder ready");
        io::stdout().flush().unwrap();
        let _ = io::stdin().read(&mut [0_u8]);
        // SAFETY: this mapping and size were returned by mmap above and are still live.
        assert_eq!(unsafe { libc::munmap(region, 1) }, 0);
    }

    struct Holder(Child, BufReader<ChildStdout>);
    impl Holder {
        fn start(root: &Path) -> Self {
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "locksmith::tests::holder",
                    "--ignored",
                    "--nocapture",
                ])
                .env("FORGETOYS_LOCKSMITH_FIXTURE", root)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let stdout = BufReader::new(child.stdout.take().unwrap());
            let mut holder = Self(child, stdout);
            assert!(holder
                .1
                .by_ref()
                .lines()
                .map_while(Result::ok)
                .any(|line| line.contains("locksmith holder ready")));
            holder
        }
    }
    impl Drop for Holder {
        fn drop(&mut self) {
            drop(self.0.stdin.take());
            let _ = self.0.wait();
        }
    }

    #[test]
    #[ignore = "requires visibility into a same-user child process"]
    fn native_fixture_distinguishes_open_and_mapped_files() {
        let fixture = Scratch::new();
        let open = fixture.0.join("open.txt");
        let mapped = fixture.0.join("mapped.txt");
        let alias = fixture.0.join("alias.txt");
        fs::write(&open, b"held").unwrap();
        fs::write(&mapped, b"mapped").unwrap();
        fs::hard_link(&open, &alias).unwrap();
        let holder = Holder::start(&fixture.0);
        let pid = holder.0.id() as i32;
        let start = Instant::now();
        let result = scan(&[alias, mapped.clone()], &Control::new(SCAN_TIME)).unwrap();
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        let rows: Vec<_> = result.rows.iter().filter(|row| row.pid == pid).collect();
        eprintln!(
            "Locksmith fixture elapsed {elapsed_ms:.2} ms, coverage {:?}, controlled rows {rows:?}",
            result.coverage
        );
        assert!(rows.iter().any(|row| row.file == "alias.txt"
            && row.reference == Reference::OpenHandle
            && row.count == 2));
        assert!(rows
            .iter()
            .any(|row| row.file == "mapped.txt" && row.reference == Reference::MappedFile));
        assert!(!rows
            .iter()
            .any(|row| row.file == "mapped.txt" && row.reference == Reference::OpenHandle));
        #[cfg(target_os = "linux")]
        assert!(rows.iter().any(|row| row.file == "alias.txt"
            && row.reference == Reference::AdvisoryLock
            && row.count == 1));
        if std::env::var_os("FORGETOYS_LOCKSMITH_BENCH").is_none() {
            if let Ok(output) = Command::new("lsof")
                .args(["-a", "-p", &pid.to_string()])
                .arg(&open)
                .arg(&mapped)
                .output()
            {
                eprintln!(
                    "lsof controlled fixture:\n{}",
                    String::from_utf8_lossy(&output.stdout)
                );
            }
        }
        drop(holder);
        if std::env::var_os("FORGETOYS_LOCKSMITH_BENCH").is_none() {
            let after = scan(&[open, mapped], &Control::new(SCAN_TIME)).unwrap();
            assert!(!after.rows.iter().any(|row| row.pid == pid));
        }
    }
}
