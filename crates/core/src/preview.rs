// SPDX-License-Identifier: MIT
//! Passive, bounded previews of one host-selected local file.
use image::{imageops::FilterType, DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use serde::Serialize;
use std::{
    ffi::CString,
    fs::File,
    io::{Cursor, Read},
    mem::MaybeUninit,
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::ffi::OsStrExt,
    },
    path::{Component, Path},
};

pub const TEXT_BYTES: usize = 256 * 1024;
pub const IMAGE_BYTES: usize = 12 * 1024 * 1024;
pub const IMAGE_EDGE: u32 = 4096;
pub const IMAGE_PIXELS: u64 = 8_000_000;
pub const RASTER_EDGE: u32 = 640;
const DECODE_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Error {
    ChooseOne,
    UnsupportedFormat,
    UnsafeFile,
    ReadFailed,
    TooLarge,
    InvalidText,
    InvalidImage,
    Cancelled,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Encoding {
    Utf8,
    Utf16Le,
    Utf16Be,
}

pub enum Content {
    Text {
        text: String,
        encoding: Encoding,
    },
    Image {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
}

fn check_cancel(cancelled: &dyn Fn() -> bool) -> Result<(), Error> {
    if cancelled() {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

fn child(parent: &File, name: &std::ffi::CStr, flags: i32) -> Result<File, Error> {
    // SAFETY: the directory descriptor and NUL-terminated component stay live for openat.
    let fd = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            name.as_ptr(),
            flags | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        return Err(Error::UnsafeFile);
    }
    // SAFETY: openat returned a new owned descriptor.
    Ok(unsafe { File::from_raw_fd(fd) })
}

fn regular_child(directory: &File, name: &std::ffi::CStr) -> Result<File, Error> {
    let mut expected = MaybeUninit::<libc::stat>::uninit();
    // SAFETY: fstatat writes one stat into the supplied buffer on success.
    if unsafe {
        libc::fstatat(
            directory.as_raw_fd(),
            name.as_ptr(),
            expected.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    } != 0
    {
        return Err(Error::UnsafeFile);
    }
    // SAFETY: fstatat succeeded.
    let expected = unsafe { expected.assume_init() };
    if expected.st_mode & libc::S_IFMT != libc::S_IFREG {
        return Err(Error::UnsafeFile);
    }
    // Nonblocking prevents a swapped FIFO from blocking before descriptor validation.
    let file = child(directory, name, libc::O_RDONLY | libc::O_NONBLOCK)?;
    let mut actual = MaybeUninit::<libc::stat>::uninit();
    // SAFETY: fstat writes one stat into the supplied buffer on success.
    if unsafe { libc::fstat(file.as_raw_fd(), actual.as_mut_ptr()) } != 0 {
        return Err(Error::UnsafeFile);
    }
    // SAFETY: fstat succeeded.
    let actual = unsafe { actual.assume_init() };
    if actual.st_mode & libc::S_IFMT != libc::S_IFREG
        || (actual.st_dev, actual.st_ino) != (expected.st_dev, expected.st_ino)
    {
        return Err(Error::UnsafeFile);
    }
    Ok(file)
}

fn open_regular(path: &Path) -> Result<File, Error> {
    let mut components = path.components().peekable();
    if components.next() != Some(Component::RootDir) {
        return Err(Error::UnsafeFile);
    }
    let mut directory = File::open("/").map_err(|_| Error::UnsafeFile)?;
    while let Some(Component::Normal(name)) = components.next() {
        let name = CString::new(name.as_bytes()).map_err(|_| Error::UnsafeFile)?;
        if components.peek().is_some() {
            directory = child(&directory, &name, libc::O_RDONLY | libc::O_DIRECTORY)?;
        } else {
            return regular_child(&directory, &name);
        }
    }
    Err(Error::UnsafeFile)
}

fn read_bounded(path: &Path, limit: usize, cancelled: &dyn Fn() -> bool) -> Result<Vec<u8>, Error> {
    let mut file = open_regular(path)?;
    if file.metadata().map_err(|_| Error::ReadFailed)?.len() > limit as u64 {
        return Err(Error::TooLarge);
    }
    let mut bytes = Vec::new();
    let mut chunk = [0; 16 * 1024];
    loop {
        check_cancel(cancelled)?;
        let capacity = chunk.len().min(limit - bytes.len() + 1);
        let n = file
            .read(&mut chunk[..capacity])
            .map_err(|_| Error::ReadFailed)?;
        if n == 0 {
            return Ok(bytes);
        }
        if n > limit - bytes.len() {
            return Err(Error::TooLarge);
        }
        bytes.extend_from_slice(&chunk[..n]);
    }
}

fn text(bytes: Vec<u8>) -> Result<Content, Error> {
    let (encoding, text) = match bytes.as_slice() {
        [0xff, 0xfe, 0, 0, ..] | [0, 0, 0xfe, 0xff, ..] => return Err(Error::InvalidText),
        [0xff, 0xfe, rest @ ..] | [0xfe, 0xff, rest @ ..] => {
            if !rest.len().is_multiple_of(2) {
                return Err(Error::InvalidText);
            }
            let (encoding, order): (Encoding, fn([u8; 2]) -> u16) = if bytes[0] == 0xff {
                (Encoding::Utf16Le, u16::from_le_bytes)
            } else {
                (Encoding::Utf16Be, u16::from_be_bytes)
            };
            let words: Vec<_> = rest.as_chunks::<2>().0.iter().copied().map(order).collect();
            (
                encoding,
                String::from_utf16(&words).map_err(|_| Error::InvalidText)?,
            )
        }
        [0xef, 0xbb, 0xbf, rest @ ..] => (
            Encoding::Utf8,
            std::str::from_utf8(rest)
                .map_err(|_| Error::InvalidText)?
                .to_owned(),
        ),
        _ => (
            Encoding::Utf8,
            String::from_utf8(bytes).map_err(|_| Error::InvalidText)?,
        ),
    };
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(Error::InvalidText);
    }
    Ok(Content::Text { text, encoding })
}

fn decode_raster(
    bytes: Vec<u8>,
    format: ImageFormat,
    cancelled: &dyn Fn() -> bool,
) -> Result<DynamicImage, Error> {
    if image::guess_format(&bytes).ok() != Some(format) {
        return Err(Error::InvalidImage);
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(IMAGE_EDGE);
    limits.max_image_height = Some(IMAGE_EDGE);
    limits.max_alloc = Some(DECODE_BYTES);
    reader.limits(limits);
    let decoder = reader.into_decoder().map_err(|e| match e {
        image::ImageError::Limits(_) => Error::TooLarge,
        _ => Error::InvalidImage,
    })?;
    let (width, height) = decoder.dimensions();
    if width == 0
        || height == 0
        || width > IMAGE_EDGE
        || height > IMAGE_EDGE
        || u64::from(width) * u64::from(height) > IMAGE_PIXELS
    {
        return Err(Error::TooLarge);
    }
    check_cancel(cancelled)?;
    let image = DynamicImage::from_decoder(decoder).map_err(|_| Error::InvalidImage)?;
    check_cancel(cancelled)?;
    Ok(image)
}

fn load_raster(
    path: &Path,
    format: ImageFormat,
    cancelled: &dyn Fn() -> bool,
) -> Result<DynamicImage, Error> {
    decode_raster(
        read_bounded(path, IMAGE_BYTES, cancelled)?,
        format,
        cancelled,
    )
}

fn preview_raster(image: DynamicImage) -> Content {
    let (width, height) = (image.width(), image.height());
    let image = if width > RASTER_EDGE || height > RASTER_EDGE {
        image.resize(RASTER_EDGE, RASTER_EDGE, FilterType::Triangle)
    } else {
        image
    };
    let rgba = image.into_rgba8();
    Content::Image {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    }
}

fn image_format(suffix: &str) -> Option<ImageFormat> {
    match suffix {
        "png" => Some(ImageFormat::Png),
        "jpg" | "jpeg" => Some(ImageFormat::Jpeg),
        _ => None,
    }
}

fn suffix(path: &Path) -> String {
    path.extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

pub(crate) fn ocr_image(
    path: &Path,
    cancelled: &dyn Fn() -> bool,
) -> Result<image::GrayImage, Error> {
    let format = image_format(&suffix(path)).ok_or(Error::UnsupportedFormat)?;
    let image = load_raster(path, format, cancelled)?;
    check_cancel(cancelled)?;
    if image.color().has_alpha() {
        let rgba = image.into_rgba8();
        let mut gray = image::GrayImage::new(rgba.width(), rgba.height());
        for (output, input) in gray.pixels_mut().zip(rgba.pixels()) {
            use image::Pixel;
            let ink = u32::from(input.to_luma().0[0]);
            let alpha = u32::from(input.0[3]);
            output.0[0] = ((ink * alpha + 255 * (255 - alpha) + 127) / 255) as u8;
        }
        return Ok(gray);
    }
    Ok(image.into_luma8())
}

/// Opens only regular files at absolute paths supplied by the host selection adapter.
pub fn load(path: &Path, cancelled: &dyn Fn() -> bool) -> Result<Content, Error> {
    check_cancel(cancelled)?;
    let suffix = suffix(path);
    let result = match image_format(&suffix) {
        Some(format) => Ok(preview_raster(load_raster(path, format, cancelled)?)),
        None if matches!(
            suffix.as_str(),
            "txt" | "md" | "log" | "csv" | "tsv" | "json"
        ) =>
        {
            text(read_bounded(path, TEXT_BYTES, cancelled)?)
        }
        None => Err(Error::UnsupportedFormat),
    };
    check_cancel(cancelled)?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::Cell,
        fs,
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "forgetoys-preview-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
            let path = self.0.join(name);
            fs::write(&path, bytes).unwrap();
            path
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn decodes_unicode_without_interpreting_markup() {
        let dir = Scratch::new();
        let path = dir.write("notes.md", b"\xef\xbb\xbf<script>literal</script>\n");
        assert!(
            matches!(load(&path, &|| false), Ok(Content::Text { text, encoding: Encoding::Utf8 }) if text == "<script>literal</script>\n")
        );
        for (bytes, encoding) in [
            (&b"\xff\xfe\xe9\0"[..], Encoding::Utf16Le),
            (&b"\xfe\xff\0\xe9"[..], Encoding::Utf16Be),
        ] {
            let path = dir.write("notes.txt", bytes);
            assert!(
                matches!(load(&path, &|| false), Ok(Content::Text { text, encoding: got }) if text == "é" && got == encoding)
            );
        }
        for bytes in [
            &b"\0bad"[..],
            &b"\xff"[..],
            &b"\xff\xfe\0\xd8"[..],
            &b"\xff\xfe\0\0a\0\0\0"[..],
        ] {
            let path = dir.write("broken.txt", bytes);
            assert!(matches!(load(&path, &|| false), Err(Error::InvalidText)));
        }
    }

    #[test]
    fn rejects_symlinks_traversal_and_non_regular_files() {
        use std::os::unix::fs::symlink;
        let dir = Scratch::new();
        let valid = dir.write("notes.txt", b"hello");
        let link = dir.0.join("link.txt");
        symlink(valid, &link).unwrap();
        let alias = dir.0.join("alias");
        symlink(&dir.0, &alias).unwrap();
        let folder = dir.0.join("folder.txt");
        fs::create_dir(&folder).unwrap();
        for path in [
            link,
            alias.join("notes.txt"),
            folder.clone(),
            folder.join("../notes.txt"),
            PathBuf::from("notes.txt"),
        ] {
            assert!(
                matches!(load(&path, &|| false), Err(Error::UnsafeFile)),
                "{path:?}"
            );
        }
    }

    #[test]
    fn bounds_reads_and_observes_cancellation() {
        let dir = Scratch::new();
        let path = dir.write("data.txt", &vec![b'x'; TEXT_BYTES]);
        assert!(
            matches!(load(&path, &|| false), Ok(Content::Text { text, .. }) if text.len() == TEXT_BYTES)
        );
        let polls = Cell::new(0);
        assert!(matches!(
            load(&path, &|| {
                polls.set(polls.get() + 1);
                polls.get() > 3
            }),
            Err(Error::Cancelled)
        ));
        let oversized = dir.write("oversized.txt", b"");
        File::options()
            .write(true)
            .open(&oversized)
            .unwrap()
            .set_len(TEXT_BYTES as u64 + 1)
            .unwrap();
        assert!(matches!(load(&oversized, &|| false), Err(Error::TooLarge)));
        let oversized_image = dir.write("oversized.png", b"");
        File::options()
            .write(true)
            .open(&oversized_image)
            .unwrap()
            .set_len(IMAGE_BYTES as u64 + 1)
            .unwrap();
        assert!(matches!(
            load(&oversized_image, &|| false),
            Err(Error::TooLarge)
        ));
        assert!(matches!(
            load(&dir.write("sample.pdf", b"%PDF"), &|| false),
            Err(Error::UnsupportedFormat)
        ));
    }

    #[test]
    fn bounds_decoded_dimensions_and_accepts_only_matching_jpeg_png() {
        let dir = Scratch::new();
        let png = dir.0.join("sample.PNG");
        image::RgbaImage::from_pixel(800, 400, image::Rgba([128, 64, 32, 255]))
            .save_with_format(&png, ImageFormat::Png)
            .unwrap();
        let start = std::time::Instant::now();
        assert!(
            matches!(load(&png, &|| false), Ok(Content::Image { width: 640, height: 320, rgba }) if rgba.len() == 640 * 320 * 4 && rgba[..4] == [128, 64, 32, 255])
        );
        eprintln!("Preview 800×400 PNG to 640×320: {:.1?}", start.elapsed());
        let jpeg = dir.0.join("sample.jpeg");
        image::RgbImage::new(8, 4).save(&jpeg).unwrap();
        assert!(matches!(
            load(&jpeg, &|| false),
            Ok(Content::Image {
                width: 8,
                height: 4,
                ..
            })
        ));
        assert!(matches!(
            load(
                &dir.write("mismatch.jpg", &fs::read(&png).unwrap()),
                &|| false
            ),
            Err(Error::InvalidImage)
        ));
        assert!(matches!(
            load(
                &dir.write("broken.png", b"\x89PNG\r\n\x1a\ninvalid"),
                &|| false
            ),
            Err(Error::InvalidImage)
        ));
        let wide = dir.0.join("wide.png");
        image::RgbaImage::new(IMAGE_EDGE + 1, 1)
            .save(&wide)
            .unwrap();
        assert!(matches!(load(&wide, &|| false), Err(Error::TooLarge)));
    }

    #[test]
    fn ocr_reuses_image_safety_checks_and_preserves_resolution() {
        use crate::ocr::{Control, Error as OcrError, Raster, RECOGNITION_LIMIT};
        let dir = Scratch::new();
        let path = dir.0.join("ink.png");
        let mut image = image::RgbaImage::from_pixel(800, 400, image::Rgba([0, 0, 0, 0]));
        image.put_pixel(0, 0, image::Rgba([0, 0, 0, 255]));
        image.save(&path).unwrap();
        let control = Control::new(RECOGNITION_LIMIT);
        let raster = Raster::from_file(&path, &control).unwrap();
        let (width, height, bytes) = raster.as_gray();
        assert_eq!((width, height), (800, 400));
        assert_eq!(&bytes[..3], [0, 255, 255]);

        let link = dir.0.join("link.png");
        std::os::unix::fs::symlink(path, &link).unwrap();
        assert!(matches!(
            Raster::from_file(&link, &control),
            Err(OcrError::UnsafeFile)
        ));
        let broken = dir.write("broken.png", b"\x89PNG\r\n\x1a\ninvalid");
        assert!(matches!(
            Raster::from_file(&broken, &control),
            Err(OcrError::InvalidImage)
        ));
        let oversized = dir.write("large.png", b"");
        File::options()
            .write(true)
            .open(&oversized)
            .unwrap()
            .set_len(IMAGE_BYTES as u64 + 1)
            .unwrap();
        assert!(matches!(
            Raster::from_file(&oversized, &control),
            Err(OcrError::TooLarge)
        ));
        control.cancel();
        assert!(matches!(
            Raster::from_file(&broken, &control),
            Err(OcrError::Cancelled)
        ));
    }
}
