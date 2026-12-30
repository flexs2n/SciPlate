use std::collections::BTreeMap;

use biofig_core::{
    AntibodyGeometry, BilayerStyle, BiofigDocument, BrandKitTheme, BrushGeometry, EditorCommand,
    EditorSession, EmbeddedAsset, JournalPreset, JournalSpec, Leaflet, Mol3dNode, PlacedGlyph,
    PlotNode, PointMm, PosterOrientation, PosterSizePreset, RectMm, RoutedConnector,
    SCIENTIFIC_SYMBOLS, SceneNode, SceneState, SlideAspectRatio, SnapConfig, TransmembraneProtein,
    apply_subicon_overrides, build_conference_poster_document, build_pathway_template,
    build_slide_deck_document, builtin_brand_kits, expand_search_terms,
    export_nodes_to_standalone_svg, extract_named_groups, fit_freehand_bezier, generate_bilayer,
    generate_brush_geometry, generate_provenance_report, list_pathway_templates,
    move_membrane_control_point_in_doc, move_path_control_point_in_doc,
    move_protein_with_snap_in_doc, render_document_to_svg, route_connector, run_preflight,
    suggest_matching_templates,
};
use biofig_mol3d::{
    Mol3dRenderConfig, MolRepresentation, Quat, parse_auto, render_cel_svg, sample_caffeine_sdf,
    sample_gpcr_helix_bundle_pdb,
};
use biofig_normalize::{JournalPalette, NormalizeOptions, StrokePolicy, StyleMode, normalize_svg};
use biofig_stats::{
    DatasetKind, DatasetTable, DescriptiveSummary, FourPlFit, LinearFit, LogRankResult,
    MannWhitneyResult, MichaelisMentenFit, OneWayAnovaResult, PlotKind, PlotStyle, PostHocMethod,
    SurvivalObservation, TTestResult, WilcoxonSignedRankResult, detect_outliers_grubbs,
    detect_outliers_rout, fit_4pl_dose_response, fit_linear, fit_michaelis_menten, log_rank_test,
    mann_whitney_u, one_way_anova_with_method, paired_t_test, parse_csv, parse_prism_zip_bytes,
    parse_pzfx, parse_xlsx_bytes, render_plot_svg, sample_anova_groups_dataset,
    sample_dose_response_dataset, sample_michaelis_menten_dataset, sample_rnaseq_heatmap_dataset,
    sample_survival_dataset, summarize_values, unpaired_t_test, wilcoxon_signed_rank,
};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

fn to_js<T: Serialize + ?Sized>(value: &T) -> Result<JsValue, JsValue> {
    value
        .serialize(&serde_wasm_bindgen::Serializer::new().serialize_maps_as_objects(true))
        .map_err(|err| JsValue::from_str(&err.to_string()))
}

#[derive(Deserialize)]
struct Mol3dUpsertParams {
    id: String,
    label: String,
    format: String,
    content: String,
    x_mm: f64,
    y_mm: f64,
    size_mm: f64,
    representation: String,
    show_ligands: bool,
    camera_quaternion: [f64; 4],
}

#[derive(Serialize)]
struct PackedBilayer {
    outer_heads: Vec<f32>,
    inner_heads: Vec<f32>,
    tails: Vec<f32>,
    parted_count: usize,
    clamped_count: usize,
}

#[derive(Serialize)]
struct GroupStatSummary {
    name: String,
    summary: DescriptiveSummary,
    grubbs_indices: Vec<usize>,
    rout_indices: Vec<usize>,
}

#[derive(Serialize)]
struct SeriesRegressionSummary {
    name: String,
    four_pl: Option<FourPlFit>,
    michaelis_menten: Option<MichaelisMentenFit>,
    linear_fit: Option<LinearFit>,
}

#[derive(Deserialize, Default)]
struct GraphAnalysisOptions {
    #[serde(default)]
    paired: bool,
    #[serde(default)]
    post_hoc_method: String,
    #[serde(default)]
    control_group_index: usize,
}

