//! `mom3`: the slip on a fault plane divided in cells. Each cell slips in two
//! directions, 45 degrees either side of the mean rake, over a few time
//! windows that start when the rupture front reaches it. Nonnegative least
//! squares fits the records, with a Laplacian smoothing the slip between
//! neighbouring cells. Every value follows the reference's `f32` operations
//! in its order, so `fort.24` and `fort.37` match its build bit for bit.

mod abic;
mod nnls;

use std::fmt;

use crate::formats::inversion::{Shape, TimeFunction};
use crate::formats::slip::{Cell, Parameters, Search, Slip, Station as Fitted, Subevent, Trial};
use crate::formats::solution::Fit;
use crate::formats::structure::Structure;
use crate::formats::waveforms::{Station, Waveforms};
use crate::green::{Mechanism, Model, RAD, Sampling, short_name};
use crate::inversion::{conv, stime};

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

/// A station the inversion fits.
struct Record {
    fit: Fit,
    /// The window times the weight.
    x: Vec<f32>,
    /// The synthetic of a unit subevent, one per row of cells and slip
    /// direction: it does not change along strike or between windows.
    w: Vec<Vec<f32>>,
    /// Samples each subevent arrives after the reference cell.
    lags: Vec<i32>,
}

/// The system up to the smoothing weight, which `solve` adds.
struct System {
    structure: String,
    /// In Pa, of the layer the Green's functions radiate from.
    rigidity: f32,
    mismatched: usize,
    /// Samples per record.
    nn: usize,
    subevents: Vec<Subevent>,
    records: Vec<Record>,
    /// The data rows by columns, `nn` per record, one column per subevent.
    data: Vec<f32>,
    /// The weighted records, one row per sample.
    rh: Vec<f32>,
    /// The sum of squares of `rh` and of `data`.
    xp: f32,
    rd0: f32,
    nsm0: i32,
    neighbours: Vec<Vec<usize>>,
    /// The normal equations of the data rows, which every weight shares.
    normal: nnls::Normal,
}

impl System {
    fn rows(&self) -> usize {
        self.rh.len()
    }

    /// The weight of the smoothing rows for a smoothing relative to the data.
    fn beta(&self, smoothing: f32) -> f32 {
        ((self.rd0 / self.nsm0 as f32) * smoothing).sqrt()
    }
}

/// `mom3` with the smoothing weight `p.smoothing`.
pub fn invert(p: &Parameters, structure: &Structure, waveforms: &Waveforms) -> Result<Slip, Error> {
    solve(p, &system(p, structure, waveforms)?, p.smoothing)
}

/// Inverts with smoothing weights 10^(k/4) from 0.001 to 100 and keeps the
/// one of least ABIC. `p.smoothing` is not read.
pub fn search(
    p: &Parameters,
    structure: &Structure,
    waveforms: &Waveforms,
) -> Result<Search, Error> {
    let system = system(p, structure, waveforms)?;
    let prior = abic::Prior::new(&system.normal.ata, system.rows(), &system.neighbours);
    let mut best: Option<(f64, Slip)> = None;
    let mut trials = Vec::new();
    for k in -12..=8 {
        let smoothing = 10f32.powf(k as f32 / 4.0);
        let slip = solve(p, &system, smoothing)?;
        let beta = system.beta(smoothing);
        let abic = prior
            .abic(beta, slip.rnorm)
            .ok_or_else(|| error("ABIC: the normal matrix is not positive definite"))?;
        trials.push(Trial { smoothing, abic });
        if best.as_ref().is_none_or(|(least, _)| abic < *least) {
            best = Some((abic, slip));
        }
    }
    let (_, slip) = best.expect("the search tries at least one weight");
    Ok(Search { slip, trials })
}

