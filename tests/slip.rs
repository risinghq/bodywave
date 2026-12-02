//! `slip` on the Peru example must write the golden `fort.24`, `fort.37` and
//! standard output byte for byte, and must match the reference `mom3` where
//! the golden does not reach.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use bodywave::formats::slip::{Axis, Parameters};
use bodywave::formats::structure::Layer;
use bodywave::formats::waveforms::Instrument;
use bodywave::formats::{slip, structure, tsunami, waveforms};

fn reference() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("reference")
}

fn read(path: &str) -> Vec<u8> {
    fs::read(reference().join(path)).unwrap()
}

fn text(path: &str) -> String {
    String::from_utf8(read(path)).unwrap()
}

#[test]
fn slip_matches_the_peru_golden_files() {
    let waveforms = waveforms::parse(&text("examples/input/fort.1.Peru")).unwrap();
    let structure = structure::parse(&text("examples/input/fort.2.Peru")).unwrap();
    let parameters = slip::parse(&text("examples/input/i_mom3")).unwrap();
    let ours = bodywave::slip::invert(&parameters, &structure, &waveforms).unwrap();
    let stdout = text("golden/peru/stdout");
    let section = stdout
        .split("== ")
        .find_map(|s| s.strip_prefix("mom3\n"))
        .unwrap();
    assert_eq!(slip::summary(&ours), section);
    assert_eq!(slip::report(&ours), text("golden/peru/fort.37"));
    assert!(
        slip::fort24(&ours) == read("golden/peru/fort.24"),
        "same report, different fort.24"
    );
}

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

/// The temporal weight smooths each cell's moment rate between its windows:
/// the summed squared second difference falls as the weight grows.
#[test]
fn temporal_smoothing_evens_the_moment_rate() {
    let (parameters, structure, waveforms) = peru();
    let roughness = |temporal: f32| -> f64 {
        let p = Parameters {
            smoothing: 0.1,
            temporal,
            ..parameters.clone()
        };
        let slip = bodywave::slip::invert(&p, &structure, &waveforms).unwrap();
        slip.subevents
            .chunks(p.windows)
            .map(|w| {
                let m = |k: isize| -> f64 {
                    usize::try_from(k)
                        .ok()
                        .and_then(|k| w.get(k))
                        .map_or(0.0, |e| e.moment as f64)
                };
                (0..w.len() as isize)
                    .map(|k| (2.0 * m(k) - m(k - 1) - m(k + 1)).powi(2))
                    .sum::<f64>()
            })
            .sum()
    };
    let (none, some, strong) = (roughness(0.0), roughness(1.0), roughness(30.0));
    assert!(none > some && some > strong, "{none} {some} {strong}");
}

/// A free top edge stops the smoothing pulling the up-dip row to zero: under
/// a strong weight that row carries more of the slip than with it fixed.
#[test]
fn free_edge_releases_the_slip_on_it() {
    let (parameters, structure, waveforms) = peru();
    let top_share = |free_edges: Vec<slip::Edge>| -> f32 {
        let p = Parameters {
            smoothing: 10.0,
            free_edges,
            ..parameters.clone()
        };
        let slip = bodywave::slip::invert(&p, &structure, &waveforms).unwrap();
        let top = slip.cells.iter().map(|c| c.y).fold(f32::INFINITY, f32::min);
        let total: f32 = slip.cells.iter().map(|c| c.moment).sum();
        let on_top: f32 = slip
            .cells
            .iter()
            .filter(|c| c.y == top)
            .map(|c| c.moment)
            .sum();
        on_top / total
    };
    let (fixed, free) = (top_share(Vec::new()), top_share(vec![slip::Edge::Top]));
    assert!(free > fixed, "{free} against {fixed}");
}

