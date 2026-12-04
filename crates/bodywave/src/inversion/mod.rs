//! `inversion`: the multiple-shock grid search. Each subevent is the grid
//! point, onset and moment tensor whose synthetics best fit the residual
//! records. With more than one subevent, two more rounds refit each one
//! against the records with the others removed.
//!
//! The port matches the gfortran build bit for bit, so it keeps the
//! reference's f32 constants, its order of operations, and comparisons
//! written so that NaN takes the same branch.
#![allow(
    clippy::approx_constant,
    clippy::needless_range_loop,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::assign_op_pattern,
    reason = "bit parity with the reference build"
)]

pub mod linalg;
pub mod mechanism;
mod record;
mod search;
mod signal;
mod solution;

use std::fmt;

pub(crate) use signal::{conv, stime};

use crate::formats::greens::Greens;
use crate::formats::inversion::Parameters;
use crate::formats::solution::Solution;
use crate::formats::waveforms::Waveforms;
use linalg::N;
use mechanism::Weights;
use record::{Best, records, setup, synthetic};
use search::search;
use solution::solution;

const RAD: f32 = 0.01745329;

#[derive(Debug, PartialEq)]
pub struct Error {
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

fn error(message: String) -> Error {
    Error { message }
}

/// A point source: the onset in seconds, the grid point and depth counted
/// from 0, and the base-element weights.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Source {
    pub time: f32,
    pub point: usize,
    pub depth: usize,
    pub weights: Weights,
}

/// The records the inversion would read for `sources`: each station it
/// fits gets the sum of their synthetics, sampled at the Green's function
/// interval from its onset. The other stations are unchanged. Inverting the
/// result fits it with no residual when the sources lie on the grid and fit
/// the basis.
pub fn forward(
    p: &Parameters,
    waveforms: &Waveforms,
    greens: &Greens,
    sources: &[Source],
) -> Result<Waveforms, Error> {
    let (setup, source) = setup(p, greens)?;
    let records = records(p, waveforms, greens, &setup, &source)?;
    let mut out = waveforms.clone();
    for r in &records {
        let mut s = vec![0f32; setup.nt];
        for src in sources {
            if src.point >= setup.points.len() || src.depth >= greens.nk {
                return Err(error(format!(
                    "source at point {} depth {} is off the grid",
                    src.point, src.depth
                )));
            }
            let at = Best {
                i: (src.time / setup.dt).round() as i32 + 1,
                l: src.point,
                k: src.depth,
            };
            for (sum, v) in s.iter_mut().zip(synthetic(r, &setup, at, &src.weights)) {
                *sum += v;
            }
        }
        let wt = r.scale;
        let peak = s.iter().fold(0f32, |m, v| m.max((v / wt).abs()));
        let peak = if peak > 0.0 { peak } else { 1.0 };
        let station = &mut out.stations[r.index];
        let len = (r.onset + setup.nt as i32).max(station.onset).max(0) as usize;
        let mut samples = vec![0f32; len];
        for (i, v) in s.iter().enumerate() {
            if let Ok(at) = usize::try_from(r.onset + i as i32)
                && at < len
            {
                samples[at] = v / wt / peak;
            }
        }
        station.dt = setup.dt;
        station.peak = peak;
        station.samples = samples;
    }
    Ok(out)
}

pub fn invert(p: &Parameters, waveforms: &Waveforms, greens: &Greens) -> Result<Solution, Error> {
    let (setup, source) = setup(p, greens)?;
    let records = records(p, waveforms, greens, &setup, &source)?;
    let mut rww = vec![[[0f32; N]; N]; greens.nk];
    let mut xpower = 0f32;
    for r in &records {
        for (k, elements) in r.elements.iter().enumerate() {
            for n1 in 0..setup.nm {
                for n2 in 0..setup.nm {
                    for i in 0..setup.nt {
                        rww[k][n1][n2] += elements[n1][i] * elements[n2][i];
                    }
                }
            }
        }
        for x in &r.observed {
            xpower += x * x;
        }
    }
    let arww = rww
        .iter()
        .enumerate()
        .map(|(k, m)| {
            linalg::spd_inverse(m, setup.nm).ok_or_else(|| {
                error(format!(
                    "depth {}: normal equations not positive definite, from {} {}; \
                     prep's report shows the stations it skipped",
                    k + 1,
                    records.len(),
                    if records.len() == 1 {
                        "record"
                    } else {
                        "records"
                    }
                ))
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let search = search(p, greens, &setup, &records, &rww, &arww, xpower)?;
    solution(p, greens, &setup, source, &records, &arww, search, xpower)
}
