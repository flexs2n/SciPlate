use std::collections::BTreeMap;
use std::sync::Arc;

use biofig_stats::DatasetTable;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};

use crate::antibody::AntibodyNode;
use crate::bilayer::{BilayerStyle, ExplodedLipid, MembraneNode, TransmembraneProtein};
use crate::brushes::ParametricBrushNode;
use crate::connector::{ArrowheadKind, ConnectorNode};
use crate::curve::BezierPath;
use crate::mol3d::Mol3dNode;
use crate::plot::PlotNode;
use crate::poster::PosterGridLayout;
use crate::slides::SlideMasterConfig;
use crate::subicon::{EraserStroke, IconNode};
use crate::text_table::{CurvedTextNode, RichTextNode, TableNode};
use crate::units::{JournalPreset, PointMm, RectMm};

pub const SCHEMA_VERSION: &str = "2.1.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentMode {
    Illustration,
    Poster,
    Slides,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LicensePolicy {
    Cc0Only,
    CcBySafe,
    Unrestricted,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrandKitTheme {
    pub name: String,
    pub palette_slug: String,
    pub primary_color: String,
    pub secondary_color: String,
    pub accent_color: String,
    pub stroke_color: String,
    pub font_family: String,
    pub primary_stroke_mm: f64,
    pub detail_stroke_mm: f64,
}

impl Default for BrandKitTheme {
    fn default() -> Self {
        Self {
            name: "SciPlate Default".to_string(),
            palette_slug: "nature".to_string(),
            primary_color: "#2A9D8F".to_string(),
            secondary_color: "#457B9D".to_string(),
            accent_color: "#E76F51".to_string(),
            stroke_color: "#1D3557".to_string(),
            font_family: "Liberation Sans".to_string(),
            primary_stroke_mm: 0.35,
            detail_stroke_mm: 0.18,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocumentMeta {
    pub title: String,
    pub journal_preset: JournalPreset,
    pub license_policy: LicensePolicy,
    pub brand_kit_ref: Option<String>,
    pub palette_slug: String,
}

impl Default for DocumentMeta {
    fn default() -> Self {
        Self {
            title: "Untitled Figure".to_string(),
            journal_preset: JournalPreset::NatureDoubleCol,
            license_policy: LicensePolicy::CcBySafe,
            brand_kit_ref: None,
            palette_slug: "nature".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Artboard {
    pub id: String,
    pub name: String,
    pub width_mm: f64,
    pub height_mm: f64,
    pub background_color: String,
    pub node_ids: Vec<String>,
    #[serde(default)]
    pub speaker_notes: Option<String>,
    #[serde(default)]
    pub poster_layout: Option<PosterGridLayout>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetOrigin {
    Registry,
    LocalVerified,
    LocalUnverified,
    LabOriginal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmbeddedAsset {
    pub id: String,
    pub name: String,
    pub source: String,
    pub author: String,
    pub spdx: Option<String>,
    pub doi: Option<String>,
    pub url: Option<String>,
    pub sha256: String,
    pub origin: AssetOrigin,
    pub modified_by_normalizer: bool,
    pub svg_inline: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShapeNode {
    pub id: String,
    pub name: String,
    pub kind: BasicShapeKind,
    pub bounds: RectMm,
    pub rotation_rad: f64,
    pub fill_color: String,
    pub stroke_color: String,
    pub stroke_width_mm: f64,
    pub corner_radius_mm: f64,
    pub opacity: f64,
    pub eraser_strokes: Vec<EraserStroke>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BasicShapeKind {
    Rectangle,
    Ellipse,
    RoundedBox,
    ZoomLoupe,
    BraceLeft,
    BraceRight,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExplodedBrushNode {
    pub id: String,
    pub name: String,
    pub lipids: Vec<ExplodedLipid>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScaleBarSpec {
    pub enabled: bool,
    pub label: String,
    pub bar_width_fraction: f64,
    pub color: String,
    pub show_backdrop: bool,
}

impl Default for ScaleBarSpec {
    fn default() -> Self {
        Self {
            enabled: true,
            label: "50 µm".to_string(),
            bar_width_fraction: 0.24,
            color: "#FFFFFF".to_string(),
            show_backdrop: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ImageCrop {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

impl Default for ImageCrop {
    fn default() -> Self {
        Self {
            left: 0.0,
            right: 0.0,
            top: 0.0,
            bottom: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LadderMarker {
    pub label: String,
    pub y_fraction: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GelAnnotation {
    pub enabled: bool,
    pub lanes: Vec<String>,
    pub ladder_markers: Vec<LadderMarker>,
    pub label_color: String,
}

impl Default for GelAnnotation {
    fn default() -> Self {
        Self {
            enabled: true,
            lanes: vec![
                "Ctrl".to_string(),
                "1 µM".to_string(),
                "10 µM".to_string(),
                "100 µM".to_string(),
            ],
            ladder_markers: vec![
                LadderMarker { label: "130 kDa".to_string(), y_fraction: 0.16 },
                LadderMarker { label: "70 kDa".to_string(), y_fraction: 0.38 },
                LadderMarker { label: "55 kDa".to_string(), y_fraction: 0.58 },
                LadderMarker { label: "35 kDa".to_string(), y_fraction: 0.80 },
            ],
            label_color: "#0F172A".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageNode {
    pub id: String,
    pub name: String,
    pub data_uri: Arc<String>,
    pub position: PointMm,
    pub width_mm: f64,
    pub height_mm: f64,
    pub rotation_rad: f64,
    pub opacity: f64,
    pub brightness: f64,
    pub contrast: f64,
    #[serde(default)]
    pub crop: ImageCrop,
    #[serde(default)]
    pub scale_bar: Option<ScaleBarSpec>,
    #[serde(default)]
    pub gel_annotation: Option<GelAnnotation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VectorPathNode {
    pub id: String,
    pub name: String,
    pub path: BezierPath,
    pub stroke_color: String,
    pub stroke_width_mm: f64,
    pub fill_color: Option<String>,
    pub dashed: bool,
    pub end_arrow: ArrowheadKind,
    pub opacity: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "node_type", rename_all = "snake_case")]
pub enum SceneNode {
    Membrane(MembraneNode),
    ParametricBrush(ParametricBrushNode),
    Protein(TransmembraneProtein),
    Icon(IconNode),
    Mol3d(Mol3dNode),
    Plot(PlotNode),
    Image(ImageNode),
    VectorPath(VectorPathNode),
    Connector(ConnectorNode),
    Antibody(AntibodyNode),
    RichText(RichTextNode),
    CurvedText(CurvedTextNode),
    Table(TableNode),
    Shape(ShapeNode),
    ExplodedBrush(ExplodedBrushNode),
}

impl SceneNode {
    pub fn id(&self) -> &str {
        match self {
            Self::Membrane(n) => &n.id,
            Self::ParametricBrush(n) => &n.id,
            Self::Protein(n) => &n.id,
            Self::Icon(n) => &n.id,
            Self::Mol3d(n) => &n.id,
            Self::Plot(n) => &n.id,
            Self::Image(n) => &n.id,
            Self::VectorPath(n) => &n.id,
            Self::Connector(n) => &n.id,
            Self::Antibody(n) => &n.id,
            Self::RichText(n) => &n.id,
            Self::CurvedText(n) => &n.id,
            Self::Table(n) => &n.id,
            Self::Shape(n) => &n.id,
            Self::ExplodedBrush(n) => &n.id,
        }
    }

    pub fn bounding_box(&self) -> Option<RectMm> {
        match self {
            Self::Protein(p) => Some(RectMm::new(
                p.position.x - p.width_mm * 0.5,
                p.position.y - p.height_mm * 0.5,
                p.width_mm,
                p.height_mm,
            )),
            Self::Icon(icon) => Some(RectMm::new(
                icon.position.x - icon.width_mm * 0.5,
                icon.position.y - icon.height_mm * 0.5,
                icon.width_mm,
                icon.height_mm,
            )),
            Self::Mol3d(mol) => Some(mol.bounding_box()),
            Self::Plot(plot) => Some(plot.bounding_box()),
            Self::Image(img) => Some(RectMm::new(
                img.position.x,
                img.position.y,
                img.width_mm,
                img.height_mm,
            )),
            Self::VectorPath(vp) => path_bounds(&vp.path.segments, vp.stroke_width_mm.max(1.2)),
            Self::Antibody(ab) => Some(ab.bounding_box()),
            Self::RichText(txt) => Some(txt.bounding_box()),
            Self::Table(tbl) => Some(tbl.bounding_box()),
            Self::Shape(shape) => Some(shape.bounds),
            Self::Membrane(m) => path_bounds(&m.path.segments, m.style.bilayer_thickness_mm * 0.6),
            Self::ParametricBrush(b) => path_bounds(&b.path.segments, 4.0),
            Self::CurvedText(c) => path_bounds(&c.path.segments, c.font_size_pt * 0.5),
            Self::Connector(_) | Self::ExplodedBrush(_) => None,
        }
    }

    pub fn translate(&mut self, dx: f64, dy: f64) {
        match self {
            Self::Protein(p) => {
                p.position.x += dx;
                p.position.y += dy;
            }
            Self::Icon(icon) => {
                icon.position.x += dx;
                icon.position.y += dy;
            }
            Self::Mol3d(mol) => {
                mol.position.x += dx;
                mol.position.y += dy;
            }
            Self::Plot(plot) => {
                plot.position.x += dx;
                plot.position.y += dy;
            }
            Self::Image(img) => {
                img.position.x += dx;
                img.position.y += dy;
            }
            Self::VectorPath(vp) => translate_segments(&mut vp.path.segments, dx, dy),
            Self::Antibody(ab) => {
                ab.position.x += dx;
                ab.position.y += dy;
            }
            Self::RichText(txt) => {
                txt.position.x += dx;
                txt.position.y += dy;
            }
            Self::Table(tbl) => {
                tbl.position.x += dx;
                tbl.position.y += dy;
            }
            Self::Shape(shape) => {
                shape.bounds.x += dx;
                shape.bounds.y += dy;
            }
            Self::Membrane(m) => translate_segments(&mut m.path.segments, dx, dy),
            Self::ParametricBrush(b) => translate_segments(&mut b.path.segments, dx, dy),
            Self::CurvedText(c) => translate_segments(&mut c.path.segments, dx, dy),
            Self::ExplodedBrush(e) => {
                for lipid in &mut e.lipids {
                    lipid.head.x += dx;
                    lipid.head.y += dy;
                    for pt in &mut lipid.tail_left {
                        pt.x += dx;
                        pt.y += dy;
                    }
                    for pt in &mut lipid.tail_right {
                        pt.x += dx;
                        pt.y += dy;
                    }
                }
            }
            Self::Connector(_) => {}
        }
    }

    pub fn apply_bilayer_style(&mut self, style: BilayerStyle) -> bool {
        if let Self::Membrane(membrane) = self {
            membrane.style = style;
            true
        } else {
            false
        }
    }

    pub fn rotation_rad(&self) -> Option<f64> {
        match self {
            Self::Protein(p) => Some(p.rotation_rad),
            Self::Icon(icon) => Some(icon.rotation_rad),
            Self::Mol3d(mol) => Some(mol.rotation_rad),
            Self::Image(img) => Some(img.rotation_rad),
            Self::Antibody(ab) => Some(ab.rotation_rad),
            Self::Shape(shape) => Some(shape.rotation_rad),
            _ => None,
        }
    }

    pub fn set_rotation(&mut self, rotation_rad: f64) -> bool {
        match self {
            Self::Protein(p) => {
                p.rotation_rad = rotation_rad;
                true
            }
            Self::Icon(icon) => {
                icon.rotation_rad = rotation_rad;
                true
            }
            Self::Mol3d(mol) => {
                mol.rotation_rad = rotation_rad;
                true
            }
            Self::Image(img) => {
                img.rotation_rad = rotation_rad;
                true
            }
            Self::Antibody(ab) => {
                ab.rotation_rad = rotation_rad;
                true
            }
            Self::Shape(shape) => {
                shape.rotation_rad = rotation_rad;
                true
            }
            _ => false,
        }
    }

    pub fn resize_to(&mut self, width_mm: f64, height_mm: f64) -> bool {
        let w = width_mm.max(4.0);
        let h = height_mm.max(4.0);
        match self {
            Self::Protein(p) => {
                p.width_mm = w;
                p.height_mm = h;
                true
            }
            Self::Icon(icon) => {
                icon.width_mm = w;
                icon.height_mm = h;
                true
            }
            Self::Mol3d(mol) => {
                mol.width_mm = w;
                mol.height_mm = h;
                true
            }
            Self::Plot(plot) => {
                plot.style.width_mm = w.max(36.0);
                plot.style.height_mm = h.max(28.0);
                true
            }
            Self::Image(img) => {
                img.width_mm = w.max(10.0);
                img.height_mm = h.max(10.0);
                true
            }
            Self::Shape(shape) => {
                shape.bounds.width = w;
                shape.bounds.height = h;
                true
            }
            Self::Antibody(ab) => {
                ab.scale = (w.max(h) / 22.0).clamp(0.3, 4.0);
                true
            }
            Self::Table(tbl) => {
                let cur_w: f64 = tbl.col_widths_mm.iter().sum::<f64>().max(1.0);
                let cur_h: f64 = tbl.row_heights_mm.iter().sum::<f64>().max(1.0);
                let sx = w / cur_w;
                let sy = h / cur_h;
                for col in &mut tbl.col_widths_mm {
                    *col *= sx;
                }
                for row in &mut tbl.row_heights_mm {
                    *row *= sy;
                }
                true
            }
            Self::RichText(txt) => {
                let cur_h = txt.bounding_box().height.max(1.0);
                let factor = (h / cur_h).clamp(0.4, 3.0);
                txt.font_size_pt = (txt.font_size_pt * factor).clamp(4.0, 96.0);
                true
            }
            _ => false,
        }
    }

    pub fn clone_with_id(&self, new_id: String, dx: f64, dy: f64) -> Self {
        let mut cloned = self.clone();
        match &mut cloned {
            Self::Membrane(n) => n.id = new_id,
            Self::ParametricBrush(n) => n.id = new_id,
            Self::Protein(n) => {
                n.id = new_id;
                n.snapped_membrane_id = None;
                n.snapped_arc_length = None;
            }
            Self::Icon(n) => n.id = new_id,
            Self::Mol3d(n) => n.id = new_id,
            Self::Plot(n) => n.id = new_id,
            Self::Image(n) => n.id = new_id,
            Self::VectorPath(n) => n.id = new_id,
            Self::Connector(n) => n.id = new_id,
            Self::Antibody(n) => n.id = new_id,
            Self::RichText(n) => n.id = new_id,
            Self::CurvedText(n) => n.id = new_id,
            Self::Table(n) => n.id = new_id,
            Self::Shape(n) => n.id = new_id,
            Self::ExplodedBrush(n) => n.id = new_id,
        }
        cloned.translate(dx, dy);
        cloned
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeGroup {
    pub id: String,
    pub name: String,
    pub node_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewReply {
    pub author: String,
    pub body: String,
    pub timestamp_iso: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReviewComment {
    pub id: String,
    pub artboard_id: String,
    pub node_id: Option<String>,
    pub position: PointMm,
    pub author: String,
    pub body: String,
    pub timestamp_iso: String,
    pub resolved: bool,
    #[serde(default)]
    pub replies: Vec<ReviewReply>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BiofigDocument {
    pub schema_version: String,
    pub document_mode: DocumentMode,
    pub meta: DocumentMeta,
    pub artboards: Vec<Artboard>,
    #[serde(default)]
    pub slide_master: Option<SlideMasterConfig>,
    pub assets: BTreeMap<String, Arc<EmbeddedAsset>>,
    #[serde(default)]
    pub datasets: BTreeMap<String, Arc<DatasetTable>>,
    #[serde(default)]
    pub groups: Vec<NodeGroup>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub review_comments: Vec<ReviewComment>,
    pub nodes: Vec<SceneNode>,
}

impl BiofigDocument {
    pub fn new(title: impl Into<String>, preset: JournalPreset) -> Self {
        let spec = preset.spec();
        Self {
            schema_version: SCHEMA_VERSION.to_string(),
            document_mode: DocumentMode::Illustration,
            meta: DocumentMeta {
                title: title.into(),
                journal_preset: preset,
                license_policy: LicensePolicy::CcBySafe,
                brand_kit_ref: None,
                palette_slug: spec.palette_slug.to_string(),
            },
            artboards: vec![Artboard {
                id: "board_1".to_string(),
                name: "Main Pathway".to_string(),
                width_mm: spec.width_mm,
                height_mm: spec.default_height_mm,
                background_color: "#FFFFFF".to_string(),
                node_ids: Vec::new(),
                speaker_notes: None,
                poster_layout: None,
            }],
            slide_master: None,
            assets: BTreeMap::new(),
            datasets: BTreeMap::new(),
            groups: Vec::new(),
            review_comments: Vec::new(),
            nodes: Vec::new(),
        }
    }

    pub fn group_for_node(&self, node_id: &str) -> Option<&NodeGroup> {
        self.groups
            .iter()
            .find(|g| g.node_ids.iter().any(|id| id == node_id))
    }

    pub fn expand_selection_with_groups(&self, node_ids: &[String]) -> Vec<String> {
        let mut expanded = Vec::new();
        for id in node_ids {
            if let Some(group) = self.group_for_node(id) {
                for member in &group.node_ids {
                    if !expanded.contains(member) {
                        expanded.push(member.clone());
                    }
                }
            } else if !expanded.contains(id) {
                expanded.push(id.clone());
            }
        }
        expanded
    }

    pub fn add_node(&mut self, artboard_id: &str, node: SceneNode) {
        let node_id = node.id().to_string();
        self.nodes.push(node);
        if let Some(board) = self.artboards.iter_mut().find(|b| b.id == artboard_id) {
            if !board.node_ids.contains(&node_id) {
                board.node_ids.push(node_id);
            }
        } else if let Some(board) = self.artboards.first_mut() {
            board.node_ids.push(node_id);
        }
    }

    pub fn find_node(&self, node_id: &str) -> Option<&SceneNode> {
        self.nodes.iter().find(|n| n.id() == node_id)
    }

    pub fn find_node_mut(&mut self, node_id: &str) -> Option<&mut SceneNode> {
        self.nodes.iter_mut().find(|n| n.id() == node_id)
    }

    pub fn remove_node(&mut self, node_id: &str) -> Option<SceneNode> {
        let pos = self.nodes.iter().position(|n| n.id() == node_id)?;
        let removed = self.nodes.remove(pos);
        for board in &mut self.artboards {
            board.node_ids.retain(|id| id != node_id);
        }
        for group in &mut self.groups {
            group.node_ids.retain(|id| id != node_id);
        }
        self.groups.retain(|g| g.node_ids.len() >= 2);
        Some(removed)
    }

    pub fn register_asset(&mut self, asset: EmbeddedAsset) {
        self.assets.insert(asset.id.clone(), Arc::new(asset));
    }

    pub fn upsert_dataset(&mut self, dataset: DatasetTable) {
        let dataset_id = dataset.id.clone();
        self.datasets.insert(dataset_id.clone(), Arc::new(dataset));
        if let Some(ds) = self.datasets.get(&dataset_id) {
            for node in &mut self.nodes {
                if let SceneNode::Plot(plot) = node
                    && plot.dataset_ref == dataset_id
                {
                    plot.rebuild_from_dataset(ds);
                }
            }
        }
    }

    pub fn to_canonical_json(&self) -> Result<String, serde_json::Error> {
        let value = serde_json::to_value(self)?;
        let canonical = canonicalize_json_value(value);
        serde_json::to_string_pretty(&canonical)
    }

    pub fn from_json(input: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(input)
    }

    pub fn primary_artboard(&self) -> Option<&Artboard> {
        self.artboards.first()
    }
}

fn canonicalize_json_value(value: Value) -> Value {
    match value {
        Value::Number(num) => {
            if let Some(float_val) = num.as_f64() {
                if num.is_i64() || num.is_u64() {
                    return Value::Number(num);
                }
                let rounded = (float_val * 1000.0).round() / 1000.0;
                let normalized = if rounded == -0.0 { 0.0 } else { rounded };
                Number::from_f64(normalized)
                    .map(Value::Number)
                    .unwrap_or(Value::Null)
            } else {
                Value::Number(num)
            }
        }
        Value::Array(items) => Value::Array(items.into_iter().map(canonicalize_json_value).collect()),
        Value::Object(map) => {
            let mut sorted: BTreeMap<String, Value> = BTreeMap::new();
            for (k, v) in map {
                sorted.insert(k, canonicalize_json_value(v));
            }
            let mut out = Map::new();
            for (k, v) in sorted {
                out.insert(k, v);
            }
            Value::Object(out)
        }
        other => other,
    }
}

fn path_bounds(segments: &[crate::curve::CubicSegment], padding: f64) -> Option<RectMm> {
    if segments.is_empty() {
        return None;
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for seg in segments {
        for pt in [seg.p0, seg.p1, seg.p2, seg.p3] {
            min_x = min_x.min(pt.x);
            min_y = min_y.min(pt.y);
            max_x = max_x.max(pt.x);
            max_y = max_y.max(pt.y);
        }
    }
    Some(RectMm::new(
        min_x - padding,
        min_y - padding,
        (max_x - min_x) + padding * 2.0,
        (max_y - min_y) + padding * 2.0,
    ))
}

fn translate_segments(segments: &mut [crate::curve::CubicSegment], dx: f64, dy: f64) {
    for seg in segments {
        for pt in [&mut seg.p0, &mut seg.p1, &mut seg.p2, &mut seg.p3] {
            *pt = PointMm::new(pt.x + dx, pt.y + dy);
        }
    }
}
