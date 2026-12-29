#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use biofig_core::{
    AssetOrigin, BiofigDocument, BrandKitTheme, EmbeddedAsset, JournalPreset, LicensePolicy,
    PreflightReport, run_preflight,
};
use biofig_io::{
    ExportFormat, ExportManifest, ExportOptions, IconRecord, IconRegistry, compute_sha256,
    export_to_directory, restyle_document,
};
use biofig_normalize::{JournalPalette, NormalizeOptions, StrokePolicy, normalize_svg};
use flate2::read::GzDecoder;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

const DEFAULT_ICON_PACK_RELEASE_URL: &str =
    "https://github.com/flexs2n/SciPlate/releases/latest/download/sciplate-starter-pack.sqlite.gz";

struct AppState {
    registry: Mutex<IconRegistry>,
    pack_source: Mutex<String>,
    pack_path: Mutex<Option<PathBuf>>,
    pending_open_file: Mutex<Option<String>>,
    watch_stop: Mutex<Option<Arc<AtomicBool>>>,
}

#[derive(Debug, Clone, Serialize)]
struct IconPackStatus {
    installed_count: usize,
    source: String,
    db_path: Option<String>,
    full_pack_installed: bool,
}

#[derive(Debug, Clone, Serialize)]
struct IconPackProgress {
    stage: String,
    message: String,
    progress_pct: u8,
}

#[derive(Debug, Clone, Serialize)]
struct FetchedStructureResult {
    label: String,
    format: String,
    content: String,
    source_url: String,
    cached: bool,
}

fn curl_binary() -> &'static str {
    if cfg!(windows) {
        "curl.exe"
    } else {
        "curl"
    }
}

fn download_url_to_file(url: &str, dest: &Path, timeout_secs: u32) -> Result<(), String> {
    if let Some(parent) = dest.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let timeout_str = timeout_secs.to_string();
    let status = Command::new(curl_binary())
        .args([
            "-fsSL",
            "-A",
            "SciPlate-Desktop/2.0",
            "--max-time",
            &timeout_str,
            url,
            "-o",
        ])
        .arg(dest)
        .status()
        .map_err(|err| format!("failed to launch curl: {}", err))?;
    if !status.success() {
        let _ = fs::remove_file(dest);
        return Err(format!("download failed for {} (exit {:?})", url, status.code()));
    }
    Ok(())
}

fn sanitize_accession(raw: &str) -> Result<String, String> {
    let cleaned: String = raw
        .trim()
        .to_ascii_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if cleaned.len() < 4 || cleaned.len() > 20 {
        return Err("enter a valid 4-character PDB ID (e.g. 1CRN) or UniProt accession (e.g. P69905)".to_string());
    }
    Ok(cleaned)
}

#[tauri::command]
fn consume_pending_open_file(state: State<'_, AppState>) -> Result<Option<String>, String> {
    let mut guard = state
        .pending_open_file
        .lock()
        .map_err(|err| err.to_string())?;
    Ok(guard.take())
}

#[tauri::command]
fn open_biofig(path: String) -> Result<BiofigDocument, String> {
    let raw = fs::read_to_string(&path).map_err(|err| err.to_string())?;
    BiofigDocument::from_json(&raw).map_err(|err| err.to_string())
}

