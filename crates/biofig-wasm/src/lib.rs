use biofig_core::{BilayerStyle, PointMm, SceneState};
use biofig_normalize::{JournalPalette, NormalizeOptions, StrokePolicy, normalize_svg};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn kernel_version() -> String {
    biofig_core::VERSION.to_string()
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
