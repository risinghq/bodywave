//! The signal operations the reference shares between programs: the source
//! time function, convolution and correlation.

use crate::formats::inversion::{Shape, TimeFunction};

/// `stime`: the source time function, `n` samples of `dt`. A flank longer
/// than `n` samples is cut at `n`.
pub(crate) fn stime(n: usize, dt: f32, t: TimeFunction) -> Vec<f32> {
    const PI: f32 = 3.1415926;
    let (t1, t2) = (t.t1, t.t2);
    let mut x = vec![0f32; n];
    let it1 = (t1 / dt + 1.5) as i32;
    let it2 = (t2 / dt + 1.5) as i32;
    let it3 = ((t1 + t2) / dt + 1.5) as i32;
    // Samples `from..=to`, counted from 1, as a function of `i - 1`.
    let mut fill = |from: i32, to: i32, value: &dyn Fn(f32) -> f32| {
        for i in from.max(1)..=to.min(n as i32) {
            x[i as usize - 1] = value((i - 1) as f32);
        }
    };
    let n = n as i32;
    match t.shape {
        Shape::Impulse => fill(1, 1, &|_| 1.0 / dt),
        Shape::Trapezoid if t2 < t1 => {
            fill(2, it1, &|m| (m * dt) / t1);
            fill(it1 + 1, n, &|_| 1.0);
        }
        Shape::Trapezoid => {
            fill(2, it1, &|m| (m * dt) / (t1 * t2));
            fill(it1 + 1, it2, &|_| 1.0 / t2);
            fill(it2 + 1, it3, &|m| ((t1 + t2) - m * dt) / (t1 * t2));
        }
        Shape::Cosine if t2 < t1 => {
            fill(2, it1, &|m| (1.0 - (((PI * m) * dt) / t1).cos()) * 0.5);
            fill(it1 + 1, n, &|_| 1.0);
        }
        Shape::Cosine => {
            fill(2, it1, &|m| {
                (1.0 - (((PI * m) * dt) / t1).cos()) / (2.0 * t2)
            });
            fill(it1 + 1, it2, &|_| 1.0 / t2);
            fill(it2 + 1, it3, &|m| {
                (1.0 - ((PI * ((t1 + t2) - m * dt)) / t1).cos()) / (2.0 * t2)
            });
        }
        Shape::Triangle => {
            fill(2, it1, &|m| ((2.0 * m) * dt) / (t1 * t2));
            fill(it1 + 1, it2, &|m| ((2.0 * (t2 - m * dt)) / (t2 - t1)) / t2);
        }
    }
    x
}

/// `conv`: the first `n` samples of `x * y`.
pub(crate) fn conv(x: &[f32], y: &[f32], n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| {
            let mut z = 0f32;
            for j in 0..x.len().min(i + 1) {
                if let Some(&v) = y.get(i - j) {
                    z += x[j] * v;
                }
            }
            z
        })
        .collect()
}

/// `corr`: the correlation of `x` with `y` at lags `0..y.len()`, both the
/// same length.
pub(super) fn corr(x: &[f32], y: &[f32]) -> Vec<f32> {
    (0..y.len())
        .map(|i| {
            let mut z = 0f32;
            for (j, &a) in x.iter().enumerate() {
                if let Some(&b) = y.get(i + j) {
                    z += a * b;
                }
            }
            z
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every time function but the ramp releases a unit moment, so a
    /// subevent's moment is its weight whatever its shape.
    #[test]
    fn source_time_functions_have_unit_area() {
        let cases = [
            ("impulse", Shape::Impulse, 0.0, 0.0),
            ("trapezoid", Shape::Trapezoid, 6.0, 10.0),
            ("box", Shape::Trapezoid, 4.0, 4.0),
            ("cosine", Shape::Cosine, 6.0, 10.0),
            ("triangle", Shape::Triangle, 3.0, 8.0),
        ];
        let dt = 0.5;
        for (name, shape, t1, t2) in cases {
            let area: f32 = stime(160, dt, TimeFunction { shape, t1, t2 })
                .iter()
                .sum::<f32>()
                * dt;
            assert!((area - 1.0).abs() < 1e-5, "{name}: area {area}");
        }
    }

    /// The search scores a delay by `corr`, and removes the subevent with
    /// `conv`. They agree only if `corr(e, x)[i]` is the dot product of `x`
    /// with `e` delayed by `i` samples: the adjoint of the convolution.
    #[test]
    fn corr_is_the_adjoint_of_conv() {
        let n = 12;
        let e: Vec<f32> = (0..n).map(|j| ((j * 7 % 5) as f32 - 2.0) * 0.5).collect();
        let x: Vec<f32> = (0..n).map(|j| ((j * 3 % 7) as f32 - 3.0) * 0.25).collect();
        let lags = corr(&e, &x);
        for (i, lag) in lags.iter().enumerate() {
            let mut impulse = vec![0f32; n];
            impulse[i] = 1.0;
            let delayed = conv(&e, &impulse, n);
            let dot: f32 = delayed.iter().zip(&x).map(|(a, b)| a * b).sum();
            assert!((lag - dot).abs() < 1e-5, "lag {i}: corr {lag}, conv {dot}");
        }
    }
}
