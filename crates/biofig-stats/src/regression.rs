use serde::{Deserialize, Serialize};

use crate::error::StatsError;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FourPlFit {
    pub bottom: f64,
    pub top: f64,
    pub ic50: f64,
    pub hill_slope: f64,
    pub r_squared: f64,
    pub curve_points: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MichaelisMentenFit {
    pub v_max: f64,
    pub k_m: f64,
    pub r_squared: f64,
    pub curve_points: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinearFit {
    pub slope: f64,
    pub intercept: f64,
    pub r_squared: f64,
    pub curve_points: Vec<(f64, f64)>,
}

pub fn eval_4pl(x: f64, bottom: f64, top: f64, log10_ic50: f64, hill: f64) -> f64 {
    let log_x = x.max(1e-12).log10();
    let exponent = ((log10_ic50 - log_x) * hill).clamp(-40.0, 40.0);
    bottom + (top - bottom) / (1.0 + 10.0_f64.powf(exponent))
}

pub fn fit_4pl_dose_response(points: &[(f64, f64)]) -> Result<FourPlFit, StatsError> {
    let valid: Vec<(f64, f64)> = points
        .iter()
        .copied()
        .filter(|(x, y)| *x > 0.0 && x.is_finite() && y.is_finite())
        .collect();
    if valid.len() < 4 {
        return Err(StatsError::InsufficientData(
            "4PL regression requires at least 4 positive-X points".to_string(),
        ));
    }

    let min_y = valid.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let max_y = valid.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let min_x = valid.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let max_x = valid.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let mid_log_x = 0.5 * (min_x.log10() + max_x.log10());

    let y_at_min_x = valid
        .iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|p| p.1)
        .unwrap_or(min_y);
    let y_at_max_x = valid
        .iter()
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|p| p.1)
        .unwrap_or(max_y);
    let init_hill = if y_at_max_x >= y_at_min_x { 1.0 } else { -1.0 };

    let mut params = [min_y, max_y, mid_log_x, init_hill];
    let fitted = levenberg_marquardt(
        &valid,
        &mut params,
        |x, p| eval_4pl(x, p[0], p[1], p[2], p[3]),
        120,
    );

    if !fitted.iter().all(|v| v.is_finite()) {
        return Err(StatsError::ConvergenceFailed("non-finite 4PL parameters".to_string()));
    }

    let r_squared = compute_r_squared(&valid, |x| {
        eval_4pl(x, fitted[0], fitted[1], fitted[2], fitted[3])
    });

    let lo_log = min_x.log10();
    let hi_log = max_x.log10();
    let steps = 80;
    let curve_points: Vec<(f64, f64)> = (0..=steps)
        .map(|i| {
            let lx = lo_log + (hi_log - lo_log) * (i as f64 / steps as f64);
            let x = 10.0_f64.powf(lx);
            (x, eval_4pl(x, fitted[0], fitted[1], fitted[2], fitted[3]))
        })
        .collect();

    Ok(FourPlFit {
        bottom: fitted[0],
        top: fitted[1],
        ic50: 10.0_f64.powf(fitted[2]),
        hill_slope: fitted[3],
        r_squared,
        curve_points,
    })
}

pub fn fit_michaelis_menten(points: &[(f64, f64)]) -> Result<MichaelisMentenFit, StatsError> {
    let valid: Vec<(f64, f64)> = points
        .iter()
        .copied()
        .filter(|(x, y)| *x >= 0.0 && x.is_finite() && y.is_finite())
        .collect();
    if valid.len() < 3 {
        return Err(StatsError::InsufficientData(
            "Michaelis-Menten requires at least 3 points".to_string(),
        ));
    }

    let max_y = valid.iter().map(|p| p.1).fold(1.0_f64, f64::max);
    let max_x = valid.iter().map(|p| p.0).fold(1.0_f64, f64::max);
    let mut params = [max_y * 1.15, max_x * 0.2];
    let fitted = levenberg_marquardt(
        &valid,
        &mut params,
        |s, p| {
            let vmax = p[0].max(1e-6);
            let km = p[1].max(1e-6);
            (vmax * s) / (km + s)
        },
        120,
    );

    let v_max = fitted[0].max(1e-6);
    let k_m = fitted[1].max(1e-6);
    let r_squared = compute_r_squared(&valid, |s| (v_max * s) / (k_m + s));

    let steps = 70;
    let curve_points: Vec<(f64, f64)> = (0..=steps)
        .map(|i| {
            let s = max_x * (i as f64 / steps as f64);
            (s, (v_max * s) / (k_m + s))
        })
        .collect();

    Ok(MichaelisMentenFit {
        v_max,
        k_m,
        r_squared,
        curve_points,
    })
}

