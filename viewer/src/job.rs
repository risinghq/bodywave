//! An event's inversions, run from its event file to figures. Nothing is
//! written: the results stay in the window.

use std::path::Path;

use bodywave::event::{self, Config, Files};
use bodywave::fetch::{miniseed, stationxml};
use bodywave::formats::plot::Plot;
use bodywave::formats::structure::Structure;
use bodywave::formats::waveforms::{self, Waveforms};
use bodywave::plot::figure::Figure;
use bodywave::prep::earth::Tables;
use bodywave::{green, inversion, plot};

/// An event file with the files it names, read and parsed.
pub struct Input {
    config: Config,
    structure: Option<Structure>,
    tsunami: Option<String>,
    waveforms: Waveforms,
}

/// A figure with the name its tab shows.
pub struct Named {
    pub name: &'static str,
    pub figure: Figure,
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
            Stage::Subevents => "Invert for subevents",
            Stage::Slip => "Invert for slip",
        }
    }

    /// The event file's table that asks for the stage.
    pub fn table(self) -> &'static str {
        match self {
            Stage::Subevents => "[inversion]",
            Stage::Slip => "[slip]",
        }
    }

    /// The stage's figures, or `None` when the event file has no table for it.
    pub fn run(self, input: &Input) -> Result<Option<Vec<Named>>, String> {
        match self {
            Stage::Subevents => subevents(input),
            Stage::Slip => slip(input),
        }
    }
}

/// The event file at `path` and the files beside it that it names. The
/// waveforms come from the raw records, or from `fort.1` when there are none.
pub fn read(path: &Path) -> Result<Input, String> {
    let event = std::fs::read_to_string(path).map_err(|e| at(path, e))?;
    let config = Config::parse(&event).map_err(|e| at(path, e))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    let bytes = |name: &Path| match std::fs::read(dir.join(name)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(at(&dir.join(name), e)),
    };
    let text = |name: &Path| -> Result<Option<String>, String> {
        bytes(name)?
            .map(|bytes| String::from_utf8(bytes).map_err(|e| at(name, e)))
            .transpose()
    };
    let files = Files::beside(Path::new("event.toml"));
    let waveforms = match (text(&files.stations)?, bytes(&files.waveforms)?) {
        (Some(stations), Some(records)) => {
            let tables = Tables::jb();
            let earth = tables.at(config.depth).map_err(|e| e.to_string())?;
            let channels = stationxml::parse(&stations).map_err(|e| at(&files.stations, e))?;
            let traces = miniseed::read(&records).map_err(|e| at(&files.waveforms, e))?;
            config.waveforms(&earth, &channels, &traces).0
        }
        _ => match text(&files.fort1)? {
            Some(fort1) => waveforms::parse(&fort1).map_err(|e| at(&files.fort1, e))?,
            None => return Err("no records: fetch them with `bodywave fetch`".into()),
        },
    };
    let structure = match &config.structure {
        Some(name) => {
            let text = text(name)?.ok_or_else(|| at(name, "no such file"))?;
            Some(event::structure(&text).map_err(|e| at(name, e))?)
        }
        None => None,
    };
    let tsunami = match &config.tsunami {
        Some(t) => Some(text(&t.file)?.ok_or_else(|| at(&t.file, "no such file"))?),
        None => None,
    };
    Ok(Input {
        config,
        structure,
        tsunami,
        waveforms,
    })
}

/// The waveform fits in two columns, which fit the window, where the files
/// `bodywave run` writes stack eight stations to a column.
fn rows(stations: usize) -> usize {
    stations.div_ceil(2).max(plot::ROWS)
}

fn subevents(input: &Input) -> Result<Option<Vec<Named>>, String> {
    let Input {
        config, waveforms, ..
    } = input;
    if config.inversion.is_none() {
        return Ok(None);
    }
    let structure = structure(input)?;
    config.line().check(&structure.source)?;
    let greens = green::base(structure, waveforms, config.sampling()?, &config.line())
        .map_err(|e| e.to_string())?;
    let solution = inversion::invert(&config.parameters(waveforms)?, waveforms, &greens)
        .map_err(|e| e.to_string())?;
    let data = Plot::from(&solution);
    Ok(Some(vec![
        Named {
            name: "Solution",
            figure: plot::solution(&data),
        },
        Named {
            name: "Waveform fits",
            figure: plot::waveforms(&data, rows(data.stations.len())),
        },
    ]))
}

fn slip(input: &Input) -> Result<Option<Vec<Named>>, String> {
    let Input {
        config,
        tsunami,
        waveforms,
        ..
    } = input;
    if config.slip.is_none() {
        return Ok(None);
    }
    let structure = structure(input)?;
    let mut parameters = config.slip(waveforms)?;
    if let Some(text) = tsunami {
        parameters.tsunami = config.tsunami(text)?;
    }
    let searched = config.searched();
    let slip = if searched.smoothing || searched.temporal {
        bodywave::slip::search(&parameters, structure, waveforms, searched)
            .map_err(|e| e.to_string())?
            .slip
    } else {
        bodywave::slip::invert(&parameters, structure, waveforms).map_err(|e| e.to_string())?
    };
    Ok(Some(vec![
        Named {
            name: "Slip",
            figure: plot::slip::map(&slip),
        },
        Named {
            name: "Slip waveform fits",
            figure: plot::slip::waveforms(&slip, rows(slip.stations.len())),
        },
    ]))
}

fn structure(input: &Input) -> Result<&Structure, String> {
    input
        .structure
        .as_ref()
        .ok_or_else(|| "no structure file".into())
}

fn at(path: &Path, e: impl std::fmt::Display) -> String {
    format!("{}: {e}", path.display())
}
