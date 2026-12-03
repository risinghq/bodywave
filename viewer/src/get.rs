//! What the viewer adds to its events folder: the worked events from the
//! site, and catalogue events with their records. Each function blocks; the
//! viewer runs them on its background executor.

use std::fs;
use std::path::{Component, Path, PathBuf};

use bodywave::catalogue::usgs;
use bodywave::event::{Config, Files};
use bodywave::net::{self, Error};
use bodywave::structures::Model;
use serde::Deserialize;

const SITE: &str = "https://bodywave.rising.sh";

/// The folder the viewer reads when it is given none.
pub fn home() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("bodywave")
        .join("events")
}

/// A catalogue search the viewer offers.
pub struct Preset {
    pub label: &'static str,
    pub search: fn() -> usgs::Search,
}

pub const PRESETS: [Preset; 2] = [
    Preset {
        label: "Peru, M6 and up",
        search: || usgs::Search {
            from: "1990".into(),
            to: None,
            min_magnitude: 6.0,
            near: Some((-9.5, -75.0, 9.0)),
            limit: 60,
        },
    },
    Preset {
        label: "World, M7.5 and up",
        search: || usgs::Search {
            from: "1990".into(),
            to: None,
            min_magnitude: 7.5,
            near: None,
            limit: 60,
        },
    },
];

/// Downloads into `root` the site's worked events that are not there yet,
/// and returns how many it added.
pub fn worked(root: &Path) -> Result<usize, Error> {
    #[derive(Deserialize)]
    struct Listed {
        name: String,
    }
    let index = net::get(&format!("{SITE}/events.json"))?.ok_or("the site lists no events")?;
    let list: Vec<Listed> =
        serde_json::from_slice(&index).map_err(|e| format!("{SITE}/events.json: {e}"))?;
    let mut added = 0;
    for event in list {
        let dir = root.join(relative(Path::new(&event.name))?);
        if dir.join("event.toml").exists() {
            continue;
        }
        let base = format!("{SITE}/events/{}", event.name);
        let download = |name: &Path| {
            let url = format!("{base}/{}", name.display());
            net::get(&url)?.ok_or_else(|| Error::from(format!("{url}: no content")))
        };
        let text = download(Path::new("event.toml"))?;
        let config = Config::parse(&String::from_utf8_lossy(&text))
            .map_err(|e| format!("{base}/event.toml: {e}"))?;
        let mut files = Vec::new();
        for name in named(&config) {
            files.push((name.clone(), download(relative(&name)?)?));
        }
        files.push(("event.toml".into(), text));
        write(&dir, &files)?;
        added += 1;
    }
    Ok(added)
}

/// Writes the event file and structure for catalogue event `id` into a
/// folder of `root` named for it, with its station list and records, and
/// returns the folder.
pub fn catalogue(root: &Path, id: &str) -> Result<PathBuf, Error> {
    let dir = root.join(folder(id));
    if dir.join("event.toml").exists() {
        return Ok(dir);
    }
    let new = net::new_event(id, Model::Crust1)?;
    let config = Config::parse(&new.event).map_err(|e| format!("{id}: {e}"))?;
    let stations = net::stations(&config)?;
    let records = net::records(&config, &stations.channels)?;
    let files = Files::beside(Path::new("event.toml"));
    write(
        &dir,
        &[
            ("structure.toml".into(), new.structure.into_bytes()),
            (files.stations, stations.xml.into_bytes()),
            (files.waveforms, records),
            ("event.toml".into(), new.event.into_bytes()),
        ],
    )?;
    Ok(dir)
}

/// The name of the folder that holds catalogue event `id`.
pub fn folder(id: &str) -> String {
    id.replace(':', "-")
}

/// The files beside an event file that an inversion of it reads.
fn named(config: &Config) -> Vec<PathBuf> {
    let files = Files::beside(Path::new("event.toml"));
    let mut names = vec![files.stations, files.waveforms];
    names.extend(config.structure.clone());
    names.extend(config.tsunami.as_ref().map(|t| t.file.clone()));
    names
}

/// `name` when it stays inside the folder it is joined to.
fn relative(name: &Path) -> Result<&Path, Error> {
    let inside = name.components().all(|c| matches!(c, Component::Normal(_)));
    if inside && name.components().next().is_some() {
        Ok(name)
    } else {
        Err(format!("{}: not a name inside an event folder", name.display()).into())
    }
}

/// Writes `files` into `dir` in order. The event file goes last, so a
/// download cut short leaves no folder the viewer lists as an event.
fn write(dir: &Path, files: &[(PathBuf, Vec<u8>)]) -> Result<(), Error> {
    for (name, bytes) in files {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}
