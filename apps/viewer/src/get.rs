//! What the viewer adds to its events folder: the worked events it carries,
//! and catalogue events with their records. Each function blocks; the
//! viewer runs them on its background executor.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use bodywave_core::catalogue::usgs;
use bodywave_core::event::{Config, Files};
use bodywave_core::net::{self, Error};
use bodywave_core::structures::Model;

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

/// The worked events with their records, as build.rs packs them: one
/// folder each, its event file last.
const WORKED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/events.tar.gz"));

/// How many worked events the viewer holds.
pub fn bundled() -> usize {
    include_str!(concat!(env!("OUT_DIR"), "/events.count"))
        .parse()
        .unwrap_or(0)
}

/// Unpacks into `root` the worked events it does not hold yet, and returns
/// how many it added.
pub fn worked(root: &Path) -> io::Result<usize> {
    unpack(WORKED, root)
}

/// Unpacks the events in gzipped tar `bundle` into `root`, skipping each
/// one whose event file `root` holds already.
fn unpack(bundle: &[u8], root: &Path) -> io::Result<usize> {
    // unpack_in resolves `root`, which fails when it does not exist yet.
    fs::create_dir_all(root)?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(bundle));
    let mut added = 0;
    for entry in archive.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.into_owned();
        let Some(Component::Normal(event)) = path.components().next() else {
            continue;
        };
        if root.join(event).join("event.toml").exists() {
            continue;
        }
        // unpack_in refuses a path that leaves `root`.
        entry.unpack_in(root)?;
        if path.file_name() == Some("event.toml".as_ref()) {
            added += 1;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle(files: &[&str]) -> Vec<u8> {
        let gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut archive = tar::Builder::new(gzip);
        for name in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(name.len() as u64);
            header.set_mode(0o644);
            archive
                .append_data(&mut header, name, name.as_bytes())
                .unwrap();
        }
        archive.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn unpacking_adds_only_the_events_the_folder_lacks() {
        let dir = tempfile::tempdir().unwrap();
        let worked = bundle(&["pisco/stations.xml", "pisco/event.toml"]);
        let first = dir.path().join("bodywave/events");
        assert_eq!(unpack(&worked, &first).unwrap(), 1, "into a new folder");

        let root = dir.path();
        let worked = bundle(&[
            "pisco/stations.xml",
            "pisco/event.toml",
            "loreto/stations.xml",
            "loreto/event.toml",
        ]);
        fs::create_dir_all(root.join("loreto")).unwrap();
        fs::write(root.join("loreto/event.toml"), "edited").unwrap();

        assert_eq!(unpack(&worked, root).unwrap(), 1, "only pisco is new");
        assert_eq!(
            fs::read_to_string(root.join("pisco/stations.xml")).unwrap(),
            "pisco/stations.xml"
        );
        let kept = fs::read_to_string(root.join("loreto/event.toml")).unwrap();
        assert_eq!(kept, "edited", "an event the folder holds is left alone");
        assert!(!root.join("loreto/stations.xml").exists());
        assert_eq!(unpack(&worked, root).unwrap(), 0, "a second time adds none");
    }
}
