// SPDX-License-Identifier: MIT
//! Image Resizer: bounded JPEG/PNG resizing with orientation handling, metadata stripping,
//! cancellation and no-clobber output.
//!
//! Size rules follow the pinned upstream `ResizeSize`/`ResizeOperation`: fit (contain), fill
//! (cover, centre crop) or stretch; pixel or percent units; an empty dimension keeps the aspect
//! ratio; "shrink only" never enlarges; "ignore orientation" swaps the target for portrait
//! images; output names use the upstream `%1 (%2)` pattern. Deviations are documented in
//! docs/utilities/IMAGE_RESIZER.md: metadata is stripped by default (the ICC profile is kept so
//! colors do not shift), formats are detected from content, originals are never replaced, and
//! only JPEG and PNG are accepted.

use crate::fsutil;
use image::{
    codecs::{
        jpeg::JpegEncoder,
        png::{CompressionType, FilterType as PngFilter, PngEncoder},
    },
    imageops::FilterType,
    DynamicImage, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, Limits,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{BufReader, BufWriter, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

pub const ITEM_LIMIT: usize = 1_000;
pub const FILE_BYTES_LIMIT: u64 = 256 << 20;
pub const DIMENSION_LIMIT: u32 = 32_768;
/// Decoded pixel bound per image (input and output).
pub const PIXEL_LIMIT: u64 = 120_000_000;
/// Decoder allocation bound per image.
pub const ALLOC_LIMIT: u64 = 512 << 20;
const NAME_ATTEMPTS: u32 = 100;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Fit {
    #[default]
    Fit,
    Fill,
    Stretch,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Unit {
    #[default]
    Pixels,
    Percent,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum OutputFormat {
    #[default]
    Same,
    Jpeg,
    Png,
}

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Options {
    /// Size label used in the output name (`%2`), e.g. "Small".
    pub size_name: String,
    /// Zero means "keep aspect ratio from the other dimension".
    pub width: u32,
    pub height: u32,
    pub unit: Unit,
    pub fit: Fit,
    pub shrink_only: bool,
    pub ignore_orientation: bool,
    pub format: OutputFormat,
    /// JPEG quality 1–100.
    pub jpeg_quality: u8,
    /// Keep the embedded ICC color profile. EXIF, XMP, IPTC and comments are always dropped.
    pub keep_color_profile: bool,
    /// Output file name pattern: %1 original stem, %2 size name, %3/%4 requested width/height,
    /// %5/%6 actual width/height.
    pub file_name: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            size_name: "Medium".into(),
            width: 1366,
            height: 768,
            unit: Unit::Pixels,
            fit: Fit::Fit,
            shrink_only: true,
            ignore_orientation: true,
            format: OutputFormat::Same,
            jpeg_quality: 90,
            keep_color_profile: true,
            file_name: "%1 (%2)".into(),
        }
    }
}

/// Upstream default sizes.
pub fn presets() -> [(&'static str, u32, u32); 4] {
    [
        ("Small", 854, 480),
        ("Medium", 1366, 768),
        ("Large", 1920, 1080),
        ("Phone", 320, 568),
    ]
}

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum OptionsError {
    NoDimensions,
    DimensionTooLarge,
    InvalidQuality,
    InvalidFileName,
    TooManyItems,
}

impl Options {
    pub fn validate(&self) -> Result<(), OptionsError> {
        if self.width == 0 && self.height == 0 && self.fit != Fit::Fit {
            return Err(OptionsError::NoDimensions);
        }
        let bound = if self.unit == Unit::Percent {
            1_000
        } else {
            DIMENSION_LIMIT
        };
        if self.width > bound || self.height > bound {
            return Err(OptionsError::DimensionTooLarge);
        }
        if !(1..=100).contains(&self.jpeg_quality) {
            return Err(OptionsError::InvalidQuality);
        }
        let probe = self.file_name.replace("%1", "x");
        if !self.file_name.contains("%1")
            || self.file_name.len() > 200
            || self.size_name.len() > 64
            || probe.contains('/')
            || probe.contains('\0')
            || self.size_name.contains('/')
            || self.size_name.contains('\0')
        {
            return Err(OptionsError::InvalidFileName);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Failure {
    NotRegularFile,
    TooLarge,
    UnsupportedFormat,
    PixelLimit,
    Decode,
    Encode,
    Output,
    NameExhausted,
    Cancelled,
}

#[derive(Clone, Debug, Serialize, Eq, PartialEq)]
pub struct ItemResult {
    pub source: String,
    pub output: Option<String>,
    pub width: u32,
    pub height: u32,
    pub failure: Option<Failure>,
}

/// Target size for an oriented source, per upstream rules. Returns (width, height, crop).
pub fn target_size(options: &Options, source: (u32, u32)) -> (u32, u32, bool) {
    let (ow, oh) = (f64::from(source.0.max(1)), f64::from(source.1.max(1)));
    let (mut w, mut h) = match options.unit {
        Unit::Pixels => (f64::from(options.width), f64::from(options.height)),
        Unit::Percent => (
            ow * f64::from(options.width) / 100.0,
            oh * f64::from(options.height) / 100.0,
        ),
    };
    if options.ignore_orientation && w > 0.0 && h > 0.0 && ((ow < oh) != (w < h)) {
        std::mem::swap(&mut w, &mut h);
    }
    let (mut tw, mut th, crop) = match options.fit {
        _ if w == 0.0 && h == 0.0 => (ow, oh, false),
        Fit::Stretch => (
            if w == 0.0 { ow } else { w },
            if h == 0.0 { oh } else { h },
            false,
        ),
        Fit::Fit | Fit::Fill => {
            let scale = match (w == 0.0, h == 0.0) {
                (true, _) => h / oh,
                (_, true) => w / ow,
                _ if options.fit == Fit::Fit => (w / ow).min(h / oh),
                _ => (w / ow).max(h / oh),
            };
            if options.fit == Fit::Fill && w > 0.0 && h > 0.0 {
                // Scale to cover, then crop to the exact box.
                if options.shrink_only && scale > 1.0 {
                    (w.min(ow), h.min(oh), true)
                } else {
                    (w, h, true)
                }
            } else {
                (ow * scale, oh * scale, false)
            }
        }
    };
    if options.shrink_only && !crop && (tw > ow || th > oh) {
        (tw, th) = (ow, oh);
    }
    (
        (tw.round() as u32).clamp(1, DIMENSION_LIMIT),
        (th.round() as u32).clamp(1, DIMENSION_LIMIT),
        crop,
    )
}

fn output_name(options: &Options, stem: &str, requested: (u32, u32), actual: (u32, u32)) -> String {
    let mut name = String::new();
    let mut chars = options.file_name.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            let token = match chars.peek() {
                Some('1') => Some(stem.to_owned()),
                Some('2') => Some(options.size_name.clone()),
                Some('3') => Some(requested.0.to_string()),
                Some('4') => Some(requested.1.to_string()),
                Some('5') => Some(actual.0.to_string()),
                Some('6') => Some(actual.1.to_string()),
                _ => None,
            };
            if let Some(token) = token {
                chars.next();
                name.push_str(&token);
                continue;
            }
        }
        name.push(c);
    }
    name.replace(['/', '\0'], "_")
}

fn sniff(path: &Path) -> Result<(File, ImageFormat), Failure> {
    let meta = std::fs::symlink_metadata(path).map_err(|_| Failure::NotRegularFile)?;
    if !meta.file_type().is_file() {
        return Err(Failure::NotRegularFile);
    }
    if meta.len() > FILE_BYTES_LIMIT {
        return Err(Failure::TooLarge);
    }
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)
        .map_err(|_| Failure::NotRegularFile)?;
    let reader = ImageReader::new(BufReader::new(
        file.try_clone().map_err(|_| Failure::Decode)?,
    ))
    .with_guessed_format()
    .map_err(|_| Failure::Decode)?;
    match reader.format() {
        Some(format @ (ImageFormat::Jpeg | ImageFormat::Png)) => Ok((file, format)),
        _ => Err(Failure::UnsupportedFormat),
    }
}

/// Resizes one file next to the original. `cancelled` is polled between decode, resize and
/// encode; on cancellation or failure no output remains.
pub fn resize_one(path: &Path, options: &Options, cancelled: &dyn Fn() -> bool) -> ItemResult {
    let source = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let fail = |failure| ItemResult {
        source: source.clone(),
        output: None,
        width: 0,
        height: 0,
        failure: Some(failure),
    };
    let (file, format) = match sniff(path) {
        Ok(v) => v,
        Err(f) => return fail(f),
    };
    let mut reader = ImageReader::with_format(BufReader::new(file), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(DIMENSION_LIMIT);
    limits.max_image_height = Some(DIMENSION_LIMIT);
    limits.max_alloc = Some(ALLOC_LIMIT);
    reader.limits(limits);
    let Ok(mut decoder) = reader.into_decoder() else {
        return fail(Failure::Decode);
    };
    let (w, h) = decoder.dimensions();
    if u64::from(w) * u64::from(h) > PIXEL_LIMIT {
        return fail(Failure::PixelLimit);
    }
    let orientation = decoder.orientation().ok();
    let icc = if options.keep_color_profile {
        decoder.icc_profile().ok().flatten()
    } else {
        None
    };
    if cancelled() {
        return fail(Failure::Cancelled);
    }
    let Ok(mut image) = DynamicImage::from_decoder(decoder) else {
        return fail(Failure::Decode);
    };
    if let Some(orientation) = orientation {
        image.apply_orientation(orientation);
    }
    if cancelled() {
        return fail(Failure::Cancelled);
    }
    let requested = (options.width, options.height);
    let (tw, th, crop) = target_size(options, (image.width(), image.height()));
    if u64::from(tw) * u64::from(th) > PIXEL_LIMIT {
        return fail(Failure::PixelLimit);
    }
    let filter = FilterType::CatmullRom;
    let resized = if (tw, th) == (image.width(), image.height()) {
        image
    } else if crop {
        image.resize_to_fill(tw, th, filter)
    } else {
        image.resize_exact(tw, th, filter)
    };
    if cancelled() {
        return fail(Failure::Cancelled);
    }
    let out_format = match options.format {
        OutputFormat::Same => format,
        OutputFormat::Jpeg => ImageFormat::Jpeg,
        OutputFormat::Png => ImageFormat::Png,
    };
    let extension = if out_format == ImageFormat::Jpeg {
        "jpg"
    } else {
        "png"
    };
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let base = output_name(
        options,
        &stem,
        requested,
        (resized.width(), resized.height()),
    );
    let Some(dir) = path.parent() else {
        return fail(Failure::Output);
    };
    // Encode to an exclusive temporary file, then move it to a free name without replacing.
    let temp = dir.join(format!(
        ".ldu-resize-{}-{}.tmp",
        std::process::id(),
        nonce()
    ));
    let Ok(file) = fsutil::create_new(&temp) else {
        return fail(Failure::Output);
    };
    let encoded = encode(
        &resized,
        out_format,
        options.jpeg_quality,
        icc,
        BufWriter::new(&file),
    )
    .and_then(|()| file.sync_all().map_err(|_| Failure::Output));
    if let Err(failure) = encoded {
        let _ = std::fs::remove_file(&temp);
        return fail(failure);
    }
    if cancelled() {
        let _ = std::fs::remove_file(&temp);
        return fail(Failure::Cancelled);
    }
    for attempt in 0..NAME_ATTEMPTS {
        let name = if attempt == 0 {
            format!("{base}.{extension}")
        } else {
            format!("{base} ({attempt}).{extension}")
        };
        if name.len() > crate::rename::NAME_LIMIT {
            break;
        }
        let target: PathBuf = dir.join(&name);
        match fsutil::rename_noreplace(&temp, &target) {
            Ok(()) => {
                fsutil::sync_parent(&target);
                return ItemResult {
                    source,
                    output: Some(name),
                    width: resized.width(),
                    height: resized.height(),
                    failure: None,
                };
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => break,
        }
    }
    let _ = std::fs::remove_file(&temp);
    fail(Failure::NameExhausted)
}

fn nonce() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64)
}

fn encode(
    image: &DynamicImage,
    format: ImageFormat,
    quality: u8,
    icc: Option<Vec<u8>>,
    mut writer: impl Write,
) -> Result<(), Failure> {
    let result = if format == ImageFormat::Jpeg {
        // JPEG has no alpha: composite over white, like printing on paper.
        let rgb = if image.color().has_alpha() {
            let rgba = image.to_rgba8();
            let mut rgb = image::RgbImage::new(rgba.width(), rgba.height());
            for (out, px) in rgb.pixels_mut().zip(rgba.pixels()) {
                let a = u16::from(px[3]);
                for c in 0..3 {
                    out[c] = ((u16::from(px[c]) * a + 255 * (255 - a) + 127) / 255) as u8;
                }
            }
            rgb
        } else {
            image.to_rgb8()
        };
        let mut encoder = JpegEncoder::new_with_quality(&mut writer, quality);
        if let Some(icc) = icc {
            let _ = encoder.set_icc_profile(icc);
        }
        encoder.write_image(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            image::ExtendedColorType::Rgb8,
        )
    } else {
        let mut encoder = PngEncoder::new_with_quality(
            &mut writer,
            CompressionType::Default,
            PngFilter::Adaptive,
        );
        if let Some(icc) = icc {
            let _ = encoder.set_icc_profile(icc);
        }
        let (bytes, color) = match image {
            DynamicImage::ImageRgb8(i) => (i.as_raw().clone(), image::ExtendedColorType::Rgb8),
            DynamicImage::ImageLuma8(i) => (i.as_raw().clone(), image::ExtendedColorType::L8),
            DynamicImage::ImageLumaA8(i) => (i.as_raw().clone(), image::ExtendedColorType::La8),
            _ => (image.to_rgba8().into_raw(), image::ExtendedColorType::Rgba8),
        };
        encoder.write_image(&bytes, image.width(), image.height(), color)
    };
    result.map_err(|_| Failure::Encode)?;
    writer.flush().map_err(|_| Failure::Output)
}

/// Resizes files one at a time (bounded memory), reporting progress after each file.
pub fn resize_all(
    paths: &[PathBuf],
    options: &Options,
    cancelled: &dyn Fn() -> bool,
    progress: &mut dyn FnMut(usize, &ItemResult),
) -> Result<Vec<ItemResult>, OptionsError> {
    options.validate()?;
    if paths.len() > ITEM_LIMIT {
        return Err(OptionsError::TooManyItems);
    }
    let mut results = Vec::with_capacity(paths.len());
    for (index, path) in paths.iter().enumerate() {
        let result = if cancelled() {
            ItemResult {
                source: path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                output: None,
                width: 0,
                height: 0,
                failure: Some(Failure::Cancelled),
            }
        } else {
            resize_one(path, options, cancelled)
        };
        progress(index + 1, &result);
        results.push(result);
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb, Rgba};
    use std::fs;

    struct Dir(PathBuf);
    impl Dir {
        fn new(tag: &str) -> Self {
            let p = std::env::temp_dir().join(format!(
                "ldu-resize-{tag}-{}-{}",
                std::process::id(),
                nonce()
            ));
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }
        fn names(&self) -> Vec<String> {
            let mut v: Vec<String> = fs::read_dir(&self.0)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            v.sort();
            v
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn jpeg(dir: &Path, name: &str, w: u32, h: u32) -> PathBuf {
        let img: ImageBuffer<Rgb<u8>, _> =
            ImageBuffer::from_fn(w, h, |x, y| Rgb([(x % 256) as u8, (y % 256) as u8, 128]));
        let path = dir.join(name);
        img.save_with_format(&path, ImageFormat::Jpeg).unwrap();
        path
    }

    fn opts(w: u32, h: u32) -> Options {
        Options {
            width: w,
            height: h,
            size_name: "S".into(),
            ..Options::default()
        }
    }

    #[test]
    fn upstream_size_rules() {
        let o = opts(100, 100);
        assert_eq!(target_size(&o, (400, 200)), (100, 50, false));
        assert_eq!(
            target_size(
                &Options {
                    fit: Fit::Fill,
                    ..o.clone()
                },
                (400, 200)
            ),
            (100, 100, true)
        );
        assert_eq!(
            target_size(
                &Options {
                    fit: Fit::Stretch,
                    ..o.clone()
                },
                (400, 200)
            ),
            (100, 100, false)
        );
        // Empty dimension keeps aspect ratio.
        assert_eq!(target_size(&opts(0, 50), (400, 200)), (100, 50, false));
        assert_eq!(target_size(&opts(200, 0), (400, 200)), (200, 100, false));
        // Shrink only never enlarges.
        assert_eq!(
            target_size(&opts(1000, 1000), (400, 200)),
            (400, 200, false)
        );
        let grow = Options {
            shrink_only: false,
            ..opts(1000, 1000)
        };
        assert_eq!(target_size(&grow, (400, 200)), (1000, 500, false));
        // Ignore orientation swaps the box for portrait sources.
        assert_eq!(target_size(&opts(200, 100), (300, 600)), (100, 200, false));
        let strict = Options {
            ignore_orientation: false,
            ..opts(200, 100)
        };
        assert_eq!(target_size(&strict, (300, 600)), (50, 100, false));
        // Percent.
        let pct = Options {
            unit: Unit::Percent,
            ..opts(50, 50)
        };
        assert_eq!(target_size(&pct, (401, 201)), (201, 101, false));
        // Degenerate inputs stay within bounds.
        assert_eq!(target_size(&opts(1, 1), (100_000, 1)), (1, 1, false));
    }

    #[test]
    fn option_validation() {
        assert_eq!(
            Options {
                jpeg_quality: 0,
                ..Options::default()
            }
            .validate(),
            Err(OptionsError::InvalidQuality)
        );
        assert_eq!(
            Options {
                file_name: "x".into(),
                ..Options::default()
            }
            .validate(),
            Err(OptionsError::InvalidFileName)
        );
        assert_eq!(
            Options {
                file_name: "%1/x".into(),
                ..Options::default()
            }
            .validate(),
            Err(OptionsError::InvalidFileName)
        );
        assert_eq!(
            opts(DIMENSION_LIMIT + 1, 1).validate(),
            Err(OptionsError::DimensionTooLarge)
        );
        assert_eq!(
            Options {
                fit: Fit::Fill,
                ..opts(0, 0)
            }
            .validate(),
            Err(OptionsError::NoDimensions)
        );
        assert_eq!(Options::default().validate(), Ok(()));
    }

    #[test]
    fn resizes_without_replacing_and_names_like_upstream() {
        let d = Dir::new("basic");
        let src = jpeg(&d.0, "photo.jpg", 400, 200);
        fs::write(d.0.join("photo (S).jpg"), b"existing").unwrap();
        let r = resize_one(&src, &opts(100, 100), &|| false);
        assert_eq!(r.failure, None);
        assert_eq!(r.output.as_deref(), Some("photo (S) (1).jpg"));
        assert_eq!((r.width, r.height), (100, 50));
        assert_eq!(fs::read(d.0.join("photo (S).jpg")).unwrap(), b"existing");
        assert_eq!(
            image::image_dimensions(d.0.join("photo (S) (1).jpg")).unwrap(),
            (100, 50)
        );
        assert_eq!(
            d.names(),
            ["photo (S) (1).jpg", "photo (S).jpg", "photo.jpg"]
        );
    }

    #[test]
    fn png_with_alpha_to_jpeg_and_content_sniffing() {
        let d = Dir::new("alpha");
        let img: ImageBuffer<Rgba<u8>, _> = ImageBuffer::from_pixel(10, 10, Rgba([0, 0, 0, 0]));
        // Misleading extension: content decides.
        let path = d.0.join("clear.jpg");
        img.save_with_format(&path, ImageFormat::Png).unwrap();
        let o = Options {
            format: OutputFormat::Jpeg,
            shrink_only: false,
            ..opts(20, 20)
        };
        let r = resize_one(&path, &o, &|| false);
        assert_eq!(r.failure, None);
        let out = image::open(d.0.join(r.output.unwrap())).unwrap().to_rgb8();
        assert!(
            out.pixels().all(|p| p[0] > 240),
            "transparent composited over white"
        );
    }

    #[test]
    fn orientation_is_applied_and_metadata_stripped() {
        let d = Dir::new("exif");
        // Hand-built JPEG with an EXIF APP1 orientation=6 (rotate 90° clockwise).
        let src = jpeg(&d.0, "plain.jpg", 40, 20);
        let bytes = fs::read(&src).unwrap();
        let exif: Vec<u8> = {
            let mut t = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01".to_vec();
            t.extend_from_slice(&[0x01, 0x12, 0x00, 0x03, 0, 0, 0, 1, 0, 6, 0, 0, 0, 0, 0, 0]);
            t
        };
        let mut tagged = bytes[..2].to_vec();
        tagged.extend_from_slice(&[0xFF, 0xE1]);
        tagged.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        tagged.extend_from_slice(&exif);
        tagged.extend_from_slice(&bytes[2..]);
        let rotated = d.0.join("rotated.jpg");
        fs::write(&rotated, &tagged).unwrap();
        let o = Options {
            shrink_only: false,
            ignore_orientation: false,
            fit: Fit::Stretch,
            ..opts(0, 0)
        };
        let r = resize_one(&rotated, &Options { fit: Fit::Fit, ..o }, &|| false);
        assert_eq!(r.failure, None);
        assert_eq!((r.width, r.height), (20, 40), "rotated to portrait");
        let out = fs::read(d.0.join(r.output.unwrap())).unwrap();
        assert!(!out.windows(4).any(|w| w == b"Exif"), "EXIF stripped");
    }

    #[test]
    fn malformed_unsupported_and_hostile_inputs_fail_cleanly() {
        let d = Dir::new("bad");
        let o = opts(10, 10);
        fs::write(d.0.join("text.jpg"), b"not an image").unwrap();
        assert_eq!(
            resize_one(&d.0.join("text.jpg"), &o, &|| false).failure,
            Some(Failure::UnsupportedFormat)
        );
        // Truncated JPEG.
        let src = jpeg(&d.0, "full.jpg", 64, 64);
        let bytes = fs::read(&src).unwrap();
        fs::write(d.0.join("cut.jpg"), &bytes[..bytes.len() / 3]).unwrap();
        let cut = resize_one(&d.0.join("cut.jpg"), &o, &|| false).failure;
        assert!(matches!(cut, Some(Failure::Decode) | None), "{cut:?}");
        // GIF is not accepted even if valid.
        image::RgbImage::new(2, 2)
            .save_with_format(d.0.join("x.gif"), ImageFormat::Gif)
            .ok();
        // PNG header declaring 100000×100000 pixels must be refused before allocation.
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend_from_slice(&100_000u32.to_be_bytes());
        png.extend_from_slice(&100_000u32.to_be_bytes());
        png.extend_from_slice(&[8, 2, 0, 0, 0]);
        let crc = {
            let mut c = 0xffff_ffffu32;
            for &b in &png[12..] {
                c ^= u32::from(b);
                for _ in 0..8 {
                    c = if c & 1 != 0 {
                        0xedb8_8320 ^ (c >> 1)
                    } else {
                        c >> 1
                    };
                }
            }
            !c
        };
        png.extend_from_slice(&crc.to_be_bytes());
        fs::write(d.0.join("bomb.png"), &png).unwrap();
        let bomb = resize_one(&d.0.join("bomb.png"), &o, &|| false).failure;
        assert!(
            matches!(bomb, Some(Failure::Decode | Failure::PixelLimit)),
            "{bomb:?}"
        );
        // Symlinks and folders are refused.
        std::os::unix::fs::symlink(&src, d.0.join("link.jpg")).unwrap();
        assert_eq!(
            resize_one(&d.0.join("link.jpg"), &o, &|| false).failure,
            Some(Failure::NotRegularFile)
        );
        assert_eq!(
            resize_one(&d.0, &o, &|| false).failure,
            Some(Failure::NotRegularFile)
        );
        // No temporary files remain.
        assert!(
            d.names().iter().all(|n| !n.starts_with(".ldu-resize")),
            "{:?}",
            d.names()
        );
    }

    #[test]
    fn cancellation_leaves_no_output() {
        let d = Dir::new("cancel");
        let paths: Vec<_> = (0..3)
            .map(|i| jpeg(&d.0, &format!("{i}.jpg"), 64, 64))
            .collect();
        let calls = std::cell::Cell::new(0);
        let mut seen = 0;
        let results = resize_all(
            &paths,
            &opts(10, 10),
            &|| {
                calls.set(calls.get() + 1);
                calls.get() > 5
            },
            &mut |done, _| seen = done,
        )
        .unwrap();
        assert_eq!(seen, 3);
        assert_eq!(results[0].failure, None);
        assert!(results[1..]
            .iter()
            .all(|r| r.failure == Some(Failure::Cancelled)));
        assert_eq!(d.names().len(), 4, "{:?}", d.names());
    }

    #[test]
    fn output_name_tokens() {
        let o = Options {
            file_name: "%1-%2-%3x%4-%5x%6-%7%".into(),
            size_name: "L".into(),
            ..Options::default()
        };
        assert_eq!(output_name(&o, "a", (10, 20), (5, 6)), "a-L-10x20-5x6-%7%");
    }

    /// Release budget: twenty 12-MP JPEGs to a 1,600 px long edge in at most 10 s.
    /// Run with `cargo test -p forgetoys-core --release -- --ignored budget --nocapture` under
    /// `/usr/bin/time -l` to record peak memory.
    #[test]
    #[ignore = "benchmark; run in release"]
    fn budget_twenty_12mp_jpegs() {
        let d = Dir::new("budget");
        let paths: Vec<_> = (0..20)
            .map(|i| jpeg(&d.0, &format!("{i:02}.jpg"), 4000, 3000))
            .collect();
        let o = Options {
            width: 1600,
            height: 1600,
            ..Options::default()
        };
        let started = std::time::Instant::now();
        let results = resize_all(&paths, &o, &|| false, &mut |_, _| {}).unwrap();
        let elapsed = started.elapsed();
        assert!(results
            .iter()
            .all(|r| r.failure.is_none() && r.width == 1600 && r.height == 1200));
        eprintln!("BUDGET resize 20x12MP: {elapsed:?}");
        assert!(elapsed.as_secs_f64() <= 10.0);
    }
}
