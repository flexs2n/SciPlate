use biofig_mol3d::sample_gpcr_helix_bundle_pdb;
use serde::{Deserialize, Serialize};

use crate::antibody::{AntibodyConjugate, AntibodyNode, ConjugateKind};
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
        tpl_info(
            "gpcr_signaling",
            "GPCR Signaling Cascade",
            "Signal Transduction",
            "Plasma membrane bilayer, snapped GPCR & Ca2+ channel, 3D PDB inset, MAPK activation, DNA promoter, and EC50 table.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "crispr_cas9",
            "CRISPR-Cas9 Gene Editing",
            "Genome Engineering",
            "Target dsDNA helix, Cas9 ribonucleoprotein complex, sgRNA guide strand, and NHEJ vs HDR repair branches.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "receptor_endocytosis",
            "Receptor-Mediated Endocytosis",
            "Cell Biology",
            "Invaginating plasma membrane, ligand-bound RTK dimer, clathrin-coated vesicle budding, and early endosome sorting.",
            JournalPreset::CellOneHalfCol,
        ),
        tpl_info(
            "car_t_synapse",
            "CAR-T Immunological Synapse",
            "Immunology",
            "Opposing T-cell and tumor cell membranes, engineered CAR IgG engagement, perforin/granzyme release, and cytokine table.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "neuro_synapse",
            "Neuroscience Chemical Synapse",
            "Neuroscience",
            "Presynaptic terminal with vesicle release, synaptic cleft neurotransmitters, postsynaptic ion channels, and EPSP table.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "tumor_microenvironment",
            "Tumor Microenvironment (TME)",
            "Oncology",
            "Angiogenic blood vessel, tumor niche, CD8+ T-cell PD-1/PD-L1 checkpoint blockade, macrophage & CAF stroma.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "experimental_timeline",
            "In Vivo Experimental Timeline",
            "Assays & Workflows",
            "Multi-week cohort timeline from baseline enrollment and drug dosing through longitudinal blood draws and endpoint harvest.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "elisa_assay_workflow",
            "Sandwich ELISA Assay Workflow",
            "Assays & Workflows",
            "Four-stage microplate ELISA with capture IgG, target antigen binding, HRP-detection antibody, and 450 nm readout.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "flow_cytometry_gating",
            "Flow Cytometry Gating Strategy",
            "Immunology",
            "Sequential FSC/SSC lymphocyte, singlet, viability, CD3+, and CD4+/CD8+ subset gating tree with fluorophore panel.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "tcr_mhc_activation",
            "TCR-MHC II Antigen Presentation",
            "Immunology",
            "Antigen-presenting cell to CD4+ T-cell synapse with MHC-II/TCR recognition, CD28 costimulation, and Th1/Th2/Th17 fate.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "antibody_complement",
            "Classical Complement Cascade",
            "Immunology",
            "Pathogen membrane opsonized by dual IgG antibodies recruiting C1q, C3 convertase, and C5b-C9 MAC lytic pore.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "mrna_lnp_delivery",
            "mRNA-LNP Cellular Delivery",
            "Genome Engineering",
            "Ionizable lipid nanoparticle carrying mRNA cargo, endosomal escape across bilayer, and ribosomal antigen translation.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "plasmid_cloning",
            "Gibson Assembly & Plasmid Cloning",
            "Genome Engineering",
            "PCR insert and linearized vector backbone overlap assembly, bacterial transformation, and colony screening workflow.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "mapk_erk_cascade",
            "RTK-RAS-RAF-MEK-ERK Pathway",
            "Signal Transduction",
            "Transmembrane RTK dimer activating RAS-GTP and sequential RAF/MEK/ERK phosphorylation driving nuclear transcription.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "jak_stat_pathway",
            "Cytokine JAK-STAT Signaling",
            "Signal Transduction",
            "Cytokine receptor dimerization, JAK1/2 cross-phosphorylation, STAT3 dimer translocation, and dsDNA target gene induction.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "blood_brain_barrier",
            "Blood-Brain Barrier Transport",
            "Neuroscience",
            "Cerebral capillary endothelium with tight junctions, pericyte/astrocyte support, transcytosis, and P-gp efflux.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "action_potential_axon",
            "Myelinated Axon Conduction",
            "Neuroscience",
            "Axonal membrane with voltage-gated Na+/K+ channels at Nodes of Ranvier, myelin internodes, and saltatory conduction.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "apoptosis_caspase",
            "Intrinsic & Extrinsic Apoptosis",
            "Oncology",
            "Death receptor Caspase-8 and mitochondrial cytochrome c / Apaf-1 apoptosome converging on Caspase-3/7 execution.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "western_blot_workflow",
            "Western Blot Immunodetection",
            "Assays & Workflows",
            "Cell lysis, SDS-PAGE separation, PVDF transfer, primary/HRP secondary antibody probing, and densitometry readout.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "qpcr_rnaseq_workflow",
            "RNA-Seq & RT-qPCR Pipeline",
            "Assays & Workflows",
            "Total RNA isolation, reverse transcription, sequencing library prep / qPCR amplification, and fold-change summary.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "mitochondrial_oxphos",
            "Mitochondrial OXPHOS Chain",
            "Cell Biology",
            "Inner mitochondrial bilayer with Complexes I-IV, H+ gradient pumping, and Complex V ATP synthase phosphorylation.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "consort_trial_diagram",
            "Clinical Study CONSORT Diagram",
            "Assays & Workflows",
            "Structured screening, exclusion, randomization into treatment vs placebo arms, follow-up retention, and primary analysis.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "graphical_abstract_3panel",
            "3-Panel Graphical Abstract",
            "Publication Layouts",
            "Structured 3-column graphical abstract with Problem, Molecular Mechanism, and Therapeutic Outcome panels.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "scrnaseq_spatial_pipeline",
            "scRNA-Seq & Spatial Omics",
            "Omics & Genomics",
            "Tissue dissociation, droplet single-cell vs spatial barcoding, UMAP cell-state clustering, and marker gene table.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "protac_degradation",
            "PROTAC Protein Degradation",
            "Drug Discovery",
            "Heterobifunctional PROTAC ternary complex bridging POI and E3 ubiquitin ligase for 26S proteasomal degradation.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "organ_on_a_chip",
            "Organ-on-a-Chip Microfluidics",
            "Assays & Workflows",
            "Dual microfluidic perfusion channels separated by a porous barrier membrane with epithelial and endothelial layers.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "mouse_dosing_schedule",
            "Mouse Dosing & PK Schedule",
            "Assays & Workflows",
            "Longitudinal IV/IP dosing schedule, serial plasma PK collection timepoints, efficacy monitoring, and tissue harvest.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "aav_gene_therapy",
            "AAV Gene Therapy Vector Map",
            "Genome Engineering",
            "ITR-flanked promoter, therapeutic transgene, WPRE, and polyA expression cassette packaged for hepatocyte transduction.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "western_blot_multipanel",
            "Multi-Panel Blot & Quantitation",
            "Publication Layouts",
            "Structured multi-panel figure layout pairing SDS-PAGE immunoblot lanes, kDa markers, and densitometry summary.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "prime_editing_pegrna",
            "CRISPR Prime Editing (PE3)",
            "Genome Engineering",
            "nCas9-reverse transcriptase fusion guided by pegRNA installing precise point edits without double-strand breaks.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "autophagy_lysosome",
            "Autophagy & Lysosome Fusion",
            "Cell Biology",
            "Phagophore initiation, LC3-II double-membrane autophagosome closure, lysosomal fusion, and macromolecule recycling.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "pd1_checkpoint_blockade",
            "PD-1 / CTLA-4 Checkpoint Therapy",
            "Immunology",
            "Dual-antibody checkpoint blockade releasing T-cell exhaustion at the tumor synapse to restore cytotoxic effector lysis.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "bispecific_t_cell_engager",
            "Bispecific T-Cell Engager (BiTE)",
            "Drug Discovery",
            "Engineered bispecific antibody bridging CD3+ cytotoxic T cells to tumor-associated antigen for targeted cell killing.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "ferroptosis_lipid_perox",
            "Ferroptosis & Lipid Peroxidation",
            "Oncology",
            "System xc- inhibition, GSH depletion, GPX4 inactivation, Fe2+ Fenton chemistry, and membrane lipid peroxidation.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "inflammasome_nlrp3",
            "NLRP3 Inflammasome & Pyroptosis",
            "Immunology",
            "TLR4 priming, K+ efflux channel activation, NLRP3-ASC-Caspase-1 assembly, IL-1b release, and Gasdermin D pore.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "viral_entry_replication",
            "Enveloped Virus Entry & Budding",
            "Cell Biology",
            "Host receptor attachment, endosomal membrane fusion, viral RNA genome translation, assembly, and virion release.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "gut_microbiome_axis",
            "Gut-Brain Microbiome Axis",
            "Neuroscience",
            "Intestinal epithelial monolayer, commensal SCFA metabolites, systemic vascular transport, and CNS neuromodulation.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "stem_cell_organoid",
            "iPSC to 3D Organoid Protocol",
            "Cell Biology",
            "Pluripotent iPSC expansion, morphogen patterning, extracellular matrix embedding, and mature 3D organoid profiling.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "atac_chip_epigenetics",
            "ChIP-Seq & ATAC-Seq Epigenetics",
            "Omics & Genomics",
            "Chromatin accessibility Tn5 tagmentation vs antibody ChIP pulldown, peak calling, and transcription factor motif table.",
            JournalPreset::NatureDoubleCol,
        ),
        tpl_info(
            "pharma_pk_pd_cascade",
            "PK/PD Exposure-Response Cascade",
            "Drug Discovery",
            "Drug dosing to plasma exposure, receptor occupancy target engagement, proximal biomarker, and clinical efficacy.",
            JournalPreset::NatureDoubleCol,
        ),
    ]
}

