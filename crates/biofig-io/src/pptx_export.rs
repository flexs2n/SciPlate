use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{Cursor, Write};

use biofig_core::{
    Artboard, ArrowheadKind, BasicShapeKind, BiofigDocument, ConnectorNode, RichTextNode,
    SceneNode, ScriptPosition, ShapeNode, TableNode, TextAlign, render_document_to_svg,
    route_connector,
};
use tiny_skia::{Pixmap, Transform};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::error::IoError;

const EMU_PER_MM: f64 = 36000.0;

pub fn export_pptx_bytes(doc: &BiofigDocument, dpi: u32) -> Result<Vec<u8>, IoError> {
    let mut cursor = Cursor::new(Vec::new());
    let mut zip = ZipWriter::new(&mut cursor);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let slide_count = doc.artboards.len().max(1);
    let first = doc.artboards.first();
    let slide_cx = mm_to_emu(first.map(|b| b.width_mm).unwrap_or(338.667));
    let slide_cy = mm_to_emu(first.map(|b| b.height_mm).unwrap_or(190.5));

    write_zip_text(
        &mut zip,
        "[Content_Types].xml",
        &build_content_types_xml(slide_count),
        options,
    )?;
    write_zip_text(&mut zip, "_rels/.rels", ROOT_RELS_XML, options)?;
    write_zip_text(
        &mut zip,
        "ppt/presentation.xml",
        &build_presentation_xml(slide_count, slide_cx, slide_cy),
        options,
    )?;
    write_zip_text(
        &mut zip,
        "ppt/_rels/presentation.xml.rels",
        &build_presentation_rels_xml(slide_count),
        options,
    )?;
    write_zip_text(&mut zip, "ppt/theme/theme1.xml", THEME_XML, options)?;
    write_zip_text(
        &mut zip,
        "ppt/slideMasters/slideMaster1.xml",
        SLIDE_MASTER_XML,
        options,
    )?;
    write_zip_text(
        &mut zip,
        "ppt/slideMasters/_rels/slideMaster1.xml.rels",
        SLIDE_MASTER_RELS_XML,
        options,
    )?;
    write_zip_text(
        &mut zip,
        "ppt/slideLayouts/slideLayout1.xml",
        SLIDE_LAYOUT_XML,
        options,
    )?;
    write_zip_text(
        &mut zip,
        "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
        SLIDE_LAYOUT_RELS_XML,
        options,
    )?;

    for (idx, board) in doc.artboards.iter().enumerate() {
        let slide_num = idx + 1;
        let (has_artwork, svg_bytes, png_bytes) = render_artwork_overlay(doc, board, dpi)?;
        if has_artwork {
            write_zip_bytes(
                &mut zip,
                &format!("ppt/media/artwork{}.svg", slide_num),
                &svg_bytes,
                options,
            )?;
            write_zip_bytes(
                &mut zip,
                &format!("ppt/media/artwork{}.png", slide_num),
                &png_bytes,
                options,
            )?;
        }

        let slide_xml = build_slide_xml(doc, board, slide_num, slide_count, has_artwork);
        let slide_rels = build_slide_rels_xml(slide_num, has_artwork);
        let notes_xml = build_notes_slide_xml(board.speaker_notes.as_deref().unwrap_or(""));
        let notes_rels = build_notes_rels_xml(slide_num);

        write_zip_text(
            &mut zip,
            &format!("ppt/slides/slide{}.xml", slide_num),
            &slide_xml,
            options,
        )?;
        write_zip_text(
            &mut zip,
            &format!("ppt/slides/_rels/slide{}.xml.rels", slide_num),
            &slide_rels,
            options,
        )?;
        write_zip_text(
            &mut zip,
            &format!("ppt/notesSlides/notesSlide{}.xml", slide_num),
            &notes_xml,
            options,
        )?;
        write_zip_text(
            &mut zip,
            &format!("ppt/notesSlides/_rels/notesSlide{}.xml.rels", slide_num),
            &notes_rels,
            options,
        )?;
    }

    zip.finish()
        .map_err(|err| IoError::RasterEncode(err.to_string()))?;
    Ok(cursor.into_inner())
}

