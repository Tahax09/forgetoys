// SPDX-License-Identifier: MIT
//! Swift Vision and one-shot ScreenCaptureKit bridge.
use forgetoys_core::ocr::{Control, Error, Language, Raster, MAX_TEXT_BYTES};
use std::{
    ffi::c_void,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc, Mutex,
    },
    time::Duration,
};
use tauri::AppHandle;

pub const REGION_AVAILABLE: bool = true;

type RectCallback = extern "C" fn(u64, u8, usize, usize, *const u8);
type Stop = extern "C" fn(*const c_void) -> bool;
type RegionSender = (u64, mpsc::SyncSender<Result<Raster, Error>>);
static REGION: Mutex<Option<RegionSender>> = Mutex::new(None);
static REGION_TICKET: AtomicU64 = AtomicU64::new(0);

extern "C" {
    fn forgetoys_ocr_languages() -> u8;
    fn forgetoys_ocr_recognize(
        bytes: *const u8,
        width: usize,
        height: usize,
        language: u8,
        context: *const c_void,
        stop: Stop,
        output: *mut u8,
        capacity: usize,
        count: *mut usize,
    ) -> u8;
    fn forgetoys_ocr_region(ticket: u64, callback: RectCallback);
    fn forgetoys_ocr_cancel_region(ticket: u64);
}

pub fn languages() -> Vec<Language> {
    // SAFETY: the Swift capability query takes no pointers and requests no permissions.
    let mask = unsafe { forgetoys_ocr_languages() };
    Language::ALL
        .into_iter()
        .filter(|language| (mask & (1 << language.native_id())) != 0)
        .collect()
}

extern "C" fn stop(context: *const c_void) -> bool {
    // SAFETY: only Swift invokes this callback while the synchronous bridge owns the borrow.
    unsafe { &*context.cast::<Control>() }.check().is_err()
}

pub fn recognize(image: &Raster, language: Language, control: &Control) -> Result<String, Error> {
    let (width, height, bytes) = image.as_gray();
    let mut output = vec![0_u8; MAX_TEXT_BYTES];
    let mut count = 0;
    // SAFETY: the verified raster and fixed buffer remain live throughout this synchronous call.
    let code = unsafe {
        forgetoys_ocr_recognize(
            bytes.as_ptr(),
            width as usize,
            height as usize,
            language.native_id(),
            std::ptr::from_ref(control).cast(),
            stop,
            output.as_mut_ptr(),
            output.len(),
            &mut count,
        )
    };
    control.check()?;
    match code {
        0 if count <= output.len() => {
            output.truncate(count);
            String::from_utf8(output).map_err(|_| Error::EngineFailed)
        }
        1 => Err(Error::LanguageUnavailable),
        3 => Err(Error::TooLarge),
        _ => Err(Error::EngineFailed),
    }
}

pub fn region(app: &AppHandle, control: &Control) -> Result<Raster, Error> {
    control.check()?;
    let ticket = REGION_TICKET.fetch_add(1, Ordering::Relaxed);
    let (send, result) = mpsc::sync_channel(1);
    {
        let mut region = REGION.lock().map_err(|_| Error::CaptureUnavailable)?;
        if region.is_some() {
            return Err(Error::CaptureUnavailable);
        }
        *region = Some((ticket, send));
    }
    let started = app.run_on_main_thread(move || {
        // SAFETY: the call and its callback ownership are scoped to the AppKit main thread.
        unsafe { forgetoys_ocr_region(ticket, region_result) };
    });
    let received = if started.is_ok() {
        loop {
            if let Err(error) = control.check() {
                let _ = app.run_on_main_thread(move || {
                    // SAFETY: cancels only the matching main-thread capture.
                    unsafe { forgetoys_ocr_cancel_region(ticket) };
                });
                break Err(error);
            }
            match result.recv_timeout(Duration::from_millis(25)) {
                Ok(capture) => break capture,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => break Err(Error::CaptureUnavailable),
            }
        }
    } else {
        Err(Error::CaptureUnavailable)
    };
    if let Ok(mut region) = REGION.lock() {
        *region = None;
    }
    received
}

extern "C" fn region_result(ticket: u64, code: u8, width: usize, height: usize, bytes: *const u8) {
    let Ok(region) = REGION.lock() else {
        return;
    };
    let Some((_, send)) = region.as_ref().filter(|(active, _)| *active == ticket) else {
        return;
    };
    let result = match code {
        0 if !bytes.is_null()
            && width <= u32::MAX as usize
            && height <= u32::MAX as usize
            && Raster::valid_size(width as u32, height as u32) =>
        {
            // SAFETY: Swift owns a buffer of exactly width * height grayscale bytes for this callback.
            let pixels = unsafe { std::slice::from_raw_parts(bytes, width * height) };
            Raster::new(width as u32, height as u32, pixels.to_vec())
        }
        1 => Err(Error::PermissionDenied),
        3 => Err(Error::Cancelled),
        4 => Err(Error::TooLarge),
        _ => Err(Error::CaptureUnavailable),
    };
    let _ = send.try_send(result);
}