pub fn build_pathway_template(template_id: &str) -> Option<BiofigDocument> {
    match template_id {
        "gpcr_signaling" => Some(build_gpcr_with_3d_template()),
        "crispr_cas9" => Some(build_crispr_template()),
        "receptor_endocytosis" => Some(build_endocytosis_template()),
        "car_t_synapse" => Some(build_car_t_template()),
        "neuro_synapse" => Some(build_neuro_synapse_template()),
        "tumor_microenvironment" => Some(build_tme_template()),
        "experimental_timeline" => Some(build_experimental_timeline_template()),
        "elisa_assay_workflow" => Some(build_elisa_template()),
        "flow_cytometry_gating" => Some(build_flow_cytometry_template()),
        "tcr_mhc_activation" => Some(build_tcr_mhc_template()),
        "antibody_complement" => Some(build_complement_template()),
        "mrna_lnp_delivery" => Some(build_mrna_lnp_template()),
        "plasmid_cloning" => Some(build_plasmid_cloning_template()),
        "mapk_erk_cascade" => Some(build_mapk_erk_template()),
        "jak_stat_pathway" => Some(build_jak_stat_template()),
        "blood_brain_barrier" => Some(build_bbb_template()),
        "action_potential_axon" => Some(build_axon_template()),
        "apoptosis_caspase" => Some(build_apoptosis_template()),
        "western_blot_workflow" => Some(build_western_blot_template()),
        "qpcr_rnaseq_workflow" => Some(build_qpcr_rnaseq_template()),
        "mitochondrial_oxphos" => Some(build_oxphos_template()),
        "consort_trial_diagram" => Some(build_consort_template()),
        "graphical_abstract_3panel" => Some(build_graphical_abstract_template()),
        "scrnaseq_spatial_pipeline" => Some(build_scrnaseq_spatial_template()),
        "protac_degradation" => Some(build_protac_template()),
        "organ_on_a_chip" => Some(build_organ_chip_template()),
        "mouse_dosing_schedule" => Some(build_mouse_dosing_template()),
        "aav_gene_therapy" => Some(build_aav_vector_template()),
        "western_blot_multipanel" => Some(build_western_multipanel_template()),
        "prime_editing_pegrna" => Some(build_prime_editing_template()),
        "autophagy_lysosome" => Some(build_autophagy_template()),
        "pd1_checkpoint_blockade" => Some(build_pd1_blockade_template()),
        "bispecific_t_cell_engager" => Some(build_bispecific_template()),
        "ferroptosis_lipid_perox" => Some(build_ferroptosis_template()),
        "inflammasome_nlrp3" => Some(build_inflammasome_template()),
        "viral_entry_replication" => Some(build_viral_entry_template()),
        "gut_microbiome_axis" => Some(build_gut_brain_template()),
        "stem_cell_organoid" => Some(build_organoid_template()),
        "atac_chip_epigenetics" => Some(build_epigenetics_template()),
        "pharma_pk_pd_cascade" => Some(build_pkpd_template()),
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

fn tpl_info(
    id: &str,
    name: &str,
    category: &str,
    description: &str,
    journal_preset: JournalPreset,
) -> TemplateInfo {
    TemplateInfo {
        id: id.to_string(),
        name: name.to_string(),
        category: category.to_string(),
        description: description.to_string(),
        journal_preset,
    }
}

fn add_title(doc: &mut BiofigDocument, id: &str, bold_prefix: &str, rest: &str) {
    let mut spans = vec![TextSpan::bold(bold_prefix)];
    if !rest.is_empty() {
        spans.push(TextSpan::plain(rest));
    }
    doc.add_node(
        "board_1",
        SceneNode::RichText(RichTextNode {
            id: id.to_string(),
            position: PointMm::new(10.0, 6.0),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 9.5,
            line_height: 1.25,
            default_color: "#1D3557".to_string(),
            align: TextAlign::Left,
            max_width_mm: Some(160.0),
            spans,
        }),
    );
}

#[allow(clippy::too_many_arguments)]
fn add_label(
    doc: &mut BiofigDocument,
    id: &str,
    x: f64,
    y: f64,
    text: &str,
    color: &str,
    size_pt: f64,
    bold: bool,
) {
    doc.add_node(
        "board_1",
        SceneNode::RichText(RichTextNode {
            id: id.to_string(),
            position: PointMm::new(x, y),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: size_pt,
            line_height: 1.2,
            default_color: color.to_string(),
            align: TextAlign::Left,
            max_width_mm: None,
            spans: vec![if bold {
                TextSpan::bold(text)
            } else {
                TextSpan::plain(text)
            }],
        }),
    );
}

#[allow(clippy::too_many_arguments)]
fn add_box(
    doc: &mut BiofigDocument,
    id: &str,
    name: &str,
    kind: BasicShapeKind,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    fill: &str,
    stroke: &str,
    label_color: &str,
) {
    doc.add_node(
        "board_1",
        SceneNode::Shape(ShapeNode {
            id: id.to_string(),
            name: name.to_string(),
            kind,
            bounds: RectMm::new(x, y, w, h),
            rotation_rad: 0.0,
            fill_color: fill.to_string(),
            stroke_color: stroke.to_string(),
            stroke_width_mm: 0.35,
            corner_radius_mm: if kind == BasicShapeKind::RoundedBox { 2.8 } else { 0.0 },
            opacity: 1.0,
            eraser_strokes: Vec::new(),
        }),
    );
    add_label(
        doc,
        &format!("{}_lbl", id),
        x + 2.8,
        y + h * 0.5 - 1.6,
        name,
        label_color,
        7.0,
        true,
    );
}

#[allow(clippy::too_many_arguments)]
fn add_conn(
    doc: &mut BiofigDocument,
    id: &str,
    from: &str,
    from_port: AnchorPort,
    to: &str,
    to_port: AnchorPort,
    label: Option<&str>,
    dashed: bool,
    end_arrow: ArrowheadKind,
    badge: Option<PtmBadge>,
) {
    doc.add_node(
        "board_1",
        SceneNode::Connector(ConnectorNode {
            id: id.to_string(),
            source: ConnectorEndpoint::Node {
                node_id: from.to_string(),
                port: from_port,
            },
            target: ConnectorEndpoint::Node {
                node_id: to.to_string(),
                port: to_port,
            },
            routing: RoutingMode::CubicBezier,
            style: ConnectorStyle {
                dashed,
                end_arrow,
                badge,
                label: label.map(str::to_string),
                ..ConnectorStyle::default()
            },
        }),
    );
}

fn add_simple_table(
    doc: &mut BiofigDocument,
    id: &str,
    x: f64,
    y: f64,
    col_widths: Vec<f64>,
    headers: &[&str],
    rows: &[&[&str]],
) {
    let mut row_heights = vec![6.5];
    row_heights.extend(std::iter::repeat_n(6.0, rows.len()));
    let mut cells = Vec::new();
    for (c, &h) in headers.iter().enumerate() {
        cells.push(TableCell {
            row: 0,
            col: c,
            row_span: 1,
            col_span: 1,
            text: h.to_string(),
            bold: true,
            background_color: Some("#E2E8F0".to_string()),
            align: if c == 0 { TextAlign::Left } else { TextAlign::Right },
        });
    }
    for (r, row) in rows.iter().enumerate() {
        for (c, &val) in row.iter().enumerate() {
            cells.push(TableCell {
                row: r + 1,
                col: c,
                row_span: 1,
                col_span: 1,
                text: val.to_string(),
                bold: false,
                background_color: None,
                align: if c == 0 { TextAlign::Left } else { TextAlign::Right },
            });
        }
    }
    doc.add_node(
        "board_1",
        SceneNode::Table(TableNode {
            id: id.to_string(),
            position: PointMm::new(x, y),
            col_widths_mm: col_widths,
            row_heights_mm: row_heights,
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 6.5,
            border_color: "#94A3B8".to_string(),
            text_color: "#0F172A".to_string(),
            header_bg_color: "#E2E8F0".to_string(),
            cells,
        }),
    );
}

#[allow(clippy::too_many_arguments)]
fn snap_protein_on_path(
    id: &str,
    label: &str,
    kind: ProteinKind,
    membrane_id: &str,
    path: &BezierPath,
    fraction: f64,
    fill: &str,
    accent: &str,
) -> TransmembraneProtein {
    let idx = ArcLengthIndex::build(path);
    let sample = idx
        .sample_at(idx.total_length() * fraction.clamp(0.05, 0.95))
        .unwrap();
    TransmembraneProtein {
        id: id.to_string(),
        label: label.to_string(),
        kind,
        width_mm: 9.0,
        height_mm: 16.0,
        clearance_mm: 1.4,
        position: sample.position,
        rotation_rad: sample.tangent.y.atan2(sample.tangent.x),
        snapped_membrane_id: Some(membrane_id.to_string()),
        snapped_arc_length: Some(sample.arc_length),
        fill_color: fill.to_string(),
        accent_color: accent.to_string(),
        state: crate::bilayer::ProteinState::Inactive,
    }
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
    add_title(
        &mut doc,
        "crispr_title",
        "CRISPR-Cas9 ",
        "Ribonucleoprotein Double-Strand Break & Repair",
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

    add_box(
        &mut doc,
        "cas9_rnp",
        "SpCas9 Endonuclease",
        BasicShapeKind::Ellipse,
        66.0,
        26.0,
        44.0,
        30.0,
        "#A8DADC",
        "#1D3557",
        "#0F172A",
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

    add_box(
        &mut doc,
        "nhej_box",
        "NHEJ Gene Knockout",
        BasicShapeKind::RoundedBox,
        24.0,
        86.0,
        52.0,
        18.0,
        "#E76F51",
        "#1D3557",
        "#FFFFFF",
    );
    add_box(
        &mut doc,
        "hdr_box",
        "HDR Template Knock-In",
        BasicShapeKind::RoundedBox,
        106.0,
        86.0,
        54.0,
        18.0,
        "#2A9D8F",
        "#1D3557",
        "#FFFFFF",
    );

    add_conn(
        &mut doc,
        "conn_nhej",
        "cas9_rnp",
        AnchorPort::BottomLeft,
        "nhej_box",
        AnchorPort::Top,
        Some("NHEJ"),
        false,
        ArrowheadKind::ActivationArrow,
        None,
    );
    add_conn(
        &mut doc,
        "conn_hdr",
        "cas9_rnp",
        AnchorPort::BottomRight,
        "hdr_box",
        AnchorPort::Top,
        Some("HDR + Donor"),
        true,
        ArrowheadKind::ActivationArrow,
        None,
    );
    doc
}

fn build_endocytosis_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "Receptor-Mediated Endocytosis",
        JournalPreset::CellOneHalfCol,
    );
    add_title(&mut doc, "endo_title", "Clathrin-Mediated Endocytosis", "");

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
    let rtk = snap_protein_on_path(
        "rtk_receptor",
        "RTK Dimer",
        ProteinKind::ReceptorTyrosineKinase,
        "invaginated_membrane",
        &invagination,
        0.5,
        "#D95F02",
        "#1B7837",
    );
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
    doc.add_node("board_1", SceneNode::Protein(rtk));
    add_box(
        &mut doc,
        "early_endosome",
        "Early Endosome",
        BasicShapeKind::Ellipse,
        37.0,
        82.0,
        40.0,
        20.0,
        "#DBEAFE",
        "#2166AC",
        "#0F172A",
    );
    add_conn(
        &mut doc,
        "budding_arrow",
        "rtk_receptor",
        AnchorPort::Bottom,
        "early_endosome",
        AnchorPort::Top,
        Some("Clathrin budding"),
        true,
        ArrowheadKind::ActivationArrow,
        Some(PtmBadge::Ubiquitination),
    );
    doc
}

fn build_car_t_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "CAR-T Immunological Synapse",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "cart_title", "CAR-T Immunological Synapse", " & Tumor Lysis");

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

    add_simple_table(
        &mut doc,
        "cytokine_table",
        122.0,
        98.0,
        vec![26.0, 22.0],
        &["Cytokine", "Fold Δ"],
        &[&["IFN-γ / TNF-α", "+48.2×"]],
    );
    doc
}

fn build_neuro_synapse_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "Neuroscience Chemical Synapse",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "synapse_title", "Chemical Synapse ", "Vesicle Exocytosis & Postsynaptic EPSP");

    let pre_path = BezierPath {
        segments: vec![CubicSegment::new(
            PointMm::new(22.0, 30.0),
            PointMm::new(56.0, 46.0),
            PointMm::new(104.0, 46.0),
            PointMm::new(138.0, 30.0),
        )],
        closed: false,
    };
    let post_path = BezierPath {
        segments: vec![CubicSegment::new(
            PointMm::new(18.0, 78.0),
            PointMm::new(58.0, 68.0),
            PointMm::new(108.0, 68.0),
            PointMm::new(144.0, 78.0),
        )],
        closed: false,
    };

    let ca_v = snap_protein_on_path(
        "cav_channel",
        "Cav2.1 Ca2+",
        ProteinKind::IonChannel,
        "presynaptic_membrane",
        &pre_path,
        0.22,
        "#E76F51",
        "#F4A261",
    );
    let ampa = snap_protein_on_path(
        "ampa_receptor",
        "AMPA / NMDA",
        ProteinKind::IonChannel,
        "postsynaptic_membrane",
        &post_path,
        0.48,
        "#2A9D8F",
        "#457B9D",
    );
    let mglur = snap_protein_on_path(
        "mglur_gpcr",
        "mGluR GPCR",
        ProteinKind::Gpcr,
        "postsynaptic_membrane",
        &post_path,
        0.76,
        "#6D597A",
        "#2A9D8F",
    );

    doc.add_node(
        "board_1",
        SceneNode::Membrane(MembraneNode {
            id: "presynaptic_membrane".to_string(),
            path: pre_path,
            style: BilayerStyle::default(),
        }),
    );
    doc.add_node(
        "board_1",
        SceneNode::Membrane(MembraneNode {
            id: "postsynaptic_membrane".to_string(),
            path: post_path,
            style: BilayerStyle {
                outer_head_color: "#457B9D".to_string(),
                inner_head_color: "#1D3557".to_string(),
                ..BilayerStyle::default()
            },
        }),
    );
    doc.add_node("board_1", SceneNode::Protein(ca_v));
    doc.add_node("board_1", SceneNode::Protein(ampa));
    doc.add_node("board_1", SceneNode::Protein(mglur));

    add_box(
        &mut doc,
        "syn_vesicle_1",
        "Glu Vesicle",
        BasicShapeKind::Ellipse,
        66.0,
        16.0,
        24.0,
        14.0,
        "#FDE68A",
        "#B45309",
        "#1E293B",
    );
    add_box(
        &mut doc,
        "psd_box",
        "PSD-95 / CaMKII",
        BasicShapeKind::RoundedBox,
        54.0,
        92.0,
        46.0,
        14.0,
        "#DBEAFE",
        "#1D3557",
        "#0F172A",
    );
    add_conn(
        &mut doc,
        "vesicle_release",
        "syn_vesicle_1",
        AnchorPort::Bottom,
        "ampa_receptor",
        AnchorPort::Top,
        Some("Glutamate exocytosis"),
        true,
        ArrowheadKind::ActivationArrow,
        None,
    );
    add_conn(
        &mut doc,
        "ampa_psd",
        "ampa_receptor",
        AnchorPort::Bottom,
        "psd_box",
        AnchorPort::Top,
        Some("Na+ / Ca2+ influx"),
        false,
        ArrowheadKind::ActivationArrow,
        Some(PtmBadge::Phosphorylation),
    );
    add_simple_table(
        &mut doc,
        "epsp_table",
        124.0,
        90.0,
        vec![24.0, 22.0],
        &["Readout", "Value"],
        &[&["mEPSC Amp", "18.4 pA"], &["LTP Δ", "+165%"]],
    );
    doc
}

