//! Akaike's Bayesian information criterion of the smoothing weights (Akaike
//! 1980; Yabuki and Matsu'ura 1992, GJI 109, 363). With data `d = G m + e`,
//! errors of variance σ², and a prior on the roughness of the slip between
//! cells `Ds m` and between time windows `Dt m` of variances σ²/βs² and
//! σ²/βt², the marginal likelihood of the weights with σ² at its maximum
//! gives
//!
//! ABIC = N ln s − ln det P + ln det(GᵀG + P) + constant,
//! P = βs² DsᵀDs + βt² DtᵀDt,
//!
//! where N is the data rows and s the squared residual of the smoothed system
//! at its solution (Fukahata, Yagi and Matsu'ura 2003, GRL 30, 1305). P
//! changes shape with the ratio of the weights, so its determinant is not a
//! constant. The solution is the nonnegative one rather than the Gaussian one
//! the formula assumes; Fukuda and Johnson (2008, BSSA 98, 1128) show that
//! positivity biases the choice towards less smoothing.

use super::roughness::Roughness;

/// `GᵀG`, `DsᵀDs` and `DtᵀDt`, which do not change with the weights.
pub struct Prior {
    rows: usize,
    gtg: Vec<f64>,
    spatial: Vec<f64>,
    temporal: Vec<f64>,
    n: usize,
}

impl Prior {
    /// `gtg` is `GᵀG` of `rows` data rows.
    pub fn new(gtg: &[Vec<f64>], rows: usize, spatial: &Roughness, temporal: &Roughness) -> Prior {
        let n = gtg.len();
        Prior {
            rows,
            gtg: gtg.concat(),
            spatial: square(spatial, n),
            temporal: square(temporal, n),
            n,
        }
    }

    /// The ABIC of the roughness rows weighted by `beta` and `beta_t`, whose
    /// system's residual norm is `rnorm`. `None` when P is singular.
    pub fn abic(&self, beta: f32, beta_t: f32, rnorm: f32) -> Option<f64> {
        let (bs, bt) = (f64::from(beta).powi(2), f64::from(beta_t).powi(2));
        let p: Vec<f64> = self
            .spatial
            .iter()
            .zip(&self.temporal)
            .map(|(s, t)| bs * s + bt * t)
            .collect();
        let posterior: Vec<f64> = self.gtg.iter().zip(&p).map(|(g, p)| g + p).collect();
        let s = f64::from(rnorm).powi(2);
        Some(self.rows as f64 * s.ln() - log_det(&p, self.n)? + log_det(&posterior, self.n)?)
    }
}

/// `DᵀD` of the `n` by `n` operator `d`.
fn square(d: &Roughness, n: usize) -> Vec<f64> {
    let mut dtd = vec![0f64; n * n];
    for row in d.entries() {
        let entries: Vec<(usize, f64)> = row.map(|(m, a)| (m, f64::from(a))).collect();
        for &(i, a) in &entries {
            for &(j, b) in &entries {
                dtd[i * n + j] += a * b;
            }
        }
    }
    dtd
}

/// The log determinant of the symmetric positive definite `n` by `n`
/// matrix `a`, by Cholesky factorisation. `None` when a pivot is not
/// positive.
fn log_det(a: &[f64], n: usize) -> Option<f64> {
    let mut l = vec![0f64; n * n];
    let mut sum = 0f64;
    for j in 0..n {
        let mut d = a[j * n + j];
        for k in 0..j {
            d -= l[j * n + k] * l[j * n + k];
        }
        if d <= 0.0 {
            return None;
        }
        let pivot = d.sqrt();
        l[j * n + j] = pivot;
        sum += pivot.ln();
        for i in j + 1..n {
            let mut s = a[i * n + j];
            for k in 0..j {
                s -= l[i * n + k] * l[j * n + k];
            }
            l[i * n + j] = s / pivot;
        }
    }
    Some(2.0 * sum)
}
