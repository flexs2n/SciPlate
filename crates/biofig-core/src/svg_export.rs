use std::fmt::Write;

use crate::{
    AntibodyNode, ArrowheadKind, BasicShapeKind, BiofigDocument, BrushGeometry, ConnectorNode,
    CurvedTextNode, ExplodedLipid, IconNode, ImageNode, Leaflet, MM_PER_PT, MembraneNode,
    Mol3dNode, ParametricBrushNode, PlotNode, PointMm, ProteinKind, ProteinState, RectMm,
    RichTextNode, SceneNode, ScriptPosition, ShapeNode, TableNode, TextAlign, TransmembraneProtein,
    Vec2Mm, VectorPathNode, apply_subicon_overrides, build_even_odd_clip_path_d, generate_bilayer,
    generate_brush_geometry, poster_header_rect, route_connector,
};

pub fn export_nodes_to_standalone_svg(doc: &BiofigDocument, node_ids: &[String]) -> Option<String> {
    let selected: Vec<&SceneNode> = node_ids
        .iter()
        .filter_map(|id| doc.find_node(id))
        .collect();
    if selected.is_empty() {
        return None;
    }

    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for node in &selected {
        if let Some(b) = node.bounding_box() {
            min_x = min_x.min(b.x);
            min_y = min_y.min(b.y);
            max_x = max_x.max(b.x + b.width);
            max_y = max_y.max(b.y + b.height);
        }
    }
    if !min_x.is_finite() || !min_y.is_finite() {
        return None;
    }

    let pad = 3.0;
    let vx = min_x - pad;
    let vy = min_y - pad;
    let vw = (max_x - min_x + pad * 2.0).max(8.0);
    let vh = (max_y - min_y + pad * 2.0).max(8.0);

    let proteins: Vec<TransmembraneProtein> = selected
        .iter()
        .filter_map(|n| match n {
            SceneNode::Protein(p) => Some(p.clone()),
            _ => None,
        })
        .collect();

    let mut defs = String::new();
    let mut body = String::new();
    for node in selected {
        match node {
            SceneNode::Membrane(m) => emit_membrane(&mut body, m, &proteins),
            SceneNode::ParametricBrush(b) => emit_parametric_brush(&mut body, b),
            SceneNode::ExplodedBrush(e) => emit_exploded_lipids(&mut body, &e.lipids),
            SceneNode::Shape(s) => emit_shape(&mut defs, &mut body, s),
            SceneNode::Icon(icon) => emit_icon(&mut defs, &mut body, icon, doc),
            SceneNode::Mol3d(mol) => emit_mol3d(&mut body, mol),
            SceneNode::Plot(plot) => emit_plot(&mut body, plot),
            SceneNode::Image(img) => emit_image(&mut defs, &mut body, img),
            SceneNode::VectorPath(vp) => emit_vector_path(&mut body, vp),
            SceneNode::Protein(p) => emit_protein(&mut body, p),
            SceneNode::Antibody(ab) => emit_antibody(&mut body, ab),
            SceneNode::Connector(conn) => emit_connector(&mut body, conn, doc),
            SceneNode::RichText(txt) => emit_rich_text(&mut body, txt),
            SceneNode::CurvedText(ct) => emit_curved_text(&mut body, ct),
            SceneNode::Table(tbl) => emit_table(&mut body, tbl),
        }
    }

    let mut svg = String::with_capacity(defs.len() + body.len() + 192);
    let _ = write!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\">",
        fmt(vx),
        fmt(vy),
        fmt(vw),
        fmt(vh)
    );
    if !defs.is_empty() {
        svg.push_str("<defs>");
        svg.push_str(&defs);
        svg.push_str("</defs>");
    }
    svg.push_str(&body);
    svg.push_str("</svg>");
    Some(svg)
}

pub fn render_document_to_svg(doc: &BiofigDocument, artboard_id: Option<&str>) -> String {
    let board = artboard_id
        .and_then(|id| doc.artboards.iter().find(|b| b.id == id))
        .or_else(|| doc.artboards.first());

    let (width_mm, height_mm, bg, ordered_ids) = match board {
        Some(b) => (
            b.width_mm,
            b.height_mm,
            b.background_color.as_str(),
            b.node_ids.as_slice(),
        ),
        None => (180.0, 120.0, "#FFFFFF", &[][..]),
    };

    let proteins: Vec<TransmembraneProtein> = doc
        .nodes
        .iter()
        .filter_map(|n| match n {
            SceneNode::Protein(p) => Some(p.clone()),
            _ => None,
        })
        .collect();

    let mut defs = String::new();
    let mut body = String::new();
    let _ = write!(
        body,
        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{}\"/>",
        fmt(width_mm),
        fmt(height_mm),
        escape_xml(bg)
    );

    if let Some(b) = board
        && let Some(layout) = &b.poster_layout
    {
        if let Some(hdr) = poster_header_rect(b) {
            let _ = write!(
                body,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"12\" fill=\"#1D3557\"/>",
                fmt(hdr.x),
                fmt(hdr.y),
                fmt(hdr.width),
                fmt(hdr.height)
            );
        }
        let section_rects = layout.compute_section_rects(b.width_mm, b.height_mm);
        for sec in &layout.sections {
            if let Some(rect) = section_rects.get(&sec.id) {
                let _ = write!(
                    body,
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"10\" fill=\"#FFFFFF\" stroke=\"#CBD5E1\" stroke-width=\"1.2\"/><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"28\" rx=\"8\" fill=\"{}\"/><text x=\"{}\" y=\"{}\" font-family=\"Liberation Sans, sans-serif\" font-size=\"13\" font-weight=\"700\" fill=\"#FFFFFF\">{}</text>",
                    fmt(rect.x),
                    fmt(rect.y),
                    fmt(rect.width),
                    fmt(rect.height),
                    fmt(rect.x),
                    fmt(rect.y),
                    fmt(rect.width),
                    escape_xml(&sec.accent_color),
                    fmt(rect.x + 14.0),
                    fmt(rect.y + 19.0),
                    escape_xml(&sec.title)
                );
            }
        }
    }

    let nodes_to_render: Vec<&SceneNode> = if ordered_ids.is_empty() {
        doc.nodes.iter().collect()
    } else {
        ordered_ids
            .iter()
            .filter_map(|id| doc.find_node(id))
            .collect()
    };

    for node in nodes_to_render {
        match node {
            SceneNode::Membrane(m) => emit_membrane(&mut body, m, &proteins),
            SceneNode::ParametricBrush(b) => emit_parametric_brush(&mut body, b),
            SceneNode::ExplodedBrush(e) => emit_exploded_lipids(&mut body, &e.lipids),
            SceneNode::Shape(s) => emit_shape(&mut defs, &mut body, s),
            SceneNode::Icon(icon) => emit_icon(&mut defs, &mut body, icon, doc),
            SceneNode::Mol3d(mol) => emit_mol3d(&mut body, mol),
            SceneNode::Plot(plot) => emit_plot(&mut body, plot),
            SceneNode::Image(img) => emit_image(&mut defs, &mut body, img),
            SceneNode::VectorPath(vp) => emit_vector_path(&mut body, vp),
            SceneNode::Protein(p) => emit_protein(&mut body, p),
            SceneNode::Antibody(ab) => emit_antibody(&mut body, ab),
            SceneNode::Connector(conn) => emit_connector(&mut body, conn, doc),
            SceneNode::RichText(txt) => emit_rich_text(&mut body, txt),
            SceneNode::CurvedText(ct) => emit_curved_text(&mut body, ct),
            SceneNode::Table(tbl) => emit_table(&mut body, tbl),
        }
    }

    let mut svg = String::with_capacity(defs.len() + body.len() + 256);
    let _ = write!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}mm\" height=\"{}mm\" viewBox=\"0 0 {} {}\">",
        fmt(width_mm),
        fmt(height_mm),
        fmt(width_mm),
        fmt(height_mm)
    );
    if !defs.is_empty() {
        svg.push_str("<defs>");
        svg.push_str(&defs);
        svg.push_str("</defs>");
    }
    svg.push_str(&body);
    svg.push_str("</svg>");
    svg
}

