// SPDX-License-Identifier: MIT
//! Dashboard-owned Quick Preview jobs, with at most one worker and one pending selection.
use forgetoys_core::preview::{self, Content, Encoding, Error};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread::JoinHandle,
};

type PreviewResult = Result<Content, Error>;

#[derive(Default)]
pub struct PreviewWork {
    next_id: u64,
    current: Option<Selection>,
    worker: Option<Worker>,
}

struct Selection {
    id: u64,
    name: String,
    pending: Option<PathBuf>,
    result: Option<PreviewResult>,
}

struct Worker {
    cancel: Arc<AtomicBool>,
    result: Option<mpsc::Receiver<PreviewResult>>,
    handle: JoinHandle<()>,
}

#[derive(Serialize)]
pub struct Status {
    id: u64,
    name: String,
    #[serde(flatten)]
    body: Body,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum Body {
    Loading,
    Text { text: String, encoding: Encoding },
    Image { width: u32, height: u32 },
    Failed { error: Error },
}

impl PreviewWork {
    pub fn select(&mut self, mut paths: Vec<PathBuf>) {
        self.clear();
        self.next_id += 1;
        if paths.len() != 1 {
            self.current = Some(Selection {
                id: self.next_id,
                name: String::new(),
                pending: None,
                result: Some(Err(Error::ChooseOne)),
            });
        } else if let Some(path) = paths.pop() {
            self.current = Some(Selection {
                id: self.next_id,
                name: path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                pending: Some(path),
                result: None,
            });
            self.advance();
        }
    }

    pub fn clear(&mut self) {
        self.current = None;
        if let Some(worker) = &mut self.worker {
            worker.cancel.store(true, Ordering::Release);
            // Release any completed payload immediately, even if the thread is still exiting.
            worker.result = None;
        }
    }

    fn advance(&mut self) {
        if self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.handle.is_finished())
        {
            let worker = self.worker.take().expect("finished worker exists");
            let _ = worker.handle.join();
            if let (Some(selection), Some(receiver)) = (&mut self.current, worker.result) {
                selection.result = Some(receiver.try_recv().unwrap_or(Err(Error::ReadFailed)));
            }
        }
        if self.worker.is_some() {
            return;
        }
        let Some(selection) = &mut self.current else {
            return;
        };
        let Some(path) = selection.pending.take() else {
            return;
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let token = cancel.clone();
        let (send, receive) = mpsc::sync_channel(1);
        match std::thread::Builder::new()
            .name("forgetoys-preview".into())
            .spawn(move || {
                let result = preview::load(&path, &|| token.load(Ordering::Acquire));
                let _ = send.send(result);
            }) {
            Ok(handle) => {
                self.worker = Some(Worker {
                    cancel,
                    result: Some(receive),
                    handle,
                })
            }
            Err(_) => selection.result = Some(Err(Error::ReadFailed)),
        }
    }

    pub fn status(&mut self) -> Option<Status> {
        self.advance();
        let current = self.current.as_ref()?;
        let body = match current.result.as_ref() {
            None => Body::Loading,
            Some(Ok(Content::Text { text, encoding })) => Body::Text {
                text: text.clone(),
                encoding: *encoding,
            },
            Some(Ok(Content::Image { width, height, .. })) => Body::Image {
                width: *width,
                height: *height,
            },
            Some(Err(error)) => Body::Failed { error: *error },
        };
        Some(Status {
            id: current.id,
            name: current.name.clone(),
            body,
        })
    }

    pub fn pixels(&self, id: u64) -> Option<Vec<u8>> {
        let current = self.current.as_ref().filter(|current| current.id == id)?;
        match current.result.as_ref()? {
            Ok(Content::Image { rgba, .. }) => Some(rgba.clone()),
            _ => None,
        }
    }

    pub fn selected_name(&self) -> Option<&str> {
        self.current
            .as_ref()
            .map(|selection| selection.name.as_str())
            .filter(|name| !name.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn replacement_and_clear_discard_previous_work_and_payloads() {
        let mut work = PreviewWork::default();
        work.select(vec![PathBuf::from("/missing-first.png")]);
        let first = work.current.as_ref().unwrap().id;
        assert!(work.worker.is_some());
        work.select(vec![PathBuf::from("/missing-second.txt")]);
        let second_id = work.current.as_ref().unwrap().id;
        assert_ne!(first, second_id);
        assert!(work.pixels(first).is_none());
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let status = work.status().unwrap();
            assert_eq!(status.id, second_id);
            if !matches!(status.body, Body::Loading) {
                assert!(matches!(
                    status.body,
                    Body::Failed {
                        error: Error::UnsafeFile
                    }
                ));
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        work.clear();
        assert!(work.status().is_none());
        assert!(work.worker.is_none());
        work.select(vec![PathBuf::from("/one.txt"), PathBuf::from("/two.txt")]);
        assert!(matches!(
            work.status().unwrap().body,
            Body::Failed {
                error: Error::ChooseOne
            }
        ));
        assert!(work.worker.is_none());
    }
}
