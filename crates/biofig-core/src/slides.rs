use serde::{Deserialize, Serialize};

use crate::antibody::AntibodyNode;
use crate::bilayer::{BilayerStyle, MembraneNode, ProteinKind, TransmembraneProtein};
use crate::brushes::{BrushKind, ParametricBrushNode, ParametricBrushStyle};
use crate::connector::{
    AnchorPort, ConnectorEndpoint, ConnectorNode, ConnectorStyle, PtmBadge, RoutingMode,
};
use crate::curve::{ArcLengthIndex, BezierPath, CubicSegment};
use crate::mol3d::Mol3dNode;
use crate::poster::{PosterGridLayout, PosterOrientation, PosterSection, PosterSizePreset};
use crate::schema::{
    Artboard, BasicShapeKind, BiofigDocument, DocumentMeta, DocumentMode, LicensePolicy,
    SCHEMA_VERSION, SceneNode, ShapeNode,
};
use crate::text_table::{RichTextNode, TableCell, TableNode, TextAlign, TextSpan};
use crate::units::{JournalPreset, PointMm, RectMm};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlideAspectRatio {
    Widescreen16x9,
    Standard4x3,
}

impl SlideAspectRatio {
    pub fn dimensions_mm(self) -> (f64, f64) {
        match self {
            Self::Widescreen16x9 => (338.667, 190.5),
            Self::Standard4x3 => (254.0, 190.5),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlideMasterConfig {
    pub aspect_ratio: SlideAspectRatio,
    pub header_text: String,
    pub footer_text: String,
    pub show_slide_numbers: bool,
    pub accent_color: String,
}

impl Default for SlideMasterConfig {
    fn default() -> Self {
        Self {
            aspect_ratio: SlideAspectRatio::Widescreen16x9,
            header_text: "SciPlate Research Seminar".to_string(),
            footer_text: "Open-Source Local-First Scientific Visuals · CC-BY 4.0".to_string(),
            show_slide_numbers: true,
            accent_color: "#1D3557".to_string(),
        }
    }
}

pub fn build_conference_poster_document(
    preset: PosterSizePreset,
    orientation: PosterOrientation,
) -> BiofigDocument {
    let (width_mm, height_mm) = preset.dimensions_mm(orientation);
    let mut layout = PosterGridLayout::new(preset, orientation);
    layout.sections = vec![
        PosterSection {
            id: "sec_intro".to_string(),
            title: "1. Background & Hypothesis".to_string(),
            order: 0,
            weight: 1.0,
            accent_color: "#1D3557".to_string(),
            node_ids: vec!["poster_intro_text".to_string(), "poster_dna".to_string()],
        },
        PosterSection {
            id: "sec_pathway".to_string(),
            title: "2. GPCR Signaling & 3D Structure".to_string(),
            order: 1,
            weight: 1.0,
            accent_color: "#2A9D8F".to_string(),
            node_ids: vec![
                "poster_membrane".to_string(),
                "poster_gpcr_3d".to_string(),
                "poster_antibody".to_string(),
            ],
        },
        PosterSection {
            id: "sec_results".to_string(),
            title: "3. Quantitative Pharmacology".to_string(),
            order: 2,
            weight: 1.0,
            accent_color: "#E76F51".to_string(),
            node_ids: vec![
                "poster_results_table".to_string(),
                "poster_conclusions".to_string(),
            ],
        },
    ];

    let rects = layout.compute_section_rects(width_mm, height_mm);
    let r0 = rects["sec_intro"];
    let r1 = rects["sec_pathway"];
    let r2 = rects["sec_results"];

    let mut doc = BiofigDocument {
        schema_version: SCHEMA_VERSION.to_string(),
        document_mode: DocumentMode::Poster,
        meta: DocumentMeta {
            title: "Conference Poster: Allosteric GPCR Modulation".to_string(),
            journal_preset: JournalPreset::Custom,
            license_policy: LicensePolicy::CcBySafe,
            brand_kit_ref: None,
            palette_slug: "nature".to_string(),
        },
        artboards: vec![Artboard {
            id: "poster_1".to_string(),
            name: "Conference Poster (A0)".to_string(),
            width_mm,
            height_mm,
            background_color: "#F8FAFC".to_string(),
            node_ids: Vec::new(),
            speaker_notes: None,
            poster_layout: Some(layout),
        }],
        slide_master: None,
        assets: std::collections::BTreeMap::new(),
        datasets: std::collections::BTreeMap::new(),
        groups: Vec::new(),
        review_comments: Vec::new(),
        nodes: Vec::new(),
    };

    doc.add_node(
        "poster_1",
        SceneNode::RichText(RichTextNode {
            id: "poster_banner_title".to_string(),
            position: PointMm::new(56.0, 52.0),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 54.0,
            line_height: 1.2,
            default_color: "#FFFFFF".to_string(),
            align: TextAlign::Left,
            max_width_mm: Some(width_mm - 120.0),
            spans: vec![TextSpan::bold(
                "Allosteric Modulation of GPCR-Mediated Ca²⁺ Signaling",
            )],
        }),
    );

    doc.add_node(
        "poster_1",
        SceneNode::RichText(RichTextNode {
            id: "poster_intro_text".to_string(),
            position: PointMm::new(r0.x + 18.0, r0.y + 44.0),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 24.0,
            line_height: 1.35,
            default_color: "#1E293B".to_string(),
            align: TextAlign::Left,
            max_width_mm: Some(r0.width - 36.0),
            spans: vec![TextSpan::plain(
                "Positive allosteric modulators stabilize the active TM6 conformation and enhance Gαq coupling selectivity.",
            )],
        }),
    );

    doc.add_node(
        "poster_1",
        SceneNode::ParametricBrush(ParametricBrushNode {
            id: "poster_dna".to_string(),
            name: "Promoter dsDNA".to_string(),
            kind: BrushKind::DnaDoubleHelix,
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(r0.x + 28.0, r0.y + r0.height * 0.68),
                    PointMm::new(r0.x + r0.width * 0.35, r0.y + r0.height * 0.60),
                    PointMm::new(r0.x + r0.width * 0.65, r0.y + r0.height * 0.76),
                    PointMm::new(r0.x + r0.width - 28.0, r0.y + r0.height * 0.68),
                )],
                closed: false,
            },
            style: ParametricBrushStyle {
                amplitude_mm: 16.0,
                wavelength_mm: 72.0,
                spacing_mm: 10.0,
                ..ParametricBrushStyle::for_kind(BrushKind::DnaDoubleHelix)
            },
        }),
    );

