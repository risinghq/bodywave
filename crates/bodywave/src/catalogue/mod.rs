//! Catalogue events, and the event file `bodywave new` writes from one. The
//! HTTP calls live in `main`.

pub mod igp;
pub mod usgs;

use std::fmt::Write as _;

use libmseed::NsTime;
use libmseed::time::{Subseconds, TimeFormat};

/// Below this magnitude the teleseismic P is too weak for the inversion.
pub const SMALLEST: f32 = 6.0;

/// The P sample interval of the file `bodywave new` writes, in seconds.
const DT: f32 = 0.5;

/// `new` writes a `[slip]` table for an event at least this large and
/// shallower than this, in km. The point-source subevents miss part of such
/// a rupture's moment, which slip recovers. Deeper events gain nothing from
/// slip.
const SLIP_MW: f32 = 7.6;
const SLIP_DEPTH: f32 = 70.0;

/// `new` writes an `[sh]` table for an event shallower than this, in km. P
/// alone leaves the rake of a shallow source loosely bound; SH binds it.
const SH_DEPTH: f32 = 70.0;

/// Above this depth in km, the subevents' trapezoids together last 1.5 times
/// the GCMT source duration, which lifts the point-source moment of the
/// 2015-2025 M7+ catalogue from 0.16 below USGS to 0.04 at the median. Deeper
/// events are shorter than the scaling: longer trapezoids there worsen the
/// mechanism and the moment, so they keep the short ones. Their fit instead
/// runs a quarter of the depth in seconds, past pP: without pP their moment
/// fell 0.17 short at the median.
const DEEP: f32 = 300.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Hypocentre {
    pub origin: NsTime,
    pub latitude: f32,
    pub longitude: f32,
    /// Kilometres.
    pub depth: f32,
    pub magnitude: f32,
}

impl Hypocentre {
    /// The origin time to the second, as `2024-06-28 05:36:37`.
    pub fn when(&self) -> String {
        self.origin
            .format(TimeFormat::IsoMonthDay, Subseconds::None)
            .replace('T', " ")
    }
}

/// A catalogue moment tensor, as its double couple.
#[derive(Debug, Clone, PartialEq)]
pub struct Tensor {
    /// The solution type, such as `Mww`.
    pub kind: String,
    /// N m.
    pub moment: f32,
    /// Centroid depth in km.
    pub depth: f32,
    pub planes: [Plane; 2],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    pub strike: f32,
    pub dip: f32,
    pub rake: f32,
}

/// The inversion window and grid for an event of one size.
#[derive(Debug, PartialEq)]
struct Window {
    half_duration: f32,
    length: f32,
    /// The latest onset searched for each subevent, in seconds.
    span: f32,
    subevents: usize,
    /// The trapezoid's `t1` and `t2`.
    time_function: (u32, u32),
    /// Values of `t1` to try. Empty fits `time_function` as written.
    rises: Vec<f32>,
    duration: f32,
    count: usize,
    nt: usize,
    slip_length: f32,
    /// The slip cell size in km.
    slip_spacing: f32,
}

/// The `search` answer as aligned columns, one event per line.
pub fn table(events: &[usgs::Listed]) -> String {
    let width = events.iter().map(|e| e.id.len()).max().unwrap_or(0).max(2);
    let mut out = format!(
        "{:width$}  Origin (UTC)         M         Depth    Fault model  Place\n",
        "Id"
    );
    for e in events {
        let h = &e.hypocentre;
        let _ = writeln!(
            out,
            "{:width$}  {}  {:<8}  {:>4.0} km  {:<11}  {}",
            e.id,
            h.when(),
            format!("{:.1} {}", h.magnitude, e.kind),
            h.depth,
            if e.finite_fault { "yes" } else { "" },
            e.place,
        );
    }
    out
}

