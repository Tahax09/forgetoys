// SPDX-License-Identifier: MIT
//! Foreground-only native Quick Accent chooser. No input hooks or synthesized input.
use forgetoys_core::accent::{self, Group};
use tauri::WebviewWindow;

#[derive(Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Error {
    Unavailable,
    #[cfg(target_os = "macos")]
    SecureInput,
    Busy,
}

pub fn open(window: Option<&WebviewWindow>, group: Group, shortcut: bool) -> Result<(), Error> {
    adapter::open(window, group, shortcut)
}

pub fn close() {
    adapter::close();
}

#[cfg(target_os = "macos")]
mod adapter {
    use super::*;
    use std::ffi::{c_char, CString};

    extern "C" {
        fn forgetoys_accent_open(catalog: *const c_char, shortcut: bool) -> u8;
        fn forgetoys_accent_close();
    }

    pub(super) fn open(
        _: Option<&WebviewWindow>,
        group: Group,
        shortcut: bool,
    ) -> Result<(), Error> {
        let catalog =
            serde_json::to_string(&accent::catalog(group)).map_err(|_| Error::Unavailable)?;
        let catalog = CString::new(catalog).map_err(|_| Error::Unavailable)?;
        // SAFETY: Swift checks its main-thread precondition and only borrows this C string.
        match unsafe { forgetoys_accent_open(catalog.as_ptr(), shortcut) } {
            0 => Ok(()),
            2 => Err(Error::SecureInput),
            3 => Err(Error::Busy),
            _ => Err(Error::Unavailable),
        }
    }

    pub(super) fn close() {
        // SAFETY: Swift serializes any off-main cancellation onto the AppKit queue.
        unsafe { forgetoys_accent_close() };
    }
}

#[cfg(target_os = "linux")]
#[path = "accent_linux.rs"]
mod adapter;
