use kurbo::{Point, Vec2};
use serde::{Deserialize, Serialize};

pub const PX_PER_MM: f64 = 96.0 / 25.4;
pub const MM_PER_PT: f64 = 25.4 / 72.0;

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

    pub fn round_canonical(self) -> Self {
        Self {
            x: round_mm(self.x),
            y: round_mm(self.y),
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

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RectMm {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl RectMm {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn center(self) -> PointMm {
        PointMm::new(self.x + self.width * 0.5, self.y + self.height * 0.5)
    }

    pub fn contains(self, point: PointMm) -> bool {
        point.x >= self.x
            && point.x <= self.x + self.width
            && point.y >= self.y
            && point.y <= self.y + self.height
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JournalPreset {
    NatureSingleCol,
    NatureOneHalfCol,
    NatureDoubleCol,
    CellSingleCol,
    CellOneHalfCol,
    CellDoubleCol,
    ScienceSingleCol,
    ScienceOneHalfCol,
    ScienceDoubleCol,
    PnasSingleCol,
    PnasOneHalfCol,
    PnasDoubleCol,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct JournalSpec {
    pub preset: JournalPreset,
    pub label: &'static str,
    pub width_mm: f64,
    pub default_height_mm: f64,
    pub min_font_pt: f64,
    pub palette_slug: &'static str,
}

impl JournalPreset {
    pub fn all_standard() -> &'static [JournalPreset] {
        &[
            JournalPreset::NatureSingleCol,
            JournalPreset::NatureOneHalfCol,
            JournalPreset::NatureDoubleCol,
            JournalPreset::CellSingleCol,
            JournalPreset::CellOneHalfCol,
            JournalPreset::CellDoubleCol,
            JournalPreset::ScienceSingleCol,
            JournalPreset::ScienceOneHalfCol,
            JournalPreset::ScienceDoubleCol,
            JournalPreset::PnasSingleCol,
            JournalPreset::PnasOneHalfCol,
            JournalPreset::PnasDoubleCol,
        ]
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        match slug {
            "nature_single_col" => Some(Self::NatureSingleCol),
            "nature_one_half_col" => Some(Self::NatureOneHalfCol),
            "nature_double_col" => Some(Self::NatureDoubleCol),
            "cell_single_col" => Some(Self::CellSingleCol),
            "cell_one_half_col" => Some(Self::CellOneHalfCol),
            "cell_double_col" => Some(Self::CellDoubleCol),
            "science_single_col" => Some(Self::ScienceSingleCol),
            "science_one_half_col" => Some(Self::ScienceOneHalfCol),
            "science_double_col" => Some(Self::ScienceDoubleCol),
            "pnas_single_col" => Some(Self::PnasSingleCol),
            "pnas_one_half_col" => Some(Self::PnasOneHalfCol),
            "pnas_double_col" => Some(Self::PnasDoubleCol),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }

    pub fn spec(self) -> JournalSpec {
        match self {
            Self::NatureSingleCol => JournalSpec {
                preset: self,
                label: "Nature — Single Column (89 mm)",
                width_mm: 89.0,
                default_height_mm: 110.0,
                min_font_pt: 5.0,
                palette_slug: "nature",
            },
            Self::NatureOneHalfCol => JournalSpec {
                preset: self,
                label: "Nature — 1.5 Column (120 mm)",
                width_mm: 120.0,
                default_height_mm: 110.0,
                min_font_pt: 5.0,
                palette_slug: "nature",
            },
            Self::NatureDoubleCol => JournalSpec {
                preset: self,
                label: "Nature — Double Column (183 mm)",
                width_mm: 183.0,
                default_height_mm: 130.0,
                min_font_pt: 5.0,
                palette_slug: "nature",
            },
            Self::CellSingleCol => JournalSpec {
                preset: self,
                label: "Cell — Single Column (85 mm)",
                width_mm: 85.0,
                default_height_mm: 110.0,
                min_font_pt: 6.0,
                palette_slug: "cell",
            },
            Self::CellOneHalfCol => JournalSpec {
                preset: self,
                label: "Cell — 1.5 Column (114 mm)",
                width_mm: 114.0,
                default_height_mm: 110.0,
                min_font_pt: 6.0,
                palette_slug: "cell",
            },
            Self::CellDoubleCol => JournalSpec {
                preset: self,
                label: "Cell — Double Column (174 mm)",
                width_mm: 174.0,
                default_height_mm: 130.0,
                min_font_pt: 6.0,
                palette_slug: "cell",
            },
            Self::ScienceSingleCol => JournalSpec {
                preset: self,
                label: "Science — Single Column (55 mm)",
                width_mm: 55.0,
                default_height_mm: 90.0,
                min_font_pt: 5.0,
                palette_slug: "science",
            },
            Self::ScienceOneHalfCol => JournalSpec {
                preset: self,
                label: "Science — 1.5 Column (120 mm)",
                width_mm: 120.0,
                default_height_mm: 110.0,
                min_font_pt: 5.0,
                palette_slug: "science",
            },
            Self::ScienceDoubleCol => JournalSpec {
                preset: self,
                label: "Science — Double Column (175 mm)",
                width_mm: 175.0,
                default_height_mm: 130.0,
                min_font_pt: 5.0,
                palette_slug: "science",
            },
            Self::PnasSingleCol => JournalSpec {
                preset: self,
                label: "PNAS — Single Column (87 mm)",
                width_mm: 87.0,
                default_height_mm: 110.0,
                min_font_pt: 6.0,
                palette_slug: "okabe_ito",
            },
            Self::PnasOneHalfCol => JournalSpec {
                preset: self,
                label: "PNAS — 1.5 Column (114 mm)",
                width_mm: 114.0,
                default_height_mm: 110.0,
                min_font_pt: 6.0,
                palette_slug: "okabe_ito",
            },
            Self::PnasDoubleCol => JournalSpec {
                preset: self,
                label: "PNAS — Double Column (178 mm)",
                width_mm: 178.0,
                default_height_mm: 130.0,
                min_font_pt: 6.0,
                palette_slug: "okabe_ito",
            },
            Self::Custom => JournalSpec {
                preset: self,
                label: "Custom Artboard",
                width_mm: 180.0,
                default_height_mm: 120.0,
                min_font_pt: 5.0,
                palette_slug: "nature",
            },
        }
    }
}

pub fn round_mm(value: f64) -> f64 {
    let rounded = (value * 1000.0).round() / 1000.0;
    if rounded == -0.0 { 0.0 } else { rounded }
}
