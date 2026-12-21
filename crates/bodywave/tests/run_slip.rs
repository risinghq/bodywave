//! `bodywave run` on the Peru example's event files: the slip it writes and
//! prints, its figures, the weight searches and a tsunami record.

use std::fs;
use std::path::Path;
use std::process::Command;

use bodywave::formats::slip::{self, Parameters};
use bodywave::formats::structure::{self, Layer};
use bodywave::formats::tsunami;
use serde_json::Value;

mod peru;

use peru::{peru, text, tsunami_rows};

/// `bodywave run` fills what the `[slip]` table leaves out from the event:
/// the title, `dt` from `p`, `h0` from the depth and `nt` from `green`, and
/// expands station weights to one per `fort.1` record.
#[test]
fn run_inverts_the_slip_event_files() {
    let dir = tempfile::tempdir().unwrap();
    let stdout = run_peru(dir.path(), "smoothing = 0.5\ntemporal = 0\n");
    let (parameters, structure, waveforms) = peru();
    let ours = bodywave::slip::invert(&parameters, &structure, &waveforms).unwrap();
    assert!(stdout.starts_with(&slip::summary(&ours)), "{stdout}");
    let written = |name: &str| fs::read(dir.path().join(name)).unwrap();
    assert_eq!(
        String::from_utf8(written("fort.37")).unwrap(),
        slip::report(&ours)
    );
    assert!(written("fort.24") == slip::fort24(&ours), "fort.24");
}

/// slip.svg holds one cell per subfault, its tooltip the slip in metres: the
/// moment over the rigidity of the source layer at the hypocentre and the
/// cell area. A cell with more slip is filled darker. slip-waveforms.svg
/// names every station.
#[test]
fn slip_command_draws_the_slip_on_the_fault() {
    let dir = tempfile::tempdir().unwrap();
    run_peru(dir.path(), "smoothing = 0.5\ntemporal = 0\n");
    let (parameters, structure, waveforms) = peru();
    let ours = bodywave::slip::invert(&parameters, &structure, &waveforms).unwrap();
    // The last layer, of thickness 0, is the half-space.
    let mut top = 0.0;
    let (half_space, layers) = structure.source.split_last().unwrap();
    let layer = layers
        .iter()
        .find(|l| {
            top += l.thickness;
            top > parameters.h0
        })
        .unwrap_or(half_space);
    let rigidity = layer.density as f64 * 1e3 * (layer.vs as f64 * 1e3).powi(2);
    let area = (parameters.strike_axis.spacing * parameters.dip_axis.spacing) as f64 * 1e6;

    let map = fs::read_to_string(dir.path().join("slip.svg")).unwrap();
    let doc = roxmltree::Document::parse(&map).unwrap();
    let cells: Vec<(f64, f64)> = doc
        .descendants()
        .filter(|n| n.has_tag_name("rect"))
        .filter_map(|n| {
            let tip = n.first_element_child()?.text()?;
            let (_, rest) = tip.split_once("km down dip: ")?;
            let metres: f64 = rest.split(' ').next()?.parse().ok()?;
            Some((metres, darkness(n.attribute("fill")?)))
        })
        .collect();
    assert_eq!(cells.len(), ours.cells.len());
    for (cell, (metres, _)) in ours.cells.iter().zip(&cells) {
        let expected = cell.moment as f64 * 1e18 / (rigidity * area);
        assert!(
            (metres - expected).abs() <= 0.005,
            "{metres} m, expected {expected}"
        );
    }
    let mut by_slip = cells.clone();
    by_slip.sort_by(|a, b| a.0.total_cmp(&b.0));
    for pair in by_slip.windows(2) {
        assert!(pair[0].1 <= pair[1].1, "{pair:?}");
    }
    assert!(by_slip.last().unwrap().0 > 0.0);

    let fits = fs::read_to_string(dir.path().join("slip-waveforms.svg")).unwrap();
    let doc = roxmltree::Document::parse(&fits).unwrap();
    let names: Vec<&str> = doc.descendants().filter_map(|n| n.text()).collect();
    for station in &waveforms.stations {
        let code = station.name.split_whitespace().next().unwrap();
        assert!(names.contains(&code), "{code}");
    }
}