    doc.add_node(
        "poster_1",
        SceneNode::Membrane(MembraneNode {
            id: "poster_membrane".to_string(),
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(r1.x + 24.0, r1.y + r1.height * 0.45),
                    PointMm::new(r1.x + r1.width * 0.35, r1.y + r1.height * 0.38),
                    PointMm::new(r1.x + r1.width * 0.65, r1.y + r1.height * 0.52),
                    PointMm::new(r1.x + r1.width - 24.0, r1.y + r1.height * 0.45),
                )],
                closed: false,
            },
            style: BilayerStyle {
                head_radius_mm: 4.2,
                head_gap_mm: 1.2,
                bilayer_thickness_mm: 24.0,
                tail_length_mm: 8.5,
                tail_wave_amplitude_mm: 1.2,
                ..BilayerStyle::default()
            },
        }),
    );

    if let Ok(mol) = Mol3dNode::from_inline_structure(
        "poster_gpcr_3d",
        "Active-State GPCR (PDB)",
        "pdb",
        biofig_mol3d::sample_gpcr_helix_bundle_pdb(),
        PointMm::new(r1.x + r1.width * 0.5, r1.y + r1.height * 0.78),
        130.0,
    ) {
        doc.add_node("poster_1", SceneNode::Mol3d(mol));
    }

    let mut ab = AntibodyNode::default_igg(
        "poster_antibody",
        PointMm::new(r1.x + r1.width * 0.5, r1.y + r1.height * 0.2),
    );
    ab.scale = 3.2;
    doc.add_node("poster_1", SceneNode::Antibody(ab));

    doc.add_node(
        "poster_1",
        SceneNode::Table(TableNode {
            id: "poster_results_table".to_string(),
            position: PointMm::new(r2.x + 20.0, r2.y + 52.0),
            col_widths_mm: vec![r2.width * 0.42, r2.width * 0.24, r2.width * 0.22],
            row_heights_mm: vec![34.0, 30.0, 30.0],
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 22.0,
            border_color: "#94A3B8".to_string(),
            text_color: "#0F172A".to_string(),
            header_bg_color: "#E2E8F0".to_string(),
            cells: vec![
                TableCell {
                    row: 0,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "Compound".to_string(),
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
                    text: "Emax".to_string(),
                    bold: true,
                    background_color: Some("#E2E8F0".to_string()),
                    align: TextAlign::Right,
                },
                TableCell {
                    row: 1,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "Agonist Alone".to_string(),
                    bold: false,
                    background_color: None,
                    align: TextAlign::Left,
                },
                TableCell {
                    row: 1,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "18.4".to_string(),
                    bold: false,
                    background_color: None,
                    align: TextAlign::Right,
                },
                TableCell {
                    row: 1,
                    col: 2,
                    row_span: 1,
                    col_span: 1,
                    text: "100%".to_string(),
                    bold: false,
                    background_color: None,
                    align: TextAlign::Right,
                },
                TableCell {
                    row: 2,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "+ PAM-42".to_string(),
                    bold: true,
                    background_color: Some("#ECFDF5".to_string()),
                    align: TextAlign::Left,
                },
                TableCell {
                    row: 2,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "2.7".to_string(),
                    bold: true,
                    background_color: Some("#ECFDF5".to_string()),
                    align: TextAlign::Right,
                },
                TableCell {
                    row: 2,
                    col: 2,
                    row_span: 1,
                    col_span: 1,
                    text: "138%".to_string(),
                    bold: true,
                    background_color: Some("#ECFDF5".to_string()),
                    align: TextAlign::Right,
                },
            ],
        }),
    );

    doc.add_node(
        "poster_1",
        SceneNode::RichText(RichTextNode {
            id: "poster_conclusions".to_string(),
            position: PointMm::new(r2.x + 20.0, r2.y + 220.0),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 24.0,
            line_height: 1.35,
            default_color: "#1E293B".to_string(),
            align: TextAlign::Left,
            max_width_mm: Some(r2.width - 40.0),
            spans: vec![TextSpan::plain(
                "PAM-42 yields a 6.8-fold potency shift with preserved vector reproducibility directly from Git-tracked .biofig files.",
            )],
        }),
    );

    doc
}

