//! Nonnegative least squares on the normal equations: the active-set method
//! of Lawson and Hanson (1974, ch. 23) as Bro and de Jong (1997, J.
//! Chemometrics 11, 393) run it, with the Cholesky factor of the passive
//! block updated as columns enter and leave rather than computed again.

/// An `m` by `n` matrix stored by columns, as Fortran stores `a(m, n)`.
pub struct Columns<'a> {
    pub values: &'a [f32],
    pub m: usize,
    pub n: usize,
}

impl Columns<'_> {
    fn column(&self, j: usize) -> &[f32] {
        &self.values[j * self.m..(j + 1) * self.m]
    }
}

#[derive(Debug, PartialEq)]
pub enum Failure {
    /// 3n inner iterations did not converge.
    Iterations,
    /// A column that stays passive became dependent on the others.
    Factorisation,
}

/// The normal equations `AᵀA x = Aᵀb` in f64, `ata` by rows.
#[derive(Clone)]
pub struct Normal {
    pub ata: Vec<f64>,
    pub atb: Vec<f64>,
    pub n: usize,
}

impl Normal {
    pub fn new(a: &Columns, b: &[f32]) -> Normal {
        let n = a.n;
        let wide = |v: &[f32]| -> Vec<f64> { v.iter().map(|&x| f64::from(x)).collect() };
        let columns: Vec<Vec<f64>> = (0..n).map(|j| wide(a.column(j))).collect();
        let b = wide(b);
        let rows: Vec<usize> = (0..n).collect();
        let lower = super::parallel(&rows, |&i| {
            (0..=i)
                .map(|j| dot(&columns[i], &columns[j]))
                .collect::<Vec<f64>>()
        });
        let mut ata = vec![0f64; n * n];
        for (i, row) in lower.iter().enumerate() {
            for (j, &sum) in row.iter().enumerate() {
                ata[i * n + j] = sum;
                ata[j * n + i] = sum;
            }
        }
        let atb = columns.iter().map(|c| dot(c, &b)).collect();
        Normal { ata, atb, n }
    }

    /// Adds `weight` times the `n` by `n` matrix `square`: the normal
    /// equations gain rows `R` with `RᵀR = weight · square` and zero data.
    pub fn add(&mut self, square: &[f64], weight: f64) {
        if weight == 0.0 {
            return;
        }
        for (a, s) in self.ata.iter_mut().zip(square) {
            *a += weight * s;
        }
    }

    fn row(&self, i: usize) -> &[f64] {
        &self.ata[i * self.n..(i + 1) * self.n]
    }
}

/// The sum of the products of `a` and `b`, in four running sums so the
/// compiler can keep them in vector lanes.
pub fn dot(a: &[f64], b: &[f64]) -> f64 {
    let mut sums = [0f64; 4];
    let ((a4, a_tail), (b4, b_tail)) = (a.as_chunks::<4>(), b.as_chunks::<4>());
    let tail: f64 = a_tail.iter().zip(b_tail).map(|(x, y)| x * y).sum();
    for (x, y) in a4.iter().zip(b4) {
        for k in 0..4 {
            sums[k] += x[k] * y[k];
        }
    }
    (sums[0] + sums[1]) + (sums[2] + sums[3]) + tail
}

/// The nonnegative `x` that minimises `|A x - b|`, given the normal
/// equations of `A` and `b`. A column whose coefficient is not positive when
/// it enters is set aside until another column enters; that keeps the method
/// from cycling.
///
/// `start`, when given, is a nonnegative guess whose positive coefficients
/// form the first passive set. The solution of a nearby system, such as the
/// same data under another smoothing weight, leaves few columns to enter or
/// leave. A guess whose passive block is singular is dropped.
pub fn fnnls(normal: &Normal, start: Option<&[f32]>) -> Result<Vec<f64>, Failure> {
    let n = normal.n;
    // The gradient test is relative to the 1-norm of the normal matrix.
    let anorm = (0..n)
        .map(|j| normal.row(j).iter().map(|v| v.abs()).sum::<f64>())
        .fold(0f64, f64::max);
    let tol = 10.0 * f64::EPSILON * anorm * n as f64;
    let mut factor = Factor::new(normal);
    let mut xd = vec![0f64; n];
    let mut skip = vec![false; n];
    let mut iter = 0;
    if let Some(start) = start {
        let entered = (0..n).filter(|&j| start[j] > 0.0).all(|j| factor.enter(j));
        if entered {
            for &j in &factor.passive {
                xd[j] = f64::from(start[j]);
            }
            let s = factor.solve();
            step(&mut factor, &mut xd, s, &mut iter)?;
        } else {
            factor = Factor::new(normal);
        }
    }
    loop {
        // w is the negative gradient of the squared residual over two.
        let w: Vec<f64> = (0..n)
            .map(|i| normal.atb[i] - dot(normal.row(i), &xd))
            .collect();
        let s = loop {
            let mut jmax = None;
            let mut wmax = tol;
            for j in 0..n {
                if !factor.is_passive(j) && !skip[j] && w[j] > wmax {
                    jmax = Some(j);
                    wmax = w[j];
                }
            }
            let Some(jmax) = jmax else {
                return Ok(xd);
            };
            if factor.enter(jmax) {
                let s = factor.solve();
                if s[jmax] > 0.0 {
                    skip.fill(false);
                    break s;
                }
                factor.leave(jmax);
            }
            skip[jmax] = true;
        };
        step(&mut factor, &mut xd, s, &mut iter)?;
    }
}