pub fn fit_linear(points: &[(f64, f64)]) -> Result<LinearFit, StatsError> {
    let valid: Vec<(f64, f64)> = points
        .iter()
        .copied()
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect();
    if valid.len() < 2 {
        return Err(StatsError::InsufficientData(
            "linear regression requires at least 2 points".to_string(),
        ));
    }
    let n = valid.len() as f64;
    let mean_x = valid.iter().map(|p| p.0).sum::<f64>() / n;
    let mean_y = valid.iter().map(|p| p.1).sum::<f64>() / n;
    let sxx: f64 = valid.iter().map(|p| (p.0 - mean_x).powi(2)).sum();
    let sxy: f64 = valid.iter().map(|p| (p.0 - mean_x) * (p.1 - mean_y)).sum();
    let slope = if sxx.abs() < 1e-12 { 0.0 } else { sxy / sxx };
    let intercept = mean_y - slope * mean_x;
    let r_squared = compute_r_squared(&valid, |x| slope * x + intercept);

    let min_x = valid.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let max_x = valid.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let curve_points = vec![
        (min_x, slope * min_x + intercept),
        (max_x, slope * max_x + intercept),
    ];

    Ok(LinearFit {
        slope,
        intercept,
        r_squared,
        curve_points,
    })
}

fn levenberg_marquardt<const P: usize, F>(
    points: &[(f64, f64)],
    params: &mut [f64; P],
    model: F,
    max_iters: usize,
) -> [f64; P]
where
    F: Fn(f64, &[f64; P]) -> f64,
{
    let mut lambda = 1e-2_f64;
    let mut current_sse = compute_sse(points, params, &model);

    for _ in 0..max_iters {
        let mut jtj = [[0.0_f64; P]; P];
        let mut jtr = [0.0_f64; P];

        for &(x, y) in points {
            let f0 = model(x, params);
            let resid = y - f0;
            let mut jac = [0.0_f64; P];
            for k in 0..P {
                let step = (params[k].abs() * 1e-5).max(1e-6);
                let mut perturbed = *params;
                perturbed[k] += step;
                jac[k] = (model(x, &perturbed) - f0) / step;
            }
            for r in 0..P {
                jtr[r] += jac[r] * resid;
                for c in 0..P {
                    jtj[r][c] += jac[r] * jac[c];
                }
            }
        }

        for (d, row) in jtj.iter_mut().enumerate() {
            row[d] += lambda * (row[d].abs().max(1.0));
        }

        let Some(delta) = solve_linear_system(jtj, jtr) else {
            lambda *= 10.0;
            continue;
        };

        let mut candidate = *params;
        let mut step_norm = 0.0;
        for k in 0..P {
            candidate[k] += delta[k];
            step_norm += delta[k] * delta[k];
        }

        let next_sse = compute_sse(points, &candidate, &model);
        if next_sse.is_finite() && next_sse < current_sse {
            *params = candidate;
            let improvement = (current_sse - next_sse) / current_sse.max(1e-12);
            current_sse = next_sse;
            lambda = (lambda * 0.3).max(1e-9);
            if step_norm.sqrt() < 1e-9 || improvement < 1e-10 {
                break;
            }
        } else {
            lambda = (lambda * 5.0).min(1e9);
        }
    }

    *params
}

fn compute_sse<const P: usize, F>(points: &[(f64, f64)], params: &[f64; P], model: &F) -> f64
where
    F: Fn(f64, &[f64; P]) -> f64,
{
    points
        .iter()
        .map(|&(x, y)| {
            let r = y - model(x, params);
            r * r
        })
        .sum()
}

fn compute_r_squared<F>(points: &[(f64, f64)], model: F) -> f64
where
    F: Fn(f64) -> f64,
{
    let mean_y = points.iter().map(|p| p.1).sum::<f64>() / points.len() as f64;
    let ss_tot: f64 = points.iter().map(|p| (p.1 - mean_y).powi(2)).sum();
    let ss_res: f64 = points.iter().map(|&(x, y)| (y - model(x)).powi(2)).sum();
    if ss_tot <= 1e-12 {
        1.0
    } else {
        (1.0 - ss_res / ss_tot).clamp(0.0, 1.0)
    }
}

fn solve_linear_system<const N: usize>(mut a: [[f64; N]; N], mut b: [f64; N]) -> Option<[f64; N]> {
    for col in 0..N {
        let mut pivot_row = col;
        let mut max_val = a[col][col].abs();
        for (r, row) in a.iter().enumerate().skip(col + 1) {
            if row[col].abs() > max_val {
                max_val = row[col].abs();
                pivot_row = r;
            }
        }
        if max_val < 1e-14 {
            return None;
        }
        if pivot_row != col {
            a.swap(col, pivot_row);
            b.swap(col, pivot_row);
        }

        let pivot = a[col][col];
        let pivot_row_vals = a[col];
        for r in (col + 1)..N {
            let factor = a[r][col] / pivot;
            for (cell, &pv) in a[r][col..].iter_mut().zip(&pivot_row_vals[col..]) {
                *cell -= factor * pv;
            }
            b[r] -= factor * b[col];
        }
    }

    let mut x = [0.0_f64; N];
    for r in (0..N).rev() {
        let mut sum = b[r];
        for c in (r + 1)..N {
            sum -= a[r][c] * x[c];
        }
        x[r] = sum / a[r][r];
    }
    Some(x)
}
