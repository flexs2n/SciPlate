pub mod antibody;
pub mod bilayer;
pub mod bio_ontology;
pub mod brushes;
pub mod command;
pub mod connector;
pub mod curve;
pub mod mol3d;
pub mod plot;
pub mod poster;
pub mod preflight;
pub mod schema;
pub mod slides;
pub mod subicon;
pub mod svg_export;
pub mod templates;
pub mod text_table;
pub mod units;

pub use antibody::{AntibodyCapsule, AntibodyConjugate, AntibodyGeometry, AntibodyNode, ConjugateKind};
pub use bilayer::{
    BilayerGeometry, BilayerStyle, ExclusionInterval, ExplodedLipid, Leaflet, LipidInstance,
    MembraneNode, MembraneRenderPack, ProteinKind, ProteinState, SceneRenderPack, SceneState,
    SnapConfig, TransmembraneProtein, build_closed_vesicle_path, generate_bilayer,
    merge_exclusion_intervals, move_membrane_control_point, move_membrane_control_point_in_doc,
    move_path_control_point_in_doc, move_protein_with_snap_in_doc,
};
pub use bio_ontology::{derive_icon_aliases, expand_search_terms, suggest_matching_templates};
pub use brushes::{
    BeadElement, BrushGeometry, BrushKind, CellTile, HelixRung, ParametricBrushNode,
    ParametricBrushStyle, generate_brush_geometry,
};
pub use command::{
    EditorCommand, EditorSession, NodeAlignment, ZOrderDirection, default_v1_showcase_document,
};
pub use connector::{
    AnchorPort, ArrowheadKind, ConnectorEndpoint, ConnectorNode, ConnectorStyle, PtmBadge,
    RoutedConnector, RoutingMode, port_position_and_normal, route_connector,
};
pub use curve::{
    ArcLengthIndex, BezierPath, CubicSegment, CurveProjection, CurveSample, fit_freehand_bezier,
};
pub use mol3d::{Mol3dNode, Mol3dSource};
pub use plot::PlotNode;
pub use poster::{
    POSTER_MIN_BODY_FONT_PT, PosterGridLayout, PosterOrientation, PosterSection, PosterSizePreset,
    poster_header_rect, reflow_poster_artboard,
};
pub use preflight::{
    AssetProvenanceEntry, AttributionEntry, AttributionLedger, BiostatMethodSummary,
    DiagnosticCategory, DiagnosticSeverity, Mol3dProvenanceEntry, PreflightDiagnostic,
    PreflightReport, ProvenanceReport, generate_attribution_ledger, generate_provenance_report,
    run_preflight,
};
pub use schema::{
    Artboard, AssetOrigin, BasicShapeKind, BiofigDocument, BrandKitTheme, DocumentMeta,
    DocumentMode, EmbeddedAsset, ExplodedBrushNode, GelAnnotation, ImageCrop, ImageNode,
    LadderMarker, LicensePolicy, NodeGroup, ReviewComment, ReviewReply, SCHEMA_VERSION,
    ScaleBarSpec, SceneNode, ShapeNode, VectorPathNode,
};
pub use slides::{
    SlideAspectRatio, SlideMasterConfig, build_conference_poster_document,
    build_slide_deck_document,
};
pub use subicon::{
    EraserStroke, IconNode, SubIconOverride, apply_subicon_overrides, build_even_odd_clip_path_d,
    extract_named_groups,
};
pub use svg_export::{export_nodes_to_standalone_svg, render_document_to_svg};
pub use templates::{
    TemplateInfo, build_pathway_template, builtin_brand_kits, list_pathway_templates,
};
pub use text_table::{
    CurvedTextNode, PlacedGlyph, RichTextNode, SCIENTIFIC_SYMBOLS, ScriptPosition, TableCell,
    TableNode, TextAlign, TextSpan, measure_text_mm, proportional_glyph_em,
};
pub use units::{JournalPreset, JournalSpec, MM_PER_PT, PX_PER_MM, PointMm, RectMm, Vec2Mm, round_mm};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_uniform_bilayer_along_straight_membrane() {
        let membrane = MembraneNode {
            id: "m1".to_string(),
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(0.0, 50.0),
                    PointMm::new(30.0, 50.0),
                    PointMm::new(70.0, 50.0),
                    PointMm::new(100.0, 50.0),
                )],
                closed: false,
            },
            style: BilayerStyle::default(),
        };

        let geom = generate_bilayer(&membrane, &[]);
        assert!((geom.total_length_mm - 100.0).abs() < 0.05);
        assert!(geom.lipids.len() >= 60);
        assert_eq!(geom.clamped_count, 0);
        assert_eq!(geom.parted_count, 0);
    }

    #[test]
    fn clamps_concave_leaflet_on_tight_curvature() {
        let tight_bend = MembraneNode {
            id: "bend".to_string(),
            path: BezierPath {
                segments: vec![CubicSegment::new(
                    PointMm::new(0.0, 0.0),
                    PointMm::new(0.0, 18.0),
                    PointMm::new(6.0, 18.0),
                    PointMm::new(6.0, 0.0),
                )],
                closed: false,
            },
            style: BilayerStyle {
                bilayer_thickness_mm: 10.0,
                ..BilayerStyle::default()
            },
        };

        let geom = generate_bilayer(&tight_bend, &[]);
        assert!(geom.clamped_count > 0);
    }

    #[test]
    fn meets_120fps_generation_budget() {
        let scene = SceneState::default_demo_scene();
        let start = std::time::Instant::now();
        let mut lipid_sum = 0usize;
        for _ in 0..100 {
            let pack = scene.pack_render_frame();
            lipid_sum += pack.total_lipids;
        }
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        let per_frame_ms = elapsed_ms / 100.0;
        assert!(lipid_sum > 0);
        assert!(per_frame_ms < 8.33, "per_frame_ms={:.3}", per_frame_ms);
    }

    #[test]
    fn snaps_protein_aligns_normal_and_parts_lipids() {
        let mut scene = SceneState::default_demo_scene();
        let before = scene.generate_all_bilayers();
        assert!(before[0].parted_count > 0);

        let gpcr = scene
            .proteins
            .iter()
            .find(|p| p.id == "protein_gpcr")
            .unwrap();
        assert_eq!(gpcr.snapped_membrane_id.as_deref(), Some("membrane_1"));
        assert!(gpcr.snapped_arc_length.is_some());

        scene.move_protein("protein_gpcr", PointMm::new(10.0, 140.0));
        let detached = scene
            .proteins
            .iter()
            .find(|p| p.id == "protein_gpcr")
            .unwrap();
        assert!(detached.snapped_membrane_id.is_none());
    }

    #[test]
    fn merges_overlapping_exclusion_intervals() {
        let merged = merge_exclusion_intervals(vec![
            ExclusionInterval {
                start: 10.0,
                end: 25.0,
            },
            ExclusionInterval {
                start: 20.0,
                end: 35.0,
            },
            ExclusionInterval {
                start: 50.0,
                end: 60.0,
            },
        ]);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].start, 10.0);
        assert_eq!(merged[0].end, 35.0);
        assert_eq!(merged[1].start, 50.0);
        assert_eq!(merged[1].end, 60.0);
    }

    #[test]
    fn scissors_cut_splits_membrane_and_rebinds_proteins() {
        let mut scene = SceneState::default_demo_scene();
        assert_eq!(scene.membranes.len(), 1);
        let cut = scene.scissors_cut("membrane_1", PointMm::new(102.0, 60.0));
        assert!(cut);
        assert_eq!(scene.membranes.len(), 2);

        let gpcr = scene
            .proteins
            .iter()
            .find(|p| p.id == "protein_gpcr")
            .unwrap();
        let channel = scene
            .proteins
            .iter()
            .find(|p| p.id == "protein_channel")
            .unwrap();
        assert!(gpcr.snapped_membrane_id.is_some());
        assert!(channel.snapped_membrane_id.is_some());
        assert_ne!(gpcr.snapped_membrane_id, channel.snapped_membrane_id);
    }

    #[test]
    fn explode_membrane_bakes_lipids_and_detaches_proteins() {
        let mut scene = SceneState::default_demo_scene();
        assert!(scene.explode_membrane("membrane_1"));
        assert!(scene.membranes.is_empty());
        assert!(!scene.exploded_lipids.is_empty());
        assert!(
            scene
                .proteins
                .iter()
                .all(|protein| protein.snapped_membrane_id.is_none())
        );
    }

    #[test]
    fn generates_dna_helix_and_other_brushes() {
        let path = BezierPath {
            segments: vec![CubicSegment::new(
                PointMm::new(0.0, 20.0),
                PointMm::new(20.0, 10.0),
                PointMm::new(40.0, 30.0),
                PointMm::new(60.0, 20.0),
            )],
            closed: false,
        };
        for kind in [
            BrushKind::DnaDoubleHelix,
            BrushKind::RnaPolypeptide,
            BrushKind::BloodVessel,
            BrushKind::CellLayer,
        ] {
            let node = ParametricBrushNode {
                id: "b1".to_string(),
                name: "Brush".to_string(),
                kind,
                path: path.clone(),
                style: ParametricBrushStyle::for_kind(kind),
            };
            let geom = generate_brush_geometry(&node);
            match geom {
                BrushGeometry::DnaHelix {
                    strand_a,
                    strand_b,
                    rungs,
                    ..
                } => {
                    assert!(strand_a.len() > 20);
                    assert_eq!(strand_a.len(), strand_b.len());
                    assert!(!rungs.is_empty());
                }
                BrushGeometry::Beads { backbone, beads } => {
                    assert!(!backbone.is_empty());
                    assert!(beads.len() >= 10);
                }
                BrushGeometry::Vessel {
                    upper_wall,
                    lower_wall,
                    cells,
                } => {
                    assert_eq!(upper_wall.len(), lower_wall.len());
                    assert!(!cells.is_empty());
                }
                BrushGeometry::Cells { tiles } => {
                    assert!(tiles.len() >= 5);
                }
            }
        }
    }

    #[test]
    fn routes_smart_connectors_with_end_padding_and_reroutes_on_move() {
        let mut session = EditorSession::showcase();
        let conn = match session.document.find_node("conn_gpcr_kinase").unwrap() {
            SceneNode::Connector(c) => c.clone(),
            _ => panic!("expected connector"),
        };
        let first = route_connector(&conn, &session.document).unwrap();
        assert!(first.is_cubic);

        session.execute(EditorCommand::TranslateNodes {
            node_ids: vec!["kinase_box".to_string()],
            dx_mm: 15.0,
            dy_mm: 8.0,
        });
        let moved = route_connector(&conn, &session.document).unwrap();
        assert!((moved.end.x - first.end.x - 15.0).abs() < 0.01);
        assert!((moved.end.y - first.end.y - 8.0).abs() < 0.01);

        assert!(session.undo());
        let restored = route_connector(&conn, &session.document).unwrap();
        assert!((restored.end.x - first.end.x).abs() < 0.01);
    }

    #[test]
    fn enforces_spdx_firewall_and_generates_adapted_attribution() {
        let mut doc = BiofigDocument::new("License Test", JournalPreset::NatureSingleCol);
        doc.register_asset(EmbeddedAsset {
            id: "servier_01".to_string(),
            name: "Receptor".to_string(),
            source: "Bioicons".to_string(),
            author: "Servier".to_string(),
            spdx: Some("CC-BY-4.0".to_string()),
            doi: Some("10.5281/zenodo.12345".to_string()),
            url: Some("https://example.org/receptor.svg".to_string()),
            sha256: "abc".to_string(),
            origin: AssetOrigin::Registry,
            modified_by_normalizer: true,
            svg_inline: "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"></svg>"
                .to_string(),
        });
        doc.add_node(
            "board_1",
            SceneNode::Icon(IconNode::new(
                "i1",
                "Receptor",
                "servier_01",
                PointMm::new(20.0, 20.0),
                12.0,
                12.0,
            )),
        );

        let safe_report = run_preflight(&doc);
        assert!(safe_report.passed);
        assert!(safe_report.attribution.plain_text.contains("Adapted from"));
        assert!(safe_report.attribution.bibtex.contains("@misc{servier_01"));

        doc.meta.license_policy = LicensePolicy::Cc0Only;
        let blocked = run_preflight(&doc);
        assert!(!blocked.passed);
        assert_eq!(blocked.error_count, 1);
    }

    #[test]
    fn applies_subicon_role_override_and_builds_even_odd_clip_path() {
        let svg = "<svg><path d=\"M0 0L10 10\" fill=\"#2a9d8f\" data-color-role=\"teal\"/></svg>";
        let mut roles = std::collections::BTreeMap::new();
        roles.insert(
            "teal".to_string(),
            SubIconOverride {
                fill_color: Some("#e76f51".to_string()),
                ..SubIconOverride::default()
            },
        );
        let rewritten = apply_subicon_overrides(svg, &std::collections::BTreeMap::new(), &roles);
        assert!(rewritten.contains("fill=\"#e76f51\""));

        let clip_d = build_even_odd_clip_path_d(
            RectMm::new(0.0, 0.0, 20.0, 20.0),
            &[EraserStroke {
                id: "e1".to_string(),
                radius_mm: 2.0,
                points: vec![PointMm::new(10.0, 10.0)],
            }],
        );
        assert!(clip_d.starts_with("M0.000 0.000H20.000V20.000H0.000Z"));
        assert!(clip_d.contains("A2.000 2.000"));
    }

    #[test]
    fn canonical_json_is_deterministic_and_roundtrips() {
        let doc = default_v1_showcase_document();
        let json_a = doc.to_canonical_json().unwrap();
        let parsed = BiofigDocument::from_json(&json_a).unwrap();
        let json_b = parsed.to_canonical_json().unwrap();
        assert_eq!(json_a, json_b);
    }

    #[test]
    fn builds_all_curated_pathway_templates_and_mol3d_svg() {
        let templates = list_pathway_templates();
        assert!(templates.len() >= 20, "expected >= 20 templates, got {}", templates.len());
        for info in templates {
            let doc = build_pathway_template(&info.id).expect("template builds");
            let svg = render_document_to_svg(&doc, None);
            assert!(svg.starts_with("<svg "));
            assert!(run_preflight(&doc).passed, "template {} failed preflight", info.id);
        }
        assert!(builtin_brand_kits().len() >= 4);
    }

    #[test]
    fn reflows_conference_poster_landscape_to_portrait_preserving_font_floor() {
        let mut poster =
            build_conference_poster_document(PosterSizePreset::A0, PosterOrientation::Landscape);
        assert_eq!(poster.artboards[0].width_mm, 1189.0);
        assert_eq!(poster.artboards[0].height_mm, 841.0);
        assert_eq!(poster.artboards[0].poster_layout.as_ref().unwrap().columns, 3);

        assert!(reflow_poster_artboard(
            &mut poster,
            "poster_1",
            PosterOrientation::Portrait
        ));
        assert_eq!(poster.artboards[0].width_mm, 841.0);
        assert_eq!(poster.artboards[0].height_mm, 1189.0);
        assert_eq!(poster.artboards[0].poster_layout.as_ref().unwrap().columns, 2);

        for node in &poster.nodes {
            if let SceneNode::RichText(txt) = node {
                assert!(txt.font_size_pt >= POSTER_MIN_BODY_FONT_PT);
            }
        }
    }

    #[test]
    fn builds_multi_slide_deck_with_speaker_notes_and_master_config() {
        let deck = build_slide_deck_document(SlideAspectRatio::Widescreen16x9);
        assert_eq!(deck.document_mode, DocumentMode::Slides);
        assert_eq!(deck.artboards.len(), 3);
        assert!(deck.slide_master.is_some());
        for board in &deck.artboards {
            assert!(board.speaker_notes.as_deref().unwrap_or("").len() > 10);
            let svg = render_document_to_svg(&deck, Some(&board.id));
            assert!(svg.starts_with("<svg "));
        }
    }

    #[test]
    fn links_embedded_dataset_to_plot_node_and_rebuilds_on_edit() {
        let mut session = EditorSession::new(BiofigDocument::new(
            "Biostatistics Figure",
            JournalPreset::NatureDoubleCol,
        ));
        let mut dataset = biofig_stats::sample_anova_groups_dataset();
        let plot = PlotNode::from_dataset(
            "plot_anova",
            &dataset,
            biofig_stats::PlotKind::BarWithPoints,
            PointMm::new(12.0, 12.0),
            biofig_stats::PlotStyle::default(),
        );
        let original_summary = plot.summary_line.clone();

        session.execute(EditorCommand::UpsertDataset {
            dataset: dataset.clone(),
        });
        session.execute(EditorCommand::UpsertPlot {
            artboard_id: "board_1".to_string(),
            plot,
        });

        dataset.groups[2].rows[0][0] = Some(140.0);
        session.execute(EditorCommand::UpsertDataset { dataset });

        let updated = match session.document.find_node("plot_anova").unwrap() {
            SceneNode::Plot(p) => p,
            _ => panic!("expected plot node"),
        };
        assert_ne!(updated.summary_line, original_summary);
        let svg = render_document_to_svg(&session.document, None);
        assert!(svg.contains("id=\"plot_anova\""));
        assert!(run_preflight(&session.document).passed);
    }

    #[test]
    fn fits_freehand_bezier_and_transforms_aligns_duplicates_nodes() {
        let stroke: Vec<PointMm> = (0..25)
            .map(|i| {
                let x = 10.0 + i as f64 * 4.0;
                let y = 40.0 + (i as f64 * 0.35).sin() * 12.0;
                PointMm::new(x, y)
            })
            .collect();
        let path = fit_freehand_bezier(&stroke, 1.5, false).expect("fitted bezier");
        assert!(!path.segments.is_empty());
        assert!(!path.closed);

        let mut session = EditorSession::showcase();
        let initial_len = session.document.nodes.len();
        assert!(session.execute(EditorCommand::DuplicateNodes {
            artboard_id: "board_1".to_string(),
            node_ids: vec!["kinase_box".to_string()],
            offset_x_mm: 12.0,
            offset_y_mm: 8.0,
        }));
        assert_eq!(session.document.nodes.len(), initial_len + 1);
        let dup_id = session.document.nodes.last().unwrap().id().to_string();

        assert!(session.execute(EditorCommand::TransformNode {
            node_id: dup_id.clone(),
            width_mm: Some(44.0),
            height_mm: Some(20.0),
            rotation_rad: Some(0.5),
        }));
        let transformed = session.document.find_node(&dup_id).unwrap();
        assert!((transformed.bounding_box().unwrap().width - 44.0).abs() < 1e-6);
        assert!((transformed.rotation_rad().unwrap() - 0.5).abs() < 1e-6);

        assert!(session.execute(EditorCommand::AlignNodes {
            node_ids: vec!["kinase_box".to_string(), dup_id.clone()],
            alignment: NodeAlignment::Left,
        }));
        let b1 = session.document.find_node("kinase_box").unwrap().bounding_box().unwrap();
        let b2 = session.document.find_node(&dup_id).unwrap().bounding_box().unwrap();
        assert!((b1.x - b2.x).abs() < 1e-6);
    }

    #[test]
    fn wraps_rich_text_lines_in_svg_and_uses_proportional_curved_text_metrics() {
        let mut doc = BiofigDocument::new("Wrap Test", JournalPreset::NatureSingleCol);
        let rich = RichTextNode {
            id: "wrapped_para".to_string(),
            position: PointMm::new(10.0, 10.0),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 8.0,
            line_height: 1.25,
            default_color: "#0F172A".to_string(),
            align: TextAlign::Left,
            max_width_mm: Some(26.0),
            spans: vec![
                TextSpan::bold("Receptor "),
                TextSpan::plain("activation induces downstream Ca"),
                TextSpan::superscript("2+"),
                TextSpan::plain(" influx across the bilayer."),
            ],
        };
        assert!(rich.layout_wrapped_lines().len() >= 3);
        doc.add_node("board_1", SceneNode::RichText(rich));
        let svg = render_document_to_svg(&doc, None);
        assert!(svg.contains("dy=\""));

        let line_path = BezierPath {
            segments: vec![CubicSegment::new(
                PointMm::new(0.0, 20.0),
                PointMm::new(30.0, 20.0),
                PointMm::new(60.0, 20.0),
                PointMm::new(90.0, 20.0),
            )],
            closed: false,
        };
        let narrow = CurvedTextNode {
            id: "c_narrow".to_string(),
            path: line_path.clone(),
            text: "iiiiii".to_string(),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 10.0,
            color: "#1D3557".to_string(),
            letter_spacing_mm: 0.0,
        };
        let wide = CurvedTextNode {
            id: "c_wide".to_string(),
            path: line_path,
            text: "MMMMMM".to_string(),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 10.0,
            color: "#1D3557".to_string(),
            letter_spacing_mm: 0.0,
        };
        let g_narrow = narrow.layout_glyphs();
        let g_wide = wide.layout_glyphs();
        let span_narrow = g_narrow.last().unwrap().position.x - g_narrow.first().unwrap().position.x;
        let span_wide = g_wide.last().unwrap().position.x - g_wide.first().unwrap().position.x;
        assert!(span_narrow < span_wide * 0.45);
    }

    #[test]
    fn preserves_closed_vesicle_hinge_sync_on_seam_drag() {
        let vesicle_scene = SceneState::closed_vesicle_demo_scene();
        let mut doc = BiofigDocument::new("Closed Vesicle", JournalPreset::NatureDoubleCol);
        doc.add_node("board_1", SceneNode::Membrane(vesicle_scene.membranes[0].clone()));
        let mid = vesicle_scene.membranes[0].id.clone();
        let last_seg = vesicle_scene.membranes[0].path.segments.len() - 1;

        assert!(move_membrane_control_point_in_doc(
            &mut doc,
            &mid,
            0,
            0,
            PointMm::new(112.0, 58.0)
        ));
        let mem_after_first = match doc.find_node(&mid).unwrap() {
            SceneNode::Membrane(m) => m,
            _ => panic!("expected membrane"),
        };
        assert_eq!(
            mem_after_first.path.segments[0].p0,
            mem_after_first.path.segments[last_seg].p3
        );

        assert!(move_membrane_control_point_in_doc(
            &mut doc,
            &mid,
            last_seg,
            3,
            PointMm::new(118.0, 62.0)
        ));
        let mem_after_second = match doc.find_node(&mid).unwrap() {
            SceneNode::Membrane(m) => m,
            _ => panic!("expected membrane"),
        };
        assert_eq!(
            mem_after_second.path.segments[0].p0,
            mem_after_second.path.segments[last_seg].p3
        );
    }

    #[test]
    fn shares_heavy_payload_allocations_across_undo_snapshots() {
        use std::sync::Arc;

        let mut doc = BiofigDocument::new("Undo Sharing", JournalPreset::NatureDoubleCol);
        doc.register_asset(EmbeddedAsset {
            id: "a1".to_string(),
            name: "Receptor".to_string(),
            source: "Bioicons".to_string(),
            author: "Author".to_string(),
            spdx: Some("CC0-1.0".to_string()),
            doi: None,
            url: None,
            sha256: "deadbeef".to_string(),
            origin: AssetOrigin::Registry,
            modified_by_normalizer: false,
            svg_inline: "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"></svg>"
                .to_string(),
        });
        let ds = biofig_stats::sample_anova_groups_dataset();
        let ds_id = ds.id.clone();
        let plot = PlotNode::from_dataset(
            "p1",
            &ds,
            biofig_stats::PlotKind::BarWithPoints,
            PointMm::new(10.0, 10.0),
            biofig_stats::PlotStyle::default(),
        );
        doc.upsert_dataset(ds);
        doc.add_node("board_1", SceneNode::Plot(plot));
        let mol = Mol3dNode::from_inline_structure(
            "m1",
            "GPCR",
            "pdb",
            biofig_mol3d::sample_gpcr_helix_bundle_pdb(),
            PointMm::new(100.0, 40.0),
            24.0,
        )
        .unwrap();
        doc.add_node("board_1", SceneNode::Mol3d(mol));
        doc.add_node(
            "board_1",
            SceneNode::Shape(ShapeNode {
                id: "s1".to_string(),
                name: "Box".to_string(),
                kind: BasicShapeKind::Rectangle,
                bounds: RectMm::new(10.0, 80.0, 20.0, 10.0),
                rotation_rad: 0.0,
                fill_color: "#2A9D8F".to_string(),
                stroke_color: "#1D3557".to_string(),
                stroke_width_mm: 0.35,
                corner_radius_mm: 0.0,
                opacity: 1.0,
                eraser_strokes: Vec::new(),
            }),
        );

        let mut session = EditorSession::new(doc);
        assert!(session.execute(EditorCommand::TranslateNodes {
            node_ids: vec!["s1".to_string()],
            dx_mm: 5.0,
            dy_mm: 3.0,
        }));
        let snap = session.undo_top().expect("undo snapshot");

        assert!(Arc::ptr_eq(&session.document.assets["a1"], &snap.assets["a1"]));
        assert!(Arc::ptr_eq(
            &session.document.datasets[&ds_id],
            &snap.datasets[&ds_id]
        ));

        let (cur_plot, snap_plot) = match (
            session.document.find_node("p1").unwrap(),
            snap.find_node("p1").unwrap(),
        ) {
            (SceneNode::Plot(a), SceneNode::Plot(b)) => (a, b),
            _ => panic!("expected plots"),
        };
        assert!(Arc::ptr_eq(&cur_plot.cached_svg, &snap_plot.cached_svg));

        let (cur_mol, snap_mol) = match (
            session.document.find_node("m1").unwrap(),
            snap.find_node("m1").unwrap(),
        ) {
            (SceneNode::Mol3d(a), SceneNode::Mol3d(b)) => (a, b),
            _ => panic!("expected mol3d"),
        };
        assert!(Arc::ptr_eq(&cur_mol.cached_svg, &snap_mol.cached_svg));

        let json_a = session.document.to_canonical_json().unwrap();
        let parsed = BiofigDocument::from_json(&json_a).unwrap();
        assert_eq!(json_a, parsed.to_canonical_json().unwrap());
    }

    #[test]
    fn groups_and_ungroups_nodes_with_undo_and_cleanup() {
        let mut session = EditorSession::showcase();
        assert!(session.document.groups.is_empty());

        assert!(session.execute(EditorCommand::GroupNodes {
            name: Some("Kinase Cluster".to_string()),
            node_ids: vec!["kinase_box".to_string(), "kinase_label".to_string()],
        }));
        assert_eq!(session.document.groups.len(), 1);
        let gid = session.document.groups[0].id.clone();
        assert_eq!(
            session
                .document
                .expand_selection_with_groups(&["kinase_box".to_string()]),
            vec!["kinase_box".to_string(), "kinase_label".to_string()]
        );

        assert!(session.execute(EditorCommand::UngroupNodes {
            group_id: gid.clone(),
        }));
        assert!(session.document.groups.is_empty());

        assert!(session.undo());
        assert_eq!(session.document.groups.len(), 1);

        assert!(session.execute(EditorCommand::RemoveNodes {
            node_ids: vec!["kinase_label".to_string()],
        }));
        assert!(session.document.groups.is_empty());
    }

    #[test]
    fn renders_image_scale_bar_vector_path_and_auto_panel_labels() {
        use std::sync::Arc;

        let mut doc = BiofigDocument::new("Microscopy Panel", JournalPreset::NatureDoubleCol);
        doc.add_node(
            "board_1",
            SceneNode::Image(ImageNode {
                id: "micrograph_1".to_string(),
                name: "GFP Confocal".to_string(),
                data_uri: Arc::new("data:image/png;base64,AAAA".to_string()),
                position: PointMm::new(14.0, 18.0),
                width_mm: 52.0,
                height_mm: 38.0,
                rotation_rad: 0.0,
                opacity: 1.0,
                brightness: 1.15,
                contrast: 1.1,
                crop: ImageCrop {
                    left: 0.05,
                    right: 0.05,
                    top: 0.0,
                    bottom: 0.0,
                },
                scale_bar: Some(ScaleBarSpec {
                    enabled: true,
                    label: "25 µm".to_string(),
                    bar_width_fraction: 0.25,
                    color: "#FFFFFF".to_string(),
                    show_backdrop: true,
                }),
                gel_annotation: Some(GelAnnotation::default()),
            }),
        );
        doc.add_node(
            "board_1",
            SceneNode::VectorPath(VectorPathNode {
                id: "pen_arrow_1".to_string(),
                name: "Callout Curve".to_string(),
                path: BezierPath {
                    segments: vec![CubicSegment::new(
                        PointMm::new(72.0, 36.0),
                        PointMm::new(86.0, 22.0),
                        PointMm::new(102.0, 48.0),
                        PointMm::new(118.0, 34.0),
                    )],
                    closed: false,
                },
                stroke_color: "#1D3557".to_string(),
                stroke_width_mm: 0.55,
                fill_color: None,
                dashed: false,
                end_arrow: ArrowheadKind::ActivationArrow,
                opacity: 1.0,
            }),
        );

        let mut session = EditorSession::new(doc);
        assert!(session.execute(EditorCommand::AutoLabelPanels {
            artboard_id: "board_1".to_string(),
            node_ids: Vec::new(),
            font_size_pt: 11.0,
            uppercase: true,
        }));
        assert!(session.document.find_node("panel_label_a").is_some());

        let svg = render_document_to_svg(&session.document, None);
        assert!(svg.contains("<image href=\"data:image/png;base64,AAAA\""));
        assert!(svg.contains("25 µm"));
        assert!(svg.contains("130 kDa"));
        assert!(svg.contains("10 µM"));
        assert!(svg.contains("id=\"pen_arrow_1\""));
        assert!(run_preflight(&session.document).passed);
    }

    #[test]
    fn arranges_multi_panel_grid_unifies_typography_and_renders_callouts() {
        let mut doc = BiofigDocument::new("Grid & Callouts", JournalPreset::NatureDoubleCol);
        for (idx, kind) in [
            BasicShapeKind::RoundedBox,
            BasicShapeKind::ZoomLoupe,
            BasicShapeKind::BraceLeft,
            BasicShapeKind::BraceRight,
        ]
        .into_iter()
        .enumerate()
        {
            doc.add_node(
                "board_1",
                SceneNode::Shape(ShapeNode {
                    id: format!("panel_{}", idx),
                    name: format!("Panel {}", idx),
                    kind,
                    bounds: RectMm::new(10.0, 10.0, 28.0, 20.0),
                    rotation_rad: 0.0,
                    fill_color: "#DBEAFE".to_string(),
                    stroke_color: "#1D3557".to_string(),
                    stroke_width_mm: 0.9,
                    corner_radius_mm: 2.0,
                    opacity: 1.0,
                    eraser_strokes: Vec::new(),
                }),
            );
        }
        doc.add_node(
            "board_1",
            SceneNode::RichText(RichTextNode {
                id: "caption_1".to_string(),
                position: PointMm::new(12.0, 90.0),
                font_family: "Serif".to_string(),
                font_size_pt: 14.0,
                line_height: 1.2,
                default_color: "#0F172A".to_string(),
                align: TextAlign::Left,
                max_width_mm: None,
                spans: vec![TextSpan::plain("Sample caption")],
            }),
        );

        let mut session = EditorSession::new(doc);
        assert!(session.execute(EditorCommand::ArrangePanelGrid {
            artboard_id: "board_1".to_string(),
            node_ids: Vec::new(),
            columns: 2,
            gutter_mm: 8.0,
            margin_mm: 10.0,
        }));
        let b0 = session.document.find_node("panel_0").unwrap().bounding_box().unwrap();
        let b1 = session.document.find_node("panel_1").unwrap().bounding_box().unwrap();
        let b2 = session.document.find_node("panel_2").unwrap().bounding_box().unwrap();
        assert!(b1.x > b0.x + 20.0);
        assert!(b2.y > b0.y + 15.0);

        assert!(session.execute(EditorCommand::UnifyFigureTypography {
            artboard_id: "board_1".to_string(),
            font_family: "Liberation Sans".to_string(),
            font_size_pt: 8.0,
            stroke_width_mm: 0.35,
        }));
        if let SceneNode::RichText(txt) = session.document.find_node("caption_1").unwrap() {
            assert_eq!(txt.font_family, "Liberation Sans");
            assert!((txt.font_size_pt - 8.0).abs() < 1e-6);
        }
        if let SceneNode::Shape(sh) = session.document.find_node("panel_0").unwrap() {
            assert!((sh.stroke_width_mm - 0.35).abs() < 1e-6);
        }

        let svg = render_document_to_svg(&session.document, None);
        assert!(svg.contains("stroke-dasharray=\"2.0 1.2\""));
        assert!(svg.contains("<path d=\"M"));
        assert!(run_preflight(&session.document).passed);
    }

    #[test]
    fn renders_stateful_proteins_closed_vesicle_dna_markers_and_standalone_selection_svg() {
        let mut session = EditorSession::new(default_v1_showcase_document());
        assert!(session.execute(EditorCommand::AddClosedVesicle {
            artboard_id: "board_1".to_string(),
            id: "vesicle_1".to_string(),
            center: PointMm::new(135.0, 90.0),
            rx_mm: 24.0,
            ry_mm: 18.0,
            style: None,
        }));
        if let Some(SceneNode::Membrane(ves)) = session.document.find_node("vesicle_1") {
            assert!(ves.path.closed);
            assert_eq!(ves.path.segments.len(), 4);
        } else {
            panic!("vesicle_1 should exist");
        }

        let mut gpcr = match session.document.find_node("gpcr_1").unwrap() {
            SceneNode::Protein(p) => p.clone(),
            _ => panic!("gpcr_1 expected"),
        };
        gpcr.state = ProteinState::Phosphorylated;
        assert!(session.execute(EditorCommand::ReplaceNode {
            node: SceneNode::Protein(gpcr),
        }));

        let mut chan = match session.document.find_node("channel_1").unwrap() {
            SceneNode::Protein(p) => p.clone(),
            _ => panic!("channel_1 expected"),
        };
        chan.state = ProteinState::ChannelBlocked;
        assert!(session.execute(EditorCommand::ReplaceNode {
            node: SceneNode::Protein(chan),
        }));

        let mut dna = match session.document.find_node("dna_1").unwrap() {
            SceneNode::ParametricBrush(b) => b.clone(),
            _ => panic!("dna_1 expected"),
        };
        dna.style.show_polarity_labels = true;
        dna.style.cleavage_fraction = Some(0.5);
        dna.style.single_stranded = true;
        assert!(session.execute(EditorCommand::ReplaceNode {
            node: SceneNode::ParametricBrush(dna.clone()),
        }));
        match generate_brush_geometry(&dna) {
            BrushGeometry::DnaHelix {
                strand_b,
                cleavage_point,
                ..
            } => {
                assert!(strand_b.is_empty());
                assert!(cleavage_point.is_some());
            }
            _ => panic!("expected dna_helix"),
        }

        let svg = render_document_to_svg(&session.document, None);
        assert!(svg.contains(">P</text>"));
        assert!(svg.contains("<polygon points="));
        assert!(svg.contains("5&#39;"));
        assert!(svg.contains("stroke=\"#DC2626\""));

        let standalone = export_nodes_to_standalone_svg(
            &session.document,
            &["gpcr_1".to_string(), "kinase_box".to_string()],
        )
        .expect("standalone selection svg");
        assert!(standalone.starts_with("<svg "));
        assert!(standalone.contains("id=\"gpcr_1\""));
        assert!(standalone.contains("id=\"kinase_box\""));

        let groups = extract_named_groups(&standalone);
        assert!(groups.contains(&"gpcr_1".to_string()));
        assert!(groups.contains(&"kinase_box".to_string()));
    }

    #[test]
    fn builds_40_templates_and_journal_auto_fix_resolves_preflight_violations() {
        let templates = list_pathway_templates();
        assert_eq!(templates.len(), 40);
        for tpl in &templates {
            let doc = build_pathway_template(&tpl.id)
                .unwrap_or_else(|| panic!("template {} missing", tpl.id));
            let svg = render_document_to_svg(&doc, None);
            assert!(svg.starts_with("<svg "));
        }

        let mut doc = default_v1_showcase_document();
        doc.add_node(
            "board_1",
            SceneNode::RichText(RichTextNode {
                id: "tiny_note".to_string(),
                position: PointMm::new(10.0, 110.0),
                font_family: "Liberation Sans".to_string(),
                font_size_pt: 3.5,
                line_height: 1.2,
                default_color: "#0F172A".to_string(),
                align: TextAlign::Left,
                max_width_mm: None,
                spans: vec![TextSpan::plain("Too tiny for Nature")],
            }),
        );
        let before = run_preflight(&doc);
        assert!(before.warning_count > 0 || !before.passed);

        let mut session = EditorSession::new(doc);
        assert!(session.execute(EditorCommand::JournalAutoFix {
            artboard_id: "board_1".to_string(),
        }));
        let after = run_preflight(&session.document);
        assert!(after.passed);
        assert_eq!(after.warning_count, 0);
        if let Some(SceneNode::RichText(txt)) = session.document.find_node("tiny_note") {
            assert!(txt.font_size_pt >= 6.0);
        } else {
            panic!("tiny_note missing");
        }
    }

    #[test]
    fn pins_review_comments_without_leaking_to_svg_and_generates_provenance_methods_report() {
        let mut session = EditorSession::new(build_pathway_template("gpcr_signaling").unwrap());
        assert!(session.execute(EditorCommand::AddReviewComment {
            artboard_id: "board_1".to_string(),
            node_id: Some("gpcr_1".to_string()),
            position: PointMm::new(62.0, 38.0),
            author: "Dr. Chen (PI)".to_string(),
            body: "Check TM6 tilt angle against PDB 3SN6".to_string(),
            timestamp_iso: "2026-12-30T12:00:00Z".to_string(),
        }));
        assert_eq!(session.document.review_comments.len(), 1);
        let cid = session.document.review_comments[0].id.clone();

        assert!(session.execute(EditorCommand::ReplyReviewComment {
            comment_id: cid.clone(),
            author: "Alex (PhD)".to_string(),
            body: "Updated quaternion and verified cel outline".to_string(),
            timestamp_iso: "2026-12-30T12:15:00Z".to_string(),
        }));
        assert_eq!(session.document.review_comments[0].replies.len(), 1);

        assert!(session.execute(EditorCommand::SetReviewCommentResolved {
            comment_id: cid.clone(),
            resolved: true,
        }));
        assert!(session.document.review_comments[0].resolved);

        let svg = render_document_to_svg(&session.document, None);
        assert!(!svg.contains("Check TM6 tilt angle"));
        assert!(!svg.contains("Dr. Chen"));

        let json = session.document.to_canonical_json().expect("canonical json");
        let parsed = BiofigDocument::from_json(&json).expect("roundtrip");
        assert_eq!(parsed.review_comments.len(), 1);
        assert_eq!(parsed.review_comments[0].replies.len(), 1);

        let report = generate_provenance_report(&session.document);
        assert!(report.preflight_passed);
        assert!(!report.mol3d_structures.is_empty());
        assert!(report.methods_markdown.contains("# Figure Provenance & Methods Report"));
        assert!(report.methods_markdown.contains("3D Structural Models"));
        assert!(report.methods_markdown.contains("SPDX Provenance"));

        assert!(session.execute(EditorCommand::RemoveReviewComment { comment_id: cid }));
        assert!(session.document.review_comments.is_empty());
    }
}
