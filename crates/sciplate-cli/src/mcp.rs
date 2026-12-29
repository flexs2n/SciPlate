use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use biofig_core::{
    AnchorPort, ArrowheadKind, AssetOrigin, BezierPath, BilayerStyle, BiofigDocument,
    BrandKitTheme, BrushKind, ConnectorEndpoint, ConnectorNode, ConnectorStyle, CubicSegment,
    EmbeddedAsset, IconNode, JournalPreset, LicensePolicy, MembraneNode, ParametricBrushNode,
    ParametricBrushStyle, PlotNode, PointMm, PosterOrientation, PosterSizePreset, PtmBadge,
    RoutingMode, SceneNode, SlideAspectRatio, build_conference_poster_document,
    build_pathway_template, build_slide_deck_document, builtin_brand_kits, list_pathway_templates,
    run_preflight,
};
use biofig_io::{
    ExportFormat, ExportOptions, IconRegistry, bake_mol3d_from_content, bake_mol3d_from_file,
    encode_base64, export_png_bytes, export_to_directory, restyle_document,
};
use biofig_mol3d::{Mol3dRenderConfig, MolRepresentation, sample_caffeine_sdf, sample_gpcr_helix_bundle_pdb};
use biofig_normalize::{JournalPalette, NormalizeOptions, StrokePolicy, normalize_svg};
use biofig_stats::{
    DatasetKind, PlotKind, PlotStyle, parse_csv, parse_prism_zip_bytes, parse_pzfx,
    parse_xlsx_bytes, sample_anova_groups_dataset, sample_dose_response_dataset,
    sample_michaelis_menten_dataset,
};
use serde_json::{Value, json};

pub struct McpServer {
    registry: IconRegistry,
}

impl McpServer {
    pub fn new(db_path: Option<&Path>, fixtures_dir: Option<&Path>) -> Result<Self, String> {
        let default_pack = PathBuf::from("packs/sciplate-starter-pack.sqlite");
        let registry = match db_path {
            Some(path) => IconRegistry::open_file(path).map_err(|e| e.to_string())?,
            None if fixtures_dir.is_none() && default_pack.exists() => {
                IconRegistry::open_file(&default_pack).map_err(|e| e.to_string())?
            }
            None => IconRegistry::open_in_memory().map_err(|e| e.to_string())?,
        };
        if let Some(dir) = fixtures_dir {
            if dir.join("manifest.json").exists() {
                let _ = registry.import_manifest_dir(dir);
            }
        } else if registry.count().unwrap_or(0) == 0 {
            let default_fixtures = PathBuf::from("fixtures/open-svgs");
            if default_fixtures.join("manifest.json").exists() {
                let _ = registry.import_manifest_dir(&default_fixtures);
            }
        }
        Ok(Self { registry })
    }

