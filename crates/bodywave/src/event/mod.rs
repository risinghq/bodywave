//! The event file: the source, which stations to fetch, and how to cut and
//! filter their P windows. The fetched files live beside it.

mod files;
mod parameters;
mod records;
mod structure;

use std::collections::BTreeMap;
use std::path::PathBuf;

use libmseed::NsTime;
use serde::{Deserialize, Deserializer};

pub use files::Files;
pub use structure::{citations, structure};

use crate::fetch::stationxml::Channel;
use crate::formats::inversion::{Basis, Grid, TimeFunction};
use crate::formats::slip::{self, Axis};
use crate::formats::solution::Mechanism;
use crate::prep::Quantity;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The `fort.1` title; the programs keep its first 20 characters.
    pub title: String,
    /// UTC, ISO 8601.
    #[serde(deserialize_with = "time")]
    pub origin: NsTime,
    pub latitude: f32,
    pub longitude: f32,
    /// Kilometres.
    pub depth: f32,
    /// GMRT's land or seafloor surface at the epicentre, in km above sea
    /// level, which the built-in crust1 puts its cell under.
    pub elevation: Option<f32>,
    #[serde(default)]
    pub output: Quantity,
    /// Degrees.
    #[serde(default = "distances")]
    pub distances: [f32; 2],
    #[serde(default)]
    pub stations: Stations,
    pub p: P,
    pub sh: Option<Sh>,
    /// A structure file, relative to the event file.
    pub structure: Option<PathBuf>,
    #[serde(default)]
    pub green: Green,
    pub inversion: Option<Inversion>,
    pub slip: Option<Slip>,
    pub tsunami: Option<Tsunami>,
    pub catalogue: Option<Catalogue>,
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }
}

/// A tsunami record the slip inversion fits with the stations.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tsunami {
    /// The rows the tsunami repository's `python -m tsunami.events.joint`
    /// writes for the `[slip]` plane, relative to the event file.
    pub file: PathBuf,
    /// At 1 the record carries as much as an average station; 0 leaves it
    /// out of the fit and reports how the slip predicts it.
    #[serde(default = "one")]
    pub weight: f32,
}

/// A published solution to compare the inversion with.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalogue {
    pub source: String,
    /// Scalar moment in N m.
    pub moment: f32,
    /// Centroid depth in km.
    pub depth: f32,
    pub strike: f32,
    pub dip: f32,
    pub rake: f32,
}

impl Catalogue {
    /// The catalogue double couple, with the moment in 1e18 N m as
    /// `inversion` gives it.
    pub fn mechanism(&self) -> Mechanism {
        Mechanism {
            moment: self.moment / 1e18,
            second: 0.0,
            strike: self.strike,
            dip: self.dip,
            slip: self.rake,
        }
    }
}

/// The `i_inversion` parameters. [`crate::formats::inversion::Parameters`]
/// documents each field.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inversion {
    /// Defaults to the event title.
    pub title: Option<String>,
    pub length: f32,
    pub max_velocity: f32,
    pub time_function: TimeFunction,
    /// Values of `t1` to try, in seconds. Each stretches `time_function`, and
    /// the one that fits the records best is kept. Empty fits `time_function`
    /// as written.
    #[serde(default)]
    pub rises: Vec<f32>,
    pub spans: Vec<f32>,
    pub basis: Basis,
    #[serde(default)]
    pub shift: i32,
    /// The weight of every station not in `weights`.
    #[serde(default = "one")]
    pub weight: f32,
    /// Weights by station code.
    #[serde(default)]
    pub weights: BTreeMap<String, f32>,
    pub grid: Grid,
}