#[derive(Serialize)]
struct GraphAnalysisResult {
    svg: String,
    summary_line: String,
    group_summaries: Vec<GroupStatSummary>,
    t_test: Option<TTestResult>,
    paired_t_test: Option<TTestResult>,
    mann_whitney: Option<MannWhitneyResult>,
    wilcoxon: Option<WilcoxonSignedRankResult>,
    anova: Option<OneWayAnovaResult>,
    log_rank: Option<LogRankResult>,
    four_pl: Option<FourPlFit>,
    michaelis_menten: Option<MichaelisMentenFit>,
    linear_fit: Option<LinearFit>,
    series_fits: Vec<SeriesRegressionSummary>,
}

#[derive(Serialize)]
struct FlaggedOutliersResult {
    dataset: DatasetTable,
    flagged_count: usize,
}

#[derive(Serialize)]
struct CanvasFrame {
    bilayers: BTreeMap<String, PackedBilayer>,
    brushes: BTreeMap<String, BrushGeometry>,
    connectors: BTreeMap<String, RoutedConnector>,
    antibodies: BTreeMap<String, AntibodyGeometry>,
    curved_glyphs: BTreeMap<String, Vec<PlacedGlyph>>,
    bounds: BTreeMap<String, RectMm>,
}

#[wasm_bindgen]
pub fn kernel_version() -> String {
    biofig_core::VERSION.to_string()
}

#[wasm_bindgen]
pub fn journal_presets() -> Result<JsValue, JsValue> {
    let specs: Vec<JournalSpec> = JournalPreset::all_standard()
        .iter()
        .map(|p| p.spec())
        .collect();
    to_js(&specs)
}

#[wasm_bindgen]
pub fn scientific_symbols() -> Result<JsValue, JsValue> {
    to_js(&SCIENTIFIC_SYMBOLS)
}

#[wasm_bindgen]
pub fn list_templates() -> Result<JsValue, JsValue> {
    to_js(&list_pathway_templates())
}

#[wasm_bindgen]
pub fn render_template_thumbnail(template_id: &str) -> Result<String, JsValue> {
    let doc = build_pathway_template(template_id)
        .ok_or_else(|| JsValue::from_str("unknown template id"))?;
    Ok(render_document_to_svg(&doc, None))
}

#[wasm_bindgen]
pub fn list_brand_kits() -> Result<JsValue, JsValue> {
    to_js(&builtin_brand_kits())
}

#[wasm_bindgen]
pub fn sample_pdb_structure() -> String {
    sample_gpcr_helix_bundle_pdb()
}

#[wasm_bindgen]
pub fn sample_sdf_structure() -> String {
    sample_caffeine_sdf()
}

#[wasm_bindgen]
pub fn fit_freehand_path(
    points_js: JsValue,
    tolerance_mm: f64,
    allow_close: bool,
) -> Result<JsValue, JsValue> {
    let pts: Vec<PointMm> = serde_wasm_bindgen::from_value(points_js)
        .map_err(|err| JsValue::from_str(&err.to_string()))?;
    let path = fit_freehand_bezier(&pts, tolerance_mm, allow_close)
        .ok_or_else(|| JsValue::from_str("at least 2 distinct points required"))?;
    to_js(&path)
}

#[wasm_bindgen]
pub fn sample_graph_datasets() -> Result<JsValue, JsValue> {
    let list = vec![
        sample_dose_response_dataset(),
        sample_anova_groups_dataset(),
        sample_michaelis_menten_dataset(),
        sample_survival_dataset(),
        sample_rnaseq_heatmap_dataset(),
    ];
    to_js(&list)
}

#[wasm_bindgen]
pub fn parse_graph_csv(id: &str, title: &str, raw_csv: &str) -> Result<JsValue, JsValue> {
    let ds = parse_csv(id, title, raw_csv).map_err(|err| JsValue::from_str(&err.to_string()))?;
    to_js(&ds)
}

#[wasm_bindgen]
pub fn parse_graph_pzfx(id: &str, raw_xml: &str) -> Result<JsValue, JsValue> {
    let ds = parse_pzfx(id, raw_xml).map_err(|err| JsValue::from_str(&err.to_string()))?;
    to_js(&ds)
}

#[wasm_bindgen]
pub fn parse_graph_xlsx(id: &str, title: &str, bytes: &[u8]) -> Result<JsValue, JsValue> {
    let ds = parse_xlsx_bytes(id, title, bytes).map_err(|err| JsValue::from_str(&err.to_string()))?;
    to_js(&ds)
}

