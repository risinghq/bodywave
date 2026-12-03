//! `mom3`: the slip on a fault plane divided in cells. Each cell slips in two
//! directions, 45 degrees either side of the mean rake, over a few time
//! windows that start when the rupture front reaches it. Nonnegative least
//! squares fits the records, with a Laplacian smoothing the slip between
//! neighbouring cells. The Green functions and synthetics follow the
//! reference's `f32` operations; the solve runs on the normal equations in
//! `f64` and rounds its moments to `f32`. Smoothing between time windows and
//! free edges go past `mom3`; with neither, the system is `mom3`'s.

mod abic;
mod nnls;
mod record;
mod roughness;
mod search;
mod system;
mod tsunami;

use std::fmt;

pub use search::{Searched, search};

use crate::formats::slip::{Cell, Edge, Gauge, Parameters, Slip, Station as Fitted, Subevent};
use crate::formats::solution::Fit;
use crate::formats::structure::Structure;
use crate::formats::waveforms::Waveforms;
use crate::green::RAD;
use record::{Record, records};
use system::{Solution, System, system};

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

fn error(message: impl Into<String>) -> Error {
    Error {
        message: message.into(),
    }
}

/// The inversion with the weights in `p`.
pub fn invert(p: &Parameters, structure: &Structure, waveforms: &Waveforms) -> Result<Slip, Error> {
    solve(
        p,
        &system(p, structure, waveforms)?,
        p.smoothing,
        p.temporal,
        None,
    )
}

/// `waveforms` with each fitted window holding the synthetic of subevents
/// with `moments`, one per subevent of `grid(p)` in its order, in 1e18 N m.
/// Samples outside the windows and stations of weight 0 stay as they are.
/// Inverting the result shows how well the stations resolve a slip pattern.
pub fn forward(
    p: &Parameters,
    structure: &Structure,
    waveforms: &Waveforms,
    moments: &[f32],
) -> Result<Waveforms, Error> {
    let subevents = grid(p);
    if moments.len() != subevents.len() {
        return Err(error(format!(
            "{} moments for {} subevents",
            moments.len(),
            subevents.len()
        )));
    }
    let (_, records) = records(p, structure, waveforms, &subevents)?;
    let nwx = p.windows * p.strike_axis.count;
    let mut synthetic = waveforms.clone();
    for r in &records {
        let samples = &mut synthetic.stations[r.station].samples;
        for (i, y) in r.synthetic(moments, nwx).into_iter().enumerate() {
            let sample = usize::try_from(i as i32 + r.fit.onset)
                .ok()
                .and_then(|i| samples.get_mut(i));
            if let Some(sample) = sample {
                *sample = y / r.scale;
            }
        }
    }
    Ok(synthetic)
}

/// `start` is passed to `fnnls` as its first guess.
fn solve(
    p: &Parameters,
    system: &System,
    smoothing: f32,
    temporal: f32,
    start: Option<&[f32]>,
) -> Result<Slip, Error> {
    let rd0 = system.rd0;
    let ne = system.subevents.len();
    let nij = system.rows();
    let beta = system.beta(&system.spatial, smoothing);
    let beta_t = system.beta(&system.temporal, temporal);
    // `mom3` has no temporal rows; leaving them out at 0 keeps its row count.
    let temporal_rows = if beta_t > 0.0 {
        system.temporal.rows.len()
    } else {
        0
    };
    let nijk = nij + system.spatial.rows.len() + temporal_rows;
    let nwx = p.windows * p.strike_axis.count;
    let Solution { moments: mo, rnorm } = system.solution(beta, beta_t, start)?;

    let subevents: Vec<Subevent> = system
        .subevents
        .iter()
        .zip(&mo)
        .map(|(e, &moment)| Subevent { moment, ..*e })
        .collect();
    let (mut smom1, mut smom2) = (0f32, 0f32);
    for e in &subevents {
        smom1 += e.moment * (e.rake * RAD).cos();
        smom2 += e.moment * (e.rake * RAD).sin();
    }
    let mut err = 0f32;
    let stations: Vec<Fitted> = system
        .records
        .iter()
        .map(|r| {
            let y = r.synthetic(&mo, nwx);
            for (x, y) in r.x.iter().zip(&y) {
                err += (x - y) * (x - y);
            }
            fitted(r, &y)
        })
        .collect();
    let tsunami = system.tsunami.as_ref().map(|t| Gauge {
        record: t.record.clone(),
        start: t.start,
        interval: t.interval,
        observed: t.observed.clone(),
        synthetic: t.synthetic(&mo),
    });
    // The ABIC weighs every data row, the tsunami's among them.
    let mut misfit = err;
    if let (Some(t), Some(gauge)) = (&system.tsunami, &tsunami) {
        for (o, y) in gauge.observed.iter().zip(&gauge.synthetic) {
            misfit += (t.scale * (o - y)).powi(2);
        }
    }
    let abic = if beta == 0.0 {
        0.0
    } else {
        let smooth = (beta * beta) * system.spatial.squares as f32;
        nijk as f32 * misfit.ln() - ne as f32 * (smooth.ln() - (rd0 + smooth).ln())
    };
    let moment = (smom1 * smom1 + smom2 * smom2).sqrt() * 1.0e18;
    Ok(Slip {
        parameters: Parameters {
            smoothing,
            temporal,
            ..p.clone()
        },
        structure: system.structure.clone(),
        mismatched: system.mismatched,
        stations,
        data: nij,
        equations: nijk,
        cells: cells(p, &subevents, system.rigidity),
        subevents,
        tsunami,
        variance: err / system.xp,
        abic,
        rnorm,
        moment,
        magnitude: (moment.log10() - 9.1) / 1.5,
        rake: smom2.atan2(smom1) / RAD,
        rigidity: system.rigidity,
    })
}

