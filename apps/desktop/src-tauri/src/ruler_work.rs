// SPDX-License-Identifier: MIT
use forgetoys_core::ruler::{Error, Measurement, Mode, Value};
use serde::Serialize;
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};
use tauri::AppHandle;

#[cfg(target_os = "macos")]
#[path = "ruler_macos.rs"]
mod adapter;

#[cfg(not(target_os = "macos"))]
mod adapter {
    use super::*;
    pub(super) fn open(_: &AppHandle, _: Mode) -> Result<(u64, mpsc::Receiver<Event>), Error> {
        Err(Error::Unavailable)
    }
    pub(super) fn close(_: &AppHandle, _: u64) {}
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
enum Event {
    Opened,
    Finished(Result<Measurement, Error>),
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Status {
    Opening,
    Active,
    Measured { measurement: Measurement },
    Failed { error: Error },
}

struct Session {
    ticket: u64,
    events: mpsc::Receiver<Event>,
    deadline: Instant,
}

#[derive(Default)]
pub struct Work {
    pub scoped: bool,
    session: Option<Session>,
    status: Option<Status>,
}

impl Work {
    pub fn start(&mut self, app: &AppHandle, mode: Mode) -> Result<(), Error> {
        self.advance(app);
        if self.session.is_some() {
            return Err(Error::Busy);
        }
        let (ticket, events) = adapter::open(app, mode)?;
        self.session = Some(Session {
            ticket,
            events,
            deadline: Instant::now() + Duration::from_secs(32),
        });
        self.status = Some(Status::Opening);
        Ok(())
    }

    fn advance(&mut self, app: &AppHandle) {
        let Some(session) = &self.session else {
            return;
        };
        loop {
            match session.events.try_recv() {
                Ok(Event::Opened) => self.status = Some(Status::Active),
                Ok(Event::Finished(result)) => {
                    self.session = None;
                    self.status = Some(match result {
                        Ok(measurement) => Status::Measured { measurement },
                        Err(error) => Status::Failed { error },
                    });
                    return;
                }
                Err(mpsc::TryRecvError::Empty) if Instant::now() < session.deadline => return,
                Err(error) => {
                    let failure = if error == mpsc::TryRecvError::Empty {
                        Error::TimedOut
                    } else {
                        Error::Unavailable
                    };
                    self.cancel(app);
                    self.status = Some(Status::Failed { error: failure });
                    return;
                }
            }
        }
    }

    pub fn status(&mut self, app: &AppHandle) -> Option<Status> {
        self.advance(app);
        self.status.clone()
    }

    pub fn copied_text(&self) -> Option<String> {
        let Some(Status::Measured { measurement }) = &self.status else {
            return None;
        };
        Some(match measurement.value {
            Value::Length { length } => format!(
                "{:.2} pt / {:.2} display backing px",
                length.points, length.backing_pixels
            ),
            Value::Bounds { width, height } => format!(
                "{:.2} × {:.2} pt / {:.2} × {:.2} display backing px",
                width.points, height.points, width.backing_pixels, height.backing_pixels
            ),
        })
    }

    pub fn cancel(&mut self, app: &AppHandle) {
        if let Some(session) = self.session.take() {
            adapter::close(app, session.ticket);
        }
        self.status = None;
    }

    pub fn leave(&mut self, app: &AppHandle) {
        self.scoped = false;
        self.cancel(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use forgetoys_core::ruler::Units;

    #[test]
    fn copy_formats_only_a_completed_host_measurement() {
        assert!(Work::default().copied_text().is_none());
        let work = Work {
            status: Some(Status::Measured {
                measurement: Measurement {
                    mode: Mode::BoundingBox,
                    value: Value::Bounds {
                        width: Units {
                            points: 120.0,
                            backing_pixels: 240.0,
                        },
                        height: Units {
                            points: 160.0,
                            backing_pixels: 320.0,
                        },
                    },
                },
            }),
            ..Work::default()
        };
        assert_eq!(
            work.copied_text().as_deref(),
            Some("120.00 × 160.00 pt / 240.00 × 320.00 display backing px")
        );
    }
}
