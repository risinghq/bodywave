//! `bodywave run`: the records, then the subevent inversion and the slip
//! inversion the event file asks for, each with its figures.

use std::path::Path;

use bodywave::event::{self, Config, Files};
use bodywave::formats::greens::{self, Greens};
use bodywave::formats::plot::{self, Plot};
use bodywave::formats::slip;
use bodywave::formats::solution::{self, Solution};
use bodywave::formats::structure::Structure;
use bodywave::formats::waveforms::Waveforms;
use bodywave::{export, green, inversion};

use crate::files::{config, read_to_string, source_structure, structure, write};
use crate::records::records;
use crate::ui::{self, Failure, Spinner, Steps};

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
        fault_slip(path, &config, &waveforms, &files)?;
        steps.done("slip");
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
    let greens = {
        let _spinner = Spinner::start("Computing the Green's functions");
        compute(config, structure, waveforms, files)?
    };
    steps.done("green");
    let solution = {
        let _spinner = Spinner::start("Inverting");
        solve(config, waveforms, &greens, files)?
    };
    steps.done("invert");
    figures(&(&solution).into(), files)?;
    steps.done("plot");

    let structure = config.structure_path(path)?;
    let citations = event::citations(&read_to_string(&structure)?)
        .map_err(|e| format!("{}: {e}", structure.display()))?;
    let name = structure.file_name().unwrap_or_default().to_string_lossy();
    // Sets the summary apart from the station lines.
    ui::detail("");
    print!(
        "{}",
        bodywave::run::summary(&solution, config.catalogue.as_ref(), (&name, &citations))
    );
    ui::notice(format_args!(
        "{}, {}, {}, {} and {} written",
        files.fort16.display(),
        files.json.display(),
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
) -> Result<(), Failure> {
    let structure = structure(&config.structure_path(path)?)?;
    let mut parameters = config.slip(waveforms)?;
    if let Some(file) = config.tsunami_path(path) {
        parameters.tsunami = config
            .tsunami(&read_to_string(&file)?)
            .map_err(|e| format!("{}: {e}", file.display()))?;
    }
    let searched = config.searched();
    let spinner = Spinner::start("Inverting for slip");
    let slip = if !searched.smoothing && !searched.temporal {
        bodywave::slip::invert(&parameters, &structure, waveforms).map_err(|e| e.to_string())?
    } else {
        let search = bodywave::slip::search(&parameters, &structure, waveforms, searched)
            .map_err(|e| e.to_string())?;
        drop(spinner);
        print!("{}", slip::trials(&search));
        search.slip
    };
    write(&files.fort24, &slip::fort24(&slip))?;
    write(&files.fort37, slip::report(&slip).as_bytes())?;
    write(
        &files.slip,
        bodywave::plot::slip::map(&slip).svg().as_bytes(),
    )?;
    write(
        &files.slip_fits,
        bodywave::plot::slip::waveforms(&slip, bodywave::plot::ROWS)
            .svg()
            .as_bytes(),
    )?;
    print!("{}", slip::summary(&slip));
    ui::notice(format_args!(
        "{}, {}, {} and {} written",
        files.fort24.display(),
        files.fort37.display(),
        files.slip.display(),
        files.slip_fits.display()
    ));
    Ok(())
}

/// The Green's functions of `waveforms`, written to `fort.3`.
pub fn compute(
    config: &Config,
    structure: &Structure,
    waveforms: &Waveforms,
    files: &Files,
) -> Result<Greens, Failure> {
    let sampling = config.sampling()?;
    let greens =
        green::base(structure, waveforms, sampling, &config.line()).map_err(|e| e.to_string())?;
    write(&files.fort3, &greens::write(&greens))?;
    Ok(greens)
}

/// The inversion of `waveforms` and `greens`, written to `fort.16`,
/// `solution.json`, `solution.xml` and `fort.4`.
pub fn solve(
    config: &Config,
    waveforms: &Waveforms,
    greens: &Greens,
    files: &Files,
) -> Result<Solution, Failure> {
    let parameters = config.parameters(waveforms)?;
    let solution = inversion::invert(&parameters, waveforms, greens).map_err(|e| e.to_string())?;
    write(&files.fort16, solution::report(&solution).as_bytes())?;
    write(&files.json, export::json(&solution, config).as_bytes())?;
    write(
        &files.quakeml,
        export::quakeml(&solution, config).as_bytes(),
    )?;
    write(&files.fort4, &plot::write(&(&solution).into()))?;
    Ok(solution)
}

pub fn figures(data: &Plot, files: &Files) -> Result<(), Failure> {
    write(
        &files.solution,
        bodywave::plot::solution(data).svg().as_bytes(),
    )?;
    write(
        &files.fits,
        bodywave::plot::waveforms(data, bodywave::plot::ROWS)
            .svg()
            .as_bytes(),
    )
}
