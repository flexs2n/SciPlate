use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;

use biofig_core::{LicensePolicy, derive_icon_aliases};
use biofig_normalize::{JournalPalette, NormalizeOptions, StrokePolicy, StyleMode, normalize_svg};
use serde::{Deserialize, Serialize};

use crate::error::IoError;
use crate::registry::{IconRecord, IconRegistry, compute_sha256};

#[derive(Debug, Clone, Default)]
pub struct PackBuildConfig {
    pub bioicons_dir: Option<PathBuf>,
    pub healthicons_dir: Option<PathBuf>,
    pub nih_bioart_dir: Option<PathBuf>,
    pub scidraw_dir: Option<PathBuf>,
    pub manifest_dirs: Vec<PathBuf>,
    pub policy: Option<LicensePolicy>,
    pub palette: Option<JournalPalette>,
    pub skip_rasters: bool,
    pub max_svg_bytes: usize,
    pub max_icons: Option<usize>,
    pub web_index_limit: usize,
}

impl PackBuildConfig {
    pub fn with_defaults() -> Self {
        Self {
            bioicons_dir: None,
            healthicons_dir: None,
            nih_bioart_dir: None,
            scidraw_dir: None,
            manifest_dirs: Vec::new(),
            policy: Some(LicensePolicy::CcBySafe),
            palette: Some(JournalPalette::Nature),
            skip_rasters: true,
            max_svg_bytes: 512 * 1024,
            max_icons: None,
            web_index_limit: 240,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackBuildReport {
    pub total_discovered: usize,
    pub indexed_count: usize,
    pub skipped_license: usize,
    pub skipped_duplicate: usize,
    pub skipped_raster_only: usize,
    pub skipped_parse_error: usize,
    pub skipped_too_large: usize,
    pub by_source: BTreeMap<String, usize>,
    pub by_spdx: BTreeMap<String, usize>,
    pub by_category: BTreeMap<String, usize>,
}

#[derive(Debug, Clone)]
struct RawIconCandidate {
    id: String,
    name: String,
    category: String,
    author: String,
    source: String,
    spdx: String,
    url: Option<String>,
    svg_path: PathBuf,
}

#[derive(Debug, Deserialize)]
struct BioiconsCatalogEntry {
    name: String,
    category: String,
    license: String,
    author: String,
}

#[derive(Debug, Deserialize)]
struct ManifestEntry {
    id: String,
    name: String,
    file: String,
    source: String,
    author: String,
    spdx: String,
    url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SciDrawMetaEntry {
    file: String,
    name: Option<String>,
    category: Option<String>,
    author: Option<String>,
    doi: Option<String>,
    spdx: Option<String>,
}

#[derive(Debug, Deserialize)]
struct NihBioArtMetaEntry {
    file: String,
    name: Option<String>,
    category: Option<String>,
    bioart_id: Option<String>,
    url: Option<String>,
}

pub fn build_open_icon_pack(
    config: &PackBuildConfig,
    db_path: &Path,
    web_index_path: Option<&Path>,
    report_path: Option<&Path>,
) -> Result<PackBuildReport, IoError> {
    let policy = config.policy.unwrap_or(LicensePolicy::CcBySafe);
    let palette = config.palette.unwrap_or(JournalPalette::Nature);
    let max_bytes = if config.max_svg_bytes == 0 {
        512 * 1024
    } else {
        config.max_svg_bytes
    };

    let mut candidates = Vec::new();
    if let Some(dir) = &config.bioicons_dir {
        collect_bioicons_candidates(dir, &mut candidates)?;
    }
    if let Some(dir) = &config.healthicons_dir {
        collect_healthicons_candidates(dir, &mut candidates)?;
    }
    if let Some(dir) = &config.nih_bioart_dir {
        collect_nih_bioart_candidates(dir, &mut candidates)?;
    }
    if let Some(dir) = &config.scidraw_dir {
        collect_scidraw_candidates(dir, &mut candidates)?;
    }
    for dir in &config.manifest_dirs {
        collect_manifest_candidates(dir, &mut candidates)?;
    }

    if let Some(limit) = config.max_icons {
        candidates.truncate(limit);
    }

    let total_discovered = candidates.len();
    let mut skipped_license = 0usize;
    let mut license_ok = Vec::with_capacity(candidates.len());
    for cand in candidates {
        if is_spdx_allowed(&cand.spdx, policy) {
            license_ok.push(cand);
        } else {
            skipped_license += 1;
        }
    }

    let worker_count = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 12);

    let chunk_size = (license_ok.len() / worker_count).max(1);
    let processed_records: Mutex<Vec<IconRecord>> = Mutex::new(Vec::with_capacity(license_ok.len()));
    let skipped_raster_only = Mutex::new(0usize);
    let skipped_parse_error = Mutex::new(0usize);
    let skipped_too_large = Mutex::new(0usize);

    thread::scope(|scope| {
        for chunk in license_ok.chunks(chunk_size) {
            let records_ref = &processed_records;
            let raster_ref = &skipped_raster_only;
            let parse_ref = &skipped_parse_error;
            let large_ref = &skipped_too_large;

            scope.spawn(move || {
                let mut local_records = Vec::with_capacity(chunk.len());
                let mut local_raster = 0usize;
                let mut local_parse = 0usize;
                let mut local_large = 0usize;

                for cand in chunk {
                    let Ok(meta) = fs::metadata(&cand.svg_path) else {
                        local_parse += 1;
                        continue;
                    };
                    if meta.len() as usize > max_bytes {
                        local_large += 1;
                        continue;
                    }
                    let Ok(raw_svg) = fs::read_to_string(&cand.svg_path) else {
                        local_parse += 1;
                        continue;
                    };
                    let options = NormalizeOptions {
                        palette,
                        stroke_policy: StrokePolicy::default(),
                        source_spdx: Some(cand.spdx.clone()),
                        style_mode: StyleMode::BioRender25D,
                    };
                    match normalize_svg(&raw_svg, &options) {
                        Ok(normalized) => {
                            if config.skip_rasters
                                && normalized.report.raster_images_flagged > 0
                                && normalized.report.paths_emitted == 0
                            {
                                local_raster += 1;
                                continue;
                            }
                            let sha256 = compute_sha256(normalized.svg.as_bytes());
                            let aliases =
                                derive_icon_aliases(&cand.name, &cand.category, &cand.source);
                            local_records.push(IconRecord {
                                id: cand.id.clone(),
                                name: cand.name.clone(),
                                category: cand.category.clone(),
                                author: cand.author.clone(),
                                source: cand.source.clone(),
                                spdx: cand.spdx.clone(),
                                url: cand.url.clone(),
                                sha256,
                                svg_inline: normalized.svg,
                                aliases,
                                quality_score: normalized.report.quality_score,
                            });
                        }
                        Err(_) => {
                            local_parse += 1;
                        }
                    }
                }

                records_ref.lock().unwrap().extend(local_records);
                *raster_ref.lock().unwrap() += local_raster;
                *parse_ref.lock().unwrap() += local_parse;
                *large_ref.lock().unwrap() += local_large;
            });
        }
    });

    let mut all_records = processed_records.into_inner().unwrap();
    all_records.sort_by(|a, b| a.id.cmp(&b.id));

    let mut seen_hashes = BTreeSet::new();
    let mut seen_ids = BTreeSet::new();
    let mut deduped = Vec::with_capacity(all_records.len());
    let mut skipped_duplicate = 0usize;

    for mut rec in all_records {
        if !seen_hashes.insert(rec.sha256.clone()) {
            skipped_duplicate += 1;
            continue;
        }
        if !seen_ids.insert(rec.id.clone()) {
            rec.id = format!("{}_{}", rec.id, &rec.sha256[..8]);
            seen_ids.insert(rec.id.clone());
        }
        deduped.push(rec);
    }

    if let Some(parent) = db_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let mut registry = IconRegistry::open_file(db_path)?;
    registry.upsert_batch(&deduped)?;

    let mut by_source = BTreeMap::new();
    let mut by_spdx = BTreeMap::new();
    let mut by_category = BTreeMap::new();
    for rec in &deduped {
        *by_source.entry(rec.source.clone()).or_insert(0) += 1;
        *by_spdx.entry(rec.spdx.clone()).or_insert(0) += 1;
        *by_category.entry(rec.category.clone()).or_insert(0) += 1;
    }

    let report = PackBuildReport {
        total_discovered,
        indexed_count: deduped.len(),
        skipped_license,
        skipped_duplicate,
        skipped_raster_only: skipped_raster_only.into_inner().unwrap(),
        skipped_parse_error: skipped_parse_error.into_inner().unwrap(),
        skipped_too_large: skipped_too_large.into_inner().unwrap(),
        by_source,
        by_spdx,
        by_category,
    };

    if let Some(web_path) = web_index_path {
        if let Some(parent) = web_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let sample = select_balanced_web_sample(&deduped, config.web_index_limit.max(24));
        let json = serde_json::to_string(&sample)?;
        fs::write(web_path, json)?;
    }

    if let Some(rep_path) = report_path {
        if let Some(parent) = rep_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(&report)?;
        fs::write(rep_path, json)?;
    }

    Ok(report)
}

fn select_balanced_web_sample(records: &[IconRecord], limit: usize) -> Vec<IconRecord> {
    let mut by_bucket: BTreeMap<(&str, &str), Vec<&IconRecord>> = BTreeMap::new();
    for rec in records {
        if rec.svg_inline.len() <= 24 * 1024 {
            by_bucket
                .entry((rec.source.as_str(), rec.category.as_str()))
                .or_default()
                .push(rec);
        }
    }
    for bucket in by_bucket.values_mut() {
        bucket.sort_by(|a, b| {
            b.quality_score
                .total_cmp(&a.quality_score)
                .then_with(|| a.name.cmp(&b.name))
        });
    }
    let mut out = Vec::with_capacity(limit.min(records.len()));
    let mut round = 0usize;
    while out.len() < limit {
        let mut added_any = false;
        for bucket in by_bucket.values() {
            if let Some(&rec) = bucket.get(round) {
                out.push(rec.clone());
                added_any = true;
                if out.len() >= limit {
                    break;
                }
            }
        }
        if !added_any {
            break;
        }
        round += 1;
    }
    out
}

fn collect_bioicons_candidates(
    repo_dir: &Path,
    out: &mut Vec<RawIconCandidate>,
) -> Result<(), IoError> {
    let icons_root = repo_dir.join("static").join("icons");
    let primary_catalog = icons_root.join("icons.json");
    let fallback_catalog = repo_dir.join("static").join("icons.json");
    let catalog_path = if primary_catalog.exists() {
        primary_catalog
    } else if fallback_catalog.exists() {
        fallback_catalog
    } else {
        return Ok(());
    };
    if !icons_root.exists() {
        return Ok(());
    }
    let raw = fs::read_to_string(&catalog_path)?;
    let entries: Vec<BioiconsCatalogEntry> =
        serde_json::from_str(raw.trim_start_matches('\u{feff}'))?;
    for entry in entries {
        let candidate_path = icons_root
            .join(&entry.license)
            .join(&entry.category)
            .join(&entry.author)
            .join(format!("{}.svg", entry.name));
        if !candidate_path.exists() {
            continue;
        }
        let spdx = canonicalize_spdx(&entry.license);
        let source = if entry.author.eq_ignore_ascii_case("Servier") {
            "Servier Medical Art (Bioicons)".to_string()
        } else if entry.author.eq_ignore_ascii_case("DBCLS") {
            "DBCLS TogoTV (Bioicons)".to_string()
        } else {
            "Bioicons".to_string()
        };
        let id = sanitize_id(&format!(
            "bioicons_{}_{}_{}",
            entry.category, entry.author, entry.name
        ));
        let url = Some(format!(
            "https://bioicons.com/?icon={}",
            entry.name.replace(' ', "%20")
        ));
        out.push(RawIconCandidate {
            id,
            name: humanize_name(&entry.name),
            category: humanize_name(&entry.category),
            author: entry.author,
            source,
            spdx,
            url,
            svg_path: candidate_path,
        });
    }
    Ok(())
}

fn collect_healthicons_candidates(
    repo_dir: &Path,
    out: &mut Vec<RawIconCandidate>,
) -> Result<(), IoError> {
    let outline_root = repo_dir.join("public").join("icons").join("svg").join("outline");
    let search_root = if outline_root.exists() {
        outline_root
    } else {
        repo_dir.to_path_buf()
    };
    let mut svg_files = Vec::new();
    walk_svg_files(&search_root, &mut svg_files)?;
    for svg_path in svg_files {
        let stem = svg_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("icon");
        let category = svg_path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("medical");
        let id = sanitize_id(&format!("healthicons_{}_{}", category, stem));
        out.push(RawIconCandidate {
            id,
            name: humanize_name(stem),
            category: humanize_name(category),
            author: "Health Icons Contributors".to_string(),
            source: "Health Icons".to_string(),
            spdx: "CC0-1.0".to_string(),
            url: Some("https://healthicons.org".to_string()),
            svg_path,
        });
    }
    Ok(())
}

fn collect_nih_bioart_candidates(
    dir: &Path,
    out: &mut Vec<RawIconCandidate>,
) -> Result<(), IoError> {
    if !dir.exists() {
        return Ok(());
    }
    let meta_path = dir.join("metadata.json");
    if meta_path.exists() {
        let raw = fs::read_to_string(&meta_path)?;
        let entries: Vec<NihBioArtMetaEntry> =
            serde_json::from_str(raw.trim_start_matches('\u{feff}'))?;
        for entry in entries {
            let svg_path = dir.join(&entry.file);
            if !svg_path.exists() {
                continue;
            }
            let stem = svg_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("bioart");
            let name = entry.name.unwrap_or_else(|| humanize_name(stem));
            let category = entry.category.unwrap_or_else(|| "NIH BioArt".to_string());
            let url = entry
                .url
                .or_else(|| {
                    entry
                        .bioart_id
                        .as_deref()
                        .map(|id| format!("https://bioart.niaid.nih.gov/bioart/{}", id))
                })
                .or_else(|| Some("https://bioart.niaid.nih.gov".to_string()));
            out.push(RawIconCandidate {
                id: sanitize_id(&format!("nih_bioart_{}_{}", category, stem)),
                name,
                category,
                author: "NIAID Visual & Medical Arts".to_string(),
                source: "NIH BioArt Source".to_string(),
                spdx: "CC0-1.0".to_string(),
                url,
                svg_path,
            });
        }
        return Ok(());
    }
    let mut svg_files = Vec::new();
    walk_svg_files(dir, &mut svg_files)?;
    for svg_path in svg_files {
        let stem = svg_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("bioart");
        let category = svg_path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("NIH BioArt");
        let id = sanitize_id(&format!("nih_bioart_{}_{}", category, stem));
        out.push(RawIconCandidate {
            id,
            name: humanize_name(stem),
            category: humanize_name(category),
            author: "NIAID Visual & Medical Arts".to_string(),
            source: "NIH BioArt Source".to_string(),
            spdx: "CC0-1.0".to_string(),
            url: Some("https://bioart.niaid.nih.gov".to_string()),
            svg_path,
        });
    }
    Ok(())
}

fn collect_scidraw_candidates(
    dir: &Path,
    out: &mut Vec<RawIconCandidate>,
) -> Result<(), IoError> {
    if !dir.exists() {
        return Ok(());
    }
    let meta_path = dir.join("metadata.json");
    if meta_path.exists() {
        let raw = fs::read_to_string(&meta_path)?;
        let entries: Vec<SciDrawMetaEntry> =
            serde_json::from_str(raw.trim_start_matches('\u{feff}'))?;
        for entry in entries {
            let svg_path = dir.join(&entry.file);
            if !svg_path.exists() {
                continue;
            }
            let stem = svg_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("scidraw");
            let name = entry.name.unwrap_or_else(|| humanize_name(stem));
            let category = entry.category.unwrap_or_else(|| "Model Organisms".to_string());
            let author = entry.author.unwrap_or_else(|| "SciDraw Contributor".to_string());
            let spdx = canonicalize_spdx(entry.spdx.as_deref().unwrap_or("CC-BY-4.0"));
            let url = entry
                .doi
                .map(|d| format!("https://doi.org/{}", d))
                .or_else(|| Some("https://scidraw.io".to_string()));
            out.push(RawIconCandidate {
                id: sanitize_id(&format!("scidraw_{}_{}", category, stem)),
                name,
                category,
                author,
                source: "SciDraw".to_string(),
                spdx,
                url,
                svg_path,
            });
        }
        return Ok(());
    }

    let mut svg_files = Vec::new();
    walk_svg_files(dir, &mut svg_files)?;
    for svg_path in svg_files {
        let stem = svg_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("scidraw");
        let category = svg_path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("SciDraw");
        out.push(RawIconCandidate {
            id: sanitize_id(&format!("scidraw_{}_{}", category, stem)),
            name: humanize_name(stem),
            category: humanize_name(category),
            author: "SciDraw Contributor".to_string(),
            source: "SciDraw".to_string(),
            spdx: "CC-BY-4.0".to_string(),
            url: Some("https://scidraw.io".to_string()),
            svg_path,
        });
    }
    Ok(())
}

fn collect_manifest_candidates(
    dir: &Path,
    out: &mut Vec<RawIconCandidate>,
) -> Result<(), IoError> {
    let manifest_path = dir.join("manifest.json");
    if !manifest_path.exists() {
        return Ok(());
    }
    let raw = fs::read_to_string(&manifest_path)?;
    let entries: Vec<ManifestEntry> = serde_json::from_str(raw.trim_start_matches('\u{feff}'))?;
    for entry in entries {
        let svg_path = dir.join(&entry.file);
        if !svg_path.exists() {
            continue;
        }
        out.push(RawIconCandidate {
            id: entry.id,
            name: entry.name,
            category: humanize_name(&entry.source),
            author: entry.author,
            source: entry.source,
            spdx: canonicalize_spdx(&entry.spdx),
            url: entry.url,
            svg_path,
        });
    }
    Ok(())
}

fn walk_svg_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), IoError> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            walk_svg_files(&path, out)?;
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
        {
            out.push(path);
        }
    }
    Ok(())
}

