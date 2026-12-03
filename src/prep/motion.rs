//! The ground motion a station converts: one record, or two horizontals
//! rotated to the transverse.

use super::earth::Earth;
use super::{Event, Record};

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
    pub(super) fn first(&self) -> &Record {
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
