// SPDX-License-Identifier: MIT
//! Awake host service: owns the platform lease through `forgetoys_core::awake::Awake` and a timer
//! thread that exists only while a timed request is active. Every request, expiry, disable and
//! shutdown releases the previous lease first.

use forgetoys_core::awake::{Awake, AwakeError, Request, Status};
use std::{
    sync::{Arc, Condvar, Mutex},
    thread,
    time::Instant,
};

type Notify = Arc<dyn Fn() + Send + Sync>;

pub struct AwakeService {
    state: Arc<(Mutex<Inner>, Condvar)>,
}

struct Inner {
    awake: Awake,
    generation: u64,
}

impl AwakeService {
    pub fn new(backend: Box<dyn forgetoys_core::awake::Backend>) -> Self {
        Self {
            state: Arc::new((
                Mutex::new(Inner {
                    awake: Awake::new(backend),
                    generation: 0,
                }),
                Condvar::new(),
            )),
        }
    }

    /// Applies a request; `expired` runs (on the timer thread) when a timed request ends.
    pub fn apply(&self, request: Request, expired: Notify) -> Result<Status, AwakeError> {
        let (lock, wake) = &*self.state;
        let mut inner = lock.lock().map_err(|_| AwakeError::Unavailable)?;
        inner.generation += 1;
        let generation = inner.generation;
        let status = inner.awake.apply(request, Instant::now());
        // Wakes any previous timer so it notices the new generation and exits.
        wake.notify_all();
        if inner.awake.deadline().is_some() {
            let state = self.state.clone();
            let _ = thread::Builder::new()
                .name("ldu-awake-timer".into())
                .spawn(move || {
                    let (lock, wake) = &*state;
                    let Ok(mut inner) = lock.lock() else { return };
                    loop {
                        if inner.generation != generation {
                            return;
                        }
                        let Some(deadline) = inner.awake.deadline() else {
                            return;
                        };
                        let now = Instant::now();
                        if inner.awake.tick(now) {
                            drop(inner);
                            expired();
                            return;
                        }
                        let Ok((next, _)) =
                            wake.wait_timeout(inner, deadline.saturating_duration_since(now))
                        else {
                            return;
                        };
                        inner = next;
                    }
                });
        }
        status
    }

    pub fn status(&self) -> Status {
        let (lock, _) = &*self.state;
        lock.lock()
            .map(|inner| inner.awake.status(Instant::now()))
            .unwrap_or(Status {
                active: false,
                indefinite: false,
                keep_display: false,
                remaining_seconds: None,
            })
    }

    /// Releases any lease and stops the timer.
    pub fn release(&self) {
        let (lock, wake) = &*self.state;
        if let Ok(mut inner) = lock.lock() {
            inner.generation += 1;
            inner.awake.release();
        }
        wake.notify_all();
    }
}

impl Drop for AwakeService {
    fn drop(&mut self) {
        self.release();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use forgetoys_core::awake::{Backend, Lease};
    use std::sync::atomic::{AtomicI32, Ordering};

    struct Count(Arc<AtomicI32>);
    struct Held(Arc<AtomicI32>);
    impl Lease for Held {}
    impl Drop for Held {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }
    impl Backend for Count {
        fn acquire(&mut self, _: bool) -> Result<Box<dyn Lease>, AwakeError> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(Held(self.0.clone())))
        }
    }

    #[test]
    fn release_on_disable_drop_and_replacement() {
        let held = Arc::new(AtomicI32::new(0));
        let service = AwakeService::new(Box::new(Count(held.clone())));
        let noop: Notify = Arc::new(|| {});
        service
            .apply(
                Request::Timed {
                    minutes: 10,
                    keep_display: false,
                },
                noop.clone(),
            )
            .unwrap();
        service
            .apply(Request::Indefinite { keep_display: true }, noop.clone())
            .unwrap();
        assert_eq!(held.load(Ordering::SeqCst), 1);
        assert!(service.status().indefinite);
        service.release();
        assert_eq!(held.load(Ordering::SeqCst), 0);
        service
            .apply(
                Request::Timed {
                    minutes: 10,
                    keep_display: false,
                },
                noop,
            )
            .unwrap();
        drop(service);
        assert_eq!(held.load(Ordering::SeqCst), 0);
    }
}
