use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use biofig_core::{BiofigDocument, PreflightReport, run_preflight};
use serde::{Deserialize, Serialize};
use tiff::encoder::compression::Lzw;
use tiff::encoder::{TiffEncoder, colortype};
use tiff::tags::{ResolutionUnit, Tag};
use tiny_skia::{Pixmap, Transform};

use crate::error::IoError;
use crate::pptx_export::export_pptx_bytes;
use crate::svg_export::render_document_to_svg;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Svg,
    Pdf,
    Png,
    Tiff,
    Pptx,
}

impl ExportFormat {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "svg" => Some(Self::Svg),
            "pdf" => Some(Self::Pdf),
            "png" => Some(Self::Png),
            "tiff" | "tif" => Some(Self::Tiff),
            "pptx" => Some(Self::Pptx),
            _ => None,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Pdf => "pdf",
            Self::Png => "png",
            Self::Tiff => "tiff",
            Self::Pptx => "pptx",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExportOptions {
    pub dpi: u32,
    pub strict_preflight: bool,
    pub artboard_id: Option<String>,
    pub write_attribution: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            dpi: 600,
            strict_preflight: false,
            artboard_id: None,
            write_attribution: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportManifest {
    pub files: Vec<PathBuf>,
    pub preflight: PreflightReport,
}

pub fn export_svg_string(doc: &BiofigDocument, artboard_id: Option<&str>) -> String {
    render_document_to_svg(doc, artboard_id)
}

pub fn export_pdf_bytes(doc: &BiofigDocument, artboard_id: Option<&str>) -> Result<Vec<u8>, IoError> {
    let svg = render_document_to_svg(doc, artboard_id);
    let tree = parse_svg_with_fonts(&svg)?;
    svg2pdf::to_pdf(
        &tree,
        svg2pdf::ConversionOptions::default(),
        svg2pdf::PageOptions::default(),
    )
    .map_err(|err| IoError::PdfExport(err.to_string()))
}

pub fn export_png_bytes(
    doc: &BiofigDocument,
    artboard_id: Option<&str>,
    dpi: u32,
) -> Result<Vec<u8>, IoError> {
    let pixmap = render_pixmap(doc, artboard_id, dpi)?;
    pixmap
        .encode_png()
        .map_err(|err| IoError::RasterEncode(err.to_string()))
}

pub fn export_tiff_lzw_bytes(
    doc: &BiofigDocument,
    artboard_id: Option<&str>,
    dpi: u32,
) -> Result<Vec<u8>, IoError> {
    let pixmap = render_pixmap(doc, artboard_id, dpi)?;
    let width = pixmap.width();
    let height = pixmap.height();
    let rgba = unpremultiply_rgba(pixmap.data());

    let mut buffer = Cursor::new(Vec::new());
    let mut encoder =
        TiffEncoder::new(&mut buffer).map_err(|err| IoError::RasterEncode(err.to_string()))?;

    let mut image = encoder
        .new_image_with_compression::<colortype::RGBA8, Lzw>(width, height, Lzw)
        .map_err(|err| IoError::RasterEncode(err.to_string()))?;

    image
        .encoder()
        .write_tag(Tag::ResolutionUnit, ResolutionUnit::Inch.to_u16())
        .map_err(|err| IoError::RasterEncode(err.to_string()))?;
    image
        .encoder()
        .write_tag(Tag::XResolution, tiff::encoder::Rational { n: dpi, d: 1 })
        .map_err(|err| IoError::RasterEncode(err.to_string()))?;
    image
        .encoder()
        .write_tag(Tag::YResolution, tiff::encoder::Rational { n: dpi, d: 1 })
        .map_err(|err| IoError::RasterEncode(err.to_string()))?;

    image
        .write_data(&rgba)
        .map_err(|err| IoError::RasterEncode(err.to_string()))?;

    Ok(buffer.into_inner())
}

pub fn export_to_directory(
    doc: &BiofigDocument,
    formats: &[ExportFormat],
    out_dir: &Path,
    stem: &str,
    options: &ExportOptions,
) -> Result<ExportManifest, IoError> {
    let preflight = run_preflight(doc);
    if options.strict_preflight && !preflight.passed {
        return Err(IoError::PreflightBlocked(preflight.error_count));
    }

    fs::create_dir_all(out_dir)?;
    let mut files = Vec::new();
    let artboard_id = options.artboard_id.as_deref();

    for &format in formats {
        let out_path = out_dir.join(format!("{}.{}", stem, format.extension()));
        match format {
            ExportFormat::Svg => {
                let svg = export_svg_string(doc, artboard_id);
                fs::write(&out_path, svg)?;
            }
            ExportFormat::Pdf => {
                let pdf = export_pdf_bytes(doc, artboard_id)?;
                fs::write(&out_path, pdf)?;
            }
            ExportFormat::Png => {
                let png = export_png_bytes(doc, artboard_id, options.dpi)?;
                fs::write(&out_path, png)?;
            }
            ExportFormat::Tiff => {
                let tiff = export_tiff_lzw_bytes(doc, artboard_id, options.dpi)?;
                fs::write(&out_path, tiff)?;
            }
            ExportFormat::Pptx => {
                let pptx = export_pptx_bytes(doc, options.dpi)?;
                fs::write(&out_path, pptx)?;
            }
        }
        files.push(out_path);
    }

    if options.write_attribution {
        let txt_path = out_dir.join(format!("{}_attribution.txt", stem));
        fs::write(&txt_path, &preflight.attribution.plain_text)?;
        files.push(txt_path);

        let md_path = out_dir.join(format!("{}_attribution.md", stem));
        fs::write(&md_path, &preflight.attribution.markdown)?;
        files.push(md_path);

        if !preflight.attribution.bibtex.is_empty() {
            let bib_path = out_dir.join(format!("{}_attribution.bib", stem));
            fs::write(&bib_path, &preflight.attribution.bibtex)?;
            files.push(bib_path);
        }

        let provenance = biofig_core::generate_provenance_report(doc);
        let prov_json_path = out_dir.join(format!("{}_provenance.json", stem));
        fs::write(&prov_json_path, serde_json::to_string_pretty(&provenance)?)?;
        files.push(prov_json_path);

        let methods_md_path = out_dir.join(format!("{}_methods.md", stem));
        fs::write(&methods_md_path, &provenance.methods_markdown)?;
        files.push(methods_md_path);
    }

    Ok(ExportManifest { files, preflight })
}

fn parse_svg_with_fonts(svg: &str) -> Result<usvg::Tree, IoError> {
    let mut options = usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    usvg::Tree::from_str(svg, &options).map_err(|err| IoError::SvgParse(err.to_string()))
}

fn render_pixmap(
    doc: &BiofigDocument,
    artboard_id: Option<&str>,
    dpi: u32,
) -> Result<Pixmap, IoError> {
    let svg = render_document_to_svg(doc, artboard_id);
    let tree = parse_svg_with_fonts(&svg)?;
    let scale = dpi.clamp(72, 1200) as f32 / 96.0;
    let width = ((tree.size().width() * scale).ceil() as u32).max(1);
    let height = ((tree.size().height() * scale).ceil() as u32).max(1);
    let mut pixmap = Pixmap::new(width, height)
        .ok_or_else(|| IoError::RasterEncode("pixmap allocation failed".to_string()))?;
    resvg::render(&tree, Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Ok(pixmap)
}

fn unpremultiply_rgba(premul: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(premul.len());
    for px in premul.as_chunks::<4>().0 {
        let a = px[3];
        if a == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            out.extend_from_slice(px);
        } else {
            let alpha = a as f32 / 255.0;
            out.push(((px[0] as f32 / alpha).min(255.0)).round() as u8);
            out.push(((px[1] as f32 / alpha).min(255.0)).round() as u8);
            out.push(((px[2] as f32 / alpha).min(255.0)).round() as u8);
            out.push(a);
        }
    }
    out
}