/// The `i_mom3` parameters. [`slip::Parameters`] documents each field.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slip {
    /// Defaults to the event title.
    pub title: Option<String>,
    pub start: f32,
    pub length: f32,
    /// Defaults to `p.dt`.
    pub dt: Option<f32>,
    /// Defaults to the event depth.
    pub h0: Option<f32>,
    pub strike: f32,
    pub dip: f32,
    pub rake: f32,
    pub strike_axis: Axis,
    pub dip_axis: Axis,
    pub velocity: f32,
    #[serde(default)]
    pub delay: f32,
    pub rise: f32,
    pub lag: f32,
    pub windows: usize,
    /// When absent, the slip inversion picks the weight of least ABIC.
    pub smoothing: Option<f32>,
    /// The smoothing between a cell's time windows. When absent, `bodywave
    /// slip` picks the weight of least ABIC, 0 among them.
    pub temporal: Option<f32>,
    #[serde(default)]
    pub free_edges: Vec<slip::Edge>,
    /// The weight of every record not in `weights`.
    #[serde(default = "one")]
    pub weight: f32,
    /// Weights by station code, for every record of the station.
    #[serde(default)]
    pub weights: BTreeMap<String, f32>,
    /// Defaults to `green.nt`.
    pub nt: Option<usize>,
}

/// The sampling of the Green's functions and the line of source points.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Green {
    pub nt: usize,
    /// Defaults to `p.dt`.
    pub dt: Option<f32>,
    /// Depth of the reference point in km; defaults to the event depth.
    pub h0: Option<f32>,
    pub spacing: f32,
    pub points: usize,
    /// The point at `h0`, counted from 1.
    pub reference: i32,
    pub dip: f32,
}

impl Default for Green {
    fn default() -> Self {
        Self {
            nt: 256,
            dt: None,
            h0: None,
            spacing: 5.0,
            points: 1,
            reference: 1,
            dip: 90.0,
        }
    }
}

/// An FDSN web service and the channels to ask it for, in its query syntax.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Stations {
    pub service: String,
    pub networks: String,
    pub location: String,
    pub channel: String,
    /// Stations `prep` leaves out, as `STA` or `NET.STA`.
    pub exclude: Vec<String>,
}

impl Default for Stations {
    fn default() -> Self {
        Self {
            service: "https://service.earthscope.org".into(),
            networks: "IU,II".into(),
            location: "00".into(),
            channel: "BHZ".into(),
            exclude: Vec::new(),
        }
    }
}

impl Stations {
    pub fn excludes(&self, channel: &Channel) -> bool {
        let qualified = format!("{}.{}", channel.network, channel.station);
        self.exclude
            .iter()
            .any(|s| *s == channel.station || *s == qualified)
    }
}

/// The P window. The fields mean what [`crate::prep::Window`]'s do.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct P {
    pub lead: f32,
    pub duration: f32,
    pub dt: f32,
    #[serde(default)]
    pub low: f32,
    #[serde(default)]
    pub high: f32,
    /// `prep` skips a station whose signal-to-noise ratio is below this; 0
    /// keeps every station.
    #[serde(default = "min_snr")]
    pub min_snr: f32,
}

/// The SH window, on the transverse motion of each station's horizontals. It
/// shares `p.dt`; the other fields mean what [`P`]'s do.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sh {
    pub lead: f32,
    pub duration: f32,
    #[serde(default)]
    pub low: f32,
    #[serde(default)]
    pub high: f32,
    #[serde(default = "min_snr")]
    pub min_snr: f32,
    /// Degrees. Past about 80 degrees SKS reaches the window ahead of S.
    #[serde(default = "sh_distances")]
    pub distances: [f32; 2],
    /// Multiplies the inversion and slip weight of every SH record. Across the
    /// 110 shallow M7+ events of 2015-2025, 0.15 brings the most mechanisms
    /// within 20 degrees of USGS. At 1 the SH records outweigh P: as many
    /// events get worse as get better.
    #[serde(default = "sh_weight")]
    pub weight: f32,
}

fn distances() -> [f32; 2] {
    [30.0, 90.0]
}

fn sh_distances() -> [f32; 2] {
    [30.0, 80.0]
}

fn sh_weight() -> f32 {
    0.15
}

fn min_snr() -> f32 {
    3.0
}

fn one() -> f32 {
    1.0
}

fn time<'de, D: Deserializer<'de>>(d: D) -> Result<NsTime, D::Error> {
    let text = String::deserialize(d)?;
    NsTime::parse(&text).map_err(serde::de::Error::custom)
}