#[wasm_bindgen]
pub fn parse_graph_prism(id: &str, bytes: &[u8]) -> Result<JsValue, JsValue> {
    let ds = parse_prism_zip_bytes(id, bytes).map_err(|err| JsValue::from_str(&err.to_string()))?;
    to_js(&ds)
}

#[wasm_bindgen]
pub fn analyze_dataset_stats(
    dataset_js: JsValue,
    plot_kind_str: &str,
    style_js: JsValue,
) -> Result<JsValue, JsValue> {
    analyze_dataset_stats_with_options(dataset_js, plot_kind_str, style_js, JsValue::NULL)
}

#[wasm_bindgen]
pub fn analyze_dataset_stats_with_options(
    dataset_js: JsValue,
    plot_kind_str: &str,
    style_js: JsValue,
    options_js: JsValue,
) -> Result<JsValue, JsValue> {
    let dataset: DatasetTable = serde_wasm_bindgen::from_value(dataset_js)
        .map_err(|err| JsValue::from_str(&err.to_string()))?;
    let style: PlotStyle = if style_js.is_null() || style_js.is_undefined() {
        PlotStyle::default()
    } else {
        serde_wasm_bindgen::from_value(style_js)
            .map_err(|err| JsValue::from_str(&err.to_string()))?
    };
    let options: GraphAnalysisOptions = if options_js.is_null() || options_js.is_undefined() {
        GraphAnalysisOptions::default()
    } else {
        serde_wasm_bindgen::from_value(options_js)
            .map_err(|err| JsValue::from_str(&err.to_string()))?
    };
    let plot_kind = parse_plot_kind(plot_kind_str);
    let rendered = render_plot_svg(&dataset, plot_kind, &style);

    let mut group_summaries = Vec::with_capacity(dataset.groups.len());
    let mut group_labels = Vec::with_capacity(dataset.groups.len());
    let mut group_values = Vec::with_capacity(dataset.groups.len());

    for group in &dataset.groups {
        let vals = group.active_values();
        let grubbs_indices = detect_outliers_grubbs(&vals, 0.05)
            .into_iter()
            .map(|o| o.index)
            .collect();
        let rout_indices = detect_outliers_rout(&vals, 1.0)
            .into_iter()
            .map(|o| o.index)
            .collect();
        if let Ok(summary) = summarize_values(&vals) {
            group_summaries.push(GroupStatSummary {
                name: group.name.clone(),
                summary,
                grubbs_indices,
                rout_indices,
            });
        }
        group_labels.push(group.name.clone());
        group_values.push(vals);
    }

    let post_hoc_method = match options.post_hoc_method.as_str() {
        "dunnett" => PostHocMethod::Dunnett {
            control_index: options.control_group_index,
        },
        "sidak" => PostHocMethod::Sidak,
        _ => PostHocMethod::TukeyHsd,
    };

    let (t_test, paired_t, mann_whitney, wilcoxon, anova) =
        if dataset.kind == DatasetKind::ColumnGroups {
            if group_values.len() == 2 {
                let unpaired = unpaired_t_test(&group_values[0], &group_values[1], true).ok();
                let paired_res = if options.paired {
                    paired_t_test(&group_values[0], &group_values[1]).ok()
                } else {
                    None
                };
                let mw = mann_whitney_u(&group_values[0], &group_values[1]).ok();
                let wilc = if options.paired {
                    wilcoxon_signed_rank(&group_values[0], &group_values[1]).ok()
                } else {
                    None
                };
                (unpaired, paired_res, mw, wilc, None)
            } else if group_values.len() >= 3 {
                (
                    None,
                    None,
                    None,
                    None,
                    one_way_anova_with_method(&group_labels, &group_values, post_hoc_method).ok(),
                )
            } else {
                (None, None, None, None, None)
            }
        } else {
            (None, None, None, None, None)
        };

    let log_rank = if plot_kind == PlotKind::KaplanMeier {
        let mut surv_groups: Vec<(&str, Vec<SurvivalObservation>)> = Vec::new();
        for group in &dataset.groups {
            let mut obs = Vec::new();
            for (r_idx, row) in group.rows.iter().enumerate() {
                if let Some(&time) = dataset.x_values.get(r_idx) {
                    for (c_idx, cell) in row.iter().enumerate() {
                        let excl = group
                            .excluded
                            .get(r_idx)
                            .and_then(|r| r.get(c_idx))
                            .copied()
                            .unwrap_or(false);
                        if !excl
                            && let Some(val) = cell
                            && val.is_finite()
                        {
                            obs.push(SurvivalObservation {
                                time,
                                event: *val >= 0.5,
                            });
                        }
                    }
                }
            }
            if !obs.is_empty() {
                surv_groups.push((group.name.as_str(), obs));
            }
        }
        log_rank_test(&surv_groups).ok()
    } else {
        None
    };

    let mut series_fits = Vec::new();
    let (four_pl, michaelis_menten, linear_fit) =
        if dataset.kind == DatasetKind::XyReplicates && plot_kind != PlotKind::KaplanMeier {
            for (idx, group) in dataset.groups.iter().enumerate() {
                let pts = dataset.xy_points(idx);
                series_fits.push(SeriesRegressionSummary {
                    name: group.name.clone(),
                    four_pl: fit_4pl_dose_response(&pts).ok(),
                    michaelis_menten: fit_michaelis_menten(&pts).ok(),
                    linear_fit: fit_linear(&pts).ok(),
                });
            }
            let first = series_fits.first();
            (
                first.and_then(|s| s.four_pl.clone()),
                first.and_then(|s| s.michaelis_menten.clone()),
                first.and_then(|s| s.linear_fit.clone()),
            )
        } else {
            (None, None, None)
        };

    let result = GraphAnalysisResult {
        svg: rendered.svg,
        summary_line: rendered.summary_line,
        group_summaries,
        t_test,
        paired_t_test: paired_t,
        mann_whitney,
        wilcoxon,
        anova,
        log_rank,
        four_pl,
        michaelis_menten,
        linear_fit,
        series_fits,
    };
    to_js(&result)
}