fn build_tme_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "Oncology Tumor Microenvironment",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "tme_title", "Tumor Microenvironment (TME) ", "& Checkpoint Blockade");

    doc.add_node(
        "board_1",
        SceneNode::ParametricBrush(ParametricBrushNode {
            id: "tme_vessel".to_string(),
            name: "Angiogenic Tumor Vessel".to_string(),
            kind: BrushKind::BloodVessel,
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(12.0, 24.0),
                    PointMm::new(62.0, 18.0),
                    PointMm::new(118.0, 30.0),
                    PointMm::new(168.0, 22.0),
                )],
                closed: false,
            },
            style: ParametricBrushStyle::for_kind(BrushKind::BloodVessel),
        }),
    );

    add_box(
        &mut doc,
        "tumor_core",
        "Tumor Cells (PD-L1+)",
        BasicShapeKind::Ellipse,
        18.0,
        46.0,
        48.0,
        34.0,
        "#FECACA",
        "#B91C1C",
        "#7F1D1D",
    );
    add_box(
        &mut doc,
        "cd8_tcell",
        "CD8+ Cytotoxic T-Cell",
        BasicShapeKind::Ellipse,
        112.0,
        46.0,
        48.0,
        28.0,
        "#CCFBF1",
        "#0F766E",
        "#134E4A",
    );
    add_box(
        &mut doc,
        "m2_macro",
        "M2 Macrophage (TAM)",
        BasicShapeKind::RoundedBox,
        20.0,
        92.0,
        46.0,
        16.0,
        "#FEF3C7",
        "#B45309",
        "#78350F",
    );
    add_box(
        &mut doc,
        "caf_stroma",
        "CAF Stroma (TGF-β)",
        BasicShapeKind::RoundedBox,
        74.0,
        92.0,
        44.0,
        16.0,
        "#E2E8F0",
        "#475569",
        "#0F172A",
    );

    let mut pd1_ab = AntibodyNode::default_igg("anti_pd1", PointMm::new(88.0, 58.0));
    pd1_ab.label = "Anti-PD-1 mAb".to_string();
    pd1_ab.scale = 0.85;
    doc.add_node("board_1", SceneNode::Antibody(pd1_ab));

    add_conn(
        &mut doc,
        "pd1_block",
        "anti_pd1",
        AnchorPort::Left,
        "tumor_core",
        AnchorPort::Right,
        Some("Blocks PD-L1"),
        false,
        ArrowheadKind::InhibitionTBar,
        None,
    );
    add_conn(
        &mut doc,
        "tcell_lysis",
        "cd8_tcell",
        AnchorPort::Left,
        "anti_pd1",
        AnchorPort::Right,
        Some("Reactivated"),
        false,
        ArrowheadKind::ActivationArrow,
        None,
    );
    add_conn(
        &mut doc,
        "tam_suppress",
        "m2_macro",
        AnchorPort::Top,
        "tumor_core",
        AnchorPort::Bottom,
        Some("VEGF / IL-10"),
        true,
        ArrowheadKind::ActivationArrow,
        None,
    );
    add_simple_table(
        &mut doc,
        "tme_table",
        124.0,
        88.0,
        vec![24.0, 22.0],
        &["Marker", "Status"],
        &[&["CD8+ TILs", "High"], &["PD-L1 CPS", "42%"]],
    );
    doc
}

fn build_experimental_timeline_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "In Vivo Experimental Timeline",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "timeline_title", "Experimental Study Timeline ", "(28-Day Preclinical Cohort)");

    let stages = [
        ("day0", "Day 0: Baseline", "#457B9D"),
        ("day7", "Day 7: Inoculation", "#2A9D8F"),
        ("day14", "Day 14: Dosing", "#E9C46A"),
        ("day21", "Day 21: Imaging", "#F4A261"),
        ("day28", "Day 28: Harvest", "#E76F51"),
    ];
    for (i, (id, label, fill)) in stages.iter().enumerate() {
        let x = 10.0 + i as f64 * 33.0;
        let text_col = if *fill == "#E9C46A" { "#0F172A" } else { "#FFFFFF" };
        add_box(
            &mut doc,
            id,
            label,
            BasicShapeKind::RoundedBox,
            x,
            26.0,
            28.0,
            18.0,
            fill,
            "#1D3557",
            text_col,
        );
        if i > 0 {
            add_conn(
                &mut doc,
                &format!("tl_conn_{}", i),
                stages[i - 1].0,
                AnchorPort::Right,
                id,
                AnchorPort::Left,
                None,
                false,
                ArrowheadKind::ActivationArrow,
                None,
            );
        }
    }

    add_box(
        &mut doc,
        "cohort_ctrl",
        "Vehicle Control (n = 10)",
        BasicShapeKind::RoundedBox,
        14.0,
        62.0,
        52.0,
        14.0,
        "#E2E8F0",
        "#475569",
        "#0F172A",
    );
    add_box(
        &mut doc,
        "cohort_drug",
        "Drug 10 mg/kg Q2D (n = 10)",
        BasicShapeKind::RoundedBox,
        14.0,
        82.0,
        52.0,
        14.0,
        "#CCFBF1",
        "#0F766E",
        "#134E4A",
    );
    add_simple_table(
        &mut doc,
        "timeline_endpoints",
        82.0,
        60.0,
        vec![34.0, 26.0, 28.0],
        &["Assay Readout", "Schedule", "Sample"],
        &[
            &["Plasma PK / ELISA", "Day 7, 14, 28", "50 µL serum"],
            &["Flow Cytometry", "Day 28", "Spleen / TIL"],
            &["H&E + IHC", "Day 28", "FFPE tissue"],
        ],
    );
    doc
}

fn build_elisa_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "Sandwich ELISA Assay Workflow",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "elisa_title", "Sandwich ELISA ", "Capture, Detection & 450 nm Readout");

    let steps = [
        ("elisa_s1", "1. Capture IgG Coat", "#E2E8F0", "#0F172A"),
        ("elisa_s2", "2. Sample Antigen", "#DBEAFE", "#1E3A8A"),
        ("elisa_s3", "3. HRP Detection IgG", "#CCFBF1", "#134E4A"),
        ("elisa_s4", "4. TMB 450 nm Read", "#FEF3C7", "#78350F"),
    ];
    for (i, (id, title, fill, fg)) in steps.iter().enumerate() {
        let x = 10.0 + i as f64 * 41.5;
        add_box(
            &mut doc,
            id,
            title,
            BasicShapeKind::RoundedBox,
            x,
            24.0,
            36.0,
            22.0,
            fill,
            "#1D3557",
            fg,
        );
        if i > 0 {
            add_conn(
                &mut doc,
                &format!("elisa_c{}", i),
                steps[i - 1].0,
                AnchorPort::Right,
                id,
                AnchorPort::Left,
                Some("Wash 3×"),
                false,
                ArrowheadKind::ActivationArrow,
                None,
            );
        }
    }

    let mut cap_ab = AntibodyNode::default_igg("elisa_capture_ab", PointMm::new(30.0, 74.0));
    cap_ab.label = "Capture mAb".to_string();
    cap_ab.scale = 0.85;
    cap_ab.conjugate = None;
    doc.add_node("board_1", SceneNode::Antibody(cap_ab));

    let mut det_ab = AntibodyNode::default_igg("elisa_hrp_ab", PointMm::new(72.0, 74.0));
    det_ab.label = "Detection-HRP".to_string();
    det_ab.scale = 0.85;
    det_ab.fab_left_color = "#E76F51".to_string();
    det_ab.fab_right_color = "#E76F51".to_string();
    det_ab.conjugate = Some(AntibodyConjugate {
        kind: ConjugateKind::Enzyme,
        label: "HRP".to_string(),
        color: "#F59E0B".to_string(),
    });
    doc.add_node("board_1", SceneNode::Antibody(det_ab));

    add_simple_table(
        &mut doc,
        "elisa_std_table",
        104.0,
        62.0,
        vec![26.0, 20.0, 18.0],
        &["Std (pg/mL)", "OD 450", "CV%"],
        &[
            &["1000", "2.410", "2.1%"],
            &["250", "1.185", "3.0%"],
            &["62.5", "0.392", "2.8%"],
            &["Blank", "0.048", "1.9%"],
        ],
    );
    doc
}

fn build_flow_cytometry_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "Flow Cytometry Gating Hierarchy",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "flow_title", "Flow Cytometry ", "Hierarchical Gating Strategy & Panel");

    add_box(&mut doc, "gate_lymph", "FSC-A / SSC-A Lymph", BasicShapeKind::RoundedBox, 10.0, 26.0, 36.0, 20.0, "#DBEAFE", "#1D3557", "#0F172A");
    add_box(&mut doc, "gate_singlet", "FSC-A / FSC-H Singlets", BasicShapeKind::RoundedBox, 56.0, 26.0, 38.0, 20.0, "#CCFBF1", "#0F766E", "#134E4A");
    add_box(&mut doc, "gate_live", "Live/Dead⁻ Viable", BasicShapeKind::RoundedBox, 104.0, 26.0, 36.0, 20.0, "#FEF3C7", "#B45309", "#78350F");
    add_box(&mut doc, "gate_cd3", "CD3⁺ T-Cells (68%)", BasicShapeKind::RoundedBox, 104.0, 58.0, 38.0, 18.0, "#E0E7FF", "#3730A3", "#1E1B4B");
    add_box(&mut doc, "gate_cd4", "CD4⁺ Helper (41%)", BasicShapeKind::RoundedBox, 64.0, 90.0, 42.0, 16.0, "#2A9D8F", "#1D3557", "#FFFFFF");
    add_box(&mut doc, "gate_cd8", "CD8⁺ Cytotoxic (24%)", BasicShapeKind::RoundedBox, 120.0, 90.0, 44.0, 16.0, "#E76F51", "#1D3557", "#FFFFFF");

    add_conn(&mut doc, "fc_1", "gate_lymph", AnchorPort::Right, "gate_singlet", AnchorPort::Left, Some("94%"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "fc_2", "gate_singlet", AnchorPort::Right, "gate_live", AnchorPort::Left, Some("91%"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "fc_3", "gate_live", AnchorPort::Bottom, "gate_cd3", AnchorPort::Top, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "fc_4", "gate_cd3", AnchorPort::BottomLeft, "gate_cd4", AnchorPort::Top, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "fc_5", "gate_cd3", AnchorPort::BottomRight, "gate_cd8", AnchorPort::Top, None, false, ArrowheadKind::ActivationArrow, None);

    add_simple_table(
        &mut doc,
        "flow_panel_tbl",
        10.0,
        62.0,
        vec![20.0, 24.0],
        &["Marker", "Fluor"],
        &[&["CD3", "BV421"], &["CD4", "FITC"], &["CD8", "PE-Cy7"]],
    );
    doc
}

fn build_tcr_mhc_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "TCR-MHC II Antigen Presentation",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "tcr_title", "TCR–MHC II ", "Antigen Presentation & T-Helper Polarization");

    let apc_path = BezierPath {
        segments: vec![CubicSegment::new(
            PointMm::new(14.0, 30.0),
            PointMm::new(62.0, 36.0),
            PointMm::new(118.0, 36.0),
            PointMm::new(166.0, 30.0),
        )],
        closed: false,
    };
    let th_path = BezierPath {
        segments: vec![CubicSegment::new(
            PointMm::new(14.0, 68.0),
            PointMm::new(62.0, 62.0),
            PointMm::new(118.0, 62.0),
            PointMm::new(166.0, 68.0),
        )],
        closed: false,
    };
    let mhc = snap_protein_on_path("mhc_ii", "MHC-II", ProteinKind::ReceptorTyrosineKinase, "apc_mem", &apc_path, 0.36, "#457B9D", "#E9C46A");
    let tcr = snap_protein_on_path("tcr_cd3", "TCR / CD3", ProteinKind::ReceptorTyrosineKinase, "th_mem", &th_path, 0.36, "#2A9D8F", "#E76F51");
    let cd28 = snap_protein_on_path("cd28_rec", "CD28", ProteinKind::IonChannel, "th_mem", &th_path, 0.64, "#6D597A", "#E9C46A");

    doc.add_node("board_1", SceneNode::Membrane(MembraneNode { id: "apc_mem".to_string(), path: apc_path, style: BilayerStyle::default() }));
    doc.add_node("board_1", SceneNode::Membrane(MembraneNode { id: "th_mem".to_string(), path: th_path, style: BilayerStyle { outer_head_color: "#457B9D".to_string(), inner_head_color: "#1D3557".to_string(), ..BilayerStyle::default() } }));
    doc.add_node("board_1", SceneNode::Protein(mhc));
    doc.add_node("board_1", SceneNode::Protein(tcr));
    doc.add_node("board_1", SceneNode::Protein(cd28));

    add_box(&mut doc, "th1_fate", "Th1 (IFN-γ)", BasicShapeKind::RoundedBox, 18.0, 90.0, 38.0, 16.0, "#2A9D8F", "#1D3557", "#FFFFFF");
    add_box(&mut doc, "th2_fate", "Th2 (IL-4/IL-13)", BasicShapeKind::RoundedBox, 70.0, 90.0, 42.0, 16.0, "#457B9D", "#1D3557", "#FFFFFF");
    add_box(&mut doc, "th17_fate", "Th17 (IL-17A)", BasicShapeKind::RoundedBox, 126.0, 90.0, 40.0, 16.0, "#E76F51", "#1D3557", "#FFFFFF");

    add_conn(&mut doc, "tcr_sig1", "mhc_ii", AnchorPort::Bottom, "tcr_cd3", AnchorPort::Top, Some("Signal 1: Peptide"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "tcr_th1", "tcr_cd3", AnchorPort::Bottom, "th1_fate", AnchorPort::Top, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "tcr_th2", "tcr_cd3", AnchorPort::BottomRight, "th2_fate", AnchorPort::Top, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "cd28_th17", "cd28_rec", AnchorPort::Bottom, "th17_fate", AnchorPort::Top, Some("Signal 2"), true, ArrowheadKind::ActivationArrow, None);
    doc
}

