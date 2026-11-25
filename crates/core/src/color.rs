// SPDX-License-Identifier: MIT
//! Portable Color Picker math: parsing, conversion, gamut mapping and WCAG contrast.
//!
//! Color space: every value is converted to sRGB (IEC 61966-2-1, D65) with straight alpha.
//! Formulas follow the pinned upstream `ColorFormatHelper` (HSL/HSV/CMYK, Oklab matrices by
//! Björn Ottosson) and CSS Color 4 (syntax, OKLCH gamut mapping). CMYK is the naive device-free
//! formula, not a print profile: it is an approximation and never round-trips print colors.
//! See docs/utilities/COLOR_PICKER.md for rounding, round-trip and achromatic rules.

use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

/// Longest accepted input; anything larger is rejected before parsing.
pub const INPUT_LIMIT: usize = 128;

/// A color in sRGB with straight (non-premultiplied) alpha. Components are nominally 0..=1;
/// values outside that range are out of the sRGB gamut and only arise from OKLCH input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub alpha: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq, Ord, PartialOrd)]
#[serde(rename_all = "kebab-case")]
pub enum Format {
    Hex,
    Rgb,
    Hsl,
    Hsv,
    Cmyk,
    Oklch,
}

pub const FORMATS: [Format; 6] = [
    Format::Hex,
    Format::Rgb,
    Format::Hsl,
    Format::Hsv,
    Format::Cmyk,
    Format::Oklch,
];

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum ParseError {
    Empty,
    TooLong,
    UnknownSyntax,
    WrongArity,
    InvalidNumber,
    OutOfRange,
}

impl Color {
    pub const fn rgb8(r: u8, g: u8, b: u8) -> Self {
        Self {
            r: r as f64 / 255.0,
            g: g as f64 / 255.0,
            b: b as f64 / 255.0,
            alpha: 1.0,
        }
    }

    /// True when every channel lies in sRGB (with a tolerance for float noise).
    pub fn in_gamut(&self) -> bool {
        const E: f64 = 1e-6;
        [self.r, self.g, self.b]
            .iter()
            .all(|c| (-E..=1.0 + E).contains(c))
    }

    /// 8-bit channels after gamut mapping and rounding; alpha rounded to 8 bits as well.
    pub fn to_rgba8(&self) -> [u8; 4] {
        let c = self.gamut_mapped();
        [
            channel8(c.r),
            channel8(c.g),
            channel8(c.b),
            channel8(c.alpha),
        ]
    }

