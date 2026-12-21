//! `bodywave run`: the records, then the subevent inversion and the slip
//! inversion the event file asks for, each with its figures.

use std::path::Path;

use bodywave::event::{self, Config, Files};
use bodywave::formats::slip;
use bodywave::formats::structure::Structure;
use bodywave::formats::waveforms::Waveforms;
use bodywave::pipeline::{self, Output};
use bodywave::{green, run};

use crate::files::{config, read_to_string, source_structure, structure, write};
use crate::records::records;
use crate::ui::{self, Failure, Progress, Steps};

pub fn run(path: &Path) -> Result<(), Failure> {
    let files = Files::beside(path);
    let config = config(path)?;
    // Before the fetch, which takes minutes.
    let source = match config.inversion {
        Some(_) => Some(source_structure(&config, &config.structure_path(path)?)?),
        None => None,
    };
    let mut steps = Steps::start();
    let waveforms = records(&config, &files, &mut steps)?;
    if source.is_none() && config.slip.is_none() {
        ui::notice(format_args!(
            "{} has neither an [inversion] nor a [slip] table, so nothing to invert",
            path.display()
        ));
    }
    if let Some(structure) = source {
        subevents(path, &config, &structure, &waveforms, &files, &mut steps)?;
    }
    if config.slip.is_some() {
        fault_slip(path, &config, &waveforms, &files, &mut steps)?;
    }
    Ok(())
}

/// Inverts for subevents, writes the solution and its figures, and prints
/// the summary and the citations.
fn subevents(
    path: &Path,
    config: &Config,
    structure: &Structure,
    waveforms: &Waveforms,
    files: &Files,
    steps: &mut Steps,
) -> Result<(), Failure> {
    for station in &waveforms.stations {
        let note = if green::is_skipped(station) {
            "skipped: onset past the last sample"
        } else {
            "computed"
        };
        ui::detail(format_args!(
            "{}  {note}",
            green::short_name(station).trim_end()
        ));
    }
    let mut progress = Progress::new(steps);
    let subevents = pipeline::subevents(config, structure, waveforms, &mut |p| progress.report(p))?;
    write_all(&subevents.outputs(config, files))?;
    steps.done("plot");

    let structure = config.structure_path(path)?;
    let citations = event::citations(&read_to_string(&structure)?)
        .map_err(|e| format!("{}: {e}", structure.display()))?;
    let name = structure.file_name().unwrap_or_default().to_string_lossy();
    // Sets the summary apart from the station lines.
    ui::detail("");
    print!(
        "{}",
        run::summary(
            &subevents.solution,
            config.catalogue.as_ref(),
            (&name, &citations)
        )
    );
    ui::notice(format_args!(
        "{}, {}, {}, {}, {} and {} written",
        files.fort16.display(),
        files.json.display(),
        files.fits_json.display(),
        files.quakeml.display(),
        files.solution.display(),
        files.fits.display()
    ));
    Ok(())
}

/// Inverts for slip on the [slip] table's plane, writes the slip and its
/// figures, and prints the summary.
fn fault_slip(
    path: &Path,
    config: &Config,
    waveforms: &Waveforms,
    files: &Files,
    steps: &mut Steps,
) -> Result<(), Failure> {
    let structure = structure(&config.structure_path(path)?)?;
    let tsunami = match config.tsunami_path(path) {
        Some(file) => config
            .tsunami(&read_to_string(&file)?)
            .map_err(|e| format!("{}: {e}", file.display()))?,
        None => None,
    };
    let mut progress = Progress::new(steps);
    let search = pipeline::slip(config, &structure, waveforms, tsunami, &mut |p| {
        progress.report(p)
    })?;
    print!("{}", slip::trials(&search));
    write_all(&pipeline::slip_outputs(&search.slip, config, files))?;
    print!("{}", slip::summary(&search.slip));
    ui::notice(format_args!(
        "{}, {}, {}, {}, {} and {} written",
        files.fort24.display(),
        files.fort37.display(),
        files.slip_json.display(),
        files.slip_fits_json.display(),
        files.slip.display(),
        files.slip_fits.display()
    ));
    Ok(())
}

pub fn write_all(outputs: &[Output]) -> Result<(), Failure> {
    outputs.iter().try_for_each(|o| write(&o.path, &o.bytes))
}
