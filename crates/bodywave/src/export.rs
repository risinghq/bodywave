//! The solution as files other programs read: `solution.json`, and
//! `solution.xml` in QuakeML 1.2.
//!
//! Moments are in N m. Tensors use the GCMT and QuakeML frame: r up,
//! t south, p east.

use libmseed::time::{Subseconds, TimeFormat};
use serde_json::{Map, Value, json};

use crate::event::Config;
use crate::formats::inversion::Basis;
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
            "origin": origin(config),
            "latitude": n(config.latitude),
            "longitude": n(config.longitude),
            "depth": n(config.depth),
        },
        "structure": s.structure.trim(),
        "basis": s.basis,
        "magnitude": n(s.magnitude),
        "variance": n(s.variance),
        "mechanism": mechanism(s.total, s.basis),
        "tensor": tensor(&s.tensor),
        "subevents": subevents,
        "stations": stations,
    });
    let mut text = serde_json::to_string_pretty(&document).expect("a JSON value");
    text.push('\n');
    text
}

/// One event with the hypocentre as its origin, the moment magnitude and the
/// summed mechanism. QuakeML has no place for subevents; `solution.json`
/// holds them.
pub fn quakeml(solution: &Solution, config: &Config) -> String {
    let s = solution;
    let time = origin(config);
    let digits: String = time.chars().filter(char::is_ascii_digit).take(14).collect();
    let id = format!("smi:local/bodywave/{digits}");
    let m = s.total;
    let tensor: String = gcmt(&s.tensor)
        .iter()
        .map(|(k, v)| format!("\n            <{k}><value>{v:e}</value></{k}>"))
        .collect();
    let title = escape(&config.title);
    let (latitude, longitude) = (config.latitude, config.longitude);
    let depth = config.depth * 1000.0;
    let (moment, variance) = (m.moment * UNIT, s.variance);
    let (strike, dip, rake) = (m.strike, m.dip, m.slip);
    let (magnitude, kind) = (s.magnitude, inversion_type(s.basis));
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<q:quakeml xmlns:q="http://quakeml.org/xmlns/quakeml/1.2" xmlns="http://quakeml.org/xmlns/bed/1.2">
  <eventParameters publicID="{id}">
    <event publicID="{id}/event">
      <description><text>{title}</text></description>
      <type>earthquake</type>
      <preferredOriginID>{id}/origin</preferredOriginID>
      <preferredMagnitudeID>{id}/magnitude</preferredMagnitudeID>
      <preferredFocalMechanismID>{id}/mechanism</preferredFocalMechanismID>
      <origin publicID="{id}/origin">
        <time><value>{time}</value></time>
        <latitude><value>{latitude}</value></latitude>
        <longitude><value>{longitude}</value></longitude>
        <depth><value>{depth}</value></depth>
      </origin>
      <magnitude publicID="{id}/magnitude">
        <mag><value>{magnitude}</value></mag>
        <type>Mw</type>
        <originID>{id}/origin</originID>
      </magnitude>
      <focalMechanism publicID="{id}/mechanism">
        <triggeringOriginID>{id}/origin</triggeringOriginID>
        <nodalPlanes>
          <nodalPlane1>
            <strike><value>{strike}</value></strike>
            <dip><value>{dip}</value></dip>
            <rake><value>{rake}</value></rake>
          </nodalPlane1>
        </nodalPlanes>
        <momentTensor publicID="{id}/tensor">
          <derivedOriginID>{id}/origin</derivedOriginID>
          <scalarMoment><value>{moment:e}</value></scalarMoment>
          <tensor>{tensor}
          </tensor>
          <variance>{variance}</variance>
          <methodID>smi:local/bodywave/kikuchi-kanamori</methodID>
          <category>teleseismic</category>
          <inversionType>{kind}</inversionType>
        </momentTensor>
      </focalMechanism>
    </event>
  </eventParameters>
</q:quakeml>
"#
    )
}

fn origin(config: &Config) -> String {
    config
        .origin
        .format(TimeFormat::IsoMonthDayZ, Subseconds::Micro)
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
        "mechanism": mechanism(e.mechanism, s.basis),
        "tensor": tensor(&e.tensor),
        "variance": n(e.variance),
    })
}

/// `Mechanism::second` is the isotropic weight under the moment-tensor basis.
/// Otherwise it is the moment less the largest eigenvalue, `-(e1 + e3) / 2`:
/// half the intermediate eigenvalue of a tensor with no isotropic part, and
/// zero for a double couple.
fn mechanism(m: Mechanism, basis: Basis) -> Value {
    let (key, value) = if basis == Basis::MomentTensor {
        ("isotropic", m.second)
    } else {
        ("intermediate", 2.0 * m.second)
    };
    json!({
        "moment": n(m.moment * UNIT),
        key: n(value * UNIT),
        "strike": n(m.strike),
        "dip": n(m.dip),
        "rake": n(m.slip),
    })
}

fn tensor(m: &[f32; 9]) -> Value {
    let elements: Map<String, Value> = gcmt(m)
        .iter()
        .map(|(k, v)| (k.to_lowercase(), n(*v)))
        .collect();
    elements.into()
}

/// `m` is x north, y east, z down, in Fortran column order.
fn gcmt(m: &[f32; 9]) -> [(&'static str, f32); 6] {
    let at = |i: usize, j: usize| m[i + 3 * j] * UNIT;
    [
        ("Mrr", at(2, 2)),
        ("Mtt", at(0, 0)),
        ("Mpp", at(1, 1)),
        ("Mrt", at(0, 2)),
        ("Mrp", -at(1, 2)),
        ("Mtp", -at(0, 1)),
    ]
}

/// QuakeML's inversion types. A strike-slip tensor is a double couple: it
/// has no vertical element and no trace.
fn inversion_type(basis: Basis) -> &'static str {
    match basis {
        Basis::MomentTensor => "general",
        Basis::Deviatoric => "zero trace",
        Basis::DoubleCouple | Basis::StrikeSlip | Basis::VerticalDoubleCouple => "double couple",
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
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
