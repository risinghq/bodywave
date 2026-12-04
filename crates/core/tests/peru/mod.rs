//! The reference package's Peru example, which the core's slip tests and the
//! CLI's share. Each test crate uses only some of it.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use bodywave_core::formats::slip::{self, Parameters};
use bodywave_core::formats::{structure, tsunami, waveforms};

pub fn reference() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference")
}

pub fn read(path: &str) -> Vec<u8> {
    fs::read(reference().join(path)).unwrap()
}

pub fn text(path: &str) -> String {
    String::from_utf8(read(path)).unwrap()
}

/// Tsunami rows on the Peru plane: on cell `c`, counted along strike
/// fastest, a pulse whose time grows with the distance from the corner, the
/// rake 90 pulse larger than the rake 0 one.
pub fn tsunami_rows(p: &Parameters) -> tsunami::Rows {
    let (nx, ny) = (p.strike_axis.count, p.dip_axis.count);
    let pulse = |t0: f32, amplitude: f32| -> Vec<f32> {
        (0..80)
            .map(|t| amplitude * (-((t as f32 - t0) / 3.0).powi(2)).exp())
            .collect()
    };
    let t0 = |c: usize| 8.0 + 4.0 * (c % nx) as f32 + 5.0 * (c / nx) as f32;
    tsunami::Rows {
        record: "dart:test".into(),
        gauge: tsunami::Gauge {
            name: "test".into(),
            lon: -80.0,
            lat: -20.0,
            depth: 4000.0,
        },
        start: 900.0,
        interval: 60.0,
        strike_count: nx,
        dip_count: ny,
        observed: vec![0.0; 80],
        rake0: (0..nx * ny).map(|c| pulse(t0(c) + 2.0, 0.03)).collect(),
        rake90: (0..nx * ny).map(|c| pulse(t0(c), 0.05)).collect(),
    }
}

/// The Peru example with the weights the event file below gives:
/// BOSA, TUC and SSPA are records 17, 19 and 22.
pub fn peru() -> (Parameters, structure::Structure, waveforms::Waveforms) {
    let mut parameters = slip::parse(&text("examples/input/i_mom3")).unwrap();
    parameters.weights = (1..=22)
        .map(|n| if [17, 19, 22].contains(&n) { 0.2 } else { 1.0 })
        .collect();
    let structure = structure::parse(&text("examples/input/fort.2.Peru")).unwrap();
    let waveforms = waveforms::parse(&text("examples/input/fort.1.Peru")).unwrap();
    (parameters, structure, waveforms)
}