#[wasm_bindgen]
pub fn flag_dataset_outliers(dataset_js: JsValue, method: &str) -> Result<JsValue, JsValue> {
    let mut dataset: DatasetTable = serde_wasm_bindgen::from_value(dataset_js)
        .map_err(|err| JsValue::from_str(&err.to_string()))?;
    let mut flagged_count = 0usize;

    for group in &mut dataset.groups {
        let mut active_coords = Vec::new();
        let mut active_vals = Vec::new();
        for (r_idx, row) in group.rows.iter().enumerate() {
            for (c_idx, cell) in row.iter().enumerate() {
                let excl = group
                    .excluded
                    .get(r_idx)
                    .and_then(|r| r.get(c_idx))
                    .copied()
                    .unwrap_or(false);
                if !excl
                    && let Some(val) = cell
                    && val.is_finite()
                {
                    active_coords.push((r_idx, c_idx));
                    active_vals.push(*val);
                }
            }
        }
        let outliers = if method == "rout" {
            detect_outliers_rout(&active_vals, 1.0)
        } else {
            detect_outliers_grubbs(&active_vals, 0.05)
        };
        for out in outliers {
            if let Some(&(r_idx, c_idx)) = active_coords.get(out.index) {
                group.set_excluded(r_idx, c_idx, true);
                flagged_count += 1;
            }
        }
    }

    to_js(&FlaggedOutliersResult {
        dataset,
        flagged_count,
    })
}

fn parse_plot_kind(raw: &str) -> PlotKind {
    match raw {
        "box_whisker" => PlotKind::BoxWhisker,
        "violin" => PlotKind::Violin,
        "heatmap" => PlotKind::Heatmap,
        "dose_response_4pl" => PlotKind::DoseResponse4pl,
        "michaelis_menten" => PlotKind::MichaelisMenten,
        "linear_fit" => PlotKind::LinearFit,
        "kaplan_meier" => PlotKind::KaplanMeier,
        _ => PlotKind::BarWithPoints,
    }
}

#[wasm_bindgen]
pub fn rotate_mol3d_quaternion(quat_js: JsValue, dx_rad: f64, dy_rad: f64) -> Result<JsValue, JsValue> {
    let arr: [f64; 4] = serde_wasm_bindgen::from_value(quat_js)
        .map_err(|err| JsValue::from_str(&err.to_string()))?;
    let next = Quat::from_array(arr).apply_trackball_drag(dx_rad, dy_rad);
    to_js(&next.to_array())
}

