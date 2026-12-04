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

use super::nnls::dot;
use super::roughness::Roughness;

/// `GᵀG` of `rows` data rows, `DsᵀDs` and `DtᵀDt`, all `n` by `n` by
/// rows. They do not change with the weights.
pub struct Prior<'a> {
    pub rows: usize,
    pub gtg: &'a [f64],
    pub spatial: &'a [f64],
    pub temporal: &'a [f64],
    pub n: usize,
}

impl Prior<'_> {
    /// `ln det(GᵀG + P) − ln det P` for the roughness rows weighted by `beta`
    /// and `beta_t`, the part of the ABIC that needs no solution. `None` when
    /// P is singular.
    pub fn determinants(&self, beta: f32, beta_t: f32) -> Option<f64> {
        let (bs, bt) = (f64::from(beta).powi(2), f64::from(beta_t).powi(2));
        let p: Vec<f64> = self
            .spatial
            .iter()
            .zip(self.temporal)
            .map(|(s, t)| bs * s + bt * t)
            .collect();
        let posterior: Vec<f64> = self.gtg.iter().zip(&p).map(|(g, p)| g + p).collect();
        Some(log_det(&posterior, self.n)? - log_det(&p, self.n)?)
    }

    /// The ABIC of a system with residual norm `rnorm` and `determinants`.
    pub fn abic(&self, determinants: f64, rnorm: f32) -> f64 {
        self.rows as f64 * f64::from(rnorm).powi(2).ln() + determinants
    }
}

/// `DᵀD` of the `n` by `n` operator `d`.
pub fn square(d: &Roughness, n: usize) -> Vec<f64> {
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
    for i in 0..n {
        for j in 0..i {
            let s = a[i * n + j] - dot(&l[i * n..i * n + j], &l[j * n..j * n + j]);
            l[i * n + j] = s / l[j * n + j];
        }
        let row = &l[i * n..i * n + i];
        let d = a[i * n + i] - dot(row, row);
        if d <= 0.0 {
            return None;
        }
        let pivot = d.sqrt();
        l[i * n + i] = pivot;
        sum += pivot.ln();
    }
    Some(2.0 * sum)
}
