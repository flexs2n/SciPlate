pub mod bilayer;
pub mod curve;
pub mod units;

pub use bilayer::{
    BilayerGeometry, BilayerStyle, ExclusionInterval, ExplodedLipid, Leaflet, LipidInstance,
    MembraneNode, MembraneRenderPack, ProteinKind, SceneRenderPack, SceneState, SnapConfig,
    TransmembraneProtein, generate_bilayer, merge_exclusion_intervals,
};
pub use curve::{ArcLengthIndex, BezierPath, CubicSegment, CurveProjection, CurveSample};
pub use units::{PX_PER_MM, PointMm, Vec2Mm};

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
}