#[wasm_bindgen]
pub fn render_mol3d_preview(
    raw_content: &str,
    format_hint: Option<String>,
    config_js: JsValue,
) -> Result<String, JsValue> {
    let config: Mol3dRenderConfig = serde_wasm_bindgen::from_value(config_js)
        .map_err(|err| JsValue::from_str(&err.to_string()))?;
    let structure = parse_auto(raw_content, format_hint.as_deref(), "Preview")
        .map_err(|err| JsValue::from_str(&err.to_string()))?;
    Ok(render_cel_svg(&structure, &config))
}

#[wasm_bindgen]
pub fn expand_bio_search_terms(query: &str) -> Result<JsValue, JsValue> {
    to_js(&expand_search_terms(query))
}

#[wasm_bindgen]
pub fn suggest_templates_for_query(query: &str, limit: usize) -> Result<JsValue, JsValue> {
    to_js(&suggest_matching_templates(query, limit))
}

#[wasm_bindgen]
pub fn normalize_svg_to_palette(
    raw_svg: &str,
    palette_slug: &str,
    source_spdx: Option<String>,
    style_mode: Option<String>,
) -> Result<JsValue, JsValue> {
    let palette = match palette_slug {
        "cell" => JournalPalette::Cell,
        "science" => JournalPalette::Science,
        "okabe_ito" => JournalPalette::OkabeIto,
        _ => JournalPalette::Nature,
    };
    let resolved_style = style_mode
        .as_deref()
        .map(StyleMode::from_slug)
        .unwrap_or(StyleMode::BioRender25D);
    let options = NormalizeOptions {
        palette,
        stroke_policy: StrokePolicy::default(),
        source_spdx,
        style_mode: resolved_style,
    };
    let normalized = normalize_svg(raw_svg, &options)
        .map_err(|err| JsValue::from_str(&err.to_string()))?;
    to_js(&normalized)
}

#[wasm_bindgen]
pub struct WasmBilayerEngine {
    scene: SceneState,
}

#[wasm_bindgen]
impl WasmBilayerEngine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            scene: SceneState::default_demo_scene(),
        }
    }

    pub fn load_wave_preset(&mut self) {
        self.scene = SceneState::default_demo_scene();
    }

    pub fn load_vesicle_preset(&mut self) {
        self.scene = SceneState::closed_vesicle_demo_scene();
    }

    pub fn move_control_point(
        &mut self,
        membrane_id: &str,
        segment_index: usize,
        point_index: usize,
        x_mm: f64,
        y_mm: f64,
    ) -> bool {
        self.scene.move_control_point(
            membrane_id,
            segment_index,
            point_index,
            PointMm::new(x_mm, y_mm),
        )
    }

    pub fn move_protein(&mut self, protein_id: &str, x_mm: f64, y_mm: f64) -> bool {
        self.scene.move_protein(protein_id, PointMm::new(x_mm, y_mm))
    }

    pub fn scissors_cut(&mut self, membrane_id: &str, x_mm: f64, y_mm: f64) -> bool {
        self.scene
            .scissors_cut(membrane_id, PointMm::new(x_mm, y_mm))
    }

    pub fn explode_membrane(&mut self, membrane_id: &str) -> bool {
        self.scene.explode_membrane(membrane_id)
    }

    pub fn update_style(&mut self, membrane_id: &str, style_js: JsValue) -> Result<bool, JsValue> {
        let style: BilayerStyle = serde_wasm_bindgen::from_value(style_js)
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        Ok(self.scene.update_style(membrane_id, style))
    }

    pub fn get_scene_state(&self) -> Result<JsValue, JsValue> {
        to_js(&self.scene)
    }

    pub fn build_render_pack(&self) -> Result<JsValue, JsValue> {
        let pack = self.scene.pack_render_frame();
        to_js(&pack)
    }
}

impl Default for WasmBilayerEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
pub struct WasmBiofigEditor {
    session: EditorSession,
    snap_config: SnapConfig,
}

