// SPDX-License-Identifier: MIT
use forgetoys_core::ocr::{self, Control, Error, Language, Raster};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread::JoinHandle,
};
use tauri::AppHandle;

#[cfg(target_os = "macos")]
#[path = "vision.rs"]
mod adapter;

#[cfg(not(target_os = "macos"))]
mod adapter {
    use super::*;
    pub const REGION_AVAILABLE: bool = false;

    pub fn languages() -> Vec<Language> {
        vec![]
    }

    pub fn recognize(_: &Raster, _: Language, _: &Control) -> Result<String, Error> {
        Err(Error::EngineUnavailable)
    }

    pub fn region(_: &AppHandle, _: &Control) -> Result<Raster, Error> {
        Err(Error::CaptureUnavailable)
    }
}

pub use adapter::{languages, REGION_AVAILABLE};

enum Source {
    Image(PathBuf),
    Region(AppHandle),
}

#[derive(Default)]
pub struct Work {
    selected: Option<PathBuf>,
    status: Option<Status>,
    worker: Option<Worker>,
}

struct Worker {
    control: Arc<Control>,
    recognizing: Arc<AtomicBool>,
    result: Option<mpsc::Receiver<Result<String, Error>>>,
    handle: JoinHandle<()>,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Status {
    Region,
    Running,
    Result { text: String },
    Failed { error: Error },
}

struct PlatformEngine;
impl ocr::Engine for PlatformEngine {
    fn recognize(
        &self,
        image: &Raster,
        language: Language,
        control: &Control,
    ) -> Result<String, Error> {
        adapter::recognize(image, language, control)
    }
}

impl Work {
    pub fn select(&mut self, mut paths: Vec<PathBuf>) {
        self.clear();
        if paths.len() != 1 {
            self.status = Some(Status::Failed {
                error: Error::ChooseOne,
            });
            return;
        }
        self.selected = paths.pop();
        self.status = None;
    }

    pub fn selection(&self) -> Option<String> {
        self.selected
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
    }

    pub fn image(&mut self, language: Language) -> Result<(), Error> {
        let path = self.selected.clone().ok_or(Error::MissingImage)?;
        self.start(Source::Image(path), language)
    }

    pub fn region(&mut self, app: AppHandle, language: Language) -> Result<(), Error> {
        if !REGION_AVAILABLE {
            return Err(Error::CaptureUnavailable);
        }
        self.start(Source::Region(app), language)
    }

    fn start(&mut self, source: Source, language: Language) -> Result<(), Error> {
        self.advance();
        if self.worker.is_some() {
            return Err(Error::EngineUnavailable);
        }
        if !languages().contains(&language) {
            return Err(Error::LanguageUnavailable);
        }

        let is_region = matches!(source, Source::Region(_));
        let limit = if is_region {
            ocr::REGION_SELECTION_LIMIT
        } else {
            ocr::RECOGNITION_LIMIT
        };
        let control = Arc::new(Control::new(limit));
        let job = control.clone();
        let recognizing = Arc::new(AtomicBool::new(!is_region));
        let phase = recognizing.clone();
        let (send, result) = mpsc::sync_channel(1);
        let handle = std::thread::Builder::new()
            .name("forgetoys-ocr".into())
            .spawn(move || {
                let result = match source {
                    Source::Image(path) => Raster::from_file(&path, &job)
                        .and_then(|image| ocr::recognize(&PlatformEngine, &image, language, &job)),
                    Source::Region(app) => adapter::region(&app, &job).and_then(|image| {
                        job.next_phase(ocr::RECOGNITION_LIMIT)?;
                        phase.store(true, Ordering::Release);
                        ocr::recognize(&PlatformEngine, &image, language, &job)
                    }),
                };
                let _ = send.send(result);
            })
            .map_err(|_| Error::EngineUnavailable)?;
        self.worker = Some(Worker {
            control,
            recognizing,
            result: Some(result),
            handle,
        });
        self.status = Some(if is_region {
            Status::Region
        } else {
            Status::Running
        });
        Ok(())
    }

    fn advance(&mut self) {
        if self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.handle.is_finished())
        {
            let worker = self.worker.take().expect("finished worker");
            let _ = worker.handle.join();
            if let Some(result) = worker.result {
                self.status = Some(
                    match result.try_recv().unwrap_or(Err(Error::EngineFailed)) {
                        Ok(text) => Status::Result { text },
                        Err(error) => Status::Failed { error },
                    },
                );
            }
        }
    }

    pub fn status(&mut self) -> Option<Status> {
        self.advance();
        if let Some(worker) = self
            .worker
            .as_mut()
            .filter(|worker| worker.result.is_some())
        {
            if let Err(error) = worker.control.check() {
                worker.result = None;
                self.status = Some(Status::Failed { error });
            } else if worker.recognizing.load(Ordering::Acquire) {
                self.status = Some(Status::Running);
            }
        }
        self.status.clone()
    }

    pub fn can_copy(&self) -> bool {
        matches!(self.status, Some(Status::Result { .. }))
    }

    pub fn cancel(&mut self) {
        if let Some(worker) = &mut self.worker {
            worker.control.cancel();
            worker.result = None;
        }
        self.status = None;
        self.advance();
    }

    pub fn clear(&mut self) {
        self.selected = None;
        self.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn timed_out_work_discards_text_while_the_worker_drains() {
        let (finish, stop) = mpsc::sync_channel(1);
        let (send, result) = mpsc::sync_channel(1);
        let handle = std::thread::spawn(move || {
            stop.recv().unwrap();
            assert!(send.send(Ok("late text".into())).is_err());
        });
        let mut work = Work {
            worker: Some(Worker {
                control: Arc::new(Control::new(Duration::ZERO)),
                recognizing: Arc::new(AtomicBool::new(true)),
                result: Some(result),
                handle,
            }),
            ..Work::default()
        };
        assert!(matches!(
            work.status(),
            Some(Status::Failed {
                error: Error::TimedOut
            })
        ));
        assert!(work.worker.is_some());
        assert!(!work.can_copy());
        work.clear();
        assert!(work.status().is_none());
        finish.send(()).unwrap();
        work.worker.take().unwrap().handle.join().unwrap();
    }
}
