pub mod error;
pub mod export;
pub mod mol3d_io;
pub mod pack_builder;
pub mod pptx_export;
pub mod registry;
pub mod restyle;

pub use biofig_core::render_document_to_svg;
pub use biofig_core::svg_export;
pub use error::IoError;
pub use export::{
    ExportFormat, ExportManifest, ExportOptions, export_pdf_bytes, export_png_bytes,
    export_svg_string, export_tiff_lzw_bytes, export_to_directory,
};
pub use mol3d_io::{
    alphafold_download_url, bake_mol3d_from_content, bake_mol3d_from_file, bake_mol3d_png_bytes,
    encode_base64, rcsb_download_url, write_cached_mol3d_png,
};
pub use pack_builder::{PackBuildConfig, PackBuildReport, build_open_icon_pack, canonicalize_spdx};
pub use pptx_export::export_pptx_bytes;
pub use registry::{IconRecord, IconRegistry, compute_sha256};
pub use restyle::restyle_document;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use biofig_core::{BrandKitTheme, JournalPreset, LicensePolicy, default_v1_showcase_document};

    use super::*;

    #[test]
    fn exports_svg_pdf_png_and_lzw_tiff() {
        let doc = default_v1_showcase_document();

        let svg = export_svg_string(&doc, None);
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("width=\"183mm\""));

        let pdf = export_pdf_bytes(&doc, None).expect("pdf export");
        assert!(pdf.starts_with(b"%PDF-"));

        let png = export_png_bytes(&doc, None, 150).expect("png export");
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));

        let tiff = export_tiff_lzw_bytes(&doc, None, 150).expect("tiff export");
        assert!(tiff.starts_with(b"II*\0") || tiff.starts_with(b"MM\0*"));
    }

    #[test]
    fn indexes_and_searches_open_svg_fixtures_with_fts5_and_spdx_filter() {
        let registry = IconRegistry::open_in_memory().expect("in-memory sqlite");
        let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("fixtures")
            .join("open-svgs");
        let imported = registry.import_manifest_dir(&fixtures).expect("import fixtures");
        assert_eq!(imported, 20);
        assert_eq!(registry.count().unwrap(), 20);

        let all_dna = registry
            .search("DNA", LicensePolicy::CcBySafe, 10)
            .expect("fts search");
        assert!(!all_dna.is_empty());

        let cc0_only = registry
            .search("Servier", LicensePolicy::Cc0Only, 10)
            .expect("cc0 filter");
        assert!(cc0_only.is_empty());

        let cc0_phospho = registry
            .search("Phospholipid", LicensePolicy::Cc0Only, 10)
            .expect("cc0 search");
        assert_eq!(cc0_phospho.len(), 1);
    }

    #[test]
    fn searches_by_biological_ontology_synonyms_and_quality_rank() {
        let registry = IconRegistry::open_in_memory().expect("in-memory sqlite");
        registry
            .upsert_icon(&IconRecord {
                id: "mito_low".to_string(),
                name: "Mitochondrion".to_string(),
                category: "Organelles".to_string(),
                author: "Lab".to_string(),
                source: "Test".to_string(),
                spdx: "CC0-1.0".to_string(),
                url: None,
                sha256: "h1".to_string(),
                svg_inline: "<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_string(),
                aliases: String::new(),
                quality_score: 40.0,
            })
            .expect("upsert low");
        registry
            .upsert_icon(&IconRecord {
                id: "mito_high".to_string(),
                name: "Mitochondrion Cristae".to_string(),
                category: "Organelles".to_string(),
                author: "Lab".to_string(),
                source: "Test".to_string(),
                spdx: "CC0-1.0".to_string(),
                url: None,
                sha256: "h2".to_string(),
                svg_inline: "<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_string(),
                aliases: String::new(),
                quality_score: 92.0,
            })
            .expect("upsert high");
        registry
            .upsert_icon(&IconRecord {
                id: "tcell_1".to_string(),
                name: "Exhausted T Cell".to_string(),
                category: "Immunology".to_string(),
                author: "Lab".to_string(),
                source: "Test".to_string(),
                spdx: "CC0-1.0".to_string(),
                url: None,
                sha256: "h3".to_string(),
                svg_inline: "<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_string(),
                aliases: String::new(),
                quality_score: 85.0,
            })
            .expect("upsert tcell");

        let oxphos_hits = registry
            .search("OXPHOS", LicensePolicy::Cc0Only, 5)
            .expect("oxphos ontology search");
        assert_eq!(oxphos_hits.len(), 2);
        assert_eq!(oxphos_hits[0].id, "mito_high");

        let cd279_hits = registry
            .search("CD279", LicensePolicy::Cc0Only, 5)
            .expect("cd279 ontology search");
        assert!(cd279_hits.iter().any(|r| r.id == "tcell_1"));
    }

    #[test]
    fn restyles_document_to_cell_single_col_and_brand_kit() {
        let doc = default_v1_showcase_document();
        let theme = BrandKitTheme {
            name: "Lab Theme".to_string(),
            palette_slug: "cell".to_string(),
            primary_color: "#B2182B".to_string(),
            secondary_color: "#2166AC".to_string(),
            accent_color: "#1B7837".to_string(),
            stroke_color: "#111827".to_string(),
            font_family: "Inter".to_string(),
            primary_stroke_mm: 0.35,
            detail_stroke_mm: 0.18,
        };
        let restyled =
            restyle_document(&doc, Some(JournalPreset::CellSingleCol), Some(&theme)).unwrap();
        assert_eq!(restyled.meta.journal_preset, JournalPreset::CellSingleCol);
        assert!((restyled.artboards[0].width_mm - 85.0).abs() < 0.01);
        assert_eq!(restyled.meta.brand_kit_ref.as_deref(), Some("Lab Theme"));
    }

    #[test]
    fn bakes_mol3d_structure_to_svg_and_png() {
        let pdb = biofig_mol3d::sample_gpcr_helix_bundle_pdb();
        let config = biofig_mol3d::Mol3dRenderConfig::default();
        let node = bake_mol3d_from_content(
            "mol_1",
            "GPCR Bundle",
            "pdb",
            pdb.clone(),
            biofig_core::PointMm::new(50.0, 50.0),
            30.0,
            &config,
        )
        .expect("bake mol3d");
        assert!(node.cached_svg.starts_with("<svg "));
        assert!(!node.structure_sha256.is_empty());

        let structure = biofig_mol3d::parse_pdb(&pdb, "GPCR").unwrap();
        let png = bake_mol3d_png_bytes(&structure, &config, 256).expect("bake 3d png");
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
    }

    #[test]
    fn exports_valid_hybrid_ooxml_pptx_with_editable_text_tables_and_svg_artwork() {
        use std::io::{Cursor, Read};

        let deck = biofig_core::build_slide_deck_document(biofig_core::SlideAspectRatio::Widescreen16x9);
        let pptx = export_pptx_bytes(&deck, 150).expect("pptx export");
        assert!(pptx.starts_with(b"PK\x03\x04"));

        let mut archive = zip::ZipArchive::new(Cursor::new(pptx)).expect("valid zip archive");
        let mut slide1_xml = String::new();
        archive
            .by_name("ppt/slides/slide1.xml")
            .unwrap()
            .read_to_string(&mut slide1_xml)
            .unwrap();
        assert!(slide1_xml.contains("Allosteric GPCR Modulation"));
        assert!(slide1_xml.contains("baseline=\"30000\""));

        let mut slide2_xml = String::new();
        archive
            .by_name("ppt/slides/slide2.xml")
            .unwrap()
            .read_to_string(&mut slide2_xml)
            .unwrap();
        assert!(slide2_xml.contains("asvg:svgBlip"));
        assert!(slide2_xml.contains("<p:cxnSp>"));

        let mut slide3_xml = String::new();
        archive
            .by_name("ppt/slides/slide3.xml")
            .unwrap()
            .read_to_string(&mut slide3_xml)
            .unwrap();
        assert!(slide3_xml.contains("<a:tbl>"));
        assert!(slide3_xml.contains("Vehicle Control"));

        let mut notes1_xml = String::new();
        archive
            .by_name("ppt/notesSlides/notesSlide1.xml")
            .unwrap()
            .read_to_string(&mut notes1_xml)
            .unwrap();
        assert!(notes1_xml.contains("GPCR allosteric modulation"));

        assert!(archive.by_name("ppt/media/artwork2.svg").is_ok());
        assert!(archive.by_name("ppt/media/artwork2.png").is_ok());
    }

    #[test]
    fn builds_normalized_fts5_icon_pack_and_filters_copyleft() {
        let tmp = std::env::temp_dir().join("sciplate_pack_builder_test");
        let _ = std::fs::remove_dir_all(&tmp);
        let bioicons_dir = tmp.join("bioicons");
        let svg_dir = bioicons_dir
            .join("static")
            .join("icons")
            .join("cc-by-3.0")
            .join("Cell_lines")
            .join("Servier");
        let sa_dir = bioicons_dir
            .join("static")
            .join("icons")
            .join("cc-by-sa-4.0")
            .join("Misc")
            .join("Other");
        std::fs::create_dir_all(&svg_dir).unwrap();
        std::fs::create_dir_all(&sa_dir).unwrap();

        let sample_svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 40 40\"><circle cx=\"20\" cy=\"20\" r=\"12\" fill=\"#e76f51\"/></svg>";
        std::fs::write(svg_dir.join("T_cell.svg"), sample_svg).unwrap();
        std::fs::write(sa_dir.join("Blocked.svg"), sample_svg).unwrap();
        std::fs::write(
            bioicons_dir.join("static").join("icons.json"),
            r#"[
                {"name":"T_cell","category":"Cell_lines","license":"cc-by-3.0","author":"Servier"},
                {"name":"Blocked","category":"Misc","license":"cc-by-sa-4.0","author":"Other"}
            ]"#,
        )
        .unwrap();

        let nih_dir = tmp.join("nih-bioart");
        let scidraw_dir = tmp.join("scidraw");
        std::fs::create_dir_all(&nih_dir).unwrap();
        std::fs::create_dir_all(&scidraw_dir).unwrap();

        let nih_svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 40 40\"><rect x=\"4\" y=\"4\" width=\"32\" height=\"32\" fill=\"#2a9d8f\"/></svg>";
        let scidraw_svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 40 40\"><polygon points=\"20,4 36,36 4,36\" fill=\"#457b9d\"/></svg>";
        std::fs::write(nih_dir.join("actin_filament.svg"), nih_svg).unwrap();
        std::fs::write(
            nih_dir.join("metadata.json"),
            r#"[{"file":"actin_filament.svg","name":"Actin Filament","category":"Cell Biology","bioart_id":"8"}]"#,
        )
        .unwrap();
        std::fs::write(scidraw_dir.join("pipettor.svg"), scidraw_svg).unwrap();
        std::fs::write(
            scidraw_dir.join("metadata.json"),
            r#"[{"file":"pipettor.svg","name":"Repeating Pipettor","category":"Lab Equipment","author":"SciDraw Author","doi":"10.5281/zenodo.3926085","spdx":"CC-BY-4.0"}]"#,
        )
        .unwrap();

        let db_path = tmp.join("pack.sqlite");
        let web_path = tmp.join("web_icons.json");
        let report_path = tmp.join("report.json");

        let mut cfg = PackBuildConfig::with_defaults();
        cfg.bioicons_dir = Some(bioicons_dir);
        cfg.nih_bioart_dir = Some(nih_dir);
        cfg.scidraw_dir = Some(scidraw_dir);
        let report =
            build_open_icon_pack(&cfg, &db_path, Some(&web_path), Some(&report_path)).unwrap();

        assert_eq!(report.total_discovered, 4);
        assert_eq!(report.indexed_count, 3);
        assert_eq!(report.skipped_license, 1);
        assert_eq!(report.by_source.get("NIH BioArt Source"), Some(&1));
        assert_eq!(report.by_source.get("SciDraw"), Some(&1));
        assert!(web_path.exists());
        assert!(report_path.exists());

        let reg = IconRegistry::open_file(&db_path).unwrap();
        assert_eq!(reg.count().unwrap(), 3);
        let hits = reg.search("Servier", LicensePolicy::CcBySafe, 5).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].spdx, "CC-BY-3.0");
        let nih_hits = reg.search("Actin", LicensePolicy::Cc0Only, 5).unwrap();
        assert_eq!(nih_hits.len(), 1);
        assert_eq!(nih_hits[0].spdx, "CC0-1.0");
        let sd_hits = reg.search("Pipettor", LicensePolicy::CcBySafe, 5).unwrap();
        assert_eq!(sd_hits.len(), 1);
        assert_eq!(sd_hits[0].spdx, "CC-BY-4.0");

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
