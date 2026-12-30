export const PX_PER_MM = 96 / 25.4;
export const MM_PER_PT = 25.4 / 72;

export interface PointMm {
  x: number;
  y: number;
}

export interface RectMm {
  x: number;
  y: number;
  width: number;
  height: number;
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
  node_type: 'membrane';
  id: string;
  path: BezierPath;
  style: BilayerStyle;
}

export type BrushKind =
  | 'dna_double_helix'
  | 'rna_polypeptide'
  | 'blood_vessel'
  | 'cell_layer';

export interface ParametricBrushStyle {
  primary_color: string;
  secondary_color: string;
  accent_color: string;
  stroke_color: string;
  amplitude_mm: number;
  wavelength_mm: number;
  radius_mm: number;
  spacing_mm: number;
  single_stranded?: boolean;
  show_polarity_labels?: boolean;
  cleavage_fraction?: number | null;
}

export interface ParametricBrushNode {
  node_type: 'parametric_brush';
  id: string;
  name: string;
  kind: BrushKind;
  path: BezierPath;
  style: ParametricBrushStyle;
}

export type ProteinKind = 'gpcr' | 'ion_channel' | 'receptor_tyrosine_kinase';

export type ProteinState =
  | 'inactive'
  | 'ligand_bound'
  | 'phosphorylated'
  | 'dimerized'
  | 'channel_open'
  | 'channel_closed'
  | 'channel_blocked';

export interface ProteinNode {
  node_type: 'protein';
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
  state?: ProteinState;
}

export interface SubIconOverride {
  fill_color: string | null;
  stroke_color: string | null;
  visible: boolean;
  translate_x_mm: number;
  translate_y_mm: number;
  scale: number;
}

export interface EraserStroke {
  id: string;
  radius_mm: number;
  points: PointMm[];
}

export interface IconNode {
  node_type: 'icon';
  id: string;
  name: string;
  asset_ref: string;
  position: PointMm;
  width_mm: number;
  height_mm: number;
  rotation_rad: number;
  opacity: number;
  snapped_membrane_id: string | null;
  snapped_arc_length: number | null;
  group_overrides: Record<string, SubIconOverride>;
  role_overrides: Record<string, SubIconOverride>;
  eraser_strokes: EraserStroke[];
}

export interface Mol3dNode {
  node_type: 'mol3d';
  id: string;
  label: string;
  source:
    | { source_kind: 'rcsb_pdb'; pdb_id: string }
    | { source_kind: 'alpha_fold'; uniprot_id: string }
    | { source_kind: 'local_file'; path: string; format: string }
    | { source_kind: 'inline_structure'; format: string; content: string };
  position: PointMm;
  width_mm: number;
  height_mm: number;
  rotation_rad: number;
  camera_quaternion: [number, number, number, number];
  zoom: number;
  representation: 'cartoon' | 'surface' | 'ball_and_stick';
  show_ligands: boolean;
  cel_outline_px: number;
  outline_color: string;
  chain_palette: string[];
  structure_sha256: string;
  cached_svg: string;
}

export type DatasetKind = 'column_groups' | 'xy_replicates';

export interface DataGroup {
  name: string;
  rows: Array<Array<number | null>>;
  excluded: boolean[][];
}

export interface DatasetTable {
  id: string;
  title: string;
  source_format: string;
  kind: DatasetKind;
  x_label: string;
  y_label: string;
  x_values: number[];
  row_labels?: string[];
  groups: DataGroup[];
}

export type PlotKind =
  | 'bar_with_points'
  | 'box_whisker'
  | 'violin'
  | 'heatmap'
  | 'dose_response_4pl'
  | 'michaelis_menten'
  | 'linear_fit'
  | 'kaplan_meier';

export interface PlotStyle {
  width_mm: number;
  height_mm: number;
  font_family: string;
  font_size_pt: number;
  palette: string[];
  axis_color: string;
  error_bar_mode: 'sd' | 'sem';
  show_significance: boolean;
  show_individual_points: boolean;
}

export interface PlotNode {
  node_type: 'plot';
  id: string;
  dataset_ref: string;
  kind: PlotKind;
  position: PointMm;
  style: PlotStyle;
  cached_svg: string;
  summary_line: string;
}

