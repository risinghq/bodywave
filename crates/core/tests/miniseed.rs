//! IU.ANMO.00.BHZ as EarthScope returned it for Pisco 2007: three STEIM2 data
//! records and two ASCII log records on the same channel.

use bodywave_core::fetch::miniseed;

const FIXTURE: &[u8] = include_bytes!("fixtures/anmo-log-records.mseed");

#[test]
fn log_records_do_not_hide_the_data() {
    let traces = miniseed::read(FIXTURE).unwrap();
    assert_eq!(traces.len(), 1);
    assert_eq!(traces[0].id, "IU.ANMO.00.BHZ");
    // ObsPy 1.5.2 reads 2559 and 3441 samples at 20 Hz, split by a log record
    // but contiguous in time.
    let lengths: Vec<usize> = traces[0].segments.iter().map(|s| s.samples.len()).collect();
    assert_eq!(lengths, [6000]);
    assert!(traces[0].segments.iter().all(|s| s.dt == 0.05));
}
