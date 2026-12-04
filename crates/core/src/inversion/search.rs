//! The grid search: each subevent is the grid point, onset and weights that
//! best fit the residual records. With more than one subevent, two more
//! rounds refit each one against the records with the others removed.

use crate::formats::greens::Greens;
use crate::formats::inversion::Parameters;
use crate::formats::solution::Subevent;

use super::linalg::{Matrix, N};
use super::mechanism::{self, Weights, Zmom};
use super::record::{Best, Record, Setup, synthetic};
use super::signal::corr;
use super::solution::{dcp, mechanism};
use super::{Error, error};

pub(super) struct Search {
    pub(super) rounds: Vec<Vec<Subevent>>,
    pub(super) weights: Vec<Weights>,
    pub(super) convergence: Vec<f32>,
    /// The residuals, as `observed`.
    pub(super) residuals: Vec<Vec<f32>>,
    pub(super) xp: f32,
}

pub(super) fn search(
    p: &Parameters,
    greens: &Greens,
    setup: &Setup,
    records: &[Record],
    rww: &[Matrix],
    arww: &[Matrix],
    xpower: f32,
) -> Result<Search, Error> {
    let (nt, nm, dt) = (setup.nt, setup.nm, setup.dt);
    let ne = p.spans.len();
    let rounds = if ne > 1 { 3 } else { 1 };
    let mut x: Vec<Vec<f32>> = records.iter().map(|r| r.observed.clone()).collect();
    let mut syn = vec![vec![vec![0f32; nt]; records.len()]; ne];
    let mut rwx = vec![vec![[const { Vec::new() }; N]; greens.nk]; records.len()];
    let mut aop = vec![[0f32; N]; ne];
    let mut best: Vec<Option<Best>> = vec![None; ne];
    let mut eror = vec![1f32];
    // The reference keeps these between grid points and subevents.
    let mut zmom = Zmom::default();
    let mut il = 0;
    let mut rh1 = [0f32; N];
    let mut xp = 0f32;
    let mut out = Vec::new();
    for round in 1..=rounds {
        let mut subevents = Vec::new();
        for ns in 0..ne {
            let mut opt = 0f32;
            let (mut rww0, mut rwx0) = (0f32, 0f32);
            for (j, r) in records.iter().enumerate() {
                if round != 1 {
                    for i in 0..nt {
                        let s = syn[ns][j][i];
                        x[j][i] += s;
                        rww0 += s * s;
                        rwx0 += x[j][i] * s;
                    }
                }
                for (k, elements) in r.elements.iter().enumerate() {
                    for n in 0..nm {
                        rwx[j][k][n] = corr(&elements[n], &x[j]);
                    }
                }
            }
            if round >= 3 {
                opt = (rwx0 * rwx0) / rww0;
                let am = rwx0 / rww0;
                for v in &mut aop[ns][..nm] {
                    *v = am * *v;
                }
            }
            for k in 0..greens.nk {
                let kk = k as i32 + 1 - greens.k0;
                for (l, &(fr, _)) in setup.points.iter().enumerate() {
                    let is1 = ((((fr * fr + (kk * kk) as f32 * (greens.dk * greens.dk)).sqrt()
                        / p.max_velocity)
                        / dt)
                        + 1.5) as i32;
                    let is2 = (p.spans[ns] / dt + 1.5) as i32;
                    for i in is1..=is2.min(nt as i32) {
                        let mut rh0 = [0f32; N];
                        for (n, sum) in rh0.iter_mut().enumerate().take(nm) {
                            for (j, r) in records.iter().enumerate() {
                                let at = i + r.delays[l][k];
                                if at >= 1 && at as usize <= nt {
                                    *sum += rwx[j][k][n][at as usize - 1];
                                }
                            }
                        }
                        let mut rh = [0f32; N];
                        for n in 0..nm {
                            for n1 in 0..nm {
                                rh[n] += arww[k][n][n1] * rh0[n1];
                            }
                        }
                        let mut obj = 0f32;
                        for n1 in 0..nm {
                            obj += rh0[n1] * rh[n1];
                        }
                        rh1[..nm].copy_from_slice(&rh[..nm]);
                        if p.basis.is_double_couple() {
                            if let Some(flag) = zmom.solve(&arww[k], &rww[k], &rh, &mut rh1) {
                                il = flag;
                            }
                            if il != 0 {
                                continue;
                            }
                            let mut dobj = 0f32;
                            for n1 in 0..nm {
                                for n2 in 0..nm {
                                    dobj +=
                                        (rww[k][n1][n2] * (rh1[n1] - rh[n1])) * (rh1[n2] - rh[n2]);
                                }
                            }
                            obj -= dobj;
                            if obj < 0.0 {
                                obj = 0.0;
                            }
                        }
                        if !(obj <= opt) {
                            best[ns] = Some(Best { i, l, k });
                            opt = obj;
                            aop[ns][..nm].copy_from_slice(&rh1[..nm]);
                        }
                    }
                }
            }
            let b = best[ns]
                .ok_or_else(|| error(format!("subevent {}: no grid point fits", ns + 1)))?;
            if round == 1 {
                eror.push(eror[ns] - opt / xpower);
            }
            let dc = dcp(&aop[ns])?;
            xp = 0.0;
            for (j, r) in records.iter().enumerate() {
                syn[ns][j] = synthetic(r, setup, b, &aop[ns]);
                for (x, s) in x[j].iter_mut().zip(&syn[ns][j]) {
                    *x -= s;
                    xp += *x * *x;
                }
            }
            let (distance, azimuth) = setup.points[b.l];
            subevents.push(Subevent {
                time: dt * (b.i - 1) as f32,
                distance,
                azimuth,
                offset: greens.dk * (b.k as i32 + 1 - greens.k0) as f32,
                mechanism: mechanism(&dc, &aop[ns], p.basis),
                variance: xp / xpower,
                tensor: mechanism::columns(&aop[ns]),
                axis: dc.axis,
            });
        }
        out.push(subevents);
    }
    Ok(Search {
        rounds: out,
        weights: aop,
        convergence: eror[1..].to_vec(),
        residuals: x,
        xp,
    })
}
