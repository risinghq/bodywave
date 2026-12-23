use bodywave::event::{Config, Files};
use bodywave::formats::waveforms::{self, Waveforms};
use bodywave::{fetch, net, pipeline};

use crate::files::{fort1, read, read_to_string, write};
use crate::ui::{self, Failure, Spinner, Steps};

/// Fetches the records when there are none, and converts them into fort.1. A
/// fort.1 with no records beside it is used as it is.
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
    let stations = {
        let _spinner = Spinner::start("Fetching the station list");
        net::stations(config)?
    };
    write(&files.stations, stations.xml.as_bytes())?;
    let data = {
        let _spinner = Spinner::start("Fetching the records");
        let token = net::login::token(&fetch::dataselect_url(config))?;
        net::records(config, &stations.channels, token.as_deref())?
    };
    write(&files.waveforms, &data)?;
    ui::notice(format_args!(
        "{} channels, {} bytes of miniSEED",
        stations.channels.len(),
        data.len()
    ));
    Ok(())
}

fn prep(config: &Config, files: &Files) -> Result<Waveforms, Failure> {
    let (waveforms, report) = pipeline::waveforms(
        config,
        files,
        &read_to_string(&files.stations)?,
        &read(&files.waveforms)?,
    )?;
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
