#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs;
use std::path::PathBuf;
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
use tauri::{AppHandle, Emitter, State};

struct AppState {
    registry: Mutex<IconRegistry>,
    watch_stop: Mutex<Option<Arc<AtomicBool>>>,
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

fn initialize_starter_registry() -> IconRegistry {
    let pack_candidates = [
        PathBuf::from("../../../packs/sciplate-starter-pack.sqlite"),
        PathBuf::from("packs/sciplate-starter-pack.sqlite"),
    ];
    for pack_path in pack_candidates {
        if pack_path.exists()
            && let Ok(reg) = IconRegistry::open_file(&pack_path)
            && reg.count().unwrap_or(0) > 0
        {
            return reg;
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
    registry
}

fn main() {
    let state = AppState {
        registry: Mutex::new(initialize_starter_registry()),
        watch_stop: Mutex::new(None),
    };
    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            open_biofig,
            save_biofig,
            pick_open_biofig_dialog,
            pick_save_biofig_dialog,
            pick_export_folder_dialog,
            export_figure,
            search_icons,
            import_local_svg,
            run_preflight_native,
            restyle_document_native,
            watch_biofig,
            stop_watching_biofig,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SciPlate");
}
