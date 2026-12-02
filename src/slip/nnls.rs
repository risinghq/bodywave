//! Nonnegative least squares for `mom3`. `fnnls` in
//! `reference/subroutine/sub.solvers.f` computes the same operations in the
//! same order, so the reference and the crate agree bit for bit.
#![expect(
    clippy::needless_range_loop,
    reason = "index loops follow fnnls line for line, so the order of operations stays visible"
)]

use std::ops::Range;

/// An `m` by `n` matrix stored by columns, as Fortran stores `a(m, n)`.
pub struct Columns<'a> {
    pub values: &'a [f32],
    pub m: usize,
    pub n: usize,
}

impl Columns<'_> {
    fn at(&self, row: usize, column: usize) -> f64 {
        f64::from(self.values[row + column * self.m])
    }
}

#[derive(Debug, PartialEq)]
pub enum Failure {
    /// 3n inner iterations did not converge.
    Iterations,
    /// A Cholesky pivot of the passive block was not positive.
    Factorisation,
}

/// The normal equations `AᵀA x = Aᵀb` in f64. Each sum runs over the rows in
/// order from zero, as `fnnls` sums them, so the sums over the first rows of
/// a system carry on into the sums over all of them bit for bit.
#[derive(Clone)]
pub struct Normal {
    pub ata: Vec<Vec<f64>>,
    atb: Vec<f64>,
}

impl Normal {
    /// The sums over `rows` of `a` and `b`.
    pub fn new(a: &Columns, b: &[f32], rows: Range<usize>) -> Normal {
        let mut normal = Normal {
            ata: vec![vec![0f64; a.n]; a.n],
            atb: vec![0f64; a.n],
        };
        normal.add(a, b, rows);
        normal
    }

    /// Adds the products of `rows` of `a` and `b` to the sums.
    pub fn add(&mut self, a: &Columns, b: &[f32], rows: Range<usize>) {
        for j in 0..a.n {
            for i in 0..=j {
                let mut sum = self.ata[i][j];
                for k in rows.clone() {
                    sum += a.at(k, i) * a.at(k, j);
                }
                self.ata[i][j] = sum;
                self.ata[j][i] = sum;
            }
            let mut sum = self.atb[j];
            for k in rows.clone() {
                sum += a.at(k, j) * f64::from(b[k]);
            }
            self.atb[j] = sum;
        }
    }
}

/// The nonnegative `x` that minimises `|a x - b|`, and that norm. Active-set
/// method of Lawson and Hanson (1974, ch. 23) on the normal equations in f64,
/// as in Bro and de Jong (1997, J. Chemometrics 11, 393). A column whose
/// coefficient is not positive when it enters is set aside until another
/// column enters; that keeps the method from cycling. `normal` holds the
/// normal equations of `a` and `b`.
///
/// `start`, when given, is a nonnegative guess whose positive coefficients
/// form the first passive set. The solution of a nearby system, such as the
/// same data under another smoothing weight, leaves few columns to enter or
/// leave. A guess whose passive block is singular is dropped. With no
/// `start` the operations are those of the reference `fnnls`.
pub fn fnnls(
    a: &Columns,
    b: &[f32],
    normal: Normal,
    start: Option<&[f32]>,
) -> Result<(Vec<f32>, f32), Failure> {
    let (m, n) = (a.m, a.n);
    let Normal { ata, atb } = normal;
    // The gradient test is relative to the 1-norm of the normal matrix.
    let mut anorm = 0f64;
    for j in 0..n {
        let mut sum = 0f64;
        for i in 0..n {
            sum += ata[i][j].abs();
        }
        anorm = anorm.max(sum);
    }
    let tol = 10.0 * f64::EPSILON * anorm * n as f64;
    let mut xd = vec![0f64; n];
    let mut pas = vec![false; n];
    let mut skip = vec![false; n];
    let mut iter = 0;
    let mut warm = None;
    if let Some(start) = start {
        for j in 0..n {
            if start[j] > 0.0 {
                xd[j] = f64::from(start[j]);
                pas[j] = true;
            }
        }
        warm = passive(&ata, &atb, &pas);
        if warm.is_none() {
            xd.fill(0.0);
            pas.fill(false);
        }
    }
    let outcome = 'outer: loop {
        if let Some(s) = warm.take() {
            if let Err(failure) = step(&ata, &atb, &mut xd, &mut pas, s, &mut iter) {
                break 'outer Err(failure);
            }
            continue;
        }
        // w is the negative gradient of the squared residual over two.
        let w: Vec<f64> = (0..n)
            .map(|i| {
                let mut sum = atb[i];
                for j in 0..n {
                    sum -= ata[i][j] * xd[j];
                }
                sum
            })
            .collect();
        let s = loop {
            let mut jmax = None;
            let mut wmax = tol;
            for j in 0..n {
                if !pas[j] && !skip[j] && w[j] > wmax {
                    jmax = Some(j);
                    wmax = w[j];
                }
            }
            let Some(jmax) = jmax else {
                break 'outer Ok(());
            };
            pas[jmax] = true;
            match passive(&ata, &atb, &pas) {
                Some(s) if s[jmax] > 0.0 => {
                    skip.fill(false);
                    break s;
                }
                _ => {
                    pas[jmax] = false;
                    skip[jmax] = true;
                }
            }
        };
        if let Err(failure) = step(&ata, &atb, &mut xd, &mut pas, s, &mut iter) {
            break 'outer Err(failure);
        }
    };
    outcome?;
    let x: Vec<f32> = xd.iter().map(|&v| v as f32).collect();
    let mut sum = 0f64;
    for k in 0..m {
        let mut t = f64::from(b[k]);
        for j in 0..n {
            t -= a.at(k, j) * f64::from(x[j]);
        }
        sum += t * t;
    }
    Ok((x, sum.sqrt() as f32))
}