#[wasm_bindgen]
impl WasmBiofigEditor {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            session: EditorSession::showcase(),
            snap_config: SnapConfig::default(),
        }
    }

    pub fn load_json(&mut self, raw_json: &str) -> Result<(), JsValue> {
        let doc = BiofigDocument::from_json(raw_json)
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        self.session = EditorSession::new(doc);
        Ok(())
    }

    pub fn load_template(&mut self, template_id: &str) -> Result<bool, JsValue> {
        if let Some(doc) = build_pathway_template(template_id) {
            self.session = EditorSession::new(doc);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn apply_brand_kit(&mut self, kit_js: JsValue) -> Result<(), JsValue> {
        let kit: BrandKitTheme = serde_wasm_bindgen::from_value(kit_js)
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        self.session.document.meta.palette_slug = kit.palette_slug.clone();
        self.session.document.meta.brand_kit_ref = Some(kit.name.clone());
        for node in &mut self.session.document.nodes {
            match node {
                SceneNode::Membrane(m) => {
                    m.style.outer_head_color = kit.primary_color.clone();
                    m.style.inner_head_color = kit.secondary_color.clone();
                    m.style.head_stroke_color = kit.stroke_color.clone();
                }
                SceneNode::ParametricBrush(b) => {
                    b.style.primary_color = kit.primary_color.clone();
                    b.style.secondary_color = kit.secondary_color.clone();
                    b.style.accent_color = kit.accent_color.clone();
                    b.style.stroke_color = kit.stroke_color.clone();
                }
                SceneNode::Connector(c) => {
                    c.style.stroke_color = kit.stroke_color.clone();
                }
                SceneNode::Mol3d(mol) => {
                    mol.outline_color = kit.stroke_color.clone();
                    mol.chain_palette = vec![
                        kit.primary_color.clone(),
                        kit.secondary_color.clone(),
                        kit.accent_color.clone(),
                    ];
                    let _ = mol.rebake_from_inline();
                }
                SceneNode::Plot(plot) => {
                    plot.style.font_family = kit.font_family.clone();
                    plot.style.axis_color = kit.stroke_color.clone();
                    plot.style.palette = vec![
                        kit.primary_color.clone(),
                        kit.secondary_color.clone(),
                        kit.accent_color.clone(),
                        "#E9C46A".to_string(),
                        "#6D597A".to_string(),
                    ];
                    if let Some(ds) = self.session.document.datasets.get(&plot.dataset_ref) {
                        plot.rebuild_from_dataset(ds);
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub fn upsert_mol3d_node(&mut self, params_js: JsValue) -> Result<(), JsValue> {
        let params: Mol3dUpsertParams = serde_wasm_bindgen::from_value(params_js)
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        let rep = match params.representation.as_str() {
            "surface" => MolRepresentation::Surface,
            "ball_and_stick" => MolRepresentation::BallAndStick,
            _ => MolRepresentation::Cartoon,
        };
        let mut node = Mol3dNode::from_inline_structure(
            &params.id,
            &params.label,
            &params.format,
            &params.content,
            PointMm::new(params.x_mm, params.y_mm),
            params.size_mm,
        )
        .map_err(|err| JsValue::from_str(&err.to_string()))?;
        node.representation = rep;
        node.show_ligands = params.show_ligands;
        node.camera_quaternion = params.camera_quaternion;
        let _ = node.rebake_from_inline();

        if self.session.document.find_node(&params.id).is_some() {
            self.session.execute(EditorCommand::ReplaceNode {
                node: SceneNode::Mol3d(node),
            });
        } else {
            let artboard_id = self
                .session
                .document
                .artboards
                .first()
                .map(|b| b.id.clone())
                .unwrap_or_else(|| "board_1".to_string());
            self.session.execute(EditorCommand::AddNode {
                artboard_id,
                node: SceneNode::Mol3d(node),
            });
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_plot_and_dataset(
        &mut self,
        artboard_id: &str,
        dataset_js: JsValue,
        plot_id: &str,
        plot_kind_str: &str,
        x_mm: f64,
        y_mm: f64,
        style_js: JsValue,
    ) -> Result<String, JsValue> {
        let dataset: DatasetTable = serde_wasm_bindgen::from_value(dataset_js)
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        let style: PlotStyle = if style_js.is_null() || style_js.is_undefined() {
            PlotStyle::default()
        } else {
            serde_wasm_bindgen::from_value(style_js)
                .map_err(|err| JsValue::from_str(&err.to_string()))?
        };
        let kind = parse_plot_kind(plot_kind_str);
        let plot = PlotNode::from_dataset(plot_id, &dataset, kind, PointMm::new(x_mm, y_mm), style);
        let summary = plot.summary_line.clone();

        self.session.execute(EditorCommand::UpsertDataset { dataset });
        self.session.execute(EditorCommand::UpsertPlot {
            artboard_id: artboard_id.to_string(),
            plot,
        });
        Ok(summary)
    }

    pub fn export_canonical_json(&self) -> Result<String, JsValue> {
        self.session
            .document
            .to_canonical_json()
            .map_err(|err| JsValue::from_str(&err.to_string()))
    }

    pub fn export_svg(&self) -> String {
        render_document_to_svg(&self.session.document, None)
    }

    pub fn export_artboard_svg(&self, artboard_id: &str) -> String {
        render_document_to_svg(&self.session.document, Some(artboard_id))
    }

    pub fn switch_document_mode(&mut self, mode: &str) -> bool {
        match mode {
            "illustration" => {
                self.session = EditorSession::showcase();
                true
            }
            "poster" => {
                let poster = build_conference_poster_document(
                    PosterSizePreset::A0,
                    PosterOrientation::Landscape,
                );
                self.session = EditorSession::new(poster);
                true
            }
            "slides" => {
                let deck = build_slide_deck_document(SlideAspectRatio::Widescreen16x9);
                self.session = EditorSession::new(deck);
                true
            }
            _ => false,
        }
    }

    pub fn poster_section_rects(&self, artboard_id: &str) -> Result<JsValue, JsValue> {
        let rects = self
            .session
            .document
            .artboards
            .iter()
            .find(|b| b.id == artboard_id)
            .and_then(|board| {
                board
                    .poster_layout
                    .as_ref()
                    .map(|l| l.compute_section_rects(board.width_mm, board.height_mm))
            })
            .unwrap_or_default();
        to_js(&rects)
    }

    pub fn get_document(&self) -> Result<JsValue, JsValue> {
        to_js(&self.session.document)
    }

    pub fn execute_command(&mut self, cmd_js: JsValue) -> Result<bool, JsValue> {
        let cmd: EditorCommand = serde_wasm_bindgen::from_value(cmd_js)
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        Ok(self.session.execute(cmd))
    }

    pub fn undo(&mut self) -> bool {
        self.session.undo()
    }

    pub fn redo(&mut self) -> bool {
        self.session.redo()
    }

    pub fn can_undo(&self) -> bool {
        self.session.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.session.can_redo()
    }

    pub fn begin_interactive_gesture(&mut self) {
        self.session.push_undo_snapshot();
    }

    pub fn transform_node_live(
        &mut self,
        node_id: &str,
        width_mm: Option<f64>,
        height_mm: Option<f64>,
        rotation_rad: Option<f64>,
    ) -> bool {
        self.session
            .apply_transform_node(node_id, width_mm, height_mm, rotation_rad)
    }

    pub fn register_asset(&mut self, asset_js: JsValue) -> Result<(), JsValue> {
        let asset: EmbeddedAsset = serde_wasm_bindgen::from_value(asset_js)
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        self.session.document.register_asset(asset);
        Ok(())
    }

    pub fn render_styled_icon_svg(&self, node_id: &str) -> String {
        let Some(SceneNode::Icon(icon)) = self.session.document.find_node(node_id) else {
            return String::new();
        };
        let Some(asset) = self.session.document.assets.get(&icon.asset_ref) else {
            return String::new();
        };
        apply_subicon_overrides(
            &asset.svg_inline,
            &icon.group_overrides,
            &icon.role_overrides,
        )
    }

    pub fn select_all_same_icon(&self, asset_ref: &str) -> Result<JsValue, JsValue> {
        let ids = self.session.select_all_same_icon(asset_ref);
        to_js(&ids)
    }

    pub fn translate_nodes_live(
        &mut self,
        node_ids_js: JsValue,
        dx_mm: f64,
        dy_mm: f64,
    ) -> Result<bool, JsValue> {
        let ids: Vec<String> = serde_wasm_bindgen::from_value(node_ids_js)
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        let mut moved = false;
        for id in ids {
            if let Some(node) = self.session.document.find_node_mut(&id) {
                node.translate(dx_mm, dy_mm);
                moved = true;
            }
        }
        Ok(moved)
    }

    pub fn move_protein_with_snap(&mut self, protein_id: &str, x_mm: f64, y_mm: f64) -> bool {
        move_protein_with_snap_in_doc(
            &mut self.session.document,
            protein_id,
            PointMm::new(x_mm, y_mm),
            self.snap_config,
        )
    }

    pub fn move_membrane_control_point(
        &mut self,
        membrane_id: &str,
        segment_index: usize,
        point_index: usize,
        x_mm: f64,
        y_mm: f64,
    ) -> bool {
        move_membrane_control_point_in_doc(
            &mut self.session.document,
            membrane_id,
            segment_index,
            point_index,
            PointMm::new(x_mm, y_mm),
        )
    }

    pub fn move_path_control_point(
        &mut self,
        node_id: &str,
        segment_index: usize,
        point_index: usize,
        x_mm: f64,
        y_mm: f64,
    ) -> bool {
        move_path_control_point_in_doc(
            &mut self.session.document,
            node_id,
            segment_index,
            point_index,
            PointMm::new(x_mm, y_mm),
        )
    }

    pub fn run_preflight(&self) -> Result<JsValue, JsValue> {
        let report = run_preflight(&self.session.document);
        to_js(&report)
    }

    pub fn build_canvas_frame(&self) -> Result<JsValue, JsValue> {
        let doc = &self.session.document;
        let proteins: Vec<TransmembraneProtein> = doc
            .nodes
            .iter()
            .filter_map(|n| match n {
                SceneNode::Protein(p) => Some(p.clone()),
                _ => None,
            })
            .collect();

        let mut bilayers = BTreeMap::new();
        let mut brushes = BTreeMap::new();
        let mut connectors = BTreeMap::new();
        let mut antibodies = BTreeMap::new();
        let mut curved_glyphs = BTreeMap::new();
        let mut bounds = BTreeMap::new();

        for node in &doc.nodes {
            if let Some(rect) = node.bounding_box() {
                bounds.insert(node.id().to_string(), rect);
            }
            match node {
                SceneNode::Membrane(m) => {
                    let geom = generate_bilayer(m, &proteins);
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
                        for pt in &lipid.tail_left {
                            tails.push(pt.x as f32);
                            tails.push(pt.y as f32);
                        }
                        for pt in &lipid.tail_right {
                            tails.push(pt.x as f32);
                            tails.push(pt.y as f32);
                        }
                    }
                    bilayers.insert(
                        m.id.clone(),
                        PackedBilayer {
                            outer_heads,
                            inner_heads,
                            tails,
                            parted_count: geom.parted_count,
                            clamped_count: geom.clamped_count,
                        },
                    );
                }
                SceneNode::ParametricBrush(b) => {
                    brushes.insert(b.id.clone(), generate_brush_geometry(b));
                }
                SceneNode::Connector(c) => {
                    if let Some(routed) = route_connector(c, doc) {
                        connectors.insert(c.id.clone(), routed);
                    }
                }
                SceneNode::Antibody(ab) => {
                    antibodies.insert(ab.id.clone(), ab.generate_geometry());
                }
                SceneNode::CurvedText(ct) => {
                    curved_glyphs.insert(ct.id.clone(), ct.layout_glyphs());
                }
                _ => {}
            }
        }

        let frame = CanvasFrame {
            bilayers,
            brushes,
            connectors,
            antibodies,
            curved_glyphs,
            bounds,
        };
        to_js(&frame)
    }

    pub fn list_icon_named_groups(&self, node_id: &str) -> Result<JsValue, JsValue> {
        let groups: Vec<String> = self
            .session
            .document
            .find_node(node_id)
            .and_then(|node| match node {
                SceneNode::Icon(icon) => self
                    .session
                    .document
                    .assets
                    .get(&icon.asset_ref)
                    .map(|asset| extract_named_groups(&asset.svg_inline)),
                _ => None,
            })
            .unwrap_or_default();
        to_js(&groups)
    }

    pub fn export_selection_svg(&self, node_ids_js: JsValue) -> Result<Option<String>, JsValue> {
        let node_ids: Vec<String> = serde_wasm_bindgen::from_value(node_ids_js)
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        Ok(export_nodes_to_standalone_svg(&self.session.document, &node_ids))
    }

    pub fn generate_provenance_report(&self) -> Result<JsValue, JsValue> {
        to_js(&generate_provenance_report(&self.session.document))
    }
}

impl Default for WasmBiofigEditor {
    fn default() -> Self {
        Self::new()
    }
}