fn build_complement_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "Classical Complement Cascade",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "comp_title", "Classical Complement Cascade ", "& MAC Pore Lysis");

    let path_mem = BezierPath {
        segments: vec![CubicSegment::new(
            PointMm::new(14.0, 82.0),
            PointMm::new(62.0, 74.0),
            PointMm::new(118.0, 74.0),
            PointMm::new(166.0, 82.0),
        )],
        closed: false,
    };
    let mac = snap_protein_on_path("mac_pore", "C5b-C9 MAC", ProteinKind::IonChannel, "pathogen_mem", &path_mem, 0.78, "#E76F51", "#991B1B");
    doc.add_node("board_1", SceneNode::Membrane(MembraneNode { id: "pathogen_mem".to_string(), path: path_mem, style: BilayerStyle { outer_head_color: "#B2182B".to_string(), inner_head_color: "#7F1D1D".to_string(), ..BilayerStyle::default() } }));
    doc.add_node("board_1", SceneNode::Protein(mac));

    let mut igg1 = AntibodyNode::default_igg("comp_igg_1", PointMm::new(36.0, 56.0));
    igg1.label = "IgG1".to_string();
    igg1.scale = 0.85;
    doc.add_node("board_1", SceneNode::Antibody(igg1));

    add_box(&mut doc, "c1q_box", "C1q/r/s Complex", BasicShapeKind::RoundedBox, 20.0, 22.0, 38.0, 16.0, "#DBEAFE", "#1D3557", "#0F172A");
    add_box(&mut doc, "c3_conv", "C3 Convertase (C4b2a)", BasicShapeKind::RoundedBox, 72.0, 22.0, 48.0, 16.0, "#CCFBF1", "#0F766E", "#134E4A");
    add_box(&mut doc, "c5_conv", "C5b Recruitment", BasicShapeKind::RoundedBox, 130.0, 22.0, 38.0, 16.0, "#FEE2E2", "#B91C1C", "#7F1D1D");

    add_conn(&mut doc, "cc_1", "comp_igg_1", AnchorPort::Top, "c1q_box", AnchorPort::Bottom, Some("Fc binding"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "cc_2", "c1q_box", AnchorPort::Right, "c3_conv", AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "cc_3", "c3_conv", AnchorPort::Right, "c5_conv", AnchorPort::Left, Some("C3b"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "cc_4", "c5_conv", AnchorPort::Bottom, "mac_pore", AnchorPort::Top, Some("Osmotic lysis"), true, ArrowheadKind::ActivationArrow, None);
    doc
}

fn build_mrna_lnp_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "mRNA-LNP Cellular Delivery",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "lnp_title", "mRNA-LNP ", "Endosomal Escape & Ribosomal Translation");

    doc.add_node(
        "board_1",
        SceneNode::Membrane(MembraneNode {
            id: "cell_mem".to_string(),
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(12.0, 44.0),
                    PointMm::new(62.0, 38.0),
                    PointMm::new(118.0, 50.0),
                    PointMm::new(168.0, 44.0),
                )],
                closed: false,
            },
            style: BilayerStyle::default(),
        }),
    );

    add_box(&mut doc, "lnp_particle", "Ionizable LNP + mRNA", BasicShapeKind::Ellipse, 18.0, 16.0, 42.0, 20.0, "#FEF3C7", "#B45309", "#78350F");
    add_box(&mut doc, "endosome_escape", "Acidic Endosome (pH 5.5)", BasicShapeKind::Ellipse, 20.0, 62.0, 48.0, 22.0, "#DBEAFE", "#1D4ED8", "#1E3A8A");
    add_box(&mut doc, "ribosome_box", "80S Ribosome Translation", BasicShapeKind::RoundedBox, 118.0, 74.0, 50.0, 20.0, "#2A9D8F", "#1D3557", "#FFFFFF");

    doc.add_node(
        "board_1",
        SceneNode::ParametricBrush(ParametricBrushNode {
            id: "cytosolic_mrna".to_string(),
            name: "Released mRNA".to_string(),
            kind: BrushKind::RnaPolypeptide,
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(72.0, 76.0),
                    PointMm::new(86.0, 66.0),
                    PointMm::new(100.0, 86.0),
                    PointMm::new(114.0, 78.0),
                )],
                closed: false,
            },
            style: ParametricBrushStyle::for_kind(BrushKind::RnaPolypeptide),
        }),
    );

    add_conn(&mut doc, "lnp_c1", "lnp_particle", AnchorPort::Bottom, "endosome_escape", AnchorPort::Top, Some("Endocytosis"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "lnp_c2", "endosome_escape", AnchorPort::Right, "ribosome_box", AnchorPort::Left, Some("Endosomal escape"), true, ArrowheadKind::ActivationArrow, None);
    doc
}

fn build_plasmid_cloning_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "Gibson Assembly & Plasmid Cloning",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "clone_title", "Gibson Assembly ", "& Bacterial Plasmid Cloning Workflow");

    doc.add_node(
        "board_1",
        SceneNode::ParametricBrush(ParametricBrushNode {
            id: "pcr_insert_dna".to_string(),
            name: "PCR Gene Insert".to_string(),
            kind: BrushKind::DnaDoubleHelix,
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(14.0, 32.0),
                    PointMm::new(34.0, 26.0),
                    PointMm::new(54.0, 38.0),
                    PointMm::new(74.0, 32.0),
                )],
                closed: false,
            },
            style: ParametricBrushStyle::for_kind(BrushKind::DnaDoubleHelix),
        }),
    );

    add_box(&mut doc, "gibson_mix", "50 °C Gibson Assembly", BasicShapeKind::RoundedBox, 16.0, 56.0, 46.0, 18.0, "#DBEAFE", "#1D3557", "#0F172A");
    add_box(&mut doc, "transform_box", "E. coli Transformation", BasicShapeKind::RoundedBox, 76.0, 56.0, 44.0, 18.0, "#CCFBF1", "#0F766E", "#134E4A");
    add_box(&mut doc, "colony_seq", "Sanger / Nanopore QC", BasicShapeKind::RoundedBox, 132.0, 56.0, 40.0, 18.0, "#2A9D8F", "#1D3557", "#FFFFFF");

    add_conn(&mut doc, "cl_1", "gibson_mix", AnchorPort::Right, "transform_box", AnchorPort::Left, Some("20 bp overlap"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "cl_2", "transform_box", AnchorPort::Right, "colony_seq", AnchorPort::Left, Some("AmpR"), false, ArrowheadKind::ActivationArrow, None);
    add_simple_table(
        &mut doc,
        "cloning_qc_tbl",
        88.0,
        22.0,
        vec![30.0, 24.0, 24.0],
        &["Component", "Size", "Ratio"],
        &[&["Vector pET28a", "5.4 kb", "50 ng"], &["GOI Insert", "1.2 kb", "3:1 molar"]],
    );
    doc
}

fn build_mapk_erk_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "RTK-RAS-RAF-MEK-ERK Signaling",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "mapk_title", "RTK–RAS–RAF–MEK–ERK ", "Phosphorylation Cascade");

    let mem_path = BezierPath {
        segments: vec![CubicSegment::new(
            PointMm::new(14.0, 30.0),
            PointMm::new(62.0, 26.0),
            PointMm::new(118.0, 34.0),
            PointMm::new(166.0, 30.0),
        )],
        closed: false,
    };
    let rtk = snap_protein_on_path("egfr_rtk", "EGFR RTK", ProteinKind::ReceptorTyrosineKinase, "mapk_mem", &mem_path, 0.25, "#E76F51", "#F4A261");
    doc.add_node("board_1", SceneNode::Membrane(MembraneNode { id: "mapk_mem".to_string(), path: mem_path, style: BilayerStyle::default() }));
    doc.add_node("board_1", SceneNode::Protein(rtk));

    add_box(&mut doc, "ras_box", "RAS-GTP", BasicShapeKind::Ellipse, 40.0, 52.0, 26.0, 14.0, "#FEF3C7", "#B45309", "#78350F");
    add_box(&mut doc, "raf_box", "BRAF", BasicShapeKind::RoundedBox, 78.0, 52.0, 24.0, 14.0, "#DBEAFE", "#1D4ED8", "#1E3A8A");
    add_box(&mut doc, "mek_box", "MEK1/2", BasicShapeKind::RoundedBox, 114.0, 52.0, 24.0, 14.0, "#CCFBF1", "#0F766E", "#134E4A");
    add_box(&mut doc, "erk_box", "ERK1/2", BasicShapeKind::RoundedBox, 114.0, 82.0, 26.0, 14.0, "#2A9D8F", "#1D3557", "#FFFFFF");
    add_box(&mut doc, "nuc_tf", "c-Fos / MYC", BasicShapeKind::RoundedBox, 148.0, 82.0, 26.0, 14.0, "#6D597A", "#1D3557", "#FFFFFF");

    add_conn(&mut doc, "m_c1", "egfr_rtk", AnchorPort::Bottom, "ras_box", AnchorPort::Top, Some("GRB2/SOS"), false, ArrowheadKind::ActivationArrow, Some(PtmBadge::Phosphorylation));
    add_conn(&mut doc, "m_c2", "ras_box", AnchorPort::Right, "raf_box", AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "m_c3", "raf_box", AnchorPort::Right, "mek_box", AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, Some(PtmBadge::Phosphorylation));
    add_conn(&mut doc, "m_c4", "mek_box", AnchorPort::Bottom, "erk_box", AnchorPort::Top, None, false, ArrowheadKind::ActivationArrow, Some(PtmBadge::Phosphorylation));
    add_conn(&mut doc, "m_c5", "erk_box", AnchorPort::Right, "nuc_tf", AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, None);
    doc
}

