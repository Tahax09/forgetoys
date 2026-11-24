// SPDX-License-Identifier: MIT
use crate::registry::{UtilityId, UTILITIES};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const VERSION: u32 = 1;
const LIMIT: u64 = 16 * 1024;
static NONCE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub version: u32,
    pub appearance: Appearance,
    pub menu_bar: bool,
    pub utilities: BTreeMap<UtilityId, bool>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            appearance: Appearance::System,
            menu_bar: false,
            utilities: UTILITIES.iter().map(|item| (item.id, false)).collect(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VersionZero {
    version: u32,
    theme: Appearance,
    enabled_utilities: Vec<UtilityId>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LoadStatus {
    Default,
    Loaded,
    Migrated,
    Recovered,
    ReadOnlyFutureVersion,
    ReadOnlyStorageError,
}

pub struct Loaded {
    pub settings: Settings,
    pub status: LoadStatus,
}

impl Loaded {
    pub fn writable(&self) -> bool {
        !matches!(
            self.status,
            LoadStatus::ReadOnlyFutureVersion | LoadStatus::ReadOnlyStorageError
        )
    }
}

enum Decoded {
    Current(Settings),
    Migrated(Settings),
    Future,
    Corrupt,
}

fn decode(bytes: &[u8]) -> Decoded {
    #[derive(Deserialize)]
    struct Header {
        version: u32,
    }

    let Ok(header) = serde_json::from_slice::<Header>(bytes) else {
        return Decoded::Corrupt;
    };
    match header.version {
        VERSION => match serde_json::from_slice::<Settings>(bytes) {
            Ok(mut settings) => {
                for item in UTILITIES {
                    settings.utilities.entry(item.id).or_insert(false);
                }
                Decoded::Current(settings)
            }
            Err(_) => Decoded::Corrupt,
        },
        0 => match serde_json::from_slice::<VersionZero>(bytes) {
            Ok(old) if old.version == 0 && old.enabled_utilities.len() <= UTILITIES.len() => {
                let mut settings = Settings {
                    appearance: old.theme,
                    ..Settings::default()
                };
                for id in old.enabled_utilities {
                    if settings.utilities.insert(id, true) == Some(true) {
                        return Decoded::Corrupt;
                    }
                }
                Decoded::Migrated(settings)
            }
            _ => Decoded::Corrupt,
        },
        future if future > VERSION => Decoded::Future,
        _ => Decoded::Corrupt,
    }
}

pub struct Store {
    directory: PathBuf,
    // Holding this OS lock prevents different app processes from racing on one state directory.
    _lock: File,
}

impl Store {
    pub fn open(directory: PathBuf) -> io::Result<Self> {
        private_directory(&directory)?;
        let lock_path = directory.join("settings.lock");
        reject_non_file(&lock_path)?;
        let lock = private_file(&lock_path, false)?;
        lock.try_lock().map_err(io::Error::from)?;
        Ok(Self {
            directory,
            _lock: lock,
        })
    }

    pub fn load(&self) -> Loaded {
        self.read().unwrap_or_else(|_| Loaded {
            settings: Settings::default(),
            status: LoadStatus::ReadOnlyStorageError,
        })
    }

    fn read(&self) -> io::Result<Loaded> {
        let path = self.directory.join("settings.json");
        reject_non_file(&path)?;
        let file = match File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Loaded {
                    settings: Settings::default(),
                    status: LoadStatus::Default,
                });
            }
            Err(error) => return Err(error),
        };
        let mut bytes = Vec::new();
        file.take(LIMIT + 1).read_to_end(&mut bytes)?;
        // Unbounded and unreadable originals stay in place for manual recovery.
        if bytes.len() as u64 > LIMIT {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "settings size limit",
            ));
        }
        let (settings, status) = match decode(&bytes) {
            Decoded::Current(settings) => (settings, LoadStatus::Loaded),
            Decoded::Migrated(settings) => {
                self.archive("v0", &bytes)?;
                self.save(&settings)?;
                (settings, LoadStatus::Migrated)
            }
            Decoded::Future => (Settings::default(), LoadStatus::ReadOnlyFutureVersion),
            Decoded::Corrupt => {
                self.archive("corrupt", &bytes)?;
                let settings = Settings::default();
                self.save(&settings)?;
                (settings, LoadStatus::Recovered)
            }
        };
        Ok(Loaded { settings, status })
    }

    pub fn save(&self, settings: &Settings) -> io::Result<()> {
        if settings.version != VERSION {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "unsupported settings version",
            ));
        }
        let destination = self.directory.join("settings.json");
        reject_non_file(&destination)?;
        let bytes = serde_json::to_vec_pretty(settings)?;
        let temporary = self.directory.join(unique_name("write"));
        // Only clean up after exclusive creation succeeds.
        let mut file = private_file(&temporary, true)?;
        let result = (|| {
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &destination)?;
            // Replacement has committed even if the OS cannot flush directory metadata.
            let _ = sync_directory(&self.directory);
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(temporary);
        }
        result
    }

    fn archive(&self, label: &str, bytes: &[u8]) -> io::Result<()> {
        let path = self
            .directory
            .join(format!("settings-{}.json", unique_name(label)));
        let mut file = private_file(&path, true)?;
        let result = file
            .write_all(bytes)
            .and_then(|()| file.sync_all())
            .and_then(|()| sync_directory(&self.directory));
        if result.is_err() {
            let _ = fs::remove_file(path);
        }
        result
    }
}

