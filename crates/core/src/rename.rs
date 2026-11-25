// SPDX-License-Identifier: MIT
//! Batch Rename: deterministic preview, collision detection, stale-plan validation and
//! no-clobber two-phase execution with crash recovery.
//!
//! Semantics follow the pinned upstream PowerRename (search/replace, regex, case sensitivity,
//! match all, name/stem/extension scope, uppercase/lowercase/title/capitalize, `${start=,
//! increment=, padding=}` enumeration). Deviations are documented in
//! docs/utilities/BATCH_RENAME.md: items are processed in sorted order, folders are never
//! traversed, symlinks are renamed as links and never followed, and every mutation is
//! no-clobber.
//!
//! Execution renames every item to a unique temporary name in its own directory, then to its
//! target. That makes swaps, chains and case-only renames safe on case-insensitive volumes.
//! A journal records intent (paths and device/inode identity) before the first mutation, so an
//! interrupted run can be rolled back by locating each item by identity, never by name alone.

use crate::fsutil;
use regex::{NoExpand, Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    ffi::{OsStr, OsString},
    io,
    os::unix::ffi::{OsStrExt, OsStringExt},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

pub const ITEM_LIMIT: usize = 10_000;
pub const PATTERN_LIMIT: usize = 1_024;
/// POSIX NAME_MAX on APFS, ext4, XFS and Btrfs.
pub const NAME_LIMIT: usize = 255;
const REGEX_SIZE_LIMIT: usize = 1 << 20;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Scope {
    #[default]
    Name,
    Stem,
    Extension,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Case {
    Upper,
    Lower,
    Title,
    Capitalize,
}

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Options {
    pub search: String,
    pub replace: String,
    pub regex: bool,
    pub case_sensitive: bool,
    pub match_all: bool,
    pub scope: Scope,
    pub case: Option<Case>,
    pub enumerate: bool,
    pub include_files: bool,
    pub include_folders: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            search: String::new(),
            replace: String::new(),
            regex: false,
            case_sensitive: false,
            match_all: true,
            scope: Scope::Name,
            case: None,
            enumerate: false,
            include_files: true,
            include_folders: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    File,
    Folder,
    Symlink,
    Other,
}

/// Identity captured at selection time; any difference at execution makes the plan stale.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq, Hash)]
pub struct Identity {
    pub dev: u64,
    pub ino: u64,
    pub size: u64,
    pub modified_ns: i128,
}

impl Identity {
    fn of(meta: &std::fs::Metadata) -> Self {
        Self {
            dev: meta.dev(),
            ino: meta.ino(),
            size: meta.size(),
            modified_ns: i128::from(meta.mtime()) * 1_000_000_000 + i128::from(meta.mtime_nsec()),
        }
    }
}

#[derive(Clone, Debug)]
struct Entry {
    dir: PathBuf,
    name: OsString,
    kind: Kind,
    identity: Identity,
    nested: bool,
}

/// User-selected items, sorted by (parent, name) bytes so previews are deterministic.
#[derive(Clone, Debug, Default)]
pub struct Selection {
    entries: Vec<Entry>,
    /// Paths that could not be read (missing, unreadable, root) and were dropped.
    pub skipped: usize,
}

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum RenameError {
    TooManyItems,
    PatternTooLong,
    InvalidPattern,
    EmptySelection,
}

impl Selection {
    pub fn from_paths(paths: impl IntoIterator<Item = PathBuf>) -> Result<Self, RenameError> {
        let mut entries = Vec::new();
        let mut skipped = 0;
        let mut seen = std::collections::HashSet::new();
        for path in paths {
            if entries.len() + skipped >= ITEM_LIMIT {
                return Err(RenameError::TooManyItems);
            }
            let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
                skipped += 1;
                continue;
            };
            if !path.is_absolute() || name == ".." || name == "." {
                skipped += 1;
                continue;
            }
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                skipped += 1;
                continue;
            };
            let identity = Identity::of(&meta);
            if !seen.insert((identity.dev, identity.ino)) {
                continue;
            }
            let file_type = meta.file_type();
            let kind = if file_type.is_symlink() {
                Kind::Symlink
            } else if file_type.is_dir() {
                Kind::Folder
            } else if file_type.is_file() {
                Kind::File
            } else {
                Kind::Other
            };
            entries.push(Entry {
                dir: dir.to_path_buf(),
                name: name.to_os_string(),
                kind,
                identity,
                nested: false,
            });
        }
        entries.sort_by(|a, b| {
            (a.dir.as_os_str().as_bytes(), a.name.as_bytes())
                .cmp(&(b.dir.as_os_str().as_bytes(), b.name.as_bytes()))
        });
        // Renaming a selected folder would move other selected items inside it.
        let folders: Vec<PathBuf> = entries
            .iter()
            .filter(|e| e.kind == Kind::Folder)
            .map(|e| e.dir.join(&e.name))
            .collect();
        for entry in &mut entries {
            entry.nested = folders.iter().any(|f| entry.dir.starts_with(f));
        }
        Ok(Self { entries, skipped })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Unchanged,
    Rename,
    Excluded,
    /// Inside another selected folder; renaming both would invalidate the inner path.
    Nested,
    /// Sockets, FIFOs and devices are never renamed.
    Unsupported,
    InvalidEmpty,
    InvalidReserved,
    InvalidCharacter,
    InvalidTooLong,
    /// Two items would end with names equal after Unicode NFC and case folding.
    DuplicateTarget,
    /// Another item that is not part of this rename already uses the target name.
    TargetExists,
}

impl Status {
    pub fn blocks(self) -> bool {
        !matches!(self, Status::Unchanged | Status::Rename | Status::Excluded)
    }
}

#[derive(Clone, Debug, Serialize, Eq, PartialEq)]
pub struct Row {
    pub folder: String,
    pub original: String,
    pub renamed: String,
    pub kind: Kind,
    pub status: Status,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub rows: Vec<Row>,
    entries: Vec<Entry>,
    targets: Vec<OsString>,
}

impl Plan {
    pub fn renames(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| r.status == Status::Rename)
            .count()
    }

    pub fn blocked(&self) -> usize {
        self.rows.iter().filter(|r| r.status.blocks()).count()
    }

    /// Executable only when at least one rename exists and nothing blocks.
    pub fn executable(&self) -> bool {
        self.renames() > 0 && self.blocked() == 0
    }
}