fn check(p: &Parameters) -> Result<(), Error> {
    if p.strike_axis.count == 0 || p.dip_axis.count == 0 || p.windows == 0 {
        return Err(error("the fault needs at least one cell and one window"));
    }
    if !(p.dt > 0.0 && p.strike_axis.spacing > 0.0 && p.dip_axis.spacing > 0.0 && p.velocity > 0.0)
    {
        return Err(error(
            "dt, the cell sizes and the rupture velocity must be positive",
        ));
    }
    if !p.nt.is_power_of_two() {
        return Err(error(format!("nt = {} is not a power of two", p.nt)));
    }
    if (p.length / p.dt + 0.5) as usize == 0 {
        return Err(error("the window holds no sample"));
    }
    if !(p.smoothing >= 0.0 && p.temporal >= 0.0) {
        return Err(error("the smoothing weights must not be negative"));
    }
    // With every side free, a uniform slip has no roughness and the prior
    // has no inverse.
    if [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right]
        .iter()
        .all(|e| p.free_edges.contains(e))
    {
        return Err(error("at least one edge of the fault must stay fixed"));
    }
    Ok(())
}

/// The subevents with no moment yet, numbered with the time window fastest,
/// then along strike, then the slip direction, then down dip.
pub fn grid(p: &Parameters) -> Vec<Subevent> {
    let (sx, sy) = (p.strike_axis, p.dip_axis);
    let mut subevents = Vec::new();
    for j in 1..=sy.count as i32 {
        for side in 1..=2 {
            for i in 1..=sx.count as i32 {
                for k in 0..p.windows {
                    let x = sx.spacing * (i - sx.reference) as f32;
                    let y = sy.spacing * (j - sy.reference) as f32;
                    subevents.push(Subevent {
                        time: ((x * x + y * y).sqrt() / p.velocity + p.delay) + k as f32 * p.lag,
                        x,
                        y,
                        moment: 0.0,
                        rake: (p.rake - 135.0) + (90 * side) as f32,
                    });
                }
            }
        }
    }
    subevents
}

/// Metres of slip on a cell per 1e18 N m: the moment over the rigidity and
/// the cell area in km².
fn metres(p: &Parameters, rigidity: f32) -> f32 {
    1e12 / (rigidity * p.strike_axis.spacing * p.dip_axis.spacing)
}

/// The moment and rake of each cell, along strike outer.
fn cells(p: &Parameters, subevents: &[Subevent], rigidity: f32) -> Vec<Cell> {
    let (sx, sy) = (p.strike_axis, p.dip_axis);
    let metres = metres(p, rigidity);
    let mut sums = vec![(0f32, 0f32); sx.count * sy.count];
    for e in subevents {
        let (l, k) = roughness::cell(p, e);
        let sum = &mut sums[(l as usize - 1) * sy.count + k as usize - 1];
        sum.0 += e.moment * (e.rake * RAD).cos();
        sum.1 += e.moment * (e.rake * RAD).sin();
    }
    let mut cells = Vec::new();
    for l in 1..=sx.count as i32 {
        for k in 1..=sy.count as i32 {
            let (slx, sly) = sums[(l as usize - 1) * sy.count + k as usize - 1];
            let moment = (slx * slx + sly * sly).sqrt();
            cells.push(Cell {
                x: (l - sx.reference) as f32 * sx.spacing,
                y: (k - sy.reference) as f32 * sy.spacing,
                moment,
                rake: sly.atan2(slx) / RAD,
                slip: moment * metres,
            });
        }
    }
    cells
}

fn fitted(r: &Record, y: &[f32]) -> Fitted {
    let weight = r.fit.weight;
    let observed: Vec<f32> = r.x.iter().map(|x| x / weight).collect();
    let synthetic: Vec<f32> = y.iter().map(|y| y / weight).collect();
    let residual = observed
        .iter()
        .zip(&synthetic)
        .map(|(o, s)| o - s)
        .collect();
    Fitted {
        fit: Fit {
            observed,
            residual,
            ..r.fit.clone()
        },
        synthetic,
    }
}