/// slip.json places every cell on the fault and on the map from the
/// hypocentre, and its moment rate adds up to the stated moment.
/// slip-waveforms.json holds the records as inverted, one entry per station.
#[test]
fn slip_command_writes_the_slip_and_its_waveforms_as_json() {
    let dir = tempfile::tempdir().unwrap();
    run_peru(dir.path(), "smoothing = 0.5\ntemporal = 0\n");
    let (parameters, _, waveforms) = peru();
    let read = |name: &str| -> Value {
        serde_json::from_slice(&fs::read(dir.path().join(name)).unwrap()).unwrap()
    };
    let slip = read("slip.json");
    let number = |v: &Value| v.as_f64().unwrap();
    let cells = slip["cells"].as_array().unwrap();
    let (along, down) = (&parameters.strike_axis, &parameters.dip_axis);
    assert_eq!(cells.len(), along.count * down.count);

    let hypocentre = cells
        .iter()
        .find(|c| number(&c["x"]) == 0.0 && number(&c["y"]) == 0.0)
        .unwrap();
    for (key, expected) in [
        ("latitude", -16.26),
        ("longitude", -73.64),
        ("depth", parameters.h0 as f64),
    ] {
        assert!((number(&hypocentre[key]) - expected).abs() < 1e-4, "{key}");
    }
    let (strike, dip) = (
        (parameters.strike as f64).to_radians(),
        (parameters.dip as f64).to_radians(),
    );
    for cell in cells {
        let (x, y) = (number(&cell["x"]), number(&cell["y"]));
        let depth = parameters.h0 as f64 + y * dip.sin();
        assert!((number(&cell["depth"]) - depth).abs() < 1e-3, "{cell}");
        // Within the flat-Earth error over a fault of a few hundred km.
        let north = x * strike.cos() - y * dip.cos() * strike.sin();
        let latitude = -16.26 + north / 111.2;
        assert!(
            (number(&cell["latitude"]) - latitude).abs() < 0.05,
            "{cell}"
        );
    }

    let moment = number(&slip["moment"]);
    let rate = &slip["moment_rate"];
    let values = rate["values"].as_array().unwrap();
    let area = values.iter().map(number).sum::<f64>() * number(&rate["interval"]);
    assert!((area / moment - 1.0).abs() < 0.02, "{area} of {moment}");

    let fits = read("slip-waveforms.json");
    let stations = fits["stations"].as_array().unwrap();
    assert_eq!(stations.len(), waveforms.stations.len());
    for (written, station) in stations.iter().zip(&waveforms.stations) {
        let code = station.name.split_whitespace().next().unwrap();
        assert_eq!(written["name"], code);
        let samples = |key: &str| written[key].as_array().unwrap().len();
        assert_eq!(samples("observed"), samples("synthetic"));
        assert!(samples("observed") > 0);
    }
}

/// One minus the luminance of a `#rrggbb` fill.
fn darkness(fill: &str) -> f64 {
    let channel = |k: usize| u8::from_str_radix(&fill[1 + 2 * k..3 + 2 * k], 16).unwrap() as f64;
    1.0 - (0.2126 * channel(0) + 0.7152 * channel(1) + 0.0722 * channel(2)) / 255.0
}

/// Without `smoothing`, `bodywave run` tries the weights 10^(k/4) from 0.001
/// to 100, prints the ABIC of each above the least, and writes the inversion
/// with the least. On the Peru records the least lies inside the range, and
/// the written inversion is the one a fixed weight of that value gives.
#[test]
fn run_searches_the_smoothing_by_abic() {
    let dir = tempfile::tempdir().unwrap();
    let stdout = run_peru(dir.path(), "temporal = 0\n");
    let rows: Vec<&str> = stdout.lines().skip(1).take(21).collect();
    let abic = |row: &str| -> f64 { row.split_whitespace().nth(1).unwrap().parse().unwrap() };
    let at = rows.iter().position(|row| row.ends_with('<')).unwrap();
    assert!(0 < at && at < 20, "{stdout}");
    assert_eq!(abic(rows[at]), 0.0, "{stdout}");
    assert!(rows.iter().all(|row| abic(row) >= 0.0), "{stdout}");
    let (parameters, structure, waveforms) = peru();
    let fixed = Parameters {
        smoothing: 10f32.powf((at as i32 - 12) as f32 / 4.0),
        ..parameters
    };
    let ours = bodywave::slip::invert(&fixed, &structure, &waveforms).unwrap();
    assert!(stdout.contains(&slip::summary(&ours)), "{stdout}");
    let report = String::from_utf8(fs::read(dir.path().join("fort.37")).unwrap()).unwrap();
    assert_eq!(report, slip::report(&ours));
}

