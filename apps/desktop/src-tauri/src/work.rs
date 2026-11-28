// SPDX-License-Identifier: MIT
//! Host state for the Stage 2 file utilities. Paths never come from the page: they arrive from
//! a drop on the dashboard window or the native file panel, and the page only sees display
//! names. Plans and jobs are identified by host-assigned numbers.

use forgetoys_core::{
    registry::UtilityId,
    rename::{self, Plan, Selection},
    resize::{self, ItemResult},
};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::JoinHandle,
};

/// Rows returned to the page per preview. Larger plans report counts only beyond this.
pub const PREVIEW_ROWS: usize = 2_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DropTarget {
    BatchRename,
    ImageResizer,
    QuickPreview,
    TextExtractor,
    FileLocksmith,
}

impl DropTarget {
    pub fn scoped_selection(self) -> bool {
        matches!(
            self,
            Self::QuickPreview | Self::TextExtractor | Self::FileLocksmith
        )
    }

    pub fn multiple_selection(self) -> bool {
        !matches!(self, Self::QuickPreview | Self::TextExtractor)
    }

    pub fn utility(self) -> UtilityId {
        match self {
            Self::BatchRename => UtilityId::BatchRename,
            Self::ImageResizer => UtilityId::ImageResizer,
            Self::QuickPreview => UtilityId::QuickPreview,
            Self::TextExtractor => UtilityId::TextExtractor,
            Self::FileLocksmith => UtilityId::FileLocksmith,
        }
    }
}

#[derive(Default)]
pub struct Work {
    pub drop_target: Option<DropTarget>,
    selection_epoch: u64,
    rename_selection: Selection,
    pub preview: crate::preview_work::PreviewWork,
    pub ocr: crate::ocr_work::Work,
    pub locksmith: crate::locksmith_work::Work,
    rename_plan: Option<(u64, Plan)>,
    rename_cancel: Arc<AtomicBool>,
    resize_selection: Vec<PathBuf>,
    resize_job: Option<ResizeJob>,
    next_id: u64,
}

struct ResizeJob {
    id: u64,
    cancel: Arc<AtomicBool>,
    progress: Arc<Mutex<ResizeProgress>>,
    handle: Option<JoinHandle<()>>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ResizeProgress {
    pub job: u64,
    pub running: bool,
    pub done: usize,
    pub total: usize,
    pub results: Vec<ItemResult>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SelectionSummary {
    pub count: usize,
    pub skipped: usize,
    pub names: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Preview {
    pub plan: u64,
    pub rows: Vec<rename::Row>,
    pub total: usize,
    pub renames: usize,
    pub blocked: usize,
    pub executable: bool,
}

const NAME_SAMPLE: usize = 200;

fn names<'a>(paths: impl Iterator<Item = &'a Path>) -> Vec<String> {
    paths
        .take(NAME_SAMPLE)
        .map(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        })
        .collect()
}

impl Work {
    fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub fn set_drop_target(&mut self, target: Option<DropTarget>) {
        if self.drop_target != target {
            for scoped in [
                DropTarget::QuickPreview,
                DropTarget::TextExtractor,
                DropTarget::FileLocksmith,
            ] {
                if self.drop_target == Some(scoped) || target == Some(scoped) {
                    self.selection_epoch += 1;
                    self.clear(scoped);
                }
            }
        }
        self.drop_target = target;
    }

    pub fn selection_epoch(&self) -> u64 {
        self.selection_epoch
    }

    /// Accepts user-chosen paths for the given utility. Returns the new summary.
    pub fn select(
        &mut self,
        target: DropTarget,
        paths: Vec<PathBuf>,
    ) -> Result<SelectionSummary, rename::RenameError> {
        match target {
            DropTarget::BatchRename => {
                self.rename_selection = Selection::from_paths(paths)?;
                self.rename_plan = None;
                Ok(self.rename_summary())
            }
            DropTarget::ImageResizer => {
                if paths.len() > resize::ITEM_LIMIT {
                    return Err(rename::RenameError::TooManyItems);
                }
                let mut paths: Vec<PathBuf> =
                    paths.into_iter().filter(|p| p.is_absolute()).collect();
                paths.sort();
                paths.dedup();
                self.resize_selection = paths;
                Ok(self.resize_summary())
            }
            DropTarget::QuickPreview => {
                self.preview.select(paths);
                Ok(self.quick_preview_summary())
            }
            DropTarget::TextExtractor => {
                self.ocr.select(paths);
                Ok(self.ocr_summary())
            }
            DropTarget::FileLocksmith => {
                self.locksmith.select(paths);
                Ok(self.locksmith_summary())
            }
        }
    }

    pub fn clear(&mut self, target: DropTarget) {
        match target {
            DropTarget::BatchRename => {
                self.rename_selection = Selection::default();
                self.rename_plan = None;
            }
            DropTarget::ImageResizer => self.resize_selection.clear(),
            DropTarget::QuickPreview => self.preview.clear(),
            DropTarget::TextExtractor => self.ocr.clear(),
            DropTarget::FileLocksmith => self.locksmith.clear(),
        }
    }

    pub fn locksmith_summary(&self) -> SelectionSummary {
        let names = self.locksmith.names();
        SelectionSummary {
            count: names.len(),
            skipped: 0,
            names,
        }
    }

