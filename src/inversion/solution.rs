//! The solution a search ends in: the summed mechanism, its deviation, and
//! the fit at each station.

use crate::formats::greens::Greens;
use crate::formats::inversion::{Basis, Parameters};
use crate::formats::solution::{Fit, Mechanism, Solution};
use crate::green;

use super::linalg::{Matrix, N};
use super::mechanism::{self, DoubleCouple, Weights};
use super::record::{Record, Setup};
use super::search::Search;
use super::{Error, error};

#[allow(clippy::too_many_arguments)]
pub(super) fn solution(
    p: &Parameters,
    greens: &Greens,
    setup: &Setup,
    source: Vec<f32>,
    records: &[Record],
    arww: &[Matrix],
    search: Search,
    xpower: f32,
) -> Result<Solution, Error> {
    let nm = setup.nm;
    let mut total = [0f32; N];
    for weights in &search.weights {
        for n in 0..nm {
            total[n] += weights[n];
        }
    }
    let nfree = setup.nt as i32 * records.len() as i32 - (nm * p.spans.len()) as i32;
    let sx = search.xp / nfree as f32;
    let at_h0 = usize::try_from(greens.k0 - 1)
        .ok()
        .and_then(|k| arww.get(k))
        .copied()
        .unwrap_or_default();
    let mut total1 = [0f32; N];
    for n in 0..nm {
        total1[n] = total[n] + (at_h0[n][n] * sx).sqrt().abs().copysign(total[n]);
    }
    let dc1 = dcp(&total1)?;
    let dc = dcp(&total)?;
    let m1 = mechanism(&dc1, &total1, p.basis);
    let m = mechanism(&dc, &total, p.basis);
    let stations = records
        .iter()
        .zip(&search.residuals)
        .map(|(r, residual)| Fit {
            name: green::short_name(r.station),
            instrument: r.instrument,
            phase: r.station.phase,
            component: r.station.component,
            azimuth: r.station.azimuth,
            back_azimuth: r.station.back_azimuth,
            distance: r.station.distance,
            slowness: r.station.slowness,
            spreading: r.station.spreading,
            weight: r.weight,
            onset: r.onset,
            velocity: r.velocity,
            observed: r.observed.iter().map(|x| x / r.weight).collect(),
            residual: residual.iter().map(|x| x / r.weight).collect(),
        })
        .collect();
    Ok(Solution {
        title: p.title.clone(),
        structure: greens.title.clone(),
        dt: setup.dt,
        h0: greens.h0,
        dip: greens.dip,
        basis: p.basis,
        shift: p.shift,
        time_function: p.time_function,
        max_velocity: p.max_velocity,
        spans: p.spans.clone(),
        source,
        dk: greens.dk,
        nk: greens.nk,
        k0: greens.k0,
        points: setup.points.clone(),
        stations,
        rounds: search.rounds,
        convergence: search.convergence,
        variance: search.xp / xpower,
        total: m,
        deviation: Mechanism {
            moment: m1.moment - m.moment,
            second: m1.second - m.second,
            strike: m1.strike - m.strike,
            dip: m1.dip - m.dip,
            slip: m1.slip - m.slip,
        },
        tensor: mechanism::columns(&total),
        axis: dc.axis,
        magnitude: (m.moment.log10() + 8.9) / 1.5,
    })
}

pub(super) fn dcp(v: &Weights) -> Result<DoubleCouple, Error> {
    mechanism::dcp(v).ok_or_else(|| error("eigenvalues of a moment tensor did not converge".into()))
}

/// The mechanism a report prints. Under [`Basis::MomentTensor`] the second
/// value is the isotropic weight rather than the non-double-couple part.
pub(super) fn mechanism(dc: &DoubleCouple, v: &Weights, basis: Basis) -> Mechanism {
    Mechanism {
        moment: dc.moment,
        second: if basis == Basis::MomentTensor {
            v[5]
        } else {
            dc.non_dc
        },
        strike: dc.strike,
        dip: dc.dip,
        slip: dc.slip,
    }
}
