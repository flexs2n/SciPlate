use std::sync::Arc;

use biofig_mol3d::{Mol3dRenderConfig, MolRepresentation, parse_auto, render_cel_svg};
use serde::{Deserialize, Serialize};

use crate::units::{PointMm, RectMm};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "source_kind", rename_all = "snake_case")]
pub enum Mol3dSource {
    RcsbPdb { pdb_id: String },
    AlphaFold { uniprot_id: String },
    LocalFile { path: String, format: String },
    InlineStructure { format: String, content: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mol3dNode {
    pub id: String,
    pub label: String,
    pub source: Mol3dSource,
    pub position: PointMm,
    pub width_mm: f64,
    pub height_mm: f64,
    pub rotation_rad: f64,
    pub camera_quaternion: [f64; 4],
    pub zoom: f64,
    pub representation: MolRepresentation,
    pub show_ligands: bool,
    pub cel_outline_px: f64,
    pub outline_color: String,
    pub chain_palette: Vec<String>,
    pub structure_sha256: String,
    pub cached_svg: Arc<String>,
}

impl Mol3dNode {
    pub fn from_inline_structure(
        id: impl Into<String>,
        label: impl Into<String>,
        format: impl Into<String>,
        content: impl Into<String>,
        position: PointMm,
        size_mm: f64,
    ) -> Result<Self, biofig_mol3d::Mol3dError> {
        let fmt_str = format.into();
        let raw_content = content.into();
        let title = label.into();
        let config = Mol3dRenderConfig::default();
        let structure = parse_auto(&raw_content, Some(&fmt_str), &title)?;
        let cached_svg = Arc::new(render_cel_svg(&structure, &config));

        Ok(Self {
            id: id.into(),
            label: title,
            source: Mol3dSource::InlineStructure {
                format: fmt_str,
                content: raw_content,
            },
            position,
            width_mm: size_mm,
            height_mm: size_mm,
            rotation_rad: 0.0,
            camera_quaternion: config.camera_quat,
            zoom: config.zoom,
            representation: config.representation,
            show_ligands: config.show_ligands,
            cel_outline_px: config.cel_outline_px,
            outline_color: config.outline_color,
            chain_palette: config.chain_palette,
            structure_sha256: String::new(),
            cached_svg,
        })
    }

    pub fn bounding_box(&self) -> RectMm {
        RectMm::new(
            self.position.x - self.width_mm * 0.5,
            self.position.y - self.height_mm * 0.5,
            self.width_mm,
            self.height_mm,
        )
    }

    pub fn render_config(&self) -> Mol3dRenderConfig {
        Mol3dRenderConfig {
            camera_quat: self.camera_quaternion,
            zoom: self.zoom,
            width_px: 200.0,
            height_px: 200.0,
            representation: self.representation,
            show_ligands: self.show_ligands,
            cel_outline_px: self.cel_outline_px,
            outline_color: self.outline_color.clone(),
            chain_palette: self.chain_palette.clone(),
        }
    }

    pub fn rebake_from_inline(&mut self) -> Result<bool, biofig_mol3d::Mol3dError> {
        if let Mol3dSource::InlineStructure { format, content } = &self.source {
            let structure = parse_auto(content, Some(format), &self.label)?;
            self.cached_svg = Arc::new(render_cel_svg(&structure, &self.render_config()));
            Ok(true)
        } else {
            Ok(false)
        }
    }
}
