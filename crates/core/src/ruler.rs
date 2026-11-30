// SPDX-License-Identifier: MIT
//! Display-relative ruler measurements independent of any window system.
use serde::{Deserialize, Serialize};

pub const MAX_EDGE: f64 = 6144.0;
pub const MAX_PIXELS: f64 = 24_000_000.0;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    Horizontal,
    Vertical,
    BoundingBox,
    PointToPoint,
}

impl Mode {
    pub fn native_id(self) -> u8 {
        match self {
            Self::Horizontal => 0,
            Self::Vertical => 1,
            Self::BoundingBox => 2,
            Self::PointToPoint => 3,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// The visible display axes after system rotation. The desktop origin uses bottom-left points.
#[derive(Clone, Copy, Debug)]
pub struct Display {
    pub origin: Point,
    pub width: f64,
    pub height: f64,
    pub backing_width: f64,
    pub backing_height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Units {
    pub points: f64,
    pub backing_pixels: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Value {
    Length { length: Units },
    Bounds { width: Units, height: Units },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Measurement {
    pub mode: Mode,
    pub value: Value,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Error {
    Unavailable,
    Busy,
    InvalidDisplay,
    DisplayTooLarge,
    DisplayChanged,
    OutsideDisplay,
    Cancelled,
    TimedOut,
}

impl Display {
    fn validate(self) -> Result<(), Error> {
        if !self.origin.x.is_finite()
            || !self.origin.y.is_finite()
            || [
                self.width,
                self.height,
                self.backing_width,
                self.backing_height,
            ]
            .iter()
            .any(|size| !size.is_finite() || *size < 1.0)
        {
            return Err(Error::InvalidDisplay);
        }
        if self.backing_width > MAX_EDGE
            || self.backing_height > MAX_EDGE
            || self.backing_width * self.backing_height > MAX_PIXELS
            || self.width > MAX_EDGE
            || self.height > MAX_EDGE
        {
            return Err(Error::DisplayTooLarge);
        }
        Ok(())
    }

    fn visual(self, global: Point) -> Result<Point, Error> {
        let x = global.x - self.origin.x;
        let y = global.y - self.origin.y;
        if !(0.0..=self.width).contains(&x) || !(0.0..=self.height).contains(&y) {
            return Err(Error::OutsideDisplay);
        }
        Ok(Point {
            x,
            y: self.height - y,
        })
    }
}

pub fn measure(
    display: Display,
    start: Point,
    end: Point,
    mode: Mode,
) -> Result<Measurement, Error> {
    display.validate()?;
    let start = display.visual(start)?;
    let end = display.visual(end)?;
    let dx = (end.x - start.x).abs();
    let dy = (end.y - start.y).abs();
    let width = Units {
        points: dx,
        backing_pixels: dx * (display.backing_width / display.width),
    };
    let height = Units {
        points: dy,
        backing_pixels: dy * (display.backing_height / display.height),
    };
    let value = match mode {
        Mode::Horizontal => Value::Length { length: width },
        Mode::Vertical => Value::Length { length: height },
        Mode::BoundingBox => Value::Bounds { width, height },
        Mode::PointToPoint => Value::Length {
            length: Units {
                points: width.points.hypot(height.points),
                backing_pixels: width.backing_pixels.hypot(height.backing_pixels),
            },
        },
    };
    Ok(Measurement { mode, value })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f64, y: f64) -> Point {
        Point { x, y }
    }
    fn display(x: f64, y: f64, width: f64, height: f64, scale: f64) -> Display {
        Display {
            origin: point(x, y),
            width,
            height,
            backing_width: width * scale,
            backing_height: height * scale,
        }
    }
    fn length(points: f64, backing_pixels: f64) -> Value {
        Value::Length {
            length: Units {
                points,
                backing_pixels,
            },
        }
    }

    #[test]
    fn known_pixel_dimensions_hold_in_all_four_modes() {
        let screen = display(-900.0, -200.0, 900.0, 600.0, 2.0);
        let start = point(-145.0, -100.0);
        let end = point(-445.0, 300.0);
        for (mode, expected) in [
            (Mode::Horizontal, length(300.0, 600.0)),
            (Mode::Vertical, length(400.0, 800.0)),
            (Mode::PointToPoint, length(500.0, 1000.0)),
            (
                Mode::BoundingBox,
                Value::Bounds {
                    width: Units {
                        points: 300.0,
                        backing_pixels: 600.0,
                    },
                    height: Units {
                        points: 400.0,
                        backing_pixels: 800.0,
                    },
                },
            ),
        ] {
            assert_eq!(measure(screen, start, end, mode).unwrap().value, expected);
            assert_eq!(measure(screen, end, start, mode).unwrap().value, expected);
        }
    }

    #[test]
    fn fractional_scaling_uses_rotated_visual_axes_and_rejects_other_displays() {
        let portrait = display(700.0, -1000.0, 640.0, 1024.0, 1.25);
        let landscape = display(-600.0, 0.0, 1300.0, 600.0, 2.0);
        let start = point(700.0, -1000.0);
        let end = point(800.0, -800.0);
        assert_eq!(
            measure(portrait, start, end, Mode::Horizontal)
                .unwrap()
                .value,
            length(100.0, 125.0)
        );
        assert_eq!(
            measure(portrait, start, end, Mode::Vertical).unwrap().value,
            length(200.0, 250.0)
        );
        assert_eq!(
            measure(landscape, start, end, Mode::Vertical),
            Err(Error::OutsideDisplay)
        );
        assert_eq!(
            measure(portrait, end, point(699.5, 0.0), Mode::BoundingBox),
            Err(Error::OutsideDisplay)
        );

        let wide = Display {
            backing_width: 960.0,
            ..portrait
        };
        assert_eq!(
            measure(wide, start, end, Mode::Horizontal).unwrap().value,
            length(100.0, 150.0)
        );
        let Value::Length { length } = measure(wide, start, end, Mode::PointToPoint).unwrap().value
        else {
            panic!("expected distance");
        };
        assert!((length.backing_pixels - 150.0_f64.hypot(250.0)).abs() < 1e-10);
    }

    #[test]
    fn rejects_bad_geometry_without_producing_nonfinite_values() {
        let plain = display(0.0, 0.0, 800.0, 600.0, 1.0);
        let point = point(0.0, 0.0);
        assert_eq!(
            measure(plain, point, point, Mode::Horizontal)
                .unwrap()
                .value,
            length(0.0, 0.0)
        );
        assert_eq!(
            measure(
                Display {
                    width: f64::NAN,
                    ..plain
                },
                point,
                point,
                Mode::Vertical
            ),
            Err(Error::InvalidDisplay)
        );
        assert_eq!(
            measure(
                Display {
                    backing_width: 9000.0,
                    ..plain
                },
                point,
                point,
                Mode::Vertical
            ),
            Err(Error::DisplayTooLarge)
        );
        assert_eq!(
            measure(
                plain,
                Point {
                    x: f64::INFINITY,
                    y: 0.0
                },
                point,
                Mode::Vertical
            ),
            Err(Error::OutsideDisplay)
        );
    }
}