export interface GraphAnalysisResult {
  svg: string;
  summary_line: string;
  group_summaries: Array<{
    name: string;
    summary: {
      n: number;
      mean: number;
      sd: number;
      sem: number;
      median: number;
      q1: number;
      q3: number;
      min: number;
      max: number;
    };
    grubbs_indices: number[];
    rout_indices: number[];
  }>;
  t_test: {
    t_statistic: number;
    df: number;
    p_value: number;
    stars: string;
  } | null;
  paired_t_test?: {
    t_statistic: number;
    df: number;
    p_value: number;
    stars: string;
  } | null;
  mann_whitney: {
    u_statistic: number;
    z_score: number;
    p_value: number;
    stars: string;
  } | null;
  wilcoxon?: {
    w_statistic: number;
    z_score: number;
    p_value: number;
    stars: string;
  } | null;
  anova: {
    f_statistic: number;
    df_between: number;
    df_within: number;
    p_value: number;
    stars: string;
    post_hoc: Array<{
      group_a: number;
      group_b: number;
      label_a: string;
      label_b: string;
      mean_diff: number;
      p_value: number;
      stars: string;
      method: string;
    }>;
  } | null;
  log_rank?: {
    chi_squared: number;
    df: number;
    p_value: number;
    stars: string;
    curves: Array<{
      label: string;
      median_survival: number | null;
    }>;
  } | null;
  four_pl: {
    bottom: number;
    top: number;
    log_ic50: number;
    ic50: number;
    hill_slope: number;
    r_squared: number;
  } | null;
  michaelis_menten: {
    v_max: number;
    k_m: number;
    r_squared: number;
  } | null;
  linear_fit: {
    slope: number;
    intercept: number;
    r_squared: number;
  } | null;
  series_fits?: Array<{
    name: string;
    four_pl: {
      bottom: number;
      top: number;
      ic50: number;
      hill_slope: number;
      r_squared: number;
    } | null;
    michaelis_menten: {
      v_max: number;
      k_m: number;
      r_squared: number;
    } | null;
    linear_fit: {
      slope: number;
      intercept: number;
      r_squared: number;
    } | null;
  }>;
}

export interface ConnectorNode {
  node_type: 'connector';
  id: string;
  source: { endpoint_kind: 'node'; node_id: string; port: unknown } | { endpoint_kind: 'free'; point: PointMm };
  target: { endpoint_kind: 'node'; node_id: string; port: unknown } | { endpoint_kind: 'free'; point: PointMm };
  routing: 'straight' | 'orthogonal' | 'cubic_bezier';
  style: {
    stroke_color: string;
    stroke_width_mm: number;
    dashed: boolean;
    end_padding_mm: number;
    start_arrow: string;
    end_arrow: string;
    badge: { badge_kind: string; text?: string } | null;
    label: string | null;
  };
}

export interface AntibodyNode {
  node_type: 'antibody';
  id: string;
  label: string;
  position: PointMm;
  rotation_rad: number;
  scale: number;
  fab_left_color: string;
  fab_right_color: string;
  fc_color: string;
  hinge_color: string;
  stroke_color: string;
  fab_left_label: string | null;
  fab_right_label: string | null;
  fc_label: string | null;
  conjugate: { kind: string; label: string; color: string } | null;
}

export interface TextSpan {
  text: string;
  bold: boolean;
  italic: boolean;
  script: 'normal' | 'superscript' | 'subscript';
  color: string | null;
  hyperlink: string | null;
}

export interface RichTextNode {
  node_type: 'rich_text';
  id: string;
  position: PointMm;
  font_family: string;
  font_size_pt: number;
  line_height: number;
  default_color: string;
  align: 'left' | 'center' | 'right';
  max_width_mm: number | null;
  spans: TextSpan[];
}

export interface CurvedTextNode {
  node_type: 'curved_text';
  id: string;
  path: BezierPath;
  text: string;
  font_family: string;
  font_size_pt: number;
  color: string;
  letter_spacing_mm: number;
}

export interface TableCell {
  row: number;
  col: number;
  row_span: number;
  col_span: number;
  text: string;
  bold: boolean;
  background_color: string | null;
  align: 'left' | 'center' | 'right';
}

