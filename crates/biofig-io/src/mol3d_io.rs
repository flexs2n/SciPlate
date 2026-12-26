use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use biofig_core::{Mol3dNode, Mol3dSource, PointMm};
use biofig_mol3d::{Mol3dRenderConfig, MolecularStructure, parse_auto, render_cel_svg};
use tiny_skia::{Pixmap, Transform};

use crate::error::IoError;
use crate::registry::compute_sha256;

pub fn rcsb_download_url(pdb_id: &str) -> String {
    format!(
        "https://files.rcsb.org/download/{}.cif",
        pdb_id.trim().to_ascii_uppercase()
    )
}

pub fn alphafold_download_url(uniprot_id: &str) -> String {
    format!(
        "https://alphafold.ebi.ac.uk/files/AF-{}-F1-model_v4.pdb",
        uniprot_id.trim().to_ascii_uppercase()
    )
}

pub fn bake_mol3d_from_file(
    id: impl Into<String>,
    label: impl Into<String>,
    path: &Path,
    position: PointMm,
    size_mm: f64,
    config: &Mol3dRenderConfig,
) -> Result<Mol3dNode, IoError> {
    let content = fs::read_to_string(path)?;
    let format = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("pdb")
        .to_ascii_lowercase();
    let title = label.into();
    let structure = parse_auto(&content, Some(&format), &title)?;
    let cached_svg = Arc::new(render_cel_svg(&structure, config));
    let sha256 = compute_sha256(content.as_bytes());

    Ok(Mol3dNode {
        id: id.into(),
        label: title,
        source: Mol3dSource::LocalFile {
            path: path.display().to_string(),
            format,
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
        outline_color: config.outline_color.clone(),
        chain_palette: config.chain_palette.clone(),
        structure_sha256: sha256,
        cached_svg,
    })
}

pub fn bake_mol3d_from_content(
    id: impl Into<String>,
    label: impl Into<String>,
    format: impl Into<String>,
    content: impl Into<String>,
    position: PointMm,
    size_mm: f64,
    config: &Mol3dRenderConfig,
) -> Result<Mol3dNode, IoError> {
    let raw = content.into();
    let fmt = format.into();
    let title = label.into();
    let structure = parse_auto(&raw, Some(&fmt), &title)?;
    let cached_svg = Arc::new(render_cel_svg(&structure, config));
    let sha256 = compute_sha256(raw.as_bytes());

    Ok(Mol3dNode {
        id: id.into(),
        label: title,
        source: Mol3dSource::InlineStructure {
            format: fmt,
            content: raw,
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
        outline_color: config.outline_color.clone(),
        chain_palette: config.chain_palette.clone(),
        structure_sha256: sha256,
        cached_svg,
    })
}

pub fn bake_mol3d_png_bytes(
    structure: &MolecularStructure,
    config: &Mol3dRenderConfig,
    pixel_size: u32,
) -> Result<Vec<u8>, IoError> {
    let svg = render_cel_svg(structure, config);
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default())
        .map_err(|err| IoError::SvgParse(err.to_string()))?;
    let dim = pixel_size.clamp(64, 4096);
    let scale_x = dim as f32 / tree.size().width().max(1.0);
    let scale_y = dim as f32 / tree.size().height().max(1.0);
    let mut pixmap = Pixmap::new(dim, dim)
        .ok_or_else(|| IoError::RasterEncode("failed to allocate 3D pixmap".to_string()))?;
    resvg::render(&tree, Transform::from_scale(scale_x, scale_y), &mut pixmap.as_mut());
    pixmap
        .encode_png()
        .map_err(|err| IoError::RasterEncode(err.to_string()))
}

pub fn write_cached_mol3d_png(
    cache_dir: &Path,
    node: &Mol3dNode,
    structure: &MolecularStructure,
    pixel_size: u32,
) -> Result<PathBuf, IoError> {
    fs::create_dir_all(cache_dir)?;
    let key = format!(
        "{}_{:?}_{:.2}_{:.2}_{:.2}_{:.2}",
        node.structure_sha256,
        node.representation,
        node.camera_quaternion[0],
        node.camera_quaternion[1],
        node.camera_quaternion[2],
        node.camera_quaternion[3]
    );
    let hash = compute_sha256(key.as_bytes());
    let path = cache_dir.join(format!("{}.png", &hash[..16]));
    let bytes = bake_mol3d_png_bytes(structure, &node.render_config(), pixel_size)?;
    fs::write(&path, bytes)?;
    Ok(path)
}

pub fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}
