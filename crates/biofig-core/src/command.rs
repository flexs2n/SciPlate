use std::sync::Arc;

use biofig_stats::DatasetTable;
use serde::{Deserialize, Serialize};

use crate::antibody::AntibodyNode;
use crate::bilayer::{BilayerStyle, ExplodedLipid, Leaflet, MembraneNode, ProteinKind, TransmembraneProtein, generate_bilayer};
use crate::brushes::{BrushKind, ParametricBrushNode, ParametricBrushStyle};
use crate::connector::{ArrowheadKind, AnchorPort, ConnectorEndpoint, ConnectorNode, ConnectorStyle, PtmBadge, RoutingMode};
use crate::curve::{ArcLengthIndex, BezierPath, CubicSegment};
use crate::plot::PlotNode;
use crate::poster::{PosterOrientation, reflow_poster_artboard};
use crate::schema::{
    Artboard, AssetOrigin, BasicShapeKind, BiofigDocument, DocumentMeta, ExplodedBrushNode,
    NodeGroup, SceneNode, ShapeNode,
};
use crate::subicon::{EraserStroke, SubIconOverride};
use crate::text_table::{CurvedTextNode, RichTextNode, TableCell, TableNode, TextAlign, TextSpan};
use crate::units::{JournalPreset, PointMm, RectMm};

