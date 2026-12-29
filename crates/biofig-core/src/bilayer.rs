use serde::{Deserialize, Serialize};

use crate::curve::{ArcLengthIndex, BezierPath, CubicSegment};
use crate::schema::{BiofigDocument, SceneNode};
use crate::units::{PointMm, Vec2Mm};

const CONCAVE_CLAMP_RATIO: f64 = 0.88;
const MIN_HEAD_SPACING_RATIO: f64 = 1.35;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Leaflet {
    Outer,
    Inner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProteinKind {
    Gpcr,
    IonChannel,
    ReceptorTyrosineKinase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProteinState {
    #[default]
    Inactive,
    LigandBound,
    Phosphorylated,
    Dimerized,
    ChannelOpen,
    ChannelClosed,
    ChannelBlocked,
}

pub fn build_closed_vesicle_path(center: PointMm, rx_mm: f64, ry_mm: f64) -> BezierPath {
    let rx = rx_mm.max(10.0);
    let ry = ry_mm.max(10.0);
    let cx = center.x;
    let cy = center.y;
    let k = 0.5522847498;
    BezierPath {
        segments: vec![
            CubicSegment::new(
                PointMm::new(cx, cy - ry),
                PointMm::new(cx + rx * k, cy - ry),
                PointMm::new(cx + rx, cy - ry * k),
                PointMm::new(cx + rx, cy),
            ),
            CubicSegment::new(
                PointMm::new(cx + rx, cy),
                PointMm::new(cx + rx, cy + ry * k),
                PointMm::new(cx + rx * k, cy + ry),
                PointMm::new(cx, cy + ry),
            ),
            CubicSegment::new(
                PointMm::new(cx, cy + ry),
                PointMm::new(cx - rx * k, cy + ry),
                PointMm::new(cx - rx, cy + ry * k),
                PointMm::new(cx - rx, cy),
            ),
            CubicSegment::new(
                PointMm::new(cx - rx, cy),
                PointMm::new(cx - rx, cy - ry * k),
                PointMm::new(cx - rx * k, cy - ry),
                PointMm::new(cx, cy - ry),
            ),
        ],
        closed: true,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BilayerStyle {
    pub head_radius_mm: f64,
    pub head_gap_mm: f64,
    pub bilayer_thickness_mm: f64,
    pub tail_length_mm: f64,
    pub tail_wave_amplitude_mm: f64,
    pub outer_head_color: String,
    pub inner_head_color: String,
    pub tail_color: String,
    pub head_stroke_color: String,
}

impl Default for BilayerStyle {
    fn default() -> Self {
        Self {
            head_radius_mm: 1.35,
            head_gap_mm: 0.35,
            bilayer_thickness_mm: 8.6,
            tail_length_mm: 3.1,
            tail_wave_amplitude_mm: 0.42,
            outer_head_color: "#2A9D8F".to_string(),
            inner_head_color: "#457B9D".to_string(),
            tail_color: "#94A3B8".to_string(),
            head_stroke_color: "#1D3557".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SnapConfig {
    pub snap_distance_mm: f64,
    pub release_distance_mm: f64,
}

impl Default for SnapConfig {
    fn default() -> Self {
        Self {
            snap_distance_mm: 9.5,
            release_distance_mm: 13.5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransmembraneProtein {
    pub id: String,
    pub label: String,
    pub kind: ProteinKind,
    pub width_mm: f64,
    pub height_mm: f64,
    pub clearance_mm: f64,
    pub position: PointMm,
    pub rotation_rad: f64,
    pub snapped_membrane_id: Option<String>,
    pub snapped_arc_length: Option<f64>,
    pub fill_color: String,
    pub accent_color: String,
    #[serde(default)]
    pub state: ProteinState,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembraneNode {
    pub id: String,
    pub path: BezierPath,
    pub style: BilayerStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ExclusionInterval {
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LipidInstance {
    pub leaflet: Leaflet,
    pub arc_length: f64,
    pub head: PointMm,
    pub radius: f64,
    pub tail_left: [PointMm; 4],
    pub tail_right: [PointMm; 4],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExplodedLipid {
    pub leaflet: Leaflet,
    pub head: PointMm,
    pub radius: f64,
    pub tail_left: [PointMm; 4],
    pub tail_right: [PointMm; 4],
    pub head_color: String,
    pub tail_color: String,
    pub stroke_color: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BilayerGeometry {
    pub membrane_id: String,
    pub total_length_mm: f64,
    pub lipids: Vec<LipidInstance>,
    pub exclusions: Vec<ExclusionInterval>,
    pub clamped_count: usize,
    pub parted_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembraneRenderPack {
    pub membrane_id: String,
    pub style: BilayerStyle,
    pub total_length_mm: f64,
    pub clamped_count: usize,
    pub parted_count: usize,
    pub exclusions: Vec<ExclusionInterval>,
    pub outer_heads: Vec<f32>,
    pub inner_heads: Vec<f32>,
    pub tails: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneRenderPack {
    pub membranes: Vec<MembraneRenderPack>,
    pub exploded_lipids: Vec<ExplodedLipid>,
    pub proteins: Vec<TransmembraneProtein>,
    pub total_lipids: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneState {
    pub membranes: Vec<MembraneNode>,
    pub proteins: Vec<TransmembraneProtein>,
    pub exploded_lipids: Vec<ExplodedLipid>,
    pub snap_config: SnapConfig,
    next_membrane_seq: usize,
}

impl SceneState {
    pub fn default_demo_scene() -> Self {
        let wave = BezierPath {
            segments: vec![
                CubicSegment::new(
                    PointMm::new(18.0, 62.0),
                    PointMm::new(48.0, 26.0),
                    PointMm::new(76.0, 26.0),
                    PointMm::new(102.0, 60.0),
                ),
                CubicSegment::new(
                    PointMm::new(102.0, 60.0),
                    PointMm::new(128.0, 94.0),
                    PointMm::new(158.0, 94.0),
                    PointMm::new(186.0, 58.0),
                ),
            ],
            closed: false,
        };

        let mut state = Self {
            membranes: vec![MembraneNode {
                id: "membrane_1".to_string(),
                path: wave,
                style: BilayerStyle::default(),
            }],
            proteins: vec![
                TransmembraneProtein {
                    id: "protein_gpcr".to_string(),
                    label: "GPCR (7-TM)".to_string(),
                    kind: ProteinKind::Gpcr,
                    width_mm: 13.0,
                    height_mm: 16.5,
                    clearance_mm: 1.4,
                    position: PointMm::new(62.0, 35.0),
                    rotation_rad: 0.0,
                    snapped_membrane_id: None,
                    snapped_arc_length: None,
                    fill_color: "#E76F51".to_string(),
                    accent_color: "#F4A261".to_string(),
                    state: ProteinState::Inactive,
                },
                TransmembraneProtein {
                    id: "protein_channel".to_string(),
                    label: "Ion Channel".to_string(),
                    kind: ProteinKind::IonChannel,
                    width_mm: 10.5,
                    height_mm: 15.0,
                    clearance_mm: 1.4,
                    position: PointMm::new(142.0, 84.0),
                    rotation_rad: 0.0,
                    snapped_membrane_id: None,
                    snapped_arc_length: None,
                    fill_color: "#6D597A".to_string(),
                    accent_color: "#B56576".to_string(),
                    state: ProteinState::ChannelOpen,
                },
                TransmembraneProtein {
                    id: "protein_rtk".to_string(),
                    label: "RTK Dimer".to_string(),
                    kind: ProteinKind::ReceptorTyrosineKinase,
                    width_mm: 9.0,
                    height_mm: 19.0,
                    clearance_mm: 1.4,
                    position: PointMm::new(102.0, 118.0),
                    rotation_rad: 0.0,
                    snapped_membrane_id: None,
                    snapped_arc_length: None,
                    fill_color: "#E9C46A".to_string(),
                    accent_color: "#2A9D8F".to_string(),
                    state: ProteinState::Inactive,
                },
            ],
            exploded_lipids: Vec::new(),
            snap_config: SnapConfig::default(),
            next_membrane_seq: 2,
        };

        state.move_protein("protein_gpcr", PointMm::new(62.0, 35.0));
        state.move_protein("protein_channel", PointMm::new(142.0, 84.0));
        state
    }

    pub fn closed_vesicle_demo_scene() -> Self {
        let cx = 102.0;
        let cy = 68.0;
        let rx = 56.0;
        let ry = 40.0;
        let vesicle = build_closed_vesicle_path(PointMm::new(cx, cy), rx, ry);

        let mut state = Self {
            membranes: vec![MembraneNode {
                id: "membrane_1".to_string(),
                path: vesicle,
                style: BilayerStyle::default(),
            }],
            proteins: vec![
                TransmembraneProtein {
                    id: "protein_gpcr".to_string(),
                    label: "GPCR (7-TM)".to_string(),
                    kind: ProteinKind::Gpcr,
                    width_mm: 13.0,
                    height_mm: 16.5,
                    clearance_mm: 1.4,
                    position: PointMm::new(cx, cy - ry),
                    rotation_rad: 0.0,
                    snapped_membrane_id: None,
                    snapped_arc_length: None,
                    fill_color: "#E76F51".to_string(),
                    accent_color: "#F4A261".to_string(),
                    state: ProteinState::Inactive,
                },
                TransmembraneProtein {
                    id: "protein_channel".to_string(),
                    label: "Ion Channel".to_string(),
                    kind: ProteinKind::IonChannel,
                    width_mm: 10.5,
                    height_mm: 15.0,
                    clearance_mm: 1.4,
                    position: PointMm::new(cx + rx, cy),
                    rotation_rad: 0.0,
                    snapped_membrane_id: None,
                    snapped_arc_length: None,
                    fill_color: "#6D597A".to_string(),
                    accent_color: "#B56576".to_string(),
                    state: ProteinState::ChannelOpen,
                },
            ],
            exploded_lipids: Vec::new(),
            snap_config: SnapConfig::default(),
            next_membrane_seq: 2,
        };

        state.move_protein("protein_gpcr", PointMm::new(cx, cy - ry));
        state.move_protein("protein_channel", PointMm::new(cx + rx, cy));
        state
    }

    pub fn update_style(&mut self, membrane_id: &str, style: BilayerStyle) -> bool {
        if let Some(membrane) = self.membranes.iter_mut().find(|m| m.id == membrane_id) {
            membrane.style = style;
            true
        } else {
            false
        }
    }

    pub fn move_control_point(
        &mut self,
        membrane_id: &str,
        segment_index: usize,
        point_index: usize,
        next: PointMm,
    ) -> bool {
        let Some(membrane) = self.membranes.iter_mut().find(|m| m.id == membrane_id) else {
            return false;
        };
        if !move_membrane_control_point(membrane, segment_index, point_index, next) {
            return false;
        }
        self.resync_snapped_proteins(membrane_id);
        true
    }

    pub fn move_protein(&mut self, protein_id: &str, pointer: PointMm) -> bool {
        let Some(idx) = self.proteins.iter().position(|p| p.id == protein_id) else {
            return false;
        };

        let currently_snapped = self.proteins[idx].snapped_membrane_id.clone();
        let mut best: Option<(String, f64, f64, PointMm, Vec2Mm)> = None;

        for membrane in &self.membranes {
            let index = ArcLengthIndex::build(&membrane.path);
            if let Some(proj) = index.project(pointer) {
                let threshold = if currently_snapped.as_deref() == Some(membrane.id.as_str()) {
                    self.snap_config.release_distance_mm
                } else {
                    self.snap_config.snap_distance_mm
                };
                if proj.distance <= threshold {
                    let is_closer = match &best {
                        Some((_, best_dist, _, _, _)) => proj.distance < *best_dist,
                        None => true,
                    };
                    if is_closer {
                        best = Some((
                            membrane.id.clone(),
                            proj.distance,
                            proj.arc_length,
                            proj.position,
                            proj.tangent,
                        ));
                    }
                }
            }
        }

        let protein = &mut self.proteins[idx];
        if let Some((membrane_id, _, arc_length, snapped_pos, tangent)) = best {
            protein.position = snapped_pos;
            protein.rotation_rad = tangent.y.atan2(tangent.x);
            protein.snapped_membrane_id = Some(membrane_id);
            protein.snapped_arc_length = Some(arc_length);
        } else {
            protein.position = pointer;
            protein.rotation_rad = 0.0;
            protein.snapped_membrane_id = None;
            protein.snapped_arc_length = None;
        }
        true
    }

    pub fn scissors_cut(&mut self, membrane_id: &str, click_pos: PointMm) -> bool {
        let Some(pos) = self.membranes.iter().position(|m| m.id == membrane_id) else {
            return false;
        };

        let original = self.membranes[pos].clone();
        let index = ArcLengthIndex::build(&original.path);
        let Some(projection) = index.project(click_pos) else {
            return false;
        };
        let Some((left_path, right_path)) = index.split_at_arc_length(projection.arc_length) else {
            return false;
        };

        let left_id = format!("membrane_{}", self.next_membrane_seq);
        self.next_membrane_seq += 1;
        let right_id = format!("membrane_{}", self.next_membrane_seq);
        self.next_membrane_seq += 1;

        self.membranes.remove(pos);
        self.membranes.insert(
            pos,
            MembraneNode {
                id: right_id.clone(),
                path: right_path,
                style: original.style.clone(),
            },
        );
        self.membranes.insert(
            pos,
            MembraneNode {
                id: left_id.clone(),
                path: left_path,
                style: original.style,
            },
        );

        let cut_s = projection.arc_length;
        for protein in &mut self.proteins {
            if protein.snapped_membrane_id.as_deref() == Some(membrane_id)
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

        self.resync_snapped_proteins(&left_id);
        self.resync_snapped_proteins(&right_id);
        true
    }

    pub fn explode_membrane(&mut self, membrane_id: &str) -> bool {
        let Some(pos) = self.membranes.iter().position(|m| m.id == membrane_id) else {
            return false;
        };

        let membrane = self.membranes[pos].clone();
        let geometry = generate_bilayer(&membrane, &self.proteins);
        for lipid in geometry.lipids {
            let head_color = match lipid.leaflet {
                Leaflet::Outer => membrane.style.outer_head_color.clone(),
                Leaflet::Inner => membrane.style.inner_head_color.clone(),
            };
            self.exploded_lipids.push(ExplodedLipid {
                leaflet: lipid.leaflet,
                head: lipid.head,
                radius: lipid.radius,
                tail_left: lipid.tail_left,
                tail_right: lipid.tail_right,
                head_color,
                tail_color: membrane.style.tail_color.clone(),
                stroke_color: membrane.style.head_stroke_color.clone(),
            });
        }

        for protein in &mut self.proteins {
            if protein.snapped_membrane_id.as_deref() == Some(membrane_id) {
                protein.snapped_membrane_id = None;
                protein.snapped_arc_length = None;
            }
        }

        self.membranes.remove(pos);
        true
    }

    pub fn generate_all_bilayers(&self) -> Vec<BilayerGeometry> {
        self.membranes
            .iter()
            .map(|membrane| generate_bilayer(membrane, &self.proteins))
            .collect()
    }

    pub fn pack_render_frame(&self) -> SceneRenderPack {
        let mut total_lipids = self.exploded_lipids.len();
        let membranes = self
            .membranes
            .iter()
            .map(|membrane| {
                let geom = generate_bilayer(membrane, &self.proteins);
                total_lipids += geom.lipids.len();
                let mut outer_heads = Vec::with_capacity(geom.lipids.len() * 2);
                let mut inner_heads = Vec::with_capacity(geom.lipids.len() * 2);
                let mut tails = Vec::with_capacity(geom.lipids.len() * 16);

                for lipid in &geom.lipids {
                    match lipid.leaflet {
                        Leaflet::Outer => {
                            outer_heads.push(lipid.head.x as f32);
                            outer_heads.push(lipid.head.y as f32);
                            outer_heads.push(lipid.radius as f32);
                        }
                        Leaflet::Inner => {
                            inner_heads.push(lipid.head.x as f32);
                            inner_heads.push(lipid.head.y as f32);
                            inner_heads.push(lipid.radius as f32);
                        }
                    }
                    push_cubic_points(&mut tails, &lipid.tail_left);
                    push_cubic_points(&mut tails, &lipid.tail_right);
                }

                MembraneRenderPack {
                    membrane_id: membrane.id.clone(),
                    style: membrane.style.clone(),
                    total_length_mm: geom.total_length_mm,
                    clamped_count: geom.clamped_count,
                    parted_count: geom.parted_count,
                    exclusions: geom.exclusions,
                    outer_heads,
                    inner_heads,
                    tails,
                }
            })
            .collect();

        SceneRenderPack {
            membranes,
            exploded_lipids: self.exploded_lipids.clone(),
            proteins: self.proteins.clone(),
            total_lipids,
        }
    }

    fn resync_snapped_proteins(&mut self, membrane_id: &str) {
        let Some(membrane) = self.membranes.iter().find(|m| m.id == membrane_id) else {
            return;
        };
        let index = ArcLengthIndex::build(&membrane.path);
        for protein in &mut self.proteins {
            if protein.snapped_membrane_id.as_deref() == Some(membrane_id)
                && let Some(s) = protein.snapped_arc_length
                && let Some(sample) = index.sample_at(s)
            {
                protein.position = sample.position;
                protein.rotation_rad = sample.tangent.y.atan2(sample.tangent.x);
                protein.snapped_arc_length = Some(sample.arc_length);
            }
        }
    }
}

pub fn generate_bilayer(
    membrane: &MembraneNode,
    proteins: &[TransmembraneProtein],
) -> BilayerGeometry {
    let index = ArcLengthIndex::build(&membrane.path);
    let total_length = index.total_length();
    if total_length <= 1e-3 {
        return BilayerGeometry {
            membrane_id: membrane.id.clone(),
            total_length_mm: 0.0,
            lipids: Vec::new(),
            exclusions: Vec::new(),
            clamped_count: 0,
            parted_count: 0,
        };
    }

    let exclusions = collect_exclusions(membrane, proteins, total_length);
    let step = (2.0 * membrane.style.head_radius_mm + membrane.style.head_gap_mm).max(0.5);
    let sample_count = (total_length / step).floor().max(1.0) as usize;
    let actual_step = if index.is_closed() {
        total_length / sample_count as f64
    } else if sample_count > 1 {
        total_length / (sample_count - 1) as f64
    } else {
        total_length
    };

    let mut lipids = Vec::with_capacity(sample_count * 2);
    let mut clamped_count = 0;
    let mut parted_count = 0;
    let mut last_outer_head: Option<PointMm> = None;
    let mut last_inner_head: Option<PointMm> = None;
    let min_head_dist = membrane.style.head_radius_mm * MIN_HEAD_SPACING_RATIO;

    for i in 0..sample_count {
        let s = if index.is_closed() {
            i as f64 * actual_step
        } else {
            (i as f64 * actual_step).min(total_length)
        };

        if is_excluded(s, &exclusions) {
            parted_count += 2;
            last_outer_head = None;
            last_inner_head = None;
            continue;
        }

        let Some(sample) = index.sample_at(s) else {
            continue;
        };

        for leaflet in [Leaflet::Outer, Leaflet::Inner] {
            let sign = match leaflet {
                Leaflet::Outer => 1.0,
                Leaflet::Inner => -1.0,
            };
            let nominal_offset = 0.5 * membrane.style.bilayer_thickness_mm;
            let (effective_offset, was_clamped) =
                clamp_leaflet_offset(nominal_offset, sample.signed_curvature, sign);
            if was_clamped {
                clamped_count += 1;
            }

            let head = sample.position.offset(sample.normal.scale(sign * effective_offset));
            let prev_head = match leaflet {
                Leaflet::Outer => &mut last_outer_head,
                Leaflet::Inner => &mut last_inner_head,
            };
            if let Some(previous) = *prev_head
                && previous.distance_to(head) < min_head_dist
            {
                continue;
            }
            *prev_head = Some(head);

            let inward = sample.normal.scale(-sign);
            let tail_span = membrane
                .style
                .tail_length_mm
                .min((effective_offset - membrane.style.head_radius_mm * 0.65).max(0.6));
            let (tail_left, tail_right) = build_lipid_tails(
                head,
                sample.tangent,
                inward,
                membrane.style.head_radius_mm,
                tail_span,
                membrane.style.tail_wave_amplitude_mm,
                i,
            );

            lipids.push(LipidInstance {
                leaflet,
                arc_length: s,
                head,
                radius: membrane.style.head_radius_mm,
                tail_left,
                tail_right,
            });
        }
    }

    BilayerGeometry {
        membrane_id: membrane.id.clone(),
        total_length_mm: total_length,
        lipids,
        exclusions,
        clamped_count,
        parted_count,
    }
}

pub fn merge_exclusion_intervals(
    mut intervals: Vec<ExclusionInterval>,
) -> Vec<ExclusionInterval> {
    if intervals.is_empty() {
        return intervals;
    }
    intervals.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut merged: Vec<ExclusionInterval> = Vec::with_capacity(intervals.len());
    for interval in intervals {
        if let Some(last) = merged.last_mut()
            && interval.start <= last.end
        {
            last.end = last.end.max(interval.end);
            continue;
        }
        merged.push(interval);
    }
    merged
}

fn collect_exclusions(
    membrane: &MembraneNode,
    proteins: &[TransmembraneProtein],
    total_length: f64,
) -> Vec<ExclusionInterval> {
    let mut raw = Vec::new();
    for protein in proteins {
        if protein.snapped_membrane_id.as_deref() != Some(membrane.id.as_str()) {
            continue;
        }
        let Some(center_s) = protein.snapped_arc_length else {
            continue;
        };
        let half = 0.5 * protein.width_mm + protein.clearance_mm;
        let start = center_s - half;
        let end = center_s + half;

        if membrane.path.closed {
            if start < 0.0 {
                raw.push(ExclusionInterval {
                    start: 0.0,
                    end: end.min(total_length),
                });
                raw.push(ExclusionInterval {
                    start: (total_length + start).max(0.0),
                    end: total_length,
                });
            } else if end > total_length {
                raw.push(ExclusionInterval {
                    start,
                    end: total_length,
                });
                raw.push(ExclusionInterval {
                    start: 0.0,
                    end: (end - total_length).min(total_length),
                });
            } else {
                raw.push(ExclusionInterval { start, end });
            }
        } else {
            raw.push(ExclusionInterval {
                start: start.max(0.0),
                end: end.min(total_length),
            });
        }
    }
    merge_exclusion_intervals(raw)
}

fn is_excluded(s: f64, exclusions: &[ExclusionInterval]) -> bool {
    exclusions
        .iter()
        .any(|interval| s >= interval.start && s <= interval.end)
}

fn clamp_leaflet_offset(nominal: f64, signed_curvature: f64, leaflet_sign: f64) -> (f64, bool) {
    let concave_curvature = signed_curvature * leaflet_sign;
    if concave_curvature <= 1e-6 {
        return (nominal, false);
    }
    let radius_of_curvature = 1.0 / concave_curvature;
    if radius_of_curvature < nominal {
        let clamped = (radius_of_curvature * CONCAVE_CLAMP_RATIO).max(0.8);
        (clamped, true)
    } else {
        (nominal, false)
    }
}

fn build_lipid_tails(
    head: PointMm,
    tangent: Vec2Mm,
    inward: Vec2Mm,
    head_radius: f64,
    tail_length: f64,
    wave_amp: f64,
    index: usize,
) -> ([PointMm; 4], [PointMm; 4]) {
    let phase = if index.is_multiple_of(2) { 1.0 } else { -1.0 };
    let lateral = head_radius * 0.42;
    let start_depth = head_radius * 0.82;

    let left = build_single_tail(
        head,
        tangent,
        inward,
        -lateral,
        start_depth,
        tail_length,
        wave_amp * phase,
    );
    let right = build_single_tail(
        head,
        tangent,
        inward,
        lateral,
        start_depth,
        tail_length,
        -wave_amp * phase,
    );
    (left, right)
}

fn build_single_tail(
    head: PointMm,
    tangent: Vec2Mm,
    inward: Vec2Mm,
    lateral_offset: f64,
    start_depth: f64,
    tail_length: f64,
    wave: f64,
) -> [PointMm; 4] {
    let p0 = head
        .offset(tangent.scale(lateral_offset))
        .offset(inward.scale(start_depth));
    let p1 = p0
        .offset(inward.scale(tail_length * 0.34))
        .offset(tangent.scale(wave));
    let p2 = p0
        .offset(inward.scale(tail_length * 0.72))
        .offset(tangent.scale(-wave * 0.85));
    let p3 = p0
        .offset(inward.scale(tail_length))
        .offset(tangent.scale(lateral_offset * 0.25));
    [p0, p1, p2, p3]
}

fn push_cubic_points(out: &mut Vec<f32>, pts: &[PointMm; 4]) {
    for pt in pts {
        out.push(pt.x as f32);
        out.push(pt.y as f32);
    }
}

pub fn move_membrane_control_point(
    membrane: &mut MembraneNode,
    segment_index: usize,
    point_index: usize,
    next: PointMm,
) -> bool {
    let seg_count = membrane.path.segments.len();
    if segment_index >= seg_count {
        return false;
    }

    match point_index {
        0 => {
            let prev = membrane.path.segments[segment_index].p0;
            let delta = Vec2Mm::new(next.x - prev.x, next.y - prev.y);
            membrane.path.segments[segment_index].p0 = next;
            membrane.path.segments[segment_index].p1 =
                membrane.path.segments[segment_index].p1.offset(delta);
            if segment_index > 0 {
                membrane.path.segments[segment_index - 1].p3 = next;
                membrane.path.segments[segment_index - 1].p2 =
                    membrane.path.segments[segment_index - 1].p2.offset(delta);
            } else if membrane.path.closed {
                let last = seg_count - 1;
                membrane.path.segments[last].p3 = next;
                membrane.path.segments[last].p2 =
                    membrane.path.segments[last].p2.offset(delta);
            }
        }
        1 => {
            membrane.path.segments[segment_index].p1 = next;
        }
        2 => {
            membrane.path.segments[segment_index].p2 = next;
        }
        3 => {
            let prev = membrane.path.segments[segment_index].p3;
            let delta = Vec2Mm::new(next.x - prev.x, next.y - prev.y);
            membrane.path.segments[segment_index].p3 = next;
            membrane.path.segments[segment_index].p2 =
                membrane.path.segments[segment_index].p2.offset(delta);
            if segment_index + 1 < seg_count {
                membrane.path.segments[segment_index + 1].p0 = next;
                membrane.path.segments[segment_index + 1].p1 =
                    membrane.path.segments[segment_index + 1].p1.offset(delta);
            } else if membrane.path.closed {
                membrane.path.segments[0].p0 = next;
                membrane.path.segments[0].p1 = membrane.path.segments[0].p1.offset(delta);
            }
        }
        _ => return false,
    }
    true
}

pub fn move_membrane_control_point_in_doc(
    doc: &mut BiofigDocument,
    membrane_id: &str,
    segment_index: usize,
    point_index: usize,
    next: PointMm,
) -> bool {
    let updated_path = {
        let Some(SceneNode::Membrane(membrane)) = doc.find_node_mut(membrane_id) else {
            return false;
        };
        if !move_membrane_control_point(membrane, segment_index, point_index, next) {
            return false;
        }
        membrane.path.clone()
    };

    let index = ArcLengthIndex::build(&updated_path);
    for node in &mut doc.nodes {
        if let SceneNode::Protein(protein) = node
            && protein.snapped_membrane_id.as_deref() == Some(membrane_id)
            && let Some(s) = protein.snapped_arc_length
            && let Some(sample) = index.sample_at(s)
        {
            protein.position = sample.position;
            protein.rotation_rad = sample.tangent.y.atan2(sample.tangent.x);
            protein.snapped_arc_length = Some(sample.arc_length);
        }
    }
    true
}

pub fn move_protein_with_snap_in_doc(
    doc: &mut BiofigDocument,
    protein_id: &str,
    pointer: PointMm,
    snap_config: SnapConfig,
) -> bool {
    let currently_snapped = match doc.find_node(protein_id) {
        Some(SceneNode::Protein(p)) => p.snapped_membrane_id.clone(),
        _ => return false,
    };

    let mut best: Option<(String, f64, f64, PointMm, Vec2Mm)> = None;
    for node in &doc.nodes {
        if let SceneNode::Membrane(membrane) = node {
            let index = ArcLengthIndex::build(&membrane.path);
            if let Some(proj) = index.project(pointer) {
                let threshold = if currently_snapped.as_deref() == Some(membrane.id.as_str()) {
                    snap_config.release_distance_mm
                } else {
                    snap_config.snap_distance_mm
                };
                if proj.distance <= threshold {
                    let closer = best
                        .as_ref()
                        .map(|(_, d, _, _, _)| proj.distance < *d)
                        .unwrap_or(true);
                    if closer {
                        best = Some((
                            membrane.id.clone(),
                            proj.distance,
                            proj.arc_length,
                            proj.position,
                            proj.tangent,
                        ));
                    }
                }
            }
        }
    }

    if let Some(SceneNode::Protein(protein)) = doc.find_node_mut(protein_id) {
        if let Some((mid, _, s, pos, tan)) = best {
            protein.position = pos;
            protein.rotation_rad = tan.y.atan2(tan.x);
            protein.snapped_membrane_id = Some(mid);
            protein.snapped_arc_length = Some(s);
        } else {
            protein.position = pointer;
            protein.rotation_rad = 0.0;
            protein.snapped_membrane_id = None;
            protein.snapped_arc_length = None;
        }
        true
    } else {
        false
    }
}

pub fn move_path_control_point_in_doc(
    doc: &mut BiofigDocument,
    node_id: &str,
    segment_index: usize,
    point_index: usize,
    next: PointMm,
) -> bool {
    let mut dummy = MembraneNode {
        id: String::new(),
        path: BezierPath {
            segments: Vec::new(),
            closed: false,
        },
        style: BilayerStyle::default(),
    };
    match doc.find_node_mut(node_id) {
        Some(SceneNode::Membrane(_)) => {
            move_membrane_control_point_in_doc(doc, node_id, segment_index, point_index, next)
        }
        Some(SceneNode::VectorPath(vp)) => {
            std::mem::swap(&mut dummy.path, &mut vp.path);
            let ok = move_membrane_control_point(&mut dummy, segment_index, point_index, next);
            std::mem::swap(&mut dummy.path, &mut vp.path);
            ok
        }
        Some(SceneNode::CurvedText(ct)) => {
            std::mem::swap(&mut dummy.path, &mut ct.path);
            let ok = move_membrane_control_point(&mut dummy, segment_index, point_index, next);
            std::mem::swap(&mut dummy.path, &mut ct.path);
            ok
        }
        _ => false,
    }
}
