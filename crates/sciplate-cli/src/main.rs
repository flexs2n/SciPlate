mod mcp;

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use biofig_core::{
    BiofigDocument, BrandKitTheme, JournalPreset, LicensePolicy, PosterOrientation,
    PosterSizePreset, SlideAspectRatio, build_conference_poster_document,
    build_slide_deck_document, default_v1_showcase_document, reflow_poster_artboard,
    run_preflight,
};
use biofig_io::{
    ExportFormat, ExportOptions, IconRegistry, PackBuildConfig, build_open_icon_pack,
    export_to_directory, restyle_document,
};
use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "sciplate", version, about = "Local-first scientific visual communication CLI")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    Init {
        #[arg(short, long, default_value = "figure1.biofig")]
        output: PathBuf,
        #[arg(long, default_value = "nature_double_col")]
        preset: String,
        #[arg(long, default_value = "illustration")]
        mode: String,
    },
    ReflowPoster {
        input: PathBuf,
        #[arg(long, default_value = "portrait")]
        orientation: String,
        #[arg(short, long)]
        output: PathBuf,
    },
    Export {
        input: PathBuf,
        #[arg(long, default_value = "svg,pdf")]
        format: String,
        #[arg(long, default_value_t = 600)]
        dpi: u32,
        #[arg(long, default_value = "./build")]
        out: PathBuf,
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        artboard: Option<String>,
    },
    Lint {
        input: PathBuf,
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        json: bool,
    },
    Restyle {
        input: PathBuf,
        #[arg(long)]
        preset: Option<String>,
        #[arg(long)]
        theme: Option<PathBuf>,
        #[arg(short, long)]
        output: PathBuf,
    },
    Icons {
        #[command(subcommand)]
        action: IconCommands,
    },
    Mcp {
        #[arg(long)]
        icons_db: Option<PathBuf>,
        #[arg(long)]
        fixtures: Option<PathBuf>,
    },
}

#[derive(Debug, clap::Args)]
struct BuildPackArgs {
    #[arg(long)]
    bioicons_dir: Option<PathBuf>,
    #[arg(long)]
    healthicons_dir: Option<PathBuf>,
    #[arg(long)]
    nih_bioart_dir: Option<PathBuf>,
    #[arg(long)]
    scidraw_dir: Option<PathBuf>,
    #[arg(long)]
    manifest_dir: Vec<PathBuf>,
    #[arg(long, default_value = "packs/sciplate-starter-pack.sqlite")]
    db: PathBuf,
    #[arg(long)]
    web_index: Option<PathBuf>,
    #[arg(long)]
    report: Option<PathBuf>,
    #[arg(long, default_value = "CC_BY_SAFE")]
    policy: String,
    #[arg(long, default_value_t = 240)]
    web_limit: usize,
    #[arg(long)]
    max_icons: Option<usize>,
}