fn build_jak_stat_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "Cytokine JAK-STAT Signaling",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "jak_title", "Cytokine JAK–STAT3 ", "Nuclear Translocation Pathway");

    let mem_path = BezierPath {
        segments: vec![CubicSegment::new(
            PointMm::new(16.0, 32.0),
            PointMm::new(64.0, 28.0),
            PointMm::new(116.0, 36.0),
            PointMm::new(164.0, 32.0),
        )],
        closed: false,
    };
    let rec = snap_protein_on_path("il6r_dimer", "IL-6R / gp130", ProteinKind::ReceptorTyrosineKinase, "jak_mem", &mem_path, 0.5, "#457B9D", "#2A9D8F");
    doc.add_node("board_1", SceneNode::Membrane(MembraneNode { id: "jak_mem".to_string(), path: mem_path, style: BilayerStyle::default() }));
    doc.add_node("board_1", SceneNode::Protein(rec));

    add_box(&mut doc, "jak_kinase", "JAK1 / JAK2", BasicShapeKind::RoundedBox, 68.0, 52.0, 44.0, 14.0, "#FEF3C7", "#B45309", "#78350F");
    add_box(&mut doc, "stat3_dimer", "p-STAT3 Homodimer", BasicShapeKind::RoundedBox, 64.0, 74.0, 52.0, 14.0, "#2A9D8F", "#1D3557", "#FFFFFF");
    doc.add_node(
        "board_1",
        SceneNode::ParametricBrush(ParametricBrushNode {
            id: "stat_target_dna".to_string(),
            name: "GAS Promoter dsDNA".to_string(),
            kind: BrushKind::DnaDoubleHelix,
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(26.0, 102.0),
                    PointMm::new(68.0, 96.0),
                    PointMm::new(112.0, 108.0),
                    PointMm::new(154.0, 102.0),
                )],
                closed: false,
            },
            style: ParametricBrushStyle::for_kind(BrushKind::DnaDoubleHelix),
        }),
    );

    add_conn(&mut doc, "jk_1", "il6r_dimer", AnchorPort::Bottom, "jak_kinase", AnchorPort::Top, None, false, ArrowheadKind::ActivationArrow, Some(PtmBadge::Phosphorylation));
    add_conn(&mut doc, "jk_2", "jak_kinase", AnchorPort::Bottom, "stat3_dimer", AnchorPort::Top, Some("Y705-P"), false, ArrowheadKind::ActivationArrow, Some(PtmBadge::Phosphorylation));
    add_conn(&mut doc, "jk_3", "stat3_dimer", AnchorPort::Bottom, "stat_target_dna", AnchorPort::Top, Some("Nuclear import"), true, ArrowheadKind::ActivationArrow, None);
    doc
}

fn build_bbb_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "Blood-Brain Barrier Transport",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "bbb_title", "Blood-Brain Barrier (BBB) ", "Transcytosis & Efflux");

    doc.add_node(
        "board_1",
        SceneNode::ParametricBrush(ParametricBrushNode {
            id: "bbb_endothelium".to_string(),
            name: "Brain Microvascular Endothelium".to_string(),
            kind: BrushKind::CellLayer,
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(14.0, 48.0),
                    PointMm::new(62.0, 44.0),
                    PointMm::new(118.0, 52.0),
                    PointMm::new(166.0, 48.0),
                )],
                closed: false,
            },
            style: ParametricBrushStyle::for_kind(BrushKind::CellLayer),
        }),
    );

    add_box(&mut doc, "bbb_lumen", "Blood Lumen (Transferrin-mAb)", BasicShapeKind::RoundedBox, 18.0, 18.0, 68.0, 15.0, "#FEE2E2", "#B91C1C", "#7F1D1D");
    add_box(&mut doc, "bbb_pgp", "P-gp Efflux Pump", BasicShapeKind::RoundedBox, 114.0, 18.0, 46.0, 15.0, "#FEF3C7", "#B45309", "#78350F");
    add_box(&mut doc, "bbb_pericyte", "Pericyte & Basal Lamina", BasicShapeKind::RoundedBox, 18.0, 74.0, 56.0, 15.0, "#DBEAFE", "#1D4ED8", "#1E3A8A");
    add_box(&mut doc, "bbb_astrocyte", "Astrocyte Endfeet (Brain Parenchyma)", BasicShapeKind::RoundedBox, 88.0, 74.0, 78.0, 15.0, "#CCFBF1", "#0F766E", "#134E4A");

    add_conn(&mut doc, "bbb_c1", "bbb_lumen", AnchorPort::Bottom, "bbb_pericyte", AnchorPort::Top, Some("TfR Transcytosis"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "bbb_c2", "bbb_astrocyte", AnchorPort::Top, "bbb_pgp", AnchorPort::Bottom, Some("Small-mol efflux"), true, ArrowheadKind::InhibitionTBar, None);
    doc
}

fn build_axon_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "Myelinated Axon Saltatory Conduction",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "axon_title", "Myelinated Axon ", "Nodes of Ranvier & Saltatory Conduction");

    let axon_path = BezierPath {
        segments: vec![CubicSegment::new(
            PointMm::new(12.0, 54.0),
            PointMm::new(62.0, 54.0),
            PointMm::new(118.0, 54.0),
            PointMm::new(168.0, 54.0),
        )],
        closed: false,
    };
    let nav1 = snap_protein_on_path("nav_node1", "Nav1.6", ProteinKind::IonChannel, "axon_mem", &axon_path, 0.34, "#E76F51", "#F4A261");
    let kv1 = snap_protein_on_path("kv_node2", "Kv1.2", ProteinKind::IonChannel, "axon_mem", &axon_path, 0.66, "#457B9D", "#2A9D8F");

    doc.add_node("board_1", SceneNode::Membrane(MembraneNode { id: "axon_mem".to_string(), path: axon_path, style: BilayerStyle::default() }));
    doc.add_node("board_1", SceneNode::Protein(nav1));
    doc.add_node("board_1", SceneNode::Protein(kv1));

    add_box(&mut doc, "myelin_1", "Myelin Sheath", BasicShapeKind::RoundedBox, 16.0, 32.0, 38.0, 12.0, "#E0E7FF", "#4338CA", "#1E1B4B");
    add_box(&mut doc, "myelin_2", "Myelin Sheath", BasicShapeKind::RoundedBox, 72.0, 32.0, 36.0, 12.0, "#E0E7FF", "#4338CA", "#1E1B4B");
    add_box(&mut doc, "myelin_3", "Myelin Sheath", BasicShapeKind::RoundedBox, 126.0, 32.0, 38.0, 12.0, "#E0E7FF", "#4338CA", "#1E1B4B");

    add_conn(&mut doc, "saltatory_hop", "nav_node1", AnchorPort::Top, "kv_node2", AnchorPort::Top, Some("Saltatory Depolarization (+40 mV)"), true, ArrowheadKind::ActivationArrow, None);
    add_simple_table(
        &mut doc,
        "axon_metrics",
        18.0,
        82.0,
        vec![34.0, 26.0, 26.0],
        &["Phase", "Vm (mV)", "Dominant Ion"],
        &[
            &["Resting", "-70 mV", "K+ leak"],
            &["Depolarization", "+40 mV", "Na+ influx"],
            &["Repolarization", "-80 mV", "K+ efflux"],
        ],
    );
    doc
}

fn build_apoptosis_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "Intrinsic & Extrinsic Apoptosis Pathway",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "apop_title", "Apoptosis Cascade ", "(Extrinsic Death Receptor & Intrinsic Mitochondrial)");

    add_box(&mut doc, "fas_rec", "Fas / TRAIL Receptor", BasicShapeKind::RoundedBox, 16.0, 22.0, 48.0, 16.0, "#FEE2E2", "#B91C1C", "#7F1D1D");
    add_box(&mut doc, "casp8", "Caspase-8", BasicShapeKind::RoundedBox, 24.0, 50.0, 34.0, 14.0, "#FDBA74", "#C2410C", "#431407");
    add_box(&mut doc, "mito_bax", "Mitochondria (BAX/BAK)", BasicShapeKind::Ellipse, 108.0, 20.0, 56.0, 20.0, "#FEF3C7", "#B45309", "#78350F");
    add_box(&mut doc, "apoptosome", "Cyt c / Apaf-1 / Casp-9", BasicShapeKind::RoundedBox, 106.0, 50.0, 58.0, 14.0, "#DBEAFE", "#1D4ED8", "#1E3A8A");
    add_box(&mut doc, "casp37", "Executioner Caspase-3 / 7", BasicShapeKind::RoundedBox, 58.0, 76.0, 64.0, 15.0, "#E76F51", "#1D3557", "#FFFFFF");
    add_box(&mut doc, "dna_frag", "PARP Cleavage & DNA Fragmentation", BasicShapeKind::RoundedBox, 46.0, 98.0, 88.0, 14.0, "#1D3557", "#0F172A", "#FFFFFF");

    add_conn(&mut doc, "ap_1", "fas_rec", AnchorPort::Bottom, "casp8", AnchorPort::Top, Some("DISC"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "ap_2", "casp8", AnchorPort::Right, "mito_bax", AnchorPort::Left, Some("tBID"), true, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "ap_3", "mito_bax", AnchorPort::Bottom, "apoptosome", AnchorPort::Top, Some("Cyt c release"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "ap_4", "casp8", AnchorPort::Bottom, "casp37", AnchorPort::TopLeft, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "ap_5", "apoptosome", AnchorPort::Bottom, "casp37", AnchorPort::TopRight, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "ap_6", "casp37", AnchorPort::Bottom, "dna_frag", AnchorPort::Top, None, false, ArrowheadKind::ActivationArrow, None);
    doc
}

fn build_western_blot_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "Western Blot Immunodetection Workflow",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "wb_title", "Western Blot ", "Electrophoresis, Transfer & Chemiluminescence");

    let stages = [
        ("wb_lysis", "1. RIPA Lysis + BCA", "#E2E8F0", "#0F172A"),
        ("wb_page", "2. SDS-PAGE Gel", "#DBEAFE", "#1E3A8A"),
        ("wb_xfer", "3. PVDF Transfer", "#CCFBF1", "#134E4A"),
        ("wb_probe", "4. 1° / 2°-HRP Probe", "#FEF3C7", "#78350F"),
        ("wb_ecl", "5. ECL Densitometry", "#2A9D8F", "#FFFFFF"),
    ];
    for (i, (id, title, fill, fg)) in stages.iter().enumerate() {
        let x = 8.0 + i as f64 * 33.5;
        add_box(&mut doc, id, title, BasicShapeKind::RoundedBox, x, 24.0, 29.5, 22.0, fill, "#1D3557", fg);
        if i > 0 {
            add_conn(&mut doc, &format!("wb_c{}", i), stages[i - 1].0, AnchorPort::Right, id, AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, None);
        }
    }

    let mut pri_ab = AntibodyNode::default_igg("wb_primary", PointMm::new(34.0, 78.0));
    pri_ab.label = "1° Anti-pERK".to_string();
    pri_ab.scale = 0.85;
    doc.add_node("board_1", SceneNode::Antibody(pri_ab));

    add_simple_table(
        &mut doc,
        "wb_bands_tbl",
        74.0,
        62.0,
        vec![30.0, 22.0, 24.0, 22.0],
        &["Target Band", "MW (kDa)", "Control", "Treated"],
        &[
            &["p-ERK1/2", "42 / 44", "1.00", "3.85"],
            &["Total ERK", "42 / 44", "1.00", "1.04"],
            &["β-Actin", "42", "1.00", "0.99"],
        ],
    );
    doc
}

