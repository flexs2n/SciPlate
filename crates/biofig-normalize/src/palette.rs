use palette::{IntoColor, Oklab, Srgb};
use serde::{Deserialize, Serialize};

const NEUTRAL_CHROMA_THRESHOLD: f32 = 0.03;
const MULTI_HUE_ANGLE_THRESHOLD_RAD: f32 = 0.96;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JournalPalette {
    Nature,
    Cell,
    Science,
    OkabeIto,
}

impl JournalPalette {
    pub fn all() -> &'static [JournalPalette] {
        &[
            JournalPalette::Nature,
            JournalPalette::Cell,
            JournalPalette::Science,
            JournalPalette::OkabeIto,
        ]
    }

    pub fn slug(self) -> &'static str {
        match self {
            JournalPalette::Nature => "nature",
            JournalPalette::Cell => "cell",
            JournalPalette::Science => "science",
            JournalPalette::OkabeIto => "okabe_ito",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            JournalPalette::Nature => "Nature",
            JournalPalette::Cell => "Cell",
            JournalPalette::Science => "Science",
            JournalPalette::OkabeIto => "Okabe-Ito",
        }
    }

    pub fn swatches(self) -> &'static [PaletteSwatch] {
        match self {
            JournalPalette::Nature => &NATURE_SWATCHES,
            JournalPalette::Cell => &CELL_SWATCHES,
            JournalPalette::Science => &SCIENCE_SWATCHES,
            JournalPalette::OkabeIto => &OKABE_ITO_SWATCHES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_usvg(color: usvg::Color) -> Self {
        Self {
            r: color.red,
            g: color.green,
            b: color.blue,
        }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    pub fn to_oklab(self) -> Oklab {
        let srgb = Srgb::new(
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
        );
        srgb.into_linear().into_color()
    }

    pub fn from_oklab(lab: Oklab) -> Self {
        let linear: palette::LinSrgb = lab.into_color();
        let clamped = palette::LinSrgb::new(
            linear.red.clamp(0.0, 1.0),
            linear.green.clamp(0.0, 1.0),
            linear.blue.clamp(0.0, 1.0),
        );
        let srgb: Srgb = clamped.into_color();
        Self {
            r: (srgb.red.clamp(0.0, 1.0) * 255.0).round() as u8,
            g: (srgb.green.clamp(0.0, 1.0) * 255.0).round() as u8,
            b: (srgb.blue.clamp(0.0, 1.0) * 255.0).round() as u8,
        }
    }

    pub fn chroma(self) -> f32 {
        let lab = self.to_oklab();
        (lab.a * lab.a + lab.b * lab.b).sqrt()
    }

    pub fn is_neutral(self) -> bool {
        self.chroma() < NEUTRAL_CHROMA_THRESHOLD
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PaletteSwatch {
    pub role: &'static str,
    pub rgb: RgbColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MappedColor {
    pub rgb: RgbColor,
    pub role: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RemappedStop {
    pub offset: f32,
    pub rgb: RgbColor,
    pub opacity: f32,
}

const NATURE_SWATCHES: [PaletteSwatch; 6] = [
    PaletteSwatch { role: "navy", rgb: RgbColor::new(0x1D, 0x35, 0x57) },
    PaletteSwatch { role: "teal", rgb: RgbColor::new(0x2A, 0x9D, 0x8F) },
    PaletteSwatch { role: "coral", rgb: RgbColor::new(0xE7, 0x6F, 0x51) },
    PaletteSwatch { role: "amber", rgb: RgbColor::new(0xE9, 0xC4, 0x6A) },
    PaletteSwatch { role: "slate", rgb: RgbColor::new(0x45, 0x7B, 0x9D) },
    PaletteSwatch { role: "plum", rgb: RgbColor::new(0x6D, 0x59, 0x7A) },
];

const CELL_SWATCHES: [PaletteSwatch; 6] = [
    PaletteSwatch { role: "crimson", rgb: RgbColor::new(0xB2, 0x18, 0x2B) },
    PaletteSwatch { role: "steel", rgb: RgbColor::new(0x21, 0x66, 0xAC) },
    PaletteSwatch { role: "emerald", rgb: RgbColor::new(0x1B, 0x78, 0x37) },
    PaletteSwatch { role: "ochre", rgb: RgbColor::new(0xD9, 0x5F, 0x02) },
    PaletteSwatch { role: "violet", rgb: RgbColor::new(0x75, 0x70, 0xB3) },
    PaletteSwatch { role: "rose", rgb: RgbColor::new(0xC5, 0x1B, 0x7D) },
];

const SCIENCE_SWATCHES: [PaletteSwatch; 6] = [
    PaletteSwatch { role: "royal", rgb: RgbColor::new(0x00, 0x46, 0x8B) },
    PaletteSwatch { role: "vermilion", rgb: RgbColor::new(0xED, 0x00, 0x00) },
    PaletteSwatch { role: "forest", rgb: RgbColor::new(0x42, 0xB5, 0x40) },
    PaletteSwatch { role: "cyan", rgb: RgbColor::new(0x00, 0x99, 0xB4) },
    PaletteSwatch { role: "magenta", rgb: RgbColor::new(0x92, 0x5E, 0x9F) },
    PaletteSwatch { role: "rust", rgb: RgbColor::new(0xAD, 0x00, 0x2A) },
];

const OKABE_ITO_SWATCHES: [PaletteSwatch; 7] = [
    PaletteSwatch { role: "orange", rgb: RgbColor::new(0xE6, 0x9F, 0x00) },
    PaletteSwatch { role: "sky", rgb: RgbColor::new(0x56, 0xB4, 0xE9) },
    PaletteSwatch { role: "green", rgb: RgbColor::new(0x00, 0x9E, 0x73) },
    PaletteSwatch { role: "yellow", rgb: RgbColor::new(0xF0, 0xE4, 0x42) },
    PaletteSwatch { role: "blue", rgb: RgbColor::new(0x00, 0x72, 0xB2) },
    PaletteSwatch { role: "vermilion", rgb: RgbColor::new(0xD5, 0x5E, 0x00) },
    PaletteSwatch { role: "purple", rgb: RgbColor::new(0xCC, 0x79, 0xA7) },
];

pub fn remap_solid_color(color: RgbColor, palette: JournalPalette) -> MappedColor {
    let source_lab = color.to_oklab();
    let source_chroma = chroma_of(source_lab);
    if source_chroma < NEUTRAL_CHROMA_THRESHOLD {
        return MappedColor {
            rgb: color,
            role: "neutral",
        };
    }

    let swatch = nearest_swatch(source_lab, palette.swatches());
    let mapped_rgb = project_onto_swatch(source_lab, swatch.rgb.to_oklab());
    MappedColor {
        rgb: mapped_rgb,
        role: swatch.role,
    }
}

pub fn remap_gradient_stops(
    stops: &[usvg::Stop],
    palette: JournalPalette,
) -> (Vec<RemappedStop>, &'static str) {
    let anchor = dominant_chromatic_stop(stops);
    let anchor_swatch = anchor.map(|(_, lab)| nearest_swatch(lab, palette.swatches()));
    let primary_role = anchor_swatch.map(|swatch| swatch.role).unwrap_or("neutral");

    let remapped = stops
        .iter()
        .map(|stop| {
            let source_rgb = RgbColor::from_usvg(stop.color());
            let source_lab = source_rgb.to_oklab();
            let mapped_rgb = if chroma_of(source_lab) < NEUTRAL_CHROMA_THRESHOLD {
                source_rgb
            } else {
                let target_swatch = select_stop_swatch(source_lab, anchor, anchor_swatch, palette);
                project_onto_swatch(source_lab, target_swatch.rgb.to_oklab())
            };

            RemappedStop {
                offset: stop.offset().get(),
                rgb: mapped_rgb,
                opacity: stop.opacity().get(),
            }
        })
        .collect();

    (remapped, primary_role)
}

fn dominant_chromatic_stop(stops: &[usvg::Stop]) -> Option<(f32, Oklab)> {
    stops
        .iter()
        .map(|stop| {
            let lab = RgbColor::from_usvg(stop.color()).to_oklab();
            (chroma_of(lab), lab)
        })
        .filter(|(chroma, _)| *chroma >= NEUTRAL_CHROMA_THRESHOLD)
        .max_by(|a, b| a.0.total_cmp(&b.0))
}

fn select_stop_swatch(
    source_lab: Oklab,
    anchor: Option<(f32, Oklab)>,
    anchor_swatch: Option<&'static PaletteSwatch>,
    palette: JournalPalette,
) -> &'static PaletteSwatch {
    if let (Some((_, anchor_lab)), Some(swatch)) = (anchor, anchor_swatch) {
        if hue_delta(source_lab, anchor_lab) <= MULTI_HUE_ANGLE_THRESHOLD_RAD {
            return swatch;
        }
    }
    nearest_swatch(source_lab, palette.swatches())
}

fn nearest_swatch(source: Oklab, swatches: &'static [PaletteSwatch]) -> &'static PaletteSwatch {
    swatches
        .iter()
        .min_by(|left, right| {
            swatch_distance(source, left.rgb.to_oklab())
                .total_cmp(&swatch_distance(source, right.rgb.to_oklab()))
        })
        .unwrap_or(&swatches[0])
}

fn swatch_distance(source: Oklab, candidate: Oklab) -> f32 {
    let angle = hue_delta(source, candidate);
    let dl = source.l - candidate.l;
    let da = source.a - candidate.a;
    let db = source.b - candidate.b;
    let euclidean = (dl * dl * 0.35 + da * da + db * db).sqrt();
    angle * 0.45 + euclidean
}

fn project_onto_swatch(source: Oklab, swatch: Oklab) -> RgbColor {
    let target_lightness = (0.72 * source.l + 0.28 * swatch.l).clamp(0.08, 0.96);
    let source_chroma = chroma_of(source);
    let swatch_chroma = chroma_of(swatch).max(0.001);
    let lightness_envelope = (4.0 * target_lightness * (1.0 - target_lightness)).clamp(0.15, 1.0);
    let blended_chroma = (0.55 * swatch_chroma + 0.45 * source_chroma) * lightness_envelope.sqrt();
    let scale = blended_chroma / swatch_chroma;

    RgbColor::from_oklab(Oklab::new(
        target_lightness,
        swatch.a * scale,
        swatch.b * scale,
    ))
}

fn chroma_of(lab: Oklab) -> f32 {
    (lab.a * lab.a + lab.b * lab.b).sqrt()
}

fn hue_delta(first: Oklab, second: Oklab) -> f32 {
    let h1 = first.b.atan2(first.a);
    let h2 = second.b.atan2(second.a);
    let mut diff = (h1 - h2).abs();
    if diff > std::f32::consts::PI {
        diff = std::f32::consts::TAU - diff;
    }
    diff
}