/// The event file for `event`. `local` is a hypocentre from another
/// catalogue, with its name, that replaces USGS's. `elevation` is GMRT's at
/// the epicentre, in km.
pub fn event_file(
    event: &usgs::Event,
    local: Option<(&str, &Hypocentre)>,
    elevation: f32,
) -> String {
    let (located, h) = match local {
        Some((name, h)) => (format!(", the hypocentre from {name}"), h),
        None => (String::new(), &event.hypocentre),
    };
    let m0 = event
        .tensor
        .as_ref()
        .map_or_else(|| moment(h.magnitude), |t| t.moment);
    let plane = event.tensor.as_ref().map(|t| {
        let [a, b] = t.planes;
        if a.dip <= b.dip { a } else { b }
    });
    let slip = plane.filter(|_| m0 >= moment(SLIP_MW) && h.depth < SLIP_DEPTH);
    let w = window(m0, h.depth, slip.is_some());
    let date = h.origin.format(TimeFormat::IsoMonthDay, Subseconds::None);

    let mut out = String::new();
    let _ = writeln!(
        out,
        "# Written by `bodywave new` from USGS {}{located}.",
        event.id
    );
    let _ = writeln!(out, "title = \"M{:.1} {}\"", h.magnitude, &date[..10]);
    let _ = writeln!(
        out,
        "origin = \"{}\"",
        h.origin
            .format(TimeFormat::IsoMonthDay, Subseconds::MicroNone)
    );
    let _ = writeln!(out, "latitude = {}", h.latitude);
    let _ = writeln!(out, "longitude = {}", h.longitude);
    let _ = writeln!(out, "depth = {}", h.depth);
    let _ = writeln!(out, "elevation = {elevation}");
    out += "structure = \"structure.toml\"\n\n";

    let _ = writeln!(
        out,
        "[p]\nlead = 10\nduration = {}\ndt = {DT}\nlow = 0.002\nhigh = 1.0\n",
        w.duration
    );
    if h.depth < SH_DEPTH {
        out += "[sh]\nlead = 10\nduration = 120\nlow = 0.002\nhigh = 1.0\n\n";
    }

    if let (Some(t), Some(plane)) = (&event.tensor, plane) {
        let _ = writeln!(
            out,
            "# USGS {} solution, event {}.\n[catalogue]\nsource = \"USGS {}\"\n\
             moment = {:e}\ndepth = {}\nstrike = {}\ndip = {}\nrake = {}\n",
            t.kind, event.id, t.kind, t.moment, t.depth, plane.strike, plane.dip, plane.rake
        );
    }

    if w.nt > 256 {
        let _ = writeln!(out, "[green]\nnt = {}\n", w.nt);
    }

    let rises = match w.rises.as_slice() {
        [] => String::new(),
        rises => format!("rises = {rises:?}\n"),
    };
    let _ = writeln!(
        out,
        "[inversion]\n\
         # Scaled from the GCMT half duration of the moment, {:.1} s.\n\
         length = {}\nmax_velocity = 4.0\n\
         time_function = {{ shape = \"trapezoid\", t1 = {}, t2 = {} }}\n\
         {rises}spans = [{}]\nbasis = \"double-couple\"\nshift = -10",
        w.half_duration,
        w.length,
        w.time_function.0,
        w.time_function.1,
        vec![w.span.to_string(); w.subevents].join(", ")
    );
    match plane {
        Some(p) => {
            let _ = writeln!(
                out,
                "# Along the strike of the shallower nodal plane, the hypocentre in the middle.\n\
                 grid = {{ line = {{ azimuth = {}, spacing = 10, count = {}, reference = {} }} }}",
                p.strike.round(),
                w.count,
                w.count / 2 + 1
            );
        }
        None => {
            out += "# USGS has no moment tensor for the event: one point, at the hypocentre.\n\
                    grid = { points = [[0, 0]] }\n";
        }
    }
    if let Some(plane) = slip {
        out += &slip_table(&w, plane, h.depth);
    }
    out
}

/// The `[slip]` table on `plane`, the hypocentre `depth` km deep. The
/// hypocentre cell has at most two rows above it, as many as keep the
/// fault's top edge below the surface.
fn slip_table(w: &Window, plane: Plane, depth: f32) -> String {
    let s = w.slip_spacing;
    let up = (depth / (s * plane.dip.to_radians().sin()) - 0.5)
        .floor()
        .clamp(0.0, 2.0) as usize;
    format!(
        "\n[slip]\n\
         # The shallower nodal plane, 13 by 5 cells around the hypocentre.\n\
         start = -5\nlength = {}\nstrike = {}\ndip = {}\nrake = {}\n\
         strike_axis = {{ count = 13, reference = 7, spacing = {s} }}\n\
         dip_axis = {{ count = 5, reference = {}, spacing = {s} }}\n\
         velocity = 2.5\nrise = 6\nlag = 6\nwindows = 5\n",
        w.slip_length,
        plane.strike,
        plane.dip,
        plane.rake,
        up + 1
    )
}

