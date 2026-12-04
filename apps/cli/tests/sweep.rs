//! `bodywave sweep` on the two-station Yauca fixture: its CSV holds one row
//! per structure, in argument order, and the row for the built-in crust1
//! agrees with `bodywave run` on the event file's own structure, the same
//! CRUST1.0 cell. With no structure named, it sweeps every built-in one.

use std::fs;
use std::path::Path;
use std::process::Command;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const REPO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn run(args: &[&str], event: &Path) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_bodywave"))
        .args(args)
        .arg(event)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn sweep_csv_matches_the_chain() {
    let dir = tempfile::tempdir().unwrap();
    let fixture = Path::new(ROOT).join("tests/fixtures/yauca-2013");
    for file in ["stations.xml", "waveforms.mseed"] {
        fs::copy(fixture.join(file), dir.path().join(file)).unwrap();
    }
    let crust1 = Path::new(REPO).join("structures/crust1-atiquipa.toml");
    let ak135 = Path::new(REPO).join("crates/core/data/structures/ak135.toml");
    let full = fs::read_to_string(Path::new(REPO).join("events/yauca-2013/event.toml")).unwrap();
    let tables = &full[full.find("[catalogue]").unwrap()..full.find("[slip]").unwrap()];
    let event = dir.path().join("event.toml");
    fs::write(
        &event,
        format!(
            "structure = {:?}\n{}\n{tables}",
            crust1.display().to_string(),
            fs::read_to_string(fixture.join("event.toml")).unwrap()
        ),
    )
    .unwrap();

    // The built-in crust1 at this epicentre is crust1-atiquipa.toml.
    let sweep = Command::new(env!("CARGO_BIN_EXE_bodywave"))
        .arg("sweep")
        .arg(&event)
        .arg("-s")
        .arg("crust1")
        .arg(&ak135)
        .output()
        .unwrap();
    assert!(sweep.status.success(), "{sweep:?}");
    let printed = run(&["run"], &event);

    let csv = fs::read_to_string(dir.path().join("sweep.csv")).unwrap();
    let rows: Vec<Vec<&str>> = csv.lines().map(|l| l.split(',').collect()).collect();
    assert_eq!(
        rows[0],
        [
            "structure",
            "mw",
            "moment",
            "ratio",
            "variance",
            "strike",
            "dip",
            "rake",
            "kagan"
        ]
    );
    assert_eq!(rows.len(), 3, "{csv}");
    assert_eq!(rows[1][0], "crust1");
    assert_eq!(rows[2][0], "ak135");

    let r = &rows[1];
    for expected in [
        format!("Mw {}, ", r[1]),
        format!("variance {}, ", r[4]),
        format!("strike {}, dip {}, rake {}\n", r[5], r[6], r[7]),
    ] {
        assert!(printed.contains(&expected), "{expected} in {printed}{csv}");
    }
    let moment: f32 = rows[1][2].parse().unwrap();
    let ratio: f32 = rows[1][3].parse().unwrap();
    assert!((moment / 5.0e19 - ratio).abs() < 0.006, "{csv}");
    let kagan: f32 = rows[1][8].parse().unwrap();
    assert!((0.0..=120.0).contains(&kagan), "{csv}");

    // With no structure named, every built-in one.
    run(&["sweep"], &event);
    let csv = fs::read_to_string(dir.path().join("sweep.csv")).unwrap();
    let names: Vec<&str> = csv
        .lines()
        .skip(1)
        .map(|l| &l[..l.find(',').unwrap()])
        .collect();
    assert_eq!(names, ["crust1", "ak135", "prem-ocean"], "{csv}");
    assert!(
        csv.lines().nth(1).unwrap().starts_with(&rows[1].join(",")),
        "{csv}"
    );
}

#[test]
fn an_event_after_s_gets_a_hint() {
    let dir = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_bodywave"))
        .args(["sweep", "-s", "ak135", "my.toml"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("name the event before -s"), "{stderr}");
}
