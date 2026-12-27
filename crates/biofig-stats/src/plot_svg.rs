use std::fmt::Write;

use serde::{Deserialize, Serialize};

use crate::dataset::DatasetTable;
use crate::hypothesis::{
    SurvivalObservation, log_rank_test, one_way_anova, summarize_values,
};
use crate::regression::{fit_4pl_dose_response, fit_linear, fit_michaelis_menten};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlotKind {
    BarWithPoints,
    BoxWhisker,
    DoseResponse4pl,
    MichaelisMenten,
    LinearFit,
    KaplanMeier,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorBarMode {
    Sd,
    Sem,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlotStyle {
    pub width_mm: f64,
    pub height_mm: f64,
    pub font_family: String,
    pub font_size_pt: f64,
    pub palette: Vec<String>,
    pub axis_color: String,
    pub error_bar_mode: ErrorBarMode,
    pub show_significance: bool,
    pub show_individual_points: bool,
}

impl Default for PlotStyle {
    fn default() -> Self {
        Self {
            width_mm: 78.0,
            height_mm: 56.0,
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 7.0,
            palette: vec![
                "#2A9D8F".to_string(),
                "#457B9D".to_string(),
                "#E76F51".to_string(),
                "#E9C46A".to_string(),
                "#6D597A".to_string(),
            ],
            axis_color: "#1E293B".to_string(),
            error_bar_mode: ErrorBarMode::Sd,
            show_significance: true,
            show_individual_points: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RenderedPlot {
    pub svg: String,
    pub summary_line: String,
}

pub fn render_plot_svg(
    dataset: &DatasetTable,
    kind: PlotKind,
    style: &PlotStyle,
) -> RenderedPlot {
    let w = style.width_mm.max(36.0);
    let h = style.height_mm.max(28.0);
    let margin_left = 13.0;
    let margin_right = 5.0;
    let margin_top = 10.0;
    let margin_bottom = 11.5;
    let plot_w = (w - margin_left - margin_right).max(12.0);
    let plot_h = (h - margin_top - margin_bottom).max(10.0);
    let font_mm = (style.font_size_pt * 25.4 / 72.0).max(1.76);

    let mut body = String::with_capacity(2048);
    let _ = write!(
        body,
        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"#FFFFFF\"/>",
        fmt(w),
        fmt(h)
    );
    let _ = write!(
        body,
        "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"{}, sans-serif\" font-size=\"{}\" font-weight=\"700\" fill=\"{}\">{}</text>",
        fmt(margin_left + plot_w * 0.5),
        fmt(4.4),
        escape_xml(&style.font_family),
        fmt(font_mm * 1.05),
        escape_xml(&style.axis_color),
        escape_xml(&dataset.title)
    );

    let summary_line = match kind {
        PlotKind::BarWithPoints | PlotKind::BoxWhisker => render_categorical_plot(
            &mut body,
            dataset,
            kind,
            style,
            margin_left,
            margin_top,
            plot_w,
            plot_h,
            font_mm,
        ),
        PlotKind::DoseResponse4pl | PlotKind::MichaelisMenten | PlotKind::LinearFit => {
            render_xy_plot(
                &mut body,
                dataset,
                kind,
                style,
                margin_left,
                margin_top,
                plot_w,
                plot_h,
                font_mm,
            )
        }
        PlotKind::KaplanMeier => render_kaplan_meier_plot(
            &mut body,
            dataset,
            style,
            margin_left,
            margin_top,
            plot_w,
            plot_h,
            font_mm,
        ),
    };

    let _ = write!(
        body,
        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.35\"/>\
<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.35\"/>",
        fmt(margin_left),
        fmt(margin_top),
        fmt(margin_left),
        fmt(margin_top + plot_h),
        escape_xml(&style.axis_color),
        fmt(margin_left),
        fmt(margin_top + plot_h),
        fmt(margin_left + plot_w),
        fmt(margin_top + plot_h),
        escape_xml(&style.axis_color)
    );

    let _ = write!(
        body,
        "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"{}, sans-serif\" font-size=\"{}\" fill=\"{}\">{}</text>",
        fmt(margin_left + plot_w * 0.5),
        fmt(h - 2.0),
        escape_xml(&style.font_family),
        fmt(font_mm * 0.92),
        escape_xml(&style.axis_color),
        escape_xml(&dataset.x_label)
    );

    let _ = write!(
        body,
        "<text transform=\"translate({} {}) rotate(-90)\" text-anchor=\"middle\" font-family=\"{}, sans-serif\" font-size=\"{}\" fill=\"{}\">{}</text>",
        fmt(3.8),
        fmt(margin_top + plot_h * 0.5),
        escape_xml(&style.font_family),
        fmt(font_mm * 0.92),
        escape_xml(&style.axis_color),
        escape_xml(&dataset.y_label)
    );

    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\">{}</svg>",
        fmt(w),
        fmt(h),
        body
    );

    RenderedPlot { svg, summary_line }
}

#[allow(clippy::too_many_arguments)]
fn render_categorical_plot(
    out: &mut String,
    dataset: &DatasetTable,
    kind: PlotKind,
    style: &PlotStyle,
    left: f64,
    top: f64,
    plot_w: f64,
    plot_h: f64,
    font_mm: f64,
) -> String {
    let group_values: Vec<Vec<f64>> = dataset
        .groups
        .iter()
        .map(|g| g.active_values())
        .collect();
    let summaries: Vec<_> = group_values
        .iter()
        .map(|vals| summarize_values(vals).ok())
        .collect();

    let max_val = group_values
        .iter()
        .flatten()
        .copied()
        .fold(1.0_f64, f64::max);
    let y_max = max_val * 1.28;
    draw_y_ticks(out, left, top, plot_h, 0.0, y_max, font_mm, style);

    let count = dataset.groups.len().max(1);
    let slot_w = plot_w / count as f64;
    let bar_w = (slot_w * 0.54).min(14.0);
    let mut centers = Vec::with_capacity(count);

    for (idx, group) in dataset.groups.iter().enumerate() {
        let cx = left + slot_w * (idx as f64 + 0.5);
        centers.push(cx);
        let color = &style.palette[idx % style.palette.len()];

        if let Some(Some(sum)) = summaries.get(idx) {
            if kind == PlotKind::BarWithPoints {
                let bar_h = (sum.mean / y_max).clamp(0.0, 1.0) * plot_h;
                let by = top + plot_h - bar_h;
                let _ = write!(
                    out,
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" fill-opacity=\"0.78\" stroke=\"{}\" stroke-width=\"0.3\"/>",
                    fmt(cx - bar_w * 0.5),
                    fmt(by),
                    fmt(bar_w),
                    fmt(bar_h),
                    escape_xml(color),
                    escape_xml(&style.axis_color)
                );
                let err = match style.error_bar_mode {
                    ErrorBarMode::Sd => sum.sd,
                    ErrorBarMode::Sem => sum.sem,
                };
                let y_hi = top + plot_h - ((sum.mean + err) / y_max).clamp(0.0, 1.0) * plot_h;
                let y_lo = top + plot_h - ((sum.mean - err).max(0.0) / y_max).clamp(0.0, 1.0) * plot_h;
                let _ = write!(
                    out,
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.32\"/>\
<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.32\"/>\
<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.32\"/>",
                    fmt(cx),
                    fmt(y_hi),
                    fmt(cx),
                    fmt(y_lo),
                    escape_xml(&style.axis_color),
                    fmt(cx - bar_w * 0.22),
                    fmt(y_hi),
                    fmt(cx + bar_w * 0.22),
                    fmt(y_hi),
                    escape_xml(&style.axis_color),
                    fmt(cx - bar_w * 0.22),
                    fmt(y_lo),
                    fmt(cx + bar_w * 0.22),
                    fmt(y_lo),
                    escape_xml(&style.axis_color)
                );
            } else {
                let y_q1 = top + plot_h - (sum.q1 / y_max).clamp(0.0, 1.0) * plot_h;
                let y_q3 = top + plot_h - (sum.q3 / y_max).clamp(0.0, 1.0) * plot_h;
                let y_med = top + plot_h - (sum.median / y_max).clamp(0.0, 1.0) * plot_h;
                let y_min = top + plot_h - (sum.min / y_max).clamp(0.0, 1.0) * plot_h;
                let y_max_p = top + plot_h - (sum.max / y_max).clamp(0.0, 1.0) * plot_h;
                let _ = write!(
                    out,
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.3\"/>\
<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" fill-opacity=\"0.7\" stroke=\"{}\" stroke-width=\"0.3\"/>\
<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.48\"/>",
                    fmt(cx),
                    fmt(y_max_p),
                    fmt(cx),
                    fmt(y_min),
                    escape_xml(&style.axis_color),
                    fmt(cx - bar_w * 0.5),
                    fmt(y_q3),
                    fmt(bar_w),
                    fmt((y_q1 - y_q3).max(0.5)),
                    escape_xml(color),
                    escape_xml(&style.axis_color),
                    fmt(cx - bar_w * 0.5),
                    fmt(y_med),
                    fmt(cx + bar_w * 0.5),
                    fmt(y_med),
                    escape_xml(&style.axis_color)
                );
            }
        }

        if style.show_individual_points {
            for (pt_idx, &val) in group_values[idx].iter().enumerate() {
                let jitter = ((pt_idx as f64 % 5.0) - 2.0) * (bar_w * 0.14);
                let py = top + plot_h - (val / y_max).clamp(0.0, 1.0) * plot_h;
                let _ = write!(
                    out,
                    "<circle cx=\"{}\" cy=\"{}\" r=\"0.78\" fill=\"#FFFFFF\" stroke=\"{}\" stroke-width=\"0.28\"/>",
                    fmt(cx + jitter),
                    fmt(py),
                    escape_xml(&style.axis_color)
                );
            }
        }

        let _ = write!(
            out,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"{}, sans-serif\" font-size=\"{}\" fill=\"{}\">{}</text>",
            fmt(cx),
            fmt(top + plot_h + font_mm + 1.4),
            escape_xml(&style.font_family),
            fmt(font_mm * 0.88),
            escape_xml(&style.axis_color),
            escape_xml(&group.name)
        );
    }

    let labels: Vec<String> = dataset.groups.iter().map(|g| g.name.clone()).collect();
    if let Ok(anova) = one_way_anova(&labels, &group_values, None) {
        if style.show_significance {
            let mut bracket_y = top + 3.2;
            for pair in anova.post_hoc.iter().filter(|p| p.p_value < 0.05).take(3) {
                let xa = centers[pair.group_a];
                let xb = centers[pair.group_b];
                let _ = write!(
                    out,
                    "<path d=\"M{} {}V{}H{}V{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"0.28\"/>\
<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"{}, sans-serif\" font-size=\"{}\" font-weight=\"700\" fill=\"{}\">{}</text>",
                    fmt(xa),
                    fmt(bracket_y + 1.4),
                    fmt(bracket_y),
                    fmt(xb),
                    fmt(bracket_y + 1.4),
                    escape_xml(&style.axis_color),
                    fmt(0.5 * (xa + xb)),
                    fmt(bracket_y - 0.6),
                    escape_xml(&style.font_family),
                    fmt(font_mm * 0.9),
                    escape_xml(&style.axis_color),
                    escape_xml(&pair.stars)
                );
                bracket_y += 3.6;
            }
        }
        format!(
            "One-way ANOVA F({:.0},{:.0}) = {:.2}, p = {:.4} ({})",
            anova.df_between, anova.df_within, anova.f_statistic, anova.p_value, anova.stars
        )
    } else {
        "Descriptive categorical summary".to_string()
    }
}

#[allow(clippy::too_many_arguments)]
fn render_xy_plot(
    out: &mut String,
    dataset: &DatasetTable,
    kind: PlotKind,
    style: &PlotStyle,
    left: f64,
    top: f64,
    plot_w: f64,
    plot_h: f64,
    font_mm: f64,
) -> String {
    let series_points: Vec<(usize, Vec<(f64, f64)>)> = (0..dataset.groups.len())
        .map(|idx| (idx, dataset.xy_points(idx)))
        .filter(|(_, pts)| !pts.is_empty())
        .collect();
    if series_points.is_empty() {
        return "No XY data points".to_string();
    }

    let is_log_x = kind == PlotKind::DoseResponse4pl;
    let map_x_raw = |x: f64| if is_log_x { x.max(1e-9).log10() } else { x };
    let mut x_min = f64::INFINITY;
    let mut x_max = f64::NEG_INFINITY;
    let mut y_min = 0.0_f64;
    let mut y_max = 1.0_f64;

    for (_, pts) in &series_points {
        for &(x, y) in pts {
            let xm = map_x_raw(x);
            x_min = x_min.min(xm);
            x_max = x_max.max(xm);
            y_min = y_min.min(y);
            y_max = y_max.max(y);
        }
    }
    let x_span = (x_max - x_min).max(1e-6);
    y_max *= 1.15;
    let y_span = (y_max - y_min).max(1e-6);

    draw_y_ticks(out, left, top, plot_h, y_min, y_max, font_mm, style);

    let to_sx = |x: f64| left + ((map_x_raw(x) - x_min) / x_span) * plot_w;
    let to_sy = |y: f64| top + plot_h - ((y - y_min) / y_span).clamp(0.0, 1.0) * plot_h;

    for step in 0..=3 {
        let frac = step as f64 / 3.0;
        let raw_v = x_min + x_span * frac;
        let sx = left + frac * plot_w;
        let label = if is_log_x {
            format!("{:.1}", 10.0_f64.powf(raw_v))
        } else {
            format!("{:.0}", raw_v)
        };
        let _ = write!(
            out,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.28\"/>\
<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"{}, sans-serif\" font-size=\"{}\" fill=\"{}\">{}</text>",
            fmt(sx),
            fmt(top + plot_h),
            fmt(sx),
            fmt(top + plot_h + 1.0),
            escape_xml(&style.axis_color),
            fmt(sx),
            fmt(top + plot_h + font_mm + 1.4),
            escape_xml(&style.font_family),
            fmt(font_mm * 0.8),
            escape_xml(&style.axis_color),
            label
        );
    }

    let palette_len = style.palette.len().max(1);
    let mut annotations = Vec::with_capacity(series_points.len());

    for (legend_row, (g_idx, pts)) in series_points.iter().enumerate() {
        let group = &dataset.groups[*g_idx];
        let series_color = style
            .palette
            .get(*g_idx % palette_len)
            .map(String::as_str)
            .unwrap_or("#2A9D8F");

        for (r_idx, &x) in dataset.x_values.iter().enumerate() {
            let vals = group.row_active_values(r_idx);
            if let Ok(sum) = summarize_values(&vals) {
                let sx = to_sx(x);
                let sy = to_sy(sum.mean);
                let err = match style.error_bar_mode {
                    ErrorBarMode::Sd => sum.sd,
                    ErrorBarMode::Sem => sum.sem,
                };
                if err > 1e-6 {
                    let _ = write!(
                        out,
                        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.24\"/>",
                        fmt(sx),
                        fmt(to_sy(sum.mean + err)),
                        fmt(sx),
                        fmt(to_sy(sum.mean - err)),
                        escape_xml(series_color)
                    );
                }
                let _ = write!(
                    out,
                    "<circle cx=\"{}\" cy=\"{}\" r=\"0.95\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.26\"/>",
                    fmt(sx),
                    fmt(sy),
                    escape_xml(series_color),
                    escape_xml(&style.axis_color)
                );
            }
        }

        let (curve, short_label) = match kind {
            PlotKind::DoseResponse4pl => match fit_4pl_dose_response(pts) {
                Ok(fit) => (
                    fit.curve_points,
                    format!(
                        "{}: IC50={:.2}, Hill={:.2}, R²={:.3}",
                        group.name, fit.ic50, fit.hill_slope, fit.r_squared
                    ),
                ),
                Err(e) => (Vec::new(), format!("{}: {}", group.name, e)),
            },
            PlotKind::MichaelisMenten => match fit_michaelis_menten(pts) {
                Ok(fit) => (
                    fit.curve_points,
                    format!(
                        "{}: Vmax={:.1}, Km={:.2}, R²={:.3}",
                        group.name, fit.v_max, fit.k_m, fit.r_squared
                    ),
                ),
                Err(e) => (Vec::new(), format!("{}: {}", group.name, e)),
            },
            _ => match fit_linear(pts) {
                Ok(fit) => (
                    fit.curve_points,
                    format!(
                        "{}: y={:.2}x+{:.2}, R²={:.3}",
                        group.name, fit.slope, fit.intercept, fit.r_squared
                    ),
                ),
                Err(e) => (Vec::new(), format!("{}: {}", group.name, e)),
            },
        };

        if curve.len() >= 2 {
            let mut d = String::new();
            for (idx, &(x, y)) in curve.iter().enumerate() {
                let cmd = if idx == 0 { "M" } else { "L" };
                let _ = write!(d, "{}{} {}", cmd, fmt(to_sx(x)), fmt(to_sy(y)));
            }
            let _ = write!(
                out,
                "<path data-series=\"{}\" d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"0.55\" stroke-linecap=\"round\"/>",
                escape_xml(&group.name),
                d,
                escape_xml(series_color)
            );
        }

        let legend_y = top + 3.0 + legend_row as f64 * (font_mm * 1.15);
        let _ = write!(
            out,
            "<circle cx=\"{}\" cy=\"{}\" r=\"0.85\" fill=\"{}\"/>\
<text x=\"{}\" y=\"{}\" text-anchor=\"start\" font-family=\"{}, sans-serif\" font-size=\"{}\" font-weight=\"600\" fill=\"{}\">{}</text>",
            fmt(left + 2.2),
            fmt(legend_y - font_mm * 0.25),
            escape_xml(series_color),
            fmt(left + 4.0),
            fmt(legend_y),
            escape_xml(&style.font_family),
            fmt(font_mm * 0.72),
            escape_xml(series_color),
            escape_xml(&short_label)
        );
        annotations.push(short_label);
    }

    annotations.join(" | ")
}

#[allow(clippy::too_many_arguments)]
fn render_kaplan_meier_plot(
    out: &mut String,
    dataset: &DatasetTable,
    style: &PlotStyle,
    left: f64,
    top: f64,
    plot_w: f64,
    plot_h: f64,
    font_mm: f64,
) -> String {
    let mut survival_groups: Vec<(&str, Vec<SurvivalObservation>)> = Vec::new();
    let mut max_time = 1.0_f64;

    for group in &dataset.groups {
        let mut obs = Vec::new();
        for (r_idx, row) in group.rows.iter().enumerate() {
            let Some(&time) = dataset.x_values.get(r_idx) else {
                continue;
            };
            if !time.is_finite() || time < 0.0 {
                continue;
            }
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
                    max_time = max_time.max(time);
                    obs.push(SurvivalObservation {
                        time,
                        event: *val >= 0.5,
                    });
                }
            }
        }
        if !obs.is_empty() {
            survival_groups.push((group.name.as_str(), obs));
        }
    }

    let x_max = (max_time * 1.08).max(1.0);
    let map_x = |t: f64| left + (t / x_max).clamp(0.0, 1.0) * plot_w;
    let map_y = |s: f64| top + (1.0 - s.clamp(0.0, 1.0)) * plot_h;

    let _ = write!(
        out,
        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.35\"/>\
<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.35\"/>",
        fmt(left),
        fmt(top),
        fmt(left),
        fmt(top + plot_h),
        escape_xml(&style.axis_color),
        fmt(left),
        fmt(top + plot_h),
        fmt(left + plot_w),
        fmt(top + plot_h),
        escape_xml(&style.axis_color)
    );
    draw_y_ticks(out, left, top, plot_h, 0.0, 100.0, font_mm, style);

    let _ = write!(
        out,
        "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-family=\"{}, sans-serif\" font-size=\"{}\" fill=\"{}\">{}</text>",
        fmt(left + plot_w * 0.5),
        fmt(top + plot_h + 7.2),
        escape_xml(&style.font_family),
        fmt(font_mm * 0.85),
        escape_xml(&style.axis_color),
        escape_xml(&dataset.x_label)
    );
    let _ = write!(
        out,
        "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" transform=\"rotate(-90 {} {})\" font-family=\"{}, sans-serif\" font-size=\"{}\" fill=\"{}\">Survival (%)</text>",
        fmt(3.4),
        fmt(top + plot_h * 0.5),
        fmt(3.4),
        fmt(top + plot_h * 0.5),
        escape_xml(&style.font_family),
        fmt(font_mm * 0.85),
        escape_xml(&style.axis_color)
    );

    let Ok(lr) = log_rank_test(&survival_groups) else {
        return "Insufficient survival observations".to_string();
    };

    for (idx, curve) in lr.curves.iter().enumerate() {
        let color = style
            .palette
            .get(idx % style.palette.len().max(1))
            .map(String::as_str)
            .unwrap_or("#2A9D8F");
        let mut d = String::new();
        let mut prev_s = 1.0;
        for (p_idx, pt) in curve.points.iter().enumerate() {
            let sx = map_x(pt.time);
            let sy_prev = map_y(prev_s);
            let sy = map_y(pt.survival);
            if p_idx == 0 {
                let _ = write!(d, "M{} {}", fmt(sx), fmt(sy));
            } else {
                let _ = write!(d, "L{} {}L{} {}", fmt(sx), fmt(sy_prev), fmt(sx), fmt(sy));
            }
            if pt.censored > 0 {
                let _ = write!(
                    out,
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.42\"/>",
                    fmt(sx),
                    fmt(sy - 1.2),
                    fmt(sx),
                    fmt(sy + 1.2),
                    escape_xml(color)
                );
            }
            prev_s = pt.survival;
        }
        let _ = write!(
            out,
            "<path data-series=\"{}\" d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"0.65\"/>",
            escape_xml(&curve.label),
            d,
            escape_xml(color)
        );
        let legend_y = top + 3.0 + idx as f64 * (font_mm * 1.15);
        let med_str = curve
            .median_survival
            .map(|m| format!("med={:.1}", m))
            .unwrap_or_else(|| "med=NR".to_string());
        let _ = write!(
            out,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.8\"/>\
<text x=\"{}\" y=\"{}\" text-anchor=\"start\" font-family=\"{}, sans-serif\" font-size=\"{}\" font-weight=\"600\" fill=\"{}\">{} ({})</text>",
            fmt(left + plot_w - 30.0),
            fmt(legend_y - font_mm * 0.25),
            fmt(left + plot_w - 26.5),
            fmt(legend_y - font_mm * 0.25),
            escape_xml(color),
            fmt(left + plot_w - 25.5),
            fmt(legend_y),
            escape_xml(&style.font_family),
            fmt(font_mm * 0.7),
            escape_xml(color),
            escape_xml(&curve.label),
            med_str
        );
    }

    format!(
        "Log-Rank χ²={:.2}, df={:.0}, p={:.4} ({})",
        lr.chi_squared, lr.df, lr.p_value, lr.stars
    )
}

#[allow(clippy::too_many_arguments)]
fn draw_y_ticks(
    out: &mut String,
    left: f64,
    top: f64,
    plot_h: f64,
    y_min: f64,
    y_max: f64,
    font_mm: f64,
    style: &PlotStyle,
) {
    for step in 0..=4 {
        let frac = step as f64 / 4.0;
        let val = y_min + (y_max - y_min) * frac;
        let sy = top + plot_h * (1.0 - frac);
        let _ = write!(
            out,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.28\"/>\
<text x=\"{}\" y=\"{}\" text-anchor=\"end\" font-family=\"{}, sans-serif\" font-size=\"{}\" fill=\"{}\">{:.0}</text>",
            fmt(left - 1.0),
            fmt(sy),
            fmt(left),
            fmt(sy),
            escape_xml(&style.axis_color),
            fmt(left - 1.8),
            fmt(sy + font_mm * 0.32),
            escape_xml(&style.font_family),
            fmt(font_mm * 0.8),
            escape_xml(&style.axis_color),
            val
        );
    }
}

fn fmt(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    let n = if r == -0.0 { 0.0 } else { r };
    let s = format!("{:.2}", n);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn escape_xml(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
