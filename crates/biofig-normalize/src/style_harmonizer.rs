use palette::Oklab;
use serde::{Deserialize, Serialize};

use crate::palette::RgbColor;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleMode {
    CleanFlat,
    #[default]
    BioRender25D,
    LineArt,
}

impl StyleMode {
    pub fn from_slug(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "clean_flat" | "flat" => Self::CleanFlat,
            "line_art" | "line" => Self::LineArt,
            _ => Self::BioRender25D,
        }
    }
}

pub fn synthesize_25d_stops(base: RgbColor) -> [RgbColor; 3] {
    let lab = base.to_oklab();
    let highlight = RgbColor::from_oklab(Oklab::new(
        (lab.l + 0.14).clamp(0.18, 0.96),
        lab.a * 0.82,
        lab.b * 0.82,
    ));
    let shadow = RgbColor::from_oklab(Oklab::new(
        (lab.l - 0.14).clamp(0.12, 0.86),
        lab.a * 1.06,
        lab.b * 1.06,
    ));
    [highlight, base, shadow]
}

pub fn optical_contour_color(base: RgbColor) -> RgbColor {
    let lab = base.to_oklab();
    let target_l = (lab.l - 0.34).clamp(0.14, 0.34);
    RgbColor::from_oklab(Oklab::new(target_l, lab.a * 0.62, lab.b * 0.62))
}

pub fn line_art_tint_color(base: RgbColor) -> RgbColor {
    let lab = base.to_oklab();
    RgbColor::from_oklab(Oklab::new(0.93, lab.a * 0.28, lab.b * 0.28))
}

pub struct QualityMetrics {
    pub viewbox_width: f32,
    pub viewbox_height: f32,
    pub paths_emitted: usize,
    pub gradients_total: usize,
    pub named_groups: usize,
    pub color_roles: usize,
    pub raster_images_flagged: usize,
}

pub fn compute_quality_score(metrics: &QualityMetrics) -> f32 {
    if metrics.paths_emitted == 0 {
        return 0.0;
    }

    let mut score = 45.0_f32;

    if (3..=180).contains(&metrics.paths_emitted) {
        score += 20.0;
    } else if (2..=450).contains(&metrics.paths_emitted) {
        score += 12.0;
    } else if metrics.paths_emitted > 900 {
        score -= 18.0;
    } else {
        score += 4.0;
    }

    let min_dim = metrics.viewbox_width.min(metrics.viewbox_height).max(0.1);
    let max_dim = metrics.viewbox_width.max(metrics.viewbox_height).max(0.1);
    let ratio = max_dim / min_dim;
    if ratio <= 2.4 {
        score += 10.0;
    } else if ratio <= 4.0 {
        score += 5.0;
    } else {
        score -= 8.0;
    }

    if metrics.named_groups > 0 {
        score += (metrics.named_groups.min(4) as f32) * 3.0;
    }

    if metrics.color_roles >= 2 {
        score += ((metrics.color_roles.min(4) - 1) as f32) * 3.0;
    }

    if metrics.gradients_total > 0 {
        score += 6.0;
    }

    if metrics.raster_images_flagged > 0 {
        score -= 35.0;
    }

    score.clamp(0.0, 100.0)
}
