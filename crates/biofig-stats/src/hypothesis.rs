use serde::{Deserialize, Serialize};
use statrs::distribution::{ContinuousCDF, FisherSnedecor, Normal, StudentsT};

use crate::error::StatsError;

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

pub fn one_way_anova(
    labels: &[String],
    groups: &[Vec<f64>],
    dunnett_control_idx: Option<usize>,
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

    let t_dist = StudentsT::new(0.0, 1.0, df_within)
        .map_err(|e| StatsError::InsufficientData(e.to_string()))?;
    let mut post_hoc = Vec::new();

    if let Some(ctrl) = dunnett_control_idx {
        let num_comparisons = (k - 1) as f64;
        for j in 0..k {
            if j == ctrl {
                continue;
            }
            let diff = means[j] - means[ctrl];
            let se = (ms_within * (1.0 / groups[j].len() as f64 + 1.0 / groups[ctrl].len() as f64))
                .sqrt();
            let raw_p = (2.0 * (1.0 - t_dist.cdf((diff / se).abs()))).clamp(0.0, 1.0);
            let adj_p = (1.0 - (1.0 - raw_p).powf(num_comparisons)).clamp(0.0, 1.0);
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
    } else {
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
                    method: "Tukey-Sidak".to_string(),
                });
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