export interface TableNode {
  node_type: 'table';
  id: string;
  position: PointMm;
  col_widths_mm: number[];
  row_heights_mm: number[];
  font_family: string;
  font_size_pt: number;
  border_color: string;
  text_color: string;
  header_bg_color: string;
  cells: TableCell[];
}

export interface ShapeNode {
  node_type: 'shape';
  id: string;
  name: string;
  kind: 'rectangle' | 'ellipse' | 'rounded_box' | 'zoom_loupe' | 'brace_left' | 'brace_right';
  bounds: RectMm;
  rotation_rad: number;
  fill_color: string;
  stroke_color: string;
  stroke_width_mm: number;
  corner_radius_mm: number;
  opacity: number;
  eraser_strokes: EraserStroke[];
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

export interface ExplodedBrushNode {
  node_type: 'exploded_brush';
  id: string;
  name: string;
  lipids: ExplodedLipid[];
}

export interface ScaleBarSpec {
  enabled: boolean;
  label: string;
  bar_width_fraction: number;
  color: string;
  show_backdrop: boolean;
}

export interface ImageCrop {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

export interface LadderMarker {
  label: string;
  y_fraction: number;
}

export interface GelAnnotation {
  enabled: boolean;
  lanes: string[];
  ladder_markers: LadderMarker[];
  label_color: string;
}

export interface ImageNode {
  node_type: 'image';
  id: string;
  name: string;
  data_uri: string;
  position: PointMm;
  width_mm: number;
  height_mm: number;
  rotation_rad: number;
  opacity: number;
  brightness: number;
  contrast: number;
  crop: ImageCrop;
  scale_bar: ScaleBarSpec | null;
  gel_annotation?: GelAnnotation | null;
}

export interface VectorPathNode {
  node_type: 'vector_path';
  id: string;
  name: string;
  path: BezierPath;
  stroke_color: string;
  stroke_width_mm: number;
  fill_color: string | null;
  dashed: boolean;
  end_arrow: string;
  opacity: number;
}

export type SceneNode =
  | MembraneNode
  | ParametricBrushNode
  | ProteinNode
  | IconNode
  | Mol3dNode
  | PlotNode
  | ImageNode
  | VectorPathNode
  | ConnectorNode
  | AntibodyNode
  | RichTextNode
  | CurvedTextNode
  | TableNode
  | ShapeNode
  | ExplodedBrushNode;

export type LicensePolicy = 'CC0_ONLY' | 'CC_BY_SAFE' | 'UNRESTRICTED';

export interface EmbeddedAsset {
  id: string;
  name: string;
  source: string;
  author: string;
  spdx: string | null;
  doi: string | null;
  url: string | null;
  sha256: string;
  origin: 'registry' | 'local_verified' | 'local_unverified' | 'lab_original';
  modified_by_normalizer: boolean;
  svg_inline: string;
}

export interface PosterSection {
  id: string;
  title: string;
  order: number;
  weight: number;
  accent_color: string;
  node_ids: string[];
}

export interface PosterGridLayout {
  preset: 'a0' | 'us48x36_in';
  orientation: 'landscape' | 'portrait';
  columns: number;
  margin_mm: number;
  gutter_mm: number;
  header_height_mm: number;
  min_body_font_pt: number;
  sections: PosterSection[];
}

export interface SlideMasterConfig {
  aspect_ratio: 'widescreen16x9' | 'standard4x3';
  header_text: string;
  footer_text: string;
  show_slide_numbers: boolean;
  accent_color: string;
}

export interface Artboard {
  id: string;
  name: string;
  width_mm: number;
  height_mm: number;
  background_color: string;
  node_ids: string[];
  speaker_notes?: string | null;
  poster_layout?: PosterGridLayout | null;
}

export interface NodeGroup {
  id: string;
  name: string;
  node_ids: string[];
}

export interface SnapGuide {
  orientation: 'vertical' | 'horizontal';
  positionMm: number;
  startMm: number;
  endMm: number;
}

export interface ReviewReply {
  author: string;
  body: string;
  timestamp_iso: string;
}

export interface ReviewComment {
  id: string;
  artboard_id: string;
  node_id: string | null;
  position: PointMm;
  author: string;
  body: string;
  timestamp_iso: string;
  resolved: boolean;
  replies: ReviewReply[];
}

export interface ProvenanceReport {
  schema_version: string;
  title: string;
  journal_preset: string;
  license_policy: string;
  preflight_passed: boolean;
  error_count: number;
  warning_count: number;
  asset_provenance: Array<{
    asset_id: string;
    name: string;
    author: string;
    source: string;
    spdx: string;
    sha256: string;
    adapted: boolean;
    credit_line: string;
  }>;
  biostatistics_methods: Array<{
    plot_id: string;
    dataset_title: string;
    plot_kind: string;
    source_format: string;
    group_count: number;
    total_observations: number;
    excluded_outliers: number;
    summary_line: string;
  }>;
  mol3d_structures: Array<{
    node_id: string;
    label: string;
    representation: string;
    structure_sha256: string;
    camera_quaternion: [number, number, number, number];
  }>;
  methods_markdown: string;
}

export interface BiofigDocument {
  schema_version: string;
  document_mode: 'illustration' | 'poster' | 'slides';
  meta: {
    title: string;
    journal_preset: string;
    license_policy: LicensePolicy;
    brand_kit_ref: string | null;
    palette_slug: string;
  };
  artboards: Artboard[];
  slide_master?: SlideMasterConfig | null;
  assets: Record<string, EmbeddedAsset>;
  datasets?: Record<string, DatasetTable>;
  groups?: NodeGroup[];
  review_comments?: ReviewComment[];
  nodes: SceneNode[];
}

export interface JournalSpec {
  preset: string;
  label: string;
  width_mm: number;
  default_height_mm: number;
  min_font_pt: number;
  palette_slug: string;
}

export interface TemplateInfo {
  id: string;
  name: string;
  category: string;
  description: string;
  journal_preset: string;
}

export interface BrandKitTheme {
  name: string;
  palette_slug: string;
  primary_color: string;
  secondary_color: string;
  accent_color: string;
  stroke_color: string;
  font_family: string;
  primary_stroke_mm: number;
  detail_stroke_mm: number;
}

export interface PreflightReport {
  passed: boolean;
  strict_passed: boolean;
  error_count: number;
  warning_count: number;
  diagnostics: Array<{
    severity: 'error' | 'warning' | 'info';
    category: string;
    node_id: string | null;
    asset_id: string | null;
    message: string;
  }>;
  attribution: {
    entries: Array<{
      asset_id: string;
      name: string;
      author: string;
      source: string;
      spdx: string;
      adapted: boolean;
      credit_line: string;
    }>;
    plain_text: string;
    markdown: string;
    bibtex: string;
  };
}

export type IconStyleMode = 'biorender_25d' | 'clean_flat' | 'line_art';

export interface IconRecord {
  id: string;
  name: string;
  category: string;
  author: string;
  source: string;
  spdx: string;
  url: string | null;
  sha256: string;
  svg_inline: string;
  aliases?: string;
  quality_score?: number;
}

export interface CanvasFrame {
  bilayers: Record<
    string,
    {
      outer_heads: number[];
      inner_heads: number[];
      tails: number[];
      parted_count: number;
      clamped_count: number;
    }
  >;
  brushes: Record<string, unknown>;
  connectors: Record<
    string,
    {
      start: PointMm;
      end: PointMm;
      start_dir: PointMm;
      end_dir: PointMm;
      midpoint: PointMm;
      points: PointMm[];
      is_cubic: boolean;
    }
  >;
  antibodies: Record<
    string,
    {
      capsules: Array<{
        part: string;
        x: number;
        y: number;
        width: number;
        height: number;
        angle_rad: number;
        color: string;
      }>;
      hinge_bars: Array<[PointMm, PointMm]>;
      conjugate_anchor: PointMm | null;
    }
  >;
  curved_glyphs: Record<
    string,
    Array<{ ch: string; position: PointMm; rotation_rad: number }>
  >;
  bounds: Record<string, RectMm>;
}

export type StudioTool =
  | 'select'
  | 'connect'
  | 'scissors'
  | 'eraser'
  | 'draw_membrane'
  | 'draw_dna'
  | 'draw_rna'
  | 'draw_vessel'
  | 'draw_cells'
  | 'draw_pen'
  | 'draw_curved_text'
  | 'add_antibody'
  | 'add_text'
  | 'add_table'
  | 'add_zoom_loupe'
  | 'add_brace';
