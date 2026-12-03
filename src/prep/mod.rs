//! Turns a raw seismogram into a `fort.1` station block, as `conv.sac.farm`
//! does: cut a window around the J-B onset, remove the instrument response
//! and band-pass in the frequency domain, decimate, and normalise.

pub mod earth;

use std::fmt;
use std::ops::RangeInclusive;

use crate::fft::{Complex, cfft, imag_minus};
use crate::formats::waveforms::{Instrument, Station};
use earth::{Earth, Phase};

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

/// The shortest stretch of record before the window that [`snr`] measures
/// noise on, in seconds.
const MIN_NOISE: f32 = 20.0;

/// The largest [`Skip::Amplitude`] ratio a station keeps. A double couple's P
/// radiation keeps every station within a few times the median; a drifting or
/// mis-scaled channel lands tens of times above it.
pub const OUTLIER: f32 = 5.0;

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

/// A kept record's signal-to-noise ratio, `None` when [`snr`] has no noise
/// to measure, or why the record was skipped.
pub type Outcome = Result<Option<f32>, String>;

/// The `fort.1` stations of `motions`, and the outcome of each motion. A
/// motion that converts is still skipped when its ratio is below `min_snr`,
/// or by [`outliers`].
pub fn stations(
    event: &Event,
    earth: &Earth,
    motions: &[Result<Motion, String>],
    window: &Window,
    min_snr: f32,
) -> (Vec<Station>, Vec<Outcome>) {
    let mut outcomes = Vec::with_capacity(motions.len());
    let mut converted = Vec::new();
    for motion in motions {
        let station = motion.as_ref().map_err(Clone::clone).and_then(|r| {
            let station = convert(event, earth, r, window).map_err(|s| s.to_string())?;
            let ratio = snr(event, earth, r, window);
            match ratio {
                Some(ratio) if ratio < min_snr => Err(Skip::Noise(ratio).to_string()),
                _ => Ok((station, ratio)),
            }
        });
        match station {
            Ok((s, ratio)) => {
                converted.push((outcomes.len(), s));
                outcomes.push(Ok(ratio));
            }
            Err(e) => outcomes.push(Err(e)),
        }
    }
    let (index, mut stations): (Vec<usize>, Vec<Station>) = converted.into_iter().unzip();
    let skips = outliers(&stations);
    for (&i, skip) in index.iter().zip(&skips) {
        if let Some(skip) = skip {
            outcomes[i] = Err(skip.to_string());
        }
    }
    let mut skips = skips.iter();
    stations.retain(|_| skips.next().is_some_and(Option::is_none));
    (stations, outcomes)
}

/// The skip for each station whose peak, divided by its geometrical
/// spreading, exceeds [`OUTLIER`] times the median of the stations of its
/// phase and component. A group of fewer than three stations is not checked.
pub fn outliers(stations: &[Station]) -> Vec<Option<Skip>> {
    let corrected = |s: &Station| s.peak / s.spreading;
    let median = |of: &Station| {
        let mut peaks: Vec<f32> = stations
            .iter()
            .filter(|s| s.phase == of.phase && s.component == of.component)
            .map(corrected)
            .collect();
        if peaks.len() < 3 {
            return None;
        }
        peaks.sort_by(f32::total_cmp);
        Some(peaks[peaks.len() / 2])
    };
    stations
        .iter()
        .map(|s| {
            let ratio = corrected(s) / median(s)?;
            (ratio > OUTLIER).then_some(Skip::Amplitude(ratio))
        })
        .collect()
}

