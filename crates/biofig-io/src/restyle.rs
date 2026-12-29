use std::sync::Arc;

use biofig_core::{BiofigDocument, BrandKitTheme, JournalPreset, SceneNode};
use biofig_normalize::{JournalPalette, NormalizeOptions, StrokePolicy, normalize_svg};

use crate::error::IoError;

pub fn restyle_document(
    doc: &BiofigDocument,
    preset: Option<JournalPreset>,
    theme: Option<&BrandKitTheme>,
) -> Result<BiofigDocument, IoError> {
    let mut updated = doc.clone();

    if let Some(target_preset) = preset {
        let spec = target_preset.spec();
        updated.meta.journal_preset = target_preset;
        updated.meta.palette_slug = spec.palette_slug.to_string();
        if let Some(board) = updated.artboards.first_mut() {
            let scale_x = spec.width_mm / board.width_mm.max(1.0);
            board.width_mm = spec.width_mm;
            board.height_mm = (board.height_mm * scale_x).max(40.0);
        }
    }

    if let Some(brand) = theme {
        updated.meta.palette_slug = brand.palette_slug.clone();
        updated.meta.brand_kit_ref = Some(brand.name.clone());

        for node in &mut updated.nodes {
            match node {
                SceneNode::Membrane(m) => {
                    m.style.outer_head_color = brand.primary_color.clone();
                    m.style.inner_head_color = brand.secondary_color.clone();
                    m.style.head_stroke_color = brand.stroke_color.clone();
                }
                SceneNode::ParametricBrush(b) => {
                    b.style.primary_color = brand.primary_color.clone();
                    b.style.secondary_color = brand.secondary_color.clone();
                    b.style.accent_color = brand.accent_color.clone();
                    b.style.stroke_color = brand.stroke_color.clone();
                }
                SceneNode::Connector(c) => {
                    c.style.stroke_color = brand.stroke_color.clone();
                }
                SceneNode::RichText(t) => {
                    t.font_family = brand.font_family.clone();
                    t.default_color = brand.stroke_color.clone();
                }
                SceneNode::CurvedText(ct) => {
                    ct.font_family = brand.font_family.clone();
                    ct.color = brand.secondary_color.clone();
                }
                SceneNode::Table(tbl) => {
                    tbl.font_family = brand.font_family.clone();
                }
                SceneNode::Plot(plot) => {
                    plot.style.font_family = brand.font_family.clone();
                    plot.style.axis_color = brand.stroke_color.clone();
                    plot.style.palette = vec![
                        brand.primary_color.clone(),
                        brand.secondary_color.clone(),
                        brand.accent_color.clone(),
                        "#E9C46A".to_string(),
                        "#6D597A".to_string(),
                    ];
                    if let Some(ds) = updated.datasets.get(&plot.dataset_ref) {
                        plot.rebuild_from_dataset(ds);
                    }
                }
                _ => {}
            }
        }
    }

    let palette = parse_palette(&updated.meta.palette_slug);
    let stroke_policy = theme
        .map(|b| StrokePolicy {
            primary_mm: b.primary_stroke_mm as f32,
            detail_mm: b.detail_stroke_mm as f32,
            ..StrokePolicy::default()
        })
        .unwrap_or_default();

    for asset_arc in updated.assets.values_mut() {
        let asset = Arc::make_mut(asset_arc);
        let options = NormalizeOptions {
            palette,
            stroke_policy,
            source_spdx: asset.spdx.clone(),
            ..NormalizeOptions::default()
        };
        let normalized = normalize_svg(&asset.svg_inline, &options)?;
        asset.svg_inline = normalized.svg;
        asset.modified_by_normalizer = true;
    }

    Ok(updated)
}

fn parse_palette(slug: &str) -> JournalPalette {
    match slug {
        "cell" => JournalPalette::Cell,
        "science" => JournalPalette::Science,
        "okabe_ito" => JournalPalette::OkabeIto,
        _ => JournalPalette::Nature,
    }
}
