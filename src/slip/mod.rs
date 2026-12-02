//! `mom3`: the slip on a fault plane divided in cells. Each cell slips in two
//! directions, 45 degrees either side of the mean rake, over a few time
//! windows that start when the rupture front reaches it. Nonnegative least
//! squares fits the records, with a Laplacian smoothing the slip between
//! neighbouring cells. Every value follows the reference's `f32` operations
//! in its order, so `fort.24` and `fort.37` match its build bit for bit.
//! Smoothing between time windows and free edges go past `mom3`; with
//! neither, the system is `mom3`'s.

mod abic;
mod nnls;
mod roughness;

use std::collections::HashMap;
use std::fmt;

use roughness::Roughness;

use crate::formats::inversion::{Shape, TimeFunction};
use crate::formats::slip::{
    Cell, Edge, Parameters, Search, Slip, Station as Fitted, Subevent, Trial,
};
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
    /// Its index in the `Waveforms`.
    station: usize,
    fit: Fit,
    /// The window times the weight.
    x: Vec<f32>,
    /// What turns a sample into `x`: the station's peak times the weight.
    scale: f32,
    /// The synthetic of a unit subevent, one per row of cells and slip
    /// direction: it does not change along strike or between windows.
    w: Vec<Vec<f32>>,
    /// Samples each subevent arrives after the reference cell.
    lags: Vec<i32>,
}

impl Record {
    /// The synthetic of subevents with `moments`, in the units of `x`. `nwx`
    /// is the subevents per row of cells and slip direction.
    fn synthetic(&self, moments: &[f32], nwx: usize) -> Vec<f32> {
        (0..self.x.len())
            .map(|i| {
                let mut y = 0f32;
                for (n, &moment) in moments.iter().enumerate() {
                    if let Some(w) = lagged(&self.w[n / nwx], i, self.lags[n]) {
                        y += w * moment;
                    }
                }
                y
            })
            .collect()
    }
}

/// The system up to the smoothing weight, which `solve` adds.
struct System {
    structure: String,
    /// In Pa, of the layer the Green's functions radiate from.
    rigidity: f32,
    mismatched: usize,
    subevents: Vec<Subevent>,
    records: Vec<Record>,
    /// The data rows by columns, `nn` per record, one column per subevent.
    data: Vec<f32>,
    /// The weighted records, one row per sample.
    rh: Vec<f32>,
    /// The sum of squares of `rh` and of `data`.
    xp: f32,
    rd0: f32,
    spatial: Roughness,
    temporal: Roughness,
    /// The normal equations of the data rows, which every weight shares.
    normal: nnls::Normal,
}

impl System {
    fn rows(&self) -> usize {
        self.rh.len()
    }

