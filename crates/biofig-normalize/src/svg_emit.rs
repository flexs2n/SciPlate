use std::collections::BTreeSet;
use std::fmt::Write;

use usvg::tiny_skia_path::{PathSegment, Transform};

use crate::palette::{JournalPalette, RgbColor, remap_gradient_stops, remap_solid_color};
use crate::stroke::{
    StrokePolicy, average_transform_scale, normalize_stroke_width, optical_contour_width,
    optical_extent,
};
use crate::style_harmonizer::{
    StyleMode, line_art_tint_color, optical_contour_color, synthesize_25d_stops,
};

pub struct EmitContext {
    pub palette: JournalPalette,
    pub stroke_policy: StrokePolicy,
    pub style_mode: StyleMode,
    pub viewbox_width: f32,
    pub viewbox_height: f32,
    pub defs: String,
    pub body: String,
    pub gradient_counter: usize,
    pub paths_emitted: usize,
    pub gradients_remapped: usize,
    pub gradients_synthesized: usize,
    pub filters_stripped: usize,
    pub raster_images_flagged: usize,
    pub named_groups: BTreeSet<String>,
    pub color_roles: BTreeSet<String>,
}

impl EmitContext {
    pub fn new(
        palette: JournalPalette,
        stroke_policy: StrokePolicy,
        style_mode: StyleMode,
        viewbox_width: f32,
        viewbox_height: f32,
    ) -> Self {
        Self {
            palette,
            stroke_policy,
            style_mode,
            viewbox_width,
            viewbox_height,
            defs: String::new(),
            body: String::new(),
            gradient_counter: 0,
            paths_emitted: 0,
            gradients_remapped: 0,
            gradients_synthesized: 0,
            filters_stripped: 0,
            raster_images_flagged: 0,
            named_groups: BTreeSet::new(),
            color_roles: BTreeSet::new(),
        }
    }

    pub fn emit_tree(&mut self, tree: &usvg::Tree) -> String {
        self.visit_group(tree.root(), 1.0);

        let mut output = String::with_capacity(self.defs.len() + self.body.len() + 128);
        let _ = write!(
            output,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\">",
            format_num(self.viewbox_width),
            format_num(self.viewbox_height)
        );
        if !self.defs.is_empty() {
            output.push_str("<defs>");
            output.push_str(&self.defs);
            output.push_str("</defs>");
        }
        output.push_str(&self.body);
        output.push_str("</svg>");
        output
    }

    fn visit_group(&mut self, group: &usvg::Group, inherited_opacity: f32) {
        if !group.filters().is_empty() {
            self.filters_stripped += group.filters().len();
        }

        let effective_opacity = inherited_opacity * group.opacity().get();
        let has_semantic_name = !group.id().is_empty();
        if has_semantic_name {
            self.named_groups.insert(group.id().to_string());
            let _ = write!(
                self.body,
                "<g id=\"{}\" data-group-kind=\"semantic\">",
                escape_xml(group.id())
            );
        }

        for child in group.children() {
            match child {
                usvg::Node::Group(sub_group) => self.visit_group(sub_group, effective_opacity),
                usvg::Node::Path(path) => self.emit_path(path, effective_opacity),
                usvg::Node::Image(_) => {
                    self.raster_images_flagged += 1;
                }
                usvg::Node::Text(text) => {
                    self.visit_group(text.flattened(), effective_opacity);
                }
            }
        }

        if has_semantic_name {
            self.body.push_str("</g>");
        }
    }

