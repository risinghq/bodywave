//! Turns a raw seismogram into a `fort.1` station block, as `conv.sac.farm`
//! does: cut a window around the J-B onset, remove the instrument response
//! and band-pass in the frequency domain, decimate, and normalise.

pub mod earth;
mod motion;
mod screen;
mod signal;

use std::fmt;
use std::ops::RangeInclusive;

pub use motion::{Motion, transverse};
pub use screen::{OUTLIER, Outcome, outliers, snr, stations};

use crate::fft::Complex;
use crate::formats::waveforms::{Instrument, Station};
use earth::{Earth, Phase};
use signal::filtered;

#[expect(
    clippy::approx_constant,
    reason = "the reference's value, one ulp below f32::consts::PI"
)]
const PI: f32 = 3.1415926;

/// A ground-motion quantity. The number is how many times it differentiates
/// displacement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quantity {
    #[default]
    Displacement = 0,
    Velocity = 1,
    Acceleration = 2,
}

/// A time as minutes since some epoch and seconds within the minute. The
/// epoch only has to be common to the event and its records.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Time {
    pub minute: i64,
    pub second: f32,
}

impl Time {
    pub fn from_nanos(nanos: i64) -> Self {
        const MINUTE: i64 = 60_000_000_000;
        Self {
            minute: nanos.div_euclid(MINUTE),
            second: (nanos.rem_euclid(MINUTE) as f64 / 1e9) as f32,
        }
    }
}

pub struct Event {
    pub title: String,
    pub latitude: f32,
    pub longitude: f32,
    pub origin: Time,
    /// The quantity the stations are converted to.
    pub output: Quantity,
    /// Stations outside this range of distance, in degrees, are skipped.
    pub distances: RangeInclusive<f32>,
}

/// One channel's samples, from its first sample.
#[derive(Clone)]
pub struct Record {
    pub code: String,
    /// The SEED channel code, such as `BHZ`.
    pub channel: String,
    pub latitude: f32,
    pub longitude: f32,
    /// The direction of positive motion, in degrees clockwise from north.
    /// Only horizontals need it.
    pub azimuth: Option<f32>,
    pub start: Time,
    pub dt: f32,
    pub samples: Vec<f32>,
    pub response: Response,
}

/// Poles and zeros in rad/s, from ground motion in metres to counts.
#[derive(Debug, Clone)]
pub struct Response {
    /// The ground motion the poles and zeros take as input.
    pub units: Quantity,
    pub normalisation: f32,
    /// Counts per unit of ground motion.
    pub sensitivity: f32,
    pub poles: Vec<Complex>,
    pub zeros: Vec<Complex>,
}

/// What to cut and how to filter it.
pub struct Window {
    pub phase: Phase,
    /// Seconds of record kept before the onset.
    pub lead: f32,
    /// Seconds of record kept from the window start.
    pub duration: f32,
    /// The output sample interval. It must be a whole multiple of the record's.
    pub dt: f32,
    /// Band-pass corners in Hz; 0 leaves that side open.
    pub low: f32,
    pub high: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Skip {
    Distance(f32),
    Channel(String),
    /// The window starts before the first sample.
    BeforeRecord,
    /// The window starts after the last sample.
    AfterRecord,
    ShortWindow,
    /// The output interval is shorter than the record's.
    Upsampling,
    /// The window is zero after filtering.
    Flat,
    /// The spreading-corrected peak is this many times the median of its
    /// component's stations.
    Amplitude(f32),
    /// The signal-to-noise ratio, below the event file's `p.min_snr`.
    Noise(f32),
}

impl fmt::Display for Skip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Distance(d) => write!(f, "distance {d:.1} degrees is out of range"),
            Self::Channel(c) => write!(f, "channel {c:?} has no Z, N, E, 1 or 2 component"),
            Self::BeforeRecord => f.write_str("the window starts before the record"),
            Self::AfterRecord => f.write_str("the window starts after the record"),
            Self::ShortWindow => f.write_str("the window holds no samples"),
            Self::Upsampling => f.write_str("the output interval is shorter than the record's"),
            Self::Flat => f.write_str("the filtered window is zero"),
            Self::Amplitude(r) => write!(f, "amplitude {r:.0} times the network median"),
            Self::Noise(r) => write!(f, "signal-to-noise ratio {r:.1}"),
        }
    }
}