struct Enumerator {
    start: i64,
    increment: i64,
    padding: usize,
    span: (usize, usize),
}

/// Parses upstream `${start=N,increment=N,padding=N}` groups (any order, all optional).
fn enumerators(replace: &str) -> Vec<Enumerator> {
    let mut out = Vec::new();
    let mut offset = 0;
    while let Some(open) = replace[offset..].find("${") {
        let start = offset + open;
        let Some(close) = replace[start..].find('}') else {
            break;
        };
        let end = start + close + 1;
        let body = &replace[start + 2..end - 1];
        let field = |key: &str| {
            body.split(',')
                .filter_map(|part| part.trim().strip_prefix(key)?.strip_prefix('='))
                .next()
                .and_then(|v| v.trim().parse::<i64>().ok())
        };
        let valid = body.is_empty()
            || body.split(',').all(|p| {
                let p = p.trim();
                ["start=", "increment=", "padding="]
                    .iter()
                    .any(|k| p.starts_with(k))
            });
        if valid {
            out.push(Enumerator {
                start: field("start").unwrap_or(0),
                increment: field("increment").unwrap_or(1),
                padding: field("padding").unwrap_or(0).clamp(0, 32) as usize,
                span: (start, end),
            });
        }
        offset = end;
    }
    out
}

fn expand_enumerators(replace: &str, groups: &[Enumerator], index: i64) -> String {
    let mut out = String::with_capacity(replace.len() + 8);
    let mut last = 0;
    for g in groups {
        out.push_str(&replace[last..g.span.0]);
        let value = g.start.saturating_add(g.increment.saturating_mul(index));
        let digits = value.unsigned_abs().to_string();
        if value < 0 {
            out.push('-');
        }
        for _ in digits.len()..g.padding {
            out.push('0');
        }
        out.push_str(&digits);
        last = g.span.1;
    }
    out.push_str(&replace[last..]);
    out
}

fn split_name(name: &str, folder: bool) -> (&str, &str) {
    if folder {
        return (name, "");
    }
    match name.rfind('.') {
        Some(0) | None => (name, ""),
        Some(dot) => (&name[..dot], &name[dot + 1..]),
    }
}

fn apply_case(text: &str, case: Case) -> String {
    use crate::text::{apply, Transform};
    let transform = match case {
        Case::Upper => Transform::Uppercase,
        Case::Lower => Transform::Lowercase,
        Case::Title => Transform::TitleCase,
        Case::Capitalize => Transform::CapitalizeWords,
    };
    apply(transform, text).unwrap_or_else(|_| text.to_owned())
}

/// Key under which two names collide: NFC, then full case folding approximated by
/// upper-then-lower mapping (ß → SS → ss), then NFC again. Conservative on purpose: it may
/// report a collision a case-sensitive volume would allow, never the reverse.
pub fn collision_key(name: &str) -> String {
    let nfc = icu_normalizer::ComposingNormalizerBorrowed::new_nfc();
    let folded = nfc.normalize(name).to_uppercase().to_lowercase();
    nfc.normalize(&folded).into_owned()
}

fn validate(name: &str) -> Option<Status> {
    if name.is_empty() {
        Some(Status::InvalidEmpty)
    } else if name == "." || name == ".." {
        Some(Status::InvalidReserved)
    } else if name.contains('/') || name.contains('\0') {
        Some(Status::InvalidCharacter)
    } else if name.len() > NAME_LIMIT {
        Some(Status::InvalidTooLong)
    } else {
        None
    }
}

