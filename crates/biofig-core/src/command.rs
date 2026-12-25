use biofig_stats::DatasetTable;
use serde::{Deserialize, Serialize};

use crate::antibody::AntibodyNode;
use crate::bilayer::{BilayerStyle, ExplodedLipid, Leaflet, MembraneNode, ProteinKind, TransmembraneProtein, generate_bilayer};
use crate::brushes::{BrushKind, ParametricBrushNode, ParametricBrushStyle};
use crate::connector::{ArrowheadKind, AnchorPort, ConnectorEndpoint, ConnectorNode, ConnectorStyle, PtmBadge, RoutingMode};
use crate::curve::{ArcLengthIndex, BezierPath, CubicSegment};
use crate::plot::PlotNode;
use crate::poster::{PosterOrientation, reflow_poster_artboard};
use crate::schema::{Artboard, AssetOrigin, BasicShapeKind, BiofigDocument, DocumentMeta, ExplodedBrushNode, SceneNode, ShapeNode};
use crate::subicon::{EraserStroke, SubIconOverride};
use crate::text_table::{CurvedTextNode, RichTextNode, TableCell, TableNode, TextAlign, TextSpan};
use crate::units::{JournalPreset, PointMm, RectMm};

const DEFAULT_MAX_HISTORY: usize = 64;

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
                if let Some(asset) = self.document.assets.get_mut(&asset_id) {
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
        }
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