fn emit_membrane(out: &mut String, membrane: &MembraneNode, proteins: &[TransmembraneProtein]) {
    let geom = generate_bilayer(membrane, proteins);
    let _ = write!(out, "<g id=\"{}\">", escape_xml(&membrane.id));

    let mut tail_d = String::new();
    for lipid in &geom.lipids {
        append_cubic(&mut tail_d, &lipid.tail_left);
        append_cubic(&mut tail_d, &lipid.tail_right);
    }
    if !tail_d.is_empty() {
        let _ = write!(
            out,
            "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"0.24\" stroke-linecap=\"round\"/>",
            tail_d,
            escape_xml(&membrane.style.tail_color)
        );
    }

    for lipid in &geom.lipids {
        let fill = match lipid.leaflet {
            Leaflet::Outer => &membrane.style.outer_head_color,
            Leaflet::Inner => &membrane.style.inner_head_color,
        };
        let _ = write!(
            out,
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.22\"/>",
            fmt(lipid.head.x),
            fmt(lipid.head.y),
            fmt(lipid.radius),
            escape_xml(fill),
            escape_xml(&membrane.style.head_stroke_color)
        );
    }
    out.push_str("</g>");
}

fn emit_exploded_lipids(out: &mut String, lipids: &[ExplodedLipid]) {
    out.push_str("<g data-kind=\"exploded_brush\">");
    for lipid in lipids {
        let mut d = String::new();
        append_cubic(&mut d, &lipid.tail_left);
        append_cubic(&mut d, &lipid.tail_right);
        let _ = write!(
            out,
            "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"0.24\" stroke-linecap=\"round\"/>",
            d,
            escape_xml(&lipid.tail_color)
        );
        let _ = write!(
            out,
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.22\"/>",
            fmt(lipid.head.x),
            fmt(lipid.head.y),
            fmt(lipid.radius),
            escape_xml(&lipid.head_color),
            escape_xml(&lipid.stroke_color)
        );
    }
    out.push_str("</g>");
}

