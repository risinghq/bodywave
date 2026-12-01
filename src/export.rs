//! The solution as a file other programs read: `solution.json`.
//!
//! Moments are in N m. Tensors use the GCMT and QuakeML frame: r up,
//! t south, p east.

use libmseed::time::{Subseconds, TimeFormat};
use serde_json::{Value, json};

use crate::event::Config;
use crate::formats::solution::{Mechanism, Solution, Subevent};

/// `Mechanism` and `tensor` moments are in units of 1e18 N m.
const UNIT: f32 = 1e18;
const EARTH_RADIUS: f64 = 6371.0;

pub fn json(solution: &Solution, config: &Config) -> String {
    let s = solution;
    let subevents: Vec<Value> = s
        .rounds
        .last()
        .map(|r| r.iter().map(|e| subevent(e, s, config)).collect())
        .unwrap_or_default();
    let stations: Vec<Value> = s
        .stations
        .iter()
        .map(|f| {
            json!({
                "name": f.name.trim(),
                "distance": n(f.distance),
                "azimuth": n(f.azimuth),
                "weight": n(f.weight),
            })
        })
        .collect();
    let document = json!({
        "event": {
            "title": config.title,
            "origin": config.origin.format(TimeFormat::IsoMonthDay, Subseconds::Micro),
            "latitude": n(config.latitude),
            "longitude": n(config.longitude),
            "depth": n(config.depth),
        },
        "structure": s.structure.trim(),
        "basis": s.basis,
        "magnitude": n(s.magnitude),
        "variance": n(s.variance),
        "mechanism": mechanism(s.total),
        "tensor": tensor(&s.tensor),
        "subevents": subevents,
        "stations": stations,
    });
    let mut text = serde_json::to_string_pretty(&document).expect("a JSON value");
    text.push('\n');
    text
}

fn subevent(e: &Subevent, s: &Solution, config: &Config) -> Value {
    let (latitude, longitude) = destination(
        config.latitude.into(),
        config.longitude.into(),
        e.distance.into(),
        e.azimuth.into(),
    );
    json!({
        "time": n(e.time),
        "latitude": n(latitude as f32),
        "longitude": n(longitude as f32),
        "depth": n(s.h0 + e.offset * s.dip.to_radians().sin()),
        "distance": n(e.distance),
        "azimuth": n(e.azimuth),
        "mechanism": mechanism(e.mechanism),
        "tensor": tensor(&e.tensor),
        "variance": n(e.variance),
    })
}

/// `second` is the isotropic part under the moment-tensor basis, else the
/// non-double-couple part; both are fractions of the moment.
fn mechanism(m: Mechanism) -> Value {
    json!({
        "moment": n(m.moment * UNIT),
        "second": n(m.second),
        "strike": n(m.strike),
        "dip": n(m.dip),
        "rake": n(m.slip),
    })
}

/// `m` is x north, y east, z down, in Fortran column order.
fn tensor(m: &[f32; 9]) -> Value {
    let at = |i: usize, j: usize| m[i + 3 * j] * UNIT;
    json!({
        "mrr": n(at(2, 2)),
        "mtt": n(at(0, 0)),
        "mpp": n(at(1, 1)),
        "mrt": n(at(0, 2)),
        "mrp": n(-at(1, 2)),
        "mtp": n(-at(0, 1)),
    })
}

/// `x` at f32 precision: widened to f64 it would print digits it does not
/// hold.
fn n(x: f32) -> Value {
    json!(x.to_string().parse::<f64>().expect("a decimal"))
}

/// The point `distance` km from (`latitude`, `longitude`) along `azimuth`,
/// on a sphere.
fn destination(latitude: f64, longitude: f64, distance: f64, azimuth: f64) -> (f64, f64) {
    let (phi, lambda) = (latitude.to_radians(), longitude.to_radians());
    let (delta, theta) = (distance / EARTH_RADIUS, azimuth.to_radians());
    let phi2 = (phi.sin() * delta.cos() + phi.cos() * delta.sin() * theta.cos()).asin();
    let lambda2 = lambda
        + (theta.sin() * delta.sin() * phi.cos()).atan2(delta.cos() - phi.sin() * phi2.sin());
    (phi2.to_degrees(), lambda2.to_degrees())
}
