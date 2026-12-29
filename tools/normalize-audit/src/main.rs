use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use biofig_normalize::{JournalPalette, NormalizeOptions, NormalizeReport, StrokePolicy, normalize_svg};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
struct ManifestEntry {
    id: String,
    name: String,
    file: String,
    source: String,
    author: String,
    spdx: String,
    url: String,
}

#[derive(Debug, Serialize)]
struct PaletteAuditResult {
    palette: String,
    report: NormalizeReport,
    normalized_bytes: usize,
}

#[derive(Debug, Serialize)]
struct IconAuditSummary {
    id: String,
    name: String,
    source: String,
    author: String,
    spdx: String,
    url: String,
    raw_bytes: usize,
    results: Vec<PaletteAuditResult>,
}

#[derive(Debug, Serialize)]
struct AuditTotals {
    icons_audited: usize,
    total_variants: usize,
    total_paths: usize,
    total_gradients_remapped: usize,
    total_filters_stripped: usize,
    total_rasters_flagged: usize,
    adapted_cc_by_icons: usize,
}

#[derive(Debug, Serialize)]
struct AuditReportJson {
    totals: AuditTotals,
    icons: Vec<IconAuditSummary>,
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let fixtures_dir = args
        .get(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("fixtures/open-svgs"));
    let output_dir = args
        .get(2)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("reports"));

    let manifest_path = fixtures_dir.join("manifest.json");
    let manifest_text = fs::read_to_string(&manifest_path)
        .unwrap_or_else(|err| panic!("failed to read {}: {}", manifest_path.display(), err));
    let entries: Vec<ManifestEntry> = serde_json::from_str(&manifest_text)
        .unwrap_or_else(|err| panic!("invalid manifest json: {}", err));

    fs::create_dir_all(&output_dir)
        .unwrap_or_else(|err| panic!("failed to create {}: {}", output_dir.display(), err));

    let mut summaries = Vec::with_capacity(entries.len());
    let mut html_rows = String::new();
    let mut totals = AuditTotals {
        icons_audited: entries.len(),
        total_variants: 0,
        total_paths: 0,
        total_gradients_remapped: 0,
        total_filters_stripped: 0,
        total_rasters_flagged: 0,
        adapted_cc_by_icons: 0,
    };

    for entry in &entries {
        let svg_path = fixtures_dir.join(&entry.file);
        let raw_svg = fs::read_to_string(&svg_path)
            .unwrap_or_else(|err| panic!("failed to read {}: {}", svg_path.display(), err));

        let mut variant_results = Vec::new();
        let mut variant_cards = String::new();
        let mut cc_by_counted = false;

        for &palette in JournalPalette::all() {
            let options = NormalizeOptions {
                palette,
                stroke_policy: StrokePolicy::default(),
                source_spdx: Some(entry.spdx.clone()),
                ..NormalizeOptions::default()
            };
            let normalized = normalize_svg(&raw_svg, &options).unwrap_or_else(|err| {
                panic!(
                    "failed to normalize {} ({}): {}",
                    entry.id,
                    palette.slug(),
                    err
                )
            });

            if palette == JournalPalette::Nature {
                totals.total_paths += normalized.report.paths_emitted;
                totals.total_gradients_remapped += normalized.report.gradients_remapped;
                totals.total_filters_stripped += normalized.report.filters_stripped;
                totals.total_rasters_flagged += normalized.report.raster_images_flagged;
            }
            if normalized.report.requires_adapted_attribution && !cc_by_counted {
                totals.adapted_cc_by_icons += 1;
                cc_by_counted = true;
            }
            totals.total_variants += 1;

            let roles = normalized
                .report
                .color_roles
                .iter()
                .map(|role| format!("<span class=\"chip\">{}</span>", escape_html(role)))
                .collect::<Vec<_>>()
                .join("");

            let _ = write!(
                variant_cards,
                "<div class=\"card\"><div class=\"card-title\">{}</div><div class=\"preview\"><img src=\"{}\" alt=\"{}\"/></div><div class=\"meta\">paths: {} | grads: {} | filters: {} | rasters: {}</div><div class=\"chips\">{}</div></div>",
                palette.display_name(),
                svg_data_uri(&normalized.svg),
                escape_html(&entry.name),
                normalized.report.paths_emitted,
                normalized.report.gradients_remapped,
                normalized.report.filters_stripped,
                normalized.report.raster_images_flagged,
                roles
            );

            variant_results.push(PaletteAuditResult {
                palette: palette.slug().to_string(),
                normalized_bytes: normalized.svg.len(),
                report: normalized.report,
            });
        }

        let adapted_badge = if cc_by_counted {
            format!(
                "<span class=\"badge badge-warn\">Adapted from {} ({})</span>",
                escape_html(&entry.author),
                escape_html(&entry.spdx)
            )
        } else {
            format!("<span class=\"badge badge-ok\">{}</span>", escape_html(&entry.spdx))
        };

        let _ = write!(
            html_rows,
            "<section class=\"row\"><header class=\"row-head\"><div><h2>{}</h2><span class=\"sub\">{} &middot; {} &middot; <a href=\"{}\" target=\"_blank\" rel=\"noreferrer\">source</a></span></div><div>{}</div></header><div class=\"grid\"><div class=\"card original\"><div class=\"card-title\">Original</div><div class=\"preview\"><img src=\"{}\" alt=\"{}\"/></div><div class=\"meta\">{} bytes</div></div>{}</div></section>",
            escape_html(&entry.name),
            escape_html(&entry.source),
            escape_html(&entry.author),
            escape_html(&entry.url),
            adapted_badge,
            svg_data_uri(&raw_svg),
            escape_html(&entry.name),
            raw_svg.len(),
            variant_cards
        );

        summaries.push(IconAuditSummary {
            id: entry.id.clone(),
            name: entry.name.clone(),
            source: entry.source.clone(),
            author: entry.author.clone(),
            spdx: entry.spdx.clone(),
            url: entry.url.clone(),
            raw_bytes: raw_svg.len(),
            results: variant_results,
        });
    }

    let html = build_html_document(&totals, &html_rows);
    let html_path = output_dir.join("normalizer-audit.html");
    fs::write(&html_path, html)
        .unwrap_or_else(|err| panic!("failed to write {}: {}", html_path.display(), err));

    let report_json = AuditReportJson {
        totals,
        icons: summaries,
    };
    let json_path = output_dir.join("normalizer-audit.json");
    let json_text = serde_json::to_string_pretty(&report_json).expect("serialize audit json");
    fs::write(&json_path, json_text)
        .unwrap_or_else(|err| panic!("failed to write {}: {}", json_path.display(), err));

    print_console_summary(&html_path, &json_path, &report_json.totals);
}

