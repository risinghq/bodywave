//! An event's inversions, run from its event file to figures. Nothing is
//! written: the command line owns the event folder.

use std::path::{Path, PathBuf};

use bodywave::event::{self, Config, Files};
use bodywave::fetch::{miniseed, stationxml};
use bodywave::formats::plot::Plot;
use bodywave::formats::waveforms::{self, Waveforms};
use bodywave::plot::figure::Figure;
use bodywave::prep::earth::Tables;
use bodywave::{green, inversion, plot};

/// An event file with its waveforms.
pub struct Input {
    path: PathBuf,
    config: Config,
    waveforms: Waveforms,
}

/// The inversions an event file asks for, in the order they run.
#[derive(Clone, Copy)]
pub enum Stage {
    Subevents,
    Slip,
}

impl Stage {
    pub const ALL: [Stage; 2] = [Stage::Subevents, Stage::Slip];

    pub fn name(self) -> &'static str {
        match self {
            Stage::Subevents => "Inverting for subevents",
            Stage::Slip => "Inverting for slip",
        }
    }

    /// The stage's figures, or `None` when the event file has no table for it.
    pub fn run(self, input: &Input) -> Result<Option<Vec<Figure>>, String> {
        match self {
            Stage::Subevents => subevents(input),
            Stage::Slip => slip(input),
        }
    }
}

/// The event file at `path` and its waveforms: the records beside it
/// converted, or its `fort.1` when there are no records.
pub fn load(path: &Path) -> Result<Input, String> {
    let config = Config::parse(&read_to_string(path)?).map_err(|e| at(path, e))?;
    let files = Files::beside(path);
    let waveforms = if files.stations.exists() && files.waveforms.exists() {
        let tables = Tables::jb();
        let earth = tables.at(config.depth).map_err(|e| e.to_string())?;
        let channels = stationxml::parse(&read_to_string(&files.stations)?)
            .map_err(|e| at(&files.stations, e))?;
        let bytes = std::fs::read(&files.waveforms).map_err(|e| at(&files.waveforms, e))?;
        let traces = miniseed::read(&bytes).map_err(|e| at(&files.waveforms, e))?;
        config.waveforms(&earth, &channels, &traces).0
    } else if files.fort1.exists() {
        waveforms::parse(&read_to_string(&files.fort1)?).map_err(|e| at(&files.fort1, e))?
    } else {
        return Err(format!(
            "{} has no records: fetch them with `bodywave fetch`",
            path.display()
        ));
    };
    Ok(Input {
        path: path.to_path_buf(),
        config,
        waveforms,
    })
}

fn subevents(input: &Input) -> Result<Option<Vec<Figure>>, String> {
    let Input {
        path,
        config,
        waveforms,
    } = input;
    if config.inversion.is_none() {
        return Ok(None);
    }
    let structure = structure(&config.structure_path(path)?)?;
    config.line().check(&structure.source)?;
    let greens = green::base(&structure, waveforms, config.sampling()?, &config.line())
        .map_err(|e| e.to_string())?;
    let solution = inversion::invert(&config.parameters(waveforms)?, waveforms, &greens)
        .map_err(|e| e.to_string())?;
    let data = Plot::from(&solution);
    Ok(Some(vec![plot::solution(&data), plot::waveforms(&data)]))
}

fn slip(input: &Input) -> Result<Option<Vec<Figure>>, String> {
    let Input {
        path,
        config,
        waveforms,
    } = input;
    if config.slip.is_none() {
        return Ok(None);
    }
    let structure = structure(&config.structure_path(path)?)?;
    let mut parameters = config.slip(waveforms)?;
    if let Some(file) = config.tsunami_path(path) {
        parameters.tsunami = config
            .tsunami(&read_to_string(&file)?)
            .map_err(|e| at(&file, e))?;
    }
    let searched = config.searched();
    let slip = if searched.smoothing || searched.temporal {
        bodywave::slip::search(&parameters, &structure, waveforms, searched)
            .map_err(|e| e.to_string())?
            .slip
    } else {
        bodywave::slip::invert(&parameters, &structure, waveforms).map_err(|e| e.to_string())?
    };
    Ok(Some(vec![
        plot::slip::map(&slip),
        plot::slip::waveforms(&slip),
    ]))
}

fn structure(path: &Path) -> Result<bodywave::formats::structure::Structure, String> {
    event::structure(&read_to_string(path)?).map_err(|e| at(path, e))
}

fn read_to_string(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| at(path, e))
}

fn at(path: &Path, e: impl std::fmt::Display) -> String {
    format!("{}: {e}", path.display())
}
