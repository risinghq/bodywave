//! An event's inversions, run from its event file to figures. Nothing is
//! written: the command line owns the event folder.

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

/// The files beside an event file that `load` may read, relative to its
/// folder.
#[cfg(target_family = "wasm")]
pub fn wanted(config: &Config) -> Vec<std::path::PathBuf> {
    let files = Files::beside(Path::new("event.toml"));
    let mut names = vec![files.stations, files.waveforms, files.fort1];
    names.extend(config.structure.clone());
    names.extend(config.tsunami.as_ref().map(|t| t.file.clone()));
    names
}

/// The event file `event` and the files it names, which `read` gives by
/// their path relative to its folder, or `None` when there is no such file.
/// The waveforms come from the raw records, or from `fort.1` when there are
/// none.
pub fn load(
    event: &str,
    read: impl Fn(&Path) -> Result<Option<Vec<u8>>, String>,
) -> Result<Input, String> {
    let config = Config::parse(event).map_err(|e| at(Path::new("event.toml"), e))?;
    let text = |name: &Path| -> Result<Option<String>, String> {
        read(name)?
            .map(|bytes| String::from_utf8(bytes).map_err(|e| at(name, e)))
            .transpose()
    };
    let files = Files::beside(Path::new("event.toml"));
    let waveforms = match (text(&files.stations)?, read(&files.waveforms)?) {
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

/// Reads the files beside the event file at `path` from disk.
#[cfg(not(target_family = "wasm"))]
pub fn read(path: &Path) -> Result<Input, String> {
    let event = std::fs::read_to_string(path).map_err(|e| at(path, e))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    load(&event, |name| match std::fs::read(dir.join(name)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(at(&dir.join(name), e)),
    })
}

fn subevents(input: &Input) -> Result<Option<Vec<Figure>>, String> {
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
    Ok(Some(vec![plot::solution(&data), plot::waveforms(&data)]))
}

fn slip(input: &Input) -> Result<Option<Vec<Figure>>, String> {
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
        plot::slip::map(&slip),
        plot::slip::waveforms(&slip),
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
