//! The screen on converted stations: a noise floor and an amplitude check
//! against the other stations of each component.

use crate::formats::waveforms::Station;

use super::earth::Earth;
use super::motion::Motion;
use super::signal::{filtered, start};
use super::{Event, Skip, Window, convert};

/// The shortest stretch of record before the window that [`snr`] measures
/// noise on, in seconds.
const MIN_NOISE: f32 = 20.0;

/// The largest [`Skip::Amplitude`] ratio a station keeps. A double couple's P
/// radiation keeps every station within a few times the median; a drifting or
/// mis-scaled channel lands tens of times above it.
pub const OUTLIER: f32 = 5.0;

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

#[cfg(test)]
mod tests {
    use crate::formats::waveforms::Instrument;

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