fn render_artwork_overlay(
    doc: &BiofigDocument,
    board: &Artboard,
    dpi: u32,
) -> Result<(bool, Vec<u8>, Vec<u8>), IoError> {
    let artwork_nodes: Vec<SceneNode> = board
        .node_ids
        .iter()
        .filter_map(|id| doc.find_node(id))
        .filter(|node| {
            matches!(
                node,
                SceneNode::Membrane(_)
                    | SceneNode::ParametricBrush(_)
                    | SceneNode::Image(_)
                    | SceneNode::VectorPath(_)
                    | SceneNode::ExplodedBrush(_)
                    | SceneNode::Protein(_)
                    | SceneNode::Icon(_)
                    | SceneNode::Antibody(_)
                    | SceneNode::Mol3d(_)
                    | SceneNode::Plot(_)
                    | SceneNode::CurvedText(_)
            )
        })
        .cloned()
        .collect();

    if artwork_nodes.is_empty() && board.poster_layout.is_none() {
        return Ok((false, Vec::new(), Vec::new()));
    }

    let mut overlay_board = board.clone();
    overlay_board.background_color = "none".to_string();
    overlay_board.node_ids = artwork_nodes.iter().map(|n| n.id().to_string()).collect();

    let overlay_doc = BiofigDocument {
        schema_version: doc.schema_version.clone(),
        document_mode: doc.document_mode,
        meta: doc.meta.clone(),
        artboards: vec![overlay_board],
        slide_master: None,
        assets: doc.assets.clone(),
        datasets: doc.datasets.clone(),
        groups: Vec::new(),
        review_comments: Vec::new(),
        nodes: artwork_nodes,
    };

    let svg = render_document_to_svg(&overlay_doc, Some(&board.id));
    let mut opts = usvg::Options::default();
    opts.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_str(&svg, &opts).map_err(|e| IoError::SvgParse(e.to_string()))?;
    let safe_dpi = dpi.clamp(96, 600);
    let scale = safe_dpi as f32 / 96.0;
    let max_dim = 4096.0_f32;
    let raw_w = tree.size().width() * scale;
    let raw_h = tree.size().height() * scale;
    let clamp_factor = (max_dim / raw_w.max(raw_h).max(1.0)).min(1.0);
    let final_scale = scale * clamp_factor;
    let px_w = ((tree.size().width() * final_scale).ceil() as u32).max(1);
    let px_h = ((tree.size().height() * final_scale).ceil() as u32).max(1);

    let mut pixmap = Pixmap::new(px_w, px_h)
        .ok_or_else(|| IoError::RasterEncode("pptx artwork pixmap failed".to_string()))?;
    resvg::render(
        &tree,
        Transform::from_scale(final_scale, final_scale),
        &mut pixmap.as_mut(),
    );
    let png = pixmap
        .encode_png()
        .map_err(|e| IoError::RasterEncode(e.to_string()))?;

    Ok((true, svg.into_bytes(), png))
}

fn build_slide_xml(
    doc: &BiofigDocument,
    board: &Artboard,
    slide_num: usize,
    slide_count: usize,
    has_artwork: bool,
) -> String {
    let mut shapes = String::new();
    let mut next_shape_id = 2usize;
    let slide_cx = mm_to_emu(board.width_mm);
    let slide_cy = mm_to_emu(board.height_mm);

    if has_artwork {
        let _ = write!(
            shapes,
            "<p:pic><p:nvPicPr><p:cNvPr id=\"{}\" name=\"Biological Artwork {}\"/><p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed=\"rId3\"><a:extLst><a:ext uri=\"{{96DAC541-7B7A-43D3-8B79-37D633B846F1}}\"><asvg:svgBlip xmlns:asvg=\"http://schemas.microsoft.com/office/drawing/2016/SVG/main\" r:embed=\"rId4\"/></a:ext></a:extLst></a:blip><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic>",
            next_shape_id, slide_num, slide_cx, slide_cy
        );
        next_shape_id += 1;
    }

    for node_id in &board.node_ids {
        let Some(node) = doc.find_node(node_id) else {
            continue;
        };
        match node {
            SceneNode::Shape(shape) => {
                emit_pptx_shape(&mut shapes, next_shape_id, shape);
                next_shape_id += 1;
            }
            SceneNode::Connector(conn) => {
                emit_pptx_connector(&mut shapes, next_shape_id, conn, doc);
                next_shape_id += 1;
            }
            SceneNode::RichText(txt) => {
                emit_pptx_textbox(&mut shapes, next_shape_id, txt);
                next_shape_id += 1;
            }
            SceneNode::Table(tbl) => {
                emit_pptx_table(&mut shapes, next_shape_id, tbl);
                next_shape_id += 1;
            }
            _ => {}
        }
    }

    if let Some(master) = &doc.slide_master {
        if !master.header_text.is_empty() {
            emit_simple_master_text(
                &mut shapes,
                next_shape_id,
                "Master Header",
                10.0,
                4.0,
                board.width_mm - 20.0,
                8.0,
                &master.header_text,
                900,
                "#64748B",
                "l",
            );
            next_shape_id += 1;
        }
        if !master.footer_text.is_empty() {
            emit_simple_master_text(
                &mut shapes,
                next_shape_id,
                "Master Footer",
                10.0,
                board.height_mm - 11.0,
                board.width_mm - 45.0,
                8.0,
                &master.footer_text,
                850,
                "#64748B",
                "l",
            );
            next_shape_id += 1;
        }
        if master.show_slide_numbers {
            emit_simple_master_text(
                &mut shapes,
                next_shape_id,
                "Slide Number",
                board.width_mm - 32.0,
                board.height_mm - 11.0,
                22.0,
                8.0,
                &format!("{} / {}", slide_num, slide_count),
                850,
                "#475569",
                "r",
            );
        }
    }

    let bg_hex = clean_hex(&board.background_color);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<p:sld xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\">\
<p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>\
<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>\
<p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>\
{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>",
        bg_hex, shapes
    )
}

