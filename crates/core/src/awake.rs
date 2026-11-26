// SPDX-License-Identifier: MIT
//! Awake: a time-bounded or indefinite request to keep the computer awake, held through a
//! platform lease (macOS IOPM assertion, XDG Inhibit portal on Linux). This module owns the
//! state machine and the lease lifetime; the platform backend only acquires and releases.
//!
//! Upstream PowerToys Awake offers "keep awake indefinitely", "for a time interval", "until a
//! time" and "keep screen on". Here: off, timed (1 minute to 24 hours) and indefinite, with an
//! optional display flag. "Until a time" maps to a timed request computed by the page.

use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

pub const MAX_MINUTES: u32 = 24 * 60;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case", tag = "mode")]
pub enum Request {
    Off,
    Timed { minutes: u32, keep_display: bool },
    Indefinite { keep_display: bool },
}

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum AwakeError {
    InvalidDuration,
    /// The platform refused or does not offer the lease.
    Unavailable,
}

/// Acquires a platform lease. Dropping the returned lease must release it.
pub trait Backend: Send {
    fn acquire(&mut self, keep_display: bool) -> Result<Box<dyn Lease>, AwakeError>;
}

pub trait Lease: Send {}

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
pub struct Status {
    pub active: bool,
    pub indefinite: bool,
    pub keep_display: bool,
    /// Whole seconds left for a timed request.
    pub remaining_seconds: Option<u64>,
}

pub struct Awake {
    backend: Box<dyn Backend>,
    lease: Option<Box<dyn Lease>>,
    deadline: Option<Instant>,
    keep_display: bool,
}

impl Awake {
    pub fn new(backend: Box<dyn Backend>) -> Self {
        Self {
            backend,
            lease: None,
            deadline: None,
            keep_display: false,
        }
    }

    /// Applies a request. Any previous lease is released first, so a failed request leaves the
    /// computer in its normal sleep state rather than in a stale one.
    pub fn apply(&mut self, request: Request, now: Instant) -> Result<Status, AwakeError> {
        self.release();
        let (deadline, keep_display) = match request {
            Request::Off => return Ok(self.status(now)),
            Request::Timed {
                minutes,
                keep_display,
            } => {
                if minutes == 0 || minutes > MAX_MINUTES {
                    return Err(AwakeError::InvalidDuration);
                }
                (
                    Some(now + Duration::from_secs(u64::from(minutes) * 60)),
                    keep_display,
                )
            }
            Request::Indefinite { keep_display } => (None, keep_display),
        };
        self.lease = Some(self.backend.acquire(keep_display)?);
        self.deadline = deadline;
        self.keep_display = keep_display;
        Ok(self.status(now))
    }

    /// Releases the lease when a timed request has expired. Returns true if it just expired.
    pub fn tick(&mut self, now: Instant) -> bool {
        if self.lease.is_some() && self.deadline.is_some_and(|d| now >= d) {
            self.release();
            return true;
        }
        false
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.deadline.filter(|_| self.lease.is_some())
    }

    pub fn release(&mut self) {
        self.lease = None;
        self.deadline = None;
        self.keep_display = false;
    }

    pub fn status(&self, now: Instant) -> Status {
        let active = self.lease.is_some();
        Status {
            active,
            indefinite: active && self.deadline.is_none(),
            keep_display: active && self.keep_display,
            remaining_seconds: self
                .deadline
                .filter(|_| active)
                .map(|d| d.saturating_duration_since(now).as_secs_f64().ceil() as u64),
        }
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        self.release();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicI32, Ordering},
        Arc,
    };

    struct Counting(Arc<AtomicI32>, bool);
    struct Held(Arc<AtomicI32>);
    impl Lease for Held {}
    impl Drop for Held {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }
    impl Backend for Counting {
        fn acquire(&mut self, _: bool) -> Result<Box<dyn Lease>, AwakeError> {
            if self.1 {
                return Err(AwakeError::Unavailable);
            }
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(Held(self.0.clone())))
        }
    }

    #[test]
    fn timed_indefinite_off_and_expiry_release_exactly_once() {
        let held = Arc::new(AtomicI32::new(0));
        let mut awake = Awake::new(Box::new(Counting(held.clone(), false)));
        let t0 = Instant::now();
        let status = awake
            .apply(
                Request::Timed {
                    minutes: 30,
                    keep_display: true,
                },
                t0,
            )
            .unwrap();
        assert_eq!(
            (status.active, status.keep_display, status.remaining_seconds),
            (true, true, Some(1800))
        );
        assert_eq!(held.load(Ordering::SeqCst), 1);
        // Switching modes never holds two leases.
        let status = awake
            .apply(
                Request::Indefinite {
                    keep_display: false,
                },
                t0,
            )
            .unwrap();
        assert_eq!((status.indefinite, status.remaining_seconds), (true, None));
        assert_eq!(held.load(Ordering::SeqCst), 1);
        assert!(
            !awake.tick(t0 + Duration::from_secs(1_000_000)),
            "indefinite never expires"
        );
        awake
            .apply(
                Request::Timed {
                    minutes: 1,
                    keep_display: false,
                },
                t0,
            )
            .unwrap();
        assert!(!awake.tick(t0 + Duration::from_secs(59)));
        assert_eq!(
            awake
                .status(t0 + Duration::from_millis(59_500))
                .remaining_seconds,
            Some(1)
        );
        assert!(awake.tick(t0 + Duration::from_secs(60)));
        assert_eq!(held.load(Ordering::SeqCst), 0);
        assert!(!awake.status(t0).active);
        awake
            .apply(Request::Indefinite { keep_display: true }, t0)
            .unwrap();
        awake.apply(Request::Off, t0).unwrap();
        assert_eq!(held.load(Ordering::SeqCst), 0);
        awake
            .apply(Request::Indefinite { keep_display: true }, t0)
            .unwrap();
        drop(awake);
        assert_eq!(held.load(Ordering::SeqCst), 0, "drop releases");
    }

    #[test]
    fn invalid_and_unavailable_fail_closed() {
        let held = Arc::new(AtomicI32::new(0));
        let mut awake = Awake::new(Box::new(Counting(held.clone(), false)));
        let t0 = Instant::now();
        awake
            .apply(
                Request::Indefinite {
                    keep_display: false,
                },
                t0,
            )
            .unwrap();
        assert_eq!(
            awake.apply(
                Request::Timed {
                    minutes: 0,
                    keep_display: false
                },
                t0
            ),
            Err(AwakeError::InvalidDuration)
        );
        assert_eq!(
            held.load(Ordering::SeqCst),
            0,
            "a rejected request leaves no lease"
        );
        assert_eq!(
            awake.apply(
                Request::Timed {
                    minutes: MAX_MINUTES + 1,
                    keep_display: false
                },
                t0
            ),
            Err(AwakeError::InvalidDuration)
        );
        let mut refused = Awake::new(Box::new(Counting(held.clone(), true)));
        assert_eq!(
            refused.apply(
                Request::Indefinite {
                    keep_display: false
                },
                t0
            ),
            Err(AwakeError::Unavailable)
        );
        assert!(!refused.status(t0).active);
    }

    #[test]
    fn requests_are_strict() {
        assert!(serde_json::from_str::<Request>(
            r#"{"mode":"timed","minutes":5,"keep_display":false}"#
        )
        .is_ok());
        assert!(serde_json::from_str::<Request>(r#"{"mode":"forever"}"#).is_err());
        assert!(serde_json::from_str::<Request>(
            r#"{"mode":"timed","minutes":-5,"keep_display":false}"#
        )
        .is_err());
    }
}