    pub fn run_stdio(&self) -> Result<(), String> {
        let stdin = io::stdin();
        let mut stdout = io::stdout().lock();

        for line_result in stdin.lock().lines() {
            let line = line_result.map_err(|e| e.to_string())?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(response) = self.handle_json_line(trimmed) {
                let serialized = serde_json::to_string(&response).map_err(|e| e.to_string())?;
                writeln!(stdout, "{}", serialized).map_err(|e| e.to_string())?;
                stdout.flush().map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    pub fn handle_json_line(&self, raw: &str) -> Option<Value> {
        let request: Value = match serde_json::from_str(raw) {
            Ok(v) => v,
            Err(err) => {
                return Some(error_response(Value::Null, -32700, format!("parse error: {}", err)));
            }
        };

        let id = request.get("id").cloned();
        let method = request.get("method").and_then(Value::as_str).unwrap_or("");
        let params = request.get("params").cloned().unwrap_or_else(|| json!({}));

        if method == "notifications/initialized" || id.is_none() {
            return None;
        }
        let req_id = id.unwrap();

        let result = match method {
            "initialize" => Ok(json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {
                    "tools": {}
                },
                "serverInfo": {
                    "name": "sciplate-mcp",
                    "version": env!("CARGO_PKG_VERSION")
                }
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tool_definitions() })),
            "tools/call" => self.dispatch_tool(&params),
            _ => return Some(error_response(req_id, -32601, format!("unknown method '{}'", method))),
        };

        match result {
            Ok(payload) => Some(json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": payload
            })),
            Err(message) => Some(error_response(req_id, -32602, message)),
        }
    }

    fn dispatch_tool(&self, params: &Value) -> Result<Value, String> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing tool name".to_string())?;
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));

        match name {
            "search_icons" => self.tool_search_icons(&args),
            "list_templates" => self.tool_list_templates(),
            "create_figure" => self.tool_create_figure(&args),
            "add_parametric_brush" => self.tool_add_parametric_brush(&args),
            "place_icon" => self.tool_place_icon(&args),
            "connect_nodes" => self.tool_connect_nodes(&args),
            "add_pdb_structure" => self.tool_add_pdb_structure(&args),
            "import_graph_data" => self.tool_import_graph_data(&args),
            "apply_brand_kit" => self.tool_apply_brand_kit(&args),
            "export_and_lint" => self.tool_export_and_lint(&args),
            _ => Err(format!("unknown MCP tool '{}'", name)),
        }
    }

    fn tool_search_icons(&self, args: &Value) -> Result<Value, String> {
        let query = str_arg(args, "query").unwrap_or("");
        let policy = parse_policy(str_arg(args, "policy").unwrap_or("CC_BY_SAFE"));
        let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(10) as usize;
        let hits = self
            .registry
            .search(query, policy, limit)
            .map_err(|e| e.to_string())?;
        let summary: Vec<Value> = hits
            .iter()
            .map(|h| {
                json!({
                    "id": h.id,
                    "name": h.name,
                    "category": h.category,
                    "author": h.author,
                    "spdx": h.spdx
                })
            })
            .collect();
        Ok(text_result(serde_json::to_string_pretty(&summary).unwrap()))
    }

    fn tool_list_templates(&self) -> Result<Value, String> {
        let templates = list_pathway_templates();
        let kits = builtin_brand_kits();
        let payload = json!({
            "templates": templates,
            "brand_kits": kits
        });
        Ok(text_result(serde_json::to_string_pretty(&payload).unwrap()))
    }

    fn tool_create_figure(&self, args: &Value) -> Result<Value, String> {
        let path = required_path(args, "path")?;
        let mode = str_arg(args, "mode").unwrap_or("illustration");
        let doc = if mode == "poster" {
            build_conference_poster_document(PosterSizePreset::A0, PosterOrientation::Landscape)
        } else if mode == "slides" {
            build_slide_deck_document(SlideAspectRatio::Widescreen16x9)
        } else if let Some(template_id) = str_arg(args, "template") {
            build_pathway_template(template_id)
                .ok_or_else(|| format!("unknown template '{}'", template_id))?
        } else {
            let title = str_arg(args, "title").unwrap_or("Untitled Figure");
            let preset = str_arg(args, "preset")
                .and_then(JournalPreset::from_slug)
                .unwrap_or(JournalPreset::NatureDoubleCol);
            BiofigDocument::new(title, preset)
        };
        save_doc_atomic(&path, &doc)?;
        Ok(text_result(format!(
            "Created {} ({} artboard(s), {} nodes)",
            path.display(),
            doc.artboards.len(),
            doc.nodes.len()
        )))
    }

    fn tool_add_parametric_brush(&self, args: &Value) -> Result<Value, String> {
        let path = required_path(args, "path")?;
        let mut doc = load_doc(&path)?;
        let id = str_arg(args, "id").unwrap_or("brush_mcp").to_string();
        let kind_str = str_arg(args, "kind").unwrap_or("bilayer");
        let x0 = num_arg(args, "x0", 20.0);
        let y0 = num_arg(args, "y0", 50.0);
        let x1 = num_arg(args, "x1", 150.0);
        let y1 = num_arg(args, "y1", 50.0);
        let curve = BezierPath {
            segments: vec![CubicSegment::new(
                PointMm::new(x0, y0),
                PointMm::new(x0 + (x1 - x0) * 0.33, y0 - 8.0),
                PointMm::new(x0 + (x1 - x0) * 0.66, y1 + 8.0),
                PointMm::new(x1, y1),
            )],
            closed: false,
        };

        let node = match kind_str {
            "bilayer" => SceneNode::Membrane(MembraneNode {
                id: id.clone(),
                path: curve,
                style: BilayerStyle::default(),
            }),
            "dna" | "dna_double_helix" => SceneNode::ParametricBrush(ParametricBrushNode {
                id: id.clone(),
                name: "DNA Double Helix".to_string(),
                kind: BrushKind::DnaDoubleHelix,
                path: curve,
                style: ParametricBrushStyle::for_kind(BrushKind::DnaDoubleHelix),
            }),
            "rna" | "rna_polypeptide" => SceneNode::ParametricBrush(ParametricBrushNode {
                id: id.clone(),
                name: "RNA Strand".to_string(),
                kind: BrushKind::RnaPolypeptide,
                path: curve,
                style: ParametricBrushStyle::for_kind(BrushKind::RnaPolypeptide),
            }),
            "vessel" | "blood_vessel" => SceneNode::ParametricBrush(ParametricBrushNode {
                id: id.clone(),
                name: "Blood Vessel".to_string(),
                kind: BrushKind::BloodVessel,
                path: curve,
                style: ParametricBrushStyle::for_kind(BrushKind::BloodVessel),
            }),
            _ => SceneNode::ParametricBrush(ParametricBrushNode {
                id: id.clone(),
                name: "Cell Layer".to_string(),
                kind: BrushKind::CellLayer,
                path: curve,
                style: ParametricBrushStyle::for_kind(BrushKind::CellLayer),
            }),
        };

        doc.add_node("board_1", node);
        save_doc_atomic(&path, &doc)?;
        Ok(text_result(format!("Added {} brush '{}'", kind_str, id)))
    }

    fn tool_place_icon(&self, args: &Value) -> Result<Value, String> {
        let path = required_path(args, "path")?;
        let icon_id = str_arg(args, "icon_id").ok_or_else(|| "missing icon_id".to_string())?;
        let mut doc = load_doc(&path)?;
        let record = self
            .registry
            .get_by_id(icon_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("icon '{}' not found in registry", icon_id))?;

        let palette = parse_palette(&doc.meta.palette_slug);
        let normalized = normalize_svg(
            &record.svg_inline,
            &NormalizeOptions {
                palette,
                stroke_policy: StrokePolicy::default(),
                source_spdx: Some(record.spdx.clone()),
                ..NormalizeOptions::default()
            },
        )
        .map_err(|e| e.to_string())?;

        doc.register_asset(EmbeddedAsset {
            id: record.id.clone(),
            name: record.name.clone(),
            source: record.source,
            author: record.author,
            spdx: Some(record.spdx),
            doi: None,
            url: record.url,
            sha256: record.sha256,
            origin: AssetOrigin::Registry,
            modified_by_normalizer: true,
            svg_inline: normalized.svg,
        });

        let node_id = str_arg(args, "node_id")
            .map(str::to_string)
            .unwrap_or_else(|| format!("icon_{}", doc.nodes.len() + 1));
        let x = num_arg(args, "x_mm", 90.0);
        let y = num_arg(args, "y_mm", 60.0);
        let size = num_arg(args, "size_mm", 24.0);

        doc.add_node(
            "board_1",
            SceneNode::Icon(IconNode::new(
                node_id.clone(),
                record.name,
                record.id,
                PointMm::new(x, y),
                size,
                size,
            )),
        );
        save_doc_atomic(&path, &doc)?;
        Ok(text_result(format!("Placed icon '{}' as node '{}'", icon_id, node_id)))
    }

    fn tool_connect_nodes(&self, args: &Value) -> Result<Value, String> {
        let path = required_path(args, "path")?;
        let source_id = str_arg(args, "source_id").ok_or_else(|| "missing source_id".to_string())?;
        let target_id = str_arg(args, "target_id").ok_or_else(|| "missing target_id".to_string())?;
        let mut doc = load_doc(&path)?;

        let routing = match str_arg(args, "routing").unwrap_or("cubic_bezier") {
            "straight" => RoutingMode::Straight,
            "orthogonal" => RoutingMode::Orthogonal,
            _ => RoutingMode::CubicBezier,
        };
        let end_arrow = match str_arg(args, "arrow").unwrap_or("activation") {
            "inhibition" => ArrowheadKind::InhibitionTBar,
            "open" => ArrowheadKind::OpenArrow,
            "dot" => ArrowheadKind::CircleDot,
            "none" => ArrowheadKind::None,
            _ => ArrowheadKind::ActivationArrow,
        };
        let badge = str_arg(args, "badge").map(|b| match b.to_ascii_lowercase().as_str() {
            "p" | "phosphorylation" => PtmBadge::Phosphorylation,
            "ub" | "ubiquitination" => PtmBadge::Ubiquitination,
            "ac" | "acetylation" => PtmBadge::Acetylation,
            "me" | "methylation" => PtmBadge::Methylation,
            other => PtmBadge::Custom {
                text: other.to_string(),
            },
        });
        let conn_id = str_arg(args, "id")
            .map(str::to_string)
            .unwrap_or_else(|| format!("conn_{}", doc.nodes.len() + 1));

        doc.add_node(
            "board_1",
            SceneNode::Connector(ConnectorNode {
                id: conn_id.clone(),
                source: ConnectorEndpoint::Node {
                    node_id: source_id.to_string(),
                    port: AnchorPort::Auto,
                },
                target: ConnectorEndpoint::Node {
                    node_id: target_id.to_string(),
                    port: AnchorPort::Auto,
                },
                routing,
                style: ConnectorStyle {
                    dashed: args.get("dashed").and_then(Value::as_bool).unwrap_or(false),
                    end_arrow,
                    badge,
                    label: str_arg(args, "label").map(str::to_string),
                    ..ConnectorStyle::default()
                },
            }),
        );
        save_doc_atomic(&path, &doc)?;
        Ok(text_result(format!(
            "Connected '{}' -> '{}' as '{}'",
            source_id, target_id, conn_id
        )))
    }

    fn tool_add_pdb_structure(&self, args: &Value) -> Result<Value, String> {
        let path = required_path(args, "path")?;
        let mut doc = load_doc(&path)?;
        let node_id = str_arg(args, "id")
            .map(str::to_string)
            .unwrap_or_else(|| format!("mol3d_{}", doc.nodes.len() + 1));
        let label = str_arg(args, "label").unwrap_or("3D Structure").to_string();
        let x = num_arg(args, "x_mm", 140.0);
        let y = num_arg(args, "y_mm", 35.0);
        let size = num_arg(args, "size_mm", 30.0);

        let representation = match str_arg(args, "representation").unwrap_or("cartoon") {
            "surface" => MolRepresentation::Surface,
            "ball_and_stick" => MolRepresentation::BallAndStick,
            _ => MolRepresentation::Cartoon,
        };
        let config = Mol3dRenderConfig {
            representation,
            show_ligands: args.get("show_ligands").and_then(Value::as_bool).unwrap_or(true),
            ..Mol3dRenderConfig::default()
        };

        let mol_node = if let Some(file_str) = str_arg(args, "structure_file") {
            bake_mol3d_from_file(
                node_id.clone(),
                label,
                Path::new(file_str),
                PointMm::new(x, y),
                size,
                &config,
            )
            .map_err(|e| e.to_string())?
        } else {
            let sample = str_arg(args, "sample").unwrap_or("gpcr_bundle");
            let (fmt, raw) = if sample == "caffeine" {
                ("sdf", sample_caffeine_sdf())
            } else {
                ("pdb", sample_gpcr_helix_bundle_pdb())
            };
            bake_mol3d_from_content(
                node_id.clone(),
                label,
                fmt,
                raw,
                PointMm::new(x, y),
                size,
                &config,
            )
            .map_err(|e| e.to_string())?
        };

        doc.add_node("board_1", SceneNode::Mol3d(mol_node));
        save_doc_atomic(&path, &doc)?;
        Ok(text_result(format!(
            "Baked 3D molecular node '{}' ({:?})",
            node_id, representation
        )))
    }

    fn tool_import_graph_data(&self, args: &Value) -> Result<Value, String> {
        let path = required_path(args, "path")?;
        let mut doc = load_doc(&path)?;
        let dataset_id = str_arg(args, "dataset_id")
            .map(str::to_string)
            .unwrap_or_else(|| format!("dataset_{}", doc.datasets.len() + 1));
        let plot_id = str_arg(args, "plot_id")
            .map(str::to_string)
            .unwrap_or_else(|| format!("plot_{}", doc.nodes.len() + 1));
        let title_override = str_arg(args, "title");

        let mut dataset = if let Some(file_str) = str_arg(args, "source_file") {
            let file_path = Path::new(file_str);
            let ext = file_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let title = title_override
                .map(str::to_string)
                .unwrap_or_else(|| {
                    file_path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Imported Dataset")
                        .to_string()
                });
            match ext.as_str() {
                "xlsx" => {
                    let bytes = fs::read(file_path).map_err(|e| e.to_string())?;
                    parse_xlsx_bytes(&dataset_id, &title, &bytes).map_err(|e| e.to_string())?
                }
                "pzfx" => {
                    let raw = fs::read_to_string(file_path).map_err(|e| e.to_string())?;
                    parse_pzfx(&dataset_id, &raw).map_err(|e| e.to_string())?
                }
                "prism" => {
                    let bytes = fs::read(file_path).map_err(|e| e.to_string())?;
                    parse_prism_zip_bytes(&dataset_id, &bytes).map_err(|e| e.to_string())?
                }
                _ => {
                    let raw = fs::read_to_string(file_path).map_err(|e| e.to_string())?;
                    parse_csv(&dataset_id, &title, &raw).map_err(|e| e.to_string())?
                }
            }
        } else if let Some(csv_text) = str_arg(args, "csv_content") {
            let title = title_override.unwrap_or("Imported CSV Data");
            parse_csv(&dataset_id, title, csv_text).map_err(|e| e.to_string())?
        } else {
            let mut sample_ds = match str_arg(args, "sample").unwrap_or("anova") {
                "dose_response" => sample_dose_response_dataset(),
                "michaelis_menten" => sample_michaelis_menten_dataset(),
                _ => sample_anova_groups_dataset(),
            };
            sample_ds.id = dataset_id.clone();
            sample_ds
        };

        if let Some(title) = title_override {
            dataset.title = title.to_string();
        }

        let plot_kind = match str_arg(args, "plot_kind") {
            Some("box_whisker") => PlotKind::BoxWhisker,
            Some("dose_response_4pl") => PlotKind::DoseResponse4pl,
            Some("michaelis_menten") => PlotKind::MichaelisMenten,
            Some("linear_fit") => PlotKind::LinearFit,
            Some("bar_with_points") => PlotKind::BarWithPoints,
            _ => match dataset.kind {
                DatasetKind::XyReplicates => {
                    if str_arg(args, "sample") == Some("michaelis_menten") {
                        PlotKind::MichaelisMenten
                    } else {
                        PlotKind::DoseResponse4pl
                    }
                }
                DatasetKind::ColumnGroups => PlotKind::BarWithPoints,
            },
        };

        let style = PlotStyle {
            width_mm: num_arg(args, "width_mm", 78.0),
            height_mm: num_arg(args, "height_mm", 56.0),
            ..PlotStyle::default()
        };
        let x = num_arg(args, "x_mm", 92.0);
        let y = num_arg(args, "y_mm", 56.0);
        let plot_node = PlotNode::from_dataset(
            plot_id.clone(),
            &dataset,
            plot_kind,
            PointMm::new(x, y),
            style,
        );
        let summary_line = plot_node.summary_line.clone();

        doc.upsert_dataset(dataset);
        if let Some(slot) = doc.find_node_mut(&plot_id) {
            *slot = SceneNode::Plot(plot_node);
        } else {
            let board_id = doc
                .artboards
                .first()
                .map(|b| b.id.clone())
                .unwrap_or_else(|| "board_1".to_string());
            doc.add_node(&board_id, SceneNode::Plot(plot_node));
        }
        save_doc_atomic(&path, &doc)?;

        let payload = json!({
            "dataset_id": dataset_id,
            "plot_id": plot_id,
            "plot_kind": plot_kind,
            "summary": summary_line,
        });
        Ok(text_result(serde_json::to_string_pretty(&payload).unwrap()))
    }

    fn tool_apply_brand_kit(&self, args: &Value) -> Result<Value, String> {
        let path = required_path(args, "path")?;
        let doc = load_doc(&path)?;
        let preset = str_arg(args, "preset").and_then(JournalPreset::from_slug);
        let theme: Option<BrandKitTheme> = if let Some(theme_path) = str_arg(args, "theme_path") {
            let raw = fs::read_to_string(theme_path).map_err(|e| e.to_string())?;
            Some(serde_json::from_str(&raw).map_err(|e| e.to_string())?)
        } else if let Some(kit_name) = str_arg(args, "kit_name") {
            builtin_brand_kits()
                .into_iter()
                .find(|k| k.name.eq_ignore_ascii_case(kit_name) || k.palette_slug == kit_name)
        } else {
            None
        };

        let updated = restyle_document(&doc, preset, theme.as_ref()).map_err(|e| e.to_string())?;
        save_doc_atomic(&path, &updated)?;
        Ok(text_result(format!(
            "Applied brand kit / preset to {}",
            path.display()
        )))
    }

    fn tool_export_and_lint(&self, args: &Value) -> Result<Value, String> {
        let path = required_path(args, "path")?;
        let doc = load_doc(&path)?;
        let report = run_preflight(&doc);
        let dpi = args.get("dpi").and_then(Value::as_u64).unwrap_or(150) as u32;

        let mut exported_paths = Vec::new();
        if let Some(out_dir) = str_arg(args, "out_dir") {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("figure");
            let manifest = export_to_directory(
                &doc,
                &[ExportFormat::Svg, ExportFormat::Pdf, ExportFormat::Png],
                Path::new(out_dir),
                stem,
                &ExportOptions {
                    dpi,
                    strict_preflight: false,
                    artboard_id: None,
                    write_attribution: true,
                },
            )
            .map_err(|e| e.to_string())?;
            exported_paths = manifest.files;
        }

        let png_bytes = export_png_bytes(&doc, None, dpi).map_err(|e| e.to_string())?;
        let png_b64 = encode_base64(&png_bytes);
        let summary = json!({
            "passed": report.passed,
            "strict_passed": report.strict_passed,
            "error_count": report.error_count,
            "warning_count": report.warning_count,
            "diagnostics": report.diagnostics,
            "attribution": report.attribution.plain_text,
            "exported_files": exported_paths,
        });

        Ok(json!({
            "content": [
                {
                    "type": "text",
                    "text": serde_json::to_string_pretty(&summary).unwrap()
                },
                {
                    "type": "image",
                    "data": png_b64,
                    "mimeType": "image/png"
                }
            ]
        }))
    }
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "search_icons",
            "description": "Search the local SQLite FTS5 open biological icon registry filtered by SPDX license policy.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "policy": { "type": "string", "enum": ["CC0_ONLY", "CC_BY_SAFE", "UNRESTRICTED"] },
                    "limit": { "type": "integer" }
                }
            }
        },
        {
            "name": "list_templates",
            "description": "List curated open pathway templates and built-in Brand Kit themes.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "create_figure",
            "description": "Create a canonical .biofig figure file on disk from a journal preset or pathway template.",
            "inputSchema": {
                "type": "object",
                "required": ["path"],
                "properties": {
                    "path": { "type": "string" },
                    "title": { "type": "string" },
                    "preset": { "type": "string" },
                    "template": { "type": "string" }
                }
            }
        },
        {
            "name": "add_parametric_brush",
            "description": "Add a parametric biological brush (bilayer, dna, rna, vessel, cells) to a .biofig figure.",
            "inputSchema": {
                "type": "object",
                "required": ["path", "kind"],
                "properties": {
                    "path": { "type": "string" },
                    "id": { "type": "string" },
                    "kind": { "type": "string", "enum": ["bilayer", "dna", "rna", "vessel", "cells"] },
                    "x0": { "type": "number" },
                    "y0": { "type": "number" },
                    "x1": { "type": "number" },
                    "y1": { "type": "number" }
                }
            }
        },
        {
            "name": "place_icon",
            "description": "Normalize an icon from the local FTS5 registry into the document palette and place it in the figure.",
            "inputSchema": {
                "type": "object",
                "required": ["path", "icon_id"],
                "properties": {
                    "path": { "type": "string" },
                    "icon_id": { "type": "string" },
                    "node_id": { "type": "string" },
                    "x_mm": { "type": "number" },
                    "y_mm": { "type": "number" },
                    "size_mm": { "type": "number" }
                }
            }
        },
        {
            "name": "connect_nodes",
            "description": "Connect two nodes with a smart object-to-object biological connector and optional PTM badge.",
            "inputSchema": {
                "type": "object",
                "required": ["path", "source_id", "target_id"],
                "properties": {
                    "path": { "type": "string" },
                    "id": { "type": "string" },
                    "source_id": { "type": "string" },
                    "target_id": { "type": "string" },
                    "routing": { "type": "string", "enum": ["straight", "orthogonal", "cubic_bezier"] },
                    "arrow": { "type": "string", "enum": ["activation", "inhibition", "open", "dot", "none"] },
                    "dashed": { "type": "boolean" },
                    "badge": { "type": "string" },
                    "label": { "type": "string" }
                }
            }
        },
        {
            "name": "add_pdb_structure",
            "description": "Parse a local .pdb/.cif/.sdf file or built-in sample structure and bake a cel-shaded 3D node onto the figure.",
            "inputSchema": {
                "type": "object",
                "required": ["path"],
                "properties": {
                    "path": { "type": "string" },
                    "id": { "type": "string" },
                    "label": { "type": "string" },
                    "structure_file": { "type": "string" },
                    "sample": { "type": "string", "enum": ["gpcr_bundle", "caffeine"] },
                    "representation": { "type": "string", "enum": ["cartoon", "surface", "ball_and_stick"] },
                    "show_ligands": { "type": "boolean" },
                    "x_mm": { "type": "number" },
                    "y_mm": { "type": "number" },
                    "size_mm": { "type": "number" }
                }
            }
        },
        {
            "name": "import_graph_data",
            "description": "Import CSV, XLSX, GraphPad .pzfx, Prism 10 .prism, or built-in sample datasets, run biostatistics/curve fitting, and embed a live-linked vector plot node.",
            "inputSchema": {
                "type": "object",
                "required": ["path"],
                "properties": {
                    "path": { "type": "string" },
                    "dataset_id": { "type": "string" },
                    "plot_id": { "type": "string" },
                    "title": { "type": "string" },
                    "source_file": { "type": "string" },
                    "csv_content": { "type": "string" },
                    "sample": { "type": "string", "enum": ["anova", "dose_response", "michaelis_menten"] },
                    "plot_kind": { "type": "string", "enum": ["bar_with_points", "box_whisker", "dose_response_4pl", "michaelis_menten", "linear_fit"] },
                    "x_mm": { "type": "number" },
                    "y_mm": { "type": "number" },
                    "width_mm": { "type": "number" },
                    "height_mm": { "type": "number" }
                }
            }
        },
        {
            "name": "apply_brand_kit",
            "description": "Restyle a .biofig document to a target journal column preset and Brand Kit theme.",
            "inputSchema": {
                "type": "object",
                "required": ["path"],
                "properties": {
                    "path": { "type": "string" },
                    "preset": { "type": "string" },
                    "kit_name": { "type": "string" },
                    "theme_path": { "type": "string" }
                }
            }
        },
        {
            "name": "export_and_lint",
            "description": "Run preflight linting and render a base64 PNG preview (plus optional disk SVG/PDF/PNG export) for agent verification.",
            "inputSchema": {
                "type": "object",
                "required": ["path"],
                "properties": {
                    "path": { "type": "string" },
                    "out_dir": { "type": "string" },
                    "dpi": { "type": "integer" }
                }
            }
        }
    ])
}

