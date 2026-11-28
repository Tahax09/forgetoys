// SPDX-License-Identifier: MIT
//! Bounded image-to-text contracts. Recognition and capture are supplied by the host.
use crate::preview;
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};

pub const MAX_EDGE: u32 = preview::IMAGE_EDGE;
pub const MAX_PIXELS: u64 = preview::IMAGE_PIXELS;
pub const MAX_TEXT_BYTES: usize = 64 * 1024;
pub const RECOGNITION_LIMIT: Duration = Duration::from_secs(8);
pub const REGION_SELECTION_LIMIT: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    English,
    Italian,
    Arabic,
}

impl Language {
    pub const ALL: [Self; 3] = [Self::English, Self::Italian, Self::Arabic];

    pub fn native_id(self) -> u8 {
        match self {
            Self::English => 1,
            Self::Italian => 2,
            Self::Arabic => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Error {
    ChooseOne,
    MissingImage,
    UnsupportedFormat,
    UnsafeFile,
    InvalidImage,
    TooLarge,
    ReadFailed,
    LanguageUnavailable,
    PermissionDenied,
    CaptureUnavailable,
    EngineUnavailable,
    EngineFailed,
    Cancelled,
    TimedOut,
}

pub struct Control {
    cancelled: AtomicBool,
    deadline: Mutex<Instant>,
}

impl Control {
    pub fn new(limit: Duration) -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            deadline: Mutex::new(Instant::now() + limit),
        }
    }

    pub fn next_phase(&self, limit: Duration) -> Result<(), Error> {
        let mut deadline = self.deadline.lock().map_err(|_| Error::EngineFailed)?;
        self.check_until(*deadline)?;
        *deadline = Instant::now() + limit;
        Ok(())
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn check(&self) -> Result<(), Error> {
        let deadline = self.deadline.lock().map_err(|_| Error::EngineFailed)?;
        self.check_until(*deadline)
    }

    fn check_until(&self, deadline: Instant) -> Result<(), Error> {
        if self.cancelled.load(Ordering::Acquire) {
            Err(Error::Cancelled)
        } else if Instant::now() >= deadline {
            Err(Error::TimedOut)
        } else {
            Ok(())
        }
    }
}

pub struct Raster {
    width: u32,
    height: u32,
    gray: Vec<u8>,
}

impl Raster {
    pub fn valid_size(width: u32, height: u32) -> bool {
        width > 0
            && height > 0
            && width <= MAX_EDGE
            && height <= MAX_EDGE
            && u64::from(width) * u64::from(height) <= MAX_PIXELS
    }

    pub fn new(width: u32, height: u32, gray: Vec<u8>) -> Result<Self, Error> {
        if !Self::valid_size(width, height) {
            return Err(Error::TooLarge);
        }
        if gray.len() != (width * height) as usize {
            return Err(Error::InvalidImage);
        }
        Ok(Self {
            width,
            height,
            gray,
        })
    }

    pub fn from_file(path: &Path, control: &Control) -> Result<Self, Error> {
        control.check()?;
        let image = preview::ocr_image(path, &|| control.check().is_err());
        control.check()?;
        let image = image.map_err(|err| match err {
            preview::Error::UnsupportedFormat => Error::UnsupportedFormat,
            preview::Error::UnsafeFile => Error::UnsafeFile,
            preview::Error::TooLarge => Error::TooLarge,
            preview::Error::ReadFailed => Error::ReadFailed,
            preview::Error::Cancelled => Error::Cancelled,
            _ => Error::InvalidImage,
        })?;
        Self::new(image.width(), image.height(), image.into_raw())
    }

    pub fn as_gray(&self) -> (u32, u32, &[u8]) {
        (self.width, self.height, &self.gray)
    }
}

pub trait Engine {
    fn recognize(
        &self,
        raster: &Raster,
        language: Language,
        control: &Control,
    ) -> Result<String, Error>;
}

pub fn validate_text(text: &str) -> Result<(), Error> {
    if text.len() > MAX_TEXT_BYTES {
        return Err(Error::TooLarge);
    }
    if text.contains('\0') {
        return Err(Error::EngineFailed);
    }
    Ok(())
}

pub fn recognize(
    engine: &dyn Engine,
    raster: &Raster,
    language: Language,
    control: &Control,
) -> Result<String, Error> {
    control.check()?;
    let result = engine.recognize(raster, language, control);
    control.check()?;
    let text = result?;
    validate_text(&text)?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(&'static str);
    impl Engine for Fake {
        fn recognize(&self, _: &Raster, _: Language, _: &Control) -> Result<String, Error> {
            Ok(self.0.to_owned())
        }
    }

    #[test]
    fn validates_raster_shape_and_preserves_unicode_order() {
        assert!(matches!(Raster::new(4097, 1, vec![]), Err(Error::TooLarge)));
        assert!(matches!(
            Raster::new(4096, 4096, vec![]),
            Err(Error::TooLarge)
        ));
        assert!(matches!(
            Raster::new(1, 1, vec![]),
            Err(Error::InvalidImage)
        ));
        let raster = Raster::new(2, 2, vec![0; 4]).unwrap();
        let expected = "L’Italia è qui.\nمرحبًا بالعالم 123";
        let control = Control::new(RECOGNITION_LIMIT);
        assert_eq!(
            recognize(&Fake(expected), &raster, Language::Arabic, &control),
            Ok(expected.into())
        );
        assert_eq!(
            validate_text(&"أ".repeat(MAX_TEXT_BYTES / 2 + 1)),
            Err(Error::TooLarge)
        );
        assert_eq!(validate_text("a\0b"), Err(Error::EngineFailed));
    }

    #[test]
    fn prefers_cancellation_or_timeout_to_returning_stale_text() {
        let raster = Raster::new(1, 1, vec![0]).unwrap();
        let control = Control::new(RECOGNITION_LIMIT);
        control.cancel();
        assert_eq!(
            recognize(&Fake("text"), &raster, Language::English, &control),
            Err(Error::Cancelled)
        );
        let expired = Control::new(Duration::ZERO);
        assert_eq!(expired.next_phase(RECOGNITION_LIMIT), Err(Error::TimedOut));
        assert_eq!(
            recognize(&Fake("text"), &raster, Language::English, &expired),
            Err(Error::TimedOut)
        );
    }
}