fn build_qpcr_rnaseq_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "RNA-Seq & RT-qPCR Transcriptomics Pipeline",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "rna_title", "Transcriptomics Pipeline ", "(RNA-Seq Discovery & RT-qPCR Validation)");

    doc.add_node(
        "board_1",
        SceneNode::ParametricBrush(ParametricBrushNode {
            id: "rna_extract_brush".to_string(),
            name: "Total RNA (RIN > 9)".to_string(),
            kind: BrushKind::RnaPolypeptide,
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(14.0, 32.0),
                    PointMm::new(32.0, 24.0),
                    PointMm::new(50.0, 40.0),
                    PointMm::new(68.0, 32.0),
                )],
                closed: false,
            },
            style: ParametricBrushStyle::for_kind(BrushKind::RnaPolypeptide),
        }),
    );

    add_box(&mut doc, "rt_cdna", "Reverse Transcription (cDNA)", BasicShapeKind::RoundedBox, 14.0, 56.0, 50.0, 16.0, "#DBEAFE", "#1D4ED8", "#1E3A8A");
    add_box(&mut doc, "rnaseq_lib", "Illumina RNA-Seq (DESeq2)", BasicShapeKind::RoundedBox, 82.0, 44.0, 52.0, 16.0, "#2A9D8F", "#1D3557", "#FFFFFF");
    add_box(&mut doc, "qpcr_val", "SYBR RT-qPCR (2⁻ΔΔCt)", BasicShapeKind::RoundedBox, 82.0, 70.0, 52.0, 16.0, "#457B9D", "#1D3557", "#FFFFFF");

    add_conn(&mut doc, "rna_c1", "rt_cdna", AnchorPort::Right, "rnaseq_lib", AnchorPort::Left, Some("Poly-A"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "rna_c2", "rt_cdna", AnchorPort::Right, "qpcr_val", AnchorPort::Left, Some("Gene primers"), false, ArrowheadKind::ActivationArrow, None);
    add_simple_table(
        &mut doc,
        "deg_table",
        92.0,
        18.0,
        vec![24.0, 24.0, 24.0],
        &["Gene", "log2FC", "padj"],
        &[&["ISG15", "+4.12", "1.2e-9"], &["MYC", "-2.35", "3.4e-6"]],
    );
    doc
}

fn build_oxphos_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "Mitochondrial Electron Transport Chain",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "oxphos_title", "Mitochondrial OXPHOS ", "Complexes I–IV & ATP Synthase");

    let imm_path = BezierPath {
        segments: vec![CubicSegment::new(
            PointMm::new(12.0, 56.0),
            PointMm::new(62.0, 50.0),
            PointMm::new(118.0, 62.0),
            PointMm::new(168.0, 56.0),
        )],
        closed: false,
    };
    let c1 = snap_protein_on_path("etc_c1", "Complex I", ProteinKind::Gpcr, "imm_bilayer", &imm_path, 0.16, "#2A9D8F", "#1D3557");
    let c3 = snap_protein_on_path("etc_c3", "Complex III", ProteinKind::IonChannel, "imm_bilayer", &imm_path, 0.42, "#457B9D", "#2A9D8F");
    let c4 = snap_protein_on_path("etc_c4", "Complex IV", ProteinKind::IonChannel, "imm_bilayer", &imm_path, 0.65, "#E76F51", "#F4A261");
    let c5 = snap_protein_on_path("etc_c5", "ATP Synthase", ProteinKind::ReceptorTyrosineKinase, "imm_bilayer", &imm_path, 0.86, "#E9C46A", "#B45309");

    doc.add_node("board_1", SceneNode::Membrane(MembraneNode { id: "imm_bilayer".to_string(), path: imm_path, style: BilayerStyle::default() }));
    doc.add_node("board_1", SceneNode::Protein(c1));
    doc.add_node("board_1", SceneNode::Protein(c3));
    doc.add_node("board_1", SceneNode::Protein(c4));
    doc.add_node("board_1", SceneNode::Protein(c5));

    add_box(&mut doc, "ims_hplus", "Intermembrane Space (High [H+])", BasicShapeKind::RoundedBox, 46.0, 20.0, 88.0, 14.0, "#FEF3C7", "#B45309", "#78350F");
    add_box(&mut doc, "nadh_in", "NADH → NAD+", BasicShapeKind::RoundedBox, 14.0, 86.0, 38.0, 14.0, "#DBEAFE", "#1D4ED8", "#1E3A8A");
    add_box(&mut doc, "atp_out", "ADP + Pi → ATP", BasicShapeKind::RoundedBox, 126.0, 86.0, 42.0, 14.0, "#2A9D8F", "#1D3557", "#FFFFFF");

    add_conn(&mut doc, "ox_1", "nadh_in", AnchorPort::Top, "etc_c1", AnchorPort::Bottom, Some("2e-"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "ox_2", "etc_c1", AnchorPort::Top, "ims_hplus", AnchorPort::BottomLeft, Some("4H+"), true, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "ox_3", "etc_c4", AnchorPort::Top, "ims_hplus", AnchorPort::BottomRight, Some("2H+"), true, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "ox_4", "ims_hplus", AnchorPort::Right, "etc_c5", AnchorPort::Top, Some("H+ motive"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "ox_5", "etc_c5", AnchorPort::Bottom, "atp_out", AnchorPort::Top, None, false, ArrowheadKind::ActivationArrow, None);
    doc
}

fn build_consort_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new(
        "Clinical Study CONSORT Flow Diagram",
        JournalPreset::NatureDoubleCol,
    );
    add_title(&mut doc, "consort_title", "CONSORT 2025 ", "Randomized Controlled Trial Flow Diagram");

    add_box(&mut doc, "c_assessed", "Assessed for Eligibility (n = 240)", BasicShapeKind::RoundedBox, 44.0, 18.0, 74.0, 14.0, "#DBEAFE", "#1D4ED8", "#1E3A8A");
    add_box(&mut doc, "c_excluded", "Excluded (n = 40)", BasicShapeKind::RoundedBox, 130.0, 18.0, 42.0, 14.0, "#FEE2E2", "#B91C1C", "#7F1D1D");
    add_box(&mut doc, "c_random", "Randomized 1:1 (n = 200)", BasicShapeKind::RoundedBox, 50.0, 42.0, 62.0, 14.0, "#E0E7FF", "#4338CA", "#1E1B4B");
    add_box(&mut doc, "c_arm_tx", "Treatment Arm (n = 100)", BasicShapeKind::RoundedBox, 16.0, 68.0, 58.0, 14.0, "#CCFBF1", "#0F766E", "#134E4A");
    add_box(&mut doc, "c_arm_pl", "Placebo Arm (n = 100)", BasicShapeKind::RoundedBox, 94.0, 68.0, 58.0, 14.0, "#E2E8F0", "#475569", "#0F172A");
    add_box(&mut doc, "c_anal_tx", "Analyzed ITT (n = 96)", BasicShapeKind::RoundedBox, 16.0, 94.0, 58.0, 14.0, "#2A9D8F", "#1D3557", "#FFFFFF");
    add_box(&mut doc, "c_anal_pl", "Analyzed ITT (n = 95)", BasicShapeKind::RoundedBox, 94.0, 94.0, 58.0, 14.0, "#457B9D", "#1D3557", "#FFFFFF");

    add_conn(&mut doc, "cs_1", "c_assessed", AnchorPort::Right, "c_excluded", AnchorPort::Left, None, true, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "cs_2", "c_assessed", AnchorPort::Bottom, "c_random", AnchorPort::Top, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "cs_3", "c_random", AnchorPort::BottomLeft, "c_arm_tx", AnchorPort::Top, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "cs_4", "c_random", AnchorPort::BottomRight, "c_arm_pl", AnchorPort::Top, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "cs_5", "c_arm_tx", AnchorPort::Bottom, "c_anal_tx", AnchorPort::Top, Some("4 lost"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "cs_6", "c_arm_pl", AnchorPort::Bottom, "c_anal_pl", AnchorPort::Top, Some("5 lost"), false, ArrowheadKind::ActivationArrow, None);
    doc
}

fn build_graphical_abstract_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new("3-Panel Graphical Abstract", JournalPreset::NatureDoubleCol);
    add_title(&mut doc, "ga_title", "Graphical Abstract ", "Pathway Discovery to Therapeutic Validation");
    add_box(&mut doc, "ga_p1", "A. Disease Context", BasicShapeKind::RoundedBox, 10.0, 22.0, 50.0, 88.0, "#F8FAFC", "#CBD5E1", "#1D3557");
    add_box(&mut doc, "ga_p2", "B. Molecular Mechanism", BasicShapeKind::RoundedBox, 66.0, 22.0, 52.0, 88.0, "#F0FDFA", "#2A9D8F", "#134E4A");
    add_box(&mut doc, "ga_p3", "C. In Vivo Outcome", BasicShapeKind::RoundedBox, 124.0, 22.0, 48.0, 88.0, "#EFF6FF", "#1A73E8", "#1E3A8A");
    add_box(&mut doc, "ga_node1", "Aberrant Signaling", BasicShapeKind::RoundedBox, 16.0, 62.0, 38.0, 16.0, "#FEE2E2", "#B91C1C", "#7F1D1D");
    add_box(&mut doc, "ga_node2", "Small-Molecule Modulator", BasicShapeKind::RoundedBox, 72.0, 62.0, 40.0, 16.0, "#2A9D8F", "#1D3557", "#FFFFFF");
    add_box(&mut doc, "ga_node3", "Tumor Regression", BasicShapeKind::RoundedBox, 130.0, 62.0, 36.0, 16.0, "#1A73E8", "#1D3557", "#FFFFFF");
    add_conn(&mut doc, "ga_c1", "ga_node1", AnchorPort::Right, "ga_node2", AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "ga_c2", "ga_node2", AnchorPort::Right, "ga_node3", AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, None);
    doc
}

fn build_scrnaseq_spatial_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new("scRNA-Seq & Spatial Transcriptomics", JournalPreset::NatureDoubleCol);
    add_title(&mut doc, "sc_title", "Single-Cell & Spatial Omics ", "Droplet Barcoding vs Spatial Capture");
    add_box(&mut doc, "sc_tissue", "Biopsy Tissue", BasicShapeKind::RoundedBox, 10.0, 48.0, 34.0, 18.0, "#FEF3C7", "#B45309", "#78350F");
    add_box(&mut doc, "sc_10x", "10x scRNA-Seq (GEMs)", BasicShapeKind::RoundedBox, 58.0, 26.0, 48.0, 18.0, "#CCFBF1", "#0F766E", "#134E4A");
    add_box(&mut doc, "sc_visium", "Spatial Grid Capture", BasicShapeKind::RoundedBox, 58.0, 68.0, 48.0, 18.0, "#DBEAFE", "#1D4ED8", "#1E3A8A");
    add_box(&mut doc, "sc_umap", "Integrated UMAP & Cell States", BasicShapeKind::RoundedBox, 120.0, 46.0, 52.0, 22.0, "#2A9D8F", "#1D3557", "#FFFFFF");
    add_conn(&mut doc, "sc_c1", "sc_tissue", AnchorPort::TopRight, "sc_10x", AnchorPort::Left, Some("Dissociate"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "sc_c2", "sc_tissue", AnchorPort::BottomRight, "sc_visium", AnchorPort::Left, Some("Cryosection"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "sc_c3", "sc_10x", AnchorPort::Right, "sc_umap", AnchorPort::TopLeft, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "sc_c4", "sc_visium", AnchorPort::Right, "sc_umap", AnchorPort::BottomLeft, None, false, ArrowheadKind::ActivationArrow, None);
    add_simple_table(&mut doc, "sc_tbl", 118.0, 80.0, vec![28.0, 26.0], &["Cluster", "Marker"], &[&["CD8+ Tex", "PDCD1"], &["TAM M2", "CD163"]]);
    doc
}

fn build_protac_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new("PROTAC Targeted Protein Degradation", JournalPreset::NatureDoubleCol);
    add_title(&mut doc, "pr_title", "PROTAC Ternary Complex ", "Ubiquitin-Proteasome Targeted Degradation");
    add_box(&mut doc, "pr_poi", "Target Protein (POI)", BasicShapeKind::Ellipse, 14.0, 38.0, 36.0, 24.0, "#E76F51", "#7F1D1D", "#FFFFFF");
    add_box(&mut doc, "pr_linker", "PROTAC Linker", BasicShapeKind::RoundedBox, 58.0, 44.0, 30.0, 12.0, "#E9C46A", "#92400E", "#1D3557");
    add_box(&mut doc, "pr_e3", "E3 Ligase (CRBN/VHL)", BasicShapeKind::Ellipse, 96.0, 38.0, 42.0, 24.0, "#457B9D", "#1D3557", "#FFFFFF");
    add_box(&mut doc, "pr_ub", "Poly-Ubiquitination (K48)", BasicShapeKind::RoundedBox, 40.0, 78.0, 52.0, 16.0, "#CCFBF1", "#0F766E", "#134E4A");
    add_box(&mut doc, "pr_prot", "26S Proteasome Cleavage", BasicShapeKind::RoundedBox, 112.0, 78.0, 54.0, 16.0, "#1D3557", "#0F172A", "#FFFFFF");
    add_conn(&mut doc, "pr_c1", "pr_poi", AnchorPort::Right, "pr_linker", AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "pr_c2", "pr_linker", AnchorPort::Right, "pr_e3", AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "pr_c3", "pr_e3", AnchorPort::Bottom, "pr_ub", AnchorPort::Top, Some("Ub transfer"), false, ArrowheadKind::ActivationArrow, Some(PtmBadge::Ubiquitination));
    add_conn(&mut doc, "pr_c4", "pr_ub", AnchorPort::Right, "pr_prot", AnchorPort::Left, Some("Degrade"), false, ArrowheadKind::ActivationArrow, None);
    doc
}

