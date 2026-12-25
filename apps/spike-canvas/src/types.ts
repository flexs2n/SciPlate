export const PX_PER_MM = 96 / 25.4;

export interface PointMm {
  x: number;
  y: number;
}

export interface CubicSegment {
  p0: PointMm;
  p1: PointMm;
  p2: PointMm;
  p3: PointMm;
}

export interface BezierPath {
  segments: CubicSegment[];
  closed: boolean;
}

export interface BilayerStyle {
  head_radius_mm: number;
  head_gap_mm: number;
  bilayer_thickness_mm: number;
  tail_length_mm: number;
  tail_wave_amplitude_mm: number;
  outer_head_color: string;
  inner_head_color: string;
  tail_color: string;
  head_stroke_color: string;
}

export interface MembraneNode {
  id: string;
  path: BezierPath;
  style: BilayerStyle;
}

export type ProteinKind = 'gpcr' | 'ion_channel' | 'receptor_tyrosine_kinase';

export interface TransmembraneProtein {
  id: string;
  label: string;
  kind: ProteinKind;
  width_mm: number;
  height_mm: number;
  clearance_mm: number;
  position: PointMm;
  rotation_rad: number;
  snapped_membrane_id: string | null;
  snapped_arc_length: number | null;
  fill_color: string;
  accent_color: string;
}

export interface ExplodedLipid {
  leaflet: 'outer' | 'inner';
  head: PointMm;
  radius: number;
  tail_left: [PointMm, PointMm, PointMm, PointMm];
  tail_right: [PointMm, PointMm, PointMm, PointMm];
  head_color: string;
  tail_color: string;
  stroke_color: string;
}

export interface ExclusionInterval {
  start: number;
  end: number;
}

export interface MembraneRenderPack {
  membrane_id: string;
  style: BilayerStyle;
  total_length_mm: number;
  clamped_count: number;
  parted_count: number;
  exclusions: ExclusionInterval[];
  outer_heads: number[];
  inner_heads: number[];
  tails: number[];
}

export interface SceneRenderPack {
  membranes: MembraneRenderPack[];
  exploded_lipids: ExplodedLipid[];
  proteins: TransmembraneProtein[];
  total_lipids: number;
}

export interface SceneState {
  membranes: MembraneNode[];
  proteins: TransmembraneProtein[];
  exploded_lipids: ExplodedLipid[];
}

export type ToolMode = 'select' | 'scissors';

export interface FrameMetrics {
  wasmMs: number;
  drawMs: number;
  fps: number;
  totalLipids: number;
  partedLipids: number;
  clampedLipids: number;
}
