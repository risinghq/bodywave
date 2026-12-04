//! `bodywave search` and `bodywave new`: catalogue events and the event
//! files written for them.

use std::fs;
use std::path::PathBuf;

use bodywave_core::catalogue::{self, usgs};
use bodywave_core::net;
use bodywave_core::structures::Model;

use crate::files::write;
use crate::ui::{self, Failure, Spinner};

pub fn search(query: &usgs::Search) -> Result<(), Failure> {
    let events = {
        let _spinner = Spinner::start("Asking USGS");
        net::search(query)?
    };
    if events.is_empty() {
        return Err(
            Failure::from("USGS lists no event with a moment tensor for that search").with_hint(
                "widen it with an earlier --from, a smaller --min-magnitude or a larger --radius",
            ),
        );
    }
    print!("{}", catalogue::table(&events));
    ui::notice(format_args!("Next: bodywave new {}", events[0].id));
    Ok(())
}

pub fn new(id: &str, dir: Option<PathBuf>, model: Model) -> Result<(), Failure> {
    let dir = dir.unwrap_or_else(|| PathBuf::from(id.replace(':', "-")));
    let dir = dir.as_path();
    let file = dir.join("event.toml");
    if file.exists() {
        return Err(Failure::from(format!("{} exists", file.display()))
            .with_hint("pick another directory, or delete the file to write it again"));
    }
    let new = {
        let _spinner = Spinner::start("Asking the catalogues");
        net::new_event(id, model)?
    };
    if new.magnitude < catalogue::SMALLEST {
        ui::warn(format_args!(
            "M{:.1} is under M{}: its teleseismic P may be too weak to invert",
            new.magnitude,
            catalogue::SMALLEST
        ));
    }
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    write(&file, new.event.as_bytes())?;
    write(&dir.join("structure.toml"), new.structure.as_bytes())?;
    ui::notice(format_args!(
        "{} written, with structure.toml from {}. Next: bodywave run {}",
        file.display(),
        new.title,
        dir.display()
    ));
    Ok(())
}