fn emit_pptx_shape(out: &mut String, id: usize, shape: &ShapeNode) {
    let prst = match shape.kind {
        BasicShapeKind::Rectangle => "rect",
        BasicShapeKind::RoundedBox => "roundRect",
        BasicShapeKind::Ellipse | BasicShapeKind::ZoomLoupe => "ellipse",
        BasicShapeKind::BraceLeft => "leftBrace",
        BasicShapeKind::BraceRight => "rightBrace",
    };
    let x = mm_to_emu(shape.bounds.x);
    let y = mm_to_emu(shape.bounds.y);
    let cx = mm_to_emu(shape.bounds.width).max(1000);
    let cy = mm_to_emu(shape.bounds.height).max(1000);
    let line_w = mm_to_emu(shape.stroke_width_mm).max(3175);

    let _ = write!(
        out,
        "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"{}\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>\
<p:spPr><a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm>\
<a:prstGeom prst=\"{}\"><a:avLst/></a:prstGeom>\
<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>\
<a:ln w=\"{}\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:ln></p:spPr></p:sp>",
        id,
        escape_xml(&shape.name),
        x,
        y,
        cx,
        cy,
        prst,
        clean_hex(&shape.fill_color),
        line_w,
        clean_hex(&shape.stroke_color)
    );
}

fn emit_pptx_connector(out: &mut String, id: usize, conn: &ConnectorNode, doc: &BiofigDocument) {
    let Some(routed) = route_connector(conn, doc) else {
        return;
    };
    let min_x = routed.start.x.min(routed.end.x);
    let min_y = routed.start.y.min(routed.end.y);
    let dx = (routed.end.x - routed.start.x).abs().max(0.5);
    let dy = (routed.end.y - routed.start.y).abs().max(0.5);
    let flip_h = if routed.end.x < routed.start.x {
        " flipH=\"1\""
    } else {
        ""
    };
    let flip_v = if routed.end.y < routed.start.y {
        " flipV=\"1\""
    } else {
        ""
    };
    let dash = if conn.style.dashed {
        "<a:prstDash val=\"dash\"/>"
    } else {
        ""
    };
    let tail = match conn.style.end_arrow {
        ArrowheadKind::ActivationArrow => "<a:tailEnd type=\"triangle\" w=\"med\" len=\"med\"/>",
        ArrowheadKind::OpenArrow => "<a:tailEnd type=\"arrow\" w=\"med\" len=\"med\"/>",
        ArrowheadKind::CircleDot => "<a:tailEnd type=\"oval\" w=\"med\" len=\"med\"/>",
        ArrowheadKind::InhibitionTBar => "<a:tailEnd type=\"stealth\" w=\"sm\" len=\"sm\"/>",
        ArrowheadKind::None => "",
    };

    let _ = write!(
        out,
        "<p:cxnSp><p:nvCxnSpPr><p:cNvPr id=\"{}\" name=\"{}\"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr>\
<p:spPr><a:xfrm{}{}><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm>\
<a:prstGeom prst=\"line\"><a:avLst/></a:prstGeom>\
<a:ln w=\"{}\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>{}{}</a:ln></p:spPr></p:cxnSp>",
        id,
        escape_xml(&conn.id),
        flip_h,
        flip_v,
        mm_to_emu(min_x),
        mm_to_emu(min_y),
        mm_to_emu(dx),
        mm_to_emu(dy),
        mm_to_emu(conn.style.stroke_width_mm).max(6350),
        clean_hex(&conn.style.stroke_color),
        dash,
        tail
    );
}

