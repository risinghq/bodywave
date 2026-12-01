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

#[test]
fn run_reuses_fetched_records_and_ends_with_the_citations() {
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
