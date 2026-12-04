//! The records the grid search fits: each station's window and convolved
//! base elements at a common gain, and the delay of every grid point.

use crate::formats::greens::Greens;
use crate::formats::inversion::Parameters;
use crate::formats::waveforms::{Instrument, Station, Waveforms};
use crate::green;

use super::linalg::N;
use super::mechanism::Weights;
use super::signal::{conv, stime};
use super::{Error, RAD, error};

/// A station the inversion fits.
pub(super) struct Record<'a> {
    /// The station's position in `Waveforms::stations`.
    pub(super) index: usize,
    pub(super) station: &'a Station,
    pub(super) instrument: i32,
    pub(super) weight: f32,
    /// The factor from samples times peak to `observed`: the common gain
    /// over the station's, times the weight.
    pub(super) scale: f32,
    pub(super) onset: i32,
    pub(super) velocity: f32,
    /// The record at the common gain, times the weight.
    pub(super) observed: Vec<f32>,
    /// The convolved base elements, `[depth][element]`, at the same gain.
    pub(super) elements: Vec<[Vec<f32>; N]>,
    /// The delay of each grid point, `[point][depth]`, in samples.
    pub(super) delays: Vec<Vec<i32>>,
}

/// The sizes and constants every stage shares.
pub(super) struct Setup {
    pub(super) nt: usize,
    pub(super) nm: usize,
    pub(super) dt: f32,
    pub(super) points: Vec<(f32, f32)>,
}

/// A subevent's grid point: onset sample from 1, point and depth from 0.
#[derive(Clone, Copy)]
pub(super) struct Best {
    pub(super) i: i32,
    pub(super) l: usize,
    pub(super) k: usize,
}

/// The fitted length in samples and the source time function.
pub(super) fn setup(p: &Parameters, greens: &Greens) -> Result<(Setup, Vec<f32>), Error> {
    let dt = greens.dt;
    let nt = (p.length / dt + 0.5) as i32;
    if nt < 1 {
        return Err(error(format!("length {} s is under one sample", p.length)));
    }
    let setup = Setup {
        nt: nt as usize,
        nm: p.basis.elements(),
        dt,
        points: p.grid.points(),
    };
    let source = stime(setup.nt, dt, p.time_function);
    Ok((setup, source))
}

/// The synthetic of weights `w` at grid point `at` on record `r`, as
/// `observed`.
pub(super) fn synthetic(r: &Record, setup: &Setup, at: Best, w: &Weights) -> Vec<f32> {
    let nt = setup.nt;
    let isf = at.i + r.delays[at.l][at.k] - 1;
    (1..=nt as i32)
        .map(|i| {
            let i1 = i - isf;
            let mut s = 0f32;
            if i1 >= 1 && i1 as usize <= nt {
                for n1 in 0..setup.nm {
                    s += w[n1] * r.elements[at.k][n1][i1 as usize - 1];
                }
            }
            s
        })
        .collect()
}

/// The stations `green` kept, in order, less those with weight 0.
pub(super) fn records<'a>(
    p: &Parameters,
    waveforms: &'a Waveforms,
    greens: &Greens,
    setup: &Setup,
    source: &[f32],
) -> Result<Vec<Record<'a>>, Error> {
    let mut traces = greens.stations.iter();
    let mut weights = p.weights.iter().copied().chain(std::iter::repeat(0.0));
    let mut records = Vec::new();
    for (index, station) in waveforms.stations.iter().enumerate() {
        if green::is_skipped(station) {
            continue;
        }
        let Some(trace) = traces.next() else { break };
        let weight = weights.next().unwrap_or(0.0);
        if weight == 0.0 {
            continue;
        }
        let name = || green::short_name(station);
        let instrument = station.instrument.code();
        let gain = match station.instrument {
            Instrument::Wwssn { magnification, .. } => magnification,
            Instrument::Gdsn { magnification, .. } => magnification * 1.0e4,
        };
        let wt = (1.0e4 / gain) * weight;
        let onset = station.onset + p.shift;
        let observed = (0..setup.nt)
            .map(|i| {
                let i1 = ((onset as f32 + (i as f32 * setup.dt) / station.dt) + 1.5) as i32;
                if i1 > 0 && i1 as usize <= station.samples.len() {
                    (station.samples[i1 as usize - 1] * station.peak) * wt
                } else {
                    0.0
                }
            })
            .collect();
        let elements = trace
            .depths
            .iter()
            .map(|depth| {
                std::array::from_fn(|n| {
                    if n >= setup.nm {
                        return Vec::new();
                    }
                    conv(&depth[n], source, setup.nt)
                        .into_iter()
                        .map(|y| (y * wt) * setup.dt)
                        .collect()
                })
            })
            .collect();
        let velocity = match station.phase {
            1 | 4 => greens.vp,
            2 | 3 => greens.vs,
            phase => {
                return Err(error(format!(
                    "station {}: phase {phase} is not 1 to 4",
                    name().trim_end()
                )));
            }
        };
        let delays = setup
            .points
            .iter()
            .map(|&(fr, ffi)| {
                (1..=greens.nk as i32)
                    .map(|k| delay(station, velocity, greens, fr, ffi, k) / setup.dt)
                    .map(|d| d.round() as i32)
                    .collect()
            })
            .collect();
        records.push(Record {
            index,
            station,
            instrument,
            weight,
            scale: wt,
            onset,
            velocity,
            observed,
            elements,
            delays,
        });
    }
    Ok(records)
}

/// The travel-time difference, in seconds, between grid point `(fr, ffi)`
/// at depth `k` and the hypocentre.
fn delay(station: &Station, v: f32, greens: &Greens, fr: f32, ffi: f32, k: i32) -> f32 {
    let p = station.slowness;
    let az = (station.azimuth - ffi) * RAD;
    let dip = greens.dip * RAD;
    -((fr * p) * az.cos())
        - (greens.dk * (k - greens.k0) as f32)
            * (((1.0 / (v * v) - p * p).sqrt() * dip.sin()) + (p * dip.cos()) * az.sin())
}