/// The RMS of the filtered window over the RMS of the record before it,
/// filtered the same way: up to `window.duration` seconds of it. `None` when
/// the record holds less than [`MIN_NOISE`] seconds before the window, or
/// the noise is zero.
pub fn snr(event: &Event, earth: &Earth, motion: &Motion, window: &Window) -> Option<f32> {
    let record = motion.first();
    let geometry = earth.geometry(
        (event.latitude, event.longitude),
        (record.latitude, record.longitude),
    );
    let travel = earth.travel(window.phase, geometry.distance);
    let available = motion
        .parts
        .iter()
        .map(|(_, r)| start(event, r, window, travel))
        .fold(f32::INFINITY, f32::min);
    let length = window.duration.min(available);
    if length < MIN_NOISE {
        return None;
    }
    let before = Window {
        lead: window.lead + length,
        duration: length,
        ..*window
    };
    let rms = |w: &Window| {
        let y = filtered(event, motion, w, travel).ok()?;
        let sum: f32 = y.iter().map(|v| v * v).sum();
        Some((sum / y.len() as f32).sqrt())
    };
    let noise = rms(&before)?;
    (noise > 0.0).then_some(rms(window)? / noise)
}

/// The transverse motion of two horizontals of one sensor, on a channel
/// ending in T. Positive motion points 90 degrees anticlockwise of the back
/// azimuth, `rotSH.f`'s `N sin(baz) - E cos(baz)`. The channels must share a
/// sample interval and point at right angles.
pub fn transverse(event: &Event, earth: &Earth, a: Record, b: Record) -> Result<Motion, String> {
    if (a.dt - b.dt).abs() > 1e-3 * a.dt {
        return Err("the horizontals' sample intervals differ".into());
    }
    let (Some(za), Some(zb)) = (a.azimuth, b.azimuth) else {
        return Err("a horizontal has no azimuth".into());
    };
    if ((zb - za).to_radians().sin()).abs() < 0.99 {
        return Err(format!(
            "the horizontals at {za} and {zb} degrees are not orthogonal"
        ));
    }
    let back_azimuth = earth
        .geometry((event.latitude, event.longitude), (a.latitude, a.longitude))
        .back_azimuth;
    let gain = |azimuth: f32| (back_azimuth - azimuth).to_radians().sin();
    Ok(Motion {
        channel: format!("{}T", &a.channel[..a.channel.len() - 1]),
        parts: vec![(gain(za), a), (gain(zb), b)],
    })
}

/// The ground motion of one `fort.1` station: records summed with gains after
/// each is deconvolved on its own.
pub struct Motion {
    /// The SEED channel code of the sum.
    pub channel: String,
    /// At least one record, all with one sample interval.
    pub parts: Vec<(f32, Record)>,
}

impl Motion {
    /// The record the station takes its code and position from.
    fn first(&self) -> &Record {
        &self.parts[0].1
    }
}

impl From<Record> for Motion {
    fn from(record: Record) -> Self {
        Self {
            channel: record.channel.clone(),
            parts: vec![(1.0, record)],
        }
    }
}

