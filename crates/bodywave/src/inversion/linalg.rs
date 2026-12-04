//! The linear algebra `inversion` needs: the inverse of a normal-equation
//! matrix, the eigensystem of a moment tensor, and the Nagoya University cubic
//! and quadratic solvers. `reference/subroutine/sub.solvers.f` computes the
//! first two with the same operations in the same order, so the reference
//! and the crate agree bit for bit. Matrices are indexed `[row][column]`, as
//! `a(row, column)`.

/// The largest matrix: six base elements.
pub const N: usize = 6;

pub type Matrix = [[f32; N]; N];

/// The inverse of the leading `n` by `n` block of the symmetric positive
/// definite `a`, zero elsewhere, by Cholesky factorisation in f64. Reads the
/// lower triangle only. `None` when a pivot is not positive.
pub fn spd_inverse(a: &Matrix, n: usize) -> Option<Matrix> {
    let mut l = [[0f64; N]; N];
    for j in 0..n {
        let mut s = f64::from(a[j][j]);
        for k in 0..j {
            s -= l[j][k] * l[j][k];
        }
        if s <= 0.0 {
            return None;
        }
        l[j][j] = s.sqrt();
        for i in j + 1..n {
            let mut s = f64::from(a[i][j]);
            for k in 0..j {
                s -= l[i][k] * l[j][k];
            }
            l[i][j] = s / l[j][j];
        }
    }
    let mut inverse = [[0f32; N]; N];
    for col in 0..n {
        let mut x = [0f64; N];
        for i in 0..n {
            let mut s = if i == col { 1.0 } else { 0.0 };
            for k in 0..i {
                s -= l[i][k] * x[k];
            }
            x[i] = s / l[i][i];
        }
        for i in (0..n).rev() {
            let mut s = x[i];
            for k in i + 1..n {
                s -= l[k][i] * x[k];
            }
            x[i] = s / l[i][i];
        }
        for i in 0..n {
            inverse[i][col] = x[i] as f32;
        }
    }
    Some(inverse)
}

/// Eigenvalues in descending order and eigenvectors (as columns) of a
/// symmetric 3 by 3 matrix, by cyclic Jacobi rotations in f64 (Golub and
/// Van Loan, Matrix Computations, section 8.5). `None` when 50 sweeps leave
/// the off-diagonal above 1e-15 of the matrix norm.
pub fn symeig3(a: [[f32; 3]; 3]) -> Option<([f32; 3], [[f32; 3]; 3])> {
    let mut w = [[0f64; 3]; 3];
    let mut u = [[0f64; 3]; 3];
    let mut frob = 0f64;
    for j in 0..3 {
        for i in 0..3 {
            w[i][j] = f64::from(a[i][j]);
            frob += w[i][j] * w[i][j];
        }
        u[j][j] = 1.0;
    }
    let mut converged = false;
    for _ in 0..50 {
        let off = w[0][1] * w[0][1] + w[0][2] * w[0][2] + w[1][2] * w[1][2];
        if off <= 1e-30 * frob {
            converged = true;
            break;
        }
        for p in 0..2 {
            for q in p + 1..3 {
                if w[p][q] != 0.0 {
                    rotate(&mut w, &mut u, p, q);
                }
            }
        }
    }
    if !converged {
        return None;
    }
    // Selection sort, largest first; a tie keeps the earlier column.
    for i in 0..2 {
        let mut m = i;
        for j in i + 1..3 {
            if w[j][j] > w[m][m] {
                m = j;
            }
        }
        if m != i {
            (w[i][i], w[m][m]) = (w[m][m], w[i][i]);
            for row in &mut u {
                row.swap(i, m);
            }
        }
    }
    let values = std::array::from_fn(|j| w[j][j] as f32);
    let vectors = std::array::from_fn(|i| std::array::from_fn(|j| u[i][j] as f32));
    Some((values, vectors))
}

/// The Jacobi rotation that zeroes `w[p][q]`, applied to `w` on both sides
/// and to the columns of `u`.
fn rotate(w: &mut [[f64; 3]; 3], u: &mut [[f64; 3]; 3], p: usize, q: usize) {
    let tau = (w[q][q] - w[p][p]) / (2.0 * w[p][q]);
    let t = 1.0 / (tau.abs() + (1.0 + tau * tau).sqrt());
    let t = if tau < 0.0 { -t } else { t };
    let c = 1.0 / (1.0 + t * t).sqrt();
    let s = t * c;
    for row in w.iter_mut() {
        let (wp, wq) = (row[p], row[q]);
        row[p] = c * wp - s * wq;
        row[q] = s * wp + c * wq;
    }
    for k in 0..3 {
        let (wp, wq) = (w[p][k], w[q][k]);
        w[p][k] = c * wp - s * wq;
        w[q][k] = s * wp + c * wq;
    }
    w[p][q] = 0.0;
    w[q][p] = 0.0;
    for row in u.iter_mut() {
        let (up, uq) = (row[p], row[q]);
        row[p] = c * up - s * uq;
        row[q] = s * up + c * uq;
    }
}

