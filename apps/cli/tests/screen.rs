//! `bodywave run` on the fixture records for the 2013-09-25 Yauca event,
//! whose P windows have signal-to-noise ratios of 17.5 on II.PFO and 47.6 on
//! IU.ANMO: the event file's screen and exclude list decide which stations
//! reach `fort.1`.

use std::fs;
use std::path::Path;
use std::process::Command;

use bodywave_core::formats::waveforms;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/yauca-2013");

/// Runs `bodywave run` with `stations` as the `[stations]` table and
/// `min_snr` in `[p]`; returns standard output and the `fort.1` station
/// names.
fn prep(stations: &str, min_snr: &str) -> (String, Vec<String>) {
    let dir = tempfile::tempdir().unwrap();
    for file in ["stations.xml", "waveforms.mseed"] {
        fs::copy(Path::new(FIXTURE).join(file), dir.path().join(file)).unwrap();
    }
    let event = fs::read_to_string(Path::new(FIXTURE).join("event.toml")).unwrap();
    let event = event.replace("[p]\n", &format!("[p]\n{min_snr}\n"));
    fs::write(
        dir.path().join("event.toml"),
        format!("{event}\n[stations]\n{stations}\n"),
    )
    .unwrap();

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
    let fort1 = waveforms::parse(&fs::read_to_string(dir.path().join("fort.1")).unwrap()).unwrap();
    let names = fort1
        .stations
        .iter()
        .map(|s| s.name.split_whitespace().next().unwrap().to_owned())
        .collect();
    (stdout, names)
}

#[test]
fn prep_skips_a_station_below_the_signal_to_noise_ratio() {
    let (stdout, names) = prep("", "min_snr = 20");
    assert!(
        stdout.contains("II.PFO.00.BHZ  skipped: signal-to-noise ratio 17.5"),
        "{stdout}"
    );
    assert!(
        stdout.contains("IU.ANMO.00.BHZ  converted, SNR 47.6"),
        "{stdout}"
    );
    assert_eq!(names, ["ANMO"]);
}

#[test]
fn prep_leaves_out_the_stations_the_event_file_excludes() {
    let (stdout, names) = prep(r#"exclude = ["IU.ANMO"]"#, "");
    assert!(
        stdout.contains("IU.ANMO.00.BHZ  skipped: excluded in the event file"),
        "{stdout}"
    );
    assert_eq!(names, ["PFO"]);

    let (_, names) = prep(r#"exclude = ["PFO"]"#, "");
    assert_eq!(names, ["ANMO"]);
}
