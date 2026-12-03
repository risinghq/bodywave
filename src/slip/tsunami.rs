//! A tsunami record the inversion fits after the stations: the record of
//! each subevent from the rows of a `tsunami` file, and its weight.

use crate::formats;
use crate::formats::slip::{Parameters, Subevent};
use crate::green::RAD;

use super::{Error, error, metres, roughness};

pub(super) struct Tsunami {
    pub(super) record: String,
    pub(super) start: f32,
    pub(super) interval: f32,
    /// In metres.
    pub(super) observed: Vec<f32>,
    /// The record of each subevent per 1e18 N m, `observed.len()` samples
    /// per subevent.
    pub(super) columns: Vec<f32>,
    /// What turns metres into rows of the system; 0 adds no rows.
    pub(super) scale: f32,
}

impl Tsunami {
    pub(super) fn samples(&self) -> usize {
        self.observed.len()
    }

    /// The rows the record adds to the system.
    pub(super) fn rows(&self) -> usize {
        if self.scale > 0.0 { self.samples() } else { 0 }
    }

    /// The record of subevents with `moments`, in metres.
    pub(super) fn synthetic(&self, moments: &[f32]) -> Vec<f32> {
        let nt = self.samples();
        let mut y = vec![0f32; nt];
        for (column, &moment) in self.columns.chunks_exact(nt).zip(moments) {
            for (y, g) in y.iter_mut().zip(column) {
                *y += g * moment;
            }
        }
        y
    }
}

/// The tsunami record of every subevent per 1e18 N m, and the scale that
/// gives the record `weight²` times the mean squares of a station's window.
pub(super) fn gauge(
    p: &Parameters,
    joint: &formats::tsunami::Tsunami,
    subevents: &[Subevent],
    rigidity: f32,
    station_squares: f32,
) -> Result<Tsunami, Error> {
    let rows = &joint.rows;
    if (rows.strike_count, rows.dip_count) != (p.strike_axis.count, p.dip_axis.count) {
        return Err(error(format!(
            "tsunami rows on {} by {} cells, the plane has {} by {}",
            rows.strike_count, rows.dip_count, p.strike_axis.count, p.dip_axis.count
        )));
    }
    if !(joint.weight >= 0.0 && joint.weight.is_finite()) {
        return Err(error("the tsunami weight must not be negative"));
    }
    let metres = metres(p, rigidity);
    let nt = rows.observed.len();
    let mut columns = Vec::with_capacity(subevents.len() * nt);
    for e in subevents {
        let (i, j) = roughness::cell(p, e);
        let c = (j as usize - 1) * p.strike_axis.count + i as usize - 1;
        let (sin, cos) = (e.rake * RAD).sin_cos();
        columns.extend(
            rows.rake0[c]
                .iter()
                .zip(&rows.rake90[c])
                .map(|(r0, r90)| metres * (cos * r0 + sin * r90)),
        );
    }
    let squares: f32 = rows.observed.iter().map(|v| v * v).sum();
    let scale = if joint.weight == 0.0 || station_squares == 0.0 {
        0.0
    } else if squares == 0.0 {
        return Err(error("the tsunami record is zero"));
    } else {
        joint.weight * (station_squares / squares).sqrt()
    };
    Ok(Tsunami {
        record: rows.record.clone(),
        start: rows.start,
        interval: rows.interval,
        observed: rows.observed.clone(),
        columns,
        scale,
    })
}