fn unique_name(label: &str) -> String {
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let count = NONCE.fetch_add(1, Ordering::Relaxed);
    format!("{label}-{time}-{}-{count}", std::process::id())
}

fn private_directory(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)?;
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid settings directory",
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "settings directory is not private",
            ));
        }
    }
    Ok(())
}

fn private_file(path: &Path, exclusive: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    if exclusive {
        options.create_new(true);
    } else {
        options.create(true).truncate(false);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn reject_non_file(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a regular file",
        )),
    }
}

fn sync_directory(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        File::open(path)?.sync_all()
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            Self(std::env::temp_dir().join(unique_name("ldu-test")))
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn persists_and_migrates_old_preferences() {
        let dir = Fixture::new();
        let store = Store::open(dir.0.clone()).unwrap();
        assert!(Store::open(dir.0.clone()).is_err());
        assert_eq!(store.load().status, LoadStatus::Default);
        let path = dir.0.join("settings.json");
        fs::write(
            &path,
            br#"{"version":0,"theme":"dark","enabled_utilities":["color-picker"]}"#,
        )
        .unwrap();
        let loaded = store.load();
        assert_eq!(loaded.status, LoadStatus::Migrated);
        assert_eq!(loaded.settings.appearance, Appearance::Dark);
        assert!(loaded.settings.utilities[&UtilityId::ColorPicker]);
        assert_eq!(store.load().status, LoadStatus::Loaded);
        assert_eq!(store.load().settings, loaded.settings);
        assert!(fs::read_dir(&dir.0).unwrap().flatten().any(|entry| entry
            .file_name()
            .to_string_lossy()
            .starts_with("settings-v0")));
    }

    #[test]
    fn archives_corruption_and_protects_future_and_oversized_files() {
        let dir = Fixture::new();
        let store = Store::open(dir.0.clone()).unwrap();
        let file = dir.0.join("settings.json");
        fs::write(&file, b"not-json").unwrap();
        assert_eq!(store.load().status, LoadStatus::Recovered);
        let archive = fs::read_dir(&dir.0)
            .unwrap()
            .flatten()
            .find(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("settings-corrupt")
            })
            .unwrap();
        assert_eq!(fs::read(archive.path()).unwrap(), b"not-json");
        let future = br#"{"version":900,"unexpected":true}"#;
        fs::write(&file, future).unwrap();
        assert!(!store.load().writable());
        assert_eq!(store.load().status, LoadStatus::ReadOnlyFutureVersion);
        assert_eq!(fs::read(&file).unwrap(), future);
        fs::write(&file, vec![0; LIMIT as usize + 1]).unwrap();
        assert_eq!(store.load().status, LoadStatus::ReadOnlyStorageError);
        assert_eq!(fs::metadata(&file).unwrap().len(), LIMIT + 1);
    }

    #[test]
    fn rejects_invalid_model_and_leaves_previous_state_on_failed_write() {
        let dir = Fixture::new();
        let store = Store::open(dir.0.clone()).unwrap();
        assert!(matches!(
            decode(br#"{"version":1,"appearance":"neon","menu_bar":false,"utilities":{}}"#),
            Decoded::Corrupt
        ));
        assert!(matches!(decode(br#"{"version":1,"appearance":"light","menu_bar":false,"utilities":{"alien":true}}"#), Decoded::Corrupt));
        store.save(&Settings::default()).unwrap();
        let file = dir.0.join("settings.json");
        let before = fs::read(&file).unwrap();
        let invalid = Settings {
            version: 2,
            ..Settings::default()
        };
        assert!(store.save(&invalid).is_err());
        assert_eq!(fs::read(&file).unwrap(), before);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_linked_settings() {
        let dir = Fixture::new();
        let store = Store::open(dir.0.clone()).unwrap();
        let target = dir.0.join("other");
        fs::write(&target, b"keep").unwrap();
        std::os::unix::fs::symlink(&target, dir.0.join("settings.json")).unwrap();
        assert!(!store.load().writable());
        assert!(store.save(&Settings::default()).is_err());
        assert_eq!(fs::read(target).unwrap(), b"keep");
    }
}