/// Steps from `xd` towards `s` until the first passive coefficient reaches
/// zero, drops it, and solves again, until `s` is positive on the passive
/// set; then `xd` takes `s`. Every passive `xd` is positive here, so
/// `xd - s > 0` below. `iter` counts the steps of the whole solve.
fn step(
    ata: &[Vec<f64>],
    atb: &[f64],
    xd: &mut [f64],
    pas: &mut [bool],
    mut s: Vec<f64>,
    iter: &mut usize,
) -> Result<(), Failure> {
    let n = xd.len();
    loop {
        let mut jmin = None;
        let mut alpha = 0f64;
        for j in 0..n {
            if pas[j] && s[j] <= 0.0 {
                let t = xd[j] / (xd[j] - s[j]);
                if jmin.is_none() || t < alpha {
                    jmin = Some(j);
                    alpha = t;
                }
            }
        }
        let Some(jmin) = jmin else {
            xd.copy_from_slice(&s);
            return Ok(());
        };
        *iter += 1;
        if *iter > 3 * n {
            return Err(Failure::Iterations);
        }
        for j in 0..n {
            if pas[j] {
                xd[j] += alpha * (s[j] - xd[j]);
                if j == jmin || xd[j] <= 0.0 {
                    xd[j] = 0.0;
                    pas[j] = false;
                }
            }
        }
        s = passive(ata, atb, pas).ok_or(Failure::Factorisation)?;
    }
}

/// The least-squares coefficients of the passive columns, by Cholesky
/// factorisation of their block of the normal matrix, zero on the other
/// columns. `None` when a pivot is not positive.
fn passive(ata: &[Vec<f64>], atb: &[f64], pas: &[bool]) -> Option<Vec<f64>> {
    let idx: Vec<usize> = (0..pas.len()).filter(|&j| pas[j]).collect();
    let np = idx.len();
    let mut l = vec![vec![0f64; np]; np];
    for j in 0..np {
        let mut sum = ata[idx[j]][idx[j]];
        for k in 0..j {
            sum -= l[j][k] * l[j][k];
        }
        if sum <= 0.0 {
            return None;
        }
        l[j][j] = sum.sqrt();
        for i in j + 1..np {
            let mut sum = ata[idx[i]][idx[j]];
            for k in 0..j {
                sum -= l[i][k] * l[j][k];
            }
            l[i][j] = sum / l[j][j];
        }
    }
    let mut y = vec![0f64; np];
    for i in 0..np {
        let mut sum = atb[idx[i]];
        for k in 0..i {
            sum -= l[i][k] * y[k];
        }
        y[i] = sum / l[i][i];
    }
    for i in (0..np).rev() {
        let mut sum = y[i];
        for k in i + 1..np {
            sum -= l[k][i] * y[k];
        }
        y[i] = sum / l[i][i];
    }
    let mut s = vec![0f64; pas.len()];
    for i in 0..np {
        s[idx[i]] = y[i];
    }
    Some(s)
}
