//! The event's files: the event file, the structures it names and fort.1,
//! read and checked, and every file the commands write.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use bodywave_core::event::{self, Config, Files};
use bodywave_core::formats::structure::Structure;
use bodywave_core::formats::waveforms::{self, Waveforms};
use bodywave_core::structures::Model;

use crate::ui::Failure;

pub fn config(path: &Path) -> Result<Config, Failure> {
    let text = fs::read_to_string(path).map_err(|e| {
        let failure = Failure::from(format!("{}: {e}", path.display()));
        match e.kind() {
            ErrorKind::NotFound => failure.with_hint(
                "write an event file with `bodywave new EVENT`, such as `bodywave new us2000cjfy`",
            ),
            _ => failure,
        }
    })?;
    Ok(Config::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?)
}

pub fn structure(path: &Path) -> Result<Structure, Failure> {
    Ok(event::structure(&read_to_string(path)?).map_err(|e| format!("{}: {e}", path.display()))?)
}

/// The structure at `path`, refused when a point of the event's source line
/// cannot be a source in it.
pub fn source_structure(config: &Config, path: &Path) -> Result<Structure, Failure> {
    checked(config, structure(path)?, &path.display())
}

/// A `sweep` argument's name and structure: a built-in structure at the
/// epicentre, or the file at that path, named for its stem.
pub fn named_structure(config: &Config, arg: &str) -> Result<(String, Structure), Failure> {
    if let Ok(model) = arg.parse::<Model>() {
        let text = model.toml(
            config.latitude,
            config.longitude,
            config.line().h0,
            config.elevation,
        );
        let structure = event::structure(&text).map_err(|e| format!("{arg}: {e}"))?;
        return Ok((arg.to_owned(), checked(config, structure, &arg)?));
    }
    let path = Path::new(arg);
    let name = path
        .file_stem()
        .ok_or_else(|| format!("{arg}: neither a built-in structure nor a file"))?;
    Ok((
        name.to_string_lossy().into_owned(),
        source_structure(config, path)?,
    ))
}

/// `structure`, refused when a point of the event's source line cannot be a
/// source in it.
fn checked(
    config: &Config,
    structure: Structure,
    name: &dyn std::fmt::Display,
) -> Result<Structure, Failure> {
    config
        .line()
        .check(&structure.source)
        .map_err(|e| format!("{name}: {e}"))?;
    Ok(structure)
}

pub fn fort1(files: &Files) -> Result<Waveforms, Failure> {
    Ok(waveforms::parse(&read_to_string(&files.fort1)?)
        .map_err(|e| format!("{}: {e}", files.fort1.display()))?)
}

pub fn read(path: &Path) -> Result<Vec<u8>, Failure> {
    fs::read(path).map_err(|e| Failure::from(format!("{}: {e}", path.display())))
}

pub fn read_to_string(path: &Path) -> Result<String, Failure> {
    fs::read_to_string(path).map_err(|e| Failure::from(format!("{}: {e}", path.display())))
}

pub fn write(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    fs::write(path, bytes).map_err(|e| Failure::from(format!("{}: {e}", path.display())))
}
