//! An event's inversions, run from its event file to figures. Nothing is
//! written: the results stay in the window.

use std::path::Path;

use bodywave_core::event::{self, Config, Files};
use bodywave_core::formats::structure::Structure;
use bodywave_core::formats::tsunami::Tsunami;
use bodywave_core::formats::waveforms::{self, Waveforms};
use bodywave_core::pipeline::{self, Named};
use bodywave_core::plot;

/// An event file with the files it names, read and parsed.
pub struct Input {
    config: Config,
    structure: Option<Structure>,
    tsunami: Option<Tsunami>,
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
            pipeline::waveforms(&config, &files, &stations, &records)?.0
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
        Some(t) => {
            let text = text(&t.file)?.ok_or_else(|| at(&t.file, "no such file"))?;
            config.tsunami(&text).map_err(|e| at(&t.file, e))?
        }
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
    let subevents = pipeline::subevents(config, structure(input)?, waveforms, &mut |_| {})?;
    let rows = rows(subevents.solution.stations.len());
    Ok(Some(subevents.figures(rows).into()))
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
    let slip = pipeline::slip(config, structure, waveforms, tsunami.clone(), &mut |_| {})?.slip;
    let rows = rows(slip.stations.len());
    Ok(Some(pipeline::slip_figures(&slip, rows).into()))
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
