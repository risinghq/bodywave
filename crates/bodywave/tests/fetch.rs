//! `bodywave run` converting real FDSN answers for the 2013-09-25 Yauca event:
//! IU.ANMO (poles and zeros in rad/s), II.PFO (in Hz) and IU.KOWA (no data
//! returned), cut from a `bodywave fetch` of EarthScope.

use std::fs;
use std::path::Path;
use std::process::Command;

use bodywave::event::Config;
use bodywave::fetch::miniseed::{Segment, Trace};
use bodywave::fetch::{self, stationxml};
use bodywave::formats::waveforms;
use bodywave::prep::Time;
use bodywave::prep::earth::Tables;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/yauca-2013");

/// Peak displacement in micrometres of each P window, from ObsPy 1.5.2:
/// `remove_response(output="DISP", pre_filt=(0.001, 0.002, 1, 2),
/// water_level=None, taper=False)` on the same demeaned 120 s window. ObsPy
/// uses every stage and a cosine band-pass, prep the first stage, the overall
/// sensitivity and its own band-pass, so they agree to within 1%.
const OBSPY: [(&str, f32); 2] = [("ANMO", 53.089), ("PFO", 54.888)];

#[test]
fn prep_converts_to_micrometres_of_displacement() {
    let dir = tempfile::tempdir().unwrap();
    for file in ["event.toml", "stations.xml", "waveforms.mseed"] {
        fs::copy(Path::new(FIXTURE).join(file), dir.path().join(file)).unwrap();
    }
    let output = Command::new(env!("CARGO_BIN_EXE_bodywave"))
        .arg("run")
        .arg(dir.path().join("event.toml"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains("IU.KOWA.00.BHZ  skipped: no data returned"),
        "{stdout}"
    );

    let text = fs::read_to_string(dir.path().join("fort.1")).unwrap();
    let fort1 = waveforms::parse(&text).unwrap();
    assert!(fort1.title.starts_with("Yauca 2013          disp."));
    assert_eq!(fort1.stations.len(), OBSPY.len());
    for station in &fort1.stations {
        let code = station.name[..12].trim();
        let (_, expected) = OBSPY.iter().find(|(c, _)| *c == code).unwrap();
        let ratio = station.peak / expected;
        assert!((ratio - 1.0).abs() < 0.01, "{code}: peak ratio {ratio}");
        assert_eq!(station.samples.len(), 240);
        assert_eq!(station.onset, 20);
    }
}

/// A poles-and-zeros stage has gain 1 at its normalisation frequency, in
/// whichever variable it was written; after conversion to rad/s that holds
/// at s = 2 pi i f.
#[test]
fn responses_have_unit_gain_at_their_normalisation_frequency() {
    let xml = fs::read_to_string(Path::new(FIXTURE).join("stations.xml")).unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let frequencies = doc
        .descendants()
        .filter(|n| n.has_tag_name("Channel"))
        .map(|channel| {
            let stage = channel
                .descendants()
                .find(|n| n.has_tag_name("PolesZeros"))
                .unwrap();
            let f = stage
                .children()
                .find(|n| n.has_tag_name("NormalizationFrequency"))
                .unwrap();
            f.text().unwrap().trim().parse::<f64>().unwrap()
        });
    let channels = stationxml::parse(&xml).unwrap();
    assert_eq!(channels.len(), 3);
    for (channel, f) in channels.iter().zip(frequencies) {
        let response = channel.response.as_ref().unwrap();
        let w = 2.0 * std::f64::consts::PI * f;
        let distance = |r: &bodywave::fft::Complex| f64::from(r.re).hypot(w - f64::from(r.im));
        let gain = f64::from(response.normalisation)
            * response.zeros.iter().map(distance).product::<f64>()
            / response.poles.iter().map(distance).product::<f64>();
        assert!((gain - 1.0).abs() < 1e-3, "{}: gain {gain}", channel.id());
    }
}

/// A shared line returns more than a channel's own window. Only that window,
/// 120 s with 60 s on each side, may reach the record, and only a gap inside
/// it may drop the channel.
#[test]
fn a_record_holds_only_its_own_window() {
    let read = |file| fs::read_to_string(Path::new(FIXTURE).join(file)).unwrap();
    let config = Config::parse(&read("event.toml")).unwrap();
    let tables = Tables::jb();
    let earth = tables.at(config.depth).unwrap();
    let origin = Time::from_nanos(config.origin.as_nanos());
    let segment = |from: u16, to: u16| Segment {
        start: Time {
            minute: origin.minute + i64::from(from),
            second: origin.second,
        },
        dt: 1.0,
        samples: vec![0.0; usize::from(to - from) * 60],
    };
    let after = |t: Time| (t.minute - origin.minute) as f32 * 60.0 + t.second - origin.second;

    for channel in stationxml::parse(&read("stations.xml")).unwrap() {
        let record = |segments| {
            let id = channel.id();
            fetch::record(&config, &earth, &channel, &[Trace { id, segments }])
        };
        let whole = record(vec![segment(0, 60)]).unwrap();
        assert_eq!(whole.samples.len(), 240, "{}", channel.id());

        let start = after(whole.start);
        let minute = (start / 60.0) as u16;
        let gap_before = record(vec![segment(0, minute - 2), segment(minute - 1, 60)]).unwrap();
        assert_eq!(after(gap_before.start), start);
        assert_eq!(gap_before.samples.len(), 240);
        assert!(record(vec![segment(0, minute + 2), segment(minute + 3, 60)]).is_err());
        assert!(record(vec![segment(0, minute - 1)]).is_err());
    }
}