/// Steps from `xd` towards `s` until the first passive coefficient reaches
/// zero, drops it, and solves again, until `s` is positive on the passive
/// set; then `xd` takes `s`. Every passive `xd` is positive here, so
/// `xd - s > 0` below. `iter` counts the steps of the whole solve.
fn step(
    factor: &mut Factor,
    xd: &mut [f64],
    mut s: Vec<f64>,
    iter: &mut usize,
) -> Result<(), Failure> {
    let n = xd.len();
    loop {
        let mut jmin = None;
        let mut alpha = 0f64;
        for &j in &factor.passive {
            if s[j] <= 0.0 {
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
        let mut leaving = Vec::new();
        for &j in &factor.passive {
            xd[j] += alpha * (s[j] - xd[j]);
            if j == jmin || xd[j] <= 0.0 {
                xd[j] = 0.0;
                leaving.push(j);
            }
        }
        for j in leaving {
            factor.leave(j);
        }
        s = factor.solve();
        if s.iter().any(|v| !v.is_finite()) {
            return Err(Failure::Factorisation);
        }
    }
}

/// The Cholesky factor `L` of the passive block of the normal matrix, in
/// the order the columns entered: `L Lᵀ` is the block of `passive`.
struct Factor<'a> {
    normal: &'a Normal,
    passive: Vec<usize>,
    /// Row `r` of `L` holds `r + 1` entries from `r * n`.
    l: Vec<f64>,
    /// The position of each column in `passive`.
    at: Vec<Option<usize>>,
}

impl<'a> Factor<'a> {
    fn new(normal: &'a Normal) -> Factor<'a> {
        let n = normal.n;
        Factor {
            normal,
            passive: Vec::with_capacity(n),
            l: vec![0f64; n * n],
            at: vec![None; n],
        }
    }

    fn is_passive(&self, j: usize) -> bool {
        self.at[j].is_some()
    }

    /// Adds column `j` as the last row of `L`. False, with `L` unchanged,
    /// when the column depends on the passive ones to within rounding.
    fn enter(&mut self, j: usize) -> bool {
        let (n, r) = (self.normal.n, self.passive.len());
        let row = self.normal.row(j);
        for k in 0..r {
            let sum =
                row[self.passive[k]] - dot(&self.l[r * n..r * n + k], &self.l[k * n..k * n + k]);
            self.l[r * n + k] = sum / self.l[k * n + k];
        }
        let new = &self.l[r * n..r * n + r];
        let d = row[j] - dot(new, new);
        if d <= f64::EPSILON * row[j] {
            return false;
        }
        self.l[r * n + r] = d.sqrt();
        self.at[j] = Some(r);
        self.passive.push(j);
        true
    }

    /// Drops column `j`: deletes its row of `L` and turns the rows below
    /// back to lower triangular with Givens rotations of neighbouring
    /// columns.
    fn leave(&mut self, j: usize) {
        let n = self.normal.n;
        let p = self.at[j].take().expect("a passive column");
        self.passive.remove(p);
        for (r, &c) in self.passive.iter().enumerate().skip(p) {
            self.at[c] = Some(r);
        }
        let r = self.passive.len();
        for i in p..r {
            self.l.copy_within((i + 1) * n..(i + 1) * n + i + 2, i * n);
        }
        for k in p..r {
            let (a, b) = (self.l[k * n + k], self.l[k * n + k + 1]);
            let h = a.hypot(b);
            let (c, s) = (a / h, b / h);
            for i in k..r {
                let (x, y) = (self.l[i * n + k], self.l[i * n + k + 1]);
                self.l[i * n + k] = c * x + s * y;
                self.l[i * n + k + 1] = c * y - s * x;
            }
        }
    }

    /// The least-squares coefficients of the passive columns, zero on the
    /// others.
    fn solve(&self) -> Vec<f64> {
        let (n, r) = (self.normal.n, self.passive.len());
        let mut y: Vec<f64> = self.passive.iter().map(|&j| self.normal.atb[j]).collect();
        for i in 0..r {
            y[i] = (y[i] - dot(&self.l[i * n..i * n + i], &y[..i])) / self.l[i * n + i];
        }
        for i in (0..r).rev() {
            let mut sum = y[i];
            for (k, yk) in y.iter().enumerate().skip(i + 1) {
                sum -= self.l[k * n + i] * yk;
            }
            y[i] = sum / self.l[i * n + i];
        }
        let mut s = vec![0f64; n];
        for (&j, &v) in self.passive.iter().zip(&y) {
            s[j] = v;
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uniform values in [-1, 1) from a fixed seed.
    fn uniform(seed: u64, len: usize) -> Vec<f32> {
        let mut state = seed;
        (0..len)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state >> 40) as f32 / (1u64 << 23) as f32 - 1.0
            })
            .collect()
    }

    /// `A x` for `A` by columns.
    fn times(a: &[f32], m: usize, x: &[f32]) -> Vec<f32> {
        let mut out = vec![0f32; m];
        for (column, &v) in a.chunks(m).zip(x) {
            for (o, c) in out.iter_mut().zip(column) {
                *o += c * v;
            }
        }
        out
    }

    /// The Karush-Kuhn-Tucker conditions, which hold at the minimum of the
    /// convex problem and nowhere else: `x ≥ 0`, and the negative gradient
    /// `Aᵀb − AᵀA x` is zero where `x > 0` and not positive where `x = 0`.
    fn kkt(normal: &Normal, x: &[f64]) -> Result<(), String> {
        let scale = normal.atb.iter().fold(1f64, |m, v| m.max(v.abs()));
        let tol = 1e-9 * scale;
        for (j, &xj) in x.iter().enumerate() {
            let w = normal.atb[j] - dot(normal.row(j), x);
            if xj < 0.0 || (xj > 0.0 && w.abs() > tol) || (xj == 0.0 && w > tol) {
                return Err(format!("column {j}: x {xj} gradient {w}"));
            }
        }
        Ok(())
    }

    #[test]
    fn solution_meets_the_optimality_conditions() {
        let (m, n) = (40, 15);
        let random = uniform(1, m * n);
        let mut duplicate = random.clone();
        duplicate.copy_within(3 * m..4 * m, 4 * m);
        let positive: Vec<f32> = random.iter().map(|v| v.abs()).collect();
        let mixed: Vec<f32> = uniform(2, n).iter().map(|v| v * 2.0).collect();
        let noise = uniform(3, m);
        let noisy = |a: &[f32]| -> Vec<f32> {
            times(a, m, &mixed)
                .iter()
                .zip(&noise)
                .map(|(d, e)| d + 0.1 * e)
                .collect()
        };
        let away: Vec<f32> = times(&positive, m, &[1.0; 15]).iter().map(|d| -d).collect();
        // A second-difference roughness along the columns.
        let roughness: Vec<f64> = (0..n * n)
            .map(|k| match (k / n, k % n) {
                (i, j) if i == j => 2.0,
                (i, j) if i.abs_diff(j) == 1 => -1.0,
                _ => 0.0,
            })
            .collect();
        let near = [0.5f32; 15];
        // Name, A by columns, b, smoothing weight and start.
        type Case<'a> = (&'a str, &'a [f32], Vec<f32>, f64, Option<&'a [f32]>);
        let cases: [Case; 5] = [
            (
                "some coefficients bound at zero",
                &random,
                noisy(&random),
                0.0,
                None,
            ),
            (
                "two equal columns",
                &duplicate,
                noisy(&duplicate),
                0.0,
                None,
            ),
            ("data opposing every column", &positive, away, 0.0, None),
            ("smoothing added", &random, noisy(&random), 3.0, None),
            (
                "started from a guess",
                &random,
                noisy(&random),
                0.0,
                Some(&near),
            ),
        ];
        for (name, a, b, weight, start) in cases {
            let columns = Columns { values: a, m, n };
            let mut normal = Normal::new(&columns, &b);
            normal.add(&roughness, weight);
            let x = fnnls(&normal, start).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            kkt(&normal, &x).unwrap_or_else(|e| panic!("{name}: {e}"));
            if name == "data opposing every column" {
                assert!(x.iter().all(|&v| v == 0.0), "{name}: {x:?}");
            } else {
                assert!(x.contains(&0.0), "{name}: none bound, {x:?}");
                assert!(x.iter().any(|&v| v > 0.0), "{name}: none free, {x:?}");
            }
        }
    }
}
