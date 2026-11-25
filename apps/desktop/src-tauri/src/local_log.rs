// SPDX-License-Identifier: MIT
use serde::Serialize;
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_BYTES: u64 = 64 * 1024;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Event {
    Started,
    SettingsRecovered,
    SettingsUnavailable,
    PreferenceSaved,
    SettingsWriteFailed,
    TrayUnavailable,
    RejectedIpc,
    RenameCompleted,
    RenameNotCompleted,
    FilesSelected,
}

#[derive(Serialize)]
struct Entry {
    unix_ms: u128,
    event: Event,
}

pub struct LocalLog(PathBuf);

impl LocalLog {
    pub fn open(directory: &Path) -> io::Result<Self> {
        let mut builder = DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(directory)?;
        let metadata = fs::symlink_metadata(directory)?;
        if !metadata.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid log directory",
            ));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if metadata.permissions().mode() & 0o077 != 0 {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "log directory not private",
                ));
            }
        }
        let log = Self(directory.join("events.jsonl"));
        log.file()?;
        Ok(log)
    }

    fn file(&self) -> io::Result<File> {
        match fs::symlink_metadata(&self.0) {
            Ok(metadata) if !metadata.is_file() => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "invalid log file",
                ))
            }
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let mut options = OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options.open(&self.0)
    }

    pub fn record(&self, event: Event) {
        let _ = self.append(event);
    }

    fn append(&self, event: Event) -> io::Result<()> {
        let mut line = serde_json::to_vec(&Entry {
            unix_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
            event,
        })?;
        line.push(b'\n');
        let mut file = self.file()?;
        if file.metadata()?.len() + line.len() as u64 > MAX_BYTES {
            drop(file);
            fs::rename(&self.0, self.0.with_extension("jsonl.previous"))?;
            file = self.file()?;
        }
        file.write_all(&line)
    }
}
