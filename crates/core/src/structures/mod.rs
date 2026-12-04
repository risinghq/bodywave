//! The structures built into the binary: `bodywave new -s` writes
//! one, and `bodywave sweep` takes them by name.

pub mod crust1;
pub mod gmrt;
mod mantle;

use std::fmt::Write as _;
use std::str::FromStr;

use serde::Deserialize;

use crate::formats::structure::Layer;

const AK135: &str = include_str!("../../data/structures/ak135.toml");
const PREM_OCEAN: &str = include_str!("../../data/structures/prem-ocean.toml");

const LASKE: &str = "Laske, G., Masters, G., Ma, Z. and Pasyanos, M. (2013). Update on CRUST1.0, a 1-degree global model of Earth's crust. Geophys. Res. Abstr., 15, EGU2013-2658.";
const KENNETT: &str = "Kennett, B. L. N., Engdahl, E. R. and Buland, R. (1995). Constraints on seismic velocities in the Earth from traveltimes. Geophys. J. Int., 122, 108-124.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    Crust1,
    Ak135,
    PremOcean,
}

impl Model {
    pub const ALL: [Model; 3] = [Model::Crust1, Model::Ak135, Model::PremOcean];

    pub fn name(self) -> &'static str {
        match self {
            Model::Crust1 => "crust1",
            Model::Ak135 => "ak135",
            Model::PremOcean => "prem-ocean",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Model::Crust1 => "CRUST1.0's cell at the epicentre, with its water and sediment",
            Model::Ak135 => "ak135's 35 km continental crust, no water",
            Model::PremOcean => "PREM's crust under 3 km of water",
        }
    }

    /// The structure file of the model for a source at an epicentre, in
    /// degrees, and a depth, in km. Under a source deeper than the model's
    /// half-space, the source column goes on through ak135's mantle. CRUST1.0
    /// puts its cell under `elevation`, GMRT's at the epicentre in km, when
    /// given; the other models are fixed.
    pub fn toml(self, latitude: f32, longitude: f32, depth: f32, elevation: Option<f32>) -> String {
        match self {
            Model::Crust1 => crust1(latitude, longitude, depth, elevation),
            Model::Ak135 => deepened(AK135, depth),
            Model::PremOcean => deepened(PREM_OCEAN, depth),
        }
    }
}

impl FromStr for Model {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, String> {
        Model::ALL
            .into_iter()
            .find(|m| m.name() == name)
            .ok_or_else(|| {
                let names: Vec<_> = Model::ALL.iter().map(|m| m.name()).collect();
                format!(
                    "no structure {name:?}; the built-in ones are {}",
                    names.join(", ")
                )
            })
    }
}

/// CRUST1.0 at the source, under GMRT's surface when given; ak135 under the
/// receivers and at the bounce point, as in ak135.toml.
fn crust1(latitude: f32, longitude: f32, depth: f32, elevation: Option<f32>) -> String {
    let cell_column = crust1::column(latitude, longitude);
    let cell = cell(cell_column.north, cell_column.west);
    let (c, surface, gmrt) = match elevation {
        Some(e) => (
            cell_column.resurfaced(e),
            format!(
                "\n# Its solid surface is GMRT's at the epicentre, {:.2} km {} sea level.",
                e.abs(),
                if e < 0.0 { "below" } else { "above" }
            ),
            format!("  {:?},\n", gmrt::CITATION),
        ),
        None => (cell_column, String::new(), String::new()),
    };
    let mut out = format!(
        "# CRUST1.0 (Laske et al. 2013) in the 1-degree cell {cell}, which holds\n\
         # the epicentre.{surface}\n\
         # Depths count from the top of the column, {:.2} km above sea level.\n\
         # ak135's crust under the receivers.\n\
         title = \"CRUST1.0 {cell}\"\n\
         citations = [\n  {LASKE:?},\n{gmrt}  {KENNETT:?},\n]\n\
         tq_p = 1.0\ntq_s = 4.0\n",
        c.top
    );
    out += &source(c.layers, depth);
    for key in ["receiver", "bounce"] {
        let line = AK135
            .lines()
            .find(|l| l.starts_with(&format!("{key} =")))
            .expect("ak135.toml has a receiver and a bounce structure");
        let _ = writeln!(out, "{line}");
    }
    out
}

/// The structure file `text` with its source column taken to `depth`.
fn deepened(text: &str, depth: f32) -> String {
    #[derive(Deserialize)]
    struct Source {
        source: Vec<[f32; 4]>,
    }
    let mut out = String::new();
    for line in text.lines() {
        if line.starts_with("source = ") {
            let rows: Source = toml::from_str(line).expect("a built-in source line parses");
            let column = rows
                .source
                .iter()
                .map(|&[vp, vs, density, thickness]| Layer {
                    vp,
                    vs,
                    density,
                    thickness,
                })
                .collect();
            out += &source(column, depth);
        } else {
            out += line;
            out.push('\n');
        }
    }
    out
}

/// The `source` line for `column` taken to `depth`, after a comment when
/// ak135's mantle carries it there.
fn source(mut column: Vec<Layer>, depth: f32) -> String {
    let mut out = String::new();
    if mantle::deepen(&mut column, depth) {
        let _ = writeln!(
            out,
            "# Under its half-space, ak135's mantle to the source at {depth} km."
        );
    }
    let _ = writeln!(out, "source = {}", layers(&column));
    out
}

/// A cell named by its edges, such as `15-16S 74-75W`.
fn cell(north: i32, west: i32) -> String {
    let span = |low: i32, high: i32, minus: char, plus: char| {
        if high <= 0 {
            format!("{}-{}{minus}", -high, -low)
        } else {
            format!("{low}-{high}{plus}")
        }
    };
    format!(
        "{} {}",
        span(north - 1, north, 'S', 'N'),
        span(west, west + 1, 'W', 'E')
    )
}

fn layers(layers: &[Layer]) -> String {
    let rows: Vec<String> = layers
        .iter()
        .map(|l| {
            format!(
                "[{:.2}, {:.2}, {:.2}, {:.2}]",
                l.vp, l.vs, l.density, l.thickness
            )
        })
        .collect();
    format!("[{}]", rows.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_are_named_by_their_edges() {
        assert_eq!(cell(-15, -75), "15-16S 74-75W");
        assert_eq!(cell(1, 0), "0-1N 0-1E");
        assert_eq!(cell(0, -1), "0-1S 0-1W");
    }
}