pub fn build_slide_deck_document(aspect: SlideAspectRatio) -> BiofigDocument {
    let (width_mm, height_mm) = aspect.dimensions_mm();
    let master = SlideMasterConfig {
        aspect_ratio: aspect,
        ..SlideMasterConfig::default()
    };

    let mut doc = BiofigDocument {
        schema_version: SCHEMA_VERSION.to_string(),
        document_mode: DocumentMode::Slides,
        meta: DocumentMeta {
            title: "GPCR Signaling Seminar Deck".to_string(),
            journal_preset: JournalPreset::Custom,
            license_policy: LicensePolicy::CcBySafe,
            brand_kit_ref: None,
            palette_slug: "nature".to_string(),
        },
        artboards: vec![
            Artboard {
                id: "slide_1".to_string(),
                name: "1. Title & Overview".to_string(),
                width_mm,
                height_mm,
                background_color: "#FFFFFF".to_string(),
                node_ids: Vec::new(),
                speaker_notes: Some(
                    "Introduce the GPCR allosteric modulation project and outline the experimental timeline."
                        .to_string(),
                ),
                poster_layout: None,
            },
            Artboard {
                id: "slide_2".to_string(),
                name: "2. Membrane Mechanism".to_string(),
                width_mm,
                height_mm,
                background_color: "#FFFFFF".to_string(),
                node_ids: Vec::new(),
                speaker_notes: Some(
                    "Walk through receptor activation, phospholipid bilayer context, and downstream ERK phosphorylation."
                        .to_string(),
                ),
                poster_layout: None,
            },
            Artboard {
                id: "slide_3".to_string(),
                name: "3. Structure & Pharmacology".to_string(),
                width_mm,
                height_mm,
                background_color: "#FFFFFF".to_string(),
                node_ids: Vec::new(),
                speaker_notes: Some(
                    "Highlight the 3D transmembrane helix bundle alongside EC50 and Emax measurements."
                        .to_string(),
                ),
                poster_layout: None,
            },
        ],
        slide_master: Some(master),
        assets: std::collections::BTreeMap::new(),
        datasets: std::collections::BTreeMap::new(),
        groups: Vec::new(),
        review_comments: Vec::new(),
        nodes: Vec::new(),
    };

    doc.add_node(
        "slide_1",
        SceneNode::Shape(ShapeNode {
            id: "s1_accent_bar".to_string(),
            name: "Title Accent Bar".to_string(),
            kind: BasicShapeKind::RoundedBox,
            bounds: RectMm::new(22.0, 44.0, 14.0, 86.0),
            rotation_rad: 0.0,
            fill_color: "#2A9D8F".to_string(),
            stroke_color: "#1D3557".to_string(),
            stroke_width_mm: 0.35,
            corner_radius_mm: 3.0,
            opacity: 1.0,
            eraser_strokes: Vec::new(),
        }),
    );

    doc.add_node(
        "slide_1",
        SceneNode::RichText(RichTextNode {
            id: "s1_title".to_string(),
            position: PointMm::new(46.0, 54.0),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 28.0,
            line_height: 1.2,
            default_color: "#1D3557".to_string(),
            align: TextAlign::Left,
            max_width_mm: Some(240.0),
            spans: vec![
                TextSpan::bold("Allosteric GPCR Modulation"),
                TextSpan::plain(" & Ca"),
                TextSpan::superscript("2+"),
                TextSpan::plain(" Dynamics"),
            ],
        }),
    );

    doc.add_node(
        "slide_1",
        SceneNode::RichText(RichTextNode {
            id: "s1_subtitle".to_string(),
            position: PointMm::new(46.0, 96.0),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 15.0,
            line_height: 1.35,
            default_color: "#475569".to_string(),
            align: TextAlign::Left,
            max_width_mm: Some(240.0),
            spans: vec![TextSpan::plain(
                "Vector-native slides exported directly to editable OOXML PowerPoint (.pptx)",
            )],
        }),
    );

    let s2_mem = BezierPath {
        segments: vec![CubicSegment::new(
            PointMm::new(26.0, 74.0),
            PointMm::new(100.0, 56.0),
            PointMm::new(200.0, 92.0),
            PointMm::new(304.0, 72.0),
        )],
        closed: false,
    };
    let s2_idx = ArcLengthIndex::build(&s2_mem);
    let s2_sample = s2_idx.sample_at(s2_idx.total_length() * 0.35).unwrap();

    doc.add_node(
        "slide_2",
        SceneNode::RichText(RichTextNode {
            id: "s2_heading".to_string(),
            position: PointMm::new(24.0, 18.0),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 20.0,
            line_height: 1.2,
            default_color: "#1D3557".to_string(),
            align: TextAlign::Left,
            max_width_mm: Some(260.0),
            spans: vec![TextSpan::bold("Receptor-Mediated Membrane Activation")],
        }),
    );

    doc.add_node(
        "slide_2",
        SceneNode::Membrane(MembraneNode {
            id: "s2_membrane".to_string(),
            path: s2_mem,
            style: BilayerStyle::default(),
        }),
    );

    doc.add_node(
        "slide_2",
        SceneNode::Protein(TransmembraneProtein {
            id: "s2_gpcr".to_string(),
            label: "GPCR (7-TM)".to_string(),
            kind: ProteinKind::Gpcr,
            width_mm: 18.0,
            height_mm: 24.0,
            clearance_mm: 2.0,
            position: s2_sample.position,
            rotation_rad: s2_sample.tangent.y.atan2(s2_sample.tangent.x),
            snapped_membrane_id: Some("s2_membrane".to_string()),
            snapped_arc_length: Some(s2_sample.arc_length),
            fill_color: "#E76F51".to_string(),
            accent_color: "#F4A261".to_string(),
            state: crate::bilayer::ProteinState::Inactive,
        }),
    );

    doc.add_node(
        "slide_2",
        SceneNode::Shape(ShapeNode {
            id: "s2_erk_box".to_string(),
            name: "ERK1/2 Kinase".to_string(),
            kind: BasicShapeKind::RoundedBox,
            bounds: RectMm::new(104.0, 126.0, 56.0, 22.0),
            rotation_rad: 0.0,
            fill_color: "#E9C46A".to_string(),
            stroke_color: "#1D3557".to_string(),
            stroke_width_mm: 0.4,
            corner_radius_mm: 4.0,
            opacity: 1.0,
            eraser_strokes: Vec::new(),
        }),
    );

    doc.add_node(
        "slide_2",
        SceneNode::Connector(ConnectorNode {
            id: "s2_conn".to_string(),
            source: ConnectorEndpoint::Node {
                node_id: "s2_gpcr".to_string(),
                port: AnchorPort::Bottom,
            },
            target: ConnectorEndpoint::Node {
                node_id: "s2_erk_box".to_string(),
                port: AnchorPort::Top,
            },
            routing: RoutingMode::CubicBezier,
            style: ConnectorStyle {
                badge: Some(PtmBadge::Phosphorylation),
                label: Some("Gαq activation".to_string()),
                ..ConnectorStyle::default()
            },
        }),
    );

    doc.add_node(
        "slide_2",
        SceneNode::RichText(RichTextNode {
            id: "s2_erk_text".to_string(),
            position: PointMm::new(112.0, 133.0),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 12.0,
            line_height: 1.2,
            default_color: "#1D3557".to_string(),
            align: TextAlign::Left,
            max_width_mm: None,
            spans: vec![TextSpan::bold("p-ERK1/2")],
        }),
    );

    doc.add_node(
        "slide_3",
        SceneNode::RichText(RichTextNode {
            id: "s3_heading".to_string(),
            position: PointMm::new(24.0, 18.0),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 20.0,
            line_height: 1.2,
            default_color: "#1D3557".to_string(),
            align: TextAlign::Left,
            max_width_mm: Some(260.0),
            spans: vec![TextSpan::bold("3D Helix Architecture & Dose-Response Metrics")],
        }),
    );

    if let Ok(mol) = Mol3dNode::from_inline_structure(
        "s3_mol3d",
        "GPCR 4-Helix Bundle",
        "pdb",
        biofig_mol3d::sample_gpcr_helix_bundle_pdb(),
        PointMm::new(82.0, 102.0),
        76.0,
    ) {
        doc.add_node("slide_3", SceneNode::Mol3d(mol));
    }

    doc.add_node(
        "slide_3",
        SceneNode::Table(TableNode {
            id: "s3_table".to_string(),
            position: PointMm::new(152.0, 62.0),
            col_widths_mm: vec![64.0, 48.0, 44.0],
            row_heights_mm: vec![16.0, 14.0, 14.0],
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 11.0,
            border_color: "#94A3B8".to_string(),
            text_color: "#0F172A".to_string(),
            header_bg_color: "#E2E8F0".to_string(),
            cells: vec![
                TableCell {
                    row: 0,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "Treatment".to_string(),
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
                    text: "p-value".to_string(),
                    bold: true,
                    background_color: Some("#E2E8F0".to_string()),
                    align: TextAlign::Right,
                },
                TableCell {
                    row: 1,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "Vehicle Control".to_string(),
                    bold: false,
                    background_color: None,
                    align: TextAlign::Left,
                },
                TableCell {
                    row: 1,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "18.4 ± 1.6".to_string(),
                    bold: false,
                    background_color: None,
                    align: TextAlign::Right,
                },
                TableCell {
                    row: 1,
                    col: 2,
                    row_span: 1,
                    col_span: 1,
                    text: "—".to_string(),
                    bold: false,
                    background_color: None,
                    align: TextAlign::Right,
                },
                TableCell {
                    row: 2,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "+ PAM-42 (1 μM)".to_string(),
                    bold: true,
                    background_color: Some("#ECFDF5".to_string()),
                    align: TextAlign::Left,
                },
                TableCell {
                    row: 2,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "2.7 ± 0.3".to_string(),
                    bold: true,
                    background_color: Some("#ECFDF5".to_string()),
                    align: TextAlign::Right,
                },
                TableCell {
                    row: 2,
                    col: 2,
                    row_span: 1,
                    col_span: 1,
                    text: "< 0.0001".to_string(),
                    bold: true,
                    background_color: Some("#ECFDF5".to_string()),
                    align: TextAlign::Right,
                },
            ],
        }),
    );

    doc
}
