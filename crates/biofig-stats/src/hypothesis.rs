use std::collections::BTreeSet;
use std::f64::consts::{PI, SQRT_2};

use serde::{Deserialize, Serialize};
use statrs::distribution::{ChiSquared, ContinuousCDF, FisherSnedecor, Normal, StudentsT};
use statrs::function::erf::erfc;
use statrs::function::gamma::ln_gamma;

use crate::error::StatsError;

const GL16_HALF_NODES: [f64; 8] = [
    0.09501250983763744,
    0.2816035507792589,
    0.45801677765722737,
    0.6178762444026438,
    0.755404408355003,
    0.8656312023878318,
    0.9445750230732326,
    0.9894009349916499,
];

const GL16_HALF_WEIGHTS: [f64; 8] = [
    0.1894506104550685,
    0.18260341504492358,
    0.16915651939500254,
    0.14959598881657674,
    0.12462897125553388,
    0.09515851168249279,
    0.062253523938647894,
    0.027152459411754096,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PostHocMethod {
    TukeyHsd,
    Dunnett { control_index: usize },
    Sidak,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DescriptiveSummary {
    pub n: usize,
    pub mean: f64,
    pub sd: f64,
    pub sem: f64,
    pub median: f64,
    pub q1: f64,
    pub q3: f64,
    pub iqr: f64,
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutlierFlag {
    pub index: usize,
    pub value: f64,
    pub score: f64,
    pub method: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TTestResult {
    pub test_name: String,
    pub t_statistic: f64,
    pub df: f64,
    pub p_value: f64,
    pub stars: String,
    pub mean_diff: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MannWhitneyResult {
    pub u_statistic: f64,
    pub z_score: f64,
    pub p_value: f64,
    pub stars: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PostHocPair {
    pub group_a: usize,
    pub group_b: usize,
    pub label_a: String,
    pub label_b: String,
    pub mean_diff: f64,
    pub p_value: f64,
    pub stars: String,
    pub method: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OneWayAnovaResult {
    pub f_statistic: f64,
    pub df_between: f64,
    pub df_within: f64,
    pub p_value: f64,
    pub stars: String,
    pub post_hoc: Vec<PostHocPair>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TwoWayAnovaResult {
    pub f_factor_a: f64,
    pub p_factor_a: f64,
    pub f_factor_b: f64,
    pub p_factor_b: f64,
    pub f_interaction: f64,
    pub p_interaction: f64,
}

pub fn p_value_stars(p: f64) -> &'static str {
    if p < 0.0001 {
        "****"
    } else if p < 0.001 {
        "***"
    } else if p < 0.01 {
        "**"
    } else if p < 0.05 {
        "*"
    } else {
        "ns"
    }
}

pub fn summarize_values(values: &[f64]) -> Result<DescriptiveSummary, StatsError> {
    let mut clean: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if clean.is_empty() {
        return Err(StatsError::InsufficientData("empty sample".to_string()));
    }
    clean.sort_by(|a, b| a.total_cmp(b));
    let n = clean.len();
    let mean = clean.iter().sum::<f64>() / n as f64;
    let variance = if n > 1 {
        clean.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1) as f64
    } else {
        0.0
    };
    let sd = variance.sqrt();
    let sem = sd / (n as f64).sqrt();
    let median = percentile_sorted(&clean, 0.5);
    let q1 = percentile_sorted(&clean, 0.25);
    let q3 = percentile_sorted(&clean, 0.75);

    Ok(DescriptiveSummary {
        n,
        mean,
        sd,
        sem,
        median,
        q1,
        q3,
        iqr: q3 - q1,
        min: clean[0],
        max: clean[n - 1],
    })
}

pub fn detect_outliers_grubbs(values: &[f64], alpha: f64) -> Vec<OutlierFlag> {
    let n = values.len();
    if n < 3 {
        return Vec::new();
    }
    let Ok(summary) = summarize_values(values) else {
        return Vec::new();
    };
    if summary.sd <= 1e-12 {
        return Vec::new();
    }

    let (max_idx, max_val, max_g) = values
        .iter()
        .enumerate()
        .map(|(i, &v)| (i, v, (v - summary.mean).abs() / summary.sd))
        .max_by(|a, b| a.2.total_cmp(&b.2))
        .unwrap();

    let df = (n - 2) as f64;
    let Ok(t_dist) = StudentsT::new(0.0, 1.0, df) else {
        return Vec::new();
    };
    let t_crit = t_dist.inverse_cdf(1.0 - alpha / (2.0 * n as f64));
    let nf = n as f64;
    let g_crit = ((nf - 1.0) / nf.sqrt()) * (t_crit * t_crit / (df + t_crit * t_crit)).sqrt();

    if max_g > g_crit {
        vec![OutlierFlag {
            index: max_idx,
            value: max_val,
            score: max_g,
            method: "Grubbs".to_string(),
        }]
    } else {
        Vec::new()
    }
}

pub fn detect_outliers_rout(values: &[f64], q_percent: f64) -> Vec<OutlierFlag> {
    let n = values.len();
    if n < 4 {
        return Vec::new();
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let median = percentile_sorted(&sorted, 0.5);
    let mut abs_devs: Vec<f64> = values.iter().map(|v| (v - median).abs()).collect();
    abs_devs.sort_by(|a, b| a.total_cmp(b));
    let rsdr = (percentile_sorted(&abs_devs, 0.6827) * 1.4826).max(1e-9);

    let Ok(t_dist) = StudentsT::new(0.0, 1.0, (n - 1) as f64) else {
        return Vec::new();
    };

    let mut scored: Vec<(usize, f64, f64, f64)> = values
        .iter()
        .enumerate()
        .map(|(idx, &v)| {
            let t_val = (v - median).abs() / rsdr;
            let p_val = (2.0 * (1.0 - t_dist.cdf(t_val))).clamp(0.0, 1.0);
            (idx, v, t_val, p_val)
        })
        .collect();
    scored.sort_by(|a, b| a.3.total_cmp(&b.3));

    let q = (q_percent / 100.0).clamp(0.0001, 0.25);
    let mut cutoff = None;
    for (rank_zero, item) in scored.iter().enumerate() {
        let rank = (rank_zero + 1) as f64;
        if item.3 <= (rank / n as f64) * q {
            cutoff = Some(rank_zero);
        }
    }

    match cutoff {
        Some(last_idx) => scored[..=last_idx]
            .iter()
            .map(|&(index, value, score, _)| OutlierFlag {
                index,
                value,
                score,
                method: format!("ROUT (Q={:.1}%)", q_percent),
            })
            .collect(),
        None => Vec::new(),
    }
}

pub fn unpaired_t_test(a: &[f64], b: &[f64], welch: bool) -> Result<TTestResult, StatsError> {
    if a.len() < 2 || b.len() < 2 {
        return Err(StatsError::InsufficientData(
            "t-test requires at least 2 observations per group".to_string(),
        ));
    }
    let sa = summarize_values(a)?;
    let sb = summarize_values(b)?;
    let na = sa.n as f64;
    let nb = sb.n as f64;
    let va = sa.sd * sa.sd;
    let vb = sb.sd * sb.sd;
    let mean_diff = sa.mean - sb.mean;

    let (t_stat, df) = if welch {
        let se = (va / na + vb / nb).sqrt().max(1e-12);
        let num = (va / na + vb / nb).powi(2);
        let den = (va / na).powi(2) / (na - 1.0) + (vb / nb).powi(2) / (nb - 1.0);
        (mean_diff / se, (num / den.max(1e-12)).max(1.0))
    } else {
        let df_val = na + nb - 2.0;
        let sp2 = (((na - 1.0) * va + (nb - 1.0) * vb) / df_val).max(1e-12);
        let se = (sp2 * (1.0 / na + 1.0 / nb)).sqrt();
        (mean_diff / se, df_val)
    };

    let t_dist = StudentsT::new(0.0, 1.0, df)
        .map_err(|e| StatsError::InsufficientData(e.to_string()))?;
    let p_value = (2.0 * (1.0 - t_dist.cdf(t_stat.abs()))).clamp(0.0, 1.0);

    Ok(TTestResult {
        test_name: if welch {
            "Welch's unpaired t-test".to_string()
        } else {
            "Student's unpaired t-test".to_string()
        },
        t_statistic: t_stat,
        df,
        p_value,
        stars: p_value_stars(p_value).to_string(),
        mean_diff,
    })
}

pub fn paired_t_test(a: &[f64], b: &[f64]) -> Result<TTestResult, StatsError> {
    let n = a.len().min(b.len());
    if n < 2 {
        return Err(StatsError::InsufficientData(
            "paired t-test requires at least 2 pairs".to_string(),
        ));
    }
    let diffs: Vec<f64> = a.iter().zip(b.iter()).map(|(x, y)| x - y).collect();
    let summary = summarize_values(&diffs)?;
    let df = (n - 1) as f64;
    let t_stat = summary.mean / summary.sem.max(1e-12);
    let t_dist = StudentsT::new(0.0, 1.0, df)
        .map_err(|e| StatsError::InsufficientData(e.to_string()))?;
    let p_value = (2.0 * (1.0 - t_dist.cdf(t_stat.abs()))).clamp(0.0, 1.0);

    Ok(TTestResult {
        test_name: "Paired t-test".to_string(),
        t_statistic: t_stat,
        df,
        p_value,
        stars: p_value_stars(p_value).to_string(),
        mean_diff: summary.mean,
    })
}

pub fn mann_whitney_u(a: &[f64], b: &[f64]) -> Result<MannWhitneyResult, StatsError> {
    if a.is_empty() || b.is_empty() {
        return Err(StatsError::InsufficientData(
            "Mann-Whitney requires non-empty groups".to_string(),
        ));
    }
    let na = a.len() as f64;
    let nb = b.len() as f64;
    let n_total = na + nb;

    let mut tagged: Vec<(f64, bool)> = a
        .iter()
        .map(|&v| (v, true))
        .chain(b.iter().map(|&v| (v, false)))
        .collect();
    tagged.sort_by(|x, y| x.0.total_cmp(&y.0));

    let mut rank_sum_a = 0.0;
    let mut tie_term = 0.0;
    let mut i = 0;
    while i < tagged.len() {
        let mut j = i + 1;
        while j < tagged.len() && (tagged[j].0 - tagged[i].0).abs() <= 1e-12 {
            j += 1;
        }
        let avg_rank = 0.5 * ((i + 1) + j) as f64;
        let tie_count = (j - i) as f64;
        if tie_count > 1.0 {
            tie_term += tie_count.powi(3) - tie_count;
        }
        for item in &tagged[i..j] {
            if item.1 {
                rank_sum_a += avg_rank;
            }
        }
        i = j;
    }

    let u1 = rank_sum_a - na * (na + 1.0) * 0.5;
    let u2 = na * nb - u1;
    let u_stat = u1.min(u2);
    let mean_u = na * nb * 0.5;
    let var_u = (na * nb / 12.0) * ((n_total + 1.0) - tie_term / (n_total * (n_total - 1.0)).max(1.0));
    let sigma_u = var_u.max(1e-12).sqrt();
    let z_score = ((u1 - mean_u).abs() - 0.5).max(0.0) / sigma_u;

    let normal = Normal::new(0.0, 1.0).unwrap();
    let p_value = (2.0 * (1.0 - normal.cdf(z_score))).clamp(0.0, 1.0);

    Ok(MannWhitneyResult {
        u_statistic: u_stat,
        z_score,
        p_value,
        stars: p_value_stars(p_value).to_string(),
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WilcoxonSignedRankResult {
    pub w_statistic: f64,
    pub z_score: f64,
    pub p_value: f64,
    pub stars: String,
}

pub fn wilcoxon_signed_rank(a: &[f64], b: &[f64]) -> Result<WilcoxonSignedRankResult, StatsError> {
    let n_pairs = a.len().min(b.len());
    if n_pairs < 3 {
        return Err(StatsError::InsufficientData(
            "Wilcoxon signed-rank requires at least 3 paired observations".to_string(),
        ));
    }
    let mut diffs: Vec<(f64, bool)> = (0..n_pairs)
        .map(|i| a[i] - b[i])
        .filter(|d| d.abs() > 1e-12)
        .map(|d| (d.abs(), d > 0.0))
        .collect();
    let n = diffs.len();
    if n == 0 {
        return Ok(WilcoxonSignedRankResult {
            w_statistic: 0.0,
            z_score: 0.0,
            p_value: 1.0,
            stars: "ns".to_string(),
        });
    }

    diffs.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut w_plus = 0.0;
    let mut w_minus = 0.0;
    let mut tie_term = 0.0;
    let mut i = 0;
    while i < n {
        let mut j = i + 1;
        while j < n && (diffs[j].0 - diffs[i].0).abs() <= 1e-12 {
            j += 1;
        }
        let tie_len = (j - i) as f64;
        if tie_len > 1.0 {
            tie_term += tie_len.powi(3) - tie_len;
        }
        let avg_rank = 0.5 * ((i + 1) as f64 + j as f64);
        for item in &diffs[i..j] {
            if item.1 {
                w_plus += avg_rank;
            } else {
                w_minus += avg_rank;
            }
        }
        i = j;
    }

    let nf = n as f64;
    let w_stat = w_plus.min(w_minus);
    let mean_w = nf * (nf + 1.0) * 0.25;
    let var_w = (nf * (nf + 1.0) * (2.0 * nf + 1.0) / 24.0) - (tie_term / 48.0);
    let sigma_w = var_w.max(1e-12).sqrt();
    let z_score = ((w_plus - mean_w).abs() - 0.5).max(0.0) / sigma_w;
    let normal = Normal::new(0.0, 1.0).unwrap();
    let p_value = (2.0 * (1.0 - normal.cdf(z_score))).clamp(0.0, 1.0);

    Ok(WilcoxonSignedRankResult {
        w_statistic: w_stat,
        z_score,
        p_value,
        stars: p_value_stars(p_value).to_string(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SurvivalObservation {
    pub time: f64,
    pub event: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KaplanMeierPoint {
    pub time: f64,
    pub survival: f64,
    pub at_risk: usize,
    pub events: usize,
    pub censored: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KaplanMeierCurve {
    pub label: String,
    pub points: Vec<KaplanMeierPoint>,
    pub median_survival: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogRankResult {
    pub chi_squared: f64,
    pub df: f64,
    pub p_value: f64,
    pub stars: String,
    pub curves: Vec<KaplanMeierCurve>,
}

pub fn kaplan_meier_curve(
    label: &str,
    obs: &[SurvivalObservation],
) -> Result<KaplanMeierCurve, StatsError> {
    if obs.is_empty() {
        return Err(StatsError::InsufficientData(
            "Kaplan-Meier curve requires at least 1 observation".to_string(),
        ));
    }
    let mut sorted = obs.to_vec();
    sorted.sort_by(|a, b| a.time.total_cmp(&b.time));

    let mut points = vec![KaplanMeierPoint {
        time: 0.0,
        survival: 1.0,
        at_risk: sorted.len(),
        events: 0,
        censored: 0,
    }];
    let mut at_risk = sorted.len();
    let mut survival = 1.0;
    let mut median_survival = None;

    let mut i = 0;
    while i < sorted.len() {
        let t = sorted[i].time;
        let mut events = 0usize;
        let mut censored = 0usize;
        let mut j = i;
        while j < sorted.len() && (sorted[j].time - t).abs() <= 1e-9 {
            if sorted[j].event {
                events += 1;
            } else {
                censored += 1;
            }
            j += 1;
        }
        if events > 0 && at_risk > 0 {
            survival *= 1.0 - (events as f64 / at_risk as f64);
            if median_survival.is_none() && survival <= 0.5 + 1e-12 {
                median_survival = Some(t);
            }
        }
        points.push(KaplanMeierPoint {
            time: t,
            survival: survival.clamp(0.0, 1.0),
            at_risk,
            events,
            censored,
        });
        at_risk = at_risk.saturating_sub(events + censored);
        i = j;
    }

    Ok(KaplanMeierCurve {
        label: label.to_string(),
        points,
        median_survival,
    })
}

pub fn log_rank_test(groups: &[(&str, Vec<SurvivalObservation>)]) -> Result<LogRankResult, StatsError> {
    if groups.is_empty() {
        return Err(StatsError::InsufficientData(
            "log-rank test requires survival groups".to_string(),
        ));
    }
    let mut curves = Vec::with_capacity(groups.len());
    for (label, obs) in groups {
        curves.push(kaplan_meier_curve(label, obs)?);
    }

    if groups.len() < 2 {
        return Ok(LogRankResult {
            chi_squared: 0.0,
            df: 0.0,
            p_value: 1.0,
            stars: "ns".to_string(),
            curves,
        });
    }

    let mut event_times_bits: BTreeSet<u64> = BTreeSet::new();
    for (_, obs) in groups {
        for o in obs {
            if o.event && o.time.is_finite() {
                event_times_bits.insert((o.time * 1e6).round() as u64);
            }
        }
    }
    let event_times: Vec<f64> = event_times_bits
        .into_iter()
        .map(|b| b as f64 / 1e6)
        .collect();

    let k = groups.len();
    let mut observed = vec![0.0; k];
    let mut expected = vec![0.0; k];
    let mut var_g0 = 0.0;

    for t in event_times {
        let mut n_at_risk = vec![0usize; k];
        let mut d_events = vec![0usize; k];
        for (g_idx, (_, obs)) in groups.iter().enumerate() {
            for o in obs {
                if o.time >= t - 1e-6 {
                    n_at_risk[g_idx] += 1;
                }
                if o.event && (o.time - t).abs() <= 1e-6 {
                    d_events[g_idx] += 1;
                }
            }
        }
        let n_tot: usize = n_at_risk.iter().sum();
        let d_tot: usize = d_events.iter().sum();
        if n_tot == 0 || d_tot == 0 {
            continue;
        }
        let nf = n_tot as f64;
        let df = d_tot as f64;
        for g_idx in 0..k {
            observed[g_idx] += d_events[g_idx] as f64;
            expected[g_idx] += df * (n_at_risk[g_idx] as f64 / nf);
        }
        if k == 2 && n_tot > 1 {
            let n0 = n_at_risk[0] as f64;
            let n1 = n_at_risk[1] as f64;
            var_g0 += (n0 * n1 * df * (nf - df)) / (nf * nf * (nf - 1.0));
        }
    }

    let chi_squared = if k == 2 {
        if var_g0 > 1e-12 {
            (observed[0] - expected[0]).powi(2) / var_g0
        } else {
            0.0
        }
    } else {
        (0..k)
            .map(|g| {
                if expected[g] > 1e-12 {
                    (observed[g] - expected[g]).powi(2) / expected[g]
                } else {
                    0.0
                }
            })
            .sum()
    };

    let df = (k - 1) as f64;
    let chi_dist = ChiSquared::new(df).map_err(|e| StatsError::InsufficientData(e.to_string()))?;
    let p_value = (1.0 - chi_dist.cdf(chi_squared)).clamp(0.0, 1.0);

    Ok(LogRankResult {
        chi_squared,
        df,
        p_value,
        stars: p_value_stars(p_value).to_string(),
        curves,
    })
}

pub fn one_way_anova(
    labels: &[String],
    groups: &[Vec<f64>],
    dunnett_control_idx: Option<usize>,
) -> Result<OneWayAnovaResult, StatsError> {
    let method = match dunnett_control_idx {
        Some(control_index) => PostHocMethod::Dunnett { control_index },
        None => PostHocMethod::TukeyHsd,
    };
    one_way_anova_with_method(labels, groups, method)
}

pub fn one_way_anova_with_method(
    labels: &[String],
    groups: &[Vec<f64>],
    method: PostHocMethod,
) -> Result<OneWayAnovaResult, StatsError> {
    let k = groups.len();
    if k < 2 {
        return Err(StatsError::InsufficientData(
            "one-way ANOVA requires at least 2 groups".to_string(),
        ));
    }
    let total_n: usize = groups.iter().map(Vec::len).sum();
    if total_n <= k {
        return Err(StatsError::InsufficientData(
            "insufficient replicates for within-group variance".to_string(),
        ));
    }

    let grand_mean = groups.iter().flatten().sum::<f64>() / total_n as f64;
    let mut ss_between = 0.0;
    let mut ss_within = 0.0;
    let mut means = Vec::with_capacity(k);

    for g in groups {
        if g.is_empty() {
            return Err(StatsError::InsufficientData("empty ANOVA group".to_string()));
        }
        let m = g.iter().sum::<f64>() / g.len() as f64;
        means.push(m);
        ss_between += g.len() as f64 * (m - grand_mean).powi(2);
        ss_within += g.iter().map(|v| (v - m).powi(2)).sum::<f64>();
    }

    let df_between = (k - 1) as f64;
    let df_within = (total_n - k) as f64;
    let ms_between = ss_between / df_between;
    let ms_within = (ss_within / df_within).max(1e-12);
    let f_stat = ms_between / ms_within;

    let f_dist = FisherSnedecor::new(df_between, df_within)
        .map_err(|e| StatsError::InsufficientData(e.to_string()))?;
    let p_value = (1.0 - f_dist.cdf(f_stat)).clamp(0.0, 1.0);

    let mut post_hoc = Vec::new();

    match method {
        PostHocMethod::Dunnett { control_index } => {
            let ctrl = control_index.min(k - 1);
            let n_ctrl = groups[ctrl].len() as f64;
            let lambdas: Vec<f64> = (0..k)
                .filter(|&j| j != ctrl)
                .map(|j| {
                    let nj = groups[j].len() as f64;
                    (nj / (nj + n_ctrl)).sqrt()
                })
                .collect();

            for j in 0..k {
                if j == ctrl {
                    continue;
                }
                let diff = means[j] - means[ctrl];
                let se = (ms_within * (1.0 / groups[j].len() as f64 + 1.0 / n_ctrl)).sqrt();
                let d_stat = (diff / se).abs();
                let adj_p =
                    (1.0 - dunnett_two_sided_cdf(d_stat, &lambdas, df_within)).clamp(0.0, 1.0);
                post_hoc.push(PostHocPair {
                    group_a: ctrl,
                    group_b: j,
                    label_a: labels.get(ctrl).cloned().unwrap_or_default(),
                    label_b: labels.get(j).cloned().unwrap_or_default(),
                    mean_diff: diff,
                    p_value: adj_p,
                    stars: p_value_stars(adj_p).to_string(),
                    method: "Dunnett".to_string(),
                });
            }
        }
        PostHocMethod::TukeyHsd => {
            for i in 0..k {
                for j in (i + 1)..k {
                    let diff = means[j] - means[i];
                    let se = (0.5
                        * ms_within
                        * (1.0 / groups[i].len() as f64 + 1.0 / groups[j].len() as f64))
                        .sqrt();
                    let q_stat = (diff / se).abs();
                    let adj_p =
                        (1.0 - studentized_range_cdf(q_stat, k, df_within)).clamp(0.0, 1.0);
                    post_hoc.push(PostHocPair {
                        group_a: i,
                        group_b: j,
                        label_a: labels.get(i).cloned().unwrap_or_default(),
                        label_b: labels.get(j).cloned().unwrap_or_default(),
                        mean_diff: diff,
                        p_value: adj_p,
                        stars: p_value_stars(adj_p).to_string(),
                        method: "Tukey HSD".to_string(),
                    });
                }
            }
        }
        PostHocMethod::Sidak => {
            let t_dist = StudentsT::new(0.0, 1.0, df_within)
                .map_err(|e| StatsError::InsufficientData(e.to_string()))?;
            let num_pairs = (k * (k - 1) / 2) as f64;
            for i in 0..k {
                for j in (i + 1)..k {
                    let diff = means[j] - means[i];
                    let se = (ms_within
                        * (1.0 / groups[i].len() as f64 + 1.0 / groups[j].len() as f64))
                        .sqrt();
                    let raw_p = (2.0 * (1.0 - t_dist.cdf((diff / se).abs()))).clamp(0.0, 1.0);
                    let adj_p = (1.0 - (1.0 - raw_p).powf(num_pairs)).clamp(0.0, 1.0);
                    post_hoc.push(PostHocPair {
                        group_a: i,
                        group_b: j,
                        label_a: labels.get(i).cloned().unwrap_or_default(),
                        label_b: labels.get(j).cloned().unwrap_or_default(),
                        mean_diff: diff,
                        p_value: adj_p,
                        stars: p_value_stars(adj_p).to_string(),
                        method: "Šidák".to_string(),
                    });
                }
            }
        }
    }

    Ok(OneWayAnovaResult {
        f_statistic: f_stat,
        df_between,
        df_within,
        p_value,
        stars: p_value_stars(p_value).to_string(),
        post_hoc,
    })
}

pub fn studentized_range_cdf(q: f64, k: usize, df: f64) -> f64 {
    if q <= 0.0 || k < 2 || df <= 0.0 {
        return 0.0;
    }
    let normal_range_cdf = |w: f64| -> f64 {
        let kf = k as f64;
        let z_lo = -8.0 - 0.5 * w.min(12.0);
        let z_hi = 8.0;
        let integral = integrate_composite_gl16(z_lo, z_hi, 4, |z| {
            let diff = (std_normal_cdf(z + w) - std_normal_cdf(z)).clamp(0.0, 1.0);
            std_normal_pdf(z) * diff.powi((k - 1) as i32)
        });
        (kf * integral).clamp(0.0, 1.0)
    };

    if df > 5000.0 {
        return normal_range_cdf(q);
    }

    integrate_over_chi_scale(df, |s| normal_range_cdf(q * s)).clamp(0.0, 1.0)
}

pub fn dunnett_two_sided_cdf(d: f64, lambdas: &[f64], df: f64) -> f64 {
    if d <= 0.0 || lambdas.is_empty() || df <= 0.0 {
        return 0.0;
    }
    let inner = |ds: f64| -> f64 {
        integrate_composite_gl16(-8.5, 8.5, 4, |z| {
            let mut prod = 1.0;
            for &lam in lambdas {
                let denom = (1.0 - lam * lam).max(1e-12).sqrt();
                let hi = (lam * z + ds) / denom;
                let lo = (lam * z - ds) / denom;
                prod *= (std_normal_cdf(hi) - std_normal_cdf(lo)).clamp(0.0, 1.0);
            }
            std_normal_pdf(z) * prod
        })
        .clamp(0.0, 1.0)
    };

    if df > 5000.0 {
        return inner(d);
    }

    integrate_over_chi_scale(df, |s| inner(d * s)).clamp(0.0, 1.0)
}

fn integrate_over_chi_scale<F: Fn(f64) -> f64>(df: f64, f: F) -> f64 {
    let half_df = 0.5 * df;
    let log_norm = 2.0_f64.ln() + half_df * half_df.ln() - ln_gamma(half_df);
    let sd_s = (0.5 / df).sqrt();
    let s_min = if df <= 25.0 {
        1e-6
    } else {
        (1.0 - 7.5 * sd_s).max(1e-6)
    };
    let s_max = if df <= 4.0 {
        1.0 + 14.0 / df.sqrt()
    } else if df <= 25.0 {
        1.0 + 10.0 / df.sqrt()
    } else {
        1.0 + 8.5 * sd_s
    };

    integrate_composite_gl16(s_min, s_max, 5, |s| {
        let log_pdf = log_norm + (df - 1.0) * s.ln() - half_df * s * s;
        if log_pdf < -700.0 {
            0.0
        } else {
            log_pdf.exp() * f(s)
        }
    })
}

fn integrate_composite_gl16<F: Fn(f64) -> f64>(a: f64, b: f64, panels: usize, f: F) -> f64 {
    let n = panels.max(1);
    let step = (b - a) / n as f64;
    let mut total = 0.0;
    for p in 0..n {
        let lo = a + p as f64 * step;
        let hi = lo + step;
        let mid = 0.5 * (lo + hi);
        let half = 0.5 * (hi - lo);
        let mut sum = 0.0;
        for (&node, &weight) in GL16_HALF_NODES.iter().zip(&GL16_HALF_WEIGHTS) {
            let offset = half * node;
            sum += weight * (f(mid - offset) + f(mid + offset));
        }
        total += half * sum;
    }
    total
}

fn std_normal_pdf(z: f64) -> f64 {
    (-0.5 * z * z).exp() / (2.0 * PI).sqrt()
}

fn std_normal_cdf(z: f64) -> f64 {
    0.5 * erfc(-z / SQRT_2)
}

pub fn two_way_anova(cells: &[Vec<Vec<f64>>]) -> Result<TwoWayAnovaResult, StatsError> {
    let a_levels = cells.len();
    if a_levels < 2 || cells[0].len() < 2 {
        return Err(StatsError::InsufficientData(
            "two-way ANOVA requires at least 2x2 factorial cells".to_string(),
        ));
    }
    let b_levels = cells[0].len();
    let n_rep = cells[0][0].len();
    if n_rep < 2 {
        return Err(StatsError::InsufficientData(
            "two-way ANOVA requires at least 2 replicates per cell".to_string(),
        ));
    }

    let mut all_vals = Vec::new();
    let mut cell_means = vec![vec![0.0; b_levels]; a_levels];
    for (i, row) in cells.iter().enumerate() {
        for (j, cell) in row.iter().enumerate() {
            if cell.len() != n_rep {
                return Err(StatsError::InsufficientData(
                    "two-way ANOVA expects balanced replicate counts".to_string(),
                ));
            }
            let m = cell.iter().sum::<f64>() / n_rep as f64;
            cell_means[i][j] = m;
            all_vals.extend_from_slice(cell);
        }
    }

    let grand = all_vals.iter().sum::<f64>() / all_vals.len() as f64;
    let a_means: Vec<f64> = (0..a_levels)
        .map(|i| cell_means[i].iter().sum::<f64>() / b_levels as f64)
        .collect();
    let b_means: Vec<f64> = (0..b_levels)
        .map(|j| (0..a_levels).map(|i| cell_means[i][j]).sum::<f64>() / a_levels as f64)
        .collect();

    let ss_a = (b_levels * n_rep) as f64 * a_means.iter().map(|m| (m - grand).powi(2)).sum::<f64>();
    let ss_b = (a_levels * n_rep) as f64 * b_means.iter().map(|m| (m - grand).powi(2)).sum::<f64>();
    let mut ss_ab = 0.0;
    let mut ss_err = 0.0;
    for i in 0..a_levels {
        for j in 0..b_levels {
            ss_ab += n_rep as f64 * (cell_means[i][j] - a_means[i] - b_means[j] + grand).powi(2);
            ss_err += cells[i][j]
                .iter()
                .map(|v| (v - cell_means[i][j]).powi(2))
                .sum::<f64>();
        }
    }

    let df_a = (a_levels - 1) as f64;
    let df_b = (b_levels - 1) as f64;
    let df_ab = df_a * df_b;
    let df_err = (a_levels * b_levels * (n_rep - 1)) as f64;
    let ms_err = (ss_err / df_err).max(1e-12);

    let f_a = (ss_a / df_a) / ms_err;
    let f_b = (ss_b / df_b) / ms_err;
    let f_ab = (ss_ab / df_ab) / ms_err;

    let p_a = 1.0 - FisherSnedecor::new(df_a, df_err).unwrap().cdf(f_a);
    let p_b = 1.0 - FisherSnedecor::new(df_b, df_err).unwrap().cdf(f_b);
    let p_ab = 1.0 - FisherSnedecor::new(df_ab, df_err).unwrap().cdf(f_ab);

    Ok(TwoWayAnovaResult {
        f_factor_a: f_a,
        p_factor_a: p_a.clamp(0.0, 1.0),
        f_factor_b: f_b,
        p_factor_b: p_b.clamp(0.0, 1.0),
        f_interaction: f_ab,
        p_interaction: p_ab.clamp(0.0, 1.0),
    })
}

fn percentile_sorted(sorted: &[f64], p: f64) -> f64 {
    let n = sorted.len();
    if n == 1 {
        return sorted[0];
    }
    let pos = p * (n - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - lo as f64;
    sorted[lo] * (1.0 - frac) + sorted[hi] * frac
}