    fn emit_path(&mut self, path: &usvg::Path, inherited_opacity: f32) {
        if !path.is_visible() {
            return;
        }

        let transformed = match path.data().clone().transform(path.abs_transform()) {
            Some(data) => data,
            None => return,
        };
        let path_data = encode_path_data(&transformed);
        if path_data.is_empty() {
            return;
        }

        let path_bounds = transformed.bounds();
        let vb_area = (self.viewbox_width * self.viewbox_height).max(1.0);
        let area_fraction = (path_bounds.width() * path_bounds.height()) / vb_area;

        let mut solid_fill_rgb: Option<RgbColor> = None;
        let (fill_attr, fill_opacity, fill_rule, fill_role) = match path.fill() {
            Some(fill) => {
                let (paint_str, role, solid_rgb) =
                    self.emit_fill_paint(fill.paint(), path.abs_transform(), area_fraction);
                solid_fill_rgb = solid_rgb;
                let opacity = fill.opacity().get() * inherited_opacity;
                let rule = match fill.rule() {
                    usvg::FillRule::NonZero => None,
                    usvg::FillRule::EvenOdd => Some("evenodd"),
                };
                (paint_str, opacity, rule, Some(role))
            }
            None => ("none".to_string(), 1.0, None, None),
        };

        let mut primary_role = fill_role.unwrap_or("neutral");

        let mut stroke_attrs = path.stroke().map(|stroke| {
            let (paint_str, role) = self.emit_paint(stroke.paint(), path.abs_transform());
            if fill_role.is_none() || primary_role == "neutral" {
                primary_role = role;
            }
            let scale = average_transform_scale(path.abs_transform());
            let extent = optical_extent(self.viewbox_width, self.viewbox_height);
            let width =
                normalize_stroke_width(stroke.width().get(), scale, extent, &self.stroke_policy);
            let opacity = stroke.opacity().get() * inherited_opacity;
            let dash = stroke.dasharray().map(|values| {
                values
                    .iter()
                    .map(|value| format_num(value * scale))
                    .collect::<Vec<_>>()
                    .join(" ")
            });
            (paint_str, width, opacity, dash)
        });

        if stroke_attrs.is_none()
            && let Some(base_rgb) = solid_fill_rgb
        {
            match self.style_mode {
                StyleMode::BioRender25D if area_fraction >= 0.04 => {
                    let contour = optical_contour_color(base_rgb).to_hex();
                    let width = optical_contour_width(
                        self.viewbox_width,
                        self.viewbox_height,
                        false,
                        &self.stroke_policy,
                    );
                    stroke_attrs = Some((contour, width, fill_opacity, None));
                }
                StyleMode::LineArt if area_fraction >= 0.01 => {
                    let contour = optical_contour_color(base_rgb).to_hex();
                    let width = optical_contour_width(
                        self.viewbox_width,
                        self.viewbox_height,
                        true,
                        &self.stroke_policy,
                    );
                    stroke_attrs = Some((contour, width, fill_opacity, None));
                }
                _ => {}
            }
        }

        self.color_roles.insert(primary_role.to_string());
        self.paths_emitted += 1;

        let _ = write!(
            self.body,
            "<path d=\"{}\" fill=\"{}\" data-color-role=\"{}\"",
            path_data, fill_attr, primary_role
        );
        if fill_attr != "none" && (fill_opacity - 1.0).abs() > 0.002 {
            let _ = write!(self.body, " fill-opacity=\"{}\"", format_num(fill_opacity));
        }
        if let Some(rule) = fill_rule {
            let _ = write!(self.body, " fill-rule=\"{}\"", rule);
        }
        if let Some((paint_str, width, opacity, dash)) = stroke_attrs {
            let _ = write!(
                self.body,
                " stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"",
                paint_str,
                format_num(width)
            );
            if (opacity - 1.0).abs() > 0.002 {
                let _ = write!(self.body, " stroke-opacity=\"{}\"", format_num(opacity));
            }
            if let Some(dasharray) = dash {
                let _ = write!(self.body, " stroke-dasharray=\"{}\"", dasharray);
            }
        }
        self.body.push_str("/>");
    }

    fn emit_fill_paint(
        &mut self,
        paint: &usvg::Paint,
        abs_transform: Transform,
        area_fraction: f32,
    ) -> (String, &'static str, Option<RgbColor>) {
        if let usvg::Paint::Color(color) = paint {
            let mapped = remap_solid_color(RgbColor::from_usvg(*color), self.palette);
            if mapped.role != "neutral" {
                match self.style_mode {
                    StyleMode::BioRender25D if area_fraction >= 0.02 => {
                        let [hi, mid, lo] = synthesize_25d_stops(mapped.rgb);
                        let id = self.next_gradient_id();
                        let _ = write!(
                            self.defs,
                            "<linearGradient id=\"{}\" x1=\"0%\" y1=\"0%\" x2=\"100%\" y2=\"100%\">",
                            id
                        );
                        write_stop(&mut self.defs, 0.0, hi, 1.0);
                        write_stop(&mut self.defs, 0.55, mid, 1.0);
                        write_stop(&mut self.defs, 1.0, lo, 1.0);
                        self.defs.push_str("</linearGradient>");
                        self.gradients_synthesized += 1;
                        return (format!("url(#{})", id), mapped.role, Some(mapped.rgb));
                    }
                    StyleMode::LineArt => {
                        let tint = line_art_tint_color(mapped.rgb).to_hex();
                        return (tint, mapped.role, Some(mapped.rgb));
                    }
                    _ => {}
                }
            }
            return (mapped.rgb.to_hex(), mapped.role, Some(mapped.rgb));
        }
        let (p, role) = self.emit_paint(paint, abs_transform);
        (p, role, None)
    }

