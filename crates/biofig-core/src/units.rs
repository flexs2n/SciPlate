use kurbo::{Point, Vec2};
use serde::{Deserialize, Serialize};

pub const PX_PER_MM: f64 = 96.0 / 25.4;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PointMm {
    pub x: f64,
    pub y: f64,
}

impl PointMm {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn to_kurbo(self) -> Point {
        Point::new(self.x, self.y)
    }

    pub fn from_kurbo(point: Point) -> Self {
        Self {
            x: point.x,
            y: point.y,
        }
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
    }

    pub fn offset(self, delta: Vec2Mm) -> Self {
        Self {
            x: self.x + delta.x,
            y: self.y + delta.y,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Vec2Mm {
    pub x: f64,
    pub y: f64,
}

impl Vec2Mm {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn from_kurbo(vec: Vec2) -> Self {
        Self { x: vec.x, y: vec.y }
    }

    pub fn length(self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            x: self.x * factor,
            y: self.y * factor,
        }
    }

    pub fn normalized(self) -> Self {
        let len = self.length();
        if len < 1e-9 {
            Self::new(1.0, 0.0)
        } else {
            Self::new(self.x / len, self.y / len)
        }
    }

    pub fn perp_normal(self) -> Self {
        Self::new(-self.y, self.x)
    }
}