fn emit_pptx_textbox(out: &mut String, id: usize, txt: &RichTextNode) {
    let bounds = txt.bounding_box();
    let x = mm_to_emu(bounds.x);
    let y = mm_to_emu(bounds.y);
    let cx = mm_to_emu(bounds.width.max(40.0));
    let cy = mm_to_emu(bounds.height.max(10.0));
    let align = match txt.align {
        TextAlign::Left => "l",
        TextAlign::Center => "ctr",
        TextAlign::Right => "r",
    };
    let sz_hundredths = (txt.font_size_pt * 100.0).round() as i64;

    let mut runs = String::new();
    for span in &txt.spans {
        let bold = if span.bold { " b=\"1\"" } else { "" };
        let italic = if span.italic { " i=\"1\"" } else { "" };
        let baseline = match span.script {
            ScriptPosition::Normal => "",
            ScriptPosition::Superscript => " baseline=\"30000\"",
            ScriptPosition::Subscript => " baseline=\"-25000\"",
        };
        let color = clean_hex(span.color.as_deref().unwrap_or(&txt.default_color));
        let _ = write!(
            runs,
            "<a:r><a:rPr lang=\"en-US\" sz=\"{}\"{}{}{} dirty=\"0\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:latin typeface=\"{}\"/></a:rPr><a:t>{}</a:t></a:r>",
            sz_hundredths,
            bold,
            italic,
            baseline,
            color,
            escape_xml(&txt.font_family),
            escape_xml(&span.text)
        );
    }

    let _ = write!(
        out,
        "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"{}\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr>\
<p:spPr><a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm>\
<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>\
<p:txBody><a:bodyPr wrap=\"square\" lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\"/><a:lstStyle/>\
<a:p><a:pPr algn=\"{}\"/>{}</a:p></p:txBody></p:sp>",
        id,
        escape_xml(&txt.id),
        x,
        y,
        cx,
        cy,
        align,
        runs
    );
}

fn emit_pptx_table(out: &mut String, id: usize, tbl: &TableNode) {
    let bounds = tbl.bounding_box();
    let x = mm_to_emu(bounds.x);
    let y = mm_to_emu(bounds.y);
    let cx = mm_to_emu(bounds.width).max(10000);
    let cy = mm_to_emu(bounds.height).max(10000);
    let sz = (tbl.font_size_pt * 100.0).round() as i64;

    let mut cell_lookup: BTreeMap<(usize, usize), &biofig_core::TableCell> = BTreeMap::new();
    for cell in &tbl.cells {
        cell_lookup.insert((cell.row, cell.col), cell);
    }

    let mut grid_cols = String::new();
    for &w in &tbl.col_widths_mm {
        let _ = write!(grid_cols, "<a:gridCol w=\"{}\"/>", mm_to_emu(w));
    }

    let mut rows_xml = String::new();
    for (r_idx, &row_h) in tbl.row_heights_mm.iter().enumerate() {
        let _ = write!(rows_xml, "<a:tr h=\"{}\">", mm_to_emu(row_h));
        for c_idx in 0..tbl.col_widths_mm.len() {
            if let Some(cell) = cell_lookup.get(&(r_idx, c_idx)) {
                let bg = clean_hex(cell.background_color.as_deref().unwrap_or("#FFFFFF"));
                let bold = if cell.bold { " b=\"1\"" } else { "" };
                let align = match cell.align {
                    TextAlign::Left => "l",
                    TextAlign::Center => "ctr",
                    TextAlign::Right => "r",
                };
                let span_attr = if cell.col_span > 1 {
                    format!(" gridSpan=\"{}\"", cell.col_span)
                } else {
                    String::new()
                };
                let _ = write!(
                    rows_xml,
                    "<a:tc{}><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr algn=\"{}\"/><a:r><a:rPr lang=\"en-US\" sz=\"{}\"{}><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:latin typeface=\"{}\"/></a:rPr><a:t>{}</a:t></a:r></a:p></a:txBody><a:tcPr><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:tcPr></a:tc>",
                    span_attr,
                    align,
                    sz,
                    bold,
                    clean_hex(&tbl.text_color),
                    escape_xml(&tbl.font_family),
                    escape_xml(&cell.text),
                    bg
                );
            } else {
                rows_xml.push_str("<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p/></a:txBody><a:tcPr/></a:tc>");
            }
        }
        rows_xml.push_str("</a:tr>");
    }

    let _ = write!(
        out,
        "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"{}\" name=\"{}\"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp=\"1\"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>\
<p:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></p:xfrm>\
<a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/table\">\
<a:tbl><a:tblPr firstRow=\"1\" bandRow=\"1\"/><a:tblGrid>{}</a:tblGrid>{}</a:tbl>\
</a:graphicData></a:graphic></p:graphicFrame>",
        id,
        escape_xml(&tbl.id),
        x,
        y,
        cx,
        cy,
        grid_cols,
        rows_xml
    );
}

