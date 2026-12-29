pub mod error;
pub mod palette;
pub mod stroke;
pub mod style_harmonizer;
mod svg_emit;

use serde::{Deserialize, Serialize};

pub use error::NormalizeError;
pub use palette::{JournalPalette, MappedColor, RgbColor, remap_solid_color};
pub use stroke::{StrokePolicy, optical_contour_width, optical_extent};
pub use style_harmonizer::{QualityMetrics, StyleMode, compute_quality_score};

use svg_emit::EmitContext;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NormalizeOptions {
    pub palette: JournalPalette,
    pub stroke_policy: StrokePolicy,
    pub source_spdx: Option<String>,
    #[serde(default)]
    pub style_mode: StyleMode,
}

impl Default for NormalizeOptions {
    fn default() -> Self {
        Self {
            palette: JournalPalette::Nature,
            stroke_policy: StrokePolicy::default(),
            source_spdx: None,
            style_mode: StyleMode::BioRender25D,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NormalizeReport {
    pub palette: JournalPalette,
    pub style_mode: StyleMode,
    pub viewbox_width: f32,
    pub viewbox_height: f32,
    pub paths_emitted: usize,
    pub gradients_remapped: usize,
    pub gradients_synthesized: usize,
    pub filters_stripped: usize,
    pub raster_images_flagged: usize,
    pub named_groups: Vec<String>,
    pub color_roles: Vec<String>,
    pub requires_adapted_attribution: bool,
    pub quality_score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NormalizedSvg {
    pub svg: String,
    pub report: NormalizeReport,
}

pub fn normalize_svg(
    raw_svg: &str,
    options: &NormalizeOptions,
) -> Result<NormalizedSvg, NormalizeError> {
    let parse_options = usvg::Options::default();
    let tree = usvg::Tree::from_str(raw_svg, &parse_options)
        .map_err(|err| NormalizeError::SvgParse(err.to_string()))?;

    let size = tree.size();
    let mut ctx = EmitContext::new(
        options.palette,
        options.stroke_policy,
        options.style_mode,
        size.width(),
        size.height(),
    );
    let svg = ctx.emit_tree(&tree);

    let requires_adapted_attribution = options
        .source_spdx
        .as_deref()
        .map(|spdx| spdx.to_ascii_uppercase().starts_with("CC-BY"))
        .unwrap_or(false);

    let named_groups: Vec<String> = ctx.named_groups.into_iter().collect();
    let color_roles: Vec<String> = ctx.color_roles.into_iter().collect();
    let quality_score = compute_quality_score(&QualityMetrics {
        viewbox_width: size.width(),
        viewbox_height: size.height(),
        paths_emitted: ctx.paths_emitted,
        gradients_total: ctx.gradients_remapped + ctx.gradients_synthesized,
        named_groups: named_groups.len(),
        color_roles: color_roles.len(),
        raster_images_flagged: ctx.raster_images_flagged,
    });

    let report = NormalizeReport {
        palette: options.palette,
        style_mode: options.style_mode,
        viewbox_width: size.width(),
        viewbox_height: size.height(),
        paths_emitted: ctx.paths_emitted,
        gradients_remapped: ctx.gradients_remapped,
        gradients_synthesized: ctx.gradients_synthesized,
        filters_stripped: ctx.filters_stripped,
        raster_images_flagged: ctx.raster_images_flagged,
        named_groups,
        color_roles,
        requires_adapted_attribution,
        quality_score,
    };

    Ok(NormalizedSvg { svg, report })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_neutral_colors_and_remaps_chromatics() {
        let white = remap_solid_color(RgbColor::new(255, 255, 255), JournalPalette::Nature);
        let black = remap_solid_color(RgbColor::new(0, 0, 0), JournalPalette::Nature);
        let gray = remap_solid_color(RgbColor::new(128, 128, 128), JournalPalette::Nature);
        let red = remap_solid_color(RgbColor::new(220, 40, 40), JournalPalette::Nature);

        assert_eq!(white.rgb, RgbColor::new(255, 255, 255));
        assert_eq!(black.rgb, RgbColor::new(0, 0, 0));
        assert_eq!(gray.rgb, RgbColor::new(128, 128, 128));
        assert_eq!(white.role, "neutral");
        assert_ne!(red.role, "neutral");
    }

    #[test]
    fn remaps_gradients_preserves_named_groups_and_normalizes_strokes() {
        let input = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
            <defs>
                <radialGradient id="g1" cx="50%" cy="50%" r="50%">
                    <stop offset="0%" stop-color="#ffffff"/>
                    <stop offset="100%" stop-color="#e63946"/>
                </radialGradient>
            </defs>
            <g id="membrane_core" opacity="0.95">
                <circle cx="50" cy="50" r="40" fill="url(#g1)" stroke="#111111" stroke-width="5"/>
            </g>
        </svg>"##;

        let options = NormalizeOptions {
            palette: JournalPalette::OkabeIto,
            stroke_policy: StrokePolicy::default(),
            source_spdx: Some("CC-BY-4.0".to_string()),
            style_mode: StyleMode::BioRender25D,
        };

        let result = normalize_svg(input, &options).expect("valid svg");
        assert_eq!(result.report.paths_emitted, 1);
        assert_eq!(result.report.gradients_remapped, 1);
        assert!(result.report.requires_adapted_attribution);
        assert!(result.svg.contains("radialGradient"));
        assert!(result.svg.contains("stop-color=\"#ffffff\""));
        assert!(result.svg.contains("stroke-linecap=\"round\""));
        assert!(result.svg.contains("data-color-role="));
    }

    #[test]
    fn synthesizes_25d_shading_and_optical_contours_on_flat_shapes() {
        let flat_small = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
            <circle cx="12" cy="12" r="9" fill="#2a9d8f"/>
        </svg>"##;
        let flat_large = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 240">
            <circle cx="120" cy="120" r="90" fill="#2a9d8f"/>
        </svg>"##;

        let res_25d = normalize_svg(flat_small, &NormalizeOptions::default()).expect("25d");
        assert_eq!(res_25d.report.gradients_synthesized, 1);
        assert!(res_25d.svg.contains("<linearGradient"));
        assert!(res_25d.svg.contains("stroke-width="));
        assert!(res_25d.report.quality_score >= 60.0);

        let res_large = normalize_svg(flat_large, &NormalizeOptions::default()).expect("large");
        let w_small = optical_contour_width(24.0, 24.0, true, &StrokePolicy::default());
        let w_large = optical_contour_width(240.0, 240.0, true, &StrokePolicy::default());
        assert!((w_large / w_small - 10.0).abs() < 0.01);
        assert_eq!(res_large.report.gradients_synthesized, 1);

        let res_flat = normalize_svg(
            flat_small,
            &NormalizeOptions {
                style_mode: StyleMode::CleanFlat,
                ..NormalizeOptions::default()
            },
        )
        .expect("flat");
        assert_eq!(res_flat.report.gradients_synthesized, 0);
        assert!(!res_flat.svg.contains("<linearGradient"));
    }

    #[test]
    fn flags_embedded_raster_images_and_strips_filters() {
        let input = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
            <defs>
                <filter id="blur"><feGaussianBlur stdDeviation="2"/></filter>
            </defs>
            <g filter="url(#blur)">
                <rect x="4" y="4" width="56" height="56" fill="#22aa66"/>
            </g>
            <image width="10" height="10" href="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII="/>
        </svg>"##;

        let result = normalize_svg(input, &NormalizeOptions::default()).expect("valid svg");
        assert_eq!(result.report.filters_stripped, 1);
        assert_eq!(result.report.raster_images_flagged, 1);
        assert!(!result.svg.contains("<image"));
        assert!(!result.svg.contains("<filter"));
    }

    #[test]
    fn preserves_named_groups_without_opacity_trick() {
        let input = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 60">
            <g id="outer_membrane"><rect x="4" y="6" width="92" height="48" rx="24" fill="#e76f51" stroke="#1d3557" stroke-width="2.5"/></g>
            <g id="cristae"><path d="M18 30C24 14 30 46 36 30" fill="none" stroke="#f4a261" stroke-width="3.5"/></g>
        </svg>"##;
        let result = normalize_svg(input, &NormalizeOptions::default()).expect("normalized");
        assert!(result.report.named_groups.contains(&"outer_membrane".to_string()));
        assert!(result.report.named_groups.contains(&"cristae".to_string()));
        assert!(result.svg.contains("id=\"cristae\""));
    }

    #[test]
    fn produces_deterministic_output() {
        let input = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 80 80">
            <rect x="10" y="10" width="60" height="60" fill="#3366cc" stroke="#000" stroke-width="2"/>
        </svg>"##;
        let opts = NormalizeOptions::default();
        let a = normalize_svg(input, &opts).unwrap();
        let b = normalize_svg(input, &opts).unwrap();
        assert_eq!(a.svg, b.svg);
        assert_eq!(a.report, b.report);
    }
}