fn emit_parametric_brush(out: &mut String, brush: &ParametricBrushNode) {
    let geom = generate_brush_geometry(brush);
    let _ = write!(out, "<g id=\"{}\">", escape_xml(&brush.id));
    match geom {
        BrushGeometry::DnaHelix {
            strand_a,
            strand_b,
            rungs,
            cleavage_point,
            cleavage_normal,
        } => {
            for rung in &rungs {
                let _ = write!(
                    out,
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.42\" stroke-linecap=\"round\"/>",
                    fmt(rung.start.x),
                    fmt(rung.start.y),
                    fmt(rung.end.x),
                    fmt(rung.end.y),
                    escape_xml(&rung.color)
                );
            }
            emit_polyline(out, &strand_a, &brush.style.primary_color, 0.72);
            if !strand_b.is_empty() {
                emit_polyline(out, &strand_b, &brush.style.secondary_color, 0.72);
            }
            if brush.style.show_polarity_labels {
                if let (Some(a0), Some(a1)) = (strand_a.first(), strand_a.last()) {
                    let _ = write!(
                        out,
                        "<text x=\"{}\" y=\"{}\" font-family=\"Liberation Sans, sans-serif\" font-size=\"2.4\" font-weight=\"700\" fill=\"{}\">5&#39;</text><text x=\"{}\" y=\"{}\" font-family=\"Liberation Sans, sans-serif\" font-size=\"2.4\" font-weight=\"700\" fill=\"{}\">3&#39;</text>",
                        fmt(a0.x - 2.6),
                        fmt(a0.y - 1.2),
                        escape_xml(&brush.style.primary_color),
                        fmt(a1.x + 1.0),
                        fmt(a1.y - 1.2),
                        escape_xml(&brush.style.primary_color)
                    );
                }
                if let (Some(b0), Some(b1)) = (strand_b.first(), strand_b.last()) {
                    let _ = write!(
                        out,
                        "<text x=\"{}\" y=\"{}\" font-family=\"Liberation Sans, sans-serif\" font-size=\"2.4\" font-weight=\"700\" fill=\"{}\">3&#39;</text><text x=\"{}\" y=\"{}\" font-family=\"Liberation Sans, sans-serif\" font-size=\"2.4\" font-weight=\"700\" fill=\"{}\">5&#39;</text>",
                        fmt(b0.x - 2.6),
                        fmt(b0.y + 3.0),
                        escape_xml(&brush.style.secondary_color),
                        fmt(b1.x + 1.0),
                        fmt(b1.y + 3.0),
                        escape_xml(&brush.style.secondary_color)
                    );
                }
            }
            if let (Some(cp), Some(cn)) = (cleavage_point, cleavage_normal) {
                let offset = brush.style.amplitude_mm + 2.4;
                let top_x = cp.x + cn.x * offset;
                let top_y = cp.y + cn.y * offset;
                let bot_x = cp.x - cn.x * offset;
                let bot_y = cp.y - cn.y * offset;
                let _ = write!(
                    out,
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#DC2626\" stroke-width=\"0.42\" stroke-dasharray=\"1.0 0.8\"/><circle cx=\"{}\" cy=\"{}\" r=\"1.1\" fill=\"#DC2626\"/><circle cx=\"{}\" cy=\"{}\" r=\"1.1\" fill=\"#DC2626\"/>",
                    fmt(top_x),
                    fmt(top_y),
                    fmt(bot_x),
                    fmt(bot_y),
                    fmt(top_x),
                    fmt(top_y),
                    fmt(bot_x),
                    fmt(bot_y)
                );
            }
        }
        BrushGeometry::Beads { backbone, beads } => {
            emit_polyline(out, &backbone, &brush.style.stroke_color, 0.35);
            for bead in &beads {
                let _ = write!(
                    out,
                    "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.25\"/>",
                    fmt(bead.center.x),
                    fmt(bead.center.y),
                    fmt(bead.radius_mm),
                    escape_xml(&bead.fill_color),
                    escape_xml(&brush.style.stroke_color)
                );
            }
        }
        BrushGeometry::Vessel {
            upper_wall,
            lower_wall,
            cells,
        } => {
            if !upper_wall.is_empty() && !lower_wall.is_empty() {
                let mut d = String::new();
                for (i, pt) in upper_wall.iter().enumerate() {
                    let cmd = if i == 0 { "M" } else { "L" };
                    let _ = write!(d, "{}{} {}", cmd, fmt(pt.x), fmt(pt.y));
                }
                for pt in lower_wall.iter().rev() {
                    let _ = write!(d, "L{} {}", fmt(pt.x), fmt(pt.y));
                }
                d.push('Z');
                let _ = write!(
                    out,
                    "<path d=\"{}\" fill=\"{}\" stroke=\"none\"/>",
                    d,
                    escape_xml(&brush.style.secondary_color)
                );
                emit_polyline(out, &upper_wall, &brush.style.primary_color, 0.7);
                emit_polyline(out, &lower_wall, &brush.style.primary_color, 0.7);
            }
            for cell in &cells {
                let deg = cell.rotation_rad.to_degrees();
                let _ = write!(
                    out,
                    "<g transform=\"translate({} {}) rotate({})\"><ellipse cx=\"0\" cy=\"0\" rx=\"{}\" ry=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.2\"/></g>",
                    fmt(cell.center.x),
                    fmt(cell.center.y),
                    fmt(deg),
                    fmt(cell.width_mm * 0.5),
                    fmt(cell.height_mm * 0.5),
                    escape_xml(&brush.style.accent_color),
                    escape_xml(&brush.style.stroke_color)
                );
            }
        }
        BrushGeometry::Cells { tiles } => {
            for tile in &tiles {
                let deg = tile.rotation_rad.to_degrees();
                let _ = write!(
                    out,
                    "<g transform=\"translate({} {}) rotate({})\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"1.4\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.28\"/><ellipse cx=\"0\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"{}\"/></g>",
                    fmt(tile.center.x),
                    fmt(tile.center.y),
                    fmt(deg),
                    fmt(-tile.width_mm * 0.5),
                    fmt(-tile.height_mm * 0.5),
                    fmt(tile.width_mm),
                    fmt(tile.height_mm),
                    escape_xml(&brush.style.primary_color),
                    escape_xml(&brush.style.stroke_color),
                    fmt(-tile.height_mm * 0.1),
                    fmt(tile.nucleus_rx),
                    fmt(tile.nucleus_ry),
                    escape_xml(&brush.style.secondary_color)
                );
            }
        }
    }
    out.push_str("</g>");
}

fn emit_shape(defs: &mut String, out: &mut String, shape: &ShapeNode) {
    let clip_attr = if !shape.eraser_strokes.is_empty() {
        let clip_id = format!("clip_{}", escape_xml(&shape.id));
        let d = build_even_odd_clip_path_d(shape.bounds, &shape.eraser_strokes);
        let _ = write!(
            defs,
            "<clipPath id=\"{}\"><path d=\"{}\" clip-rule=\"evenodd\"/></clipPath>",
            clip_id, d
        );
        format!(" clip-path=\"url(#{})\"", clip_id)
    } else {
        String::new()
    };

    let cx = shape.bounds.x + shape.bounds.width * 0.5;
    let cy = shape.bounds.y + shape.bounds.height * 0.5;
    let _ = write!(
        out,
        "<g id=\"{}\" opacity=\"{}\" transform=\"rotate({} {} {})\"{}>",
        escape_xml(&shape.id),
        fmt(shape.opacity),
        fmt(shape.rotation_rad.to_degrees()),
        fmt(cx),
        fmt(cy),
        clip_attr
    );

    match shape.kind {
        BasicShapeKind::Rectangle => {
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/>",
                fmt(shape.bounds.x),
                fmt(shape.bounds.y),
                fmt(shape.bounds.width),
                fmt(shape.bounds.height),
                escape_xml(&shape.fill_color),
                escape_xml(&shape.stroke_color),
                fmt(shape.stroke_width_mm)
            );
        }
        BasicShapeKind::RoundedBox => {
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/>",
                fmt(shape.bounds.x),
                fmt(shape.bounds.y),
                fmt(shape.bounds.width),
                fmt(shape.bounds.height),
                fmt(shape.corner_radius_mm),
                escape_xml(&shape.fill_color),
                escape_xml(&shape.stroke_color),
                fmt(shape.stroke_width_mm)
            );
        }
        BasicShapeKind::Ellipse => {
            let _ = write!(
                out,
                "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/>",
                fmt(cx),
                fmt(cy),
                fmt(shape.bounds.width * 0.5),
                fmt(shape.bounds.height * 0.5),
                escape_xml(&shape.fill_color),
                escape_xml(&shape.stroke_color),
                fmt(shape.stroke_width_mm)
            );
        }
        BasicShapeKind::ZoomLoupe => {
            let _ = write!(
                out,
                "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"{}\" fill-opacity=\"0.12\" stroke=\"{}\" stroke-width=\"{}\" stroke-dasharray=\"2.0 1.2\"/>",
                fmt(cx),
                fmt(cy),
                fmt(shape.bounds.width * 0.5),
                fmt(shape.bounds.height * 0.5),
                escape_xml(&shape.fill_color),
                escape_xml(&shape.stroke_color),
                fmt(shape.stroke_width_mm.max(0.45))
            );
        }
        BasicShapeKind::BraceLeft | BasicShapeKind::BraceRight => {
            let x0 = shape.bounds.x;
            let y0 = shape.bounds.y;
            let w = shape.bounds.width.max(2.0);
            let h = shape.bounds.height.max(6.0);
            let ym = y0 + h * 0.5;
            let (outer_x, tip_x) = if shape.kind == BasicShapeKind::BraceLeft {
                (x0 + w, x0)
            } else {
                (x0, x0 + w)
            };
            let mid_x = x0 + w * 0.5;
            let d = format!(
                "M{} {}Q{} {} {} {}L{} {}Q{} {} {} {}Q{} {} {} {}L{} {}Q{} {} {} {}",
                fmt(outer_x),
                fmt(y0),
                fmt(mid_x),
                fmt(y0),
                fmt(mid_x),
                fmt(y0 + h * 0.18),
                fmt(mid_x),
                fmt(ym - h * 0.14),
                fmt(mid_x),
                fmt(ym),
                fmt(tip_x),
                fmt(ym),
                fmt(mid_x),
                fmt(ym),
                fmt(mid_x),
                fmt(ym + h * 0.14),
                fmt(mid_x),
                fmt(y0 + h * 0.82),
                fmt(mid_x),
                fmt(y0 + h),
                fmt(outer_x),
                fmt(y0 + h)
            );
            let _ = write!(
                out,
                "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
                d,
                escape_xml(&shape.stroke_color),
                fmt(shape.stroke_width_mm.max(0.45))
            );
        }
    }
    out.push_str("</g>");
}