/// The `fort.1` title line.
pub fn title(event: &Event, earth: &Earth) -> String {
    let quantity = ["disp.", "vel. ", "acc. "][event.output as usize];
    let hour = event.origin.minute.div_euclid(60).rem_euclid(24);
    let minute = event.origin.minute.rem_euclid(60);
    format!(
        "{:<20.20}{quantity}{:>7.2}{:>7.2}{:>7.2}{hour:>3}{minute:>3}{:>6.2}",
        event.title,
        event.latitude,
        event.longitude,
        earth.depth(),
        event.origin.second,
    )
}

/// The `fort.1` block for one motion.
pub fn convert(
    event: &Event,
    earth: &Earth,
    motion: &Motion,
    window: &Window,
) -> Result<Station, Skip> {
    let component =
        component(&motion.channel).ok_or_else(|| Skip::Channel(motion.channel.clone()))?;
    let record = motion.first();
    let geometry = earth.geometry(
        (event.latitude, event.longitude),
        (record.latitude, record.longitude),
    );
    if !event.distances.contains(&geometry.distance) {
        return Err(Skip::Distance(geometry.distance));
    }
    let travel = earth.travel(window.phase, geometry.distance);
    let sh = window.phase == Phase::S && motion.channel.ends_with('T');
    let y = filtered(event, motion, window, travel)?;
    let peak = y.iter().fold(0.0f32, |m, v| v.abs().max(m));
    if peak == 0.0 {
        return Err(Skip::Flat);
    }
    let step = (window.dt / record.dt + 0.1) as usize;
    if step < 1 {
        return Err(Skip::Upsampling);
    }
    let samples = (0..y.len() / step).map(|i| y[i * step] / peak).collect();
    Ok(Station {
        name: name(event, record, window, travel),
        azimuth: geometry.azimuth,
        back_azimuth: geometry.back_azimuth,
        distance: geometry.distance,
        // SH takes P's slowness times the Poisson-solid 3^(1/2), and P's
        // spreading, as `rotSH.f` does. An S window on any other channel
        // keeps P's slowness and is SV, as `conv.sac.farm` writes it.
        slowness: match (geometry.distance < 10.0, sh) {
            (true, _) => 0.0,
            (false, false) => geometry.slowness,
            (false, true) => geometry.slowness * 1.732,
        },
        spreading: geometry.spreading,
        onset: (window.lead / window.dt + 0.5) as i32,
        phase: match (window.phase, sh) {
            (Phase::P, _) => 1,
            (Phase::S, false) => 2,
            (Phase::S, true) => 3,
        },
        component,
        instrument: Instrument::Gdsn {
            power: event.output as i32,
            magnification: 1.0,
            normalisation: 1.0,
            poles: Vec::new(),
            zeros: Vec::new(),
        },
        peak,
        dt: window.dt,
        samples,
    })
}

/// `ic`: 1 vertical, 2 north, 3 east. Channels ending in 1 and 2 count as
/// east and north, and a transverse record as east.
fn component(channel: &str) -> Option<i32> {
    match channel.chars().last()? {
        'Z' => Some(1),
        'N' | '2' => Some(2),
        'E' | '1' | 'T' => Some(3),
        _ => None,
    }
}

/// The name record: the station code, then the onset as minute of the hour
/// and second, the lead, and the band-pass corners.
fn name(event: &Event, record: &Record, window: &Window, travel: f32) -> String {
    let mut second = event.origin.second + travel;
    let minutes = (second / 60.0) as i64;
    second -= (minutes * 60) as f32;
    let minute = event.origin.minute.rem_euclid(60) + minutes;
    format!(
        "{:<12.12}{minute:>4}{second:>7.2}{:>8.2}{:>7.2}{:>7.2}",
        record.code, -window.lead, window.low, window.high
    )
}