fn compile(options: &Options) -> Result<Option<Regex>, RenameError> {
    if options.search.len() > PATTERN_LIMIT || options.replace.len() > PATTERN_LIMIT {
        return Err(RenameError::PatternTooLong);
    }
    if options.search.is_empty() {
        return Ok(None);
    }
    let pattern = if options.regex {
        options.search.clone()
    } else {
        regex::escape(&options.search)
    };
    RegexBuilder::new(&pattern)
        .case_insensitive(!options.case_sensitive)
        .size_limit(REGEX_SIZE_LIMIT)
        .dfa_size_limit(REGEX_SIZE_LIMIT)
        .nest_limit(64)
        .build()
        .map(Some)
        .map_err(|_| RenameError::InvalidPattern)
}

/// Computes the plan without touching the filesystem except to stat existing targets.
pub fn preview(selection: &Selection, options: &Options) -> Result<Plan, RenameError> {
    if selection.is_empty() {
        return Err(RenameError::EmptySelection);
    }
    let regex = compile(options)?;
    let groups = if options.enumerate {
        enumerators(&options.replace)
    } else {
        Vec::new()
    };
    let mut rows = Vec::with_capacity(selection.len());
    let mut targets = Vec::with_capacity(selection.len());
    let mut counter = 0i64;
    for entry in &selection.entries {
        let original = entry.name.to_string_lossy().into_owned();
        let folder = entry.dir.to_string_lossy().into_owned();
        let included = match entry.kind {
            Kind::Folder => options.include_folders,
            _ => options.include_files,
        };
        let mut status = if entry.nested {
            Status::Nested
        } else if entry.kind == Kind::Other {
            Status::Unsupported
        } else if !included {
            Status::Excluded
        } else {
            Status::Unchanged
        };
        let mut renamed = original.clone();
        // Names that are not valid UTF-8 are shown lossily and never rewritten.
        let utf8 = entry.name.to_str().is_some();
        if status == Status::Unchanged && utf8 {
            let (stem, ext) = split_name(&original, entry.kind == Kind::Folder);
            let replace = expand_enumerators(&options.replace, &groups, counter);
            let edit = |part: &str| replace_part(regex.as_ref(), options, &replace, part);
            let format = |part: &str| match options.case {
                Some(case) => apply_case(part, case),
                None => part.to_owned(),
            };
            renamed = match options.scope {
                Scope::Name => {
                    // Formatting applies to the stem of files and to whole folder names (upstream).
                    let whole = edit(&original);
                    let (s, e) = split_name(&whole, entry.kind == Kind::Folder);
                    join(&format(s), e)
                }
                Scope::Stem => join(&format(&edit(stem)), ext),
                Scope::Extension if ext.is_empty() => original.clone(),
                Scope::Extension => join(stem, &format(&edit(ext))),
            };
            counter += 1;
            if let Some(invalid) = validate(&renamed) {
                status = invalid;
            } else if renamed != original {
                status = Status::Rename;
            }
        }
        targets.push(if status == Status::Rename {
            OsString::from(&renamed)
        } else {
            entry.name.clone()
        });
        rows.push(Row {
            folder,
            original,
            renamed,
            kind: entry.kind,
            status,
        });
    }
    detect_collisions(&selection.entries, &targets, &mut rows);
    Ok(Plan {
        rows,
        entries: selection.entries.clone(),
        targets,
    })
}

fn replace_part(regex: Option<&Regex>, options: &Options, replace: &str, part: &str) -> String {
    let Some(r) = regex else {
        return part.to_owned();
    };
    let limit = if options.match_all { 0 } else { 1 };
    if options.regex {
        r.replacen(part, limit, replace).into_owned()
    } else {
        r.replacen(part, limit, NoExpand(replace)).into_owned()
    }
}

fn join(stem: &str, ext: &str) -> String {
    if ext.is_empty() {
        stem.to_owned()
    } else {
        format!("{stem}.{ext}")
    }
}