fn system(p: &Parameters, structure: &Structure, waveforms: &Waveforms) -> Result<System, Error> {
    check(p)?;
    let nn = (p.length / p.dt + 0.5) as usize;
    let subevents = grid(p);
    let model = Model::new(structure, Sampling { nt: p.nt, dt: p.dt });
    let source = stime(
        nn,
        p.dt,
        TimeFunction {
            shape: Shape::Trapezoid,
            t1: p.rise,
            t2: p.rise,
        },
    );
    let mismatched = waveforms.stations.iter().filter(|s| s.dt != p.dt).count();
    let mut records = Vec::new();
    for (m, station) in waveforms.stations.iter().enumerate() {
        let weight = p.weights.get(m).copied().unwrap_or(0.0);
        if weight != 0.0 {
            records.push(record(p, &model, &subevents, &source, station, weight)?);
        }
    }
    let ne = subevents.len();
    let nij = records.len() * nn;
    let nwx = p.windows * p.strike_axis.count;
    let mut data = vec![0f32; nij * ne];
    let mut rh = vec![0f32; nij];
    let (mut xp, mut rd0) = (0f32, 0f32);
    let mut k = 0;
    for r in &records {
        for i in 0..nn {
            xp += r.x[i] * r.x[i];
            for n in 0..ne {
                let value = delayed(&r.w[n / nwx], i, r.lags[n]);
                data[k + n * nij] = value;
                rd0 += value * value;
            }
            rh[k] = r.x[i];
            k += 1;
        }
    }
    let (nsm0, neighbours) = smoothing(p, &subevents);
    let columns = nnls::Columns {
        values: &data,
        m: nij,
        n: ne,
    };
    let normal = nnls::Normal::new(&columns, &rh, 0..nij);
    Ok(System {
        normal,
        structure: structure.title.clone(),
        rigidity: model.rigidity(p.h0),
        mismatched,
        nn,
        subevents,
        records,
        data,
        rh,
        xp,
        rd0,
        nsm0,
        neighbours,
    })
}

