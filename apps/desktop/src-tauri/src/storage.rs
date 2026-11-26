// SPDX-License-Identifier: MIT
//! This host owns the settings lock while importing the previous application identity.
use crate::platform::Paths;
use forgetoys_core::{fsutil, settings::Store};
use std::{
    fs::{self, DirBuilder, File},
    io::{self, BufRead, BufReader},
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
};

const MARKER: &str = ".forgetoys-identity-v1";
const MARKER_CONTENT: &[u8] = b"org.localdesktoputilities.suite\n";
const SCRATCH: &str = ".forgetoys-import";
const STATE_FILES: [&str; 3] = [
    "events.jsonl",
    "events.jsonl.previous",
    "rename-journal.json",
];

pub struct Storage {
    pub store: Store,
    // The previous build honors the same settings lock. Retain it while ForgeToys runs.
    pub legacy_guard: Option<Store>,
}

impl Storage {
    pub fn open(current: &Paths, legacy: Option<&Paths>) -> io::Result<Self> {
        validate_paths(current)?;
        let store = Store::open(current.config.clone())?;
        let legacy_guard = match legacy {
            Some(legacy) => import(current, legacy)?,
            None => None,
        };
        Ok(Self {
            store,
            legacy_guard,
        })
    }
}

fn import(current: &Paths, legacy: &Paths) -> io::Result<Option<Store>> {
    validate_paths(legacy)?;
    if !private_dir_exists(&legacy.config)? && !private_dir_exists(&legacy.state)? {
        return Ok(None);
    }
    let legacy_guard = Store::open(legacy.config.clone())?;
    let marker = current.config.join(MARKER);
    if regular_file_exists(&marker)? {
        let mut contents = BufReader::new(File::open(&marker)?);
        if contents.fill_buf()? == MARKER_CONTENT {
            return Ok(Some(legacy_guard));
        }
        return Err(io::ErrorKind::InvalidData.into());
    }

    let mut files = Vec::new();
    for entry in fs::read_dir(&legacy.config)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == "settings.json"
            || name
                .to_str()
                .is_some_and(|name| name.starts_with("settings-") && name.ends_with(".json"))
        {
            files.push((entry.path(), current.config.join(name)));
        }
    }
    for name in STATE_FILES {
        let source = legacy.state.join(name);
        if regular_file_exists(&source)? {
            files.push((source, current.state.join(name)));
        }
    }
    // Check every file before publishing any copy. An identical destination can be the
    // result of an interrupted import, so a subsequent launch may finish it in place.
    let mut pending = Vec::new();
    for (source, destination) in files {
        if !regular_file_exists(&source)? {
            return Err(io::ErrorKind::NotFound.into());
        }
        if !regular_file_exists(&destination)? {
            pending.push((source, destination));
        } else if !identical(&source, &destination)? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
    }

    for (source, destination) in pending {
        let parent = destination.parent().ok_or(io::ErrorKind::InvalidInput)?;
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(parent)?;
        private_dir_exists(parent)?;
        publish(&destination, |scratch| {
            let mut input = File::open(source)?;
            let mut output = fsutil::create_new(scratch)?;
            io::copy(&mut input, &mut output)?;
            output.sync_all()
        })?;
    }
    publish(&marker, |scratch| {
        fsutil::write_new(scratch, MARKER_CONTENT)
    })?;
    Ok(Some(legacy_guard))
}

fn validate_paths(paths: &Paths) -> io::Result<()> {
    // On macOS the app owns the common parent too. It must not redirect either child.
    if let Some(parent) = paths
        .config
        .parent()
        .filter(|p| Some(*p) == paths.state.parent())
    {
        if let Ok(metadata) = fs::symlink_metadata(parent) {
            if !metadata.is_dir() {
                return Err(io::ErrorKind::InvalidInput.into());
            }
        }
    }
    private_dir_exists(&paths.config)?;
    private_dir_exists(&paths.state)?;
    Ok(())
}

