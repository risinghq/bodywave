//! `bodywave search` and `bodywave new`: catalogue events and the event
//! files written for them.

use std::fs;
use std::path::PathBuf;

use bodywave::catalogue::{self, igp, usgs};
use bodywave::event;
use bodywave::structures::Model;

use crate::files::write;
use crate::http::{elevation, get, post_json, text};
use crate::ui::{self, Failure, Spinner};

pub fn search(query: &usgs::Search) -> Result<(), Failure> {
    let url = usgs::list_url(query);
    let found = {
        let _spinner = Spinner::start("Asking USGS");
        get(&url)?
    };
    let events = match found {
        Some(body) => usgs::listing(&text(Some(body), &url)?)?,
        None => Vec::new(),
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
    let spinner = Spinner::start("Asking the catalogues");
    let (event, local) = match id.strip_prefix("igp:") {
        Some(report) => {
            let report = igp::Report::parse(report)?;
            let list = text(post_json(igp::URL, &igp::body(&report))?, igp::URL)?;
            let h = igp::hypocentre(&list, &report)?;
            let url = usgs::search_url(&h);
            let found = get(&url)?.ok_or_else(|| usgs::none_near(&h))?;
            let id = usgs::nearest(&text(Some(found), &url)?, &h)?;
            (usgs_event(&id)?, Some((format!("IGP report {report}"), h)))
        }
        None => (usgs_event(id)?, None),
    };
    drop(spinner);
    let local = local.as_ref().map(|(name, h)| (name.as_str(), h));
    let h = local.map_or(&event.hypocentre, |(_, h)| h);
    if h.magnitude < catalogue::SMALLEST {
        ui::warn(format_args!(
            "M{:.1} is under M{}: its teleseismic P may be too weak to invert",
            h.magnitude,
            catalogue::SMALLEST
        ));
    }
    let elevation = {
        let _spinner = Spinner::start("Asking GMRT");
        elevation(h.latitude, h.longitude)?
    };
    let structure = model.toml(h.latitude, h.longitude, h.depth, Some(elevation));
    let title = event::structure(&structure)
        .map_err(|e| format!("the built-in {}: {e}", model.name()))?
        .title;
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    write(
        &file,
        catalogue::event_file(&event, local, elevation).as_bytes(),
    )?;
    write(&dir.join("structure.toml"), structure.as_bytes())?;
    ui::notice(format_args!(
        "{} written, with structure.toml from {title}. Next: bodywave run {}",
        file.display(),
        dir.display()
    ));
    Ok(())
}

fn usgs_event(id: &str) -> Result<usgs::Event, String> {
    let url = usgs::event_url(id);
    let json = text(get(&url)?, &url)?;
    usgs::event(&json).map_err(|e| format!("USGS event {id}: {e}"))
}
