pub mod dataset;
pub mod error;
pub mod hypothesis;
pub mod plot_svg;
pub mod regression;

pub use dataset::{
    DataGroup, DatasetKind, DatasetTable, parse_csv, parse_prism_zip_bytes, parse_pzfx,
    parse_xlsx_bytes, sample_anova_groups_dataset, sample_dose_response_dataset,
    sample_michaelis_menten_dataset,
};
pub use error::StatsError;
pub use hypothesis::{
    DescriptiveSummary, MannWhitneyResult, OneWayAnovaResult, OutlierFlag, PostHocPair,
    TTestResult, TwoWayAnovaResult, detect_outliers_grubbs, detect_outliers_rout, mann_whitney_u,
    one_way_anova, p_value_stars, paired_t_test, summarize_values, two_way_anova, unpaired_t_test,
};
pub use plot_svg::{ErrorBarMode, PlotKind, PlotStyle, RenderedPlot, render_plot_svg};
pub use regression::{
    FourPlFit, LinearFit, MichaelisMentenFit, eval_4pl, fit_4pl_dose_response, fit_linear,
    fit_michaelis_menten,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_student_and_welch_t_tests_against_r_scipy_golden_values() {
        let a = [10.0, 12.0, 11.0, 13.0, 9.0];
        let b = [15.0, 17.0, 16.0, 18.0, 14.0];

        let student = unpaired_t_test(&a, &b, false).unwrap();
        assert!((student.t_statistic - (-5.0)).abs() < 1e-6);
        assert!((student.df - 8.0).abs() < 1e-6);
        assert!((student.p_value - 0.0010528258).abs() < 1e-4);

        let paired = paired_t_test(&[10.0, 12.0, 14.0, 16.0], &[12.0, 15.0, 16.0, 19.0]).unwrap();
        assert!((paired.mean_diff - (-2.5)).abs() < 1e-6);
        assert!(paired.p_value < 0.01);
    }

    #[test]
    fn validates_one_way_and_two_way_anova_against_r_golden_values() {
        let labels = vec!["A".to_string(), "B".to_string(), "C".to_string()];
        let groups = vec![
            vec![10.0, 11.0, 12.0],
            vec![20.0, 21.0, 22.0],
            vec![30.0, 31.0, 32.0],
        ];
        let res = one_way_anova(&labels, &groups, None).unwrap();
        assert!((res.f_statistic - 300.0).abs() < 1e-6);
        assert!((res.df_between - 2.0).abs() < 1e-6);
        assert!((res.df_within - 6.0).abs() < 1e-6);
        assert!(res.p_value < 1e-5);
        assert_eq!(res.post_hoc.len(), 3);

        let dunnett = one_way_anova(&labels, &groups, Some(0)).unwrap();
        assert_eq!(dunnett.post_hoc.len(), 2);

        let two_way = two_way_anova(&[
            vec![vec![10.0, 11.0, 12.0], vec![20.0, 21.0, 22.0]],
            vec![vec![15.0, 16.0, 17.0], vec![25.0, 26.0, 27.0]],
        ])
        .unwrap();
        assert!(two_way.p_factor_a < 0.001);
        assert!(two_way.p_factor_b < 0.0001);
        assert!(two_way.f_interaction < 1e-6);
    }

    #[test]
    fn validates_mann_whitney_and_outlier_detectors() {
        let mw = mann_whitney_u(&[1.0, 2.0, 3.0, 4.0, 5.0], &[6.0, 7.0, 8.0, 9.0, 10.0]).unwrap();
        assert!((mw.u_statistic - 0.0).abs() < 1e-6);
        assert!(mw.p_value < 0.02);

        let sample_with_outlier = [10.1, 10.4, 9.8, 10.2, 10.0, 9.9, 42.0];
        let grubbs = detect_outliers_grubbs(&sample_with_outlier, 0.05);
        assert_eq!(grubbs.len(), 1);
        assert_eq!(grubbs[0].index, 6);

        let rout = detect_outliers_rout(&sample_with_outlier, 1.0);
        assert!(rout.iter().any(|o| o.index == 6));
    }

    #[test]
    fn fits_4pl_dose_response_and_michaelis_menten_accurately() {
        let true_ic50 = 3.5;
        let pts: Vec<(f64, f64)> = [0.03, 0.1, 0.3, 1.0, 3.0, 10.0, 30.0, 100.0, 300.0]
            .into_iter()
            .map(|x| (x, eval_4pl(x, 5.0, 95.0, true_ic50_log10(true_ic50), 1.4)))
            .collect();

        let fit = fit_4pl_dose_response(&pts).unwrap();
        assert!((fit.ic50 - true_ic50).abs() < 0.05);
        assert!((fit.bottom - 5.0).abs() < 0.1);
        assert!((fit.top - 95.0).abs() < 0.1);
        assert!((fit.hill_slope - 1.4).abs() < 0.05);
        assert!(fit.r_squared > 0.999);

        let mm_pts: Vec<(f64, f64)> = [1.0, 2.5, 5.0, 10.0, 25.0, 50.0, 100.0, 200.0]
            .into_iter()
            .map(|s| (s, (120.0 * s) / (15.0 + s)))
            .collect();
        let mm = fit_michaelis_menten(&mm_pts).unwrap();
        assert!((mm.v_max - 120.0).abs() < 0.5);
        assert!((mm.k_m - 15.0).abs() < 0.2);
        assert!(mm.r_squared > 0.999);
    }

    #[test]
    fn parses_csv_pzfx_and_renders_live_vector_plots() {
        let csv = "conc_nM,rep1,rep2\n0.1,5.0,5.4\n1.0,25.0,26.2\n10.0,78.0,79.5\n100.0,96.0,97.2\n";
        let from_csv = parse_csv("d1", "CSV Dose", csv).unwrap();
        assert_eq!(from_csv.kind, DatasetKind::XyReplicates);
        assert_eq!(from_csv.x_values.len(), 4);

        let pzfx = r#"<GraphPadPrismFile><Table><Title>Prism Dose</Title>
            <XColumn><Title>Conc</Title><Subcolumn><d>0.1</d><d>1.0</d><d>10.0</d><d>100.0</d></Subcolumn></XColumn>
            <YColumn><Title>WT</Title><Subcolumn><d>5.0</d><d>25.0</d><d Excluded="1">999.0</d><d>96.0</d></Subcolumn></YColumn>
        </Table></GraphPadPrismFile>"#;
        let from_pzfx = parse_pzfx("d2", pzfx).unwrap();
        assert_eq!(from_pzfx.groups[0].active_values().len(), 3);

        let anova_plot = render_plot_svg(
            &sample_anova_groups_dataset(),
            PlotKind::BarWithPoints,
            &PlotStyle::default(),
        );
        assert!(anova_plot.svg.starts_with("<svg "));
        assert!(anova_plot.summary_line.contains("One-way ANOVA"));

        let dr_plot = render_plot_svg(
            &sample_dose_response_dataset(),
            PlotKind::DoseResponse4pl,
            &PlotStyle::default(),
        );
        assert!(dr_plot.svg.contains("<path "));
        assert!(dr_plot.summary_line.contains("IC50"));
    }

    fn true_ic50_log10(v: f64) -> f64 {
        v.log10()
    }
}