    pub fn ocr_summary(&self) -> SelectionSummary {
        let names: Vec<_> = self.ocr.selection().into_iter().collect();
        SelectionSummary {
            count: names.len(),
            skipped: 0,
            names,
        }
    }

    pub fn quick_preview_summary(&self) -> SelectionSummary {
        let names: Vec<_> = self
            .preview
            .selected_name()
            .map(str::to_owned)
            .into_iter()
            .collect();
        SelectionSummary {
            count: names.len(),
            skipped: 0,
            names,
        }
    }

    pub fn rename_summary(&self) -> SelectionSummary {
        SelectionSummary {
            count: self.rename_selection.len(),
            skipped: self.rename_selection.skipped,
            names: Vec::new(),
        }
    }

    pub fn resize_summary(&self) -> SelectionSummary {
        SelectionSummary {
            count: self.resize_selection.len(),
            skipped: 0,
            names: names(self.resize_selection.iter().map(PathBuf::as_path)),
        }
    }

    pub fn preview(&mut self, options: &rename::Options) -> Result<Preview, rename::RenameError> {
        let plan = rename::preview(&self.rename_selection, options)?;
        let id = self.id();
        let preview = Preview {
            plan: id,
            rows: plan.rows.iter().take(PREVIEW_ROWS).cloned().collect(),
            total: plan.rows.len(),
            renames: plan.renames(),
            blocked: plan.blocked(),
            executable: plan.executable(),
        };
        self.rename_plan = Some((id, plan));
        Ok(preview)
    }

    /// Takes the previewed plan if `id` matches the latest preview. A plan executes once.
    pub fn take_plan(&mut self, id: u64) -> Option<(Plan, Arc<AtomicBool>)> {
        match self.rename_plan.take() {
            Some((current, plan)) if current == id => {
                self.rename_cancel = Arc::new(AtomicBool::new(false));
                Some((plan, self.rename_cancel.clone()))
            }
            other => {
                self.rename_plan = other;
                None
            }
        }
    }

    pub fn after_rename(&mut self) {
        // Names changed on disk; the old selection would be stale.
        self.rename_selection = Selection::default();
    }

    pub fn cancel_rename(&self) {
        self.rename_cancel.store(true, Ordering::Release);
    }

    pub fn start_resize(&mut self, options: resize::Options) -> Result<u64, resize::OptionsError> {
        options.validate()?;
        if self.resize_running() {
            return Err(resize::OptionsError::TooManyItems);
        }
        self.finish_resize();
        let id = self.id();
        let paths = self.resize_selection.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(Mutex::new(ResizeProgress {
            job: id,
            running: true,
            done: 0,
            total: paths.len(),
            results: Vec::new(),
        }));
        let (worker_cancel, worker_progress) = (cancel.clone(), progress.clone());
        let handle = std::thread::Builder::new()
            .name("ldu-image-resizer".into())
            .spawn(move || {
                let stop = || worker_cancel.load(Ordering::Acquire);
                let _ = resize::resize_all(&paths, &options, &stop, &mut |done, result| {
                    if let Ok(mut p) = worker_progress.lock() {
                        p.done = done;
                        p.results.push(result.clone());
                    }
                });
                if let Ok(mut p) = worker_progress.lock() {
                    p.running = false;
                }
            })
            .map_err(|_| resize::OptionsError::TooManyItems)?;
        self.resize_job = Some(ResizeJob {
            id,
            cancel,
            progress,
            handle: Some(handle),
        });
        Ok(id)
    }

    pub fn resize_running(&self) -> bool {
        self.resize_job
            .as_ref()
            .is_some_and(|job| job.progress.lock().map(|p| p.running).unwrap_or(false))
    }

    pub fn resize_status(&self) -> Option<ResizeProgress> {
        let job = self.resize_job.as_ref()?;
        job.progress.lock().ok().map(|p| p.clone())
    }

    pub fn cancel_resize(&self, id: u64) -> bool {
        match &self.resize_job {
            Some(job) if job.id == id => {
                job.cancel.store(true, Ordering::Release);
                true
            }
            _ => false,
        }
    }

    fn finish_resize(&mut self) {
        if let Some(mut job) = self.resize_job.take() {
            job.cancel.store(true, Ordering::Release);
            if let Some(handle) = job.handle.take() {
                let _ = handle.join();
            }
        }
    }

    /// Disabling a utility or quitting stops its work and forgets its selection.
    pub fn stop(&mut self, target: DropTarget) {
        match target {
            DropTarget::BatchRename => {
                self.cancel_rename();
                self.clear(target);
            }
            DropTarget::ImageResizer => {
                self.finish_resize();
                self.clear(target);
            }
            DropTarget::QuickPreview => self.preview.clear(),
            DropTarget::TextExtractor => self.ocr.clear(),
            DropTarget::FileLocksmith => self.locksmith.clear(),
        }
        if self.drop_target == Some(target) {
            self.set_drop_target(None);
        }
    }

    pub fn shutdown(&mut self) {
        self.stop(DropTarget::BatchRename);
        self.stop(DropTarget::ImageResizer);
        self.stop(DropTarget::QuickPreview);
        self.stop(DropTarget::TextExtractor);
        self.stop(DropTarget::FileLocksmith);
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        self.shutdown();
    }
}
