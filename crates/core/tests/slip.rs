//! `slip` on the Peru example must write the golden `fort.24`, `fort.37` and
//! standard output byte for byte, and must match the reference `mom3` where
//! the golden does not reach.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use bodywave_core::formats::slip::{Axis, Parameters};
use bodywave_core::formats::waveforms::Instrument;
use bodywave_core::formats::{slip, structure, tsunami, waveforms};

mod peru;

use peru::{peru, read, reference, text, tsunami_rows};

#[test]
fn slip_matches_the_peru_golden_files() {
    let waveforms = waveforms::parse(&text("examples/input/fort.1.Peru")).unwrap();
    let structure = structure::parse(&text("examples/input/fort.2.Peru")).unwrap();
    let parameters = slip::parse(&text("examples/input/i_mom3")).unwrap();
    let ours = bodywave_core::slip::invert(&parameters, &structure, &waveforms).unwrap();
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
        let slip = bodywave_core::slip::invert(&p, &structure, &waveforms).unwrap();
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
        let slip = bodywave_core::slip::invert(&p, &structure, &waveforms).unwrap();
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
    let alone = bodywave_core::slip::invert(&parameters, &structure, &waveforms).unwrap();
    let joint = |weight: f32| {
        let p = Parameters {
            tsunami: Some(tsunami::Tsunami {
                rows: rows.clone(),
                weight,
            }),
            ..parameters.clone()
        };
        bodywave_core::slip::invert(&p, &structure, &waveforms).unwrap()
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

/// The Peru stations resolve a checkerboard of 1 by 1 cells: synthetics of
/// slip on every other cell, with 5 percent noise, invert under the ABIC
/// weights to more slip on those cells than on the rest, and to about the
/// same total moment.
#[test]
fn search_recovers_a_checkerboard() {
    let (parameters, structure, waveforms) = peru();
    let moment = 100.0;
    let moments: Vec<f32> = bodywave_core::slip::grid(&parameters)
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
    let mut data =
        bodywave_core::slip::forward(&parameters, &structure, &waveforms, &moments).unwrap();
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
    let searched = bodywave_core::slip::Searched {
        smoothing: true,
        temporal: true,
    };
    let slip = bodywave_core::slip::search(&parameters, &structure, &data, searched)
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
        let ours = bodywave_core::slip::invert(&parameters, &structure, records).unwrap();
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
