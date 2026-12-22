//! The chain an event file asks for, from its records to the solutions, their
//! figures and the files they make. Nothing here reads or writes: a frontend
//! reads the event's files, runs the stages, and decides what to show and
//! which of [`Output`] to write.

use std::path::PathBuf;

use crate::event::{Config, Files};
use crate::fetch::{miniseed, stationxml};
use crate::formats::greens::{self, Greens};
use crate::formats::inversion::Parameters;
use crate::formats::plot::{self as plot_file, Plot};
use crate::formats::slip::{self as slip_file, Search, Slip};
use crate::formats::solution::{self, Solution};
use crate::formats::structure::Structure;
use crate::formats::tsunami::Tsunami;
use crate::formats::waveforms::Waveforms;
use crate::plot::figure::Figure;
use crate::prep::Outcome;
use crate::prep::earth::Tables;
use crate::{export, green, inversion, plot};

/// A step of the chain that takes long enough to report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Green,
    Invert,
    Slip,
}

impl Step {
    pub fn name(self) -> &'static str {
        match self {
            Step::Green => "green",
            Step::Invert => "invert",
            Step::Slip => "slip",
        }
    }

    /// What the step is doing, for a spinner or a status line.
    pub fn doing(self) -> &'static str {
        match self {
            Step::Green => "Computing the Green's functions",
            Step::Invert => "Inverting",
            Step::Slip => "Inverting for slip",
        }
    }
}

/// What a stage tells its caller as it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    Started(Step),
    Finished(Step),
}

/// A file a stage made, and where it goes among the event's files.
pub struct Output {
    pub path: PathBuf,
    pub bytes: Vec<u8>,
}

/// A figure with the name a frontend shows for it.
pub struct Named {
    pub name: &'static str,
    pub figure: Figure,
}

/// The records beside the event file converted into waveforms, with each
/// record's signal-to-noise ratio or why it was skipped. `files` names the
/// records in an error.
pub fn waveforms(
    config: &Config,
    files: &Files,
    stations: &str,
    records: &[u8],
) -> Result<(Waveforms, Vec<(String, Outcome)>), String> {
    let tables = Tables::jb();
    let earth = tables.at(config.depth).map_err(|e| e.to_string())?;
    let channels =
        stationxml::parse(stations).map_err(|e| format!("{}: {e}", files.stations.display()))?;
    let traces =
        miniseed::read(records).map_err(|e| format!("{}: {e}", files.waveforms.display()))?;
    Ok(config.waveforms(&earth, &channels, &traces))
}

/// The subevent inversion and the Green's functions it used.
pub struct Subevents {
    pub greens: Greens,
    pub solution: Solution,
}

/// Inverts `waveforms` for subevents in `structure`, which must hold every
/// point of the event's source line.
pub fn subevents(
    config: &Config,
    structure: &Structure,
    waveforms: &Waveforms,
    progress: &mut dyn FnMut(Progress),
) -> Result<Subevents, String> {
    config.line().check(&structure.source)?;
    let sampling = config.sampling()?;
    let candidates = config.parameters(waveforms)?;
    progress(Progress::Started(Step::Green));
    let greens =
        green::base(structure, waveforms, sampling, &config.line()).map_err(|e| e.to_string())?;
    progress(Progress::Finished(Step::Green));
    progress(Progress::Started(Step::Invert));
    let solution = best_fit(&candidates, waveforms, &greens)?;
    progress(Progress::Finished(Step::Invert));
    Ok(Subevents { greens, solution })
}

/// The solution that leaves the least of the records unexplained. The first
/// wins a tie.
fn best_fit(
    candidates: &[Parameters],
    waveforms: &Waveforms,
    greens: &Greens,
) -> Result<Solution, String> {
    let mut best: Option<Solution> = None;
    for parameters in candidates {
        let solution =
            inversion::invert(parameters, waveforms, greens).map_err(|e| e.to_string())?;
        if best.as_ref().is_none_or(|b| solution.variance < b.variance) {
            best = Some(solution);
        }
    }
    best.ok_or_else(|| "no time function to fit".into())
}

impl Subevents {
    /// The solution and its waveform fits, `rows` stations to a column.
    pub fn figures(&self, rows: usize) -> [Named; 2] {
        let data = Plot::from(&self.solution);
        [
            Named {
                name: "Solution",
                figure: plot::solution(&data),
            },
            Named {
                name: "Waveform fits",
                figure: plot::waveforms(&data, rows),
            },
        ]
    }

    /// `fort.3`, `fort.16`, `fort.4`, the solution as JSON and QuakeML, the
    /// waveform fits as JSON, and the figures as SVG.
    pub fn outputs(&self, config: &Config, files: &Files) -> Vec<Output> {
        let s = &self.solution;
        let [solution_svg, fits] = self.figures(plot::ROWS);
        vec![
            output(&files.fort3, greens::write(&self.greens)),
            output(&files.fort16, solution::report(s).into_bytes()),
            output(&files.json, export::json(s, config).into_bytes()),
            output(&files.quakeml, export::quakeml(s, config).into_bytes()),
            output(&files.fits_json, export::waveforms(s).into_bytes()),
            output(&files.fort4, plot_file::write(&s.into())),
            output(&files.solution, solution_svg.figure.svg().into_bytes()),
            output(&files.fits, fits.figure.svg().into_bytes()),
        ]
    }
}

/// Inverts `waveforms`, and the tsunami record when there is one, for slip on
/// the `[slip]` table's plane. The trials are empty unless the event file
/// asks for a search of the weights.
pub fn slip(
    config: &Config,
    structure: &Structure,
    waveforms: &Waveforms,
    tsunami: Option<Tsunami>,
    progress: &mut dyn FnMut(Progress),
) -> Result<Search, String> {
    let mut parameters = config.slip(waveforms)?;
    parameters.tsunami = tsunami;
    let searched = config.searched();
    progress(Progress::Started(Step::Slip));
    let search = if searched.smoothing || searched.temporal {
        crate::slip::search(&parameters, structure, waveforms, searched)
    } else {
        crate::slip::invert(&parameters, structure, waveforms).map(|slip| Search {
            slip,
            trials: Vec::new(),
        })
    }
    .map_err(|e| e.to_string())?;
    progress(Progress::Finished(Step::Slip));
    Ok(search)
}

/// The slip map and its waveform fits, `rows` stations to a column.
pub fn slip_figures(slip: &Slip, rows: usize) -> [Named; 2] {
    [
        Named {
            name: "Slip",
            figure: plot::slip::map(slip),
        },
        Named {
            name: "Slip waveform fits",
            figure: plot::slip::waveforms(slip, rows),
        },
    ]
}

/// `fort.24`, `fort.37`, the slip and its waveform fits as JSON, and the
/// figures as SVG.
pub fn slip_outputs(slip: &Slip, config: &Config, files: &Files) -> Vec<Output> {
    let [map, fits] = slip_figures(slip, plot::ROWS);
    vec![
        output(&files.fort24, slip_file::fort24(slip)),
        output(&files.fort37, slip_file::report(slip).into_bytes()),
        output(&files.slip_json, export::slip(slip, config).into_bytes()),
        output(
            &files.slip_fits_json,
            export::slip_waveforms(slip).into_bytes(),
        ),
        output(&files.slip, map.figure.svg().into_bytes()),
        output(&files.slip_fits, fits.figure.svg().into_bytes()),
    ]
}

fn output(path: &std::path::Path, bytes: Vec<u8>) -> Output {
    Output {
        path: path.to_owned(),
        bytes,
    }
}
