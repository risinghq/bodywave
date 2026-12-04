//! The record of each station with a weight: its weighted window, and the
//! synthetic of a unit subevent per row of cells and slip direction.

use crate::formats::inversion::{Shape, TimeFunction};
use crate::formats::slip::{Parameters, Subevent};
use crate::formats::solution::Fit;
use crate::formats::structure::Structure;
use crate::formats::waveforms::{Station, Waveforms};
use crate::green::{Mechanism, Model, RAD, Sampling, short_name};
use crate::inversion::{conv, stime};

use super::{Error, check, error};

/// A station the inversion fits.
pub(super) struct Record {
    /// Its index in the `Waveforms`.
    pub(super) station: usize,
    pub(super) fit: Fit,
    /// The window times the weight.
    pub(super) x: Vec<f32>,
    /// What turns a sample into `x`: the station's peak times the weight.
    pub(super) scale: f32,
    /// The synthetic of a unit subevent, one per row of cells and slip
    /// direction: it does not change along strike or between windows.
    pub(super) w: Vec<Vec<f32>>,
    /// Samples each subevent arrives after the reference cell.
    pub(super) lags: Vec<i32>,
}

impl Record {
    /// The synthetic of subevents with `moments`, in the units of `x`. `nwx`
    /// is the subevents per row of cells and slip direction.
    pub(super) fn synthetic(&self, moments: &[f32], nwx: usize) -> Vec<f32> {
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

/// The model and the record of each station with a weight.
pub(super) fn records<'a>(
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

pub(super) fn delayed(w: &[f32], i: usize, lag: i32) -> f32 {
    lagged(w, i, lag).unwrap_or(0.0)
}