    /// The factor on the rows of `roughness` for a weight relative to the
    /// data. 0 for no rows.
    fn beta(&self, roughness: &Roughness, weight: f32) -> f32 {
        if roughness.squares == 0 {
            return 0.0;
        }
        ((self.rd0 / roughness.squares as f32) * weight).sqrt()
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

/// Which weights `search` chooses; it keeps the others from the parameters.
#[derive(Debug, Clone, Copy)]
pub struct Searched {
    pub smoothing: bool,
    pub temporal: bool,
}

/// The candidate weights, 10^(k/4) from 0.001 to 100.
const GRID: std::ops::RangeInclusive<i32> = -12..=8;

/// Rounds of alternating sweeps before the search stops where it is.
const ROUNDS: usize = 5;

/// Inverts with the weights `searched` names taken from 10^(k/4), 0.001 to
/// 100, and 0 for `temporal`, and keeps the pair of least ABIC. With both,
/// it sweeps one weight at the best of the other, in turn, until neither
/// moves.
pub fn search(
    p: &Parameters,
    structure: &Structure,
    waveforms: &Waveforms,
    searched: Searched,
) -> Result<Search, Error> {
    let system = system(p, structure, waveforms)?;
    let grid = || GRID.map(|k| 10f32.powf(k as f32 / 4.0));
    let smoothings = if searched.smoothing {
        grid().collect()
    } else {
        vec![p.smoothing]
    };
    let temporals = if searched.temporal && p.windows > 1 {
        std::iter::once(0.0).chain(grid()).collect()
    } else {
        vec![p.temporal]
    };
    let mut trials = Trials {
        p,
        prior: abic::Prior::new(
            &system.normal.ata,
            system.rows(),
            &system.spatial,
            &system.temporal,
        ),
        system: &system,
        smoothings,
        temporals,
        abic: HashMap::new(),
        moments: HashMap::new(),
        last: None,
    };
    let mut i = trials.smoothing_at(0)?;
    let mut j = 0;
    for _ in 0..ROUNDS {
        let next_j = trials.temporal_at(i)?;
        let next_i = trials.smoothing_at(next_j)?;
        let moved = (next_i, next_j) != (i, j);
        (i, j) = (next_i, next_j);
        if !moved {
            break;
        }
    }
    if !trials.abic[&(i, j)].is_finite() {
        return Err(error("ABIC: no weight gives a positive definite prior"));
    }
    let (smoothing, temporal) = (trials.smoothings[i], trials.temporals[j]);
    let slip = solve(
        p,
        &system,
        smoothing,
        temporal,
        Some(&trials.moments[&(i, j)]),
    )?;
    let mut tried: Vec<Trial> = trials
        .abic
        .iter()
        .map(|(&(i, j), &abic)| Trial {
            smoothing: trials.smoothings[i],
            temporal: trials.temporals[j],
            abic,
        })
        .collect();
    tried.sort_by(|a, b| {
        (a.smoothing, a.temporal)
            .partial_cmp(&(b.smoothing, b.temporal))
            .unwrap()
    });
    Ok(Search {
        slip,
        trials: tried,
    })
}

/// The ABIC of each pair of candidate weights tried, by index.
struct Trials<'a> {
    p: &'a Parameters,
    system: &'a System,
    prior: abic::Prior,
    smoothings: Vec<f32>,
    temporals: Vec<f32>,
    abic: HashMap<(usize, usize), f64>,
    /// The subevent moments of each pair tried.
    moments: HashMap<(usize, usize), Vec<f32>>,
    /// The pair tried last. The sweeps step between neighbouring weights, so
    /// its moments start the next solve near its solution.
    last: Option<(usize, usize)>,
}

impl Trials<'_> {
    /// Infinite when the prior is singular, as with both weights 0.
    fn abic(&mut self, i: usize, j: usize) -> Result<f64, Error> {
        if let Some(&abic) = self.abic.get(&(i, j)) {
            return Ok(abic);
        }
        let (smoothing, temporal) = (self.smoothings[i], self.temporals[j]);
        let start = self.last.map(|last| self.moments[&last].as_slice());
        let slip = solve(self.p, self.system, smoothing, temporal, start)?;
        self.moments
            .insert((i, j), slip.subevents.iter().map(|e| e.moment).collect());
        self.last = Some((i, j));
        let abic = self
            .prior
            .abic(
                self.system.beta(&self.system.spatial, smoothing),
                self.system.beta(&self.system.temporal, temporal),
                slip.rnorm,
            )
            .unwrap_or(f64::INFINITY);
        self.abic.insert((i, j), abic);
        Ok(abic)
    }

    /// The smoothing of least ABIC at temporal `j`, the first of a tie.
    fn smoothing_at(&mut self, j: usize) -> Result<usize, Error> {
        least((0..self.smoothings.len()).map(|i| self.abic(i, j)))
    }

    fn temporal_at(&mut self, i: usize) -> Result<usize, Error> {
        least((0..self.temporals.len()).map(|j| self.abic(i, j)))
    }
}

