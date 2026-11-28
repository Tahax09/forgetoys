// SPDX-License-Identifier: MIT
use forgetoys_core::locksmith::{self, Control, Error, Report, MAX_SELECTION, SCAN_TIME};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{mpsc, Arc},
    thread::JoinHandle,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Work {
    selection: Vec<PathBuf>,
    status: Option<Status>,
    worker: Option<Worker>,
}

struct Worker {
    control: Arc<Control>,
    // Allow a cooperative deadline to return validated partial rows before failing a stuck call.
    visible_until: Instant,
    result: Option<mpsc::Receiver<Result<Report, Error>>>,
    handle: JoinHandle<()>,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Status {
    Running,
    Ready { report: Report },
    Failed { error: Error },
}

impl Work {
    pub fn select(&mut self, paths: Vec<PathBuf>) {
        self.clear();
        if paths.len() > MAX_SELECTION {
            self.status = Some(Status::Failed {
                error: Error::TooManyItems,
            });
        } else {
            self.selection = paths;
        }
    }

    pub fn names(&self) -> Vec<String> {
        self.selection
            .iter()
            .map(|path| {
                path.file_name().map_or_else(
                    || "Filesystem root".into(),
                    |name| locksmith::display_name(&name.to_string_lossy()),
                )
            })
            .collect()
    }

    pub fn start(&mut self) -> Result<(), Error> {
        self.advance();
        if self.worker.is_some() {
            return Err(Error::Busy);
        }
        if self.selection.is_empty() {
            return Err(Error::MissingSelection);
        }
        let selection = self.selection.clone();
        let control = Arc::new(Control::new(SCAN_TIME));
        let task = control.clone();
        let (send, result) = mpsc::sync_channel(1);
        let handle = std::thread::Builder::new()
            .name("forgetoys-locksmith".into())
            .spawn(move || {
                let _ = send.send(locksmith::scan(&selection, &task));
            })
            .map_err(|_| Error::Unavailable)?;
        self.worker = Some(Worker {
            control,
            visible_until: Instant::now() + SCAN_TIME + Duration::from_millis(350),
            result: Some(result),
            handle,
        });
        self.status = Some(Status::Running);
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
                self.status = Some(match result.try_recv().unwrap_or(Err(Error::Unavailable)) {
                    Ok(report) => Status::Ready { report },
                    Err(error) => Status::Failed { error },
                });
            }
        }
    }

    pub fn status(&mut self) -> Option<Status> {
        self.advance();
        if let Some(worker) = self.worker.as_mut() {
            if worker.result.is_some() && Instant::now() >= worker.visible_until {
                worker.control.cancel();
                worker.result = None;
                self.status = Some(Status::Failed {
                    error: Error::TimedOut,
                });
            }
        }
        self.status.clone()
    }

    pub fn cancel(&mut self) {
        if let Some(worker) = self.worker.as_mut() {
            worker.control.cancel();
            worker.result = None;
        }
        self.status = None;
        self.advance();
    }

    pub fn clear(&mut self) {
        self.cancel();
        self.selection.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_and_expired_scans_release_results_without_starting_another_worker() {
        let (finish, wait) = mpsc::sync_channel(1);
        let (send, result) = mpsc::sync_channel(1);
        let handle = std::thread::spawn(move || {
            wait.recv().unwrap();
            assert!(send.send(Err(Error::Unavailable)).is_err());
        });
        let mut work = Work::default();
        work.select(vec![PathBuf::from("/chosen/a.txt")]);
        work.worker = Some(Worker {
            control: Arc::new(Control::new(SCAN_TIME)),
            visible_until: Instant::now(),
            result: Some(result),
            handle,
        });
        assert!(matches!(
            work.status(),
            Some(Status::Failed {
                error: Error::TimedOut
            })
        ));
        assert_eq!(work.start(), Err(Error::Busy));
        assert_eq!(work.names(), ["a.txt"]);
        work.clear();
        assert!(work.status().is_none() && work.names().is_empty());
        finish.send(()).unwrap();
        work.worker.take().unwrap().handle.join().unwrap();
    }
}