/// Tsunami rows on the Peru plane: on cell `c`, counted along strike
/// fastest, a pulse whose time grows with the distance from the corner, the
/// rake 90 pulse larger than the rake 0 one.
fn tsunami_rows(p: &Parameters) -> tsunami::Rows {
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

/// What the rows give for the slip of `cells`: `slip cos(rake)` times a
/// cell's rake 0 row plus `slip sin(rake)` times its rake 90 row.
fn tsunami_record(p: &Parameters, rows: &tsunami::Rows, cells: &[slip::Cell]) -> Vec<f32> {
    let mut record = vec![0f32; rows.observed.len()];
    for cell in cells {
        let i = (cell.x / p.strike_axis.spacing) as i32 + p.strike_axis.reference - 1;
        let j = (cell.y / p.dip_axis.spacing) as i32 + p.dip_axis.reference - 1;
        let c = j as usize * p.strike_axis.count + i as usize;
        let (sin, cos) = cell.rake.to_radians().sin_cos();
        for (t, y) in record.iter_mut().enumerate() {
            *y += cell.slip * (cos * rows.rake0[c][t] + sin * rows.rake90[c][t]);
        }
    }
    record
}

/// A tsunami record of 5 m of thrust on one deep cell joins the stations.
/// At weight 0 the slip is the stations' alone; at weight 10 it fits the
/// record better and the stations worse. Either way the reported synthetic
/// is the record the rows give for the reported cells.
#[test]
fn a_tsunami_record_pulls_the_slip_toward_it() {
    let (parameters, structure, waveforms) = peru();
    let mut rows = tsunami_rows(&parameters);
    let patch = 4 * parameters.strike_axis.count + 1;
    rows.observed = rows.rake90[patch].iter().map(|g| 5.0 * g).collect();
    let alone = bodywave::slip::invert(&parameters, &structure, &waveforms).unwrap();
    let joint = |weight: f32| {
        let p = Parameters {
            tsunami: Some(tsunami::Tsunami {
                rows: rows.clone(),
                weight,
            }),
            ..parameters.clone()
        };
        bodywave::slip::invert(&p, &structure, &waveforms).unwrap()
    };
    let (unweighted, weighted) = (joint(0.0), joint(10.0));

    assert_eq!(unweighted.subevents, alone.subevents);
    assert_eq!(unweighted.variance, alone.variance);
    let misfit = |s: &slip::Slip| -> f32 {
        let gauge = s.tsunami.as_ref().unwrap();
        let expected = tsunami_record(&parameters, &rows, &s.cells);
        for (y, e) in gauge.synthetic.iter().zip(&expected) {
            assert!((y - e).abs() < 1e-4, "{y} against {e}");
        }
        assert_eq!(gauge.observed, rows.observed);
        gauge
            .observed
            .iter()
            .zip(&gauge.synthetic)
            .map(|(o, y)| (o - y).powi(2))
            .sum()
    };
    let (before, after) = (misfit(&unweighted), misfit(&weighted));
    assert!(after < 0.5 * before, "{after} against {before}");
    assert!(weighted.variance > unweighted.variance);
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

/// The Peru stations resolve a checkerboard of 1 by 1 cells: synthetics of
/// slip on every other cell, with 5 percent noise, invert under the ABIC
/// weights to more slip on those cells than on the rest, and to about the
/// same total moment.
#[test]
fn search_recovers_a_checkerboard() {
    let (parameters, structure, waveforms) = peru();
    let moment = 100.0;
    let moments: Vec<f32> = bodywave::slip::grid(&parameters)
        .iter()
        .enumerate()
        .map(|(n, s)| {
            let first_window = n % parameters.windows == 0;
            if first_window && on_the_board(&parameters, s.x, s.y) {
                moment
            } else {
                0.0
            }
        })
        .collect();
    let mut data = bodywave::slip::forward(&parameters, &structure, &waveforms, &moments).unwrap();
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    for station in &mut data.stations {
        let rms = (station.samples.iter().map(|v| v * v).sum::<f32>()
            / station.samples.len() as f32)
            .sqrt();
        for v in &mut station.samples {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *v += 0.05 * rms * ((state >> 40) as f32 / (1u64 << 23) as f32 - 1.0);
        }
    }
    let searched = bodywave::slip::Searched {
        smoothing: true,
        temporal: true,
    };
    let slip = bodywave::slip::search(&parameters, &structure, &data, searched)
        .unwrap()
        .slip;
    let mean = |on: bool| -> f32 {
        let cells: Vec<f32> = slip
            .cells
            .iter()
            .filter(|c| on_the_board(&parameters, c.x, c.y) == on)
            .map(|c| c.moment)
            .collect();
        cells.iter().sum::<f32>() / cells.len() as f32
    };
    let (on, off) = (mean(true), mean(false));
    assert!(on > 3.0 * off, "{on} against {off}");
    let total: f32 = slip.cells.iter().map(|c| c.moment).sum();
    // A cell's moment adds its two slip directions, 90 degrees apart, as vectors.
    let expected = moments.iter().sum::<f32>() / 2f32.sqrt();
    assert!(
        (total / expected - 1.0).abs() < 0.1,
        "{total} against {expected}"
    );
}

fn on_the_board(p: &Parameters, x: f32, y: f32) -> bool {
    let i = (x / p.strike_axis.spacing).round() as i32;
    let j = (y / p.dip_axis.spacing).round() as i32;
    (i + j).rem_euclid(2) == 0
}

/// The Peru example with the weights the event file below gives:
/// BOSA, TUC and SSPA are records 17, 19 and 22.
fn peru() -> (Parameters, structure::Structure, waveforms::Waveforms) {
    let mut parameters = slip::parse(&text("examples/input/i_mom3")).unwrap();
    parameters.weights = (1..=22)
        .map(|n| if [17, 19, 22].contains(&n) { 0.2 } else { 1.0 })
        .collect();
    let structure = structure::parse(&text("examples/input/fort.2.Peru")).unwrap();
    let waveforms = waveforms::parse(&text("examples/input/fort.1.Peru")).unwrap();
    (parameters, structure, waveforms)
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

/// The golden fits GDSN P and SH records with one grid. This runs the
/// reference `mom3` with WWSSN, SV and horizontal P records, a station left
/// out by weight, one past its record, sample intervals that do not match,
/// and grids from one cell to a hypocentre on the edge. Needs gfortran.
#[test]
fn slip_matches_the_reference_program() {
    let dir = tempfile::tempdir().unwrap();
    let program = build_mom3(dir.path());
    let structure_text = text("examples/input/fort.2.Peru");
    let structure = structure::parse(&structure_text).unwrap();
    let peru = waveforms::parse(&text("examples/input/fort.1.Peru")).unwrap();
    let mut mixed = peru.clone();
    mixed.stations[0].instrument = Instrument::Wwssn {
        magnification: 1500.0,
        seismometer_period: 15.0,
        galvanometer_period: 100.0,
        seismometer_damping: 0.93,
        galvanometer_damping: 1.0,
        coupling: 0.003,
    };
    mixed.stations[1].phase = 2;
    mixed.stations[2].component = 2;
    mixed.stations[3].dt = 0.25;
    mixed.stations[4].onset = 5000;
    let example = slip::parse(&text("examples/input/i_mom3")).unwrap();
    let axis = |count, reference, spacing| Axis {
        count,
        reference,
        spacing,
    };
    let cases = [
        (
            &mixed,
            Parameters {
                start: -3.0,
                length: 80.0,
                h0: 25.0,
                rake: 90.0,
                strike_axis: axis(4, 2, 25.0),
                dip_axis: axis(3, 2, 20.0),
                windows: 2,
                smoothing: 0.1,
                weights: vec![1.0, 1.0, 0.5, 0.0, 1.0, 1.0, 1.0, 0.0, 1.0, 0.2, 0.2, 0.2],
                ..example.clone()
            },
        ),
        (
            &peru,
            Parameters {
                length: 60.0,
                dt: 1.0,
                strike_axis: axis(1, 1, 30.0),
                dip_axis: axis(1, 1, 30.0),
                windows: 3,
                smoothing: 2.0,
                nt: 128,
                ..example.clone()
            },
        ),
        (
            &peru,
            Parameters {
                length: 70.0,
                strike: 300.0,
                dip: 35.0,
                strike_axis: axis(6, 6, 15.0),
                dip_axis: axis(2, 1, 15.0),
                velocity: 3.0,
                windows: 1,
                smoothing: 1.0,
                weights: vec![1.0; 22],
                ..example.clone()
            },
        ),
    ];
    for (n, (records, parameters)) in cases.into_iter().enumerate() {
        fs::write(dir.path().join("fort.1"), waveforms::write(records)).unwrap();
        fs::write(dir.path().join("fort.2"), &structure_text).unwrap();
        fs::write(dir.path().join("i_mom3"), slip::write(&parameters)).unwrap();
        let output = Command::new(&program)
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert!(output.status.success(), "case {n}");
        let ours = bodywave::slip::invert(&parameters, &structure, records).unwrap();
        let theirs = |name: &str| fs::read(dir.path().join(name)).unwrap();
        assert_eq!(
            slip::summary(&ours),
            String::from_utf8(output.stdout).unwrap(),
            "case {n}"
        );
        assert_eq!(
            slip::report(&ours),
            String::from_utf8(theirs("fort.37")).unwrap(),
            "case {n}"
        );
        assert!(
            slip::fort24(&ours) == theirs("fort.24"),
            "case {n}: fort.24"
        );
    }
}

/// The reference `mom3`, built with the Makefile's flags, with `bodyw`'s
/// P delay computed in the source layer as `tests/green.rs` explains.
fn build_mom3(dir: &Path) -> PathBuf {
    let makefile = text("Makefile");
    let flags = makefile
        .lines()
        .find_map(|l| l.strip_prefix("FFLAGS"))
        .and_then(|l| l.split_once("?="))
        .unwrap()
        .1;
    let bodyw = text("subroutine/sub.bodyw.f");
    let from = "          TS=YS*DH\n";
    assert_eq!(bodyw.matches(from).count(), 1);
    let own_tp = "          YP=SQRT(1/VP(LL)**2-P**2)\n          TP=YP*DH\n";
    let bodyw_path = dir.join("bodyw.f");
    fs::write(&bodyw_path, bodyw.replace(from, &format!("{from}{own_tp}"))).unwrap();
    let subroutines = [
        "refl", "cnvr", "reflsh", "cnvrsh", "radp", "qfm", "instg", "instw", "prod", "clear",
        "cfft", "conv", "source", "solvers",
    ];
    let program = dir.join("mom3");
    let status = Command::new("gfortran")
        .args(flags.split_whitespace())
        .arg(reference().join("main/mom3.f"))
        .arg(&bodyw_path)
        .args(subroutines.map(|s| reference().join(format!("subroutine/sub.{s}.f"))))
        .arg("-o")
        .arg(&program)
        .status()
        .unwrap();
    assert!(status.success());
    program
}