pub fn canonicalize_spdx(raw: &str) -> String {
    let norm = raw.trim().to_ascii_lowercase().replace(['_', ' '], "-");
    match norm.as_str() {
        "cc0" | "cc-0" | "cc0-1.0" | "public-domain" | "pd" | "unlicense" => "CC0-1.0".to_string(),
        "cc-by-3.0" | "cc-by-3" => "CC-BY-3.0".to_string(),
        "cc-by-4.0" | "cc-by-4" | "cc-by" => "CC-BY-4.0".to_string(),
        "mit" => "MIT".to_string(),
        "apache-2.0" | "apache2" => "Apache-2.0".to_string(),
        "cc-by-sa-4.0" | "cc-by-sa-3.0" | "cc-by-sa" => "CC-BY-SA-4.0".to_string(),
        "cc-by-nc-4.0" | "cc-by-nc" => "CC-BY-NC-4.0".to_string(),
        other => other.to_ascii_uppercase(),
    }
}

fn is_spdx_allowed(spdx: &str, policy: LicensePolicy) -> bool {
    let upper = spdx.trim().to_ascii_uppercase();
    match policy {
        LicensePolicy::Unrestricted => true,
        LicensePolicy::Cc0Only => upper == "CC0-1.0" || upper == "UNLICENSE",
        LicensePolicy::CcBySafe => {
            !upper.contains("-SA")
                && !upper.contains("-NC")
                && matches!(
                    upper.as_str(),
                    "CC0-1.0" | "UNLICENSE" | "CC-BY-3.0" | "CC-BY-4.0" | "MIT" | "APACHE-2.0"
                )
        }
    }
}

fn sanitize_id(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_underscore = false;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_underscore = false;
        } else if !prev_underscore {
            out.push('_');
            prev_underscore = true;
        }
    }
    out.trim_matches('_').to_string()
}

fn humanize_name(raw: &str) -> String {
    raw.replace(['_', '-'], " ")
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
