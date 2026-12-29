use std::collections::BTreeMap;
use std::fmt::Write;

use serde::{Deserialize, Serialize};

use crate::units::{PointMm, RectMm};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubIconOverride {
    pub fill_color: Option<String>,
    pub stroke_color: Option<String>,
    pub visible: bool,
    pub translate_x_mm: f64,
    pub translate_y_mm: f64,
    pub scale: f64,
}

impl Default for SubIconOverride {
    fn default() -> Self {
        Self {
            fill_color: None,
            stroke_color: None,
            visible: true,
            translate_x_mm: 0.0,
            translate_y_mm: 0.0,
            scale: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EraserStroke {
    pub id: String,
    pub radius_mm: f64,
    pub points: Vec<PointMm>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IconNode {
    pub id: String,
    pub name: String,
    pub asset_ref: String,
    pub position: PointMm,
    pub width_mm: f64,
    pub height_mm: f64,
    pub rotation_rad: f64,
    pub opacity: f64,
    pub snapped_membrane_id: Option<String>,
    pub snapped_arc_length: Option<f64>,
    pub group_overrides: BTreeMap<String, SubIconOverride>,
    pub role_overrides: BTreeMap<String, SubIconOverride>,
    pub eraser_strokes: Vec<EraserStroke>,
}

impl IconNode {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        asset_ref: impl Into<String>,
        position: PointMm,
        width_mm: f64,
        height_mm: f64,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            asset_ref: asset_ref.into(),
            position,
            width_mm,
            height_mm,
            rotation_rad: 0.0,
            opacity: 1.0,
            snapped_membrane_id: None,
            snapped_arc_length: None,
            group_overrides: BTreeMap::new(),
            role_overrides: BTreeMap::new(),
            eraser_strokes: Vec::new(),
        }
    }
}

pub fn extract_named_groups(svg: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor = 0;
    while let Some(rel_start) = svg[cursor..].find("<g ") {
        let tag_start = cursor + rel_start;
        let Some(rel_end) = svg[tag_start..].find('>') else {
            break;
        };
        let tag = &svg[tag_start..tag_start + rel_end + 1];
        if let Some(group_id) = extract_attr(tag, "id") {
            let trimmed = group_id.trim();
            if !trimmed.is_empty() && !out.iter().any(|existing| existing == trimmed) {
                out.push(trimmed.to_string());
            }
        }
        cursor = tag_start + rel_end + 1;
    }
    out
}

pub fn apply_subicon_overrides(
    svg: &str,
    group_overrides: &BTreeMap<String, SubIconOverride>,
    role_overrides: &BTreeMap<String, SubIconOverride>,
) -> String {
    if group_overrides.is_empty() && role_overrides.is_empty() {
        return svg.to_string();
    }

    let mut output = String::with_capacity(svg.len() + 128);
    let mut cursor = 0;

    while let Some(rel_start) = svg[cursor..].find('<') {
        let tag_start = cursor + rel_start;
        output.push_str(&svg[cursor..tag_start]);

        let Some(rel_end) = svg[tag_start..].find('>') else {
            output.push_str(&svg[tag_start..]);
            return output;
        };
        let tag_end = tag_start + rel_end + 1;
        let tag = &svg[tag_start..tag_end];

        if tag.starts_with("<path ") {
            output.push_str(&rewrite_path_tag(tag, role_overrides));
        } else if tag.starts_with("<g ") {
            output.push_str(&rewrite_group_tag(tag, group_overrides));
        } else {
            output.push_str(tag);
        }

        cursor = tag_end;
    }

    output.push_str(&svg[cursor..]);
    output
}

pub fn build_even_odd_clip_path_d(bounds: RectMm, strokes: &[EraserStroke]) -> String {
    let mut d = String::new();
    let x0 = bounds.x;
    let y0 = bounds.y;
    let x1 = bounds.x + bounds.width;
    let y1 = bounds.y + bounds.height;
    let _ = write!(
        d,
        "M{:.3} {:.3}H{:.3}V{:.3}H{:.3}Z",
        x0, y0, x1, y1, x0
    );

    for stroke in strokes {
        let r = stroke.radius_mm.max(0.2);
        for pt in &stroke.points {
            let _ = write!(
                d,
                " M{:.3} {:.3}A{:.3} {:.3} 0 1 0 {:.3} {:.3}A{:.3} {:.3} 0 1 0 {:.3} {:.3}Z",
                pt.x - r,
                pt.y,
                r,
                r,
                pt.x + r,
                pt.y,
                r,
                r,
                pt.x - r,
                pt.y
            );
        }
    }

    d
}

fn rewrite_path_tag(tag: &str, role_overrides: &BTreeMap<String, SubIconOverride>) -> String {
    let Some(role) = extract_attr(tag, "data-color-role") else {
        return tag.to_string();
    };
    let Some(spec) = role_overrides.get(role) else {
        return tag.to_string();
    };

    let mut updated = tag.to_string();
    if let Some(fill) = &spec.fill_color {
        updated = replace_or_insert_attr(&updated, "fill", fill);
    }
    if let Some(stroke) = &spec.stroke_color {
        updated = replace_or_insert_attr(&updated, "stroke", stroke);
    }
    if !spec.visible {
        updated = replace_or_insert_attr(&updated, "display", "none");
    }
    if spec.translate_x_mm.abs() > 1e-4
        || spec.translate_y_mm.abs() > 1e-4
        || (spec.scale - 1.0).abs() > 1e-4
    {
        let transform = format!(
            "translate({:.3} {:.3}) scale({:.3})",
            spec.translate_x_mm, spec.translate_y_mm, spec.scale
        );
        updated = replace_or_insert_attr(&updated, "transform", &transform);
    }
    updated
}

fn rewrite_group_tag(tag: &str, group_overrides: &BTreeMap<String, SubIconOverride>) -> String {
    let Some(group_id) = extract_attr(tag, "id") else {
        return tag.to_string();
    };
    let Some(spec) = group_overrides.get(group_id) else {
        return tag.to_string();
    };

    let mut updated = tag.to_string();
    if !spec.visible {
        updated = replace_or_insert_attr(&updated, "display", "none");
    }
    if let Some(fill) = &spec.fill_color {
        updated = replace_or_insert_attr(&updated, "fill", fill);
    }
    if spec.translate_x_mm.abs() > 1e-4
        || spec.translate_y_mm.abs() > 1e-4
        || (spec.scale - 1.0).abs() > 1e-4
    {
        let transform = format!(
            "translate({:.3} {:.3}) scale({:.3})",
            spec.translate_x_mm, spec.translate_y_mm, spec.scale
        );
        updated = replace_or_insert_attr(&updated, "transform", &transform);
    }
    updated
}

fn extract_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{}=\"", name);
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')? + start;
    Some(&tag[start..end])
}

fn replace_or_insert_attr(tag: &str, name: &str, value: &str) -> String {
    let needle = format!("{}=\"", name);
    if let Some(pos) = tag.find(&needle) {
        let val_start = pos + needle.len();
        if let Some(rel_end) = tag[val_start..].find('"') {
            let mut out = String::with_capacity(tag.len() + value.len());
            out.push_str(&tag[..val_start]);
            out.push_str(value);
            out.push_str(&tag[val_start + rel_end..]);
            return out;
        }
    }

    let insert_at = if tag.ends_with("/>") {
        tag.len() - 2
    } else {
        tag.len() - 1
    };
    let mut out = String::with_capacity(tag.len() + name.len() + value.len() + 4);
    out.push_str(&tag[..insert_at]);
    let _ = write!(out, " {}=\"{}\"", name, value);
    out.push_str(&tag[insert_at..]);
    out
}