fn emit_icon(defs: &mut String, out: &mut String, icon: &IconNode, doc: &BiofigDocument) {
    let Some(asset) = doc.assets.get(&icon.asset_ref) else {
        return;
    };
    let styled_svg = apply_subicon_overrides(
        &asset.svg_inline,
        &icon.group_overrides,
        &icon.role_overrides,
    );
    let inner = strip_outer_svg_tags(&styled_svg);
    let viewbox = extract_viewbox(&styled_svg).unwrap_or_else(|| "0 0 100 100".to_string());

    let clip_attr = if !icon.eraser_strokes.is_empty() {
        let clip_id = format!("clip_{}", escape_xml(&icon.id));
        let local_bounds = RectMm::new(
            -icon.width_mm * 0.5,
            -icon.height_mm * 0.5,
            icon.width_mm,
            icon.height_mm,
        );
        let d = build_even_odd_clip_path_d(local_bounds, &icon.eraser_strokes);
        let _ = write!(
            defs,
            "<clipPath id=\"{}\"><path d=\"{}\" clip-rule=\"evenodd\"/></clipPath>",
            clip_id, d
        );
        format!(" clip-path=\"url(#{})\"", clip_id)
    } else {
        String::new()
    };

    let _ = write!(
        out,
        "<g id=\"{}\" opacity=\"{}\" transform=\"translate({} {}) rotate({})\"><g{}><svg x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" viewBox=\"{}\">{}</svg></g></g>",
        escape_xml(&icon.id),
        fmt(icon.opacity),
        fmt(icon.position.x),
        fmt(icon.position.y),
        fmt(icon.rotation_rad.to_degrees()),
        clip_attr,
        fmt(-icon.width_mm * 0.5),
        fmt(-icon.height_mm * 0.5),
        fmt(icon.width_mm),
        fmt(icon.height_mm),
        escape_xml(&viewbox),
        inner
    );
}

fn emit_mol3d(out: &mut String, mol: &Mol3dNode) {
    if mol.cached_svg.is_empty() {
        return;
    }
    let inner = strip_outer_svg_tags(&mol.cached_svg);
    let viewbox = extract_viewbox(&mol.cached_svg).unwrap_or_else(|| "0 0 200 200".to_string());
    let _ = write!(
        out,
        "<g id=\"{}\" transform=\"translate({} {}) rotate({})\"><svg x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" viewBox=\"{}\">{}</svg></g>",
        escape_xml(&mol.id),
        fmt(mol.position.x),
        fmt(mol.position.y),
        fmt(mol.rotation_rad.to_degrees()),
        fmt(-mol.width_mm * 0.5),
        fmt(-mol.height_mm * 0.5),
        fmt(mol.width_mm),
        fmt(mol.height_mm),
        escape_xml(&viewbox),
        inner
    );
    let _ = write!(
        out,
        "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"Liberation Sans, sans-serif\" font-size=\"2.2\" font-weight=\"600\" fill=\"#0F172A\">{}</text>",
        fmt(mol.position.x),
        fmt(mol.position.y + mol.height_mm * 0.5 + 2.8),
        escape_xml(&mol.label)
    );
}

fn emit_plot(out: &mut String, plot: &PlotNode) {
    if plot.cached_svg.is_empty() {
        return;
    }
    let inner = strip_outer_svg_tags(&plot.cached_svg);
    let viewbox = extract_viewbox(&plot.cached_svg)
        .unwrap_or_else(|| format!("0 0 {} {}", fmt(plot.style.width_mm), fmt(plot.style.height_mm)));
    let _ = write!(
        out,
        "<g id=\"{}\"><svg x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" viewBox=\"{}\">{}</svg></g>",
        escape_xml(&plot.id),
        fmt(plot.position.x),
        fmt(plot.position.y),
        fmt(plot.style.width_mm),
        fmt(plot.style.height_mm),
        escape_xml(&viewbox),
        inner
    );
}

