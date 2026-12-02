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
spans = [20, 20]
basis = "double-couple"
shift = -10
grid = { points = [[0, 0]] }
"#;

/// Runs `bodywave run` on the fixture records, with no argument from a
/// directory below the event file's; returns the event file's directory,
/// standard output and standard error.
fn run() -> (tempfile::TempDir, String, String) {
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
    let below = dir.path().join("notes");
    fs::create_dir(&below).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_bodywave"))
        .arg("run")
        .current_dir(&below)
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{stdout}{stderr}");
    (dir, stdout, stderr)
}

#[test]
fn run_reuses_fetched_records_and_ends_with_the_citations() {
    let (dir, stdout, stderr) = run();
    assert!(
        stderr.starts_with("Using the records already fetched"),
        "{stderr}"
    );
    for step in ["prep", "green", "invert", "plot"] {
        assert!(stderr.contains(&format!("✓ {step}")), "{stderr}");
    }
    assert!(stderr.contains("Finished in"), "{stderr}");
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
    let (dir, ..) = run();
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

/// Two double couples sum to a tensor that is not one. With `moment`
/// (e1 - e3) / 2 and `intermediate` e2 on a traceless tensor, the
/// eigenvalues are fixed, and their product is the tensor's determinant.
#[test]
fn solution_json_intermediate_is_the_middle_eigenvalue() {
    let (dir, ..) = run();
    let text = fs::read_to_string(dir.path().join("solution.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    let get = |v: &serde_json::Value, k: &str| v[k].as_f64().unwrap();
    let m = &json["mechanism"];
    let (m0, e2) = (get(m, "moment"), get(m, "intermediate"));
    assert!(e2.abs() > 1e-3 * m0, "{e2} is too small to tell");
    let t = |k| get(&json["tensor"], k);
    let tensor = [
        [t("mrr"), t("mrt"), t("mrp")],
        [t("mrt"), t("mtt"), t("mtp")],
        [t("mrp"), t("mtp"), t("mpp")],
    ];
    let [a, b, c] = tensor;
    let det = a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
        + a[2] * (b[0] * c[1] - b[1] * c[0]);
    let product = (m0 - e2 / 2.0) * e2 * (-m0 - e2 / 2.0);
    assert!(
        (det - product).abs() < 0.05 * product.abs(),
        "{det} against {product}"
    );
}

/// `solution.xml` is QuakeML with the summed tensor of `solution.json`, the
/// depth in metres and the inversion type of the basis.
#[test]
fn solution_xml_holds_the_json_solution() {
    let (dir, ..) = run();
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.path().join("solution.json")).unwrap())
            .unwrap();
    let xml = fs::read_to_string(dir.path().join("solution.xml")).unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let value = |parent: &str, name: &str| -> f64 {
        let node = doc
            .descendants()
            .find(|n| n.has_tag_name(parent))
            .unwrap_or_else(|| panic!("no {parent}"));
        let child = node.children().find(|n| n.has_tag_name(name)).unwrap();
        let text = child
            .children()
            .find(|n| n.has_tag_name("value"))
            .unwrap()
            .text()
            .unwrap();
        text.parse().unwrap()
    };
    for (k, key) in ["Mrr", "Mtt", "Mpp", "Mrt", "Mrp", "Mtp"]
        .iter()
        .zip(["mrr", "mtt", "mpp", "mrt", "mrp", "mtp"])
    {
        let want = json["tensor"][key].as_f64().unwrap();
        assert!(
            (value("tensor", k) - want).abs() <= 1e-6 * want.abs(),
            "{k}"
        );
    }
    let moment = json["mechanism"]["moment"].as_f64().unwrap();
    assert!((value("momentTensor", "scalarMoment") - moment).abs() <= 1e-6 * moment);
    let depth = json["event"]["depth"].as_f64().unwrap();
    assert!((value("origin", "depth") - depth * 1000.0).abs() < 1e-3);
    let kind = doc
        .descendants()
        .find(|n| n.has_tag_name("inversionType"))
        .and_then(|n| n.text());
    assert_eq!(kind, Some("double couple"));
}
