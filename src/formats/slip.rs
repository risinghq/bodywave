//! `mom3`'s files: the `i_mom3` parameters it reads, and what it writes: the
//! `fort.24` record for `gr3`, the `fort.37` report and its lines on standard
//! output.

use std::fmt::Write as _;

use serde::Deserialize;

use super::fortran::{e, f, i};
use super::reals;
use super::records::{Error, Read, Records};
use super::solution::{Fit, station_line};
use super::unformatted::{padded, reals as bytes, record};

/// The fault plane and how `mom3` divides its slip, from `i_mom3`.
#[derive(Debug, Clone, PartialEq)]
pub struct Parameters {
    /// 40 characters at most.
    pub title: String,
    /// The waveform file, `fort.1` in the examples; 15 characters at most.
    pub records: String,
    /// The window start relative to each onset, and its length, in seconds.
    pub start: f32,
    pub length: f32,
    pub dt: f32,
    /// Depth of the reference cell, in km.
    pub h0: f32,
    /// The fault plane and the mean rake, in degrees. Each cell slips in two
    /// directions, 45 degrees either side of `rake`.
    pub strike: f32,
    pub dip: f32,
    pub rake: f32,
    pub strike_axis: Axis,
    pub dip_axis: Axis,
    /// Rupture velocity in km/s, from the reference cell.
    pub velocity: f32,
    /// The rupture's start, in seconds after the onset.
    pub delay: f32,
    /// Rise time of each window's trapezoid, in seconds.
    pub rise: f32,
    /// Seconds between the time windows of a cell.
    pub lag: f32,
    /// Time windows per cell.
    pub windows: usize,
    /// The smoothing weight relative to the data.
    pub smoothing: f32,
    /// Weight of each station in `fort.1` order; a station past the list
    /// weighs 0, and weight 0 leaves the station out.
    pub weights: Vec<f32>,
    /// Samples of each Green's function, a power of two.
    pub nt: usize,
}

/// The cells along one side of the fault.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Axis {
    pub count: usize,
    /// The cell at the hypocentre, counted from 1.
    pub reference: i32,
    /// Cell length in km.
    pub spacing: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Slip {
    pub parameters: Parameters,
    /// The `fort.2` title.
    pub structure: String,
    /// Stations whose `fort.1` sample interval differs from `dt`.
    pub mismatched: usize,
    pub stations: Vec<Station>,
    /// Data rows of the system, before the smoothing rows.
    pub data: usize,
    /// One per cell, slip direction and time window.
    pub subevents: Vec<Subevent>,
    /// The slip of each cell summed over its subevents, along strike outer.
    pub cells: Vec<Cell>,
    /// Residual variance relative to the data.
    pub variance: f32,
    /// Akaike's Bayesian information criterion of the smoothing weight.
    pub abic: f32,
    /// The norm of the residual of the smoothed system.
    pub rnorm: f32,
    /// In N m.
    pub moment: f32,
    pub magnitude: f32,
    pub rake: f32,
    /// The rigidity of the source layer at `h0`, in Pa, which turns moment
    /// into slip.
    pub rigidity: f32,
}

/// One smoothing weight the search tried, and its ABIC.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trial {
    pub smoothing: f32,
    pub abic: f64,
}

/// The inversion with the smoothing weight of least ABIC, and every weight
/// tried.
pub struct Search {
    pub slip: Slip,
    pub trials: Vec<Trial>,
}