/// Without either weight, `bodywave run` prints the ABIC through the chosen
/// pair along each weight, and writes the inversion a fixed pair of those
/// values gives. The chosen row is the least of each table.
#[test]
fn run_searches_both_weights_by_abic() {
    let dir = tempfile::tempdir().unwrap();
    let stdout = run_peru(dir.path(), "");
    let tables: Vec<&str> = stdout.split_inclusive('\n').collect();
    let header = |name: &str| -> (usize, f32) {
        let n = tables
            .iter()
            .position(|l| l.trim_start().starts_with(name))
            .unwrap_or_else(|| panic!("no {name} table: {stdout}"));
        (
            n,
            tables[n]
                .split_whitespace()
                .last()
                .unwrap()
                .parse()
                .unwrap(),
        )
    };
    let (at_smoothing, temporal) = header("smoothing");
    let (at_temporal, smoothing) = header("temporal");
    for start in [at_smoothing, at_temporal] {
        let rows: Vec<&str> = tables[start + 1..]
            .iter()
            .copied()
            .take_while(|l| l.split_whitespace().next().unwrap().parse::<f32>().is_ok())
            .collect();
        let abic: Vec<f64> = rows
            .iter()
            .map(|l| l.split_whitespace().nth(1).unwrap().parse().unwrap())
            .collect();
        let chosen = rows.iter().find(|l| l.ends_with("<\n")).unwrap();
        assert_eq!(chosen.split_whitespace().nth(1), Some("0.0"), "{stdout}");
        assert!(abic.len() > 2 && abic.iter().all(|&a| a >= 0.0), "{stdout}");
    }
    let (parameters, structure, waveforms) = peru();
    let fixed = Parameters {
        smoothing,
        temporal,
        ..parameters
    };
    let ours = bodywave::slip::invert(&fixed, &structure, &waveforms).unwrap();
    let report = String::from_utf8(fs::read(dir.path().join("fort.37")).unwrap()).unwrap();
    assert_eq!(report, slip::report(&ours));
}

/// `bodywave run` reads the `[tsunami]` table's rows beside the event file,
/// fits them with its weight and prints their fit in the summary.
#[test]
fn run_fits_the_tsunami_rows_of_the_event() {
    let dir = tempfile::tempdir().unwrap();
    let (parameters, structure, waveforms) = peru();
    let mut rows = tsunami_rows(&parameters);
    rows.observed = rows.rake90[20].iter().map(|g| 2.0 * g).collect();
    let json = serde_json::json!({
        "record": rows.record,
        "gauge": {"name": "test", "lon": -80.0, "lat": -20.0, "depth": 4000.0},
        "start": rows.start,
        "interval": rows.interval,
        "strike_count": rows.strike_count,
        "dip_count": rows.dip_count,
        "observed": rows.observed,
        "rake0": rows.rake0,
        "rake90": rows.rake90,
    });
    fs::write(dir.path().join("rows.json"), json.to_string()).unwrap();
    let stdout = run_peru(
        dir.path(),
        "smoothing = 0.5\ntemporal = 0\n\n[tsunami]\nfile = \"rows.json\"\nweight = 3\n",
    );
    let p = Parameters {
        smoothing: 0.5,
        tsunami: Some(tsunami::Tsunami { rows, weight: 3.0 }),
        ..parameters
    };
    let ours = bodywave::slip::invert(&p, &structure, &waveforms).unwrap();
    let summary = slip::summary(&ours);
    assert!(
        summary.contains("  Tsunami dart:test: correlation "),
        "{summary}"
    );
    assert!(stdout.starts_with(&summary), "{stdout}");
    let report = fs::read_to_string(dir.path().join("fort.37")).unwrap();
    assert_eq!(report, slip::report(&ours));
}

/// Writes the Peru example as event files under `dir` with `smoothing` in the
/// `[slip]` table, runs `bodywave run` on fort.1 as it is and returns its
/// standard output.
fn run_peru(dir: &Path, smoothing: &str) -> String {
    let records = text("examples/input/fort.1.Peru");
    fs::write(dir.join("fort.1"), &records).unwrap();
    let structure = structure::parse(&text("examples/input/fort.2.Peru")).unwrap();
    let layers = |layers: &[Layer]| -> String {
        let rows: Vec<String> = layers
            .iter()
            .map(|l| format!("[{}, {}, {}, {}]", l.vp, l.vs, l.density, l.thickness))
            .collect();
        format!("[{}]", rows.join(", "))
    };
    let model = format!(
        "title = {:?}\ntq_p = {}\ntq_s = {}\nsource = {}\nreceiver = {}\nbounce = {}\n",
        structure.title,
        structure.tq_p,
        structure.tq_s,
        layers(&structure.source),
        layers(&structure.receiver),
        layers(&structure.bounce)
    );
    fs::write(dir.join("structure.toml"), model).unwrap();
    let event = r#"title = "Peru 01/06/23"
origin = "2001-06-23T20:33:14Z"
latitude = -16.26
longitude = -73.64
depth = 30
structure = "structure.toml"

[p]
lead = 10
duration = 150
dt = 0.5

[slip]
start = -5
length = 150
strike = 309
dip = 21
rake = 59
strike_axis = { count = 8, reference = 8, spacing = 30 }
dip_axis = { count = 5, reference = 3, spacing = 30 }
velocity = 2.5
delay = 5
rise = 4
lag = 4
windows = 4
weights = { BOSA = 0.2, TUC = 0.2, SSPA = 0.2 }
"#;
    fs::write(dir.join("event.toml"), format!("{event}{smoothing}")).unwrap();
    // A directory names the event.toml in it.
    let output = Command::new(env!("CARGO_BIN_EXE_bodywave"))
        .arg("run")
        .arg(dir)
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        output.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    stdout
}
