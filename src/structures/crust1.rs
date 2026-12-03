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

/// CRUST1.0's water.
const WATER: Layer = Layer {
    vp: 1.5,
    vs: 0.0,
    density: 1.02,
    thickness: 0.0,
};

impl Column {
    /// The column under a solid surface `elevation` km above sea level, such
    /// as a bathymetry model's point at the epicentre. Under the sea, water
    /// fills down to the surface. The solid layers keep their depths below sea
    /// level: one above the surface is dropped and one it cuts is thinned, and
    /// the top one reaches up to a surface above CRUST1.0's.
    pub fn resurfaced(&self, elevation: f32) -> Column {
        let solid = self.layers.iter().skip_while(|l| l.vs == 0.0);
        let water = self.layers.len() - solid.clone().count();
        let water_depth: f32 = self.layers[..water].iter().map(|l| l.thickness).sum();
        let mut top = self.top - water_depth;
        let mut layers = Vec::new();
        if elevation < 0.0 {
            layers.push(Layer {
                thickness: round(-elevation),
                ..WATER
            });
        }
        let mut surface = elevation;
        for layer in solid {
            let base = top - layer.thickness;
            top = base;
            if layer.thickness == 0.0 {
                layers.push(*layer);
                break;
            }
            if base < surface {
                layers.push(Layer {
                    thickness: round(surface - base),
                    ..*layer
                });
                surface = base;
            }
        }
        Column {
            top: elevation.max(0.0),
            layers,
            ..*self
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_surface_keeps_the_solid_layers_depths() {
        let layer = |vs, thickness| Layer {
            vp: 1.5 + vs,
            vs,
            density: 2.0,
            thickness,
        };
        // 1.01 km of water, 0.5 km of sediment over a crust whose base is
        // 31.51 km below sea level.
        let cell = Column {
            north: -15,
            west: -74,
            top: 0.0,
            layers: vec![
                layer(0.0, 1.01),
                layer(1.0, 0.5),
                layer(3.5, 30.0),
                layer(4.5, 0.0),
            ],
        };
        let cases = [
            ("shallower water", -0.10, 0.0, vec![0.10, 1.41, 30.0, 0.0]),
            ("deeper water", -1.50, 0.0, vec![1.50, 0.01, 30.0, 0.0]),
            ("under the sediment", -2.00, 0.0, vec![2.00, 29.51, 0.0]),
            ("land", 0.13, 0.13, vec![1.64, 30.0, 0.0]),
        ];
        for (name, elevation, top, thicknesses) in cases {
            let column = cell.resurfaced(elevation);
            let got: Vec<f32> = column.layers.iter().map(|l| l.thickness).collect();
            assert_eq!(got, thicknesses, "{name}");
            assert_eq!(column.top, top, "{name}");
            assert_eq!(column.layers[0].vs == 0.0, elevation < 0.0, "{name}");
        }
    }
}