#[derive(Debug, Subcommand)]
enum IconCommands {
    Index {
        #[arg(long)]
        fixtures: PathBuf,
        #[arg(long, default_value = "sciplate-icons.sqlite")]
        db: PathBuf,
    },
    BuildPack(Box<BuildPackArgs>),
    Search {
        query: String,
        #[arg(long, default_value = "sciplate-icons.sqlite")]
        db: PathBuf,
        #[arg(long, default_value = "CC_BY_SAFE")]
        policy: String,
        #[arg(long, default_value_t = 10)]
        limit: usize,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("error: {}", message);
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode, String> {
    match cli.command {
        Commands::Init {
            output,
            preset,
            mode,
        } => {
            let mut doc = match mode.trim().to_ascii_lowercase().as_str() {
                "poster" => build_conference_poster_document(
                    PosterSizePreset::A0,
                    PosterOrientation::Landscape,
                ),
                "slides" => build_slide_deck_document(SlideAspectRatio::Widescreen16x9),
                _ => default_v1_showcase_document(),
            };
            if mode == "illustration"
                && let Some(parsed) = JournalPreset::from_slug(&preset)
            {
                doc = restyle_document(&doc, Some(parsed), None).map_err(|e| e.to_string())?;
            }
            let json = doc.to_canonical_json().map_err(|e| e.to_string())?;
            if let Some(parent) = output.parent()
                && !parent.as_os_str().is_empty()
            {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::write(&output, json).map_err(|e| e.to_string())?;
            println!("Created {} ({})", output.display(), mode);
            Ok(ExitCode::SUCCESS)
        }
        Commands::ReflowPoster {
            input,
            orientation,
            output,
        } => {
            let mut doc = load_document(&input)?;
            let target = if orientation.eq_ignore_ascii_case("landscape") {
                PosterOrientation::Landscape
            } else {
                PosterOrientation::Portrait
            };
            let board_id = doc
                .artboards
                .first()
                .map(|b| b.id.clone())
                .ok_or_else(|| "document has no artboards".to_string())?;
            if !reflow_poster_artboard(&mut doc, &board_id, target) {
                return Err("document artboard does not have a poster grid layout".to_string());
            }
            let json = doc.to_canonical_json().map_err(|e| e.to_string())?;
            fs::write(&output, json).map_err(|e| e.to_string())?;
            println!("Reflowed poster ({:?}) -> {}", target, output.display());
            Ok(ExitCode::SUCCESS)
        }
        Commands::Export {
            input,
            format,
            dpi,
            out,
            strict,
            artboard,
        } => {
            let doc = load_document(&input)?;
            let formats: Vec<ExportFormat> = format
                .split(',')
                .filter_map(ExportFormat::from_name)
                .collect();
            if formats.is_empty() {
                return Err(format!("no valid formats in '{}'", format));
            }
            let stem = input
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("figure");
            let options = ExportOptions {
                dpi,
                strict_preflight: strict,
                artboard_id: artboard,
                write_attribution: true,
            };
            let manifest = export_to_directory(&doc, &formats, &out, stem, &options)
                .map_err(|e| e.to_string())?;
            for path in &manifest.files {
                println!("Wrote {}", path.display());
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Lint {
            input,
            strict,
            json,
        } => {
            let doc = load_document(&input)?;
            let report = run_preflight(&doc);
            if json {
                let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
                println!("{}", text);
            } else {
                println!(
                    "Preflight: errors={} warnings={} passed={}",
                    report.error_count, report.warning_count, report.passed
                );
                for diag in &report.diagnostics {
                    println!("  [{:?}/{:?}] {}", diag.severity, diag.category, diag.message);
                }
                println!("{}", report.attribution.plain_text);
            }
            let ok = if strict {
                report.strict_passed
            } else {
                report.passed
            };
            if ok {
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(ExitCode::from(2))
            }
        }
        Commands::Restyle {
            input,
            preset,
            theme,
            output,
        } => {
            let doc = load_document(&input)?;
            let parsed_preset = match preset {
                Some(slug) => Some(
                    JournalPreset::from_slug(&slug)
                        .ok_or_else(|| format!("unknown journal preset '{}'", slug))?,
                ),
                None => None,
            };
            let loaded_theme: Option<BrandKitTheme> = match theme {
                Some(path) => {
                    let raw = fs::read_to_string(&path).map_err(|e| e.to_string())?;
                    Some(serde_json::from_str(&raw).map_err(|e| e.to_string())?)
                }
                None => None,
            };
            let updated = restyle_document(&doc, parsed_preset, loaded_theme.as_ref())
                .map_err(|e| e.to_string())?;
            let canonical = updated.to_canonical_json().map_err(|e| e.to_string())?;
            fs::write(&output, canonical).map_err(|e| e.to_string())?;
            println!("Restyled -> {}", output.display());
            Ok(ExitCode::SUCCESS)
        }
        Commands::Icons { action } => match action {
            IconCommands::Index { fixtures, db } => {
                let registry = IconRegistry::open_file(&db).map_err(|e| e.to_string())?;
                let count = registry
                    .import_manifest_dir(&fixtures)
                    .map_err(|e| e.to_string())?;
                println!("Indexed {} icons into {}", count, db.display());
                Ok(ExitCode::SUCCESS)
            }
            IconCommands::BuildPack(args) => {
                let mut config = PackBuildConfig::with_defaults();
                config.bioicons_dir = args.bioicons_dir;
                config.healthicons_dir = args.healthicons_dir;
                config.nih_bioart_dir = args.nih_bioart_dir;
                config.scidraw_dir = args.scidraw_dir;
                config.manifest_dirs = args.manifest_dir;
                config.policy = Some(parse_policy(&args.policy));
                config.web_index_limit = args.web_limit;
                config.max_icons = args.max_icons;

                let summary = build_open_icon_pack(
                    &config,
                    &args.db,
                    args.web_index.as_deref(),
                    args.report.as_deref(),
                )
                .map_err(|e| e.to_string())?;

                println!(
                    "Built open icon pack: discovered={}, indexed={}, skipped_license={}, skipped_dup={}, skipped_raster={}, skipped_parse={}",
                    summary.total_discovered,
                    summary.indexed_count,
                    summary.skipped_license,
                    summary.skipped_duplicate,
                    summary.skipped_raster_only,
                    summary.skipped_parse_error
                );
                Ok(ExitCode::SUCCESS)
            }
            IconCommands::Search {
                query,
                db,
                policy,
                limit,
            } => {
                let registry = IconRegistry::open_file(&db).map_err(|e| e.to_string())?;
                let parsed_policy = parse_policy(&policy);
                let hits = registry
                    .search(&query, parsed_policy, limit)
                    .map_err(|e| e.to_string())?;
                for hit in hits {
                    println!("{} | {} | {} | {}", hit.id, hit.name, hit.author, hit.spdx);
                }
                Ok(ExitCode::SUCCESS)
            }
        },
        Commands::Mcp { icons_db, fixtures } => {
            let server = mcp::McpServer::new(icons_db.as_deref(), fixtures.as_deref())?;
            server.run_stdio()?;
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn load_document(path: &PathBuf) -> Result<BiofigDocument, String> {
    let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
    BiofigDocument::from_json(&raw).map_err(|e| e.to_string())
}

fn parse_policy(raw: &str) -> LicensePolicy {
    match raw.trim().to_ascii_uppercase().as_str() {
        "CC0_ONLY" => LicensePolicy::Cc0Only,
        "UNRESTRICTED" => LicensePolicy::Unrestricted,
        _ => LicensePolicy::CcBySafe,
    }
}