#[allow(clippy::too_many_arguments)]
fn emit_simple_master_text(
    out: &mut String,
    id: usize,
    name: &str,
    x_mm: f64,
    y_mm: f64,
    w_mm: f64,
    h_mm: f64,
    text: &str,
    sz_hundredths: i64,
    color_hex: &str,
    align: &str,
) {
    let _ = write!(
        out,
        "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"{}\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr>\
<p:spPr><a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm>\
<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>\
<p:txBody><a:bodyPr wrap=\"square\"/><a:lstStyle/><a:p><a:pPr algn=\"{}\"/><a:r><a:rPr lang=\"en-US\" sz=\"{}\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:latin typeface=\"Liberation Sans\"/></a:rPr><a:t>{}</a:t></a:r></a:p></p:txBody></p:sp>",
        id,
        escape_xml(name),
        mm_to_emu(x_mm),
        mm_to_emu(y_mm),
        mm_to_emu(w_mm),
        mm_to_emu(h_mm),
        align,
        sz_hundredths,
        clean_hex(color_hex),
        escape_xml(text)
    );
}

fn build_content_types_xml(slide_count: usize) -> String {
    let mut overrides = String::new();
    for i in 1..=slide_count {
        let _ = write!(
            overrides,
            "<Override PartName=\"/ppt/slides/slide{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>\
<Override PartName=\"/ppt/notesSlides/notesSlide{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml\"/>",
            i, i
        );
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
<Default Extension=\"xml\" ContentType=\"application/xml\"/>\
<Default Extension=\"png\" ContentType=\"image/png\"/>\
<Default Extension=\"svg\" ContentType=\"image/svg+xml\"/>\
<Override PartName=\"/ppt/presentation.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml\"/>\
<Override PartName=\"/ppt/slideMasters/slideMaster1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml\"/>\
<Override PartName=\"/ppt/slideLayouts/slideLayout1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml\"/>\
<Override PartName=\"/ppt/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>\
{}</Types>",
        overrides
    )
}

fn build_presentation_xml(slide_count: usize, cx: i64, cy: i64) -> String {
    let mut sld_ids = String::new();
    for i in 1..=slide_count {
        let _ = write!(
            sld_ids,
            "<p:sldId id=\"{}\" r:id=\"rId{}\"/>",
            255 + i,
            i + 1
        );
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<p:presentation xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\">\
<p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst>\
<p:sldIdLst>{}</p:sldIdLst>\
<p:sldSz cx=\"{}\" cy=\"{}\"/>\
<p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>",
        sld_ids, cx, cy
    )
}

fn build_presentation_rels_xml(slide_count: usize) -> String {
    let mut rels = String::from(
        "<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster\" Target=\"slideMasters/slideMaster1.xml\"/>",
    );
    for i in 1..=slide_count {
        let _ = write!(
            rels,
            "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/slide{}.xml\"/>",
            i + 1,
            i
        );
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{}</Relationships>",
        rels
    )
}

fn build_slide_rels_xml(slide_num: usize, has_artwork: bool) -> String {
    let media = if has_artwork {
        format!(
            "<Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"../media/artwork{}.png\"/>\
<Relationship Id=\"rId4\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"../media/artwork{}.svg\"/>",
            slide_num, slide_num
        )
    } else {
        String::new()
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout\" Target=\"../slideLayouts/slideLayout1.xml\"/>\
<Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide\" Target=\"../notesSlides/notesSlide{}.xml\"/>\
{}</Relationships>",
        slide_num, media
    )
}