/// The index of the least value, the first of a tie.
fn least(values: impl Iterator<Item = Result<f64, Error>>) -> Result<usize, Error> {
    let mut best = (0, f64::INFINITY);
    for (n, value) in values.enumerate() {
        let value = value?;
        if value < best.1 {
            best = (n, value);
        }
    }
    Ok(best.0)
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

/// The model and the record of each station with a weight.
fn records<'a>(
    p: &Parameters,
    structure: &'a Structure,
    waveforms: &Waveforms,
    subevents: &[Subevent],
) -> Result<(Model<'a>, Vec<Record>), Error> {
    check(p)?;
    let nn = (p.length / p.dt + 0.5) as usize;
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
    let mut records = Vec::new();
    for (m, station) in waveforms.stations.iter().enumerate() {
        let weight = p.weights.get(m).copied().unwrap_or(0.0);
        if weight != 0.0 {
            records.push(record(p, &model, subevents, &source, (m, station), weight)?);
        }
    }
    Ok((model, records))
}

fn system(p: &Parameters, structure: &Structure, waveforms: &Waveforms) -> Result<System, Error> {
    let subevents = grid(p);
    let (model, records) = records(p, structure, waveforms, &subevents)?;
    let nn = (p.length / p.dt + 0.5) as usize;
    let mismatched = waveforms.stations.iter().filter(|s| s.dt != p.dt).count();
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
    let spatial = roughness::spatial(p, &subevents);
    let temporal = roughness::temporal(p, &subevents);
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
        subevents,
        records,
        data,
        rh,
        xp,
        rd0,
        spatial,
        temporal,
    })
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
    let mut blocks = vec![(&system.spatial, beta)];
    if beta_t > 0.0 {
        blocks.push((&system.temporal, beta_t));
    }
    let nijk = nij + blocks.iter().map(|(r, _)| r.rows.len()).sum::<usize>();
    let nwx = p.windows * p.strike_axis.count;
    // The data rows, then the smoothing rows, by columns.
    let mut rw = vec![0f32; nijk * ne];
    for n in 0..ne {
        rw[n * nijk..n * nijk + nij].copy_from_slice(&system.data[n * nij..(n + 1) * nij]);
    }
    let mut rh = system.rh.clone();
    rh.resize(nijk, 0.0);
    let mut row = nij;
    for (roughness, beta) in blocks {
        for entries in roughness.entries() {
            for (m, value) in entries {
                rw[row + m * nijk] = value * beta;
            }
            row += 1;
        }
    }
    let columns = nnls::Columns {
        values: &rw,
        m: nijk,
        n: ne,
    };
    let mut normal = system.normal.clone();
    normal.add(&columns, &rh, nij..nijk);
    let (mo, rnorm) = nnls::fnnls(&columns, &rh, normal, start)
        .map_err(|_| error("mom3: fnnls did not converge"))?;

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
    let abic = if beta == 0.0 {
        0.0
    } else {
        let smooth = (beta * beta) * system.spatial.squares as f32;
        nijk as f32 * err.ln() - ne as f32 * (smooth.ln() - (rd0 + smooth).ln())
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

fn record(
    p: &Parameters,
    model: &Model,
    subevents: &[Subevent],
    source: &[f32],
    (index, station): (usize, &Station),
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
    Ok(Record {
        station: index,
        fit,
        x,
        scale: station.peak * wt,
        w,
        lags,
    })
}

/// Sample `i` of `w` delayed by `lag` samples, if it falls inside `w`.
fn lagged(w: &[f32], i: usize, lag: i32) -> Option<f32> {
    let i1 = usize::try_from(i as i32 - lag).ok()?;
    w.get(i1).copied()
}

fn delayed(w: &[f32], i: usize, lag: i32) -> f32 {
    lagged(w, i, lag).unwrap_or(0.0)
}

/// The moment and rake of each cell, along strike outer.
fn cells(p: &Parameters, subevents: &[Subevent], rigidity: f32) -> Vec<Cell> {
    let (sx, sy) = (p.strike_axis, p.dip_axis);
    // Moment in 1e18 N m over rigidity times area in km².
    let metres = 1e12 / (rigidity * sx.spacing * sy.spacing);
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
