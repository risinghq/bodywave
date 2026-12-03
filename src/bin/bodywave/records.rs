//! `bodywave fetch`, and the records every inversion starts from: fetched
//! into the event's directory and converted into fort.1.

use bodywave::event::{Config, Files};
use bodywave::fetch::{self, miniseed, stationxml};
use bodywave::formats::waveforms::{self, Waveforms};
use bodywave::prep::earth::Tables;

use crate::files::{fort1, read, read_to_string, write};
use crate::http::{dataselect, get};
use crate::ui::{self, Failure, Spinner, Steps};

/// The event's waveforms: the records beside the event file converted into
/// fort.1, fetched first when there are none. With no records but a fort.1,
/// that fort.1 as it is.
pub fn records(config: &Config, files: &Files, steps: &mut Steps) -> Result<Waveforms, Failure> {
    let dir = files.fort1.parent().expect("a directory").display();
    if files.stations.exists() && files.waveforms.exists() {
        ui::notice(format_args!(
            "Using the records already fetched into {dir}. `bodywave fetch` fetches them again."
        ));
    } else if files.fort1.exists() {
        ui::notice(format_args!(
            "Using {} as it is: there are no records in {dir} to convert.",
            files.fort1.display()
        ));
        return fort1(files);
    } else {
        fetch(config, files)?;
        steps.done("fetch");
    }
    let waveforms = prep(config, files)?;
    steps.done("prep");
    Ok(waveforms)
}

pub fn fetch(config: &Config, files: &Files) -> Result<(), Failure> {
    let tables = Tables::jb();
    let earth = tables.at(config.depth).map_err(|e| e.to_string())?;

    let spinner = Spinner::start("Fetching the station list");
    let xml = get(&fetch::station_url(config))?.ok_or("no station matches the event file")?;
    let xml = String::from_utf8(xml).map_err(|e| format!("station response: {e}"))?;
    let channels = stationxml::parse(&xml).map_err(|e| format!("station response: {e}"))?;
    write(&files.stations, xml.as_bytes())?;
    drop(spinner);

    let spinner = Spinner::start("Fetching the records");
    let body = fetch::bulk(config, &earth, &channels);
    let data = dataselect(&fetch::dataselect_url(config), &body)?.unwrap_or_default();
    write(&files.waveforms, &data)?;
    drop(spinner);
    ui::notice(format_args!(
        "{} channels, {} bytes of miniSEED",
        channels.len(),
        data.len()
    ));
    Ok(())
}

/// The records converted into waveforms, written to fort.1.
fn prep(config: &Config, files: &Files) -> Result<Waveforms, Failure> {
    let tables = Tables::jb();
    let earth = tables.at(config.depth).map_err(|e| e.to_string())?;
    let channels = stationxml::parse(&read_to_string(&files.stations)?)
        .map_err(|e| format!("{}: {e}", files.stations.display()))?;
    let traces = miniseed::read(&read(&files.waveforms)?)
        .map_err(|e| format!("{}: {e}", files.waveforms.display()))?;

    let (waveforms, report) = config.waveforms(&earth, &channels, &traces);
    for (id, outcome) in &report {
        match outcome {
            Ok(Some(snr)) => ui::detail(format_args!("{id}  converted, SNR {snr:.1}")),
            Ok(None) => ui::detail(format_args!("{id}  converted, SNR unknown")),
            Err(e) => ui::detail(format_args!("{id}  skipped: {e}")),
        }
    }
    write(&files.fort1, waveforms::write(&waveforms).as_bytes())?;
    ui::notice(format_args!(
        "{} of {} records written to {}",
        waveforms.stations.len(),
        report.len(),
        files.fort1.display()
    ));
    Ok(waveforms)
}
