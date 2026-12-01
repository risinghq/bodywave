//! `bodywave run` on records already fetched for the 2013-09-25 Yauca event:
//! it must reuse them, run the chain to the figures, and print the solution
//! and the citations.

use std::fs;
use std::path::Path;
use std::process::Command;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/yauca-2013");
const AK135: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/structures/ak135.toml");

const CHAIN: &str = r#"structure = "ak135.toml"

[catalogue]
source = "USGS Mww"
moment = 5.0e19
depth = 45
strike = 125
dip = 67
rake = 87

[inversion]
length = 60
max_velocity = 4.0
time_function = { shape = "trapezoid", t1 = 2, t2 = 4 }
spans = [20]
basis = "double-couple"
shift = -10
grid = { points = [[0, 0]] }
"#;

/// Runs `bodywave run` on the fixture records; returns the directory and
/// standard output.
fn run() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    for file in ["stations.xml", "waveforms.mseed"] {
        fs::copy(Path::new(FIXTURE).join(file), dir.path().join(file)).unwrap();
    }
    fs::copy(AK135, dir.path().join("ak135.toml")).unwrap();
    let event = fs::read_to_string(Path::new(FIXTURE).join("event.toml")).unwrap();
    // The structure is a top-level key, so it goes before the first table.
    let (head, tables) = event.split_once("\n[p]").unwrap();
    let event = format!("{head}\n{CHAIN}\n[p]{tables}");
    fs::write(dir.path().join("event.toml"), event).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_bodywave"))
        .arg("run")
        .arg(dir.path().join("event.toml"))
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        output.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    (dir, stdout)
}

#[test]
fn run_reuses_fetched_records_and_ends_with_the_citations() {
    let (dir, stdout) = run();
    assert!(
        stdout.starts_with("Using the records already fetched"),
        "{stdout}"
    );
    for file in ["fort.16", "solution.svg", "waveforms.svg"] {
        assert!(dir.path().join(file).exists(), "{file}");
    }
    assert!(stdout.contains("Moment ratio"), "{stdout}");
    let cite = stdout.split_once("Cite:\n").unwrap().1;
    assert!(
        cite.starts_with("- Kikuchi, M. and Kanamori, H. (1991)"),
        "{cite}"
    );
    assert!(cite.contains("- Kennett, B. L. N."), "{cite}");
}

/// A double-couple subevent's tensor is the one its strike, dip and rake
/// give (Aki and Richards 2002, box 4.4), turned into r up, t south, p east.
#[test]
fn solution_json_tensors_are_in_the_gcmt_frame() {
    let (dir, _) = run();
    let text = fs::read_to_string(dir.path().join("solution.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["basis"], "double-couple");

    let subevent = &json["subevents"][0];
    let get = |v: &serde_json::Value, k: &str| v[k].as_f64().unwrap();
    let m = &subevent["mechanism"];
    let m0 = get(m, "moment");
    let [s, d, r] = ["strike", "dip", "rake"].map(|k| get(m, k).to_radians());
    let mxx =
        -m0 * (d.sin() * r.cos() * (2.0 * s).sin() + (2.0 * d).sin() * r.sin() * s.sin().powi(2));
    let mxy = m0
        * (d.sin() * r.cos() * (2.0 * s).cos() + 0.5 * (2.0 * d).sin() * r.sin() * (2.0 * s).sin());
    let mxz = -m0 * (d.cos() * r.cos() * s.cos() + (2.0 * d).cos() * r.sin() * s.sin());
    let myy =
        m0 * (d.sin() * r.cos() * (2.0 * s).sin() - (2.0 * d).sin() * r.sin() * s.cos().powi(2));
    let myz = -m0 * (d.cos() * r.cos() * s.sin() - (2.0 * d).cos() * r.sin() * s.cos());
    let expected = [
        ("mrr", -(mxx + myy)),
        ("mtt", mxx),
        ("mpp", myy),
        ("mrt", mxz),
        ("mrp", -myz),
        ("mtp", -mxy),
    ];
    for (k, want) in expected {
        let got = get(&subevent["tensor"], k);
        assert!((got - want).abs() < 1e-4 * m0, "{k}: {got} against {want}");
    }
}
