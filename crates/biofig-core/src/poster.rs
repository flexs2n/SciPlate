use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::schema::{Artboard, BiofigDocument, SceneNode};
use crate::units::{PointMm, RectMm};

pub const POSTER_MIN_BODY_FONT_PT: f64 = 18.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PosterOrientation {
    Landscape,
    Portrait,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PosterSizePreset {
    A0,
    Us48x36In,
}

impl PosterSizePreset {
    pub fn dimensions_mm(self, orientation: PosterOrientation) -> (f64, f64) {
        let (long_side, short_side) = match self {
            Self::A0 => (1189.0, 841.0),
            Self::Us48x36In => (1219.2, 914.4),
        };
        match orientation {
            PosterOrientation::Landscape => (long_side, short_side),
            PosterOrientation::Portrait => (short_side, long_side),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PosterSection {
    pub id: String,
    pub title: String,
    pub order: usize,
    pub weight: f64,
    pub accent_color: String,
    pub node_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PosterGridLayout {
    pub preset: PosterSizePreset,
    pub orientation: PosterOrientation,
    pub columns: usize,
    pub margin_mm: f64,
    pub gutter_mm: f64,
    pub header_height_mm: f64,
    pub min_body_font_pt: f64,
    pub sections: Vec<PosterSection>,
}

impl PosterGridLayout {
    pub fn new(preset: PosterSizePreset, orientation: PosterOrientation) -> Self {
        let columns = match orientation {
            PosterOrientation::Landscape => 3,
            PosterOrientation::Portrait => 2,
        };
        Self {
            preset,
            orientation,
            columns,
            margin_mm: 32.0,
            gutter_mm: 24.0,
            header_height_mm: 135.0,
            min_body_font_pt: POSTER_MIN_BODY_FONT_PT,
            sections: Vec::new(),
        }
    }

    pub fn compute_section_rects(&self, width_mm: f64, height_mm: f64) -> BTreeMap<String, RectMm> {
        let mut rects = BTreeMap::new();
        let cols = self.columns.max(1);
        let usable_w = (width_mm - self.margin_mm * 2.0 - self.gutter_mm * (cols - 1) as f64).max(40.0);
        let col_w = usable_w / cols as f64;
        let body_top = self.margin_mm + self.header_height_mm + self.gutter_mm;
        let body_h = (height_mm - body_top - self.margin_mm).max(40.0);

        let mut ordered: Vec<&PosterSection> = self.sections.iter().collect();
        ordered.sort_by_key(|s| s.order);

        let mut col_buckets: Vec<Vec<&PosterSection>> = vec![Vec::new(); cols];
        for (idx, section) in ordered.into_iter().enumerate() {
            col_buckets[idx % cols].push(section);
        }

        for (col_idx, bucket) in col_buckets.into_iter().enumerate() {
            if bucket.is_empty() {
                continue;
            }
            let x = self.margin_mm + col_idx as f64 * (col_w + self.gutter_mm);
            let total_weight: f64 = bucket.iter().map(|s| s.weight.max(0.2)).sum();
            let avail_h = (body_h - self.gutter_mm * (bucket.len() - 1) as f64).max(20.0);
            let mut cursor_y = body_top;

            for section in bucket {
                let h = avail_h * (section.weight.max(0.2) / total_weight);
                rects.insert(section.id.clone(), RectMm::new(x, cursor_y, col_w, h));
                cursor_y += h + self.gutter_mm;
            }
        }

        rects
    }
}

pub fn reflow_poster_artboard(
    doc: &mut BiofigDocument,
    artboard_id: &str,
    target_orientation: PosterOrientation,
) -> bool {
    let Some(board_idx) = doc.artboards.iter().position(|b| b.id == artboard_id) else {
        return false;
    };
    let Some(old_layout) = doc.artboards[board_idx].poster_layout.clone() else {
        return false;
    };

    let old_w = doc.artboards[board_idx].width_mm;
    let old_h = doc.artboards[board_idx].height_mm;
    let old_rects = old_layout.compute_section_rects(old_w, old_h);

    let (new_w, new_h) = old_layout.preset.dimensions_mm(target_orientation);
    let mut new_layout = old_layout.clone();
    new_layout.orientation = target_orientation;
    new_layout.columns = match target_orientation {
        PosterOrientation::Landscape => 3,
        PosterOrientation::Portrait => 2,
    };
    let new_rects = new_layout.compute_section_rects(new_w, new_h);
    let min_font = new_layout.min_body_font_pt.max(POSTER_MIN_BODY_FONT_PT);

    for section in &new_layout.sections {
        let Some(&old_rect) = old_rects.get(&section.id) else {
            continue;
        };
        let Some(&new_rect) = new_rects.get(&section.id) else {
            continue;
        };
        let sx = (new_rect.width / old_rect.width.max(1.0)).clamp(0.45, 2.2);
        let sy = (new_rect.height / old_rect.height.max(1.0)).clamp(0.45, 2.2);
        let uniform_scale = sx.min(sy);

        for node_id in &section.node_ids {
            if let Some(node) = doc.find_node_mut(node_id) {
                remap_node_between_rects(node, old_rect, new_rect, uniform_scale, min_font);
            }
        }
    }

    let board = &mut doc.artboards[board_idx];
    board.width_mm = new_w;
    board.height_mm = new_h;
    board.poster_layout = Some(new_layout);
    true
}

pub fn poster_header_rect(board: &Artboard) -> Option<RectMm> {
    let layout = board.poster_layout.as_ref()?;
    Some(RectMm::new(
        layout.margin_mm,
        layout.margin_mm,
        (board.width_mm - layout.margin_mm * 2.0).max(40.0),
        layout.header_height_mm,
    ))
}

fn remap_node_between_rects(
    node: &mut SceneNode,
    old_rect: RectMm,
    new_rect: RectMm,
    scale: f64,
    min_font_pt: f64,
) {
    let map_point = |p: PointMm| -> PointMm {
        let rx = (p.x - old_rect.x) / old_rect.width.max(1.0);
        let ry = (p.y - old_rect.y) / old_rect.height.max(1.0);
        PointMm::new(
            new_rect.x + rx * new_rect.width,
            new_rect.y + ry * new_rect.height,
        )
    };

    match node {
        SceneNode::RichText(txt) => {
            txt.position = map_point(txt.position);
            txt.font_size_pt = (txt.font_size_pt * scale).max(min_font_pt);
            txt.max_width_mm = Some((new_rect.width - 28.0).max(60.0));
        }
        SceneNode::Table(tbl) => {
            tbl.position = map_point(tbl.position);
            let width_scale = new_rect.width / old_rect.width.max(1.0);
            for col in &mut tbl.col_widths_mm {
                *col *= width_scale;
            }
            for row in &mut tbl.row_heights_mm {
                *row *= scale;
            }
            tbl.font_size_pt = (tbl.font_size_pt * scale).max(min_font_pt * 0.85);
        }
        SceneNode::Shape(shape) => {
            let p = map_point(PointMm::new(shape.bounds.x, shape.bounds.y));
            shape.bounds = RectMm::new(
                p.x,
                p.y,
                shape.bounds.width * (new_rect.width / old_rect.width.max(1.0)),
                shape.bounds.height * (new_rect.height / old_rect.height.max(1.0)),
            );
        }
        SceneNode::Icon(icon) => {
            icon.position = map_point(icon.position);
            icon.width_mm *= scale;
            icon.height_mm *= scale;
        }
        SceneNode::Mol3d(mol) => {
            mol.position = map_point(mol.position);
            mol.width_mm *= scale;
            mol.height_mm *= scale;
        }
        SceneNode::Plot(plot) => {
            plot.position = map_point(plot.position);
            plot.style.width_mm *= scale;
            plot.style.height_mm *= scale;
            plot.style.font_size_pt = (plot.style.font_size_pt * scale).max(7.0);
        }
        SceneNode::Protein(p) => {
            p.position = map_point(p.position);
            p.width_mm *= scale;
            p.height_mm *= scale;
        }
        SceneNode::Antibody(ab) => {
            ab.position = map_point(ab.position);
            ab.scale *= scale;
        }
        SceneNode::Membrane(m) => {
            for seg in &mut m.path.segments {
                seg.p0 = map_point(seg.p0);
                seg.p1 = map_point(seg.p1);
                seg.p2 = map_point(seg.p2);
                seg.p3 = map_point(seg.p3);
            }
        }
        SceneNode::ParametricBrush(b) => {
            for seg in &mut b.path.segments {
                seg.p0 = map_point(seg.p0);
                seg.p1 = map_point(seg.p1);
                seg.p2 = map_point(seg.p2);
                seg.p3 = map_point(seg.p3);
            }
        }
        SceneNode::CurvedText(ct) => {
            for seg in &mut ct.path.segments {
                seg.p0 = map_point(seg.p0);
                seg.p1 = map_point(seg.p1);
                seg.p2 = map_point(seg.p2);
                seg.p3 = map_point(seg.p3);
            }
            ct.font_size_pt = (ct.font_size_pt * scale).max(min_font_pt);
        }
        SceneNode::Image(img) => {
            img.position = map_point(img.position);
            img.width_mm *= scale;
            img.height_mm *= scale;
        }
        SceneNode::VectorPath(vp) => {
            for seg in &mut vp.path.segments {
                seg.p0 = map_point(seg.p0);
                seg.p1 = map_point(seg.p1);
                seg.p2 = map_point(seg.p2);
                seg.p3 = map_point(seg.p3);
            }
        }
        SceneNode::Connector(_) | SceneNode::ExplodedBrush(_) => {}
    }
}