fn emit_protein(out: &mut String, protein: &TransmembraneProtein) {
    let half_w = protein.width_mm * 0.5;
    let half_h = protein.height_mm * 0.5;
    let _ = write!(
        out,
        "<g id=\"{}\" transform=\"translate({} {}) rotate({})\">",
        escape_xml(&protein.id),
        fmt(protein.position.x),
        fmt(protein.position.y),
        fmt(protein.rotation_rad.to_degrees())
    );

    match protein.kind {
        ProteinKind::Gpcr => {
            let helices: usize = 5;
            let barrel_w = (half_w * 2.0) / (helices as f64 + 0.6);
            let barrel_h = half_h * 1.45;
            for i in 0..helices {
                let x = -half_w + barrel_w * (i as f64 + 0.35);
                let fill = if i.is_multiple_of(2) {
                    &protein.fill_color
                } else {
                    &protein.accent_color
                };
                let _ = write!(
                    out,
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\" stroke=\"#1D3557\" stroke-width=\"0.28\"/>",
                    fmt(x),
                    fmt(-barrel_h * 0.5),
                    fmt(barrel_w * 0.88),
                    fmt(barrel_h),
                    fmt(barrel_w * 0.42),
                    escape_xml(fill)
                );
            }
        }
        ProteinKind::IonChannel => {
            let lobe_w = half_w * 0.72;
            let shift = match protein.state {
                ProteinState::ChannelOpen => half_w * 0.18,
                ProteinState::ChannelClosed => -half_w * 0.14,
                _ => 0.0,
            };
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\" stroke=\"#1D3557\" stroke-width=\"0.3\"/>",
                fmt(-half_w - shift),
                fmt(-half_h * 0.9),
                fmt(lobe_w),
                fmt(half_h * 1.8),
                fmt(lobe_w * 0.45),
                escape_xml(&protein.fill_color)
            );
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\" stroke=\"#1D3557\" stroke-width=\"0.3\"/>",
                fmt(half_w - lobe_w + shift),
                fmt(-half_h * 0.9),
                fmt(lobe_w),
                fmt(half_h * 1.8),
                fmt(lobe_w * 0.45),
                escape_xml(&protein.accent_color)
            );
            match protein.state {
                ProteinState::ChannelOpen => {
                    for dy in [-half_h * 0.6, 0.0, half_h * 0.6] {
                        let _ = write!(
                            out,
                            "<circle cx=\"0\" cy=\"{}\" r=\"1.05\" fill=\"#0EA5E9\" stroke=\"#0369A1\" stroke-width=\"0.22\"/>",
                            fmt(dy)
                        );
                    }
                }
                ProteinState::ChannelClosed => {
                    let _ = write!(
                        out,
                        "<line x1=\"{}\" y1=\"0\" x2=\"{}\" y2=\"0\" stroke=\"#1D3557\" stroke-width=\"0.55\" stroke-linecap=\"round\"/>",
                        fmt(-half_w * 0.25),
                        fmt(half_w * 0.25)
                    );
                }
                ProteinState::ChannelBlocked => {
                    let _ = write!(
                        out,
                        "<polygon points=\"-1.8,{} 1.8,{} 0,{}\" fill=\"#DC2626\" stroke=\"#7F1D1D\" stroke-width=\"0.24\"/>",
                        fmt(-half_h * 0.85),
                        fmt(-half_h * 0.85),
                        fmt(-half_h * 0.15)
                    );
                }
                _ => {}
            }
        }
        ProteinKind::ReceptorTyrosineKinase => {
            for side in [-1.0_f64, 1.0] {
                let x = side * half_w * 0.42;
                let _ = write!(
                    out,
                    "<rect x=\"{}\" y=\"{}\" width=\"1.7\" height=\"{}\" rx=\"0.8\" fill=\"{}\" stroke=\"#1D3557\" stroke-width=\"0.28\"/>",
                    fmt(x - 0.85),
                    fmt(-half_h * 0.65),
                    fmt(half_h * 1.3),
                    escape_xml(&protein.fill_color)
                );
                let _ = write!(
                    out,
                    "<circle cx=\"{}\" cy=\"{}\" r=\"2.2\" fill=\"{}\" stroke=\"#1D3557\" stroke-width=\"0.28\"/>",
                    fmt(x * 1.3),
                    fmt(-half_h * 0.82),
                    escape_xml(&protein.accent_color)
                );
            }
        }
    }

    match protein.state {
        ProteinState::LigandBound => {
            let _ = write!(
                out,
                "<circle cx=\"0\" cy=\"{}\" r=\"1.9\" fill=\"#F59E0B\" stroke=\"#92400E\" stroke-width=\"0.26\"/>",
                fmt(-half_h * 0.96)
            );
        }
        ProteinState::Phosphorylated => {
            let _ = write!(
                out,
                "<circle cx=\"0\" cy=\"{}\" r=\"1.9\" fill=\"#F59E0B\" stroke=\"#92400E\" stroke-width=\"0.26\"/>",
                fmt(-half_h * 0.96)
            );
            for side in [-1.0_f64, 1.0] {
                let px = side * half_w * 0.45;
                let py = half_h * 0.95;
                let _ = write!(
                    out,
                    "<circle cx=\"{}\" cy=\"{}\" r=\"1.75\" fill=\"#FDE047\" stroke=\"#B45309\" stroke-width=\"0.25\"/><text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"Liberation Sans, sans-serif\" font-size=\"2.1\" font-weight=\"700\" fill=\"#78350F\">P</text>",
                    fmt(px),
                    fmt(py),
                    fmt(px),
                    fmt(py + 0.7)
                );
            }
        }
        ProteinState::Dimerized => {
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"1.4\" rx=\"0.7\" fill=\"#2A9D8F\" stroke=\"#1D3557\" stroke-width=\"0.24\"/>",
                fmt(-half_w * 0.72),
                fmt(-half_h * 0.88),
                fmt(half_w * 1.44)
            );
        }
        _ => {}
    }

    out.push_str("</g>");
    let _ = write!(
        out,
        "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"Liberation Sans, sans-serif\" font-size=\"2.3\" font-weight=\"600\" fill=\"#0F172A\">{}</text>",
        fmt(protein.position.x),
        fmt(protein.position.y - half_h - 2.4),
        escape_xml(&protein.label)
    );
}

fn emit_antibody(out: &mut String, ab: &AntibodyNode) {
    let geom = ab.generate_geometry();
    let _ = write!(
        out,
        "<g id=\"{}\" transform=\"translate({} {}) rotate({})\">",
        escape_xml(&ab.id),
        fmt(ab.position.x),
        fmt(ab.position.y),
        fmt(ab.rotation_rad.to_degrees())
    );
    for (p0, p1) in &geom.hinge_bars {
        let _ = write!(
            out,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.45\" stroke-linecap=\"round\"/>",
            fmt(p0.x),
            fmt(p0.y),
            fmt(p1.x),
            fmt(p1.y),
            escape_xml(&ab.hinge_color)
        );
    }
    for cap in &geom.capsules {
        let _ = write!(
            out,
            "<g transform=\"translate({} {}) rotate({})\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.26\"/></g>",
            fmt(cap.x),
            fmt(cap.y),
            fmt(cap.angle_rad.to_degrees()),
            fmt(-cap.width * 0.5),
            fmt(-cap.height * 0.5),
            fmt(cap.width),
            fmt(cap.height),
            fmt(cap.width * 0.45),
            escape_xml(&cap.color),
            escape_xml(&ab.stroke_color)
        );
    }
    if let (Some(conj), Some(anchor)) = (&ab.conjugate, geom.conjugate_anchor) {
        let _ = write!(
            out,
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.25\"/>",
            fmt(anchor.x),
            fmt(anchor.y),
            fmt(2.2 * ab.scale),
            escape_xml(&conj.color),
            escape_xml(&ab.stroke_color)
        );
        let _ = write!(
            out,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"Liberation Sans, sans-serif\" font-size=\"1.7\" font-weight=\"700\" fill=\"#FFFFFF\">{}</text>",
            fmt(anchor.x),
            fmt(anchor.y + 0.6),
            escape_xml(&conj.label)
        );
    }
    out.push_str("</g>");
}

