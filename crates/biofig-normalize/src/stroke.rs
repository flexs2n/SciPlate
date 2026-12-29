use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StrokePolicy {
    pub nominal_width_mm: f32,
    pub primary_mm: f32,
    pub detail_mm: f32,
    pub primary_threshold_mm: f32,
}

impl Default for StrokePolicy {
    fn default() -> Self {
        Self {
            nominal_width_mm: 24.0,
            primary_mm: 0.35,
            detail_mm: 0.18,
            primary_threshold_mm: 0.26,
        }
    }
}

pub fn optical_extent(viewbox_width: f32, viewbox_height: f32) -> f32 {
    ((viewbox_width * viewbox_width + viewbox_height * viewbox_height) * 0.5)
        .sqrt()
        .max(1.0)
}

pub fn optical_contour_width(
    viewbox_width: f32,
    viewbox_height: f32,
    use_primary: bool,
    policy: &StrokePolicy,
) -> f32 {
    let extent = optical_extent(viewbox_width, viewbox_height);
    let mm_per_unit = policy.nominal_width_mm / extent;
    let target_mm = if use_primary {
        policy.primary_mm
    } else {
        policy.detail_mm
    };
    target_mm / mm_per_unit
}

pub fn normalize_stroke_width(
    raw_width: f32,
    transform_scale: f32,
    viewbox_extent: f32,
    policy: &StrokePolicy,
) -> f32 {
    let safe_extent = viewbox_extent.max(1.0);
    let mm_per_unit = policy.nominal_width_mm / safe_extent;
    let effective_mm = raw_width * transform_scale.max(0.001) * mm_per_unit;
    let target_mm = if effective_mm >= policy.primary_threshold_mm {
        policy.primary_mm
    } else {
        policy.detail_mm
    };
    target_mm / mm_per_unit
}

pub fn average_transform_scale(transform: usvg::Transform) -> f32 {
    let sx = (transform.sx * transform.sx + transform.ky * transform.ky).sqrt();
    let sy = (transform.kx * transform.kx + transform.sy * transform.sy).sqrt();
    0.5 * (sx + sy)
}
