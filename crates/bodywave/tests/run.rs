//! `bodywave run` on records already fetched for the 2013-09-25 Yauca event:
//! it must reuse them, run the chain to the figures, and write a solution
//! whose tensors obey the frame and eigenvalue contracts.

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/yauca-2013");
const AK135: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/data/structures/ak135.toml");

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
time_function = { shape = "trapezoid", t1 = 1, t2 = 2 }
rises = [8, 2, 6]
spans = [20, 20]
basis = "double-couple"
shift = -10
grid = { points = [[0, 0]] }
"#;

/// One run of the chain, with no argument, from a directory below the event
/// file's. The fetched records must come out untouched.
#[test]
fn run_turns_fetched_records_into_the_solution() {
    let dir = tempfile::tempdir().unwrap();
    let fetched = ["stations.xml", "waveforms.mseed"];
    for file in fetched {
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
    let modified = |file: &str| {
        fs::metadata(dir.path().join(file))
            .unwrap()
            .modified()
            .unwrap()
    };
    let before = fetched.map(modified);

    let output = Command::new(env!("CARGO_BIN_EXE_bodywave"))
        .arg("run")
        .current_dir(&below)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fetched.map(modified),
        before,
        "the records were fetched again"
    );
    for file in ["fort.16", "solution.svg", "waveforms.svg"] {
        assert!(dir.path().join(file).exists(), "{file}");
    }

    let json: Value =
        serde_json::from_str(&fs::read_to_string(dir.path().join("solution.json")).unwrap())
            .unwrap();
    // The event's subevents are short, so the 2 s rise leaves the least misfit.
    let kept = &json["time_function"];
    assert_eq!((get(kept, "t1"), get(kept, "t2")), (2.0, 4.0));
    subevent_tensors_are_in_the_gcmt_frame(&json);
    intermediate_is_the_middle_eigenvalue(&json);
    let xml = fs::read_to_string(dir.path().join("solution.xml")).unwrap();
    quakeml_holds_the_json_solution(&json, &xml);

    let stdout = String::from_utf8(output.stdout).unwrap();
    let cite = format!("\nCite:\n- {}\n", citation_cff_in_apa());
    assert!(stdout.contains(&cite), "{cite} in {stdout}");
}

/// The APA reference CITATION.cff gives, which GitHub and Zenodo show.
fn citation_cff_in_apa() -> String {
    let cff =
        fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../CITATION.cff")).unwrap();
    let field = |key: &str| {
        cff.lines()
            .find_map(|l| l.trim_start_matches("  - ").trim().strip_prefix(key))
            .unwrap_or_else(|| panic!("CITATION.cff has no {key}"))
            .trim()
            .trim_matches('"')
            .to_string()
    };
    format!(
        "{}, {}. ({}). {} (Version {}) [Computer software]. https://doi.org/{}",
        field("family-names:"),
        &field("given-names:")[..1],
        &field("date-released:")[..4],
        field("title:"),
        field("version:"),
        field("doi:"),
    )
}

fn get(v: &Value, k: &str) -> f64 {
    v[k].as_f64()
        .unwrap_or_else(|| panic!("no number {k} in {v}"))
}

/// A double-couple subevent's tensor is the one its strike, dip and rake
/// give (Aki and Richards 2002, box 4.4), turned into r up, t south, p east.
fn subevent_tensors_are_in_the_gcmt_frame(json: &Value) {
    assert_eq!(json["basis"], "double-couple");
    let subevent = &json["subevents"][0];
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
fn intermediate_is_the_middle_eigenvalue(json: &Value) {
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
fn quakeml_holds_the_json_solution(json: &Value, xml: &str) {
    let doc = roxmltree::Document::parse(xml).unwrap();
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
        let want = get(&json["tensor"], key);
        assert!(
            (value("tensor", k) - want).abs() <= 1e-6 * want.abs(),
            "{k}"
        );
    }
    let moment = get(&json["mechanism"], "moment");
    assert!((value("momentTensor", "scalarMoment") - moment).abs() <= 1e-6 * moment);
    let depth = get(&json["event"], "depth");
    assert!((value("origin", "depth") - depth * 1000.0).abs() < 1e-3);
    let kind = doc
        .descendants()
        .find(|n| n.has_tag_name("inversionType"))
        .and_then(|n| n.text());
    assert_eq!(kind, Some("double couple"));
}
