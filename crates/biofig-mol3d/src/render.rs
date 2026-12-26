use std::collections::BTreeMap;
use std::fmt::Write;

use serde::{Deserialize, Serialize};

use crate::structure::{
    MolecularStructure, Quat, SecondaryStructure, Vec3, element_cpk_color, vdw_radius,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MolRepresentation {
    Cartoon,
    Surface,
    BallAndStick,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mol3dRenderConfig {
    pub camera_quat: [f64; 4],
    pub zoom: f64,
    pub width_px: f64,
    pub height_px: f64,
    pub representation: MolRepresentation,
    pub show_ligands: bool,
    pub cel_outline_px: f64,
    pub outline_color: String,
    pub chain_palette: Vec<String>,
}

impl Default for Mol3dRenderConfig {
    fn default() -> Self {
        Self {
            camera_quat: Quat::from_axis_angle(Vec3::new(0.6, 0.8, 0.1), 0.72).to_array(),
            zoom: 1.0,
            width_px: 200.0,
            height_px: 200.0,
            representation: MolRepresentation::Cartoon,
            show_ligands: true,
            cel_outline_px: 1.8,
            outline_color: "#1D3557".to_string(),
            chain_palette: vec![
                "#2A9D8F".to_string(),
                "#457B9D".to_string(),
                "#E76F51".to_string(),
                "#E9C46A".to_string(),
                "#6D597A".to_string(),
            ],
        }
    }
}

struct ProjectedAtom {
    index: usize,
    sx: f64,
    sy: f64,
    z: f64,
    radius_px: f64,
    color: String,
    is_hetatm: bool,
}

struct RibbonSegment {
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    z: f64,
    width: f64,
    fill: String,
    highlight: String,
}

pub fn render_cel_svg(structure: &MolecularStructure, config: &Mol3dRenderConfig) -> String {
    let (center, bounding_radius) = structure.center_and_radius();
    let quat = Quat::from_array(config.camera_quat);
    let min_dim = config.width_px.min(config.height_px).max(32.0);
    let scale = (min_dim * 0.42 * config.zoom.max(0.2)) / bounding_radius.max(1.0);
    let cx = config.width_px * 0.5;
    let cy = config.height_px * 0.5;

    let projected: Vec<ProjectedAtom> = structure
        .atoms
        .iter()
        .enumerate()
        .map(|(index, atom)| {
            let rel = atom.position.minus(center);
            let rot = quat.rotate(rel);
            let sx = cx + rot.x * scale;
            let sy = cy - rot.y * scale;
            let color = if atom.is_hetatm {
                element_cpk_color(&atom.element).to_string()
            } else {
                chain_color(&atom.chain_id, &structure.chains, &config.chain_palette)
            };
            ProjectedAtom {
                index,
                sx,
                sy,
                z: rot.z,
                radius_px: vdw_radius(&atom.element) * scale,
                color,
                is_hetatm: atom.is_hetatm,
            }
        })
        .collect();

    let mut body = String::with_capacity(4096);
    match config.representation {
        MolRepresentation::Cartoon => {
            render_cartoon(&mut body, structure, &projected, config, scale);
        }
        MolRepresentation::Surface => {
            render_surface(&mut body, &projected, config, scale);
        }
        MolRepresentation::BallAndStick => {
            render_ball_and_stick(&mut body, structure, &projected, config, false);
        }
    }

    if config.show_ligands && config.representation != MolRepresentation::BallAndStick {
        render_ball_and_stick(&mut body, structure, &projected, config, true);
    }

    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\">{}</svg>",
        fmt(config.width_px),
        fmt(config.height_px),
        body
    )
}

fn render_cartoon(
    out: &mut String,
    structure: &MolecularStructure,
    projected: &[ProjectedAtom],
    config: &Mol3dRenderConfig,
    scale: f64,
) {
    let mut by_chain: BTreeMap<&str, Vec<&ProjectedAtom>> = BTreeMap::new();
    for p in projected {
        let atom = &structure.atoms[p.index];
        if !atom.is_hetatm && atom.name == "CA" {
            by_chain.entry(atom.chain_id.as_str()).or_default().push(p);
        }
    }

    if by_chain.is_empty() {
        render_ball_and_stick(out, structure, projected, config, false);
        return;
    }

    let mut segments = Vec::new();
    for (chain, ca_atoms) in by_chain {
        if ca_atoms.len() < 2 {
            continue;
        }
        let base_color = chain_color(chain, &structure.chains, &config.chain_palette);
        let light_dir = Vec3::new(-0.35, 0.55, 0.76).normalized();

        for win in ca_atoms.windows(2) {
            let a = win[0];
            let b = win[1];
            let atom_a = &structure.atoms[a.index];
            let base_w = match atom_a.secondary {
                SecondaryStructure::Helix => (scale * 1.45).clamp(4.0, 14.0),
                SecondaryStructure::Sheet => (scale * 1.25).clamp(3.5, 12.0),
                SecondaryStructure::Coil => (scale * 0.65).clamp(2.0, 6.5),
            };
            let steps = 4;
            for step in 0..steps {
                let t0 = step as f64 / steps as f64;
                let t1 = (step + 1) as f64 / steps as f64;
                let x1 = lerp(a.sx, b.sx, t0);
                let y1 = lerp(a.sy, b.sy, t0);
                let z1 = lerp(a.z, b.z, t0);
                let x2 = lerp(a.sx, b.sx, t1);
                let y2 = lerp(a.sy, b.sy, t1);
                let z2 = lerp(a.z, b.z, t1);
                let tangent = Vec3::new(x2 - x1, -(y2 - y1), z2 - z1).normalized();
                let normal = Vec3::new(-tangent.y, tangent.x, 0.7).normalized();
                let intensity = normal.dot(light_dir).clamp(0.0, 1.0);
                let cel_fill = apply_cel_band(&base_color, intensity);
                let highlight = lighten_hex(&base_color, 0.34);

                segments.push(RibbonSegment {
                    x1,
                    y1,
                    x2,
                    y2,
                    z: 0.5 * (z1 + z2),
                    width: base_w,
                    fill: cel_fill,
                    highlight,
                });
            }
        }
    }

    segments.sort_by(|a, b| a.z.total_cmp(&b.z));

    for seg in &segments {
        let outline_w = seg.width + config.cel_outline_px * 2.0;
        let _ = write!(
            out,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\"/>",
            fmt(seg.x1),
            fmt(seg.y1),
            fmt(seg.x2),
            fmt(seg.y2),
            config.outline_color,
            fmt(outline_w)
        );
        let _ = write!(
            out,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\"/>",
            fmt(seg.x1),
            fmt(seg.y1),
            fmt(seg.x2),
            fmt(seg.y2),
            seg.fill,
            fmt(seg.width)
        );
        let _ = write!(
            out,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-opacity=\"0.42\"/>",
            fmt(seg.x1 - seg.width * 0.14),
            fmt(seg.y1 - seg.width * 0.14),
            fmt(seg.x2 - seg.width * 0.14),
            fmt(seg.y2 - seg.width * 0.14),
            seg.highlight,
            fmt(seg.width * 0.28)
        );
    }
}

fn render_surface(
    out: &mut String,
    projected: &[ProjectedAtom],
    config: &Mol3dRenderConfig,
    scale: f64,
) {
    let mut atoms: Vec<&ProjectedAtom> = projected.iter().filter(|a| !a.is_hetatm).collect();
    if atoms.is_empty() {
        atoms = projected.iter().collect();
    }
    if atoms.is_empty() {
        return;
    }

    const WATER_PROBE_ANGSTROM: f64 = 1.4;
    const ISO_DECAY: f64 = 2.2;
    const GRID_N: usize = 68;

    let probe_px = WATER_PROBE_ANGSTROM * scale;
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut z_min = f64::INFINITY;
    let mut z_max = f64::NEG_INFINITY;

    for a in &atoms {
        let r = a.radius_px + probe_px;
        min_x = min_x.min(a.sx - r);
        min_y = min_y.min(a.sy - r);
        max_x = max_x.max(a.sx + r);
        max_y = max_y.max(a.sy + r);
        z_min = z_min.min(a.z);
        z_max = z_max.max(a.z);
    }

    let pad = (max_x - min_x).max(max_y - min_y).max(10.0) * 0.08 + probe_px;
    min_x -= pad;
    min_y -= pad;
    max_x += pad;
    max_y += pad;
    let dx = (max_x - min_x) / (GRID_N - 1) as f64;
    let dy = (max_y - min_y) / (GRID_N - 1) as f64;
    let z_span = (z_max - z_min).max(1e-3);

    let mut density = vec![0.0_f64; GRID_N * GRID_N];
    let mut front_density = vec![0.0_f64; GRID_N * GRID_N];

    for gy in 0..GRID_N {
        let py = min_y + gy as f64 * dy;
        for gx in 0..GRID_N {
            let px = min_x + gx as f64 * dx;
            let mut sum = 0.0;
            let mut front = 0.0;
            for a in &atoms {
                let r = (a.radius_px + probe_px).max(1.0);
                let dist_sq = (px - a.sx).powi(2) + (py - a.sy).powi(2);
                if dist_sq > r * r * 4.0 {
                    continue;
                }
                let contrib = (-ISO_DECAY * dist_sq / (r * r)).exp();
                sum += contrib;
                let depth_norm = (a.z - z_min) / z_span;
                if depth_norm > 0.42 {
                    front += contrib * depth_norm;
                }
            }
            density[gy * GRID_N + gx] = sum;
            front_density[gy * GRID_N + gx] = front;
        }
    }

    let outer_iso = (-ISO_DECAY).exp();
    let outer_loops = extract_marching_squares_contours(&density, GRID_N, min_x, min_y, dx, dy, outer_iso);
    let highlight_loops = extract_marching_squares_contours(
        &front_density,
        GRID_N,
        min_x,
        min_y,
        dx,
        dy,
        outer_iso * 1.45,
    );

    let base_color = atoms
        .first()
        .map(|a| a.color.as_str())
        .unwrap_or("#2A9D8F");
    let shadow_fill = apply_cel_band(base_color, 0.25);
    let mid_fill = apply_cel_band(base_color, 0.75);
    let hi_fill = lighten_hex(base_color, 0.32);

    out.push_str("<g data-layer=\"sas_surface\">");
    let outer_d = loops_to_svg_path(&outer_loops);
    if !outer_d.is_empty() {
        let _ = write!(
            out,
            "<path d=\"{}\" fill=\"{}\" fill-rule=\"evenodd\" stroke=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\"/>",
            outer_d,
            shadow_fill,
            config.outline_color,
            fmt(config.cel_outline_px * 1.35)
        );
    }

    let inner_loops = extract_marching_squares_contours(
        &density,
        GRID_N,
        min_x,
        min_y,
        dx,
        dy,
        outer_iso * 1.75,
    );
    let inner_d = loops_to_svg_path(&inner_loops);
    if !inner_d.is_empty() {
        let _ = write!(
            out,
            "<path d=\"{}\" fill=\"{}\" fill-rule=\"evenodd\" stroke=\"none\" fill-opacity=\"0.85\"/>",
            inner_d, mid_fill
        );
    }

    let hi_d = loops_to_svg_path(&highlight_loops);
    if !hi_d.is_empty() {
        let _ = write!(
            out,
            "<path d=\"{}\" fill=\"{}\" fill-rule=\"evenodd\" stroke=\"none\" fill-opacity=\"0.42\"/>",
            hi_d, hi_fill
        );
    }
    out.push_str("</g>");
}

fn extract_marching_squares_contours(
    field: &[f64],
    n: usize,
    min_x: f64,
    min_y: f64,
    dx: f64,
    dy: f64,
    iso: f64,
) -> Vec<Vec<(f64, f64)>> {
    let mut segments: Vec<((f64, f64), (f64, f64))> = Vec::new();
    let lerp_t = |v0: f64, v1: f64| -> f64 {
        let denom = v1 - v0;
        if denom.abs() < 1e-12 {
            0.5
        } else {
            ((iso - v0) / denom).clamp(0.0, 1.0)
        }
    };

    for gy in 0..(n - 1) {
        let y0 = min_y + gy as f64 * dy;
        let y1 = y0 + dy;
        for gx in 0..(n - 1) {
            let x0 = min_x + gx as f64 * dx;
            let x1 = x0 + dx;

            let v_tl = field[gy * n + gx];
            let v_tr = field[gy * n + gx + 1];
            let v_br = field[(gy + 1) * n + gx + 1];
            let v_bl = field[(gy + 1) * n + gx];

            let mut mask = 0u8;
            if v_tl >= iso {
                mask |= 8;
            }
            if v_tr >= iso {
                mask |= 4;
            }
            if v_br >= iso {
                mask |= 2;
            }
            if v_bl >= iso {
                mask |= 1;
            }
            if mask == 0 || mask == 15 {
                continue;
            }

            let top = (x0 + lerp_t(v_tl, v_tr) * dx, y0);
            let right = (x1, y0 + lerp_t(v_tr, v_br) * dy);
            let bottom = (x0 + lerp_t(v_bl, v_br) * dx, y1);
            let left = (x0, y0 + lerp_t(v_tl, v_bl) * dy);

            match mask {
                1 | 14 => segments.push((left, bottom)),
                2 | 13 => segments.push((bottom, right)),
                3 | 12 => segments.push((left, right)),
                4 | 11 => segments.push((top, right)),
                5 => {
                    segments.push((left, top));
                    segments.push((bottom, right));
                }
                6 | 9 => segments.push((top, bottom)),
                7 | 8 => segments.push((left, top)),
                10 => {
                    segments.push((left, bottom));
                    segments.push((top, right));
                }
                _ => {}
            }
        }
    }

    chain_segments_into_polylines(segments)
}

fn chain_segments_into_polylines(
    segments: Vec<((f64, f64), (f64, f64))>,
) -> Vec<Vec<(f64, f64)>> {
    let mut used = vec![false; segments.len()];
    let mut loops = Vec::new();
    let eps_sq = 1e-4;

    let close = |a: (f64, f64), b: (f64, f64)| -> bool {
        let dx = a.0 - b.0;
        let dy = a.1 - b.1;
        dx * dx + dy * dy <= eps_sq
    };

    for start_idx in 0..segments.len() {
        if used[start_idx] {
            continue;
        }
        used[start_idx] = true;
        let (p0, p1) = segments[start_idx];
        let mut chain = vec![p0, p1];

        loop {
            let tail = *chain.last().unwrap();
            let mut extended = false;
            for (idx, &(a, b)) in segments.iter().enumerate() {
                if used[idx] {
                    continue;
                }
                if close(tail, a) {
                    used[idx] = true;
                    chain.push(b);
                    extended = true;
                    break;
                }
                if close(tail, b) {
                    used[idx] = true;
                    chain.push(a);
                    extended = true;
                    break;
                }
            }
            if !extended {
                break;
            }
        }

        if chain.len() >= 3 {
            loops.push(chain);
        }
    }

    loops
}

fn loops_to_svg_path(loops: &[Vec<(f64, f64)>]) -> String {
    let mut d = String::new();
    for poly in loops {
        if poly.len() < 3 {
            continue;
        }
        let _ = write!(d, "M{} {}", fmt(poly[0].0), fmt(poly[0].1));
        for &(x, y) in &poly[1..] {
            let _ = write!(d, "L{} {}", fmt(x), fmt(y));
        }
        d.push('Z');
    }
    d
}

fn render_ball_and_stick(
    out: &mut String,
    structure: &MolecularStructure,
    projected: &[ProjectedAtom],
    config: &Mol3dRenderConfig,
    ligands_only: bool,
) {
    enum DrawItem<'a> {
        Atom(&'a ProjectedAtom),
        Bond(&'a ProjectedAtom, &'a ProjectedAtom),
    }

    let mut items: Vec<(f64, DrawItem<'_>)> = Vec::new();
    for p in projected {
        if ligands_only && !p.is_hetatm {
            continue;
        }
        items.push((p.z, DrawItem::Atom(p)));
    }
    for bond in &structure.bonds {
        let a = &projected[bond.a];
        let b = &projected[bond.b];
        if ligands_only && (!a.is_hetatm || !b.is_hetatm) {
            continue;
        }
        let z = 0.5 * (a.z + b.z) - 0.05;
        items.push((z, DrawItem::Bond(a, b)));
    }
    items.sort_by(|x, y| x.0.total_cmp(&y.0));

    for (_, item) in items {
        match item {
            DrawItem::Bond(a, b) => {
                let w = (a.radius_px.min(b.radius_px) * 0.32).clamp(1.8, 5.5);
                let _ = write!(
                    out,
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\"/>",
                    fmt(a.sx),
                    fmt(a.sy),
                    fmt(b.sx),
                    fmt(b.sy),
                    config.outline_color,
                    fmt(w + config.cel_outline_px * 1.4)
                );
                let _ = write!(
                    out,
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#CBD5E1\" stroke-width=\"{}\" stroke-linecap=\"round\"/>",
                    fmt(a.sx),
                    fmt(a.sy),
                    fmt(b.sx),
                    fmt(b.sy),
                    fmt(w)
                );
            }
            DrawItem::Atom(p) => {
                let r = (p.radius_px * 0.48).clamp(3.0, 12.0);
                let fill = if ligands_only {
                    lighten_hex(&p.color, 0.08)
                } else {
                    p.color.clone()
                };
                let hi = lighten_hex(&fill, 0.45);
                let _ = write!(
                    out,
                    "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/>",
                    fmt(p.sx),
                    fmt(p.sy),
                    fmt(r),
                    fill,
                    config.outline_color,
                    fmt(config.cel_outline_px * 0.85)
                );
                let _ = write!(
                    out,
                    "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" fill-opacity=\"0.65\"/>",
                    fmt(p.sx - r * 0.28),
                    fmt(p.sy - r * 0.28),
                    fmt(r * 0.28),
                    hi
                );
            }
        }
    }
}

fn chain_color(chain: &str, chains: &[String], palette: &[String]) -> String {
    if palette.is_empty() {
        return "#2A9D8F".to_string();
    }
    let idx = chains.iter().position(|c| c == chain).unwrap_or(0);
    palette[idx % palette.len()].clone()
}

fn apply_cel_band(hex: &str, intensity: f64) -> String {
    if intensity >= 0.68 {
        lighten_hex(hex, 0.16)
    } else if intensity >= 0.34 {
        hex.to_string()
    } else {
        darken_hex(hex, 0.22)
    }
}

fn lighten_hex(hex: &str, amount: f64) -> String {
    let (r, g, b) = parse_hex(hex);
    let nr = (r as f64 + (255.0 - r as f64) * amount).round().clamp(0.0, 255.0) as u8;
    let ng = (g as f64 + (255.0 - g as f64) * amount).round().clamp(0.0, 255.0) as u8;
    let nb = (b as f64 + (255.0 - b as f64) * amount).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", nr, ng, nb)
}

fn darken_hex(hex: &str, amount: f64) -> String {
    let (r, g, b) = parse_hex(hex);
    let factor = (1.0 - amount).clamp(0.0, 1.0);
    let nr = (r as f64 * factor).round().clamp(0.0, 255.0) as u8;
    let ng = (g as f64 * factor).round().clamp(0.0, 255.0) as u8;
    let nb = (b as f64 * factor).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", nr, ng, nb)
}

fn parse_hex(hex: &str) -> (u8, u8, u8) {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        )
    {
        return (r, g, b);
    }
    (42, 157, 143)
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn fmt(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    let n = if r == -0.0 { 0.0 } else { r };
    let text = format!("{:.2}", n);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}
