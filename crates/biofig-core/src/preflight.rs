use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use serde::{Deserialize, Serialize};

use crate::schema::{AssetOrigin, BiofigDocument, EmbeddedAsset, LicensePolicy, SceneNode};

const DEUTERANOPIA_MATRIX: [[f64; 3]; 3] = [
    [0.367322, 0.860646, -0.227968],
    [0.280085, 0.672501, 0.047413],
    [-0.011820, 0.042940, 0.968881],
];

const PROTANOPIA_MATRIX: [[f64; 3]; 3] = [
    [0.152286, 1.052583, -0.204868],
    [0.114503, 0.786281, 0.099216],
    [-0.003882, -0.048116, 1.051998],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticSeverity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticCategory {
    LicenseFirewall,
    TypographyFloor,
    ColorblindContrast,
    EmbeddedRaster,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreflightDiagnostic {
    pub severity: DiagnosticSeverity,
    pub category: DiagnosticCategory,
    pub node_id: Option<String>,
    pub asset_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttributionEntry {
    pub asset_id: String,
    pub name: String,
    pub author: String,
    pub source: String,
    pub spdx: String,
    pub doi: Option<String>,
    pub url: Option<String>,
    pub adapted: bool,
    pub credit_line: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttributionLedger {
    pub entries: Vec<AttributionEntry>,
    pub plain_text: String,
    pub markdown: String,
    pub bibtex: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreflightReport {
    pub passed: bool,
    pub strict_passed: bool,
    pub error_count: usize,
    pub warning_count: usize,
    pub diagnostics: Vec<PreflightDiagnostic>,
    pub attribution: AttributionLedger,
}

pub fn run_preflight(doc: &BiofigDocument) -> PreflightReport {
    let mut diagnostics = Vec::new();
    check_license_firewall(doc, &mut diagnostics);
    check_typography_floor(doc, &mut diagnostics);
    check_colorblind_contrast(doc, &mut diagnostics);
    check_embedded_rasters(doc, &mut diagnostics);

    let error_count = diagnostics
        .iter()
        .filter(|d| d.severity == DiagnosticSeverity::Error)
        .count();
    let warning_count = diagnostics
        .iter()
        .filter(|d| d.severity == DiagnosticSeverity::Warning)
        .count();
    let attribution = generate_attribution_ledger(doc);

    PreflightReport {
        passed: error_count == 0,
        strict_passed: error_count == 0 && warning_count == 0,
        error_count,
        warning_count,
        diagnostics,
        attribution,
    }
}

pub fn generate_attribution_ledger(doc: &BiofigDocument) -> AttributionLedger {
    let mut modified_map: BTreeMap<String, bool> = BTreeMap::new();
    for node in &doc.nodes {
        if let SceneNode::Icon(icon) = node {
            let has_override = !icon.group_overrides.is_empty()
                || !icon.role_overrides.is_empty()
                || !icon.eraser_strokes.is_empty();
            let entry = modified_map.entry(icon.asset_ref.clone()).or_insert(false);
            if has_override {
                *entry = true;
            }
        }
    }

    let mut entries = Vec::new();
    for (asset_id, node_modified) in modified_map {
        let Some(asset) = doc.assets.get(&asset_id) else {
            continue;
        };
        let spdx = asset
            .spdx
            .clone()
            .unwrap_or_else(|| "UNVERIFIED".to_string());
        let is_cc_by = spdx.to_ascii_uppercase().starts_with("CC-BY");
        let adapted = is_cc_by && (asset.modified_by_normalizer || node_modified);
        let prefix = if adapted { "Adapted from " } else { "" };
        let doi_suffix = asset
            .doi
            .as_deref()
            .map(|d| format!(" (DOI: {})", d))
            .unwrap_or_default();
        let credit_line = format!(
            "{}\"{}\" by {} via {} ({}){}",
            prefix, asset.name, asset.author, asset.source, spdx, doi_suffix
        );

        entries.push(AttributionEntry {
            asset_id: asset.id.clone(),
            name: asset.name.clone(),
            author: asset.author.clone(),
            source: asset.source.clone(),
            spdx,
            doi: asset.doi.clone(),
            url: asset.url.clone(),
            adapted,
            credit_line,
        });
    }

    let plain_text = if entries.is_empty() {
        "All figure elements are original vector primitives (no external licensed assets)."
            .to_string()
    } else {
        let joined = entries
            .iter()
            .map(|e| e.credit_line.as_str())
            .collect::<Vec<_>>()
            .join("; ");
        format!("Figure icon credits: {}.", joined)
    };

    let mut markdown = String::new();
    if entries.is_empty() {
        markdown.push_str("No external licensed assets referenced.");
    } else {
        markdown.push_str("### Figure Attribution Ledger\n\n");
        for entry in &entries {
            if let Some(url) = &entry.url {
                let _ = writeln!(markdown, "- [{}]({})", entry.credit_line, url);
            } else {
                let _ = writeln!(markdown, "- {}", entry.credit_line);
            }
        }
    }

    let mut bibtex = String::new();
    for entry in &entries {
        let key = sanitize_bibtex_key(&entry.asset_id);
        let note = if entry.adapted {
            format!("Adapted under {}", entry.spdx)
        } else {
            format!("Licensed under {}", entry.spdx)
        };
        let _ = writeln!(
            bibtex,
            "@misc{{{},\n  author = {{{}}},\n  title = {{{}}},\n  howpublished = {{{}}},\n  note = {{{}}}",
            key, entry.author, entry.name, entry.source, note
        );
        if let Some(doi) = &entry.doi {
            let _ = writeln!(bibtex, "  doi = {{{}}},", doi);
        }
        if let Some(url) = &entry.url {
            let _ = writeln!(bibtex, "  url = {{{}}},", url);
        }
        bibtex.push_str("}\n");
    }

    AttributionLedger {
        entries,
        plain_text,
        markdown,
        bibtex,
    }
}

fn check_license_firewall(doc: &BiofigDocument, diagnostics: &mut Vec<PreflightDiagnostic>) {
    let referenced: BTreeSet<&str> = doc
        .nodes
        .iter()
        .filter_map(|node| match node {
            SceneNode::Icon(icon) => Some(icon.asset_ref.as_str()),
            _ => None,
        })
        .collect();

    for asset_id in referenced {
        let Some(asset) = doc.assets.get(asset_id) else {
            diagnostics.push(PreflightDiagnostic {
                severity: DiagnosticSeverity::Error,
                category: DiagnosticCategory::LicenseFirewall,
                node_id: None,
                asset_id: Some(asset_id.to_string()),
                message: format!("Icon references missing asset '{}'", asset_id),
            });
            continue;
        };

        evaluate_asset_policy(doc.meta.license_policy, asset, diagnostics);
    }
}

fn evaluate_asset_policy(
    policy: LicensePolicy,
    asset: &EmbeddedAsset,
    diagnostics: &mut Vec<PreflightDiagnostic>,
) {
    if asset.origin == AssetOrigin::LabOriginal {
        return;
    }

    let spdx_upper = asset
        .spdx
        .as_deref()
        .map(|s| s.trim().to_ascii_uppercase())
        .unwrap_or_default();

    if asset.origin == AssetOrigin::LocalUnverified || spdx_upper.is_empty() {
        let severity = match policy {
            LicensePolicy::Unrestricted => DiagnosticSeverity::Warning,
            LicensePolicy::Cc0Only | LicensePolicy::CcBySafe => DiagnosticSeverity::Error,
        };
        diagnostics.push(PreflightDiagnostic {
            severity,
            category: DiagnosticCategory::LicenseFirewall,
            node_id: None,
            asset_id: Some(asset.id.clone()),
            message: format!(
                "Asset '{}' has unverified license provenance; tag as Own Lab Work, CC0-1.0, or CC-BY-4.0 before publication export",
                asset.name
            ),
        });
        return;
    }

    let is_copyleft_or_nc = spdx_upper.contains("-SA") || spdx_upper.contains("-NC");
    let is_cc0 = spdx_upper == "CC0-1.0" || spdx_upper == "UNLICENSE";
    let is_cc_by_safe = is_cc0
        || spdx_upper == "CC-BY-3.0"
        || spdx_upper == "CC-BY-4.0"
        || spdx_upper == "MIT"
        || spdx_upper == "APACHE-2.0";

    match policy {
        LicensePolicy::Cc0Only if !is_cc0 => {
            diagnostics.push(PreflightDiagnostic {
                severity: DiagnosticSeverity::Error,
                category: DiagnosticCategory::LicenseFirewall,
                node_id: None,
                asset_id: Some(asset.id.clone()),
                message: format!(
                    "Policy CC0_ONLY blocks asset '{}' with license '{}'",
                    asset.name, spdx_upper
                ),
            });
        }
        LicensePolicy::CcBySafe if is_copyleft_or_nc || !is_cc_by_safe => {
            diagnostics.push(PreflightDiagnostic {
                severity: DiagnosticSeverity::Error,
                category: DiagnosticCategory::LicenseFirewall,
                node_id: None,
                asset_id: Some(asset.id.clone()),
                message: format!(
                    "Policy CC_BY_SAFE blocks asset '{}' with license '{}'",
                    asset.name, spdx_upper
                ),
            });
        }
        _ => {}
    }
}

fn check_typography_floor(doc: &BiofigDocument, diagnostics: &mut Vec<PreflightDiagnostic>) {
    let min_pt = doc.meta.journal_preset.spec().min_font_pt;
    for node in &doc.nodes {
        let (node_id, font_pt) = match node {
            SceneNode::RichText(t) => (&t.id, t.font_size_pt),
            SceneNode::CurvedText(t) => (&t.id, t.font_size_pt),
            SceneNode::Table(t) => (&t.id, t.font_size_pt),
            SceneNode::Plot(p) => (&p.id, p.style.font_size_pt),
            _ => continue,
        };
        if font_pt < min_pt {
            diagnostics.push(PreflightDiagnostic {
                severity: DiagnosticSeverity::Error,
                category: DiagnosticCategory::TypographyFloor,
                node_id: Some(node_id.clone()),
                asset_id: None,
                message: format!(
                    "Node '{}' font size {:.1} pt is below the {:.1} pt print floor for {}",
                    node_id,
                    font_pt,
                    min_pt,
                    doc.meta.journal_preset.spec().label
                ),
            });
        }
    }
}

fn check_embedded_rasters(doc: &BiofigDocument, diagnostics: &mut Vec<PreflightDiagnostic>) {
    for asset in doc.assets.values() {
        if asset.svg_inline.contains("<image") {
            diagnostics.push(PreflightDiagnostic {
                severity: DiagnosticSeverity::Warning,
                category: DiagnosticCategory::EmbeddedRaster,
                node_id: None,
                asset_id: Some(asset.id.clone()),
                message: format!(
                    "Asset '{}' contains an embedded raster <image> payload",
                    asset.name
                ),
            });
        }
    }
}

fn check_colorblind_contrast(doc: &BiofigDocument, diagnostics: &mut Vec<PreflightDiagnostic>) {
    let mut colors: Vec<(String, [f64; 3])> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();

    let mut record = |hex: &str| {
        let key = hex.to_ascii_lowercase();
        if seen.insert(key.clone())
            && let Some(rgb) = parse_hex_rgb(&key)
            && !is_near_neutral(rgb)
        {
            colors.push((key, rgb));
        }
    };

    for node in &doc.nodes {
        match node {
            SceneNode::Membrane(m) => {
                record(&m.style.outer_head_color);
                record(&m.style.inner_head_color);
            }
            SceneNode::Protein(p) => {
                record(&p.fill_color);
            }
            SceneNode::Antibody(ab) => {
                record(&ab.fab_left_color);
                record(&ab.fc_color);
            }
            SceneNode::Shape(s) => {
                record(&s.fill_color);
            }
            SceneNode::ParametricBrush(b) => {
                record(&b.style.primary_color);
                record(&b.style.accent_color);
            }
            _ => {}
        }
    }

    for i in 0..colors.len() {
        for j in (i + 1)..colors.len() {
            let (hex_a, rgb_a) = &colors[i];
            let (hex_b, rgb_b) = &colors[j];
            let normal_dist = rgb_distance(*rgb_a, *rgb_b);
            if normal_dist < 0.18 {
                continue;
            }
            let deutan_dist = rgb_distance(
                simulate_cvd(*rgb_a, &DEUTERANOPIA_MATRIX),
                simulate_cvd(*rgb_b, &DEUTERANOPIA_MATRIX),
            );
            let protan_dist = rgb_distance(
                simulate_cvd(*rgb_a, &PROTANOPIA_MATRIX),
                simulate_cvd(*rgb_b, &PROTANOPIA_MATRIX),
            );

            if deutan_dist < 0.09 || protan_dist < 0.09 {
                diagnostics.push(PreflightDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    category: DiagnosticCategory::ColorblindContrast,
                    node_id: None,
                    asset_id: None,
                    message: format!(
                        "Colors {} and {} may be hard to distinguish under red-green color vision deficiency (deutan Δ={:.2}, protan Δ={:.2})",
                        hex_a, hex_b, deutan_dist, protan_dist
                    ),
                });
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssetProvenanceEntry {
    pub asset_id: String,
    pub name: String,
    pub author: String,
    pub source: String,
    pub spdx: String,
    pub sha256: String,
    pub adapted: bool,
    pub credit_line: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BiostatMethodSummary {
    pub plot_id: String,
    pub dataset_title: String,
    pub plot_kind: String,
    pub source_format: String,
    pub group_count: usize,
    pub total_observations: usize,
    pub excluded_outliers: usize,
    pub summary_line: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mol3dProvenanceEntry {
    pub node_id: String,
    pub label: String,
    pub representation: String,
    pub structure_sha256: String,
    pub camera_quaternion: [f64; 4],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProvenanceReport {
    pub schema_version: String,
    pub title: String,
    pub journal_preset: String,
    pub license_policy: String,
    pub preflight_passed: bool,
    pub error_count: usize,
    pub warning_count: usize,
    pub asset_provenance: Vec<AssetProvenanceEntry>,
    pub biostatistics_methods: Vec<BiostatMethodSummary>,
    pub mol3d_structures: Vec<Mol3dProvenanceEntry>,
    pub methods_markdown: String,
}

pub fn generate_provenance_report(doc: &BiofigDocument) -> ProvenanceReport {
    let preflight = run_preflight(doc);
    let spec = doc.meta.journal_preset.spec();

    let asset_provenance: Vec<AssetProvenanceEntry> = preflight
        .attribution
        .entries
        .iter()
        .map(|entry| {
            let sha256 = doc
                .assets
                .get(&entry.asset_id)
                .map(|a| a.sha256.clone())
                .unwrap_or_default();
            AssetProvenanceEntry {
                asset_id: entry.asset_id.clone(),
                name: entry.name.clone(),
                author: entry.author.clone(),
                source: entry.source.clone(),
                spdx: entry.spdx.clone(),
                sha256,
                adapted: entry.adapted,
                credit_line: entry.credit_line.clone(),
            }
        })
        .collect();

    let mut biostatistics_methods = Vec::new();
    let mut mol3d_structures = Vec::new();

    for node in &doc.nodes {
        match node {
            SceneNode::Plot(plot) => {
                let (dataset_title, source_format, group_count, total_observations, excluded_outliers) =
                    if let Some(ds) = doc.datasets.get(&plot.dataset_ref) {
                        let mut total = 0usize;
                        let mut excl = 0usize;
                        for g in &ds.groups {
                            for (r_idx, row) in g.rows.iter().enumerate() {
                                for (c_idx, cell) in row.iter().enumerate() {
                                    if cell.is_some() {
                                        total += 1;
                                        if g.excluded
                                            .get(r_idx)
                                            .and_then(|er| er.get(c_idx))
                                            .copied()
                                            .unwrap_or(false)
                                        {
                                            excl += 1;
                                        }
                                    }
                                }
                            }
                        }
                        (
                            ds.title.clone(),
                            ds.source_format.clone(),
                            ds.groups.len(),
                            total,
                            excl,
                        )
                    } else {
                        (plot.dataset_ref.clone(), "embedded".to_string(), 0, 0, 0)
                    };
                biostatistics_methods.push(BiostatMethodSummary {
                    plot_id: plot.id.clone(),
                    dataset_title,
                    plot_kind: format!("{:?}", plot.kind),
                    source_format,
                    group_count,
                    total_observations,
                    excluded_outliers,
                    summary_line: plot.summary_line.clone(),
                });
            }
            SceneNode::Mol3d(mol) => {
                mol3d_structures.push(Mol3dProvenanceEntry {
                    node_id: mol.id.clone(),
                    label: mol.label.clone(),
                    representation: format!("{:?}", mol.representation),
                    structure_sha256: mol.structure_sha256.clone(),
                    camera_quaternion: mol.camera_quaternion,
                });
            }
            _ => {}
        }
    }

    let mut md = String::new();
    let _ = writeln!(md, "# Figure Provenance & Methods Report");
    let _ = writeln!(md);
    let _ = writeln!(md, "- **Figure Title:** {}", doc.meta.title);
    let _ = writeln!(
        md,
        "- **Journal Specification:** {} ({:.1} × {:.1} mm)",
        spec.label,
        doc.artboards.first().map(|b| b.width_mm).unwrap_or(spec.width_mm),
        doc.artboards
            .first()
            .map(|b| b.height_mm)
            .unwrap_or(spec.default_height_mm)
    );
    let _ = writeln!(md, "- **SPDX License Policy:** {:?}", doc.meta.license_policy);
    let _ = writeln!(
        md,
        "- **Preflight Status:** {} ({} errors, {} warnings)",
        if preflight.passed { "PASSED" } else { "BLOCKED" },
        preflight.error_count,
        preflight.warning_count
    );
    let _ = writeln!(md);
    let _ = writeln!(md, "## Methods Statement");
    let _ = writeln!(
        md,
        "Scientific schematics and multi-panel plates were assembled in SciPlate v2.0 using canonical `.biofig` v{} vector specifications.",
        doc.schema_version
    );

    if !biostatistics_methods.is_empty() {
        let _ = writeln!(md);
        let _ = writeln!(md, "## Embedded Biostatistics & Data Figures");
        for m in &biostatistics_methods {
            let _ = writeln!(
                md,
                "- **{}** (`{}` · {} groups, n={} observations, {} excluded outliers, source `{}`): {}",
                m.dataset_title,
                m.plot_kind,
                m.group_count,
                m.total_observations,
                m.excluded_outliers,
                m.source_format,
                m.summary_line
            );
        }
    }

    if !mol3d_structures.is_empty() {
        let _ = writeln!(md);
        let _ = writeln!(md, "## 3D Structural Models");
        for s in &mol3d_structures {
            let short_hash: String = s.structure_sha256.chars().take(12).collect();
            let _ = writeln!(
                md,
                "- **{}** (`{}` representation · SHA-256 `{}`)",
                s.label, s.representation, short_hash
            );
        }
    }

    let _ = writeln!(md);
    let _ = writeln!(md, "## Asset Attribution & SPDX Provenance");
    if asset_provenance.is_empty() {
        let _ = writeln!(
            md,
            "All vector graphics are original programmatic SciPlate primitives (no third-party licensed assets)."
        );
    } else {
        for a in &asset_provenance {
            let short_hash: String = a.sha256.chars().take(12).collect();
            let _ = writeln!(md, "- {} (SHA-256 `{}`)", a.credit_line, short_hash);
        }
    }

    ProvenanceReport {
        schema_version: doc.schema_version.clone(),
        title: doc.meta.title.clone(),
        journal_preset: spec.label.to_string(),
        license_policy: format!("{:?}", doc.meta.license_policy),
        preflight_passed: preflight.passed,
        error_count: preflight.error_count,
        warning_count: preflight.warning_count,
        asset_provenance,
        biostatistics_methods,
        mol3d_structures,
        methods_markdown: md,
    }
}

fn parse_hex_rgb(hex: &str) -> Option<[f64; 3]> {
    let stripped = hex.strip_prefix('#')?;
    if stripped.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&stripped[0..2], 16).ok()? as f64 / 255.0;
    let g = u8::from_str_radix(&stripped[2..4], 16).ok()? as f64 / 255.0;
    let b = u8::from_str_radix(&stripped[4..6], 16).ok()? as f64 / 255.0;
    Some([r, g, b])
}

fn is_near_neutral(rgb: [f64; 3]) -> bool {
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    let min = rgb[0].min(rgb[1]).min(rgb[2]);
    (max - min) < 0.08
}

fn simulate_cvd(srgb: [f64; 3], matrix: &[[f64; 3]; 3]) -> [f64; 3] {
    let lin = [
        srgb_to_linear(srgb[0]),
        srgb_to_linear(srgb[1]),
        srgb_to_linear(srgb[2]),
    ];
    [
        linear_to_srgb(
            (matrix[0][0] * lin[0] + matrix[0][1] * lin[1] + matrix[0][2] * lin[2]).clamp(0.0, 1.0),
        ),
        linear_to_srgb(
            (matrix[1][0] * lin[0] + matrix[1][1] * lin[1] + matrix[1][2] * lin[2]).clamp(0.0, 1.0),
        ),
        linear_to_srgb(
            (matrix[2][0] * lin[0] + matrix[2][1] * lin[1] + matrix[2][2] * lin[2]).clamp(0.0, 1.0),
        ),
    ]
}

fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f64) -> f64 {
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn rgb_distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dr = a[0] - b[0];
    let dg = a[1] - b[1];
    let db = a[2] - b[2];
    (0.299 * dr * dr + 0.587 * dg * dg + 0.114 * db * db).sqrt()
}

fn sanitize_bibtex_key(input: &str) -> String {
    input
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}
