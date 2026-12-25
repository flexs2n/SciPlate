use biofig_mol3d::sample_gpcr_helix_bundle_pdb;
use serde::{Deserialize, Serialize};

use crate::antibody::AntibodyNode;
use crate::bilayer::{BilayerStyle, MembraneNode, ProteinKind, TransmembraneProtein};
use crate::brushes::{BrushKind, ParametricBrushNode, ParametricBrushStyle};
use crate::command::default_v1_showcase_document;
use crate::connector::{
    AnchorPort, ArrowheadKind, ConnectorEndpoint, ConnectorNode, ConnectorStyle, PtmBadge,
    RoutingMode,
};
use crate::curve::{ArcLengthIndex, BezierPath, CubicSegment};
use crate::mol3d::Mol3dNode;
use crate::schema::{BasicShapeKind, BiofigDocument, BrandKitTheme, SceneNode, ShapeNode};
use crate::text_table::{RichTextNode, TableCell, TableNode, TextAlign, TextSpan};
use crate::units::{JournalPreset, PointMm, RectMm};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateInfo {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub journal_preset: JournalPreset,
}

pub fn list_pathway_templates() -> Vec<TemplateInfo> {
    vec![
        TemplateInfo {
            id: "gpcr_signaling".to_string(),
            name: "GPCR Signaling Cascade".to_string(),
            category: "Signal Transduction".to_string(),
            description: "Plasma membrane bilayer, snapped GPCR & Ca2+ channel, 3D PDB structure inset, MAPK activation, DNA promoter, and EC50 table.".to_string(),
            journal_preset: JournalPreset::NatureDoubleCol,
        },
        TemplateInfo {
            id: "crispr_cas9".to_string(),
            name: "CRISPR-Cas9 Gene Editing".to_string(),
            category: "Genome Engineering".to_string(),
            description: "Target dsDNA helix, Cas9 ribonucleoprotein complex, sgRNA guide strand, and NHEJ vs HDR repair branches.".to_string(),
            journal_preset: JournalPreset::NatureDoubleCol,
        },
        TemplateInfo {
            id: "receptor_endocytosis".to_string(),
            name: "Receptor-Mediated Endocytosis".to_string(),
            category: "Cell Biology".to_string(),
            description: "Invaginating plasma membrane, ligand-bound RTK dimer, clathrin-coated vesicle budding, and early endosome sorting.".to_string(),
            journal_preset: JournalPreset::CellOneHalfCol,
        },
        TemplateInfo {
            id: "car_t_synapse".to_string(),
            name: "CAR-T Immunological Synapse".to_string(),
            category: "Immunology".to_string(),
            description: "Opposing T-cell and tumor cell membranes, engineered CAR IgG engagement, perforin/granzyme release, and cytokine summary.".to_string(),
            journal_preset: JournalPreset::NatureDoubleCol,
        },
    ]
}

pub fn build_pathway_template(template_id: &str) -> Option<BiofigDocument> {
    match template_id {
        "gpcr_signaling" => Some(build_gpcr_with_3d_template()),
        "crispr_cas9" => Some(build_crispr_template()),
        "receptor_endocytosis" => Some(build_endocytosis_template()),
        "car_t_synapse" => Some(build_car_t_template()),
        _ => None,
    }
}

pub fn builtin_brand_kits() -> Vec<BrandKitTheme> {
    vec![
        BrandKitTheme {
            name: "Nature Lab".to_string(),
            palette_slug: "nature".to_string(),
            primary_color: "#2A9D8F".to_string(),
            secondary_color: "#457B9D".to_string(),
            accent_color: "#E76F51".to_string(),
            stroke_color: "#1D3557".to_string(),
            font_family: "Liberation Sans".to_string(),
            primary_stroke_mm: 0.35,
            detail_stroke_mm: 0.18,
        },
        BrandKitTheme {
            name: "Cell Press".to_string(),
            palette_slug: "cell".to_string(),
            primary_color: "#B2182B".to_string(),
            secondary_color: "#2166AC".to_string(),
            accent_color: "#1B7837".to_string(),
            stroke_color: "#1E293B".to_string(),
            font_family: "Liberation Sans".to_string(),
            primary_stroke_mm: 0.35,
            detail_stroke_mm: 0.18,
        },
        BrandKitTheme {
            name: "Science Bold".to_string(),
            palette_slug: "science".to_string(),
            primary_color: "#00468B".to_string(),
            secondary_color: "#0099B4".to_string(),
            accent_color: "#ED0000".to_string(),
            stroke_color: "#0F172A".to_string(),
            font_family: "Liberation Sans".to_string(),
            primary_stroke_mm: 0.35,
            detail_stroke_mm: 0.18,
        },
        BrandKitTheme {
            name: "Okabe-Ito Accessible".to_string(),
            palette_slug: "okabe_ito".to_string(),
            primary_color: "#009E73".to_string(),
            secondary_color: "#0072B2".to_string(),
            accent_color: "#E69F00".to_string(),
            stroke_color: "#0F172A".to_string(),
            font_family: "Liberation Sans".to_string(),
            primary_stroke_mm: 0.35,
            detail_stroke_mm: 0.18,
        },
    ]
}

