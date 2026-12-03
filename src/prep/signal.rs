//! A motion's window: each record cut around the onset, the instrument
//! response divided out, band-passed, and the parts summed.

use crate::fft::{Complex, cfft, imag_minus};

use super::motion::Motion;
use super::{Event, PI, Quantity, Record, Skip, Window};

/// The motion's window, each part cut and deconvolved, then summed over the
/// samples every part holds.
pub(super) fn filtered(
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
pub(super) fn start(event: &Event, record: &Record, window: &Window, travel: f32) -> f32 {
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

#[cfg(test)]
mod tests {
    use super::super::earth::Phase;
    use super::super::{Response, Time};
    use super::*;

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
}