fn build_organ_chip_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new("Organ-on-a-Chip Microfluidic Device", JournalPreset::NatureDoubleCol);
    add_title(&mut doc, "oc_title", "Organ-on-a-Chip ", "Dual-Channel Microfluidic Barrier");
    add_box(&mut doc, "oc_upper", "Apical Air / Media Channel", BasicShapeKind::RoundedBox, 16.0, 24.0, 148.0, 24.0, "#E0F2FE", "#0284C7", "#0C4A6E");
    add_box(&mut doc, "oc_lower", "Basolateral Vascular Channel", BasicShapeKind::RoundedBox, 16.0, 74.0, 148.0, 24.0, "#FFE4E6", "#E11D48", "#881337");
    doc.add_node(
        "board_1",
        SceneNode::ParametricBrush(ParametricBrushNode {
            id: "oc_cells".to_string(),
            name: "Epithelial Barrier".to_string(),
            kind: BrushKind::CellLayer,
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(22.0, 56.0),
                    PointMm::new(66.0, 56.0),
                    PointMm::new(114.0, 56.0),
                    PointMm::new(158.0, 56.0),
                )],
                closed: false,
            },
            style: ParametricBrushStyle::for_kind(BrushKind::CellLayer),
        }),
    );
    add_label(&mut doc, "oc_lbl", 60.0, 104.0, "Porous PDMS Membrane · Laminar Shear Flow", "#475569", 7.0, true);
    doc
}

fn build_mouse_dosing_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new("In Vivo Mouse Dosing & PK Schedule", JournalPreset::NatureDoubleCol);
    add_title(&mut doc, "md_title", "In Vivo Dosing & PK Schedule ", "(n = 10 / arm · Q3D Regimen)");
    add_box(&mut doc, "md_d0", "Day 0: Implant", BasicShapeKind::RoundedBox, 10.0, 36.0, 32.0, 16.0, "#E0E7FF", "#4338CA", "#1E1B4B");
    add_box(&mut doc, "md_d7", "Day 7: IV Dose 1", BasicShapeKind::RoundedBox, 52.0, 36.0, 34.0, 16.0, "#CCFBF1", "#0F766E", "#134E4A");
    add_box(&mut doc, "md_d14", "Day 14: PK Bleed", BasicShapeKind::RoundedBox, 96.0, 36.0, 34.0, 16.0, "#FEF3C7", "#B45309", "#78350F");
    add_box(&mut doc, "md_d28", "Day 28: Harvest", BasicShapeKind::RoundedBox, 140.0, 36.0, 32.0, 16.0, "#2A9D8F", "#1D3557", "#FFFFFF");
    add_conn(&mut doc, "md_c1", "md_d0", AnchorPort::Right, "md_d7", AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "md_c2", "md_d7", AnchorPort::Right, "md_d14", AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "md_c3", "md_d14", AnchorPort::Right, "md_d28", AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, None);
    add_simple_table(&mut doc, "md_tbl", 28.0, 72.0, vec![38.0, 36.0, 44.0], &["Arm", "Dose (mg/kg)", "Endpoint"], &[&["Vehicle", "0", "Tumor vol + FACS"], &["Drug X", "10 IV Q3D", "LC-MS PK + IHC"]]);
    doc
}

fn build_aav_vector_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new("AAV Gene Therapy Vector Map", JournalPreset::NatureDoubleCol);
    add_title(&mut doc, "aav_title", "Recombinant AAV9 Vector ", "ITR-Flanked Transgene Expression Cassette");
    add_box(&mut doc, "aav_itr1", "5' ITR", BasicShapeKind::RoundedBox, 10.0, 42.0, 18.0, 16.0, "#1D3557", "#0F172A", "#FFFFFF");
    add_box(&mut doc, "aav_prom", "CAG Promoter", BasicShapeKind::RoundedBox, 32.0, 42.0, 34.0, 16.0, "#457B9D", "#1D3557", "#FFFFFF");
    add_box(&mut doc, "aav_goi", "Therapeutic Transgene", BasicShapeKind::RoundedBox, 70.0, 42.0, 48.0, 16.0, "#2A9D8F", "#1D3557", "#FFFFFF");
    add_box(&mut doc, "aav_wpre", "WPRE + pA", BasicShapeKind::RoundedBox, 122.0, 42.0, 28.0, 16.0, "#E9C46A", "#92400E", "#1D3557");
    add_box(&mut doc, "aav_itr2", "3' ITR", BasicShapeKind::RoundedBox, 154.0, 42.0, 18.0, 16.0, "#1D3557", "#0F172A", "#FFFFFF");
    add_conn(&mut doc, "aav_c1", "aav_itr1", AnchorPort::Right, "aav_prom", AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "aav_c2", "aav_prom", AnchorPort::Right, "aav_goi", AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "aav_c3", "aav_goi", AnchorPort::Right, "aav_wpre", AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "aav_c4", "aav_wpre", AnchorPort::Right, "aav_itr2", AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, None);
    add_label(&mut doc, "aav_cap", 46.0, 74.0, "Total Payload: 4.4 kb (Within 4.7 kb AAV Packaging Limit)", "#334155", 7.5, true);
    doc
}

fn build_western_multipanel_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new("Multi-Panel Blot & Quantitation", JournalPreset::NatureDoubleCol);
    add_title(&mut doc, "wbp_title", "Figure 3 ", "p-ERK / Total ERK Immunoblot & Densitometry");
    add_box(&mut doc, "wbp_a", "A. SDS-PAGE Blot Area (Drop Gel)", BasicShapeKind::RoundedBox, 12.0, 22.0, 76.0, 46.0, "#F8FAFC", "#94A3B8", "#334155");
    add_box(&mut doc, "wbp_b", "B. Loading Control (GAPDH · 37 kDa)", BasicShapeKind::RoundedBox, 12.0, 76.0, 76.0, 30.0, "#F8FAFC", "#94A3B8", "#334155");
    add_simple_table(&mut doc, "wbp_c", 98.0, 24.0, vec![28.0, 22.0, 22.0], &["Condition", "p-ERK/ERK", "p-val"], &[&["Vehicle", "1.00 ± 0.08", "—"], &["Agonist", "3.84 ± 0.24", "<0.001"], &["+ Inhib", "1.18 ± 0.11", "0.002"]]);
    add_label(&mut doc, "wbp_note", 98.0, 82.0, "C. Normalized Band Intensity (n = 3)", "#1D3557", 7.5, true);
    doc
}

fn build_prime_editing_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new("CRISPR Prime Editing (PE3)", JournalPreset::NatureDoubleCol);
    add_title(&mut doc, "pe_title", "CRISPR Prime Editing (PE3) ", "nCas9-RT & pegRNA Flap Resolution");
    let mut dna_style = ParametricBrushStyle::for_kind(BrushKind::DnaDoubleHelix);
    dna_style.show_polarity_labels = true;
    dna_style.cleavage_fraction = Some(0.5);
    doc.add_node(
        "board_1",
        SceneNode::ParametricBrush(ParametricBrushNode {
            id: "pe_dna".to_string(),
            name: "Target Locus dsDNA".to_string(),
            kind: BrushKind::DnaDoubleHelix,
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(16.0, 56.0),
                    PointMm::new(62.0, 50.0),
                    PointMm::new(118.0, 62.0),
                    PointMm::new(164.0, 56.0),
                )],
                closed: false,
            },
            style: dna_style,
        }),
    );
    add_box(&mut doc, "pe_cas9", "nCas9 (H840A) + M-MLV RT", BasicShapeKind::RoundedBox, 56.0, 20.0, 66.0, 18.0, "#E9C46A", "#92400E", "#1D3557");
    add_box(&mut doc, "pe_flap", "3' Flap Equilibration → Precise Edit", BasicShapeKind::RoundedBox, 52.0, 86.0, 74.0, 16.0, "#2A9D8F", "#1D3557", "#FFFFFF");
    add_conn(&mut doc, "pe_c1", "pe_cas9", AnchorPort::Bottom, "pe_flap", AnchorPort::Top, Some("pegRNA RT"), true, ArrowheadKind::ActivationArrow, None);
    doc
}

fn build_autophagy_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new("Autophagy & Lysosomal Degradation", JournalPreset::NatureDoubleCol);
    add_title(&mut doc, "au_title", "Macroautophagy ", "Autophagosome Closure & Lysosomal Fusion");
    doc.add_node(
        "board_1",
        SceneNode::Membrane(MembraneNode {
            id: "au_vesicle".to_string(),
            path: crate::bilayer::build_closed_vesicle_path(PointMm::new(82.0, 62.0), 22.0, 17.0),
            style: BilayerStyle::default(),
        }),
    );
    add_box(&mut doc, "au_init", "ULK1 / Beclin-1 Phagophore", BasicShapeKind::RoundedBox, 10.0, 54.0, 40.0, 16.0, "#DBEAFE", "#1D4ED8", "#1E3A8A");
    add_box(&mut doc, "au_lyso", "Autolysosome (Cathepsins)", BasicShapeKind::Ellipse, 124.0, 48.0, 46.0, 28.0, "#E76F51", "#7F1D1D", "#FFFFFF");
    add_conn(&mut doc, "au_c1", "au_init", AnchorPort::Right, "au_vesicle", AnchorPort::Left, Some("LC3-II"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "au_c2", "au_vesicle", AnchorPort::Right, "au_lyso", AnchorPort::Left, Some("STX17"), false, ArrowheadKind::ActivationArrow, None);
    doc
}

fn build_pd1_blockade_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new("PD-1 / CTLA-4 Checkpoint Blockade", JournalPreset::NatureDoubleCol);
    add_title(&mut doc, "pd1_title", "Immune Checkpoint Blockade ", "Anti-PD-1 Restores CD8+ T-Cell Lysis");
    let t_mem = BezierPath { segments: vec![CubicSegment::new(PointMm::new(14.0, 38.0), PointMm::new(66.0, 44.0), PointMm::new(116.0, 44.0), PointMm::new(166.0, 38.0))], closed: false };
    let tum_mem = BezierPath { segments: vec![CubicSegment::new(PointMm::new(14.0, 88.0), PointMm::new(66.0, 82.0), PointMm::new(116.0, 82.0), PointMm::new(166.0, 88.0))], closed: false };
    let mut pd1 = snap_protein_on_path("pd1_rec", "PD-1 (CD279)", ProteinKind::ReceptorTyrosineKinase, "tcell_mem", &t_mem, 0.36, "#2A9D8F", "#1D3557");
    pd1.state = crate::bilayer::ProteinState::LigandBound;
    let pdl1 = snap_protein_on_path("pdl1_lig", "PD-L1", ProteinKind::Gpcr, "tumor_mem", &tum_mem, 0.36, "#E76F51", "#F4A261");
    doc.add_node("board_1", SceneNode::Membrane(MembraneNode { id: "tcell_mem".to_string(), path: t_mem, style: BilayerStyle::default() }));
    doc.add_node("board_1", SceneNode::Membrane(MembraneNode { id: "tumor_mem".to_string(), path: tum_mem, style: BilayerStyle::default() }));
    doc.add_node("board_1", SceneNode::Protein(pd1));
    doc.add_node("board_1", SceneNode::Protein(pdl1));
    doc.add_node("board_1", SceneNode::Antibody(AntibodyNode::default_igg("anti_pd1_mab", PointMm::new(112.0, 62.0))));
    add_conn(&mut doc, "pd1_blk", "anti_pd1_mab", AnchorPort::Left, "pd1_rec", AnchorPort::Right, Some("Blockade"), false, ArrowheadKind::InhibitionTBar, None);
    doc
}