fn build_gpcr_with_3d_template() -> BiofigDocument {
    let mut doc = default_v1_showcase_document();
    if let Ok(mol) = Mol3dNode::from_inline_structure(
        "pdb_gpcr_inset",
        "GPCR 3D Structure (PDB)",
        "pdb",
        sample_gpcr_helix_bundle_pdb(),
        PointMm::new(152.0, 22.0),
        28.0,
    ) {
        doc.add_node("board_1", SceneNode::Mol3d(mol));
    }
    doc
}

fn build_crispr_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "CRISPR-Cas9 Gene Editing & Repair",
        JournalPreset::NatureDoubleCol,
    );

    doc.add_node(
        "board_1",
        SceneNode::RichText(RichTextNode {
            id: "crispr_title".to_string(),
            position: PointMm::new(12.0, 6.0),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 10.0,
            line_height: 1.25,
            default_color: "#1D3557".to_string(),
            align: TextAlign::Left,
            max_width_mm: Some(150.0),
            spans: vec![
                TextSpan::bold("CRISPR-Cas9 "),
                TextSpan::plain("Ribonucleoprotein Double-Strand Break & Repair"),
            ],
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::ParametricBrush(ParametricBrushNode {
            id: "target_dna".to_string(),
            name: "Target Genomic dsDNA".to_string(),
            kind: BrushKind::DnaDoubleHelix,
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(16.0, 42.0),
                    PointMm::new(58.0, 34.0),
                    PointMm::new(118.0, 50.0),
                    PointMm::new(164.0, 42.0),
                )],
                closed: false,
            },
            style: ParametricBrushStyle::for_kind(BrushKind::DnaDoubleHelix),
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::Shape(ShapeNode {
            id: "cas9_rnp".to_string(),
            name: "SpCas9 Endonuclease".to_string(),
            kind: BasicShapeKind::Ellipse,
            bounds: RectMm::new(66.0, 26.0, 44.0, 30.0),
            rotation_rad: 0.0,
            fill_color: "#A8DADC".to_string(),
            stroke_color: "#1D3557".to_string(),
            stroke_width_mm: 0.35,
            corner_radius_mm: 0.0,
            opacity: 0.85,
            eraser_strokes: Vec::new(),
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::ParametricBrush(ParametricBrushNode {
            id: "sgrna_strand".to_string(),
            name: "sgRNA Guide".to_string(),
            kind: BrushKind::RnaPolypeptide,
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(72.0, 32.0),
                    PointMm::new(82.0, 18.0),
                    PointMm::new(98.0, 18.0),
                    PointMm::new(108.0, 34.0),
                )],
                closed: false,
            },
            style: ParametricBrushStyle::for_kind(BrushKind::RnaPolypeptide),
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::Shape(ShapeNode {
            id: "nhej_box".to_string(),
            name: "NHEJ Indel Knockout".to_string(),
            kind: BasicShapeKind::RoundedBox,
            bounds: RectMm::new(26.0, 86.0, 48.0, 18.0),
            rotation_rad: 0.0,
            fill_color: "#E76F51".to_string(),
            stroke_color: "#1D3557".to_string(),
            stroke_width_mm: 0.35,
            corner_radius_mm: 3.0,
            opacity: 1.0,
            eraser_strokes: Vec::new(),
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::Shape(ShapeNode {
            id: "hdr_box".to_string(),
            name: "HDR Precise Knock-In".to_string(),
            kind: BasicShapeKind::RoundedBox,
            bounds: RectMm::new(108.0, 86.0, 48.0, 18.0),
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
        "board_1",
        SceneNode::Connector(ConnectorNode {
            id: "conn_nhej".to_string(),
            source: ConnectorEndpoint::Node {
                node_id: "cas9_rnp".to_string(),
                port: AnchorPort::BottomLeft,
            },
            target: ConnectorEndpoint::Node {
                node_id: "nhej_box".to_string(),
                port: AnchorPort::Top,
            },
            routing: RoutingMode::CubicBezier,
            style: ConnectorStyle {
                label: Some("NHEJ".to_string()),
                ..ConnectorStyle::default()
            },
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::Connector(ConnectorNode {
            id: "conn_hdr".to_string(),
            source: ConnectorEndpoint::Node {
                node_id: "cas9_rnp".to_string(),
                port: AnchorPort::BottomRight,
            },
            target: ConnectorEndpoint::Node {
                node_id: "hdr_box".to_string(),
                port: AnchorPort::Top,
            },
            routing: RoutingMode::CubicBezier,
            style: ConnectorStyle {
                dashed: true,
                label: Some("HDR + Donor".to_string()),
                ..ConnectorStyle::default()
            },
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::RichText(RichTextNode {
            id: "nhej_label".to_string(),
            position: PointMm::new(33.0, 92.0),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 8.0,
            line_height: 1.2,
            default_color: "#FFFFFF".to_string(),
            align: TextAlign::Left,
            max_width_mm: None,
            spans: vec![TextSpan::bold("NHEJ Gene Knockout")],
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::RichText(RichTextNode {
            id: "hdr_label".to_string(),
            position: PointMm::new(115.0, 92.0),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 8.0,
            line_height: 1.2,
            default_color: "#FFFFFF".to_string(),
            align: TextAlign::Left,
            max_width_mm: None,
            spans: vec![TextSpan::bold("HDR Template Knock-In")],
        }),
    );

    doc
}

fn build_endocytosis_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "Receptor-Mediated Endocytosis",
        JournalPreset::CellOneHalfCol,
    );

    let invagination = BezierPath {
        segments: vec![
            CubicSegment::new(
                PointMm::new(8.0, 32.0),
                PointMm::new(30.0, 32.0),
                PointMm::new(36.0, 62.0),
                PointMm::new(57.0, 62.0),
            ),
            CubicSegment::new(
                PointMm::new(57.0, 62.0),
                PointMm::new(78.0, 62.0),
                PointMm::new(84.0, 32.0),
                PointMm::new(106.0, 32.0),
            ),
        ],
        closed: false,
    };

    let idx = ArcLengthIndex::build(&invagination);
    let sample = idx.sample_at(idx.total_length() * 0.5).unwrap();

    doc.add_node(
        "board_1",
        SceneNode::Membrane(MembraneNode {
            id: "invaginated_membrane".to_string(),
            path: invagination,
            style: BilayerStyle {
                outer_head_color: "#B2182B".to_string(),
                inner_head_color: "#2166AC".to_string(),
                ..BilayerStyle::default()
            },
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::Protein(TransmembraneProtein {
            id: "rtk_receptor".to_string(),
            label: "RTK Dimer".to_string(),
            kind: ProteinKind::ReceptorTyrosineKinase,
            width_mm: 9.0,
            height_mm: 18.0,
            clearance_mm: 1.4,
            position: sample.position,
            rotation_rad: sample.tangent.y.atan2(sample.tangent.x),
            snapped_membrane_id: Some("invaginated_membrane".to_string()),
            snapped_arc_length: Some(sample.arc_length),
            fill_color: "#D95F02".to_string(),
            accent_color: "#1B7837".to_string(),
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::Shape(ShapeNode {
            id: "early_endosome".to_string(),
            name: "Early Endosome".to_string(),
            kind: BasicShapeKind::Ellipse,
            bounds: RectMm::new(37.0, 82.0, 40.0, 20.0),
            rotation_rad: 0.0,
            fill_color: "#DBEAFE".to_string(),
            stroke_color: "#2166AC".to_string(),
            stroke_width_mm: 0.35,
            corner_radius_mm: 0.0,
            opacity: 1.0,
            eraser_strokes: Vec::new(),
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::Connector(ConnectorNode {
            id: "budding_arrow".to_string(),
            source: ConnectorEndpoint::Node {
                node_id: "rtk_receptor".to_string(),
                port: AnchorPort::Bottom,
            },
            target: ConnectorEndpoint::Node {
                node_id: "early_endosome".to_string(),
                port: AnchorPort::Top,
            },
            routing: RoutingMode::Straight,
            style: ConnectorStyle {
                dashed: true,
                badge: Some(PtmBadge::Ubiquitination),
                label: Some("Clathrin budding".to_string()),
                ..ConnectorStyle::default()
            },
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::RichText(RichTextNode {
            id: "endo_title".to_string(),
            position: PointMm::new(10.0, 7.0),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 9.0,
            line_height: 1.2,
            default_color: "#1E293B".to_string(),
            align: TextAlign::Left,
            max_width_mm: None,
            spans: vec![TextSpan::bold("Clathrin-Mediated Endocytosis")],
        }),
    );

    doc
}

fn build_car_t_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "CAR-T Immunological Synapse",
        JournalPreset::NatureDoubleCol,
    );

    doc.add_node(
        "board_1",
        SceneNode::Membrane(MembraneNode {
            id: "tcell_membrane".to_string(),
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(16.0, 32.0),
                    PointMm::new(56.0, 38.0),
                    PointMm::new(112.0, 38.0),
                    PointMm::new(162.0, 32.0),
                )],
                closed: false,
            },
            style: BilayerStyle::default(),
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::Membrane(MembraneNode {
            id: "tumor_membrane".to_string(),
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(16.0, 88.0),
                    PointMm::new(56.0, 82.0),
                    PointMm::new(112.0, 82.0),
                    PointMm::new(162.0, 88.0),
                )],
                closed: false,
            },
            style: BilayerStyle {
                outer_head_color: "#E76F51".to_string(),
                inner_head_color: "#6D597A".to_string(),
                ..BilayerStyle::default()
            },
        }),
    );

    let mut car_ab = AntibodyNode::default_igg("car_scfv", PointMm::new(72.0, 58.0));
    car_ab.label = "CAR scFv".to_string();
    car_ab.rotation_rad = std::f64::consts::PI;
    doc.add_node("board_1", SceneNode::Antibody(car_ab));

    doc.add_node(
        "board_1",
        SceneNode::Connector(ConnectorNode {
            id: "perforin_release".to_string(),
            source: ConnectorEndpoint::Free {
                point: PointMm::new(104.0, 42.0),
            },
            target: ConnectorEndpoint::Free {
                point: PointMm::new(104.0, 76.0),
            },
            routing: RoutingMode::Straight,
            style: ConnectorStyle {
                dashed: true,
                end_arrow: ArrowheadKind::ActivationArrow,
                label: Some("Perforin / Granzyme B".to_string()),
                ..ConnectorStyle::default()
            },
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::Table(TableNode {
            id: "cytokine_table".to_string(),
            position: PointMm::new(122.0, 98.0),
            col_widths_mm: vec![26.0, 22.0],
            row_heights_mm: vec![7.0, 6.5],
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
                    text: "Cytokine".to_string(),
                    bold: true,
                    background_color: Some("#E2E8F0".to_string()),
                    align: TextAlign::Left,
                },
                TableCell {
                    row: 0,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "Fold Δ".to_string(),
                    bold: true,
                    background_color: Some("#E2E8F0".to_string()),
                    align: TextAlign::Right,
                },
                TableCell {
                    row: 1,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                    text: "IFN-γ / TNF-α".to_string(),
                    bold: false,
                    background_color: None,
                    align: TextAlign::Left,
                },
                TableCell {
                    row: 1,
                    col: 1,
                    row_span: 1,
                    col_span: 1,
                    text: "+48.2×".to_string(),
                    bold: false,
                    background_color: None,
                    align: TextAlign::Right,
                },
            ],
        }),
    );

    doc.add_node(
        "board_1",
        SceneNode::RichText(RichTextNode {
            id: "cart_title".to_string(),
            position: PointMm::new(14.0, 7.0),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 9.5,
            line_height: 1.2,
            default_color: "#1D3557".to_string(),
            align: TextAlign::Left,
            max_width_mm: None,
            spans: vec![TextSpan::bold("CAR-T Immunological Synapse & Tumor Lysis")],
        }),
    );

    doc
}