/// The motion's window, each part cut and deconvolved, then summed over the
/// samples every part holds.
fn filtered(
    event: &Event,
    motion: &Motion,
    window: &Window,
    travel: f32,
) -> Result<Vec<f32>, Skip> {
    let mut sum: Option<Vec<f32>> = None;
    for (gain, record) in &motion.parts {
        let y = cut(event, record, window, travel)?;
        let y = deconvolve(&y, record, window, event.output);
        sum = Some(match sum {
            None => y.iter().map(|v| gain * v).collect(),
            Some(s) => s.iter().zip(&y).map(|(s, v)| s + gain * v).collect(),
        });
    }
    Ok(sum.unwrap_or_default())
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

/// The window's samples with their mean removed. `travel` is the onset in
/// seconds after the origin.
fn cut(event: &Event, record: &Record, window: &Window, travel: f32) -> Result<Vec<f32>, Skip> {
    let start = start(event, record, window, travel);
    if start < 0.0 {
        return Err(Skip::BeforeRecord);
    }
    let n = record.samples.len();
    let first = (start / record.dt + 1.5) as usize;
    if first > n {
        return Err(Skip::AfterRecord);
    }
    let last = (((start + window.duration) / record.dt + 1.5) as usize).min(n);
    if last < first {
        return Err(Skip::ShortWindow);
    }
    let y = &record.samples[first - 1..last];
    let mut sum = 0.0f32;
    for v in y {
        sum += v;
    }
    let mean = sum / y.len() as f32;
    Ok(y.iter().map(|v| v - mean).collect())
}

/// The window start in seconds after the record's first sample.
fn start(event: &Event, record: &Record, window: &Window, travel: f32) -> f32 {
    let minutes = (60 * (event.origin.minute - record.start.minute)) as f32;
    minutes + event.origin.second + travel - record.start.second - window.lead
}

/// Divides the instrument response out of `y`, band-passes it with zero
/// phase, and scales it to micrometres (per second, per second squared) of
/// `output`.
fn deconvolve(y: &[f32], record: &Record, window: &Window, output: Quantity) -> Vec<f32> {
    let response = &record.response;
    let nn = y.len().next_power_of_two();
    let mut z = vec![Complex::default(); nn];
    for (z, &y) in z.iter_mut().zip(y) {
        *z = Complex::new(y, 0.0);
    }
    cfft(&mut z, false);
    let df = 1.0 / (record.dt * nn as f32);
    let dw = df * PI * 2.0;
    // Each extra zero at the origin integrates once; each factor `i 2 pi f`
    // differentiates once.
    let integrations = response.units as i32 - output as i32;
    let mut zeros = response.zeros.clone();
    zeros.resize(
        zeros.len() + integrations.max(0) as usize,
        Complex::default(),
    );
    for i in 2..=nn / 2 + 1 {
        let f = df * (i - 1) as f32;
        let w = dw * (i - 1) as f32;
        let low = if window.low == 0.0 {
            1.0
        } else {
            1.0 - 1.0 / (1.0 + power(f / window.low))
        };
        let high = if window.high == 0.0 {
            1.0
        } else {
            1.0 / (1.0 + power(f / window.high))
        };
        let mut zt = Complex::new(1.0, 0.0);
        for &p in &response.poles {
            zt = zt * imag_minus(w, p);
        }
        for &q in &zeros {
            zt = zt / imag_minus(w, q);
        }
        let mut zc = zt.scale(low * high);
        for _ in integrations..0 {
            zc = zc.mul_imag(2.0 * PI * f);
        }
        z[i - 1] = z[i - 1] * zc;
        if i == nn / 2 + 1 {
            z[i - 1].im = 0.0;
        }
        z[nn - i + 1] = z[i - 1].conj();
    }
    z[0] = Complex::default();
    cfft(&mut z, true);
    let scale = 1.0e6 / (response.normalisation * response.sensitivity);
    z[..y.len()]
        .iter()
        .map(|z| z.re / nn as f32 * scale)
        .collect()
}

/// `x^8`, the band-pass order, by repeated squaring as gfortran expands
/// `X**8`.
fn power(x: f32) -> f32 {
    let x2 = x * x;
    let x4 = x2 * x2;
    x4 * x4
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

#[cfg(test)]
mod tests {
    use super::*;

    fn station(component: i32, peak: f32, spreading: f32) -> Station {
        Station {
            name: String::new(),
            azimuth: 0.0,
            back_azimuth: 0.0,
            distance: 60.0,
            slowness: 0.0,
            spreading,
            onset: 20,
            phase: 1,
            component,
            instrument: Instrument::Gdsn {
                power: 0,
                magnification: 1.0,
                normalisation: 1.0,
                poles: Vec::new(),
                zeros: Vec::new(),
            },
            peak,
            dt: 0.5,
            samples: Vec::new(),
        }
    }

    /// Yauca's peaks and spreading factors: RCBR's drifting channel against
    /// the weakest and strongest good stations.
    #[test]
    fn a_drifting_channel_is_skipped_and_the_spread_of_good_ones_kept() {
        let stations = [
            station(1, 65.4, 6.95),
            station(1, 49.4, 9.30),
            station(1, 54.5, 5.10),
            station(1, 1654.0, 10.42),
            station(1, 62.8, 6.57),
        ];
        let skips = outliers(&stations);
        assert!(matches!(skips[3], Some(Skip::Amplitude(r)) if r > OUTLIER));
        assert!(skips.iter().enumerate().all(|(i, s)| i == 3 || s.is_none()));
    }

    /// Ground displacement made of sinusoids on exact FFT bins, recorded
    /// through poles and zeros, comes back from `deconvolve` as micrometres
    /// of the requested quantity: the response divided out and the motion
    /// differentiated or integrated as the units ask.
    #[test]
    fn deconvolution_returns_the_ground_motion() {
        const SEISMOMETER: [(f64, f64); 3] = [(-0.037, 0.037), (-0.037, -0.037), (-251.3, 0.0)];
        let (dt, n) = (0.05f32, 1024);
        // (bin, metres, phase): 0.06, 0.33 and 1.17 Hz.
        let waves = [(3, 2e-6, 0.4), (17, 5e-7, 2.1), (60, 1e-7, -1.0)];
        let cases = [
            (
                "velocity seismometer, displacement out",
                Quantity::Velocity,
                2,
                Quantity::Displacement,
            ),
            (
                "velocity seismometer, velocity out",
                Quantity::Velocity,
                2,
                Quantity::Velocity,
            ),
            (
                "displacement response, acceleration out",
                Quantity::Displacement,
                3,
                Quantity::Acceleration,
            ),
        ];
        let (normalisation, sensitivity) = (2.5f32, 6.3e8f32);
        for (name, units, origin_zeros, output) in cases {
            // (re, im) products in f64, so the recording adds no error.
            let mul = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
            let div = |a: (f64, f64), b: (f64, f64)| {
                let d = b.0 * b.0 + b.1 * b.1;
                ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d)
            };
            let power = |s: (f64, f64), k: i32| (0..k).fold((1.0, 0.0), |z, _| mul(z, s));
            // Counts and the expected output: the response, then the derivative,
            // applied to each sinusoid as a complex gain.
            let mut counts = vec![0f32; n];
            let mut expected = vec![0f64; n];
            for (bin, amplitude, phase) in waves {
                let w = std::f64::consts::TAU * bin as f64 / (f64::from(dt) * n as f64);
                let s = (0.0, w);
                let mut gain = power(s, units as i32 + origin_zeros);
                for p in SEISMOMETER {
                    gain = div(gain, (s.0 - p.0, s.1 - p.1));
                }
                let gain = mul(gain, (f64::from(normalisation * sensitivity), 0.0));
                let out = power(s, output as i32);
                for (i, (c, e)) in counts.iter_mut().zip(&mut expected).enumerate() {
                    let t = w * i as f64 * f64::from(dt) + phase;
                    let wave = |g: (f64, f64)| amplitude * (g.0 * t.cos() - g.1 * t.sin());
                    *c += wave(gain) as f32;
                    *e += 1e6 * wave(out);
                }
            }
            let record = Record {
                code: String::new(),
                channel: "BHZ".into(),
                latitude: 0.0,
                longitude: 0.0,
                azimuth: None,
                start: Time {
                    minute: 0,
                    second: 0.0,
                },
                dt,
                samples: counts.clone(),
                response: Response {
                    units,
                    normalisation,
                    sensitivity,
                    poles: SEISMOMETER
                        .map(|(re, im)| Complex::new(re as f32, im as f32))
                        .to_vec(),
                    zeros: vec![Complex::default(); origin_zeros as usize],
                },
            };
            let window = Window {
                phase: Phase::P,
                lead: 0.0,
                duration: 0.0,
                dt,
                low: 0.0,
                high: 0.0,
            };
            let got = deconvolve(&counts, &record, &window, output);
            let peak = expected.iter().fold(0f64, |a, x| a.max(x.abs()));
            for (i, (g, e)) in got.iter().zip(&expected).enumerate() {
                assert!(
                    (f64::from(*g) - e).abs() < 1e-3 * peak,
                    "{name}: sample {i}: {g}, want {e}"
                );
            }
        }
    }

    #[test]
    fn components_are_compared_only_with_themselves() {
        let stations = [
            station(1, 10.0, 1.0),
            station(1, 11.0, 1.0),
            station(1, 12.0, 1.0),
            station(2, 500.0, 1.0),
            station(2, 520.0, 1.0),
        ];
        assert!(outliers(&stations).iter().all(Option::is_none));
    }
}