    fn emit_paint(&mut self, paint: &usvg::Paint, abs_transform: Transform) -> (String, &'static str) {
        match paint {
            usvg::Paint::Color(color) => {
                let mapped = remap_solid_color(RgbColor::from_usvg(*color), self.palette);
                (mapped.rgb.to_hex(), mapped.role)
            }
            usvg::Paint::LinearGradient(grad) => {
                let id = self.next_gradient_id();
                let (stops, role) = remap_gradient_stops(grad.stops(), self.palette);
                let combined = abs_transform.pre_concat(grad.transform());
                let spread = spread_method_str(grad.spread_method());
                let _ = write!(
                    self.defs,
                    "<linearGradient id=\"{}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" spreadMethod=\"{}\" gradientTransform=\"{}\">",
                    id,
                    format_num(grad.x1()),
                    format_num(grad.y1()),
                    format_num(grad.x2()),
                    format_num(grad.y2()),
                    spread,
                    format_matrix(combined)
                );
                for stop in stops {
                    write_stop(&mut self.defs, stop.offset, stop.rgb, stop.opacity);
                }
                self.defs.push_str("</linearGradient>");
                self.gradients_remapped += 1;
                (format!("url(#{})", id), role)
            }
            usvg::Paint::RadialGradient(grad) => {
                let id = self.next_gradient_id();
                let (stops, role) = remap_gradient_stops(grad.stops(), self.palette);
                let combined = abs_transform.pre_concat(grad.transform());
                let spread = spread_method_str(grad.spread_method());
                let _ = write!(
                    self.defs,
                    "<radialGradient id=\"{}\" gradientUnits=\"userSpaceOnUse\" cx=\"{}\" cy=\"{}\" r=\"{}\" fx=\"{}\" fy=\"{}\" spreadMethod=\"{}\" gradientTransform=\"{}\">",
                    id,
                    format_num(grad.cx()),
                    format_num(grad.cy()),
                    format_num(grad.r().get()),
                    format_num(grad.fx()),
                    format_num(grad.fy()),
                    spread,
                    format_matrix(combined)
                );
                for stop in stops {
                    write_stop(&mut self.defs, stop.offset, stop.rgb, stop.opacity);
                }
                self.defs.push_str("</radialGradient>");
                self.gradients_remapped += 1;
                (format!("url(#{})", id), role)
            }
            usvg::Paint::Pattern(_) => ("#888888".to_string(), "neutral"),
        }
    }

    fn next_gradient_id(&mut self) -> String {
        self.gradient_counter += 1;
        format!("bfg_{}", self.gradient_counter)
    }
}

fn write_stop(buffer: &mut String, offset: f32, rgb: RgbColor, opacity: f32) {
    let _ = write!(
        buffer,
        "<stop offset=\"{}\" stop-color=\"{}\"",
        format_num(offset),
        rgb.to_hex()
    );
    if (opacity - 1.0).abs() > 0.002 {
        let _ = write!(buffer, " stop-opacity=\"{}\"", format_num(opacity));
    }
    buffer.push_str("/>");
}

fn spread_method_str(method: usvg::SpreadMethod) -> &'static str {
    match method {
        usvg::SpreadMethod::Pad => "pad",
        usvg::SpreadMethod::Reflect => "reflect",
        usvg::SpreadMethod::Repeat => "repeat",
    }
}

fn format_matrix(transform: Transform) -> String {
    format!(
        "matrix({} {} {} {} {} {})",
        format_num(transform.sx),
        format_num(transform.ky),
        format_num(transform.kx),
        format_num(transform.sy),
        format_num(transform.tx),
        format_num(transform.ty)
    )
}

fn encode_path_data(path: &usvg::tiny_skia_path::Path) -> String {
    let mut d = String::new();
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(p) => {
                let _ = write!(d, "M{} {}", format_num(p.x), format_num(p.y));
            }
            PathSegment::LineTo(p) => {
                let _ = write!(d, "L{} {}", format_num(p.x), format_num(p.y));
            }
            PathSegment::QuadTo(p1, p2) => {
                let _ = write!(
                    d,
                    "Q{} {} {} {}",
                    format_num(p1.x),
                    format_num(p1.y),
                    format_num(p2.x),
                    format_num(p2.y)
                );
            }
            PathSegment::CubicTo(p1, p2, p3) => {
                let _ = write!(
                    d,
                    "C{} {} {} {} {} {}",
                    format_num(p1.x),
                    format_num(p1.y),
                    format_num(p2.x),
                    format_num(p2.y),
                    format_num(p3.x),
                    format_num(p3.y)
                );
            }
            PathSegment::Close => d.push('Z'),
        }
    }
    d
}

fn format_num(value: f32) -> String {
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