fn emit_connector(out: &mut String, conn: &ConnectorNode, doc: &BiofigDocument) {
    let Some(routed) = route_connector(conn, doc) else {
        return;
    };
    let _ = write!(out, "<g id=\"{}\">", escape_xml(&conn.id));
    let mut d = String::new();
    if routed.is_cubic && routed.points.len() == 4 {
        let _ = write!(
            d,
            "M{} {}C{} {} {} {} {} {}",
            fmt(routed.points[0].x),
            fmt(routed.points[0].y),
            fmt(routed.points[1].x),
            fmt(routed.points[1].y),
            fmt(routed.points[2].x),
            fmt(routed.points[2].y),
            fmt(routed.points[3].x),
            fmt(routed.points[3].y)
        );
    } else {
        for (idx, pt) in routed.points.iter().enumerate() {
            let cmd = if idx == 0 { "M" } else { "L" };
            let _ = write!(d, "{}{} {}", cmd, fmt(pt.x), fmt(pt.y));
        }
    }

    let dash_attr = if conn.style.dashed {
        " stroke-dasharray=\"1.8 1.2\""
    } else {
        ""
    };
    let _ = write!(
        out,
        "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{}/>",
        d,
        escape_xml(&conn.style.stroke_color),
        fmt(conn.style.stroke_width_mm),
        dash_attr
    );

    emit_arrowhead(
        out,
        routed.end,
        routed.end_dir,
        conn.style.end_arrow,
        &conn.style.stroke_color,
    );
    emit_arrowhead(
        out,
        routed.start,
        routed.start_dir.scale(-1.0),
        conn.style.start_arrow,
        &conn.style.stroke_color,
    );

    if let Some(badge) = &conn.style.badge {
        let _ = write!(
            out,
            "<circle cx=\"{}\" cy=\"{}\" r=\"2.4\" fill=\"{}\" stroke=\"#1D3557\" stroke-width=\"0.28\"/>",
            fmt(routed.midpoint.x),
            fmt(routed.midpoint.y),
            escape_xml(badge.fill_color())
        );
        let _ = write!(
            out,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"Liberation Sans, sans-serif\" font-size=\"2.1\" font-weight=\"700\" fill=\"#0F172A\">{}</text>",
            fmt(routed.midpoint.x),
            fmt(routed.midpoint.y + 0.75),
            escape_xml(badge.symbol())
        );
    }

    if let Some(label) = &conn.style.label {
        let _ = write!(
            out,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"start\" font-family=\"Liberation Sans, sans-serif\" font-size=\"2.1\" fill=\"#334155\">{}</text>",
            fmt(routed.midpoint.x + 3.4),
            fmt(routed.midpoint.y + 0.7),
            escape_xml(label)
        );
    }

    out.push_str("</g>");
}

fn emit_arrowhead(
    out: &mut String,
    tip: PointMm,
    dir: Vec2Mm,
    kind: ArrowheadKind,
    color: &str,
) {
    let normal = dir.perp_normal();
    match kind {
        ArrowheadKind::None => {}
        ArrowheadKind::ActivationArrow => {
            let back = tip.offset(dir.scale(-2.6));
            let left = back.offset(normal.scale(1.15));
            let right = back.offset(normal.scale(-1.15));
            let _ = write!(
                out,
                "<polygon points=\"{},{} {},{} {},{}\" fill=\"{}\"/>",
                fmt(tip.x),
                fmt(tip.y),
                fmt(left.x),
                fmt(left.y),
                fmt(right.x),
                fmt(right.y),
                escape_xml(color)
            );
        }
        ArrowheadKind::InhibitionTBar => {
            let left = tip.offset(normal.scale(1.8));
            let right = tip.offset(normal.scale(-1.8));
            let _ = write!(
                out,
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.6\" stroke-linecap=\"round\"/>",
                fmt(left.x),
                fmt(left.y),
                fmt(right.x),
                fmt(right.y),
                escape_xml(color)
            );
        }
        ArrowheadKind::OpenArrow => {
            let back = tip.offset(dir.scale(-2.4));
            let left = back.offset(normal.scale(1.15));
            let right = back.offset(normal.scale(-1.15));
            let _ = write!(
                out,
                "<path d=\"M{} {}L{} {}L{} {}\" fill=\"none\" stroke=\"{}\" stroke-width=\"0.45\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
                fmt(left.x),
                fmt(left.y),
                fmt(tip.x),
                fmt(tip.y),
                fmt(right.x),
                fmt(right.y),
                escape_xml(color)
            );
        }
        ArrowheadKind::CircleDot => {
            let _ = write!(
                out,
                "<circle cx=\"{}\" cy=\"{}\" r=\"1.1\" fill=\"{}\"/>",
                fmt(tip.x),
                fmt(tip.y),
                escape_xml(color)
            );
        }
    }
}

