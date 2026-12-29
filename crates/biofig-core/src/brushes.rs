use std::f64::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::curve::{ArcLengthIndex, BezierPath};
use crate::units::PointMm;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrushKind {
    DnaDoubleHelix,
    RnaPolypeptide,
    BloodVessel,
    CellLayer,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParametricBrushStyle {
    pub primary_color: String,
    pub secondary_color: String,
    pub accent_color: String,
    pub stroke_color: String,
    pub amplitude_mm: f64,
    pub wavelength_mm: f64,
    pub radius_mm: f64,
    pub spacing_mm: f64,
    #[serde(default)]
    pub single_stranded: bool,
    #[serde(default)]
    pub show_polarity_labels: bool,
    #[serde(default)]
    pub cleavage_fraction: Option<f64>,
}

impl ParametricBrushStyle {
    pub fn for_kind(kind: BrushKind) -> Self {
        match kind {
            BrushKind::DnaDoubleHelix => Self {
                primary_color: "#1D3557".to_string(),
                secondary_color: "#2A9D8F".to_string(),
                accent_color: "#E76F51".to_string(),
                stroke_color: "#1D3557".to_string(),
                amplitude_mm: 3.4,
                wavelength_mm: 18.0,
                radius_mm: 0.75,
                spacing_mm: 2.2,
                single_stranded: false,
                show_polarity_labels: false,
                cleavage_fraction: None,
            },
            BrushKind::RnaPolypeptide => Self {
                primary_color: "#457B9D".to_string(),
                secondary_color: "#E9C46A".to_string(),
                accent_color: "#E76F51".to_string(),
                stroke_color: "#1D3557".to_string(),
                amplitude_mm: 1.5,
                wavelength_mm: 12.0,
                radius_mm: 1.6,
                spacing_mm: 3.6,
                single_stranded: true,
                show_polarity_labels: false,
                cleavage_fraction: None,
            },
            BrushKind::BloodVessel => Self {
                primary_color: "#C1121F".to_string(),
                secondary_color: "#FDE2E4".to_string(),
                accent_color: "#B2182B".to_string(),
                stroke_color: "#780000".to_string(),
                amplitude_mm: 4.5,
                wavelength_mm: 16.0,
                radius_mm: 2.1,
                spacing_mm: 7.5,
                single_stranded: false,
                show_polarity_labels: false,
                cleavage_fraction: None,
            },
            BrushKind::CellLayer => Self {
                primary_color: "#A8DADC".to_string(),
                secondary_color: "#457B9D".to_string(),
                accent_color: "#1D3557".to_string(),
                stroke_color: "#1D3557".to_string(),
                amplitude_mm: 4.2,
                wavelength_mm: 10.0,
                radius_mm: 1.6,
                spacing_mm: 7.8,
                single_stranded: false,
                show_polarity_labels: false,
                cleavage_fraction: None,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParametricBrushNode {
    pub id: String,
    pub name: String,
    pub kind: BrushKind,
    pub path: BezierPath,
    pub style: ParametricBrushStyle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HelixRung {
    pub start: PointMm,
    pub end: PointMm,
    pub z_depth: f64,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BeadElement {
    pub center: PointMm,
    pub radius_mm: f64,
    pub fill_color: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CellTile {
    pub center: PointMm,
    pub rotation_rad: f64,
    pub width_mm: f64,
    pub height_mm: f64,
    pub nucleus_center: PointMm,
    pub nucleus_rx: f64,
    pub nucleus_ry: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "geometry_kind", rename_all = "snake_case")]
pub enum BrushGeometry {
    DnaHelix {
        strand_a: Vec<PointMm>,
        strand_b: Vec<PointMm>,
        rungs: Vec<HelixRung>,
        #[serde(default)]
        cleavage_point: Option<PointMm>,
        #[serde(default)]
        cleavage_normal: Option<PointMm>,
    },
    Beads {
        backbone: Vec<PointMm>,
        beads: Vec<BeadElement>,
    },
    Vessel {
        upper_wall: Vec<PointMm>,
        lower_wall: Vec<PointMm>,
        cells: Vec<CellTile>,
    },
    Cells {
        tiles: Vec<CellTile>,
    },
}

pub fn generate_brush_geometry(node: &ParametricBrushNode) -> BrushGeometry {
    match node.kind {
        BrushKind::DnaDoubleHelix => generate_dna_helix(node),
        BrushKind::RnaPolypeptide => generate_beads(node),
        BrushKind::BloodVessel => generate_blood_vessel(node),
        BrushKind::CellLayer => generate_cell_layer(node),
    }
}

fn generate_dna_helix(node: &ParametricBrushNode) -> BrushGeometry {
    let index = ArcLengthIndex::build(&node.path);
    let total = index.total_length();
    if total <= 1e-3 {
        return BrushGeometry::DnaHelix {
            strand_a: Vec::new(),
            strand_b: Vec::new(),
            rungs: Vec::new(),
            cleavage_point: None,
            cleavage_normal: None,
        };
    }

    let wavelength = node.style.wavelength_mm.max(4.0);
    let omega = TAU / wavelength;
    let amp = node.style.amplitude_mm;
    let curve_steps = ((total / 0.8).ceil() as usize).clamp(12, 480);

    let mut strand_a = Vec::with_capacity(curve_steps + 1);
    let mut strand_b = Vec::with_capacity(if node.style.single_stranded {
        0
    } else {
        curve_steps + 1
    });

    for i in 0..=curve_steps {
        let s = total * (i as f64 / curve_steps as f64);
        if let Some(sample) = index.sample_at(s) {
            let offset = (omega * s).sin() * amp;
            strand_a.push(sample.position.offset(sample.normal.scale(offset)));
            if !node.style.single_stranded {
                strand_b.push(sample.position.offset(sample.normal.scale(-offset)));
            }
        }
    }

    let rung_step = node.style.spacing_mm.max(0.8);
    let rung_count = (total / rung_step).floor().max(1.0) as usize;
    let mut rungs = Vec::with_capacity(rung_count);
    let rung_colors = [
        node.style.accent_color.as_str(),
        node.style.secondary_color.as_str(),
        node.style.primary_color.as_str(),
    ];

    for i in 1..rung_count {
        let s = i as f64 * rung_step;
        if let Some(sample) = index.sample_at(s) {
            let phase = omega * s;
            let offset = phase.sin() * amp;
            if node.style.single_stranded {
                let start = sample.position.offset(sample.normal.scale(offset));
                let end = sample
                    .position
                    .offset(sample.normal.scale(offset - amp.signum() * 1.9));
                rungs.push(HelixRung {
                    start,
                    end,
                    z_depth: phase.cos(),
                    color: rung_colors[i % rung_colors.len()].to_string(),
                });
            } else {
                if offset.abs() < amp * 0.16 {
                    continue;
                }
                rungs.push(HelixRung {
                    start: sample.position.offset(sample.normal.scale(offset)),
                    end: sample.position.offset(sample.normal.scale(-offset)),
                    z_depth: phase.cos(),
                    color: rung_colors[i % rung_colors.len()].to_string(),
                });
            }
        }
    }

    rungs.sort_by(|a, b| a.z_depth.total_cmp(&b.z_depth));

    let (cleavage_point, cleavage_normal) = node
        .style
        .cleavage_fraction
        .and_then(|frac| index.sample_at(total * frac.clamp(0.08, 0.92)))
        .map(|s| (Some(s.position), Some(PointMm::new(s.normal.x, s.normal.y))))
        .unwrap_or((None, None));

    BrushGeometry::DnaHelix {
        strand_a,
        strand_b,
        rungs,
        cleavage_point,
        cleavage_normal,
    }
}

fn generate_beads(node: &ParametricBrushNode) -> BrushGeometry {
    let index = ArcLengthIndex::build(&node.path);
    let total = index.total_length();
    if total <= 1e-3 {
        return BrushGeometry::Beads {
            backbone: Vec::new(),
            beads: Vec::new(),
        };
    }

    let backbone_steps = ((total / 1.5).ceil() as usize).clamp(8, 240);
    let mut backbone = Vec::with_capacity(backbone_steps + 1);
    for i in 0..=backbone_steps {
        let s = total * (i as f64 / backbone_steps as f64);
        if let Some(sample) = index.sample_at(s) {
            backbone.push(sample.position);
        }
    }

    let spacing = node.style.spacing_mm.max(node.style.radius_mm * 1.6);
    let count = (total / spacing).floor().max(1.0) as usize;
    let palette = [
        &node.style.primary_color,
        &node.style.secondary_color,
        &node.style.accent_color,
    ];
    let mut beads = Vec::with_capacity(count + 1);

    for i in 0..=count {
        let s = (i as f64 * spacing).min(total);
        if let Some(sample) = index.sample_at(s) {
            beads.push(BeadElement {
                center: sample.position,
                radius_mm: node.style.radius_mm,
                fill_color: palette[i % palette.len()].clone(),
            });
        }
    }

    BrushGeometry::Beads { backbone, beads }
}

fn generate_blood_vessel(node: &ParametricBrushNode) -> BrushGeometry {
    let index = ArcLengthIndex::build(&node.path);
    let total = index.total_length();
    if total <= 1e-3 {
        return BrushGeometry::Vessel {
            upper_wall: Vec::new(),
            lower_wall: Vec::new(),
            cells: Vec::new(),
        };
    }

    let half_width = node.style.amplitude_mm.max(2.0);
    let steps = ((total / 1.5).ceil() as usize).clamp(10, 240);
    let mut upper_wall = Vec::with_capacity(steps + 1);
    let mut lower_wall = Vec::with_capacity(steps + 1);

    for i in 0..=steps {
        let s = total * (i as f64 / steps as f64);
        if let Some(sample) = index.sample_at(s) {
            upper_wall.push(sample.position.offset(sample.normal.scale(half_width)));
            lower_wall.push(sample.position.offset(sample.normal.scale(-half_width)));
        }
    }

    let spacing = node.style.spacing_mm.max(4.0);
    let count = (total / spacing).floor() as usize;
    let mut cells = Vec::with_capacity(count);
    for i in 1..count {
        let s = i as f64 * spacing;
        if let Some(sample) = index.sample_at(s) {
            let lane = if i.is_multiple_of(2) { 0.3 } else { -0.3 } * half_width;
            let center = sample.position.offset(sample.normal.scale(lane));
            cells.push(CellTile {
                center,
                rotation_rad: sample.tangent.y.atan2(sample.tangent.x),
                width_mm: node.style.radius_mm * 2.2,
                height_mm: node.style.radius_mm * 1.15,
                nucleus_center: center,
                nucleus_rx: node.style.radius_mm * 0.65,
                nucleus_ry: node.style.radius_mm * 0.35,
            });
        }
    }

    BrushGeometry::Vessel {
        upper_wall,
        lower_wall,
        cells,
    }
}

fn generate_cell_layer(node: &ParametricBrushNode) -> BrushGeometry {
    let index = ArcLengthIndex::build(&node.path);
    let total = index.total_length();
    if total <= 1e-3 {
        return BrushGeometry::Cells { tiles: Vec::new() };
    }

    let cell_w = node.style.spacing_mm.max(4.0);
    let cell_h = node.style.amplitude_mm.max(3.0) * 1.7;
    let count = (total / cell_w).floor().max(1.0) as usize;
    let actual_w = total / count as f64;
    let mut tiles = Vec::with_capacity(count);

    for i in 0..count {
        let s = (i as f64 + 0.5) * actual_w;
        if let Some(sample) = index.sample_at(s) {
            let nucleus_center = sample.position.offset(sample.normal.scale(-cell_h * 0.1));
            tiles.push(CellTile {
                center: sample.position,
                rotation_rad: sample.tangent.y.atan2(sample.tangent.x),
                width_mm: actual_w * 0.96,
                height_mm: cell_h,
                nucleus_center,
                nucleus_rx: (actual_w * 0.24).min(node.style.radius_mm * 1.1),
                nucleus_ry: (cell_h * 0.2).min(node.style.radius_mm * 0.9),
            });
        }
    }

    BrushGeometry::Cells { tiles }
}