/// The roots `x + iy` of `a[0] t³ + a[1] t² + a[2] t + a[3]`, the real root
/// first. Returns `false` when `a[0]` is zero, leaving `x` and `y` as they
/// were. A zero leading term of the deflated quadratic leaves its two roots
/// as they were too.
pub fn cubic(a: [f64; 4], x: &mut [f64; 3], y: &mut [f64; 3]) -> bool {
    let mut w = a;
    if w[0] == 0.0 {
        return false;
    }
    y[0] = 0.0;
    if w[3] == 0.0 {
        x[0] = 0.0;
    } else {
        let c = w[0] * 3.0;
        let b = w[2] / c;
        let c = w[1] / c;
        let p = c * c - b;
        let mut q = (0.5 * b - p) * c - w[3] * 0.5 / w[0];
        if q != 0.0 {
            let d = q * q - p * p * p;
            q = if d < 0.0 {
                ((-d).sqrt().atan2(q) / 3.0).cos() * p.sqrt() * 2.0
            } else if d == 0.0 {
                (p.sqrt() * 2.0).copysign(q)
            } else {
                let d1 = d.sqrt().copysign(q) + q;
                let u = d1.abs().powf(1.0 / 3.0).copysign(d1);
                let v = p / u;
                if p < 0.0 {
                    (q + q) / ((u - v) * u + v * v)
                } else {
                    u + v
                }
            };
        }
        x[0] = q - c;
        if x[0].abs() <= w[3].abs() / 3.0 {
            w[1] = x[0] * w[0] + w[1];
            w[2] = x[0] * w[1] + w[2];
        } else {
            let p = w[1];
            w[1] = w[3] / x[0] + w[2];
            w[0] = w[1] / x[0] + p;
            w[2] = w[3];
        }
    }
    let (_, xs) = x.split_at_mut(1);
    let (_, ys) = y.split_at_mut(1);
    quadratic([w[0], w[1], w[2]], xs, ys);
    true
}

/// The roots `x + iy` of `a[0] t² + a[1] t + a[2]`. Leaves `x` and `y` as
/// they were when `a[0]` is zero.
fn quadratic(a: [f64; 3], x: &mut [f64], y: &mut [f64]) {
    if a[0] == 0.0 {
        return;
    }
    if a[2] == 0.0 {
        x[0] = -a[1] / a[0];
        x[1] = 0.0;
        y[0] = 0.0;
        y[1] = 0.0;
        return;
    }
    let p = -a[1] / a[0] * 0.5;
    let q = a[2] / a[0];
    let d = p * p - q;
    if d < 0.0 {
        y[0] = (-d).sqrt();
        y[1] = -y[0];
        x[0] = p;
        x[1] = p;
    } else {
        x[0] = d.sqrt().copysign(p) + p;
        x[1] = q / x[0];
        y[0] = 0.0;
        y[1] = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spd_inverse_inverts_the_leading_block() {
        let mut a = [[0f32; N]; N];
        a[0][..3].copy_from_slice(&[4.0, 2.0, 0.6]);
        a[1][..3].copy_from_slice(&[2.0, 5.0, 1.0]);
        a[2][..3].copy_from_slice(&[0.6, 1.0, 3.0]);
        a[3][3] = 9.0;
        let inverse = spd_inverse(&a, 3).unwrap();
        for i in 0..3 {
            for j in 0..3 {
                let product: f32 = (0..3).map(|k| a[i][k] * inverse[k][j]).sum();
                let identity = if i == j { 1.0 } else { 0.0 };
                assert!((product - identity).abs() < 1e-6, "({i}, {j}): {product}");
            }
        }
        assert!(
            inverse[3]
                .iter()
                .chain(inverse.iter().map(|row| &row[3]))
                .all(|&x| x == 0.0)
        );
    }

    #[test]
    fn spd_inverse_refuses_an_indefinite_matrix() {
        let mut a = [[0f32; N]; N];
        a[0][..2].copy_from_slice(&[1.0, 2.0]);
        a[1][..2].copy_from_slice(&[2.0, 1.0]);
        assert_eq!(spd_inverse(&a, 2), None);
    }

    #[test]
    fn symeig3_gives_descending_eigenpairs() {
        let a = [[2.0, 1.0, 0.5], [1.0, -3.0, 0.25], [0.5, 0.25, 1.0]];
        let (values, vectors) = symeig3(a).unwrap();
        assert!(values[0] >= values[1] && values[1] >= values[2]);
        for j in 0..3 {
            for i in 0..3 {
                let av: f32 = (0..3).map(|k| a[i][k] * vectors[k][j]).sum();
                assert!(
                    (av - values[j] * vectors[i][j]).abs() < 1e-5,
                    "pair {j}, row {i}"
                );
            }
            let norm: f32 = (0..3).map(|i| vectors[i][j] * vectors[i][j]).sum();
            assert!((norm - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn symeig3_keeps_a_diagonal_matrix_in_place() {
        let (values, vectors) =
            symeig3([[1.0, 0.0, 0.0], [0.0, 5.0, 0.0], [0.0, 0.0, 3.0]]).unwrap();
        assert_eq!(values, [5.0, 3.0, 1.0]);
        assert_eq!(vectors, [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    }

    #[test]
    fn cubic_finds_three_real_roots() {
        // (t - 1)(t - 2)(t + 3) = t³ - 7t + 6
        let (mut x, mut y) = ([0.0; 3], [0.0; 3]);
        assert!(cubic([1.0, 0.0, -7.0, 6.0], &mut x, &mut y));
        let mut roots = x;
        roots.sort_by(f64::total_cmp);
        for (root, expected) in roots.iter().zip([-3.0, 1.0, 2.0]) {
            assert!((root - expected).abs() < 1e-12);
        }
        assert_eq!(y, [0.0; 3]);
    }

    #[test]
    fn cubic_leaves_the_roots_when_it_is_not_cubic() {
        let (mut x, mut y) = ([7.0; 3], [8.0; 3]);
        assert!(!cubic([0.0, 1.0, 2.0, 3.0], &mut x, &mut y));
        assert_eq!((x, y), ([7.0; 3], [8.0; 3]));
    }
}
