use std::collections::BTreeMap;

use biofig_core::{
    AntibodyGeometry, ArcLengthIndex, BilayerStyle, BiofigDocument, BrushGeometry, EditorCommand,
    EditorSession, EmbeddedAsset, JournalPreset, JournalSpec, Leaflet, PlacedGlyph, PointMm,
    RectMm, RoutedConnector, SCIENTIFIC_SYMBOLS, SceneNode, SceneState, SnapConfig,
    TransmembraneProtein, Vec2Mm, apply_subicon_overrides, generate_bilayer,
    generate_brush_geometry, render_document_to_svg, route_connector, run_preflight,
};
use biofig_normalize::{JournalPalette, NormalizeOptions, StrokePolicy, normalize_svg};
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[derive(Serialize)]
struct PackedBilayer {
    outer_heads: Vec<f32>,
    inner_heads: Vec<f32>,
    tails: Vec<f32>,
    parted_count: usize,
    clamped_count: usize,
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
    serde_wasm_bindgen::to_value(&specs).map_err(|err| JsValue::from_str(&err.to_string()))
}

#[wasm_bindgen]
pub fn scientific_symbols() -> Result<JsValue, JsValue> {
    serde_wasm_bindgen::to_value(&SCIENTIFIC_SYMBOLS)
        .map_err(|err| JsValue::from_str(&err.to_string()))
}

#[wasm_bindgen]
pub fn normalize_svg_to_palette(
    raw_svg: &str,
    palette_slug: &str,
    source_spdx: Option<String>,
) -> Result<JsValue, JsValue> {
    let palette = match palette_slug {
        "cell" => JournalPalette::Cell,
        "science" => JournalPalette::Science,
        "okabe_ito" => JournalPalette::OkabeIto,
        _ => JournalPalette::Nature,
    };
    let options = NormalizeOptions {
        palette,
        stroke_policy: StrokePolicy::default(),
        source_spdx,
    };
    let normalized = normalize_svg(raw_svg, &options)
        .map_err(|err| JsValue::from_str(&err.to_string()))?;
    serde_wasm_bindgen::to_value(&normalized).map_err(|err| JsValue::from_str(&err.to_string()))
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
        serde_wasm_bindgen::to_value(&self.scene).map_err(|err| JsValue::from_str(&err.to_string()))
    }

    pub fn build_render_pack(&self) -> Result<JsValue, JsValue> {
        let pack = self.scene.pack_render_frame();
        serde_wasm_bindgen::to_value(&pack).map_err(|err| JsValue::from_str(&err.to_string()))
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

    pub fn export_canonical_json(&self) -> Result<String, JsValue> {
        self.session
            .document
            .to_canonical_json()
            .map_err(|err| JsValue::from_str(&err.to_string()))
    }

    pub fn export_svg(&self) -> String {
        render_document_to_svg(&self.session.document, None)
    }

    pub fn get_document(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&self.session.document)
            .map_err(|err| JsValue::from_str(&err.to_string()))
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
        serde_wasm_bindgen::to_value(&ids).map_err(|err| JsValue::from_str(&err.to_string()))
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
        let pointer = PointMm::new(x_mm, y_mm);
        let currently_snapped = match self.session.document.find_node(protein_id) {
            Some(SceneNode::Protein(p)) => p.snapped_membrane_id.clone(),
            _ => return false,
        };

        let mut best: Option<(String, f64, f64, PointMm, Vec2Mm)> = None;
        for node in &self.session.document.nodes {
            if let SceneNode::Membrane(membrane) = node {
                let index = ArcLengthIndex::build(&membrane.path);
                if let Some(proj) = index.project(pointer) {
                    let threshold = if currently_snapped.as_deref() == Some(membrane.id.as_str()) {
                        self.snap_config.release_distance_mm
                    } else {
                        self.snap_config.snap_distance_mm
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

        if let Some(SceneNode::Protein(protein)) = self.session.document.find_node_mut(protein_id) {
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

    pub fn move_membrane_control_point(
        &mut self,
        membrane_id: &str,
        segment_index: usize,
        point_index: usize,
        x_mm: f64,
        y_mm: f64,
    ) -> bool {
        let next = PointMm::new(x_mm, y_mm);
        let updated_path = {
            let Some(SceneNode::Membrane(membrane)) =
                self.session.document.find_node_mut(membrane_id)
            else {
                return false;
            };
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
                    }
                }
                1 => membrane.path.segments[segment_index].p1 = next,
                2 => membrane.path.segments[segment_index].p2 = next,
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
                    }
                }
                _ => return false,
            }
            membrane.path.clone()
        };

        let index = ArcLengthIndex::build(&updated_path);
        for node in &mut self.session.document.nodes {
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

    pub fn run_preflight(&self) -> Result<JsValue, JsValue> {
        let report = run_preflight(&self.session.document);
        serde_wasm_bindgen::to_value(&report).map_err(|err| JsValue::from_str(&err.to_string()))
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
        serde_wasm_bindgen::to_value(&frame).map_err(|err| JsValue::from_str(&err.to_string()))
    }
}

impl Default for WasmBiofigEditor {
    fn default() -> Self {
        Self::new()
    }
}