fn build_notes_slide_xml(notes: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<p:notes xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\">\
<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>\
<p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>\
<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Notes Placeholder\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"body\" idx=\"1\"/></p:nvPr></p:nvSpPr>\
<p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang=\"en-US\"/><a:t>{}</a:t></a:r></a:p></p:txBody></p:sp>\
</p:spTree></p:cSld></p:notes>",
        escape_xml(notes)
    )
}

fn build_notes_rels_xml(slide_num: usize) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"../slides/slide{}.xml\"/>\
</Relationships>",
        slide_num
    )
}

fn write_zip_text(
    zip: &mut ZipWriter<&mut Cursor<Vec<u8>>>,
    path: &str,
    content: &str,
    options: SimpleFileOptions,
) -> Result<(), IoError> {
    write_zip_bytes(zip, path, content.as_bytes(), options)
}

fn write_zip_bytes(
    zip: &mut ZipWriter<&mut Cursor<Vec<u8>>>,
    path: &str,
    bytes: &[u8],
    options: SimpleFileOptions,
) -> Result<(), IoError> {
    zip.start_file(path, options)
        .map_err(|err| IoError::RasterEncode(err.to_string()))?;
    zip.write_all(bytes)?;
    Ok(())
}

fn mm_to_emu(mm: f64) -> i64 {
    (mm * EMU_PER_MM).round() as i64
}

fn clean_hex(hex: &str) -> String {
    let trimmed = hex.trim().trim_start_matches('#').to_ascii_uppercase();
    if trimmed.len() == 6 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        trimmed
    } else {
        "1D3557".to_string()
    }
}

fn escape_xml(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

const ROOT_RELS_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"ppt/presentation.xml\"/>\
</Relationships>";

const SLIDE_MASTER_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<p:sldMaster xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\">\
<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>\
<p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr></p:spTree></p:cSld>\
<p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/>\
<p:sldLayoutIdLst><p:sldLayoutId id=\"2147483649\" r:id=\"rId1\"/></p:sldLayoutIdLst></p:sldMaster>";

const SLIDE_MASTER_RELS_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout\" Target=\"../slideLayouts/slideLayout1.xml\"/>\
<Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme\" Target=\"../theme/theme1.xml\"/>\
</Relationships>";

const SLIDE_LAYOUT_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<p:sldLayout xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" type=\"blank\">\
<p:cSld name=\"Blank\"><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>\
<p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr></p:spTree></p:cSld>\
<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>";

const SLIDE_LAYOUT_RELS_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster\" Target=\"../slideMasters/slideMaster1.xml\"/>\
</Relationships>";

const THEME_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"SciPlate Theme\">\
<a:themeElements><a:clrScheme name=\"SciPlate\">\
<a:dk1><a:srgbClr val=\"0F172A\"/></a:dk1><a:lt1><a:srgbClr val=\"FFFFFF\"/></a:lt1>\
<a:dk2><a:srgbClr val=\"1D3557\"/></a:dk2><a:lt2><a:srgbClr val=\"F8FAFC\"/></a:lt2>\
<a:accent1><a:srgbClr val=\"2A9D8F\"/></a:accent1><a:accent2><a:srgbClr val=\"457B9D\"/></a:accent2>\
<a:accent3><a:srgbClr val=\"E76F51\"/></a:accent3><a:accent4><a:srgbClr val=\"E9C46A\"/></a:accent4>\
<a:accent5><a:srgbClr val=\"6D597A\"/></a:accent5><a:accent6><a:srgbClr val=\"0EA5E9\"/></a:accent6>\
<a:hlink><a:srgbClr val=\"0284C7\"/></a:hlink><a:folHlink><a:srgbClr val=\"6D597A\"/></a:folHlink>\
</a:clrScheme><a:fontScheme name=\"SciPlate\">\
<a:majorFont><a:latin typeface=\"Liberation Sans\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:majorFont>\
<a:minorFont><a:latin typeface=\"Liberation Sans\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:minorFont>\
</a:fontScheme><a:fmtScheme name=\"SciPlate\"><a:fillStyleLst><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:fillStyleLst>\
<a:lnStyleLst><a:ln w=\"9525\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln></a:lnStyleLst>\
<a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst>\
<a:bgFillStyleLst><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>";