fn detect_collisions(entries: &[Entry], targets: &[OsString], rows: &mut [Row]) {
    // Final occupants per folder among selected items.
    let mut occupants: HashMap<(&Path, String), Vec<usize>> = HashMap::new();
    for (i, target) in targets.iter().enumerate() {
        let key = collision_key(&target.to_string_lossy());
        occupants
            .entry((entries[i].dir.as_path(), key))
            .or_default()
            .push(i);
    }
    for indices in occupants.values().filter(|v| v.len() > 1) {
        for &i in indices {
            if rows[i].status == Status::Rename {
                rows[i].status = Status::DuplicateTarget;
            }
        }
    }
    // Existing entries outside the selection.
    let selected: std::collections::HashSet<(u64, u64)> = entries
        .iter()
        .map(|e| (e.identity.dev, e.identity.ino))
        .collect();
    for (i, row) in rows.iter_mut().enumerate() {
        if row.status != Status::Rename {
            continue;
        }
        if let Ok(meta) = std::fs::symlink_metadata(entries[i].dir.join(&targets[i])) {
            if !selected.contains(&(meta.dev(), meta.ino())) {
                row.status = Status::TargetExists;
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Execution

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Completed,
    /// Nothing changed: the plan was blocked or the filesystem changed since preview.
    Stale,
    /// Cancelled; every completed rename was rolled back.
    Cancelled,
    /// An operation failed; completed renames were rolled back.
    RolledBack,
    /// Rollback could not restore everything; the journal is kept for recovery.
    NeedsRecovery,
    /// A journal from an interrupted run exists; recover or discard it first.
    PendingRecovery,
    Unsupported,
}

#[derive(Clone, Debug, Serialize, Eq, PartialEq)]
pub struct Report {
    pub outcome: Outcome,
    pub renamed: usize,
    pub unrestored: usize,
}

#[derive(Debug, Deserialize, Serialize)]
struct Journal {
    version: u32,
    items: Vec<JournalItem>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct JournalItem {
    dir: Vec<u8>,
    original: Vec<u8>,
    temp: Vec<u8>,
    target: Vec<u8>,
    dev: u64,
    ino: u64,
}

impl JournalItem {
    fn path(&self, name: &[u8]) -> PathBuf {
        PathBuf::from(OsString::from_vec(self.dir.clone())).join(OsStr::from_bytes(name))
    }
}

const JOURNAL_VERSION: u32 = 1;

fn temp_name(index: usize) -> Vec<u8> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    format!(".ldu-rename-{}-{index}-{nonce:08x}", std::process::id()).into_bytes()
}

fn still_matches(entry: &Entry) -> bool {
    std::fs::symlink_metadata(entry.dir.join(&entry.name))
        .is_ok_and(|meta| Identity::of(&meta) == entry.identity)
}

/// Executes a plan. `cancelled` is polled between operations.
pub fn execute(plan: &Plan, journal_path: &Path, cancelled: &dyn Fn() -> bool) -> Report {
    let report = |outcome, renamed, unrestored| Report {
        outcome,
        renamed,
        unrestored,
    };
    if journal_path.exists() {
        return report(Outcome::PendingRecovery, 0, 0);
    }
    if !plan.executable() {
        return report(Outcome::Stale, 0, 0);
    }
    // Stale-plan validation: every selected item is unchanged and targets are still free.
    let selected: std::collections::HashSet<(u64, u64)> = plan
        .entries
        .iter()
        .map(|e| (e.identity.dev, e.identity.ino))
        .collect();
    for (i, entry) in plan.entries.iter().enumerate() {
        if !still_matches(entry) {
            return report(Outcome::Stale, 0, 0);
        }
        if plan.rows[i].status == Status::Rename {
            if let Ok(meta) = std::fs::symlink_metadata(entry.dir.join(&plan.targets[i])) {
                if !selected.contains(&(meta.dev(), meta.ino())) {
                    return report(Outcome::Stale, 0, 0);
                }
            }
        }
    }
    let items: Vec<JournalItem> = plan
        .entries
        .iter()
        .enumerate()
        .filter(|(i, _)| plan.rows[*i].status == Status::Rename)
        .map(|(i, e)| JournalItem {
            dir: e.dir.as_os_str().as_bytes().to_vec(),
            original: e.name.as_bytes().to_vec(),
            temp: temp_name(i),
            target: plan.targets[i].as_bytes().to_vec(),
            dev: e.identity.dev,
            ino: e.identity.ino,
        })
        .collect();
    let journal = Journal {
        version: JOURNAL_VERSION,
        items,
    };
    let Ok(bytes) = serde_json::to_vec(&journal) else {
        return report(Outcome::Stale, 0, 0);
    };
    if fsutil::write_new(journal_path, &bytes).is_err() {
        return report(Outcome::PendingRecovery, 0, 0);
    }

    let mut failure = None;
    // Phase 1: original → temporary.
    for item in &journal.items {
        if cancelled() {
            failure = Some(Outcome::Cancelled);
            break;
        }
        if let Err(error) =
            fsutil::rename_noreplace(&item.path(&item.original), &item.path(&item.temp))
        {
            failure = Some(if error.kind() == io::ErrorKind::Unsupported {
                Outcome::Unsupported
            } else {
                Outcome::RolledBack
            });
            break;
        }
    }
    // Phase 2: temporary → target.
    let mut renamed = 0;
    if failure.is_none() {
        for item in &journal.items {
            if cancelled() {
                failure = Some(Outcome::Cancelled);
                break;
            }
            if fsutil::rename_noreplace(&item.path(&item.temp), &item.path(&item.target)).is_err() {
                failure = Some(Outcome::RolledBack);
                break;
            }
            renamed += 1;
        }
    }
    match failure {
        None => {
            let _ = std::fs::remove_file(journal_path);
            report(Outcome::Completed, renamed, 0)
        }
        Some(outcome) => {
            let unrestored = roll_back(&journal.items);
            if unrestored == 0 {
                let _ = std::fs::remove_file(journal_path);
                report(outcome, 0, 0)
            } else {
                report(Outcome::NeedsRecovery, renamed, unrestored)
            }
        }
    }
}

fn located(item: &JournalItem, name: &[u8]) -> bool {
    std::fs::symlink_metadata(item.path(name))
        .is_ok_and(|m| m.dev() == item.dev && m.ino() == item.ino)
}

/// Moves every journaled item back to its original name, locating it by identity.
/// Returns how many items could not be restored.
fn roll_back(items: &[JournalItem]) -> usize {
    // Targets go to temporaries first so swaps and chains unwind without clobbering.
    for item in items {
        if located(item, &item.target) && !located(item, &item.original) {
            let _ = fsutil::rename_noreplace(&item.path(&item.target), &item.path(&item.temp));
        }
    }
    let mut unrestored = 0;
    for item in items {
        if located(item, &item.original) {
            continue;
        }
        if !(located(item, &item.temp)
            && fsutil::rename_noreplace(&item.path(&item.temp), &item.path(&item.original)).is_ok())
        {
            unrestored += 1;
        }
    }
    unrestored
}

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
pub struct PendingJournal {
    pub items: usize,
}

/// A journal left by an interrupted run, if any. Unreadable journals report zero items.
pub fn pending(journal_path: &Path) -> Option<PendingJournal> {
    let bytes = std::fs::read(journal_path).ok()?;
    let items = serde_json::from_slice::<Journal>(&bytes)
        .ok()
        .filter(|j| j.version == JOURNAL_VERSION)
        .map_or(0, |j| j.items.len());
    Some(PendingJournal { items })
}

/// Rolls an interrupted run back to the original names. Removes the journal when complete.
pub fn recover(journal_path: &Path) -> Report {
    let journal = std::fs::read(journal_path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Journal>(&b).ok())
        .filter(|j| j.version == JOURNAL_VERSION);
    let Some(journal) = journal else {
        return Report {
            outcome: Outcome::NeedsRecovery,
            renamed: 0,
            unrestored: 0,
        };
    };
    let unrestored = roll_back(&journal.items);
    if unrestored == 0 {
        let _ = std::fs::remove_file(journal_path);
        Report {
            outcome: Outcome::RolledBack,
            renamed: 0,
            unrestored: 0,
        }
    } else {
        Report {
            outcome: Outcome::NeedsRecovery,
            renamed: 0,
            unrestored,
        }
    }
}

/// Forgets an interrupted run without touching any file.
pub fn discard(journal_path: &Path) -> io::Result<()> {
    std::fs::remove_file(journal_path)
}

/// Rows grouped by folder for display, preserving deterministic order.
pub fn folders(plan: &Plan) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for row in &plan.rows {
        *out.entry(row.folder.clone()).or_insert(0) += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct Dir(PathBuf);

    impl Dir {
        fn new(tag: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "ldu-rename-{tag}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path.canonicalize().unwrap())
        }
        fn file(&self, name: &str) -> PathBuf {
            let p = self.0.join(name);
            fs::write(&p, name.as_bytes()).unwrap();
            p
        }
        fn names(&self) -> Vec<String> {
            let mut v: Vec<String> = fs::read_dir(&self.0)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            v.sort();
            v
        }
        fn journal(&self) -> PathBuf {
            self.0.with_extension("journal")
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
            let _ = fs::remove_file(self.journal());
        }
    }

    fn opts(search: &str, replace: &str) -> Options {
        Options {
            search: search.into(),
            replace: replace.into(),
            ..Options::default()
        }
    }

    fn prefix(text: &str) -> Options {
        Options {
            regex: true,
            ..opts("^", text)
        }
    }

    fn statuses(plan: &Plan) -> Vec<(String, Status)> {
        plan.rows
            .iter()
            .map(|r| (r.renamed.clone(), r.status))
            .collect()
    }

    #[test]
    fn deterministic_preview_with_enumeration_and_case() {
        let d = Dir::new("preview");
        let paths = vec![d.file("b.JPG"), d.file("a.jpg"), d.file("c.txt")];
        let selection = Selection::from_paths(paths.clone()).unwrap();
        let mut o = opts("^.*$", "photo-${start=1,padding=3}");
        o.regex = true;
        o.enumerate = true;
        o.scope = Scope::Stem;
        let plan = preview(&selection, &o).unwrap();
        assert_eq!(
            statuses(&plan),
            [
                ("photo-001.jpg".into(), Status::Rename),
                ("photo-002.JPG".into(), Status::Rename),
                ("photo-003.txt".into(), Status::Rename)
            ]
        );
        // Input order does not matter.
        let reversed = Selection::from_paths(paths.into_iter().rev()).unwrap();
        assert_eq!(statuses(&preview(&reversed, &o).unwrap()), statuses(&plan));
        // Extension scope with lowercase formatting.
        let o = Options {
            scope: Scope::Extension,
            case: Some(Case::Lower),
            ..Options::default()
        };
        let plan = preview(&selection, &o).unwrap();
        assert_eq!(plan.rows[1].renamed, "b.jpg");
        assert_eq!(plan.rows[0].status, Status::Unchanged);
    }

    #[test]
    fn literal_search_is_not_a_regex_and_replacement_is_not_expanded() {
        let d = Dir::new("literal");
        let s = Selection::from_paths([d.file("a.b.c (1).txt")]).unwrap();
        let plan = preview(&s, &opts(".", "$1")).unwrap();
        assert_eq!(plan.rows[0].renamed, "a$1b$1c (1)$1txt");
        let mut o = opts(r"\((\d)\)", "[$1]");
        o.regex = true;
        assert_eq!(preview(&s, &o).unwrap().rows[0].renamed, "a.b.c [1].txt");
        o.match_all = false;
        o.search = "A".into();
        o.regex = false;
        o.case_sensitive = true;
        assert_eq!(preview(&s, &o).unwrap().rows[0].status, Status::Unchanged);
    }

    #[test]
    fn title_case_follows_upstream_minor_words() {
        let d = Dir::new("title");
        let s = Selection::from_paths([d.file("the lord of the rings.MKV")]).unwrap();
        let o = Options {
            case: Some(Case::Title),
            ..Options::default()
        };
        assert_eq!(
            preview(&s, &o).unwrap().rows[0].renamed,
            "The Lord of the Rings.MKV"
        );
    }

    #[test]
    fn invalid_names_and_pattern_errors() {
        let d = Dir::new("invalid");
        let s = Selection::from_paths([d.file("x.txt")]).unwrap();
        assert_eq!(
            preview(&s, &opts("x.txt", "")).unwrap().rows[0].status,
            Status::InvalidEmpty
        );
        assert_eq!(
            preview(&s, &opts("x.txt", "..")).unwrap().rows[0].status,
            Status::InvalidReserved
        );
        assert_eq!(
            preview(&s, &opts("x", "a/b")).unwrap().rows[0].status,
            Status::InvalidCharacter
        );
        let long = "y".repeat(NAME_LIMIT);
        assert_eq!(
            preview(&s, &opts("x", &long)).unwrap().rows[0].status,
            Status::InvalidTooLong
        );
        let mut o = opts("(", "");
        o.regex = true;
        assert_eq!(
            preview(&s, &o).map(|_| ()),
            Err(RenameError::InvalidPattern)
        );
        assert_eq!(
            preview(&s, &opts(&"a".repeat(PATTERN_LIMIT + 1), "")).map(|_| ()),
            Err(RenameError::PatternTooLong)
        );
        // Catastrophic-backtracking patterns are linear in the regex crate.
        let mut o = opts("(a+)+$", "");
        o.regex = true;
        assert!(preview(&s, &o).is_ok());
        assert_eq!(Selection::from_paths([]).map(|s| s.is_empty()), Ok(true));
        assert_eq!(
            preview(&Selection::default(), &o).map(|_| ()),
            Err(RenameError::EmptySelection)
        );
    }

    #[test]
    fn unicode_and_case_collisions_block_the_plan() {
        let d = Dir::new("collide");
        let s = Selection::from_paths([d.file("one.txt"), d.file("two.txt")]).unwrap();
        // Both become "same.txt".
        let mut o = opts("^(one|two)", "same");
        o.regex = true;
        let plan = preview(&s, &o).unwrap();
        assert!(plan
            .rows
            .iter()
            .all(|r| r.status == Status::DuplicateTarget));
        assert!(!plan.executable());
        // Case-only and NFC/NFD differences collide.
        assert_eq!(collision_key("Straße.TXT"), collision_key("STRASSE.txt"));
        assert_eq!(collision_key("caf\u{e9}"), collision_key("cafe\u{301}"));
        assert_ne!(collision_key("a"), collision_key("b"));
        // An unselected existing file blocks.
        d.file("three.txt");
        let plan = preview(&s, &opts("one", "three")).unwrap();
        assert_eq!(plan.rows[0].status, Status::TargetExists);
    }

    #[test]
    fn swap_and_case_only_renames_execute() {
        let d = Dir::new("swap");
        let s = Selection::from_paths([d.file("a"), d.file("b"), d.file("lower")]).unwrap();
        let mut o = opts("^a$|^b$|^lower$", "");
        o.regex = true;
        // Build a swap a<->b plus a case-only rename lower -> LOWER.
        let mut plan = preview(&s, &o).unwrap();
        plan.targets = vec!["b".into(), "a".into(), "LOWER".into()];
        for (row, t) in plan.rows.iter_mut().zip(["b", "a", "LOWER"]) {
            row.renamed = t.into();
            row.status = Status::Rename;
        }
        let report = execute(&plan, &d.journal(), &|| false);
        assert_eq!(report.outcome, Outcome::Completed, "{report:?}");
        assert_eq!(d.names(), ["LOWER", "a", "b"]);
        assert_eq!(fs::read(d.0.join("a")).unwrap(), b"b");
        assert!(!d.journal().exists());
    }

    #[test]
    fn stale_plans_change_nothing() {
        let d = Dir::new("stale");
        let f = d.file("x.txt");
        let s = Selection::from_paths([f.clone()]).unwrap();
        let plan = preview(&s, &opts("x", "y")).unwrap();
        fs::write(&f, b"changed after preview").unwrap();
        assert_eq!(
            execute(&plan, &d.journal(), &|| false).outcome,
            Outcome::Stale
        );
        // A target created after preview also makes it stale (no clobber).
        let s = Selection::from_paths([f.clone()]).unwrap();
        let plan = preview(
            &s,
            &Options {
                scope: Scope::Stem,
                ..opts("x", "y")
            },
        )
        .unwrap();
        assert_eq!(plan.rows[0].renamed, "y.txt");
        d.file("y.txt");
        assert_eq!(
            execute(&plan, &d.journal(), &|| false).outcome,
            Outcome::Stale
        );
        assert_eq!(fs::read(d.0.join("y.txt")).unwrap(), b"y.txt");
        assert_eq!(d.names(), ["x.txt", "y.txt"]);
    }

    #[test]
    fn cancellation_rolls_back() {
        let d = Dir::new("cancel");
        let paths: Vec<_> = (0..20).map(|i| d.file(&format!("f{i:02}"))).collect();
        let s = Selection::from_paths(paths).unwrap();
        let plan = preview(&s, &opts("f", "g")).unwrap();
        let calls = std::cell::Cell::new(0);
        let report = execute(&plan, &d.journal(), &|| {
            calls.set(calls.get() + 1);
            calls.get() > 25
        });
        assert_eq!(report.outcome, Outcome::Cancelled);
        assert_eq!(
            d.names(),
            (0..20).map(|i| format!("f{i:02}")).collect::<Vec<_>>()
        );
        assert!(!d.journal().exists());
    }

    #[test]
    fn race_on_target_during_phase_two_rolls_back() {
        let d = Dir::new("race");
        let s = Selection::from_paths([d.file("a"), d.file("b")]).unwrap();
        let plan = preview(&s, &prefix("z")).unwrap();
        let dir = d.0.clone();
        let calls = std::cell::Cell::new(0);
        let report = execute(&plan, &d.journal(), &|| {
            calls.set(calls.get() + 1);
            // After phase 1, another process creates the second target.
            if calls.get() == 4 {
                fs::write(dir.join("zb"), b"intruder").unwrap();
            }
            false
        });
        assert_eq!(report.outcome, Outcome::RolledBack, "{report:?}");
        assert_eq!(d.names(), ["a", "b", "zb"]);
        assert_eq!(fs::read(d.0.join("zb")).unwrap(), b"intruder");
    }

    #[test]
    fn interrupted_run_is_recovered_by_identity() {
        let d = Dir::new("recover");
        let s = Selection::from_paths([d.file("a"), d.file("b")]).unwrap();
        let plan = preview(&s, &prefix("n")).unwrap();
        // Simulate a crash: journal written, one item at temp, one at target.
        let items: Vec<JournalItem> = plan
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| JournalItem {
                dir: e.dir.as_os_str().as_bytes().to_vec(),
                original: e.name.as_bytes().to_vec(),
                temp: temp_name(i),
                target: plan.targets[i].as_bytes().to_vec(),
                dev: e.identity.dev,
                ino: e.identity.ino,
            })
            .collect();
        fsutil::write_new(
            &d.journal(),
            &serde_json::to_vec(&Journal {
                version: 1,
                items: items.clone(),
            })
            .unwrap(),
        )
        .unwrap();
        fs::rename(
            items[0].path(&items[0].original),
            items[0].path(&items[0].temp),
        )
        .unwrap();
        fs::rename(
            items[1].path(&items[1].original),
            items[1].path(&items[1].target),
        )
        .unwrap();
        assert_eq!(pending(&d.journal()), Some(PendingJournal { items: 2 }));
        // A new run refuses while the journal exists.
        let s2 = Selection::from_paths([d.0.join("nb")]).unwrap();
        let p2 = preview(&s2, &opts("nb", "q")).unwrap();
        assert_eq!(
            execute(&p2, &d.journal(), &|| false).outcome,
            Outcome::PendingRecovery
        );
        let report = recover(&d.journal());
        assert_eq!(report.outcome, Outcome::RolledBack);
        assert_eq!(d.names(), ["a", "b"]);
        assert_eq!(pending(&d.journal()), None);
        // A corrupt journal is reported, never acted on.
        fs::write(d.journal(), b"{not json").unwrap();
        assert_eq!(pending(&d.journal()), Some(PendingJournal { items: 0 }));
        assert_eq!(recover(&d.journal()).outcome, Outcome::NeedsRecovery);
        discard(&d.journal()).unwrap();
    }

    #[test]
    fn symlinks_are_renamed_not_followed_and_nested_items_block() {
        let d = Dir::new("links");
        let target = d.file("real.txt");
        let link = d.0.join("link.txt");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let folder = d.0.join("folder");
        fs::create_dir(&folder).unwrap();
        let inner = folder.join("inner.txt");
        fs::write(&inner, b"").unwrap();
        let s = Selection::from_paths([link.clone(), folder.clone(), inner]).unwrap();
        let plan = preview(&s, &opts("link", "alias")).unwrap();
        let kinds: Vec<(&str, Kind, Status)> = plan
            .rows
            .iter()
            .map(|r| (r.original.as_str(), r.kind, r.status))
            .collect();
        assert!(kinds.contains(&("link.txt", Kind::Symlink, Status::Rename)));
        assert!(kinds.contains(&("inner.txt", Kind::File, Status::Nested)));
        assert!(!plan.executable());
        let s = Selection::from_paths([link]).unwrap();
        let plan = preview(&s, &opts("link", "alias")).unwrap();
        assert_eq!(
            execute(&plan, &d.journal(), &|| false).outcome,
            Outcome::Completed
        );
        assert!(fs::symlink_metadata(d.0.join("alias.txt"))
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(fs::read(&target).unwrap(), b"real.txt");
    }

    #[test]
    fn selection_limits_and_unreadable_paths() {
        let d = Dir::new("limits");
        let s = Selection::from_paths([
            d.0.join("missing"),
            PathBuf::from("relative"),
            PathBuf::from("/"),
        ])
        .unwrap();
        assert_eq!((s.len(), s.skipped), (0, 3));
        let many = (0..=ITEM_LIMIT).map(|i| d.0.join(format!("m{i}")));
        assert_eq!(
            Selection::from_paths(many).map(|_| ()),
            Err(RenameError::TooManyItems)
        );
    }

    #[test]
    fn thousand_file_preview_meets_budget() {
        let d = Dir::new("budget");
        let paths: Vec<_> = (0..1000)
            .map(|i| {
                d.file(&format!(
                    "Ünïcode фото {i:04} {}.jpg",
                    if i % 2 == 0 { "A" } else { "a" }
                ))
            })
            .collect();
        let s = Selection::from_paths(paths).unwrap();
        let mut o = opts(r"(\d+)", "${start=1,padding=5}");
        o.regex = true;
        o.enumerate = true;
        let started = std::time::Instant::now();
        let plan = preview(&s, &o).unwrap();
        let elapsed = started.elapsed();
        assert_eq!(plan.rows.len(), 1000);
        eprintln!("BUDGET rename preview 1000: {elapsed:?}");
        // Debug builds are slower; the release budget is 500 ms (docs/PERFORMANCE_BUDGETS.md).
        let limit = if cfg!(debug_assertions) { 5000 } else { 500 };
        assert!(elapsed.as_millis() < limit, "{elapsed:?}");
    }

    #[test]
    fn property_preview_is_total_deterministic_and_blocks_all_collisions() {
        let d = Dir::new("prop");
        let mut rng = crate::Rng::new(0x5EED);
        let mut paths = Vec::new();
        for i in 0..60 {
            let name = format!("{i:02}{}", rng.text(12).replace(['/', '\0'], "_"));
            let path = d.0.join(&name);
            if name.len() <= NAME_LIMIT && fs::write(&path, b"").is_ok() {
                paths.push(path);
            }
        }
        let selection = Selection::from_paths(paths).unwrap();
        for _ in 0..300 {
            let o = Options {
                search: rng.text(4),
                replace: rng.text(6),
                regex: rng.below(2) == 0,
                case_sensitive: rng.below(2) == 0,
                match_all: rng.below(2) == 0,
                scope: [Scope::Name, Scope::Stem, Scope::Extension][rng.below(3) as usize],
                case: [
                    None,
                    Some(Case::Upper),
                    Some(Case::Lower),
                    Some(Case::Title),
                    Some(Case::Capitalize),
                ][rng.below(5) as usize],
                enumerate: rng.below(2) == 0,
                include_files: true,
                include_folders: true,
            };
            let Ok(plan) = preview(&selection, &o) else {
                continue;
            };
            let again = preview(&selection, &o).unwrap();
            assert_eq!(plan.rows, again.rows, "deterministic");
            // No two final names in one folder share a collision key unless blocked.
            let mut keys = std::collections::HashMap::new();
            for (row, target) in plan.rows.iter().zip(&plan.targets) {
                if row.status == Status::Rename || row.status == Status::Unchanged {
                    let key = collision_key(&target.to_string_lossy());
                    assert!(
                        keys.insert(key, ()).is_none(),
                        "unblocked collision: {:?}",
                        plan.rows
                    );
                }
                if row.status == Status::Rename {
                    assert!(validate(&row.renamed).is_none());
                }
            }
        }
    }
}