fn print_console_summary(html_path: &Path, json_path: &Path, totals: &AuditTotals) {
    println!(
        "Audited {} icons ({} normalized variants) | paths={} gradients={} filters_stripped={} rasters_flagged={} cc_by_adapted={}",
        totals.icons_audited,
        totals.total_variants,
        totals.total_paths,
        totals.total_gradients_remapped,
        totals.total_filters_stripped,
        totals.total_rasters_flagged,
        totals.adapted_cc_by_icons
    );
    println!("HTML report: {}", html_path.display());
    println!("JSON report: {}", json_path.display());
}

fn build_html_document(totals: &AuditTotals, rows: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"/><title>SciPlate Phase 0 — Oklab SVG Normalizer Audit</title><style>\
body{{margin:0;padding:24px;font-family:system-ui,-apple-system,sans-serif;background:#0f172a;color:#e2e8f0;}}\
h1{{margin:0 0 8px;font-size:24px;}}h2{{margin:0;font-size:16px;}}\
.summary{{display:flex;flex-wrap:wrap;gap:12px;margin:16px 0 24px;}}\
.stat{{background:#1e293b;border:1px solid #334155;border-radius:10px;padding:12px 16px;min-width:140px;}}\
.stat strong{{display:block;font-size:22px;color:#38bdf8;}}\
.row{{background:#1e293b;border:1px solid #334155;border-radius:12px;padding:16px;margin-bottom:20px;}}\
.row-head{{display:flex;justify-content:space-between;align-items:center;gap:12px;margin-bottom:12px;}}\
.sub{{font-size:12px;color:#94a3b8;}}.sub a{{color:#38bdf8;}}\
.grid{{display:grid;grid-template-columns:repeat(5,minmax(0,1fr));gap:12px;}}\
.card{{background:#0f172a;border:1px solid #334155;border-radius:10px;padding:10px;display:flex;flex-direction:column;gap:8px;}}\
.card.original{{border-color:#475569;}}\
.card-title{{font-size:12px;font-weight:600;color:#cbd5e1;text-transform:uppercase;letter-spacing:.04em;}}\
.preview{{background:#ffffff;border-radius:8px;height:148px;display:flex;align-items:center;justify-content:center;padding:10px;overflow:hidden;}}\
.preview img{{max-width:100%;max-height:100%;object-fit:contain;}}\
.meta{{font-size:11px;color:#94a3b8;}}\
.chips{{display:flex;flex-wrap:wrap;gap:4px;}}\
.chip{{font-size:10px;background:#334155;color:#e2e8f0;padding:2px 6px;border-radius:999px;}}\
.badge{{font-size:11px;font-weight:600;padding:4px 10px;border-radius:999px;}}\
.badge-ok{{background:#064e3b;color:#6ee7b7;}}\
.badge-warn{{background:#78350f;color:#fde68a;}}\
</style></head><body>\
<h1>SciPlate Phase 0 — Oklab SVG Normalizer Audit</h1>\
<div class=\"summary\">\
<div class=\"stat\"><strong>{}</strong>Icons Audited</div>\
<div class=\"stat\"><strong>{}</strong>Normalized Variants</div>\
<div class=\"stat\"><strong>{}</strong>Paths Emitted</div>\
<div class=\"stat\"><strong>{}</strong>Gradients Remapped</div>\
<div class=\"stat\"><strong>{}</strong>Filters Stripped</div>\
<div class=\"stat\"><strong>{}</strong>Rasters Flagged</div>\
<div class=\"stat\"><strong>{}</strong>CC-BY Adapted Notices</div>\
</div>{}</body></html>",
        totals.icons_audited,
        totals.total_variants,
        totals.total_paths,
        totals.total_gradients_remapped,
        totals.total_filters_stripped,
        totals.total_rasters_flagged,
        totals.adapted_cc_by_icons,
        rows
    )
}

fn svg_data_uri(svg: &str) -> String {
    format!("data:image/svg+xml;base64,{}", encode_base64(svg.as_bytes()))
}

fn encode_base64(bytes: &[u8]) -> String {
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

fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