fn emit_rich_text(out: &mut String, txt: &RichTextNode) {
    let font_mm = txt.font_size_pt * MM_PER_PT;
    let line_step_mm = font_mm * txt.line_height.max(1.1);
    let anchor = match txt.align {
        TextAlign::Left => "start",
        TextAlign::Center => "middle",
        TextAlign::Right => "end",
    };
    let _ = write!(
        out,
        "<text id=\"{}\" x=\"{}\" y=\"{}\" text-anchor=\"{}\" font-family=\"{}, sans-serif\" font-size=\"{}\" fill=\"{}\">",
        escape_xml(&txt.id),
        fmt(txt.position.x),
        fmt(txt.position.y + font_mm),
        anchor,
        escape_xml(&txt.font_family),
        fmt(font_mm),
        escape_xml(&txt.default_color)
    );
    let wrapped_lines = txt.layout_wrapped_lines();
    for (line_idx, line_spans) in wrapped_lines.iter().enumerate() {
        for (span_idx, span) in line_spans.iter().enumerate() {
            let mut attrs = String::new();
            if line_idx > 0 && span_idx == 0 {
                let _ = write!(
                    attrs,
                    " x=\"{}\" dy=\"{}\"",
                    fmt(txt.position.x),
                    fmt(line_step_mm)
                );
            }
            if span.bold {
                attrs.push_str(" font-weight=\"700\"");
            }
            if span.italic {
                attrs.push_str(" font-style=\"italic\"");
            }
            if let Some(color) = &span.color {
                let _ = write!(attrs, " fill=\"{}\"", escape_xml(color));
            }
            match span.script {
                ScriptPosition::Normal => {}
                ScriptPosition::Superscript => {
                    let _ = write!(
                        attrs,
                        " baseline-shift=\"super\" font-size=\"{}\"",
                        fmt(font_mm * 0.72)
                    );
                }
                ScriptPosition::Subscript => {
                    let _ = write!(
                        attrs,
                        " baseline-shift=\"sub\" font-size=\"{}\"",
                        fmt(font_mm * 0.72)
                    );
                }
            }
            if let Some(href) = &span.hyperlink {
                let _ = write!(
                    out,
                    "<a href=\"{}\"><tspan{}>{}</tspan></a>",
                    escape_xml(href),
                    attrs,
                    escape_xml(&span.text)
                );
            } else {
                let _ = write!(out, "<tspan{}>{}</tspan>", attrs, escape_xml(&span.text));
            }
        }
    }
    out.push_str("</text>");
}

fn emit_curved_text(out: &mut String, ct: &CurvedTextNode) {
    let font_mm = ct.font_size_pt * MM_PER_PT;
    let _ = write!(out, "<g id=\"{}\">", escape_xml(&ct.id));
    for glyph in ct.layout_glyphs() {
        let _ = write!(
            out,
            "<text transform=\"translate({} {}) rotate({})\" text-anchor=\"middle\" font-family=\"{}, sans-serif\" font-size=\"{}\" fill=\"{}\">{}</text>",
            fmt(glyph.position.x),
            fmt(glyph.position.y),
            fmt(glyph.rotation_rad.to_degrees()),
            escape_xml(&ct.font_family),
            fmt(font_mm),
            escape_xml(&ct.color),
            escape_xml(&glyph.ch.to_string())
        );
    }
    out.push_str("</g>");
}

fn emit_table(out: &mut String, table: &TableNode) {
    let font_mm = table.font_size_pt * MM_PER_PT;
    let _ = write!(out, "<g id=\"{}\">", escape_xml(&table.id));
    for cell in &table.cells {
        let Some(rect) = table.cell_rect(cell) else {
            continue;
        };
        let bg = cell.background_color.as_deref().unwrap_or("#FFFFFF");
        let _ = write!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.22\"/>",
            fmt(rect.x),
            fmt(rect.y),
            fmt(rect.width),
            fmt(rect.height),
            escape_xml(bg),
            escape_xml(&table.border_color)
        );
        let (tx, anchor) = match cell.align {
            TextAlign::Left => (rect.x + 1.5, "start"),
            TextAlign::Center => (rect.x + rect.width * 0.5, "middle"),
            TextAlign::Right => (rect.x + rect.width - 1.5, "end"),
        };
        let weight = if cell.bold { "700" } else { "400" };
        let _ = write!(
            out,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"{}\" font-family=\"{}, sans-serif\" font-size=\"{}\" font-weight=\"{}\" fill=\"{}\">{}</text>",
            fmt(tx),
            fmt(rect.y + rect.height * 0.5 + font_mm * 0.35),
            anchor,
            escape_xml(&table.font_family),
            fmt(font_mm),
            weight,
            escape_xml(&table.text_color),
            escape_xml(&cell.text)
        );
    }
    out.push_str("</g>");
}