const DEFAULT_MAX_HISTORY: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeAlignment {
    Left,
    CenterX,
    Right,
    Top,
    CenterY,
    Bottom,
    DistributeHorizontal,
    DistributeVertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZOrderDirection {
    BringToFront,
    SendToBack,
    BringForward,
    SendBackward,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum EditorCommand {
    AddNode {
        artboard_id: String,
        node: SceneNode,
    },
    RemoveNodes {
        node_ids: Vec<String>,
    },
    TranslateNodes {
        node_ids: Vec<String>,
        dx_mm: f64,
        dy_mm: f64,
    },
    ReplaceNode {
        node: SceneNode,
    },
    UpdateMeta {
        meta: DocumentMeta,
    },
    ResizeArtboard {
        artboard_id: String,
        width_mm: f64,
        height_mm: f64,
        preset: JournalPreset,
    },
    ReplaceIconInPlace {
        node_ids: Vec<String>,
        new_asset_ref: String,
    },
    AddEraserStroke {
        node_id: String,
        stroke: EraserStroke,
    },
    SetSubIconRoleOverride {
        node_id: String,
        role: String,
        override_spec: SubIconOverride,
    },
    SetSubIconGroupOverride {
        node_id: String,
        group_id: String,
        override_spec: SubIconOverride,
    },
    ScissorsCutMembrane {
        membrane_id: String,
        point: PointMm,
    },
    ExplodeMembrane {
        membrane_id: String,
    },
    TagAssetLicense {
        asset_id: String,
        spdx: Option<String>,
        author: String,
        origin: AssetOrigin,
    },
    AddArtboard {
        name: String,
        width_mm: f64,
        height_mm: f64,
    },
    RemoveArtboard {
        artboard_id: String,
    },
    UpdateSpeakerNotes {
        artboard_id: String,
        notes: String,
    },
    ReflowPoster {
        artboard_id: String,
        orientation: PosterOrientation,
    },
    UpsertDataset {
        dataset: DatasetTable,
    },
    UpsertPlot {
        artboard_id: String,
        plot: PlotNode,
    },
    TransformNode {
        node_id: String,
        width_mm: Option<f64>,
        height_mm: Option<f64>,
        rotation_rad: Option<f64>,
    },
    DuplicateNodes {
        artboard_id: String,
        node_ids: Vec<String>,
        offset_x_mm: f64,
        offset_y_mm: f64,
    },
    AlignNodes {
        node_ids: Vec<String>,
        alignment: NodeAlignment,
    },
    ReorderNodeZ {
        artboard_id: String,
        node_id: String,
        direction: ZOrderDirection,
    },
    GroupNodes {
        name: Option<String>,
        node_ids: Vec<String>,
    },
    UngroupNodes {
        group_id: String,
    },
    AutoLabelPanels {
        artboard_id: String,
        node_ids: Vec<String>,
        font_size_pt: f64,
        uppercase: bool,
    },
    ArrangePanelGrid {
        artboard_id: String,
        node_ids: Vec<String>,
        columns: usize,
        gutter_mm: f64,
        margin_mm: f64,
    },
    UnifyFigureTypography {
        artboard_id: String,
        font_family: String,
        font_size_pt: f64,
        stroke_width_mm: f64,
    },
    AddClosedVesicle {
        artboard_id: String,
        id: String,
        center: PointMm,
        rx_mm: f64,
        ry_mm: f64,
        style: Option<BilayerStyle>,
    },
    JournalAutoFix {
        artboard_id: String,
    },
    AddReviewComment {
        artboard_id: String,
        node_id: Option<String>,
        position: PointMm,
        author: String,
        body: String,
        timestamp_iso: String,
    },
    ReplyReviewComment {
        comment_id: String,
        author: String,
        body: String,
        timestamp_iso: String,
    },
    SetReviewCommentResolved {
        comment_id: String,
        resolved: bool,
    },
    RemoveReviewComment {
        comment_id: String,
    },
}

#[derive(Debug, Clone)]
pub struct EditorSession {
    pub document: BiofigDocument,
    undo_stack: Vec<BiofigDocument>,
    redo_stack: Vec<BiofigDocument>,
    max_history: usize,
    next_id_seq: usize,
}

impl EditorSession {
    pub fn new(document: BiofigDocument) -> Self {
        Self {
            document,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history: DEFAULT_MAX_HISTORY,
            next_id_seq: 100,
        }
    }

    pub fn showcase() -> Self {
        Self::new(default_v1_showcase_document())
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_top(&self) -> Option<&BiofigDocument> {
        self.undo_stack.last()
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.document, prev);
        self.redo_stack.push(current);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.document, next);
        self.undo_stack.push(current);
        true
    }

    pub fn select_all_same_icon(&self, asset_ref: &str) -> Vec<String> {
        self.document
            .nodes
            .iter()
            .filter_map(|node| match node {
                SceneNode::Icon(icon) if icon.asset_ref == asset_ref => Some(icon.id.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn push_undo_snapshot(&mut self) {
        let snapshot = self.document.clone();
        self.undo_stack.push(snapshot);
        if self.undo_stack.len() > self.max_history {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn execute(&mut self, command: EditorCommand) -> bool {
        let snapshot = self.document.clone();
        let changed = self.apply_command(command);
        if changed {
            self.undo_stack.push(snapshot);
            if self.undo_stack.len() > self.max_history {
                self.undo_stack.remove(0);
            }
            self.redo_stack.clear();
        }
        changed
    }

    fn apply_command(&mut self, command: EditorCommand) -> bool {
        match command {
            EditorCommand::AddNode { artboard_id, node } => {
                self.document.add_node(&artboard_id, node);
                true
            }
            EditorCommand::RemoveNodes { node_ids } => {
                let mut removed_any = false;
                for id in node_ids {
                    if self.document.remove_node(&id).is_some() {
                        removed_any = true;
                    }
                }
                removed_any
            }
            EditorCommand::TranslateNodes {
                node_ids,
                dx_mm,
                dy_mm,
            } => {
                let mut moved = false;
                for id in &node_ids {
                    if let Some(node) = self.document.find_node_mut(id) {
                        node.translate(dx_mm, dy_mm);
                        moved = true;
                    }
                }
                moved
            }
            EditorCommand::ReplaceNode { node } => {
                if let Some(slot) = self.document.find_node_mut(node.id()) {
                    *slot = node;
                    true
                } else {
                    false
                }
            }
            EditorCommand::UpdateMeta { meta } => {
                self.document.meta = meta;
                true
            }
            EditorCommand::ResizeArtboard {
                artboard_id,
                width_mm,
                height_mm,
                preset,
            } => {
                self.document.meta.journal_preset = preset;
                self.document.meta.palette_slug = preset.spec().palette_slug.to_string();
                if let Some(board) = self
                    .document
                    .artboards
                    .iter_mut()
                    .find(|b| b.id == artboard_id)
                {
                    board.width_mm = width_mm;
                    board.height_mm = height_mm;
                    true
                } else {
                    false
                }
            }
            EditorCommand::ReplaceIconInPlace {
                node_ids,
                new_asset_ref,
            } => {
                let mut replaced = false;
                for id in &node_ids {
                    if let Some(SceneNode::Icon(icon)) = self.document.find_node_mut(id) {
                        icon.asset_ref = new_asset_ref.clone();
                        icon.group_overrides.clear();
                        icon.role_overrides.clear();
                        replaced = true;
                    }
                }
                replaced
            }
            EditorCommand::AddEraserStroke { node_id, stroke } => {
                match self.document.find_node_mut(&node_id) {
                    Some(SceneNode::Icon(icon)) => {
                        icon.eraser_strokes.push(stroke);
                        true
                    }
                    Some(SceneNode::Shape(shape)) => {
                        shape.eraser_strokes.push(stroke);
                        true
                    }
                    _ => false,
                }
            }
            EditorCommand::SetSubIconRoleOverride {
                node_id,
                role,
                override_spec,
            } => {
                if let Some(SceneNode::Icon(icon)) = self.document.find_node_mut(&node_id) {
                    icon.role_overrides.insert(role, override_spec);
                    true
                } else {
                    false
                }
            }
            EditorCommand::SetSubIconGroupOverride {
                node_id,
                group_id,
                override_spec,
            } => {
                if let Some(SceneNode::Icon(icon)) = self.document.find_node_mut(&node_id) {
                    icon.group_overrides.insert(group_id, override_spec);
                    true
                } else {
                    false
                }
            }
            EditorCommand::ScissorsCutMembrane { membrane_id, point } => {
                self.apply_scissors_cut(&membrane_id, point)
            }
            EditorCommand::ExplodeMembrane { membrane_id } => self.apply_explode(&membrane_id),
            EditorCommand::TagAssetLicense {
                asset_id,
                spdx,
                author,
                origin,
            } => {
                if let Some(asset_arc) = self.document.assets.get_mut(&asset_id) {
                    let asset = Arc::make_mut(asset_arc);
                    asset.spdx = spdx;
                    asset.author = author;
                    asset.origin = origin;
                    true
                } else {
                    false
                }
            }
            EditorCommand::AddArtboard {
                name,
                width_mm,
                height_mm,
            } => {
                let id = self.next_id("slide");
                self.document.artboards.push(Artboard {
                    id,
                    name,
                    width_mm,
                    height_mm,
                    background_color: "#FFFFFF".to_string(),
                    node_ids: Vec::new(),
                    speaker_notes: Some(String::new()),
                    poster_layout: None,
                });
                true
            }
            EditorCommand::RemoveArtboard { artboard_id } => {
                if self.document.artboards.len() <= 1 {
                    return false;
                }
                let Some(idx) = self
                    .document
                    .artboards
                    .iter()
                    .position(|b| b.id == artboard_id)
                else {
                    return false;
                };
                let removed = self.document.artboards.remove(idx);
                for node_id in removed.node_ids {
                    self.document.nodes.retain(|n| n.id() != node_id);
                }
                true
            }
            EditorCommand::UpdateSpeakerNotes { artboard_id, notes } => {
                if let Some(board) = self
                    .document
                    .artboards
                    .iter_mut()
                    .find(|b| b.id == artboard_id)
                {
                    board.speaker_notes = Some(notes);
                    true
                } else {
                    false
                }
            }
            EditorCommand::ReflowPoster {
                artboard_id,
                orientation,
            } => reflow_poster_artboard(&mut self.document, &artboard_id, orientation),
            EditorCommand::UpsertDataset { dataset } => {
                self.document.upsert_dataset(dataset);
                true
            }
            EditorCommand::UpsertPlot { artboard_id, plot } => {
                if let Some(slot) = self.document.find_node_mut(&plot.id) {
                    *slot = SceneNode::Plot(plot);
                } else {
                    self.document.add_node(&artboard_id, SceneNode::Plot(plot));
                }
                true
            }
            EditorCommand::TransformNode {
                node_id,
                width_mm,
                height_mm,
                rotation_rad,
            } => self.apply_transform_node(&node_id, width_mm, height_mm, rotation_rad),
            EditorCommand::DuplicateNodes {
                artboard_id,
                node_ids,
                offset_x_mm,
                offset_y_mm,
            } => {
                let originals: Vec<SceneNode> = node_ids
                    .iter()
                    .filter_map(|id| self.document.find_node(id).cloned())
                    .collect();
                if originals.is_empty() {
                    return false;
                }
                for orig in originals {
                    let new_id = self.next_id("copy");
                    let dup = orig.clone_with_id(new_id, offset_x_mm, offset_y_mm);
                    self.document.add_node(&artboard_id, dup);
                }
                true
            }
            EditorCommand::AlignNodes {
                node_ids,
                alignment,
            } => self.apply_align_nodes(&node_ids, alignment),
            EditorCommand::ReorderNodeZ {
                artboard_id,
                node_id,
                direction,
            } => self.apply_reorder_z(&artboard_id, &node_id, direction),
            EditorCommand::GroupNodes { name, node_ids } => {
                let mut unique = Vec::new();
                for id in node_ids {
                    if self.document.find_node(&id).is_some() && !unique.contains(&id) {
                        unique.push(id);
                    }
                }
                if unique.len() < 2 {
                    return false;
                }
                for group in &mut self.document.groups {
                    group.node_ids.retain(|id| !unique.contains(id));
                }
                self.document.groups.retain(|g| g.node_ids.len() >= 2);
                let id = self.next_id("group");
                let group_name = name.unwrap_or_else(|| format!("Group {}", self.document.groups.len() + 1));
                self.document.groups.push(NodeGroup {
                    id,
                    name: group_name,
                    node_ids: unique,
                });
                true
            }
            EditorCommand::UngroupNodes { group_id } => {
                let before = self.document.groups.len();
                self.document.groups.retain(|g| g.id != group_id);
                self.document.groups.len() != before
            }
            EditorCommand::AutoLabelPanels {
                artboard_id,
                node_ids,
                font_size_pt,
                uppercase,
            } => self.apply_auto_label_panels(&artboard_id, &node_ids, font_size_pt, uppercase),
            EditorCommand::ArrangePanelGrid {
                artboard_id,
                node_ids,
                columns,
                gutter_mm,
                margin_mm,
            } => self.apply_arrange_panel_grid(
                &artboard_id,
                &node_ids,
                columns,
                gutter_mm,
                margin_mm,
            ),
            EditorCommand::UnifyFigureTypography {
                artboard_id,
                font_family,
                font_size_pt,
                stroke_width_mm,
            } => self.apply_unify_typography(&artboard_id, &font_family, font_size_pt, stroke_width_mm),
            EditorCommand::AddClosedVesicle {
                artboard_id,
                id,
                center,
                rx_mm,
                ry_mm,
                style,
            } => {
                let path = crate::bilayer::build_closed_vesicle_path(center, rx_mm, ry_mm);
                self.document.add_node(
                    &artboard_id,
                    SceneNode::Membrane(MembraneNode {
                        id,
                        path,
                        style: style.unwrap_or_default(),
                    }),
                );
                true
            }
            EditorCommand::JournalAutoFix { artboard_id } => {
                self.apply_journal_auto_fix(&artboard_id)
            }
            EditorCommand::AddReviewComment {
                artboard_id,
                node_id,
                position,
                author,
                body,
                timestamp_iso,
            } => {
                let trimmed = body.trim();
                if trimmed.is_empty() {
                    return false;
                }
                let id = self.next_id("comment");
                self.document.review_comments.push(crate::schema::ReviewComment {
                    id,
                    artboard_id,
                    node_id,
                    position,
                    author: if author.trim().is_empty() {
                        "Reviewer".to_string()
                    } else {
                        author.trim().to_string()
                    },
                    body: trimmed.to_string(),
                    timestamp_iso,
                    resolved: false,
                    replies: Vec::new(),
                });
                true
            }
            EditorCommand::ReplyReviewComment {
                comment_id,
                author,
                body,
                timestamp_iso,
            } => {
                let trimmed = body.trim();
                if trimmed.is_empty() {
                    return false;
                }
                if let Some(comment) = self
                    .document
                    .review_comments
                    .iter_mut()
                    .find(|c| c.id == comment_id)
                {
                    comment.replies.push(crate::schema::ReviewReply {
                        author: if author.trim().is_empty() {
                            "Author".to_string()
                        } else {
                            author.trim().to_string()
                        },
                        body: trimmed.to_string(),
                        timestamp_iso,
                    });
                    true
                } else {
                    false
                }
            }
            EditorCommand::SetReviewCommentResolved {
                comment_id,
                resolved,
            } => {
                if let Some(comment) = self
                    .document
                    .review_comments
                    .iter_mut()
                    .find(|c| c.id == comment_id)
                {
                    comment.resolved = resolved;
                    true
                } else {
                    false
                }
            }
            EditorCommand::RemoveReviewComment { comment_id } => {
                let before = self.document.review_comments.len();
                self.document.review_comments.retain(|c| c.id != comment_id);
                self.document.review_comments.len() != before
            }
        }
    }

    pub fn apply_transform_node(
        &mut self,
        node_id: &str,
        width_mm: Option<f64>,
        height_mm: Option<f64>,
        rotation_rad: Option<f64>,
    ) -> bool {
        let mut changed = false;
        let mut plot_rebuild_ref: Option<String> = None;

        if let Some(node) = self.document.find_node_mut(node_id) {
            if let (Some(w), Some(h)) = (width_mm, height_mm)
                && node.resize_to(w, h)
            {
                changed = true;
                if let SceneNode::Plot(plot) = node {
                    plot_rebuild_ref = Some(plot.dataset_ref.clone());
                }
            }
            if let Some(rot) = rotation_rad
                && node.set_rotation(rot)
            {
                changed = true;
            }
        }

        if let Some(ds_ref) = plot_rebuild_ref
            && let Some(ds) = self.document.datasets.get(&ds_ref).cloned()
            && let Some(SceneNode::Plot(plot)) = self.document.find_node_mut(node_id)
        {
            plot.rebuild_from_dataset(&ds);
        }
        changed
    }

    fn apply_align_nodes(&mut self, node_ids: &[String], alignment: NodeAlignment) -> bool {
        let boxes: Vec<(String, RectMm)> = node_ids
            .iter()
            .filter_map(|id| {
                self.document
                    .find_node(id)
                    .and_then(|n| n.bounding_box().map(|b| (id.clone(), b)))
            })
            .collect();
        if boxes.len() < 2 {
            return false;
        }

        match alignment {
            NodeAlignment::Left => {
                let min_x = boxes.iter().map(|(_, b)| b.x).fold(f64::INFINITY, f64::min);
                for (id, b) in boxes {
                    if let Some(node) = self.document.find_node_mut(&id) {
                        node.translate(min_x - b.x, 0.0);
                    }
                }
            }
            NodeAlignment::Right => {
                let max_r = boxes
                    .iter()
                    .map(|(_, b)| b.x + b.width)
                    .fold(f64::NEG_INFINITY, f64::max);
                for (id, b) in boxes {
                    if let Some(node) = self.document.find_node_mut(&id) {
                        node.translate(max_r - (b.x + b.width), 0.0);
                    }
                }
            }
            NodeAlignment::CenterX => {
                let min_x = boxes.iter().map(|(_, b)| b.x).fold(f64::INFINITY, f64::min);
                let max_r = boxes
                    .iter()
                    .map(|(_, b)| b.x + b.width)
                    .fold(f64::NEG_INFINITY, f64::max);
                let target_cx = (min_x + max_r) * 0.5;
                for (id, b) in boxes {
                    if let Some(node) = self.document.find_node_mut(&id) {
                        node.translate(target_cx - (b.x + b.width * 0.5), 0.0);
                    }
                }
            }
            NodeAlignment::Top => {
                let min_y = boxes.iter().map(|(_, b)| b.y).fold(f64::INFINITY, f64::min);
                for (id, b) in boxes {
                    if let Some(node) = self.document.find_node_mut(&id) {
                        node.translate(0.0, min_y - b.y);
                    }
                }
            }
            NodeAlignment::Bottom => {
                let max_b = boxes
                    .iter()
                    .map(|(_, b)| b.y + b.height)
                    .fold(f64::NEG_INFINITY, f64::max);
                for (id, b) in boxes {
                    if let Some(node) = self.document.find_node_mut(&id) {
                        node.translate(0.0, max_b - (b.y + b.height));
                    }
                }
            }
            NodeAlignment::CenterY => {
                let min_y = boxes.iter().map(|(_, b)| b.y).fold(f64::INFINITY, f64::min);
                let max_b = boxes
                    .iter()
                    .map(|(_, b)| b.y + b.height)
                    .fold(f64::NEG_INFINITY, f64::max);
                let target_cy = (min_y + max_b) * 0.5;
                for (id, b) in boxes {
                    if let Some(node) = self.document.find_node_mut(&id) {
                        node.translate(0.0, target_cy - (b.y + b.height * 0.5));
                    }
                }
            }
            NodeAlignment::DistributeHorizontal => {
                if boxes.len() < 3 {
                    return false;
                }
                let mut sorted = boxes;
                sorted.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
                let first_cx = sorted[0].1.x + sorted[0].1.width * 0.5;
                let last_cx = sorted[sorted.len() - 1].1.x + sorted[sorted.len() - 1].1.width * 0.5;
                let step = (last_cx - first_cx) / (sorted.len() - 1) as f64;
                for (idx, (id, b)) in sorted.into_iter().enumerate() {
                    let target_cx = first_cx + step * idx as f64;
                    if let Some(node) = self.document.find_node_mut(&id) {
                        node.translate(target_cx - (b.x + b.width * 0.5), 0.0);
                    }
                }
            }
            NodeAlignment::DistributeVertical => {
                if boxes.len() < 3 {
                    return false;
                }
                let mut sorted = boxes;
                sorted.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
                let first_cy = sorted[0].1.y + sorted[0].1.height * 0.5;
                let last_cy = sorted[sorted.len() - 1].1.y + sorted[sorted.len() - 1].1.height * 0.5;
                let step = (last_cy - first_cy) / (sorted.len() - 1) as f64;
                for (idx, (id, b)) in sorted.into_iter().enumerate() {
                    let target_cy = first_cy + step * idx as f64;
                    if let Some(node) = self.document.find_node_mut(&id) {
                        node.translate(0.0, target_cy - (b.y + b.height * 0.5));
                    }
                }
            }
        }
        true
    }

    fn apply_reorder_z(
        &mut self,
        artboard_id: &str,
        node_id: &str,
        direction: ZOrderDirection,
    ) -> bool {
        let Some(board) = self
            .document
            .artboards
            .iter_mut()
            .find(|b| b.id == artboard_id)
        else {
            return false;
        };
        let Some(pos) = board.node_ids.iter().position(|id| id == node_id) else {
            return false;
        };
        let len = board.node_ids.len();
        if len <= 1 {
            return false;
        }
        let item = board.node_ids.remove(pos);
        let new_pos = match direction {
            ZOrderDirection::BringToFront => len - 1,
            ZOrderDirection::SendToBack => 0,
            ZOrderDirection::BringForward => (pos + 1).min(len - 1),
            ZOrderDirection::SendBackward => pos.saturating_sub(1),
        };
        board.node_ids.insert(new_pos, item);

        if let Some(doc_pos) = self.document.nodes.iter().position(|n| n.id() == node_id) {
            let node = self.document.nodes.remove(doc_pos);
            let doc_len = self.document.nodes.len();
            let target = match direction {
                ZOrderDirection::BringToFront => doc_len,
                ZOrderDirection::SendToBack => 0,
                ZOrderDirection::BringForward => (doc_pos + 1).min(doc_len),
                ZOrderDirection::SendBackward => doc_pos.saturating_sub(1),
            };
            self.document.nodes.insert(target, node);
        }
        true
    }

    fn apply_auto_label_panels(
        &mut self,
        artboard_id: &str,
        requested_ids: &[String],
        font_size_pt: f64,
        uppercase: bool,
    ) -> bool {
        let board_ids: Vec<String> = self
            .document
            .artboards
            .iter()
            .find(|b| b.id == artboard_id)
            .map(|b| b.node_ids.clone())
            .unwrap_or_default();

        let existing_labels: Vec<String> = self
            .document
            .nodes
            .iter()
            .filter(|n| n.id().starts_with("panel_label_"))
            .filter(|n| board_ids.is_empty() || board_ids.iter().any(|id| id == n.id()))
            .map(|n| n.id().to_string())
            .collect();
        for id in existing_labels {
            self.document.remove_node(&id);
        }

        let candidate_ids: Vec<String> = if !requested_ids.is_empty() {
            requested_ids.to_vec()
        } else {
            self.document
                .nodes
                .iter()
                .filter(|n| board_ids.is_empty() || board_ids.iter().any(|id| id == n.id()))
                .filter(|n| {
                    matches!(
                        n,
                        SceneNode::Plot(_)
                            | SceneNode::Mol3d(_)
                            | SceneNode::Image(_)
                            | SceneNode::Table(_)
                            | SceneNode::Shape(_)
                            | SceneNode::Membrane(_)
                    )
                })
                .map(|n| n.id().to_string())
                .collect()
        };

        let mut boxes: Vec<(String, RectMm)> = candidate_ids
            .iter()
            .filter_map(|id| {
                self.document
                    .find_node(id)
                    .and_then(|n| n.bounding_box().map(|b| (id.clone(), b)))
            })
            .collect();
        if boxes.is_empty() {
            return false;
        }

        boxes.sort_by(|a, b| {
            let row_a = (a.1.y / 22.0).floor() as i64;
            let row_b = (b.1.y / 22.0).floor() as i64;
            row_a
                .cmp(&row_b)
                .then_with(|| a.1.x.total_cmp(&b.1.x))
        });

        let size = font_size_pt.clamp(6.0, 24.0);
        for (idx, (_, rect)) in boxes.into_iter().take(26).enumerate() {
            let letter = ((if uppercase { b'A' } else { b'a' }) + idx as u8) as char;
            let label_id = format!("panel_label_{}", letter.to_ascii_lowercase());
            let x = (rect.x - 4.2).max(2.0);
            let y = (rect.y - 4.0).max(2.0);
            self.document.add_node(
                artboard_id,
                SceneNode::RichText(RichTextNode {
                    id: label_id,
                    position: PointMm::new(x, y),
                    font_family: "Liberation Sans".to_string(),
                    font_size_pt: size,
                    line_height: 1.1,
                    default_color: "#0F172A".to_string(),
                    align: TextAlign::Left,
                    max_width_mm: None,
                    spans: vec![TextSpan::bold(letter.to_string())],
                }),
            );
        }
        true
    }

    fn apply_arrange_panel_grid(
        &mut self,
        artboard_id: &str,
        requested_ids: &[String],
        columns: usize,
        gutter_mm: f64,
        margin_mm: f64,
    ) -> bool {
        let Some((board_w, board_h, board_ids)) = self
            .document
            .artboards
            .iter()
            .find(|b| b.id == artboard_id)
            .map(|b| (b.width_mm, b.height_mm, b.node_ids.clone()))
        else {
            return false;
        };

        let targets: Vec<String> = if requested_ids.len() >= 2 {
            requested_ids.to_vec()
        } else {
            self.document
                .nodes
                .iter()
                .filter(|n| board_ids.is_empty() || board_ids.iter().any(|id| id == n.id()))
                .filter(|n| {
                    matches!(
                        n,
                        SceneNode::Plot(_)
                            | SceneNode::Mol3d(_)
                            | SceneNode::Image(_)
                            | SceneNode::Table(_)
                            | SceneNode::Shape(_)
                    )
                })
                .map(|n| n.id().to_string())
                .collect()
        };
        if targets.len() < 2 {
            return false;
        }

        let cols = columns.clamp(1, targets.len());
        let rows = targets.len().div_ceil(cols);
        let margin = margin_mm.clamp(4.0, 24.0);
        let gutter = gutter_mm.clamp(2.0, 16.0);
        let avail_w = (board_w - margin * 2.0 - gutter * (cols.saturating_sub(1)) as f64).max(20.0);
        let avail_h = (board_h - margin * 2.0 - gutter * (rows.saturating_sub(1)) as f64).max(20.0);
        let cell_w = avail_w / cols as f64;
        let cell_h = avail_h / rows as f64;

        for (idx, id) in targets.iter().enumerate() {
            let r = idx / cols;
            let c = idx % cols;
            let target_x = margin + c as f64 * (cell_w + gutter);
            let target_y = margin + r as f64 * (cell_h + gutter);
            if let Some(node) = self.document.find_node_mut(id)
                && let Some(rect) = node.bounding_box()
            {
                let cx_target = target_x + cell_w * 0.5;
                let cy_target = target_y + cell_h * 0.5;
                let cur_cx = rect.x + rect.width * 0.5;
                let cur_cy = rect.y + rect.height * 0.5;
                node.translate(cx_target - cur_cx, cy_target - cur_cy);
            }
        }
        true
    }

    fn apply_journal_auto_fix(&mut self, artboard_id: &str) -> bool {
        let board_ids: Vec<String> = self
            .document
            .artboards
            .iter()
            .find(|b| b.id == artboard_id)
            .map(|b| b.node_ids.clone())
            .unwrap_or_default();

        let mut changed = false;
        let min_font = self.document.meta.journal_preset.spec().min_font_pt.max(6.0);
        let report_before = crate::preflight::run_preflight(&self.document);
        let has_cvd_warning = report_before
            .diagnostics
            .iter()
            .any(|d| d.category == crate::preflight::DiagnosticCategory::ColorblindContrast);

        for node in &mut self.document.nodes {
            if !board_ids.is_empty() && !board_ids.iter().any(|id| id == node.id()) {
                continue;
            }
            match node {
                SceneNode::RichText(txt) => {
                    if txt.font_size_pt < min_font {
                        txt.font_size_pt = min_font;
                        changed = true;
                    }
                    if txt.font_family.trim().is_empty() {
                        txt.font_family = "Liberation Sans".to_string();
                        changed = true;
                    }
                }
                SceneNode::CurvedText(ct) => {
                    if ct.font_size_pt < min_font {
                        ct.font_size_pt = min_font;
                        changed = true;
                    }
                }
                SceneNode::Table(tbl) => {
                    if tbl.font_size_pt < min_font {
                        tbl.font_size_pt = min_font;
                        changed = true;
                    }
                }
                SceneNode::Shape(shape) => {
                    if (shape.stroke_width_mm - 0.35).abs() > 0.01 {
                        shape.stroke_width_mm = 0.35;
                        changed = true;
                    }
                }
                SceneNode::Connector(conn) => {
                    if (conn.style.stroke_width_mm - 0.35).abs() > 0.01 {
                        conn.style.stroke_width_mm = 0.35;
                        changed = true;
                    }
                }
                SceneNode::Plot(plot) if plot.style.font_size_pt < min_font => {
                    plot.style.font_size_pt = min_font;
                    if let Some(ds) = self.document.datasets.get(&plot.dataset_ref) {
                        let rendered =
                            biofig_stats::render_plot_svg(ds, plot.kind, &plot.style);
                        plot.cached_svg = Arc::new(rendered.svg);
                    }
                    changed = true;
                }
                _ => {}
            }
        }

        if has_cvd_warning {
            self.document.meta.palette_slug = "okabe_ito".to_string();
            self.document.meta.brand_kit_ref = Some("Okabe-Ito Accessible".to_string());
            let palette = ["#0072B2", "#E69F00", "#009E73", "#56B4E9", "#CC79A7"];
            for (idx, node) in self.document.nodes.iter_mut().enumerate() {
                let color = palette[idx % palette.len()].to_string();
                match node {
                    SceneNode::Shape(s) => s.fill_color = color,
                    SceneNode::Protein(p) => {
                        p.fill_color = color;
                        p.accent_color = palette[(idx + 1) % palette.len()].to_string();
                    }
                    SceneNode::Membrane(m) => {
                        m.style.outer_head_color = "#0072B2".to_string();
                        m.style.inner_head_color = "#56B4E9".to_string();
                    }
                    _ => {}
                }
            }
            changed = true;
        }
        changed
    }

    fn apply_unify_typography(
        &mut self,
        artboard_id: &str,
        font_family: &str,
        font_size_pt: f64,
        stroke_width_mm: f64,
    ) -> bool {
        let board_ids: Vec<String> = self
            .document
            .artboards
            .iter()
            .find(|b| b.id == artboard_id)
            .map(|b| b.node_ids.clone())
            .unwrap_or_default();

        let size = font_size_pt.clamp(5.0, 24.0);
        let stroke = stroke_width_mm.clamp(0.15, 2.0);
        let mut changed = false;

        for node in &mut self.document.nodes {
            if !board_ids.is_empty() && !board_ids.iter().any(|id| id == node.id()) {
                continue;
            }
            match node {
                SceneNode::RichText(txt) => {
                    txt.font_family = font_family.to_string();
                    if !txt.id.starts_with("panel_label_") {
                        txt.font_size_pt = size;
                    }
                    changed = true;
                }
                SceneNode::CurvedText(ct) => {
                    ct.font_family = font_family.to_string();
                    ct.font_size_pt = size;
                    changed = true;
                }
                SceneNode::Table(tbl) => {
                    tbl.font_family = font_family.to_string();
                    tbl.font_size_pt = (size - 1.0).max(5.5);
                    changed = true;
                }
                SceneNode::Shape(shape) => {
                    shape.stroke_width_mm = stroke;
                    changed = true;
                }
                SceneNode::Connector(conn) => {
                    conn.style.stroke_width_mm = stroke;
                    changed = true;
                }
                SceneNode::VectorPath(vp) => {
                    vp.stroke_width_mm = stroke;
                    changed = true;
                }
                SceneNode::Plot(plot) => {
                    plot.style.font_family = font_family.to_string();
                    plot.style.font_size_pt = (size - 0.5).max(5.5);
                    if let Some(ds) = self.document.datasets.get(&plot.dataset_ref) {
                        plot.rebuild_from_dataset(ds);
                    }
                    changed = true;
                }
                _ => {}
            }
        }
        changed
    }

    fn apply_scissors_cut(&mut self, membrane_id: &str, click_point: PointMm) -> bool {
        let membrane = match self.document.find_node(membrane_id) {
            Some(SceneNode::Membrane(m)) => m.clone(),
            _ => return false,
        };
        let index = ArcLengthIndex::build(&membrane.path);
        let Some(proj) = index.project(click_point) else {
            return false;
        };
        let Some((left_path, right_path)) = index.split_at_arc_length(proj.arc_length) else {
            return false;
        };

        let left_id = self.next_id("membrane");
        let right_id = self.next_id("membrane");
        let board_id = self
            .document
            .artboards
            .first()
            .map(|b| b.id.clone())
            .unwrap_or_else(|| "board_1".to_string());

        self.document.remove_node(membrane_id);
        self.document.add_node(
            &board_id,
            SceneNode::Membrane(MembraneNode {
                id: left_id.clone(),
                path: left_path,
                style: membrane.style.clone(),
            }),
        );
        self.document.add_node(
            &board_id,
            SceneNode::Membrane(MembraneNode {
                id: right_id.clone(),
                path: right_path,
                style: membrane.style,
            }),
        );

        let cut_s = proj.arc_length;
        for node in &mut self.document.nodes {
            if let SceneNode::Protein(protein) = node
                && protein.snapped_membrane_id.as_deref() == Some(membrane_id)
                && let Some(s) = protein.snapped_arc_length
            {
                if s <= cut_s {
                    protein.snapped_membrane_id = Some(left_id.clone());
                } else {
                    protein.snapped_membrane_id = Some(right_id.clone());
                    protein.snapped_arc_length = Some(s - cut_s);
                }
            }
        }
        true
    }

    fn apply_explode(&mut self, membrane_id: &str) -> bool {
        let membrane = match self.document.find_node(membrane_id) {
            Some(SceneNode::Membrane(m)) => m.clone(),
            _ => return false,
        };
        let proteins: Vec<TransmembraneProtein> = self
            .document
            .nodes
            .iter()
            .filter_map(|n| match n {
                SceneNode::Protein(p) => Some(p.clone()),
                _ => None,
            })
            .collect();

        let geometry = generate_bilayer(&membrane, &proteins);
        let lipids: Vec<ExplodedLipid> = geometry
            .lipids
            .into_iter()
            .map(|lipid| {
                let head_color = match lipid.leaflet {
                    Leaflet::Outer => membrane.style.outer_head_color.clone(),
                    Leaflet::Inner => membrane.style.inner_head_color.clone(),
                };
                ExplodedLipid {
                    leaflet: lipid.leaflet,
                    head: lipid.head,
                    radius: lipid.radius,
                    tail_left: lipid.tail_left,
                    tail_right: lipid.tail_right,
                    head_color,
                    tail_color: membrane.style.tail_color.clone(),
                    stroke_color: membrane.style.head_stroke_color.clone(),
                }
            })
            .collect();

        let exploded_id = self.next_id("exploded");
        let board_id = self
            .document
            .artboards
            .first()
            .map(|b| b.id.clone())
            .unwrap_or_else(|| "board_1".to_string());

        self.document.remove_node(membrane_id);
        self.document.add_node(
            &board_id,
            SceneNode::ExplodedBrush(ExplodedBrushNode {
                id: exploded_id,
                name: format!("Exploded {}", membrane_id),
                lipids,
            }),
        );

        for node in &mut self.document.nodes {
            if let SceneNode::Protein(protein) = node
                && protein.snapped_membrane_id.as_deref() == Some(membrane_id)
            {
                protein.snapped_membrane_id = None;
                protein.snapped_arc_length = None;
            }
        }
        true
    }

    fn next_id(&mut self, prefix: &str) -> String {
        self.next_id_seq += 1;
        format!("{}_{}", prefix, self.next_id_seq)
    }
}

pub fn default_v1_showcase_document() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "Figure 1: GPCR-Mediated Signaling Cascade",
        JournalPreset::NatureDoubleCol,
    );

    let membrane_path = BezierPath {
        segments: vec![
            CubicSegment::new(
                PointMm::new(12.0, 44.0),
                PointMm::new(45.0, 28.0),
                PointMm::new(72.0, 28.0),
                PointMm::new(96.0, 44.0),
            ),
            CubicSegment::new(
                PointMm::new(96.0, 44.0),
                PointMm::new(120.0, 60.0),
                PointMm::new(146.0, 60.0),
                PointMm::new(172.0, 42.0),
            ),
        ],
        closed: false,
    };

    let membrane_index = ArcLengthIndex::build(&membrane_path);
    let gpcr_sample = membrane_index.sample_at(50.0).unwrap();
    let channel_sample = membrane_index.sample_at(126.0).unwrap();

    doc.add_node(
        "board_1",
        SceneNode::Membrane(MembraneNode {
            id: "membrane_1".to_string(),
            path: membrane_path,
            style: BilayerStyle::default(),
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::Protein(TransmembraneProtein {
            id: "gpcr_1".to_string(),
            label: "GPCR (7-TM)".to_string(),
            kind: ProteinKind::Gpcr,
            width_mm: 12.5,
            height_mm: 15.5,
            clearance_mm: 1.4,
            position: gpcr_sample.position,
            rotation_rad: gpcr_sample.tangent.y.atan2(gpcr_sample.tangent.x),
            snapped_membrane_id: Some("membrane_1".to_string()),
            snapped_arc_length: Some(gpcr_sample.arc_length),
            fill_color: "#E76F51".to_string(),
            accent_color: "#F4A261".to_string(),
            state: crate::bilayer::ProteinState::Inactive,
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::Protein(TransmembraneProtein {
            id: "channel_1".to_string(),
            label: "Ca²⁺ Channel".to_string(),
            kind: ProteinKind::IonChannel,
            width_mm: 10.5,
            height_mm: 14.5,
            clearance_mm: 1.4,
            position: channel_sample.position,
            rotation_rad: channel_sample.tangent.y.atan2(channel_sample.tangent.x),
            snapped_membrane_id: Some("membrane_1".to_string()),
            snapped_arc_length: Some(channel_sample.arc_length),
            fill_color: "#6D597A".to_string(),
            accent_color: "#457B9D".to_string(),
            state: crate::bilayer::ProteinState::ChannelOpen,
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::Antibody(AntibodyNode::default_igg(
            "antibody_1",
            PointMm::new(56.0, 14.0),
        )),
    );

    doc.add_node(
        "board_1",
        SceneNode::Shape(ShapeNode {
            id: "kinase_box".to_string(),
            name: "MAPK Kinase Node".to_string(),
            kind: BasicShapeKind::RoundedBox,
            bounds: RectMm::new(42.0, 74.0, 32.0, 13.0),
            rotation_rad: 0.0,
            fill_color: "#E9C46A".to_string(),
            stroke_color: "#1D3557".to_string(),
            stroke_width_mm: 0.35,
            corner_radius_mm: 3.0,
            opacity: 1.0,
            eraser_strokes: Vec::new(),
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::ParametricBrush(ParametricBrushNode {
            id: "dna_1".to_string(),
            name: "Target Gene Promoter".to_string(),
            kind: BrushKind::DnaDoubleHelix,
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(22.0, 112.0),
                    PointMm::new(50.0, 104.0),
                    PointMm::new(76.0, 120.0),
                    PointMm::new(102.0, 110.0),
                )],
                closed: false,
            },
            style: ParametricBrushStyle::for_kind(BrushKind::DnaDoubleHelix),
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::Connector(ConnectorNode {
            id: "conn_gpcr_kinase".to_string(),
            source: ConnectorEndpoint::Node {
                node_id: "gpcr_1".to_string(),
                port: AnchorPort::Bottom,
            },
            target: ConnectorEndpoint::Node {
                node_id: "kinase_box".to_string(),
                port: AnchorPort::Top,
            },
            routing: RoutingMode::CubicBezier,
            style: ConnectorStyle {
                badge: Some(PtmBadge::Phosphorylation),
                label: Some("Gαq / PLCβ".to_string()),
                ..ConnectorStyle::default()
            },
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::Connector(ConnectorNode {
            id: "conn_kinase_dna".to_string(),
            source: ConnectorEndpoint::Node {
                node_id: "kinase_box".to_string(),
                port: AnchorPort::Bottom,
            },
            target: ConnectorEndpoint::Node {
                node_id: "dna_1".to_string(),
                port: AnchorPort::Top,
            },
            routing: RoutingMode::Orthogonal,
            style: ConnectorStyle {
                dashed: true,
                end_arrow: ArrowheadKind::ActivationArrow,
                label: Some("Nuclear translocation".to_string()),
                ..ConnectorStyle::default()
            },
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::RichText(RichTextNode {
            id: "title_text".to_string(),
            position: PointMm::new(12.0, 6.0),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 10.0,
            line_height: 1.25,
            default_color: "#1D3557".to_string(),
            align: TextAlign::Left,
            max_width_mm: Some(120.0),
            spans: vec![
                TextSpan::bold("A  "),
                TextSpan::plain("Ca"),
                TextSpan::superscript("2+"),
                TextSpan::plain(" / G"),
                TextSpan::subscript("αq"),
                TextSpan::plain(" Receptor-Mediated Signaling"),
            ],
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::RichText(RichTextNode {
            id: "kinase_label".to_string(),
            position: PointMm::new(47.0, 79.0),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 8.0,
            line_height: 1.2,
            default_color: "#1D3557".to_string(),
            align: TextAlign::Left,
            max_width_mm: None,
            spans: vec![TextSpan::bold("ERK1/2 MAPK")],
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::CurvedText(CurvedTextNode {
            id: "curved_label".to_string(),
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(16.0, 26.0),
                    PointMm::new(48.0, 14.0),
                    PointMm::new(76.0, 14.0),
                    PointMm::new(98.0, 26.0),
                )],
                closed: false,
            },
            text: "EXTRACELLULAR MATRIX".to_string(),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 6.5,
            color: "#457B9D".to_string(),
            letter_spacing_mm: 0.4,
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::Table(TableNode {
            id: "kinetics_table".to_string(),
            position: PointMm::new(112.0, 76.0),
            col_widths_mm: vec![24.0, 18.0, 18.0],
            row_heights_mm: vec![7.5, 7.0, 7.0],
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 6.5,
            border_color: "#94A3B8".to_string(),
            text_color: "#0F172A".to_string(),
            header_bg_color: "#E2E8F0".to_string(),
            cells: vec![
                TableCell {
                    row: 0,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "Condition".to_string(),
                    bold: true,
                    background_color: Some("#E2E8F0".to_string()),
                    align: TextAlign::Left,
                },
                TableCell {
                    row: 0,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "EC50 (nM)".to_string(),
                    bold: true,
                    background_color: Some("#E2E8F0".to_string()),
                    align: TextAlign::Right,
                },
                TableCell {
                    row: 0,
                    col: 2,
                    row_span: 1,
                    col_span: 1,
                    text: "Emax (%)".to_string(),
                    bold: true,
                    background_color: Some("#E2E8F0".to_string()),
                    align: TextAlign::Right,
                },
                TableCell {
                    row: 1,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "WT GPCR".to_string(),
                    bold: false,
                    background_color: None,
                    align: TextAlign::Left,
                },
                TableCell {
                    row: 1,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "12.4 ± 1.1".to_string(),
                    bold: false,
                    background_color: None,
                    align: TextAlign::Right,
                },
                TableCell {
                    row: 1,
                    col: 2,
                    row_span: 1,
                    col_span: 1,
                    text: "100".to_string(),
                    bold: false,
                    background_color: None,
                    align: TextAlign::Right,
                },
                TableCell {
                    row: 2,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "+ Antagonist".to_string(),
                    bold: false,
                    background_color: None,
                    align: TextAlign::Left,
                },
                TableCell {
                    row: 2,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "148.2 ± 9.6".to_string(),
                    bold: false,
                    background_color: None,
                    align: TextAlign::Right,
                },
                TableCell {
                    row: 2,
                    col: 2,
                    row_span: 1,
                    col_span: 1,
                    text: "42".to_string(),
                    bold: false,
                    background_color: None,
                    align: TextAlign::Right,
                },
            ],
        }),
    );

    doc
}
