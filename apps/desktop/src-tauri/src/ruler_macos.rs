// SPDX-License-Identifier: MIT
use super::*;
use forgetoys_core::ruler::{self, Display, Point};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Mutex,
};

struct Pending {
    ticket: u64,
    mode: Mode,
    send: mpsc::SyncSender<Event>,
}

type Callback = extern "C" fn(u64, u8, *const f64);
static PENDING: Mutex<Option<Pending>> = Mutex::new(None);
static TICKET: AtomicU64 = AtomicU64::new(0);

extern "C" {
    fn forgetoys_ruler_open(
        ticket: u64,
        mode: u8,
        max_edge: f64,
        max_pixels: f64,
        callback: Callback,
    );
    fn forgetoys_ruler_close(ticket: u64);
}

pub(super) fn open(app: &AppHandle, mode: Mode) -> Result<(u64, mpsc::Receiver<Event>), Error> {
    let ticket = TICKET.fetch_add(1, Ordering::Relaxed);
    let (send, receive) = mpsc::sync_channel(2);
    {
        let mut pending = PENDING.lock().map_err(|_| Error::Unavailable)?;
        if pending.is_some() {
            return Err(Error::Busy);
        }
        *pending = Some(Pending { ticket, mode, send });
    }
    if app
        .run_on_main_thread(move || {
            if !PENDING.lock().is_ok_and(|slot| {
                slot.as_ref()
                    .is_some_and(|pending| pending.ticket == ticket)
            }) {
                return;
            }
            // SAFETY: AppKit is called on its main thread with a C callback and value-only arguments.
            unsafe {
                forgetoys_ruler_open(
                    ticket,
                    mode.native_id(),
                    ruler::MAX_EDGE,
                    ruler::MAX_PIXELS,
                    callback,
                )
            };
        })
        .is_err()
    {
        discard(ticket);
        return Err(Error::Unavailable);
    }
    Ok((ticket, receive))
}

fn discard(ticket: u64) {
    if let Ok(mut pending) = PENDING.lock() {
        if pending
            .as_ref()
            .is_some_and(|pending| pending.ticket == ticket)
        {
            pending.take();
        }
    }
}

pub(super) fn close(app: &AppHandle, ticket: u64) {
    discard(ticket);
    let _ = app.run_on_main_thread(move || {
        // SAFETY: AppKit closes only the main-thread overlay with this ticket.
        unsafe { forgetoys_ruler_close(ticket) };
    });
}

extern "C" fn callback(ticket: u64, code: u8, data: *const f64) {
    #[cfg(feature = "measurement")]
    if crate::measure::enabled() {
        println!("ldu ruler native event {code}");
    }
    let Ok(mut slot) = PENDING.lock() else {
        return;
    };
    let Some(pending) = slot.as_ref().filter(|pending| pending.ticket == ticket) else {
        return;
    };
    if code == 0 {
        let _ = pending.send.try_send(Event::Opened);
        return;
    }
    let result = match code {
        1 if !data.is_null() => {
            // SAFETY: the Swift completion callback borrows precisely ten Doubles for this call.
            let points = unsafe { &*data.cast::<[f64; 10]>() };
            let display = Display {
                origin: Point {
                    x: points[0],
                    y: points[1],
                },
                width: points[2],
                height: points[3],
                backing_width: points[4],
                backing_height: points[5],
            };
            ruler::measure(
                display,
                Point {
                    x: points[6],
                    y: points[7],
                },
                Point {
                    x: points[8],
                    y: points[9],
                },
                pending.mode,
            )
        }
        2 => Err(Error::Cancelled),
        3 => Err(Error::Busy),
        5 => Err(Error::DisplayTooLarge),
        6 => Err(Error::DisplayChanged),
        7 => Err(Error::TimedOut),
        _ => Err(Error::Unavailable),
    };
    let _ = pending.send.try_send(Event::Finished(result));
    slot.take();
}