/// Scalar moment in N m of moment magnitude `mw` (Hanks and Kanamori 1979).
fn moment(mw: f32) -> f32 {
    10f32.powf(1.5 * mw + 9.1)
}

/// The worked Atiquipa events, M7.1, fit 60 s with two subevents and a 2/4 s
/// trapezoid on five points 10 km apart. Larger events scale those with the
/// GCMT half duration, 1.05e-8 M0^(1/3) with M0 in dyne cm (Ekström et al.
/// 2012): the fit covers 4.5 half durations, each onset search three rounded
/// down, one subevent per five seconds of it, a trapezoid that widens every
/// 15 s, and the line a 2.5 km/s rupture on each side. Two 60 s spans leave
/// Pisco 80 degrees off, and 30 s spans fit Yauca 2024 worse than 20 s.
///
/// Above 70 km, an event with a half duration of 15 s, about M7.6, also tries
/// trapezoids 1.5 and 2 times as long: one too short loses moment. Smaller and
/// deeper events did not gain from the choice (docs/benchmarks.md).
///
/// The slip window runs 30 s past the point-source fit, and the records 60 s
/// past whichever window `run` fits. A slip cell is a sixth of a 2.5 km/s
/// rupture lasting two half durations, in steps of 5 km, so 13 cells along
/// strike hold that rupture running either way from the hypocentre. This
/// gives the 25 km cells of Pisco 2007 and the 30 km of Arequipa 2001.
fn window(moment: f32, depth: f32, slip: bool) -> Window {
    let half_duration = 1.05e-8 * (moment * 1e7).cbrt();
    let tens = |s: f32| 10.0 * (s / 10.0).ceil();
    let mut length = tens(4.5 * half_duration).max(60.0);
    if depth >= DEEP {
        length = length.max(tens(depth / 4.0));
    }
    let slip_length = length + 30.0;
    let duration = if slip { slip_length } else { length } + 60.0;
    let subevents = ((half_duration / 5.0).round() as usize).max(2);
    let rise = if depth < DEEP {
        ((half_duration / subevents as f32).round() as u32).max(1)
    } else {
        2 * ((half_duration / 15.0).round() as u32).max(1)
    };
    let rises = if depth < 70.0 && half_duration >= 15.0 {
        [1.0, 1.5, 2.0].map(|f| f * rise as f32).to_vec()
    } else {
        Vec::new()
    };
    Window {
        half_duration,
        length,
        span: (10.0 * (0.3 * half_duration).floor()).max(20.0),
        subevents,
        time_function: (rise, 2 * rise),
        rises,
        duration,
        count: 2 * ((2.5 * half_duration / 10.0).round() as usize).max(2) + 1,
        nt: ((duration / DT).ceil() as usize)
            .next_power_of_two()
            .max(256),
        slip_length,
        slip_spacing: 5.0 * (half_duration / 6.0).round().max(1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_scales_with_the_moment_and_depth() {
        let m71 = window(5.9e19, 30.0, false);
        assert_eq!((m71.length, m71.span, m71.duration), (60.0, 20.0, 120.0));
        assert_eq!((m71.subevents, m71.time_function), (2, (4, 8)));
        assert_eq!((m71.count, m71.nt), (5, 256));

        let deep = window(5.9e19, 600.0, false);
        assert_eq!((deep.subevents, deep.time_function), (2, (2, 4)));
        assert_eq!((deep.length, deep.duration, deep.nt), (150.0, 210.0, 512));

        let pisco = window(2.239e21, 39.0, false);
        assert_eq!((pisco.length, pisco.span), (140.0, 80.0));
        assert_eq!((pisco.subevents, pisco.time_function), (6, (5, 10)));
        assert_eq!(pisco.rises, [5.0, 7.5, 10.0]);
        assert!(m71.rises.is_empty());
        assert!(window(2.239e21, 120.0, false).rises.is_empty());

        let m88 = window(moment(8.8), 20.0, true);
        assert!(
            m88.length > 60.0 && m88.span > 20.0 && m88.count > 5,
            "{m88:?}"
        );
        assert!(m88.nt as f32 * DT >= m88.duration, "{m88:?}");
    }
}