fn text_result(text: String) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }]
    })
}

fn error_response(id: Value, code: i64, message: String) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    })
}

fn str_arg<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}

fn num_arg(args: &Value, key: &str, default: f64) -> f64 {
    args.get(key).and_then(Value::as_f64).unwrap_or(default)
}

fn required_path(args: &Value, key: &str) -> Result<PathBuf, String> {
    str_arg(args, key)
        .map(PathBuf::from)
        .ok_or_else(|| format!("missing required parameter '{}'", key))
}

fn load_doc(path: &Path) -> Result<BiofigDocument, String> {
    let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
    BiofigDocument::from_json(&raw).map_err(|e| e.to_string())
}

fn save_doc_atomic(path: &Path, doc: &BiofigDocument) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = doc.to_canonical_json().map_err(|e| e.to_string())?;
    let tmp = path.with_extension("biofig.tmp");
    fs::write(&tmp, &json).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(())
}

fn parse_policy(raw: &str) -> LicensePolicy {
    match raw.trim().to_ascii_uppercase().as_str() {
        "CC0_ONLY" => LicensePolicy::Cc0Only,
        "UNRESTRICTED" => LicensePolicy::Unrestricted,
        _ => LicensePolicy::CcBySafe,
    }
}

fn parse_palette(slug: &str) -> JournalPalette {
    match slug {
        "cell" => JournalPalette::Cell,
        "science" => JournalPalette::Science,
        "okabe_ito" => JournalPalette::OkabeIto,
        _ => JournalPalette::Nature,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_end_to_end_mcp_jsonrpc_session() {
        let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("fixtures")
            .join("open-svgs");
        let server = McpServer::new(None, Some(&fixtures)).expect("mcp server");

        let init = server
            .handle_json_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#)
            .unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "sciplate-mcp");

        let list = server
            .handle_json_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#)
            .unwrap();
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 10);

        let fig_path = std::env::temp_dir().join("sciplate_mcp_test.biofig");
        let _ = fs::remove_file(&fig_path);

        let create_req = json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "create_figure",
                "arguments": {
                    "path": fig_path.to_string_lossy(),
                    "title": "MCP Pathway",
                    "preset": "nature_double_col"
                }
            }
        });
        assert!(server.handle_json_line(&create_req.to_string()).unwrap()["error"].is_null());

        let brush_req = json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "add_parametric_brush",
                "arguments": {
                    "path": fig_path.to_string_lossy(),
                    "id": "mem_1",
                    "kind": "bilayer"
                }
            }
        });
        assert!(server.handle_json_line(&brush_req.to_string()).unwrap()["error"].is_null());

        let pdb_req = json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "add_pdb_structure",
                "arguments": {
                    "path": fig_path.to_string_lossy(),
                    "id": "gpcr_3d",
                    "sample": "gpcr_bundle",
                    "representation": "cartoon"
                }
            }
        });
        assert!(server.handle_json_line(&pdb_req.to_string()).unwrap()["error"].is_null());

        let graph_req = json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {
                "name": "import_graph_data",
                "arguments": {
                    "path": fig_path.to_string_lossy(),
                    "dataset_id": "dr_01",
                    "plot_id": "plot_dr",
                    "sample": "dose_response",
                    "plot_kind": "dose_response_4pl"
                }
            }
        });
        let graph_resp = server.handle_json_line(&graph_req.to_string()).unwrap();
        assert!(graph_resp["error"].is_null());
        assert!(
            graph_resp["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("IC50")
        );

        let export_req = json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": {
                "name": "export_and_lint",
                "arguments": {
                    "path": fig_path.to_string_lossy(),
                    "dpi": 96
                }
            }
        });
        let export_resp = server.handle_json_line(&export_req.to_string()).unwrap();
        let content = export_resp["result"]["content"].as_array().unwrap();
        assert_eq!(content.len(), 2);
        assert_eq!(content[1]["type"], "image");
        assert_eq!(content[1]["mimeType"], "image/png");
        assert!(!content[1]["data"].as_str().unwrap().is_empty());

        let _ = fs::remove_file(&fig_path);
    }
}
