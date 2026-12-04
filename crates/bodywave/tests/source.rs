//! `bodywave run` refuses a line of source points that reaches above the
//! surface, into water or into sediment, and names the point and the layer.

use std::fs;
use std::path::Path;
use std::process::Command;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const REPO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

const INVERSION: &str = r#"[inversion]
length = 60
max_velocity = 4.0
time_function = { shape = "trapezoid", t1 = 2, t2 = 4 }
spans = [20, 20]
basis = "double-couple"
grid = { points = [[0, 0]] }
"#;

#[test]
fn run_refuses_a_source_point_in_water_sediment_or_air() {
    let dir = tempfile::tempdir().unwrap();
    let fixture = Path::new(ROOT).join("tests/fixtures/yauca-2013");
    for file in ["stations.xml", "waveforms.mseed"] {
        fs::copy(fixture.join(file), dir.path().join(file)).unwrap();
    }
    let event = dir.path().join("event.toml");
    let base = fs::read_to_string(fixture.join("event.toml")).unwrap();
    let write = |structure: &str, green: &str| {
        let path = Path::new(REPO).join(structure);
        let text = format!(
            "structure = {:?}\n{base}\n[green]\n{green}\n\n{INVERSION}",
            path.display().to_string()
        );
        fs::write(&event, text).unwrap();
    };

    let cases = [
        // prem-ocean has 3 km of water.
        (
            "crates/bodywave/data/structures/prem-ocean.toml",
            "h0 = 2",
            "point 1 is at 2.00 km",
            "vs 0.00",
        ),
        // crust1-atiquipa has 0.25 km of sediment; the third point of a
        // vertical line climbing 0.5 km a step from 1 km sits at 0 km.
        (
            "structures/crust1-atiquipa.toml",
            "h0 = 1\nspacing = 0.5\npoints = 3\nreference = 1\ndip = -90",
            "point 3 is at 0.00 km",
            "vs 1.07",
        ),
        (
            "crates/bodywave/data/structures/ak135.toml",
            "h0 = 4\npoints = 2\nreference = 2",
            "point 1 is at -1.00 km",
            "above the surface",
        ),
    ];
    for (structure, green, point, why) in cases {
        write(structure, green);
        let output = Command::new(env!("CARGO_BIN_EXE_bodywave"))
            .arg("run")
            .arg(&event)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{structure}: {output:?}");
        assert!(!dir.path().join("fort.1").exists(), "{structure}");
        assert!(
            stderr.contains(point) && stderr.contains(why),
            "{structure}: {stderr}"
        );
    }
}