#[tauri::command]
fn pick_open_biofig_dialog() -> Option<String> {
    rfd::FileDialog::new()
        .add_filter("SciPlate Figure", &["biofig", "json"])
        .pick_file()
        .map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
fn pick_save_biofig_dialog(default_name: String) -> Option<String> {
    rfd::FileDialog::new()
        .set_file_name(default_name)
        .add_filter("SciPlate Figure", &["biofig"])
        .save_file()
        .map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
fn pick_export_folder_dialog() -> Option<String> {
    rfd::FileDialog::new()
        .pick_folder()
        .map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
fn save_biofig(path: String, document: BiofigDocument) -> Result<String, String> {
    let canonical = document
        .to_canonical_json()
        .map_err(|err| err.to_string())?;
    fs::write(&path, &canonical).map_err(|err| err.to_string())?;
    Ok(path)
}

#[tauri::command]
fn export_figure(
    document: BiofigDocument,
    formats: Vec<String>,
    out_dir: String,
    stem: String,
    dpi: u32,
    strict: bool,
) -> Result<ExportManifest, String> {
    let parsed_formats: Vec<ExportFormat> = formats
        .iter()
        .filter_map(|f| ExportFormat::from_name(f))
        .collect();
    if parsed_formats.is_empty() {
        return Err("no valid export formats specified".to_string());
    }
    let options = ExportOptions {
        dpi,
        strict_preflight: strict,
        artboard_id: None,
        write_attribution: true,
    };
    export_to_directory(
        &document,
        &parsed_formats,
        &PathBuf::from(out_dir),
        &stem,
        &options,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn search_icons(
    state: State<'_, AppState>,
    query: String,
    policy: LicensePolicy,
    limit: usize,
) -> Result<Vec<IconRecord>, String> {
    let registry = state.registry.lock().map_err(|err| err.to_string())?;
    registry
        .search(&query, policy, limit)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn get_icon_pack_status(state: State<'_, AppState>) -> Result<IconPackStatus, String> {
    let count = state
        .registry
        .lock()
        .map_err(|err| err.to_string())?
        .count()
        .map_err(|err| err.to_string())?;
    let source = state
        .pack_source
        .lock()
        .map_err(|err| err.to_string())?
        .clone();
    let db_path = state
        .pack_path
        .lock()
        .map_err(|err| err.to_string())?
        .as_ref()
        .map(|p| p.to_string_lossy().to_string());
    Ok(IconPackStatus {
        installed_count: count,
        source,
        db_path,
        full_pack_installed: count >= 1000,
    })
}

#[tauri::command]
fn install_full_icon_pack(
    app: AppHandle,
    state: State<'_, AppState>,
    download_url: Option<String>,
) -> Result<IconPackStatus, String> {
    let app_dir = app
        .path()
        .app_data_dir()
        .map_err(|err| err.to_string())?;
    let packs_dir = app_dir.join("packs");
    fs::create_dir_all(&packs_dir).map_err(|err| err.to_string())?;
    let target_db = packs_dir.join("sciplate-starter-pack.sqlite");

    let emit_progress = |stage: &str, message: &str, progress_pct: u8| {
        let _ = app.emit(
            "icon-pack-progress",
            IconPackProgress {
                stage: stage.to_string(),
                message: message.to_string(),
                progress_pct,
            },
        );
    };

    emit_progress("locate", "Checking local icon pack cache...", 15);
    let local_candidates = [
        PathBuf::from("../../../packs/sciplate-starter-pack.sqlite"),
        PathBuf::from("packs/sciplate-starter-pack.sqlite"),
    ];
    let mut installed_source = "GitHub Release Full Pack".to_string();
    let mut copied_local = false;

    for candidate in local_candidates {
        if candidate.exists()
            && let Ok(reg) = IconRegistry::open_file(&candidate)
            && reg.count().unwrap_or(0) >= 1000
        {
            emit_progress(
                "copy",
                "Installing local Oklab FTS5 icon pack into app data...",
                60,
            );
            fs::copy(&candidate, &target_db).map_err(|err| err.to_string())?;
            installed_source = "Local Oklab Full Pack".to_string();
            copied_local = true;
            break;
        }
    }

    if !copied_local {
        let url = download_url
            .filter(|u| !u.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_ICON_PACK_RELEASE_URL.to_string());
        let gz_path = packs_dir.join("sciplate-starter-pack.sqlite.gz");
        let tmp_db = packs_dir.join("sciplate-starter-pack.sqlite.tmp");
        emit_progress(
            "download",
            "Downloading compressed 3,000+ Oklab icon pack...",
            40,
        );
        download_url_to_file(&url, &gz_path, 120)?;

        emit_progress("extract", "Decompressing SQLite FTS5 registry...", 75);
        let gz_file = File::open(&gz_path).map_err(|err| err.to_string())?;
        let mut decoder = GzDecoder::new(gz_file);
        let mut out_file = File::create(&tmp_db).map_err(|err| err.to_string())?;
        io::copy(&mut decoder, &mut out_file).map_err(|err| err.to_string())?;
        drop(out_file);
        let _ = fs::remove_file(&gz_path);
        fs::rename(&tmp_db, &target_db).map_err(|err| err.to_string())?;
    }

    emit_progress("index", "Opening FTS5 icon index...", 90);
    let next_reg = IconRegistry::open_file(&target_db).map_err(|err| err.to_string())?;
    let count = next_reg.count().map_err(|err| err.to_string())?;
    *state.registry.lock().map_err(|err| err.to_string())? = next_reg;
    *state.pack_source.lock().map_err(|err| err.to_string())? = installed_source.clone();
    *state.pack_path.lock().map_err(|err| err.to_string())? = Some(target_db.clone());

    emit_progress(
        "ready",
        &format!("Installed {} Oklab-normalized icons", count),
        100,
    );
    Ok(IconPackStatus {
        installed_count: count,
        source: installed_source,
        db_path: Some(target_db.to_string_lossy().to_string()),
        full_pack_installed: count >= 1000,
    })
}

#[tauri::command]
fn fetch_remote_structure(
    app: AppHandle,
    provider: String,
    accession: String,
) -> Result<FetchedStructureResult, String> {
    let id = sanitize_accession(&accession)?;
    let normalized_provider = provider.trim().to_ascii_lowercase();
    let cache_dir = app
        .path()
        .app_data_dir()
        .map_err(|err| err.to_string())?
        .join("mol3d-cache");
    fs::create_dir_all(&cache_dir).map_err(|err| err.to_string())?;

    let (label, urls): (String, Vec<(&str, String)>) = if normalized_provider == "alphafold" {
        (
            format!("AlphaFold {}", id),
            vec![
                (
                    "cif",
                    format!("https://alphafold.ebi.ac.uk/files/AF-{}-F1-model_v6.cif", id),
                ),
                (
                    "cif",
                    format!("https://alphafold.ebi.ac.uk/files/AF-{}-F1-model_v4.cif", id),
                ),
                (
                    "pdb",
                    format!("https://alphafold.ebi.ac.uk/files/AF-{}-F1-model_v6.pdb", id),
                ),
            ],
        )
    } else {
        (
            format!("RCSB PDB {}", id),
            vec![
                ("cif", format!("https://files.rcsb.org/download/{}.cif", id)),
                ("pdb", format!("https://files.rcsb.org/download/{}.pdb", id)),
            ],
        )
    };

    for (fmt, url) in &urls {
        let cached_path = cache_dir.join(format!("{}_{}.{}", normalized_provider, id, fmt));
        if cached_path.exists()
            && let Ok(content) = fs::read_to_string(&cached_path)
            && !content.trim().is_empty()
        {
            return Ok(FetchedStructureResult {
                label,
                format: (*fmt).to_string(),
                content,
                source_url: url.clone(),
                cached: true,
            });
        }
    }

    let mut last_err = String::from("structure fetch failed");
    for (fmt, url) in urls {
        let cached_path = cache_dir.join(format!("{}_{}.{}", normalized_provider, id, fmt));
        match download_url_to_file(&url, &cached_path, 35) {
            Ok(()) => {
                let content = fs::read_to_string(&cached_path).map_err(|err| err.to_string())?;
                if content.contains("_atom_site.") || content.contains("ATOM  ") {
                    return Ok(FetchedStructureResult {
                        label,
                        format: fmt.to_string(),
                        content,
                        source_url: url,
                        cached: false,
                    });
                }
                let _ = fs::remove_file(&cached_path);
                last_err = format!("{} did not return valid atomic coordinates", url);
            }
            Err(err) => {
                last_err = err;
            }
        }
    }
    Err(last_err)
}

#[tauri::command]
fn import_local_svg(
    name: String,
    raw_svg: String,
    palette_slug: String,
) -> Result<EmbeddedAsset, String> {
    let palette = match palette_slug.as_str() {
        "cell" => JournalPalette::Cell,
        "science" => JournalPalette::Science,
        "okabe_ito" => JournalPalette::OkabeIto,
        _ => JournalPalette::Nature,
    };
    let options = NormalizeOptions {
        palette,
        stroke_policy: StrokePolicy::default(),
        source_spdx: None,
        ..NormalizeOptions::default()
    };
    let normalized = normalize_svg(&raw_svg, &options).map_err(|err| err.to_string())?;
    let sha256 = compute_sha256(normalized.svg.as_bytes());
    let id = format!("local_{}", &sha256[..12]);
    Ok(EmbeddedAsset {
        id,
        name,
        source: "Local Import".to_string(),
        author: "Unverified".to_string(),
        spdx: None,
        doi: None,
        url: None,
        sha256,
        origin: AssetOrigin::LocalUnverified,
        modified_by_normalizer: true,
        svg_inline: normalized.svg,
    })
}

#[tauri::command]
fn run_preflight_native(document: BiofigDocument) -> PreflightReport {
    run_preflight(&document)
}

#[tauri::command]
fn restyle_document_native(
    document: BiofigDocument,
    preset: Option<JournalPreset>,
    theme: Option<BrandKitTheme>,
) -> Result<BiofigDocument, String> {
    restyle_document(&document, preset, theme.as_ref()).map_err(|err| err.to_string())
}

#[tauri::command]
fn watch_biofig(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<(), String> {
    let mut guard = state.watch_stop.lock().map_err(|err| err.to_string())?;
    if let Some(prev_stop) = guard.take() {
        prev_stop.store(true, Ordering::SeqCst);
    }

    let stop_flag = Arc::new(AtomicBool::new(false));
    *guard = Some(Arc::clone(&stop_flag));
    let watch_path = PathBuf::from(path);

    thread::spawn(move || {
        let mut last_modified = fs::metadata(&watch_path).and_then(|m| m.modified()).ok();
        while !stop_flag.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(450));
            if let Ok(meta) = fs::metadata(&watch_path)
                && let Ok(modified) = meta.modified()
                && last_modified != Some(modified)
            {
                last_modified = Some(modified);
                if let Ok(content) = fs::read_to_string(&watch_path) {
                    let _ = app.emit("biofig-file-changed", content);
                }
            }
        }
    });
    Ok(())
}

#[tauri::command]
fn stop_watching_biofig(state: State<'_, AppState>) -> Result<(), String> {
    let mut guard = state.watch_stop.lock().map_err(|err| err.to_string())?;
    if let Some(prev_stop) = guard.take() {
        prev_stop.store(true, Ordering::SeqCst);
    }
    Ok(())
}

fn initialize_starter_registry(app_data_dir: Option<PathBuf>) -> (IconRegistry, String, Option<PathBuf>) {
    let mut pack_candidates: Vec<(PathBuf, &str)> = Vec::new();
    if let Some(dir) = app_data_dir {
        pack_candidates.push((
            dir.join("packs").join("sciplate-starter-pack.sqlite"),
            "App Data Full Pack",
        ));
    }
    pack_candidates.push((
        PathBuf::from("../../../packs/sciplate-starter-pack.sqlite"),
        "Workspace Full Pack",
    ));
    pack_candidates.push((
        PathBuf::from("packs/sciplate-starter-pack.sqlite"),
        "Bundled Full Pack",
    ));

    for (pack_path, source_label) in pack_candidates {
        if pack_path.exists()
            && let Ok(reg) = IconRegistry::open_file(&pack_path)
            && reg.count().unwrap_or(0) > 0
        {
            return (reg, source_label.to_string(), Some(pack_path));
        }
    }

    let registry = IconRegistry::open_in_memory().expect("in-memory sqlite registry");
    let candidate_paths = [
        PathBuf::from("../../../fixtures/open-svgs"),
        PathBuf::from("fixtures/open-svgs"),
    ];
    for candidate in candidate_paths {
        if candidate.join("manifest.json").exists() {
            let _ = registry.import_manifest_dir(&candidate);
            break;
        }
    }
    (registry, "Built-In Starter Fixtures".to_string(), None)
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir().ok();
            let (registry, source, path) = initialize_starter_registry(app_data_dir);
            let launch_biofig = std::env::args()
                .skip(1)
                .find(|arg| arg.to_ascii_lowercase().ends_with(".biofig") && Path::new(arg).exists());
            app.manage(AppState {
                registry: Mutex::new(registry),
                pack_source: Mutex::new(source),
                pack_path: Mutex::new(path),
                pending_open_file: Mutex::new(launch_biofig),
                watch_stop: Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            consume_pending_open_file,
            open_biofig,
            save_biofig,
            pick_open_biofig_dialog,
            pick_save_biofig_dialog,
            pick_export_folder_dialog,
            export_figure,
            search_icons,
            get_icon_pack_status,
            install_full_icon_pack,
            fetch_remote_structure,
            import_local_svg,
            run_preflight_native,
            restyle_document_native,
            watch_biofig,
            stop_watching_biofig,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SciPlate");
}