fn solve(p: &Parameters, system: &System, smoothing: f32) -> Result<Slip, Error> {
    let System { nn, nsm0, rd0, .. } = *system;
    let ne = system.subevents.len();
    let nij = system.rows();
    let nijk = nij + ne;
    let nwx = p.windows * p.strike_axis.count;
    // The data rows, then one smoothing row per subevent, by columns.
    let mut rw = vec![0f32; nijk * ne];
    for n in 0..ne {
        rw[n * nijk..n * nijk + nij].copy_from_slice(&system.data[n * nij..(n + 1) * nij]);
    }
    let mut rh = system.rh.clone();
    rh.resize(nijk, 0.0);
    let beta = system.beta(smoothing);
    for (n, near) in system.neighbours.iter().enumerate() {
        let row = nij + n;
        rw[row + n * nijk] = 4.0 * beta;
        for &m in near {
            rw[row + m * nijk] = -beta;
        }
    }
    let columns = nnls::Columns {
        values: &rw,
        m: nijk,
        n: ne,
    };
    let mut normal = system.normal.clone();
    normal.add(&columns, &rh, nij..nijk);
    let (mo, rnorm) =
        nnls::fnnls(&columns, &rh, normal).map_err(|_| error("mom3: fnnls did not converge"))?;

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
            let y: Vec<f32> = (0..nn)
                .map(|i| {
                    let mut y = 0f32;
                    for (n, e) in subevents.iter().enumerate() {
                        if let Some(w) = lagged(&r.w[n / nwx], i, r.lags[n]) {
                            y += w * e.moment;
                        }
                    }
                    y
                })
                .collect();
            for (x, y) in r.x.iter().zip(&y) {
                err += (x - y) * (x - y);
            }
            fitted(r, &y)
        })
        .collect();
    let abic = if beta == 0.0 {
        0.0
    } else {
        let smooth = (beta * beta) * nsm0 as f32;
        nijk as f32 * err.ln() - ne as f32 * (smooth.ln() - (rd0 + smooth).ln())
    };
    let moment = (smom1 * smom1 + smom2 * smom2).sqrt() * 1.0e18;
    Ok(Slip {
        parameters: Parameters {
            smoothing,
            ..p.clone()
        },
        structure: system.structure.clone(),
        mismatched: system.mismatched,
        stations,
        data: nij,
        cells: cells(p, &subevents, system.rigidity),
        subevents,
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
    Ok(())
}

/// The subevents with no moment yet, numbered with the time window fastest,
/// then along strike, then the slip direction, then down dip.
fn grid(p: &Parameters) -> Vec<Subevent> {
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

fn record(
    p: &Parameters,
    model: &Model,
    subevents: &[Subevent],
    source: &[f32],
    station: &Station,
    weight: f32,
) -> Result<Record, Error> {
    let nn = source.len();
    let ray = model.ray(station).map_err(|e| error(e.to_string()))?;
    let v = model.velocity(&ray, p.h0);
    let wt = (1.0e4 / ray.ds) * weight;
    let onset = station.onset + (p.start / p.dt) as i32;
    let x: Vec<f32> = (1..=nn as i32)
        .map(|i| match usize::try_from(i + onset) {
            Ok(i1) if i1 >= 1 && i1 <= station.samples.len() => {
                (station.samples[i1 - 1] * station.peak) * wt
            }
            _ => 0.0,
        })
        .collect();
    let w = (0..2 * p.dip_axis.count)
        .map(|block| {
            let e = &subevents[block * p.windows * p.strike_axis.count];
            let h = p.h0 + e.y * (p.dip * RAD).sin();
            let trace = model.trace(&ray, h, Mechanism::new(p.strike, p.dip, e.rake));
            conv(&trace, source, nn)
                .iter()
                .map(|&s| (s * wt) * p.dt)
                .collect()
        })
        .collect();
    let (slowness, along) = (station.slowness, (station.azimuth - p.strike) * RAD);
    let vertical = (1.0 / (v * v) - slowness * slowness).sqrt();
    let lags = subevents
        .iter()
        .map(|e| {
            let dly1 = -((e.x * slowness) * along.cos());
            let dly2 = -(e.y
                * (vertical * (p.dip * RAD).sin()
                    + (slowness * (p.dip * RAD).cos()) * along.sin()));
            (((e.time + dly1) + dly2) / p.dt).round() as i32
        })
        .collect();
    let fit = Fit {
        name: short_name(station),
        instrument: station.instrument.code(),
        phase: station.phase,
        component: station.component,
        azimuth: station.azimuth,
        back_azimuth: station.back_azimuth,
        distance: station.distance,
        slowness,
        spreading: station.spreading,
        weight,
        onset,
        velocity: v,
        observed: Vec::new(),
        residual: Vec::new(),
    };
    Ok(Record { fit, x, w, lags })
}

/// Sample `i` of `w` delayed by `lag` samples, if it falls inside `w`.
fn lagged(w: &[f32], i: usize, lag: i32) -> Option<f32> {
    let i1 = usize::try_from(i as i32 - lag).ok()?;
    w.get(i1).copied()
}

fn delayed(w: &[f32], i: usize, lag: i32) -> f32 {
    lagged(w, i, lag).unwrap_or(0.0)
}

/// The cell of a subevent along strike and down dip, counted from 1, as the
/// smoothing loop computes it.
fn cell(p: &Parameters, e: &Subevent) -> (i32, i32) {
    let (sx, sy) = (p.strike_axis, p.dip_axis);
    (
        ((e.x / sx.spacing + sx.reference as f32) + 0.5) as i32,
        ((e.y / sy.spacing + sy.reference as f32) + 0.5) as i32,
    )
}

/// The count `nsm0` that scales the smoothing weight, and for each subevent
/// the same window and direction in the neighbouring cells.
fn smoothing(p: &Parameters, subevents: &[Subevent]) -> (i32, Vec<Vec<usize>>) {
    let (nx, ny) = (p.strike_axis.count as i32, p.dip_axis.count as i32);
    let (nw, nwx2) = (p.windows, 2 * p.windows * p.strike_axis.count);
    let mut nsm0 = 0;
    for e in subevents {
        let (sx, sy) = (p.strike_axis, p.dip_axis);
        let ix = ((e.x / sx.spacing + 0.5) + sx.reference as f32) as i32;
        let iy = ((e.y / sy.spacing + 0.5) + sy.reference as f32) as i32;
        nsm0 += 16 + i32::from(ix >= 2) + i32::from(ix < nx);
        nsm0 += i32::from(iy >= 2) + i32::from(iy < ny);
    }
    let neighbours = subevents
        .iter()
        .enumerate()
        .map(|(n, e)| {
            let (ix, iy) = cell(p, e);
            let mut near = Vec::new();
            if ix >= 2 {
                near.push(n - nw);
            }
            if ix < nx {
                near.push(n + nw);
            }
            if iy >= 2 {
                near.push(n - nwx2);
            }
            if iy < ny {
                near.push(n + nwx2);
            }
            near
        })
        .collect();
    (nsm0, neighbours)
}

/// The moment and rake of each cell, along strike outer.
fn cells(p: &Parameters, subevents: &[Subevent], rigidity: f32) -> Vec<Cell> {
    let (sx, sy) = (p.strike_axis, p.dip_axis);
    // Moment in 1e18 N m over rigidity times area in km².
    let metres = 1e12 / (rigidity * sx.spacing * sy.spacing);
    let mut sums = vec![(0f32, 0f32); sx.count * sy.count];
    for e in subevents {
        let (l, k) = cell(p, e);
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