fn emit_image(defs: &mut String, out: &mut String, img: &ImageNode) {
    let cx = img.position.x + img.width_mm * 0.5;
    let cy = img.position.y + img.height_mm * 0.5;
    let deg = img.rotation_rad.to_degrees();
    let clip_id = format!("clip_img_{}", img.id);

    let _ = write!(
        defs,
        "<clipPath id=\"{}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/></clipPath>",
        escape_xml(&clip_id),
        fmt(img.position.x),
        fmt(img.position.y),
        fmt(img.width_mm),
        fmt(img.height_mm)
    );

    let filter_attr = if (img.brightness - 1.0).abs() > 0.01 || (img.contrast - 1.0).abs() > 0.01 {
        let fid = format!("flt_img_{}", img.id);
        let slope = (img.brightness * img.contrast).clamp(0.1, 4.0);
        let intercept = 0.5 * (1.0 - img.contrast);
        let _ = write!(
            defs,
            "<filter id=\"{}\"><feComponentTransfer><feFuncR type=\"linear\" slope=\"{}\" intercept=\"{}\"/><feFuncG type=\"linear\" slope=\"{}\" intercept=\"{}\"/><feFuncB type=\"linear\" slope=\"{}\" intercept=\"{}\"/></feComponentTransfer></filter>",
            escape_xml(&fid),
            fmt(slope),
            fmt(intercept),
            fmt(slope),
            fmt(intercept),
            fmt(slope),
            fmt(intercept)
        );
        format!(" filter=\"url(#{})\"", escape_xml(&fid))
    } else {
        String::new()
    };

    let cl = img.crop.left.clamp(0.0, 0.45);
    let cr = img.crop.right.clamp(0.0, 0.45);
    let ct = img.crop.top.clamp(0.0, 0.45);
    let cb = img.crop.bottom.clamp(0.0, 0.45);
    let vis_w = (1.0 - cl - cr).max(0.1);
    let vis_h = (1.0 - ct - cb).max(0.1);
    let full_w = img.width_mm / vis_w;
    let full_h = img.height_mm / vis_h;
    let img_x = img.position.x - cl * full_w;
    let img_y = img.position.y - ct * full_h;

    let _ = write!(
        out,
        "<g id=\"{}\" opacity=\"{}\" transform=\"rotate({} {} {})\">",
        escape_xml(&img.id),
        fmt(img.opacity),
        fmt(deg),
        fmt(cx),
        fmt(cy)
    );
    let _ = write!(
        out,
        "<g clip-path=\"url(#{})\"{}><image href=\"{}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\"/></g>",
        escape_xml(&clip_id),
        filter_attr,
        escape_xml(&img.data_uri),
        fmt(img_x),
        fmt(img_y),
        fmt(full_w),
        fmt(full_h)
    );

    if let Some(sb) = &img.scale_bar
        && sb.enabled
    {
        let bar_w = (img.width_mm * sb.bar_width_fraction.clamp(0.06, 0.6)).max(4.0);
        let bar_h = (img.height_mm * 0.025).clamp(0.7, 1.8);
        let pad = (img.width_mm * 0.05).clamp(1.8, 4.0);
        let bx = img.position.x + img.width_mm - pad - bar_w;
        let by = img.position.y + img.height_mm - pad - bar_h;
        let font_mm = (img.height_mm * 0.07).clamp(2.0, 3.6);
        if sb.show_backdrop {
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"0.8\" fill=\"#0F172A\" fill-opacity=\"0.62\"/>",
                fmt(bx - 1.4),
                fmt(by - font_mm - 1.6),
                fmt(bar_w + 2.8),
                fmt(bar_h + font_mm + 2.8)
            );
        }
        let _ = write!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>",
            fmt(bx),
            fmt(by),
            fmt(bar_w),
            fmt(bar_h),
            escape_xml(&sb.color)
        );
        let _ = write!(
            out,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"Liberation Sans, sans-serif\" font-size=\"{}\" font-weight=\"700\" fill=\"{}\">{}</text>",
            fmt(bx + bar_w * 0.5),
            fmt(by - 0.9),
            fmt(font_mm),
            escape_xml(&sb.color),
            escape_xml(&sb.label)
        );
    }

    if let Some(gel) = &img.gel_annotation
        && gel.enabled
    {
        let font_mm = (img.height_mm * 0.065).clamp(1.9, 3.0);
        if !gel.lanes.is_empty() {
            let lane_w = img.width_mm / gel.lanes.len() as f64;
            for (idx, lane_label) in gel.lanes.iter().enumerate() {
                let lx = img.position.x + lane_w * (idx as f64 + 0.5);
                let ly = img.position.y - 1.5;
                let _ = write!(
                    out,
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.28\"/>\
<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"Liberation Sans, sans-serif\" font-size=\"{}\" font-weight=\"600\" fill=\"{}\">{}</text>",
                    fmt(lx),
                    fmt(img.position.y - 0.9),
                    fmt(lx),
                    fmt(img.position.y),
                    escape_xml(&gel.label_color),
                    fmt(lx),
                    fmt(ly),
                    fmt(font_mm),
                    escape_xml(&gel.label_color),
                    escape_xml(lane_label)
                );
            }
        }
        for marker in &gel.ladder_markers {
            let my = img.position.y + img.height_mm * marker.y_fraction.clamp(0.02, 0.98);
            let _ = write!(
                out,
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.32\"/>\
<text x=\"{}\" y=\"{}\" text-anchor=\"end\" font-family=\"Liberation Sans, sans-serif\" font-size=\"{}\" font-weight=\"600\" fill=\"{}\">{}</text>",
                fmt(img.position.x - 1.4),
                fmt(my),
                fmt(img.position.x),
                fmt(my),
                escape_xml(&gel.label_color),
                fmt(img.position.x - 2.0),
                fmt(my + font_mm * 0.34),
                fmt(font_mm * 0.92),
                escape_xml(&gel.label_color),
                escape_xml(&marker.label)
            );
        }
    }
    out.push_str("</g>");
}

fn emit_vector_path(out: &mut String, vp: &VectorPathNode) {
    if vp.path.segments.is_empty() {
        return;
    }
    let mut d = String::new();
    let first = &vp.path.segments[0];
    let _ = write!(d, "M{} {}", fmt(first.p0.x), fmt(first.p0.y));
    for seg in &vp.path.segments {
        let _ = write!(
            d,
            "C{} {} {} {} {} {}",
            fmt(seg.p1.x),
            fmt(seg.p1.y),
            fmt(seg.p2.x),
            fmt(seg.p2.y),
            fmt(seg.p3.x),
            fmt(seg.p3.y)
        );
    }
    if vp.path.closed {
        d.push('Z');
    }
    let fill = vp.fill_color.as_deref().unwrap_or("none");
    let dash = if vp.dashed {
        " stroke-dasharray=\"2.2 1.4\""
    } else {
        ""
    };
    let _ = write!(
        out,
        "<g id=\"{}\" opacity=\"{}\"><path d=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{}/>",
        escape_xml(&vp.id),
        fmt(vp.opacity),
        d,
        escape_xml(fill),
        escape_xml(&vp.stroke_color),
        fmt(vp.stroke_width_mm),
        dash
    );
    if !vp.path.closed
        && vp.end_arrow != ArrowheadKind::None
        && let Some(last) = vp.path.segments.last()
    {
        let dir = Vec2Mm::new(last.p3.x - last.p2.x, last.p3.y - last.p2.y).normalized();
        let dir = if dir.length() < 1e-6 {
            Vec2Mm::new(last.p3.x - last.p0.x, last.p3.y - last.p0.y).normalized()
        } else {
            dir
        };
        emit_arrowhead(out, last.p3, dir, vp.end_arrow, &vp.stroke_color);
    }
    out.push_str("</g>");
}

fn emit_polyline(out: &mut String, points: &[PointMm], color: &str, width: f64) {
    if points.len() < 2 {
        return;
    }
    let mut d = String::new();
    for (idx, pt) in points.iter().enumerate() {
        let cmd = if idx == 0 { "M" } else { "L" };
        let _ = write!(d, "{}{} {}", cmd, fmt(pt.x), fmt(pt.y));
    }
    let _ = write!(
        out,
        "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
        d,
        escape_xml(color),
        fmt(width)
    );
}

fn append_cubic(out: &mut String, pts: &[PointMm; 4]) {
    let _ = write!(
        out,
        "M{} {}C{} {} {} {} {} {}",
        fmt(pts[0].x),
        fmt(pts[0].y),
        fmt(pts[1].x),
        fmt(pts[1].y),
        fmt(pts[2].x),
        fmt(pts[2].y),
        fmt(pts[3].x),
        fmt(pts[3].y)
    );
}

fn strip_outer_svg_tags(svg: &str) -> &str {
    let Some(open_end) = svg.find('>') else {
        return svg;
    };
    let Some(close_start) = svg.rfind("</svg>") else {
        return &svg[open_end + 1..];
    };
    if close_start > open_end {
        &svg[open_end + 1..close_start]
    } else {
        ""
    }
}

fn extract_viewbox(svg: &str) -> Option<String> {
    let needle = "viewBox=\"";
    let start = svg.find(needle)? + needle.len();
    let end = svg[start..].find('"')? + start;
    Some(svg[start..end].to_string())
}

fn fmt(value: f64) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;
    let normalized = if rounded == -0.0 { 0.0 } else { rounded };
    let text = format!("{:.3}", normalized);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn escape_xml(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
