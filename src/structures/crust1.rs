//! CRUST1.0 (Laske et al. 2013), the published files from
//! <https://igppweb.ucsd.edu/~gabi/crust1.html>, gzipped unchanged in
//! data/crust1.0. Each file has one line per 1-degree cell, rows from 89.5 N
//! to 89.5 S and, within a row, columns from 179.5 W to 179.5 E. A line holds
//! nine values: water, ice, three sediment and three crystalline layers, then
//! the mantle under the Moho. `crust1.bnds` holds the top of each in km above
//! sea level; the others hold vp, vs and density.

use std::io::{BufRead, BufReader};

use flate2::bufread::GzDecoder;

use crate::formats::structure::Layer;

const BOUNDS: &[u8] = include_bytes!("../../data/crust1.0/crust1.bnds.gz");
const VP: &[u8] = include_bytes!("../../data/crust1.0/crust1.vp.gz");
const VS: &[u8] = include_bytes!("../../data/crust1.0/crust1.vs.gz");
const DENSITY: &[u8] = include_bytes!("../../data/crust1.0/crust1.rho.gz");

/// The CRUST1.0 column of one cell.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    /// The cell's north edge, in degrees.
    pub north: i32,
    /// The cell's west edge, in degrees.
    pub west: i32,
    /// The top of the column in km above sea level: the land surface, or the
    /// sea surface where the cell has water.
    pub top: f32,
    /// The layers with thickness, top down, and the mantle as the half-space.
    pub layers: Vec<Layer>,
}

/// The column of the cell holding `latitude` and `longitude`, in degrees.
pub fn column(latitude: f32, longitude: f32) -> Column {
    let row = ((90.0 - latitude).floor() as i32).clamp(0, 179);
    let col = ((longitude + 180.0).floor() as i32).rem_euclid(360);
    let line = (row * 360 + col) as usize;
    let [bounds, vp, vs, density] = [BOUNDS, VP, VS, DENSITY].map(|file| values(file, line));

    let mut layers: Vec<Layer> = (0..8)
        .filter(|&k| bounds[k] > bounds[k + 1])
        .map(|k| Layer {
            vp: vp[k],
            vs: vs[k],
            density: density[k],
            thickness: round(bounds[k] - bounds[k + 1]),
        })
        .collect();
    layers.push(Layer {
        vp: vp[8],
        vs: vs[8],
        density: density[8],
        thickness: 0.0,
    });
    Column {
        north: 90 - row,
        west: col - 180,
        top: bounds[0],
        layers,
    }
}

/// The nine values on line `line` of the gzipped file `file`.
fn values(file: &[u8], line: usize) -> [f32; 9] {
    let text = BufReader::new(GzDecoder::new(file))
        .lines()
        .nth(line)
        .expect("CRUST1.0 has 64800 lines")
        .expect("CRUST1.0 is gzipped text");
    let mut out = [0.0; 9];
    for (slot, value) in out.iter_mut().zip(text.split_whitespace()) {
        *slot = value.parse().expect("CRUST1.0 holds numbers");
    }
    out
}

/// To the 0.01 km the files give, which the f32 difference loses.
fn round(km: f32) -> f32 {
    (km * 100.0).round() / 100.0
}