fn build_bispecific_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new("Bispecific T-Cell Engager (BiTE)", JournalPreset::NatureDoubleCol);
    add_title(&mut doc, "bi_title", "Bispecific T-Cell Engager ", "CD3 × TAA Cytolytic Bridge");
    add_box(&mut doc, "bi_tcell", "CD3+ Cytotoxic T Cell", BasicShapeKind::Ellipse, 14.0, 42.0, 46.0, 34.0, "#DBEAFE", "#1D4ED8", "#1E3A8A");
    add_box(&mut doc, "bi_tumor", "TAA+ Tumor Cell", BasicShapeKind::Ellipse, 122.0, 42.0, 46.0, 34.0, "#FEE2E2", "#B91C1C", "#7F1D1D");
    doc.add_node("board_1", SceneNode::Antibody(AntibodyNode::default_igg("bite_ab", PointMm::new(91.0, 58.0))));
    add_conn(&mut doc, "bi_c1", "bi_tcell", AnchorPort::Right, "bite_ab", AnchorPort::Left, Some("Anti-CD3"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "bi_c2", "bite_ab", AnchorPort::Right, "bi_tumor", AnchorPort::Left, Some("Anti-TAA"), false, ArrowheadKind::ActivationArrow, None);
    doc
}

fn build_ferroptosis_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new("Ferroptosis & Lipid Peroxidation", JournalPreset::NatureDoubleCol);
    add_title(&mut doc, "fe_title", "Ferroptosis Pathway ", "System xc- / GPX4 Axis & Lipid ROS");
    let mem = BezierPath { segments: vec![CubicSegment::new(PointMm::new(14.0, 42.0), PointMm::new(66.0, 36.0), PointMm::new(116.0, 48.0), PointMm::new(166.0, 42.0))], closed: false };
    let mut xct = snap_protein_on_path("fe_xct", "System xc-", ProteinKind::IonChannel, "fe_mem", &mem, 0.28, "#457B9D", "#2A9D8F");
    xct.state = crate::bilayer::ProteinState::ChannelBlocked;
    doc.add_node("board_1", SceneNode::Membrane(MembraneNode { id: "fe_mem".to_string(), path: mem, style: BilayerStyle::default() }));
    doc.add_node("board_1", SceneNode::Protein(xct));
    add_box(&mut doc, "fe_gpx4", "GSH / GPX4 Antioxidant Defense", BasicShapeKind::RoundedBox, 26.0, 74.0, 56.0, 16.0, "#CCFBF1", "#0F766E", "#134E4A");
    add_box(&mut doc, "fe_ros", "Fe2+ Fenton Lipid Peroxidation", BasicShapeKind::RoundedBox, 104.0, 74.0, 58.0, 16.0, "#FEE2E2", "#B91C1C", "#7F1D1D");
    add_conn(&mut doc, "fe_c1", "fe_gpx4", AnchorPort::Right, "fe_ros", AnchorPort::Left, Some("Suppresses"), false, ArrowheadKind::InhibitionTBar, None);
    doc
}

fn build_inflammasome_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new("NLRP3 Inflammasome & Pyroptosis", JournalPreset::NatureDoubleCol);
    add_title(&mut doc, "inf_title", "NLRP3 Inflammasome ", "Caspase-1 Activation & Gasdermin D Pore");
    add_box(&mut doc, "inf_prime", "Signal 1: TLR4 → NF-kB Priming", BasicShapeKind::RoundedBox, 12.0, 26.0, 54.0, 16.0, "#DBEAFE", "#1D4ED8", "#1E3A8A");
    add_box(&mut doc, "inf_nlrp3", "Signal 2: NLRP3 / ASC / Casp-1", BasicShapeKind::RoundedBox, 12.0, 58.0, 54.0, 18.0, "#FEF3C7", "#B45309", "#78350F");
    add_box(&mut doc, "inf_il1b", "Mature IL-1b & IL-18 Release", BasicShapeKind::RoundedBox, 98.0, 30.0, 62.0, 16.0, "#2A9D8F", "#1D3557", "#FFFFFF");
    add_box(&mut doc, "inf_gsdmd", "GSDMD-N Lytic Pyroptosis Pore", BasicShapeKind::RoundedBox, 98.0, 68.0, 62.0, 16.0, "#E76F51", "#7F1D1D", "#FFFFFF");
    add_conn(&mut doc, "inf_c1", "inf_prime", AnchorPort::Bottom, "inf_nlrp3", AnchorPort::Top, Some("Pro-IL-1b"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "inf_c2", "inf_nlrp3", AnchorPort::Right, "inf_il1b", AnchorPort::Left, Some("Cleavage"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "inf_c3", "inf_nlrp3", AnchorPort::Right, "inf_gsdmd", AnchorPort::Left, Some("Cleavage"), false, ArrowheadKind::ActivationArrow, None);
    doc
}

fn build_viral_entry_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new("Enveloped Virus Entry & Budding", JournalPreset::NatureDoubleCol);
    add_title(&mut doc, "vir_title", "Viral Entry & Replication ", "Receptor Binding, Fusion & Budding");
    let mem = BezierPath { segments: vec![CubicSegment::new(PointMm::new(14.0, 44.0), PointMm::new(66.0, 38.0), PointMm::new(116.0, 50.0), PointMm::new(166.0, 44.0))], closed: false };
    let rec = snap_protein_on_path("vir_rec", "Host Receptor", ProteinKind::Gpcr, "vir_mem", &mem, 0.28, "#2A9D8F", "#1D3557");
    doc.add_node("board_1", SceneNode::Membrane(MembraneNode { id: "vir_mem".to_string(), path: mem, style: BilayerStyle::default() }));
    doc.add_node("board_1", SceneNode::Protein(rec));
    add_box(&mut doc, "vir_endo", "Endosomal Uncoating", BasicShapeKind::Ellipse, 32.0, 74.0, 44.0, 22.0, "#FEF3C7", "#B45309", "#78350F");
    add_box(&mut doc, "vir_rep", "RdRp Replication & Assembly", BasicShapeKind::RoundedBox, 100.0, 74.0, 62.0, 20.0, "#457B9D", "#1D3557", "#FFFFFF");
    add_conn(&mut doc, "vir_c1", "vir_rec", AnchorPort::Bottom, "vir_endo", AnchorPort::Top, Some("Fusion"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "vir_c2", "vir_endo", AnchorPort::Right, "vir_rep", AnchorPort::Left, Some("vRNA"), false, ArrowheadKind::ActivationArrow, None);
    doc
}

fn build_gut_brain_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new("Gut-Brain Microbiome Axis", JournalPreset::NatureDoubleCol);
    add_title(&mut doc, "gb_title", "Gut-Brain Microbiome Axis ", "Microbial SCFAs & Vagal Signaling");
    doc.add_node(
        "board_1",
        SceneNode::ParametricBrush(ParametricBrushNode {
            id: "gb_epithelium".to_string(),
            name: "Intestinal Epithelium".to_string(),
            kind: BrushKind::CellLayer,
            path: BezierPath {
                segments: vec![CubicSegment::new(PointMm::new(14.0, 78.0), PointMm::new(42.0, 74.0), PointMm::new(72.0, 82.0), PointMm::new(98.0, 78.0))],
                closed: false,
            },
            style: ParametricBrushStyle::for_kind(BrushKind::CellLayer),
        }),
    );
    add_box(&mut doc, "gb_micro", "Commensal Microbiota (SCFAs)", BasicShapeKind::RoundedBox, 14.0, 32.0, 64.0, 18.0, "#CCFBF1", "#0F766E", "#134E4A");
    add_box(&mut doc, "gb_cns", "CNS Microglia & Vagal Tone", BasicShapeKind::Ellipse, 112.0, 34.0, 58.0, 36.0, "#E0E7FF", "#4338CA", "#1E1B4B");
    add_conn(&mut doc, "gb_c1", "gb_micro", AnchorPort::Right, "gb_cns", AnchorPort::Left, Some("Butyrate / Vagus"), false, ArrowheadKind::ActivationArrow, None);
    doc
}

fn build_organoid_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new("iPSC to 3D Organoid Differentiation", JournalPreset::NatureDoubleCol);
    add_title(&mut doc, "org_title", "3D Organoid Differentiation ", "iPSC Expansion to Mature Organoids");
    add_box(&mut doc, "org_1", "Day 0: Human iPSCs", BasicShapeKind::RoundedBox, 10.0, 44.0, 36.0, 18.0, "#DBEAFE", "#1D4ED8", "#1E3A8A");
    add_box(&mut doc, "org_2", "Day 5: Patterning", BasicShapeKind::RoundedBox, 56.0, 44.0, 36.0, 18.0, "#FEF3C7", "#B45309", "#78350F");
    add_box(&mut doc, "org_3", "Day 14: Matrigel 3D", BasicShapeKind::RoundedBox, 102.0, 44.0, 36.0, 18.0, "#CCFBF1", "#0F766E", "#134E4A");
    add_box(&mut doc, "org_4", "Day 45: Organoid", BasicShapeKind::Ellipse, 146.0, 38.0, 28.0, 28.0, "#2A9D8F", "#1D3557", "#FFFFFF");
    add_conn(&mut doc, "org_c1", "org_1", AnchorPort::Right, "org_2", AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "org_c2", "org_2", AnchorPort::Right, "org_3", AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "org_c3", "org_3", AnchorPort::Right, "org_4", AnchorPort::Left, None, false, ArrowheadKind::ActivationArrow, None);
    doc
}

fn build_epigenetics_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new("ChIP-Seq & ATAC-Seq Epigenetics", JournalPreset::NatureDoubleCol);
    add_title(&mut doc, "epi_title", "Chromatin Profiling ", "ATAC-Seq Accessibility vs ChIP-Seq");
    doc.add_node(
        "board_1",
        SceneNode::ParametricBrush(ParametricBrushNode {
            id: "epi_dna".to_string(),
            name: "Chromatin DNA".to_string(),
            kind: BrushKind::DnaDoubleHelix,
            path: BezierPath {
                segments: vec![CubicSegment::new(PointMm::new(14.0, 34.0), PointMm::new(52.0, 28.0), PointMm::new(92.0, 40.0), PointMm::new(130.0, 34.0))],
                closed: false,
            },
            style: ParametricBrushStyle::for_kind(BrushKind::DnaDoubleHelix),
        }),
    );
    add_box(&mut doc, "epi_atac", "ATAC-Seq (Tn5 Tagmentation)", BasicShapeKind::RoundedBox, 14.0, 62.0, 56.0, 16.0, "#CCFBF1", "#0F766E", "#134E4A");
    add_box(&mut doc, "epi_chip", "ChIP-Seq (H3K27ac Pulldown)", BasicShapeKind::RoundedBox, 14.0, 88.0, 56.0, 16.0, "#DBEAFE", "#1D4ED8", "#1E3A8A");
    add_simple_table(&mut doc, "epi_tbl", 92.0, 62.0, vec![28.0, 24.0, 24.0], &["Motif", "Fold Enr.", "q-val"], &[&["CTCF", "6.4x", "1e-42"], &["AP-1", "4.1x", "2e-19"]]);
    doc
}

fn build_pkpd_template() -> BiofigDocument {
    let mut doc = BiofigDocument::new("PK/PD Exposure-Response Cascade", JournalPreset::NatureDoubleCol);
    add_title(&mut doc, "pk_title", "Translational PK/PD Model ", "Dose → Exposure → Target Occupancy → Efficacy");
    add_box(&mut doc, "pk_dose", "Oral / IV Dose", BasicShapeKind::RoundedBox, 10.0, 46.0, 32.0, 16.0, "#E0E7FF", "#4338CA", "#1E1B4B");
    add_box(&mut doc, "pk_conc", "Free Plasma Cmax / AUC", BasicShapeKind::RoundedBox, 52.0, 46.0, 38.0, 16.0, "#DBEAFE", "#1D4ED8", "#1E3A8A");
    add_box(&mut doc, "pk_ro", "Receptor Occupancy (%)", BasicShapeKind::RoundedBox, 100.0, 46.0, 36.0, 16.0, "#CCFBF1", "#0F766E", "#134E4A");
    add_box(&mut doc, "pk_pd", "Biomarker PD", BasicShapeKind::RoundedBox, 144.0, 46.0, 28.0, 16.0, "#2A9D8F", "#1D3557", "#FFFFFF");
    add_conn(&mut doc, "pk_c1", "pk_dose", AnchorPort::Right, "pk_conc", AnchorPort::Left, Some("PK"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "pk_c2", "pk_conc", AnchorPort::Right, "pk_ro", AnchorPort::Left, Some("Kd"), false, ArrowheadKind::ActivationArrow, None);
    add_conn(&mut doc, "pk_c3", "pk_ro", AnchorPort::Right, "pk_pd", AnchorPort::Left, Some("EC50"), false, ArrowheadKind::ActivationArrow, None);
    doc
}