fn private_dir_exists(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() && metadata.permissions().mode() & 0o077 == 0 => Ok(true),
        Ok(_) => Err(io::ErrorKind::PermissionDenied.into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn regular_file_exists(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(true),
        Ok(_) => Err(io::ErrorKind::InvalidData.into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn identical(left: &Path, right: &Path) -> io::Result<bool> {
    let mut left = BufReader::new(File::open(left)?);
    let mut right = BufReader::new(File::open(right)?);
    loop {
        let first = left.fill_buf()?;
        let second = right.fill_buf()?;
        let count = first.len().min(second.len());
        if count == 0 {
            return Ok(first.is_empty() && second.is_empty());
        }
        if first[..count] != second[..count] {
            return Ok(false);
        }
        left.consume(count);
        right.consume(count);
    }
}

fn publish(destination: &Path, write: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
    let scratch: PathBuf = destination.with_file_name(SCRATCH);
    // A previous process may have died before committing this scratch file.
    if regular_file_exists(&scratch)? {
        fs::remove_file(&scratch)?;
    }
    let result = write(&scratch).and_then(|()| fsutil::rename_noreplace(&scratch, destination));
    if result.is_err() {
        let _ = fs::remove_file(&scratch);
    } else {
        fsutil::sync_parent(destination);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::atomic::{AtomicUsize, Ordering},
        time::SystemTime,
    };

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let now = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            Self(std::env::temp_dir().join(format!(
                "forgetoys-migration-{}-{now}-{id}",
                std::process::id()
            )))
        }

        fn paths(&self, identity: &str) -> Paths {
            let root = self.0.join(identity);
            Paths {
                config: root.join("config"),
                state: root.join("state"),
            }
        }

        fn put(path: &Path, name: &str, value: &[u8]) {
            DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(path)
                .unwrap();
            fs::write(path.join(name), value).unwrap();
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn imports_settings_archives_journal_and_logs_once() {
        let fixture = Fixture::new();
        let legacy = fixture.paths("legacy");
        let current = fixture.paths("current");
        let settings = forgetoys_core::settings::Settings {
            menu_bar: true,
            ..Default::default()
        };
        let old_store = Store::open(legacy.config.clone()).unwrap();
        old_store.save(&settings).unwrap();
        drop(old_store);
        Fixture::put(
            &legacy.config,
            "settings-v1-backup.json",
            b"old settings archive",
        );
        Fixture::put(&legacy.config, "other.json", b"unrelated");
        for name in STATE_FILES {
            Fixture::put(&legacy.state, name, name.as_bytes());
        }

        let storage = Storage::open(&current, Some(&legacy)).unwrap();
        assert!(storage.store.load().settings.menu_bar);
        assert!(storage.legacy_guard.is_some());
        assert!(Store::open(legacy.config.clone()).is_err());
        assert_eq!(
            fs::read(current.config.join("settings-v1-backup.json")).unwrap(),
            b"old settings archive"
        );
        assert!(!current.config.join("other.json").exists());
        for name in STATE_FILES {
            assert_eq!(fs::read(current.state.join(name)).unwrap(), name.as_bytes());
            assert_eq!(fs::read(legacy.state.join(name)).unwrap(), name.as_bytes());
        }
        fs::write(current.state.join("events.jsonl"), b"updated").unwrap();
        fs::remove_file(current.state.join("rename-journal.json")).unwrap();
        drop(storage);

        let second = Storage::open(&current, Some(&legacy)).unwrap();
        assert!(second.store.load().settings.menu_bar);
        assert_eq!(
            fs::read(current.state.join("events.jsonl")).unwrap(),
            b"updated"
        );
        assert!(!current.state.join("rename-journal.json").exists());
    }

    #[test]
    fn retries_an_interrupted_copy_and_refuses_conflicting_files() {
        let fixture = Fixture::new();
        let legacy = fixture.paths("legacy");
        let current = fixture.paths("current");
        Fixture::put(&legacy.config, "settings.json", b"settings to import");
        Fixture::put(&legacy.state, "rename-journal.json", b"journal");
        Fixture::put(&current.state, "rename-journal.json", b"other journal");
        let result = Storage::open(&current, Some(&legacy));
        assert!(matches!(result, Err(error) if error.kind() == io::ErrorKind::AlreadyExists));
        assert!(!current.config.join("settings.json").exists());

        Fixture::put(&current.state, "rename-journal.json", b"journal");
        Fixture::put(&current.config, SCRATCH, b"interrupted");
        assert!(Storage::open(&current, Some(&legacy)).is_ok());
        assert_eq!(
            fs::read(current.config.join("settings.json")).unwrap(),
            b"settings to import"
        );
        assert!(!current.config.join(SCRATCH).exists());
    }

    #[test]
    fn locks_both_identities_and_rejects_symlink_sources() {
        let fixture = Fixture::new();
        let legacy = fixture.paths("legacy");
        let current = fixture.paths("current");
        let old_store = Store::open(legacy.config.clone()).unwrap();
        let result = Storage::open(&current, Some(&legacy));
        assert!(matches!(result, Err(error) if error.kind() == io::ErrorKind::WouldBlock));
        drop(old_store);

        let location = fixture.0.join("external");
        fs::write(&location, b"outside").unwrap();
        std::os::unix::fs::symlink(&location, legacy.config.join("settings.json")).unwrap();
        assert!(Storage::open(&current, Some(&legacy)).is_err());
        assert!(!current.config.join("settings.json").exists());
        assert_eq!(fs::read(location).unwrap(), b"outside");

        let storage = Storage::open(&current, None).unwrap();
        let result = Storage::open(&current, None);
        assert!(matches!(result, Err(error) if error.kind() == io::ErrorKind::WouldBlock));
        drop(storage);
    }

    #[test]
    fn clean_install_leaves_legacy_paths_absent() {
        let fixture = Fixture::new();
        let legacy = fixture.paths("legacy");
        let current = fixture.paths("current");
        let storage = Storage::open(&current, Some(&legacy)).unwrap();
        assert!(storage.legacy_guard.is_none());
        assert!(!legacy.config.exists());
        assert!(!legacy.state.exists());
    }
}