/// One station the inversion fitted.
#[derive(Debug, Clone, PartialEq)]
pub struct Station {
    /// `observed` is the window divided by the weight; `residual` is
    /// `observed - synthetic`.
    pub fit: Fit,
    pub synthetic: Vec<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Subevent {
    /// Onset in seconds.
    pub time: f32,
    /// Position along strike and down dip from the hypocentre, in km.
    pub x: f32,
    pub y: f32,
    /// In units of 1e18 N m.
    pub moment: f32,
    pub rake: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    pub x: f32,
    pub y: f32,
    /// In units of 1e18 N m.
    pub moment: f32,
    pub rake: f32,
    /// In metres: the moment over the rigidity and the cell area.
    pub slip: f32,
}

pub fn parse(text: &str) -> Result<Parameters, Error> {
    let mut records = Records::new(text);
    let first = |line: Option<&str>, n: usize| -> String {
        let line: String = line.unwrap_or_default().chars().take(n).collect();
        line.trim_end().to_owned()
    };
    let title = first(records.raw(), 40);
    let file = first(records.raw(), 15);
    let mut read = records.read();
    let v = read.f32s(7)?;
    drop(read);
    let mut read = records.read();
    let axis = |read: &mut Read| -> Result<Axis, Error> {
        Ok(Axis {
            count: read.count()?,
            reference: read.i32()?,
            spacing: read.f32()?,
        })
    };
    let strike_axis = axis(&mut read)?;
    let dip_axis = axis(&mut read)?;
    let (velocity, delay, rise, lag) = (read.f32()?, read.f32()?, read.f32()?, read.f32()?);
    let (windows, smoothing) = (read.count()?, read.f32()?);
    drop(read);
    let mut read = records.read();
    let stations = read.count()?;
    let weights = read.f32s(stations)?;
    drop(read);
    let nt = records.read().count()?;
    Ok(Parameters {
        title,
        records: file,
        start: v[0],
        length: v[1],
        dt: v[2],
        h0: v[3],
        strike: v[4],
        dip: v[5],
        rake: v[6],
        strike_axis,
        dip_axis,
        velocity,
        delay,
        rise,
        lag,
        windows,
        smoothing,
        weights,
        nt,
    })
}

pub fn write(p: &Parameters) -> String {
    let mut out = format!("{}\n{}\n", p.title, p.records);
    let source = [p.start, p.length, p.dt, p.h0, p.strike, p.dip, p.rake];
    let _ = writeln!(out, "{}", reals(&source));
    let axis = |a: Axis| format!(" {} {}{}", a.count, a.reference, reals(&[a.spacing]));
    let _ = writeln!(
        out,
        "{}{}{} {}{}",
        axis(p.strike_axis),
        axis(p.dip_axis),
        reals(&[p.velocity, p.delay, p.rise, p.lag]),
        p.windows,
        reals(&[p.smoothing])
    );
    let _ = writeln!(out, "{}{}", p.weights.len(), reals(&p.weights));
    let _ = writeln!(out, "{}", p.nt);
    out
}

/// The record `gr3` reads.
pub fn fort24(s: &Slip) -> Vec<u8> {
    let p = &s.parameters;
    let nn = s.stations.first().map_or(0, |st| st.synthetic.len()) as i32;
    let int = |v: usize| (v as i32).to_le_bytes();
    let mut out = Vec::new();
    record(&mut out, &padded(&p.title, 40));
    let mut header = Vec::new();
    header.extend(int(s.stations.len()));
    header.extend(nn.to_le_bytes());
    header.extend(bytes(&[p.dt]));
    header.extend(int(s.subevents.len()));
    header.extend(1i32.to_le_bytes());
    header.extend(bytes(&[p.rise, p.rise, p.strike, p.dip, p.rake, p.h0]));
    record(&mut out, &header);
    let mut grid = Vec::new();
    for a in [p.strike_axis, p.dip_axis] {
        grid.extend(int(a.count));
        grid.extend(a.reference.to_le_bytes());
        grid.extend(bytes(&[a.spacing]));
    }
    record(&mut out, &grid);
    for st in &s.stations {
        let fit = &st.fit;
        let mut codes = padded(&fit.name, 12);
        for code in [fit.instrument, fit.phase, fit.component] {
            codes.extend(code.to_le_bytes());
        }
        record(&mut out, &codes);
        let mut ray = bytes(&[fit.azimuth, fit.slowness * fit.velocity]);
        ray.extend(nn.to_le_bytes());
        record(&mut out, &ray);
        record(&mut out, &bytes(&fit.observed));
    }
    for e in &s.subevents {
        record(&mut out, &bytes(&[e.time, e.x, e.y, e.moment, e.rake]));
    }
    for st in &s.stations {
        record(&mut out, &bytes(&st.synthetic));
    }
    record(&mut out, &bytes(&[s.variance]));
    out
}

/// The `fort.37` report.
pub fn report(s: &Slip) -> String {
    let p = &s.parameters;
    let nn = s.stations.first().map_or(0, |st| st.synthetic.len());
    let mut out = String::new();
    let mut line = |text: String| {
        out.push_str(&text);
        out.push('\n');
    };
    line(format!("{:<40.40}", p.title));
    line(format!("{:<40.40}", s.structure));
    line(String::new());
    line("   nt    dt   h0    Ne   beta0".into());
    line(format!(
        "{}{}{}{}{}",
        i(nn as i32, 5),
        f(p.dt, 7, 2),
        f(p.h0, 7, 2),
        i(s.subevents.len() as i32, 5),
        f(p.smoothing, 7, 2)
    ));
    line(String::new());
    line("< Subevent sequence >".into());
    line("     time     x       y  Slip-angle   Mo".into());
    for v in &s.subevents {
        line(format!(
            "{}{}{}{}{}",
            f(v.time, 8, 1),
            f(v.x, 8, 2),
            f(v.y, 8, 2),
            f(v.rake, 8, 2),
            e(v.moment * 1.0e18, 12, 3, false)
        ));
    }
    line(" X   Y   Mo   Rake".into());
    for c in &s.cells {
        line(
            [c.x, c.y, c.moment, c.rake]
                .iter()
                .map(|&v| f(v, 10, 2))
                .collect(),
        );
    }
    line(format!(
        "Mo [Nm], Mw, rake = {}{}{}",
        e(s.moment, 12, 4, false),
        f(s.magnitude, 7, 2),
        f(s.rake, 7, 2)
    ));
    line(String::new());
    line(format!("Error =  {}", f(s.variance, 7, 4)));
    line(String::new());
    line(" Stn          Inst Mode Comp   Az     B.Az   Del    p      G      fc    shift".into());
    for st in &s.stations {
        line(station_line(&st.fit));
    }
    out
}

/// What `mom3` prints. List-directed output starts each record with a
/// blank and writes an integer in 12 columns.
pub fn summary(s: &Slip) -> String {
    let p = &s.parameters;
    let ne = s.subevents.len();
    let mut out = format!(
        "  Observed record = {:<15}\n  Green functions are now being calculated for \n",
        p.records
    );
    let _ = writeln!(
        out,
        "    Str, dip, rake = {}{}{}",
        f(p.strike, 7, 1),
        f(p.dip, 7, 1),
        f(p.rake, 7, 1)
    );
    for _ in 0..s.mismatched {
        out.push_str("  Dt is not matched\n");
    }
    let _ = writeln!(
        out,
        "  Number of Data Nij & unknowns Ne = {:>12}{:>12}",
        s.data, ne
    );
    let _ = writeln!(
        out,
        "  Number of observation equations: Nijk ={:>12}",
        s.data + ne
    );
    let _ = writeln!(
        out,
        "beta0,var.,ABIC,rnorm**2  = {}{}{}{}",
        e(p.smoothing, 11, 3, true),
        e(s.variance, 11, 3, true),
        e(s.abic, 12, 4, true),
        e(s.rnorm * s.rnorm, 12, 4, true)
    );
    let _ = writeln!(
        out,
        "  Mo, Mw, Rake, Variance = {}{}{}{}",
        e(s.moment, 11, 3, false),
        f(s.magnitude, 7, 2),
        f(s.rake, 7, 2),
        f(s.variance, 8, 4)
    );
    out.push_str("  ***** Inversion is completed *****\n");
    out
}

/// The weights the search tried, the chosen one marked. ABIC is relative to
/// the least.
pub fn trials(s: &Search) -> String {
    let chosen = s.slip.parameters.smoothing;
    let least = s
        .trials
        .iter()
        .map(|t| t.abic)
        .fold(f64::INFINITY, f64::min);
    let mut out = String::from("smoothing      ABIC\n");
    for t in &s.trials {
        let mark = if t.smoothing == chosen { "  <" } else { "" };
        let _ = writeln!(out, "{:>9.4}{:>10.1}{mark}", t.smoothing, t.abic - least);
    }
    let edge = [s.trials.first(), s.trials.last()]
        .into_iter()
        .flatten()
        .any(|t| t.smoothing == chosen);
    if edge {
        out.push_str("The least ABIC is at the end of the range: set smoothing by hand.\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writing_then_reading_gives_the_same_parameters() {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/reference/examples/input/i_mom3"
        ))
        .unwrap();
        let parameters = parse(&text).unwrap();
        assert_eq!(parameters.weights.len(), 22);
        assert_eq!(parameters.dip_axis.reference, 3);
        assert_eq!(parse(&write(&parameters)).unwrap(), parameters);
    }
}
