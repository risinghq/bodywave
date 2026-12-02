//! Akaike's Bayesian information criterion of the smoothing weight (Akaike
//! 1980; Yabuki and Matsu'ura 1992, GJI 109, 363). With data `d = G m + e`,
//! errors of variance σ², and a prior on the roughness `D m` of variance
//! σ²/β², the marginal likelihood of β with σ² at its maximum gives
//!
//! ABIC(β) = N ln s − M ln β² + ln det(GᵀG + β² DᵀD) + constant,
//!
//! where N is the data rows, M the subevents and s the squared residual of
//! the smoothed system at its solution. `D` holds one row per subevent, so
//! `DᵀD` has full rank and its determinant is part of the constant. The
//! solution is the nonnegative one rather than the Gaussian one the formula
//! assumes; Fukuda and Johnson (2008, BSSA 98, 1128) show that positivity
//! biases the choice towards less smoothing.

/// `GᵀG` and `DᵀD` for β = 1, which do not change with the weight.
pub struct Prior {
    rows: usize,
    gtg: Vec<f64>,
    dtd: Vec<f64>,
    n: usize,
}

impl Prior {
    /// `gtg` is `GᵀG` of `rows` data rows. Row `n` of `D` is 4 on subevent
    /// `n` and −1 on each of its `neighbours`.
    pub fn new(gtg: &[Vec<f64>], rows: usize, neighbours: &[Vec<usize>]) -> Prior {
        let n = neighbours.len();
        let gtg = gtg.concat();
        let mut dtd = vec![0f64; n * n];
        for (row, near) in neighbours.iter().enumerate() {
            let entries: Vec<(usize, f64)> = std::iter::once((row, 4.0))
                .chain(near.iter().map(|&m| (m, -1.0)))
                .collect();
            for &(i, a) in &entries {
                for &(j, b) in &entries {
                    dtd[i * n + j] += a * b;
                }
            }
        }
        Prior { rows, gtg, dtd, n }
    }

    /// The ABIC of the smoothing rows weighted by `beta`, whose system's
    /// residual norm is `rnorm`. `None` when `GᵀG + β² DᵀD` is not positive
    /// definite.
    pub fn abic(&self, beta: f32, rnorm: f32) -> Option<f64> {
        let b2 = f64::from(beta) * f64::from(beta);
        let matrix: Vec<f64> = self
            .gtg
            .iter()
            .zip(&self.dtd)
            .map(|(g, d)| g + b2 * d)
            .collect();
        let s = f64::from(rnorm) * f64::from(rnorm);
        Some(self.rows as f64 * s.ln() - self.n as f64 * b2.ln() + log_det(&matrix, self.n)?)
    }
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