    /// The displayable sRGB color: identity in gamut, CSS Color 4 OKLCH chroma reduction
    /// otherwise (MINDE binary search with the deltaEOK just-noticeable difference of 0.02).
    pub fn gamut_mapped(&self) -> Color {
        if self.in_gamut() {
            return self.clipped();
        }
        let (l, c, h) = self.oklch();
        // CSS Color 4: lightness at or beyond the ends maps to white or black. The tolerance
        // absorbs the float error of the OKLCH → sRGB → OKLab round trip.
        if l >= 1.0 - 1e-5 {
            return Color {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                alpha: self.alpha,
            };
        }
        if l <= 1e-5 {
            return Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                alpha: self.alpha,
            };
        }
        const JND: f64 = 0.02;
        const EPSILON: f64 = 0.0001;
        let at = |chroma: f64| from_oklch(l, chroma, h, self.alpha);
        let mut current = at(c);
        let mut clipped = current.clipped();
        if delta_eok(&clipped, &current) < JND {
            return clipped;
        }
        let (mut low, mut high, mut low_in_gamut) = (0.0, c, true);
        while high - low > EPSILON {
            let chroma = (low + high) / 2.0;
            current = at(chroma);
            if low_in_gamut && current.in_gamut() {
                low = chroma;
                continue;
            }
            clipped = current.clipped();
            let e = delta_eok(&clipped, &current);
            if e < JND {
                if JND - e < EPSILON {
                    return clipped;
                }
                low_in_gamut = false;
                low = chroma;
            } else {
                high = chroma;
            }
        }
        clipped
    }

    fn clipped(&self) -> Color {
        Color {
            r: self.r.clamp(0.0, 1.0),
            g: self.g.clamp(0.0, 1.0),
            b: self.b.clamp(0.0, 1.0),
            alpha: self.alpha.clamp(0.0, 1.0),
        }
    }

    /// Hue in degrees [0, 360); 0 for achromatic colors (upstream `Color.GetHue` behavior).
    fn hue(&self) -> f64 {
        let (r, g, b) = (self.r, self.g, self.b);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        if delta <= f64::EPSILON {
            return 0.0;
        }
        let hue = if max == r {
            60.0 * ((g - b) / delta).rem_euclid(6.0)
        } else if max == g {
            60.0 * ((b - r) / delta + 2.0)
        } else {
            60.0 * ((r - g) / delta + 4.0)
        };
        hue.rem_euclid(360.0)
    }

    /// (hue°, saturation 0..1, lightness 0..1).
    pub fn hsl(&self) -> (f64, f64, f64) {
        let c = self.gamut_mapped();
        let max = c.r.max(c.g).max(c.b);
        let min = c.r.min(c.g).min(c.b);
        let lightness = (max + min) / 2.0;
        let saturation = if max - min <= f64::EPSILON {
            0.0
        } else {
            (max - min) / (1.0 - (2.0 * lightness - 1.0).abs())
        };
        (c.hue(), saturation, lightness)
    }

    /// (hue°, saturation 0..1, value 0..1).
    pub fn hsv(&self) -> (f64, f64, f64) {
        let c = self.gamut_mapped();
        let max = c.r.max(c.g).max(c.b);
        let min = c.r.min(c.g).min(c.b);
        (
            c.hue(),
            if max == 0.0 { 0.0 } else { (max - min) / max },
            max,
        )
    }

    /// Naive CMYK (0..1 each); black is (0, 0, 0, 1). An approximation, not a print profile.
    pub fn cmyk(&self) -> (f64, f64, f64, f64) {
        let c = self.gamut_mapped();
        let k = 1.0 - c.r.max(c.g).max(c.b);
        if 1.0 - k <= f64::EPSILON {
            return (0.0, 0.0, 0.0, 1.0);
        }
        (
            (1.0 - c.r - k) / (1.0 - k),
            (1.0 - c.g - k) / (1.0 - k),
            (1.0 - c.b - k) / (1.0 - k),
            k,
        )
    }

    /// (L 0..1, a, b) of the unmapped color.
    pub fn oklab(&self) -> (f64, f64, f64) {
        let (r, g, b) = (linear(self.r), linear(self.g), linear(self.b));
        let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
        let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
        let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
        (
            0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
            1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
            0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
        )
    }

    /// (L 0..1, chroma, hue°) of the unmapped color. Hue is 0 below the achromatic threshold.
    pub fn oklch(&self) -> (f64, f64, f64) {
        let (l, a, b) = self.oklab();
        let chroma = a.hypot(b);
        let hue = if chroma < ACHROMATIC {
            0.0
        } else {
            b.atan2(a).to_degrees().rem_euclid(360.0)
        };
        (l, if chroma < ACHROMATIC { 0.0 } else { chroma }, hue)
    }

    /// WCAG 2.x relative luminance of the displayed (gamut-mapped, opaque) color.
    pub fn relative_luminance(&self) -> f64 {
        let c = self.gamut_mapped();
        0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
    }

    /// Source-over composite of `self` on an opaque background, in gamma-encoded sRGB as
    /// browsers do.
    pub fn over(&self, background: &Color) -> Color {
        let top = self.gamut_mapped();
        let bottom = background.gamut_mapped();
        let a = top.alpha;
        Color {
            r: top.r * a + bottom.r * (1.0 - a),
            g: top.g * a + bottom.g * (1.0 - a),
            b: top.b * a + bottom.b * (1.0 - a),
            alpha: 1.0,
        }
    }
}

/// Chroma under which OKLCH hue is undefined and reported as 0 (CSS `none`).
const ACHROMATIC: f64 = 2e-4;

/// Largest 8-bit channel error after formatting at upstream integer precision (HSL, HSV,
/// CMYK) and parsing back. Measured over a 3-step sRGB grid; see the round-trip test.
pub const INTEGER_TOLERANCE: u8 = 5;

fn channel8(value: f64) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn linear(c: f64) -> f64 {
    let magnitude = c.abs();
    let value = if magnitude <= 0.040_45 {
        magnitude / 12.92
    } else {
        ((magnitude + 0.055) / 1.055).powf(2.4)
    };
    value.copysign(c)
}

fn gamma(c: f64) -> f64 {
    let magnitude = c.abs();
    let value = if magnitude <= 0.003_130_8 {
        magnitude * 12.92
    } else {
        1.055 * magnitude.powf(1.0 / 2.4) - 0.055
    };
    value.copysign(c)
}

fn from_oklab(l: f64, a: f64, b: f64, alpha: f64) -> Color {
    let l_ = (l + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m_ = (l - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s_ = (l - 0.089_484_177_5 * a - 1.291_485_548_0 * b).powi(3);
    Color {
        r: gamma(4.076_741_662_1 * l_ - 3.307_711_591_3 * m_ + 0.230_969_929_2 * s_),
        g: gamma(-1.268_438_004_6 * l_ + 2.609_757_401_1 * m_ - 0.341_319_396_5 * s_),
        b: gamma(-0.004_196_086_3 * l_ - 0.703_418_614_7 * m_ + 1.707_614_701_0 * s_),
        alpha,
    }
}

fn from_oklch(l: f64, c: f64, h: f64, alpha: f64) -> Color {
    let radians = h.to_radians();
    from_oklab(l, c * radians.cos(), c * radians.sin(), alpha)
}

fn delta_eok(x: &Color, y: &Color) -> f64 {
    let (l1, a1, b1) = x.oklab();
    let (l2, a2, b2) = y.oklab();
    ((l1 - l2).powi(2) + (a1 - a2).powi(2) + (b1 - b2).powi(2)).sqrt()
}

fn from_hsl(h: f64, s: f64, l: f64, alpha: f64) -> Color {
    let chroma = (1.0 - (2.0 * l - 1.0).abs()) * s;
    from_hue(h, chroma, l - chroma / 2.0, alpha)
}

fn from_hsv(h: f64, s: f64, v: f64, alpha: f64) -> Color {
    let chroma = v * s;
    from_hue(h, chroma, v - chroma, alpha)
}

fn from_hue(h: f64, chroma: f64, offset: f64, alpha: f64) -> Color {
    let sector = h.rem_euclid(360.0) / 60.0;
    let x = chroma * (1.0 - (sector.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match sector as u8 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    Color {
        r: r + offset,
        g: g + offset,
        b: b + offset,
        alpha,
    }
}

// ---------------------------------------------------------------------------------------------
// Parsing

/// Parses any supported notation. Detects the format from the prefix: `#`/bare hex digits,
/// `rgb(a)`, `hsl(a)`, `hsv(a)`/`hsb(a)`, `cmyk(a)` or `oklch`. Case-insensitive, accepts
/// comma or CSS whitespace syntax and an optional `/ alpha`.
pub fn parse(input: &str) -> Result<(Format, Color), ParseError> {
    if input.len() > INPUT_LIMIT {
        return Err(ParseError::TooLong);
    }
    let text = input.trim().to_ascii_lowercase();
    if text.is_empty() {
        return Err(ParseError::Empty);
    }
    if let Some(hex) = text.strip_prefix('#') {
        return parse_hex(hex).map(|c| (Format::Hex, c));
    }
    if let Some((name, rest)) = text.split_once('(') {
        let body = rest.strip_suffix(')').ok_or(ParseError::UnknownSyntax)?;
        let (mut values, mut alpha) = arguments(body)?;
        let format = match name.trim() {
            "rgb" | "rgba" => Format::Rgb,
            "hsl" | "hsla" => Format::Hsl,
            "hsv" | "hsva" | "hsb" | "hsba" => Format::Hsv,
            "cmyk" | "cmyka" => Format::Cmyk,
            "oklch" => Format::Oklch,
            _ => return Err(ParseError::UnknownSyntax),
        };
        // Legacy comma syntax carries alpha as one extra trailing value: rgba(r, g, b, a).
        let arity = if format == Format::Cmyk { 4 } else { 3 };
        if alpha.is_none() && values.len() == arity + 1 && body.contains(',') {
            alpha = values.pop();
        }
        let alpha = alpha.map_or(Ok(1.0), |a| unit(a, 1.0))?;
        let color = match format {
            Format::Rgb => {
                let [r, g, b] = take::<3>(&values)?;
                Color {
                    r: unit(r, 255.0)?,
                    g: unit(g, 255.0)?,
                    b: unit(b, 255.0)?,
                    alpha,
                }
            }
            Format::Hsl => {
                let [h, s, l] = take::<3>(&values)?;
                from_hsl(angle(h)?, percent(s)?, percent(l)?, alpha)
            }
            Format::Hsv => {
                let [h, s, v] = take::<3>(&values)?;
                from_hsv(angle(h)?, percent(s)?, percent(v)?, alpha)
            }
            Format::Cmyk => {
                let [c, m, y, k] = take::<4>(&values)?;
                let (c, m, y, k) = (percent(c)?, percent(m)?, percent(y)?, percent(k)?);
                Color {
                    r: (1.0 - c) * (1.0 - k),
                    g: (1.0 - m) * (1.0 - k),
                    b: (1.0 - y) * (1.0 - k),
                    alpha,
                }
            }
            Format::Oklch => {
                let [l, c, h] = take::<3>(&values)?;
                let l = unit(l, 1.0)?;
                let c =
                    number(c.trim_end_matches('%'))? * if c.ends_with('%') { 0.004 } else { 1.0 };
                if !(0.0..=0.5).contains(&c) {
                    return Err(ParseError::OutOfRange);
                }
                from_oklch(l, c, angle(h)?, alpha)
            }
            Format::Hex => unreachable!(),
        };
        return Ok((format, color));
    }
    parse_hex(&text).map(|c| (Format::Hex, c))
}

fn parse_hex(hex: &str) -> Result<Color, ParseError> {
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ParseError::UnknownSyntax);
    }
    let digit = |i: usize, width: usize| -> f64 {
        let value = u8::from_str_radix(&hex[i * width..(i + 1) * width], 16).unwrap_or(0);
        let byte = if width == 1 { value * 17 } else { value };
        f64::from(byte) / 255.0
    };
    let (width, alpha) = match hex.len() {
        3 => (1, false),
        4 => (1, true),
        6 => (2, false),
        8 => (2, true),
        _ => return Err(ParseError::WrongArity),
    };
    Ok(Color {
        r: digit(0, width),
        g: digit(1, width),
        b: digit(2, width),
        alpha: if alpha { digit(3, width) } else { 1.0 },
    })
}

/// Splits `a, b, c[, d]` or `a b c [/ d]` into values and an optional alpha.
fn arguments(body: &str) -> Result<(Vec<&str>, Option<&str>), ParseError> {
    let (main, slash_alpha) = match body.split_once('/') {
        Some((main, alpha)) => (main, Some(alpha.trim())),
        None => (body, None),
    };
    let values: Vec<&str> = if main.contains(',') {
        main.split(',').map(str::trim).collect()
    } else {
        main.split_whitespace().collect()
    };
    if values.iter().any(|v| v.is_empty()) || values.len() > 5 {
        return Err(ParseError::WrongArity);
    }
    Ok((values, slash_alpha))
}

/// Takes exactly N values.
fn take<const N: usize>(values: &[&str]) -> Result<[String; N], ParseError> {
    if values.len() != N {
        return Err(ParseError::WrongArity);
    }
    Ok(std::array::from_fn(|i| values[i].to_owned()))
}

fn number(text: &str) -> Result<f64, ParseError> {
    let value: f64 = text.trim().parse().map_err(|_| ParseError::InvalidNumber)?;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(ParseError::InvalidNumber)
    }
}

/// A channel given as a number on `0..=scale` or a percentage, normalized to 0..1.
fn unit(text: impl AsRef<str>, scale: f64) -> Result<f64, ParseError> {
    let text = text.as_ref();
    let value = match text.strip_suffix('%') {
        Some(p) => number(p)? / 100.0,
        None => number(text)? / scale,
    };
    if (0.0..=1.0).contains(&value) {
        Ok(value)
    } else {
        Err(ParseError::OutOfRange)
    }
}

/// Percent (with or without `%`) normalized to 0..1.
fn percent(text: impl AsRef<str>) -> Result<f64, ParseError> {
    let value = number(text.as_ref().trim_end_matches('%'))? / 100.0;
    if (0.0..=1.0).contains(&value) {
        Ok(value)
    } else {
        Err(ParseError::OutOfRange)
    }
}

/// Hue with optional `deg`, `rad`, `grad` or `turn` unit, wrapped to [0, 360).
fn angle(text: impl AsRef<str>) -> Result<f64, ParseError> {
    let text = text.as_ref();
    let (digits, factor) = [
        ("deg", 1.0),
        ("grad", 0.9),
        ("rad", 180.0 / std::f64::consts::PI),
        ("turn", 360.0),
    ]
    .iter()
    .find_map(|(unit, factor)| text.strip_suffix(unit).map(|d| (d, *factor)))
    .unwrap_or((text, 1.0));
    let degrees = number(digits)? * factor;
    if degrees.abs() > 1e6 {
        return Err(ParseError::OutOfRange);
    }
    Ok(degrees.rem_euclid(360.0))
}

// ---------------------------------------------------------------------------------------------
// Formatting

/// Formats with upstream PowerToys default notation and precision (integers for RGB, HSL, HSV
/// and CMYK) plus alpha when it is not opaque. HEX is lowercase with `#`; OKLCH uses CSS syntax
/// with enough precision to round-trip 8-bit sRGB.
pub fn format(color: &Color, format: Format) -> String {
    let mapped = color.gamut_mapped();
    let [r, g, b, a8] = color.to_rgba8();
    let opaque = a8 == 255;
    let alpha = trim(f64::from(a8) / 255.0, 3);
    let mut out = String::new();
    match format {
        Format::Hex => {
            let _ = write!(out, "#{r:02x}{g:02x}{b:02x}");
            if !opaque {
                let _ = write!(out, "{a8:02x}");
            }
        }
        Format::Rgb => {
            if opaque {
                let _ = write!(out, "rgb({r}, {g}, {b})");
            } else {
                let _ = write!(out, "rgba({r}, {g}, {b}, {alpha})");
            }
        }
        Format::Hsl | Format::Hsv => {
            let quantized = Color {
                alpha: 1.0,
                ..Color::rgb8(r, g, b)
            };
            let (h, s, x) = if format == Format::Hsl {
                quantized.hsl()
            } else {
                quantized.hsv()
            };
            let name = if format == Format::Hsl { "hsl" } else { "hsv" };
            let (h, s, x) = (round0(h) % 360, round0(s * 100.0), round0(x * 100.0));
            if opaque {
                let _ = write!(out, "{name}({h}, {s}%, {x}%)");
            } else {
                let _ = write!(out, "{name}a({h}, {s}%, {x}%, {alpha})");
            }
        }
        Format::Cmyk => {
            let (c, m, y, k) = Color {
                alpha: 1.0,
                ..Color::rgb8(r, g, b)
            }
            .cmyk();
            let p = |v: f64| round0(v * 100.0);
            let _ = write!(out, "cmyk({}%, {}%, {}%, {}%", p(c), p(m), p(y), p(k));
            if !opaque {
                let _ = write!(out, " / {alpha}");
            }
            out.push(')');
        }
        Format::Oklch => {
            let (l, c, h) = Color {
                alpha: 1.0,
                ..mapped
            }
            .oklch();
            let _ = write!(out, "oklch({} {} {}", trim(l, 5), trim(c, 5), trim(h, 3));
            if !opaque {
                let _ = write!(out, " / {alpha}");
            }
            out.push(')');
        }
    }
    out
}

fn round0(value: f64) -> i64 {
    // Avoid "-0" and float fuzz such as 49.999999.
    (value + 1e-9).round() as i64
}

/// Fixed precision with trailing zeros removed and no negative zero.
fn trim(value: f64, digits: usize) -> String {
    let mut text = format!("{value:.digits$}");
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    if text == "-0" {
        text = "0".into();
    }
    text
}

// ---------------------------------------------------------------------------------------------
// Contrast

#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub struct Contrast {
    /// Exact ratio; compare against thresholds without rounding up.
    pub ratio: f64,
    /// Ratio truncated (never rounded up) to two decimals for display.
    pub display: f64,
    pub aa_normal: bool,
    pub aa_large: bool,
    pub aaa_normal: bool,
    pub aaa_large: bool,
    pub non_text: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum ContrastError {
    /// WCAG contrast is defined against an opaque background.
    TranslucentBackground,
}

/// WCAG 2.2 contrast ratio. A translucent foreground is composited over the background first.
pub fn contrast(foreground: &Color, background: &Color) -> Result<Contrast, ContrastError> {
    if background.to_rgba8()[3] != 255 {
        return Err(ContrastError::TranslucentBackground);
    }
    let top = foreground.over(background);
    let (a, b) = (top.relative_luminance(), background.relative_luminance());
    let (hi, lo) = if a >= b { (a, b) } else { (b, a) };
    let ratio = (hi + 0.05) / (lo + 0.05);
    Ok(Contrast {
        ratio,
        display: (ratio * 100.0 + 1e-9).floor() / 100.0,
        aa_normal: ratio >= 4.5,
        aa_large: ratio >= 3.0,
        aaa_normal: ratio >= 7.0,
        aaa_large: ratio >= 4.5,
        non_text: ratio >= 3.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(c: &Color) -> Vec<String> {
        FORMATS.iter().map(|f| format(c, *f)).collect()
    }

    #[test]
    fn upstream_primary_fixtures() {
        // ColorFormatConversionTest.cs at the pinned upstream commit.
        assert_eq!(
            all(&Color::rgb8(255, 0, 0))[..5],
            [
                "#ff0000",
                "rgb(255, 0, 0)",
                "hsl(0, 100%, 50%)",
                "hsv(0, 100%, 100%)",
                "cmyk(0%, 100%, 100%, 0%)"
            ]
        );
        assert_eq!(
            all(&Color::rgb8(255, 255, 255))[..5],
            [
                "#ffffff",
                "rgb(255, 255, 255)",
                "hsl(0, 0%, 100%)",
                "hsv(0, 0%, 100%)",
                "cmyk(0%, 0%, 0%, 0%)"
            ]
        );
        assert_eq!(
            format(&Color::rgb8(0, 255, 0), Format::Cmyk),
            "cmyk(100%, 0%, 100%, 0%)"
        );
        assert_eq!(
            format(&Color::rgb8(0, 255, 0), Format::Hsl),
            "hsl(120, 100%, 50%)"
        );
        assert_eq!(
            format(&Color::rgb8(0, 0, 255), Format::Hsv),
            "hsv(240, 100%, 100%)"
        );
        assert_eq!(
            format(&Color::rgb8(0, 0, 255), Format::Cmyk),
            "cmyk(100%, 100%, 0%, 0%)"
        );
        assert_eq!(
            format(&Color::rgb8(0, 0, 0), Format::Cmyk),
            "cmyk(0%, 0%, 0%, 100%)"
        );
    }

    #[test]
    fn oklch_reference_values() {
        // CSS Color 4 / Ottosson reference: sRGB red is oklch(62.8% 0.2577 29.23).
        assert_eq!(
            format(&Color::rgb8(255, 0, 0), Format::Oklch),
            "oklch(0.62796 0.25768 29.234)"
        );
        assert_eq!(
            format(&Color::rgb8(255, 255, 255), Format::Oklch),
            "oklch(1 0 0)"
        );
        assert_eq!(format(&Color::rgb8(0, 0, 0), Format::Oklch), "oklch(0 0 0)");
        // Achromatic grays report hue 0.
        assert_eq!(Color::rgb8(128, 128, 128).oklch().2, 0.0);
    }

    #[test]
    fn parses_css_and_legacy_syntax() {
        let red = Color::rgb8(255, 0, 0).to_rgba8();
        for text in [
            "#f00",
            "#FF0000",
            "ff0000",
            "#ff0000ff",
            "rgb(255, 0, 0)",
            "rgb(255 0 0)",
            "RGB(100%, 0%, 0%)",
            "rgb(255 0 0 / 1)",
            "hsl(0, 100%, 50%)",
            "hsl(360deg 100% 50%)",
            "hsl(1turn 100% 50%)",
            "hsv(0, 100%, 100%)",
            "hsb(0 100 100)",
            "cmyk(0%, 100%, 100%, 0%)",
            "oklch(0.62796 0.25768 29.234)",
            "oklch(62.8% 0.2577 29.23deg)",
            "  #F00  ",
        ] {
            assert_eq!(parse(text).map(|(_, c)| c.to_rgba8()), Ok(red), "{text}");
        }
    }

    #[test]
    fn alpha_rules() {
        let (_, c) = parse("#ff000080").unwrap();
        assert_eq!(c.to_rgba8(), [255, 0, 0, 128]);
        assert_eq!(format(&c, Format::Hex), "#ff000080");
        assert_eq!(format(&c, Format::Rgb), "rgba(255, 0, 0, 0.502)");
        assert_eq!(
            format(&c, Format::Oklch),
            "oklch(0.62796 0.25768 29.234 / 0.502)"
        );
        let (_, c) = parse("rgb(0 0 255 / 50%)").unwrap();
        assert_eq!(c.to_rgba8()[3], 128);
        assert_eq!(parse("hsl(0 100% 50% / 0.25)").unwrap().1.to_rgba8()[3], 64);
        assert_eq!(parse("#0f08").unwrap().1.to_rgba8(), [0, 255, 0, 136]);
        assert_eq!(
            parse("rgba(255, 0, 0, 0.5)").unwrap().1.to_rgba8(),
            [255, 0, 0, 128]
        );
        assert_eq!(
            parse("hsla(0, 100%, 50%, 0.5)").unwrap().1.to_rgba8(),
            [255, 0, 0, 128]
        );
        // Every format re-parses its own translucent output.
        for f in FORMATS {
            let text = format(&c, f);
            assert_eq!(parse(&text).unwrap().1.to_rgba8()[3], 128, "{text}");
        }
    }

    #[test]
    fn rejects_malformed_input() {
        use ParseError::*;
        for (text, error) in [
            ("", Empty),
            ("   ", Empty),
            ("#ff000", WrongArity),
            ("#gg0000", UnknownSyntax),
            ("rgb(1,2)", WrongArity),
            ("rgb(1,2,3,4,5,6)", WrongArity),
            ("rgb(256, 0, 0)", OutOfRange),
            ("rgb(-1, 0, 0)", OutOfRange),
            ("rgb(1,,2)", WrongArity),
            ("rgb(nan, 0, 0)", InvalidNumber),
            ("rgb(inf, 0, 0)", InvalidNumber),
            ("rgb(1e999, 0, 0)", InvalidNumber),
            ("hsl(0, 101%, 50%)", OutOfRange),
            ("lab(50 0 0)", UnknownSyntax),
            ("rgb(1 2 3", UnknownSyntax),
            ("rgb(1 2 3 / 2)", OutOfRange),
            ("oklch(0.5 0.9 10)", OutOfRange),
            ("hsl(1e300deg 1% 1%)", OutOfRange),
            ("rgba(1, 2, 3, 0.5, 1)", WrongArity),
        ] {
            assert_eq!(parse(text).map(|_| ()), Err(error), "{text:?}");
        }
        assert_eq!(parse(&"1".repeat(INPUT_LIMIT + 1)), Err(TooLong));
    }

    #[test]
    fn exact_round_trips_on_an_8_bit_grid() {
        // HEX, RGB and OKLCH (5/5/3 decimals) must reproduce every 8-bit color exactly.
        for r in (0..=255).step_by(5) {
            for g in (0..=255).step_by(5) {
                for b in (0..=255).step_by(5) {
                    let c = Color::rgb8(r, g, b);
                    for f in [Format::Hex, Format::Rgb, Format::Oklch] {
                        let text = format(&c, f);
                        let back = parse(&text).unwrap().1.to_rgba8();
                        assert_eq!(back, [r, g, b, 255], "{text}");
                    }
                }
            }
        }
    }

    #[test]
    fn integer_formats_round_trip_within_documented_tolerance() {
        // Integer HSL/HSV/CMYK (upstream precision) quantize; the documented bound is 5/255.
        let mut worst = 0;
        for r in (0..=255).step_by(3) {
            for g in (0..=255).step_by(3) {
                for b in (0..=255).step_by(3) {
                    let c = Color::rgb8(r, g, b);
                    for f in [Format::Hsl, Format::Hsv, Format::Cmyk] {
                        let back = parse(&format(&c, f)).unwrap().1.to_rgba8();
                        for (x, y) in back.iter().zip([r, g, b]) {
                            worst = worst.max(x.abs_diff(y));
                        }
                    }
                }
            }
        }
        assert!(worst <= INTEGER_TOLERANCE, "worst channel error {worst}");
    }

    #[test]
    fn out_of_gamut_oklch_is_mapped_into_srgb() {
        // A saturated OKLCH green outside sRGB.
        let (_, c) = parse("oklch(0.9 0.4 140)").unwrap();
        assert!(!c.in_gamut());
        let mapped = c.gamut_mapped();
        assert!(mapped.in_gamut());
        // Lightness and hue are preserved closely; chroma is reduced.
        let (l0, c0, h0) = c.oklch();
        let (l1, c1, h1) = mapped.oklch();
        assert!(
            (l0 - l1).abs() < 0.03 && (h0 - h1).abs() < 3.0 && c1 < c0,
            "{l1} {c1} {h1}"
        );
        // Extremes map to white and black.
        assert_eq!(
            parse("oklch(1 0.3 40)").unwrap().1.to_rgba8(),
            [255, 255, 255, 255]
        );
        assert_eq!(
            parse("oklch(0 0.3 40)").unwrap().1.to_rgba8(),
            [0, 0, 0, 255]
        );
    }

    #[test]
    fn wcag_contrast_fixtures() {
        let white = Color::rgb8(255, 255, 255);
        let black = Color::rgb8(0, 0, 0);
        let c = contrast(&black, &white).unwrap();
        assert_eq!((c.display, c.aaa_normal), (21.0, true));
        // #777777 on white is 4.47:1 (fails AA normal); #767676 is 4.54:1 (passes).
        let c = contrast(&Color::rgb8(0x77, 0x77, 0x77), &white).unwrap();
        assert_eq!((c.display, c.aa_normal, c.aa_large), (4.47, false, true));
        let c = contrast(&Color::rgb8(0x76, 0x76, 0x76), &white).unwrap();
        assert_eq!((c.display, c.aa_normal, c.aaa_normal), (4.54, true, false));
        // Symmetric and 1:1 for identical colors.
        assert_eq!(
            contrast(&white, &black).unwrap().ratio,
            contrast(&black, &white).unwrap().ratio
        );
        assert_eq!(contrast(&white, &white).unwrap().display, 1.0);
        // Translucent foreground composites; translucent background is refused.
        let half = parse("rgb(0 0 0 / 50%)").unwrap().1;
        let c = contrast(&half, &white).unwrap();
        assert!(c.ratio > 3.0 && c.ratio < 4.5, "{}", c.ratio);
        assert_eq!(
            contrast(&black, &half),
            Err(ContrastError::TranslucentBackground)
        );
    }

    #[test]
    fn property_parse_is_total_and_formats_reparse() {
        let mut rng = crate::Rng::new(0xC0102);
        for _ in 0..20_000 {
            // Random text never panics.
            let _ = parse(&rng.text(40));
            // Random structured input never panics either.
            let text = format!(
                "{}({} {} {} / {})",
                ["rgb", "hsl", "hsv", "cmyk", "oklch", "x"][rng.below(6) as usize],
                rng.below(400) as f64 / 3.0,
                rng.below(120),
                rng.below(120),
                rng.below(200) as f64 / 100.0
            );
            let _ = parse(&text);
            // Every 8-bit color with alpha: all formats re-parse, HEX/RGB/OKLCH exactly.
            let c = Color {
                alpha: rng.below(256) as f64 / 255.0,
                ..Color::rgb8(
                    rng.below(256) as u8,
                    rng.below(256) as u8,
                    rng.below(256) as u8,
                )
            };
            let original = c.to_rgba8();
            for f in FORMATS {
                let back = parse(&format(&c, f))
                    .expect("own output parses")
                    .1
                    .to_rgba8();
                let bound = if matches!(f, Format::Hex | Format::Rgb | Format::Oklch) {
                    0
                } else {
                    INTEGER_TOLERANCE
                };
                for (x, y) in back[..3].iter().zip(&original[..3]) {
                    assert!(x.abs_diff(*y) <= bound, "{f:?} {original:?} -> {back:?}");
                }
                assert!(back[3].abs_diff(original[3]) <= 1, "{f:?} alpha");
            }
            // Contrast is symmetric and within [1, 21] for opaque pairs.
            let other = Color::rgb8(
                rng.below(256) as u8,
                rng.below(256) as u8,
                rng.below(256) as u8,
            );
            let opaque = Color { alpha: 1.0, ..c };
            let (a, b) = (
                contrast(&opaque, &other).unwrap(),
                contrast(&other, &opaque).unwrap(),
            );
            assert!((a.ratio - b.ratio).abs() < 1e-12 && (1.0..=21.0 + 1e-9).contains(&a.ratio));
        }
    }

    #[test]
    fn property_gamut_mapping_always_lands_in_srgb() {
        let mut rng = crate::Rng::new(77);
        for _ in 0..5_000 {
            let text = format!(
                "oklch({} {} {})",
                rng.below(1001) as f64 / 1000.0,
                rng.below(501) as f64 / 1000.0,
                rng.below(3600) as f64 / 10.0
            );
            let (_, c) = parse(&text).unwrap();
            assert!(c.gamut_mapped().in_gamut(), "{text}");
        }
    }
}
