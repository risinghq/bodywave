//! The calls the site's Web Worker makes. Each blocks on its requests, which
//! a dedicated worker may do. Answers are JSON text.

use bodywave::event::{self, Config, Files};
use bodywave::net;
use bodywave::structures::Model;
use bodywave::{pipeline, run};
use serde_json::json;
use wasm_bindgen::prelude::*;

fn failed(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

/// The event file and structure file for a USGS event id, as
/// `{event, structure, title, magnitude}`.
#[wasm_bindgen]
pub fn new_event(id: &str) -> Result<String, JsError> {
    let new = net::new_event(id, Model::Crust1).map_err(failed)?;
    Ok(json!({
        "event": new.event,
        "structure": new.structure,
        "title": new.title,
        "magnitude": new.magnitude,
    })
    .to_string())
}

/// Fetches the records of the event file `event`, inverts them for subevents
/// in `structure`, and answers `{summary, json, waveforms, quakeml}`, the
/// last three being the files a run writes. `report` is called with the name
/// of each stage as it starts: `stations`, `records`, `waveforms`, `green`
/// and `invert`. `token` is an EarthScope access token.
#[wasm_bindgen]
pub fn invert(
    event: &str,
    structure: &str,
    token: Option<String>,
    report: &js_sys::Function,
) -> Result<String, JsError> {
    let stage = |name: &str| {
        // A failing callback must not stop the inversion.
        let _ = report.call1(&JsValue::NULL, &JsValue::from_str(name));
    };
    let config = Config::parse(event).map_err(failed)?;
    let source = event::structure(structure).map_err(failed)?;
    config.line().check(&source.source).map_err(failed)?;
    stage("stations");
    let stations = net::stations(&config).map_err(failed)?;
    stage("records");
    let records = net::records(&config, &stations.channels, token.as_deref()).map_err(failed)?;
    stage("waveforms");
    let files = Files::beside(std::path::Path::new("event.toml"));
    let (waveforms, _) =
        pipeline::waveforms(&config, &files, &stations.xml, &records).map_err(failed)?;
    let subevents = pipeline::subevents(&config, &source, &waveforms, &mut |p| {
        if let pipeline::Progress::Started(step) = p {
            stage(step.name());
        }
    })
    .map_err(failed)?;
    let citations = event::citations(structure).map_err(failed)?;
    Ok(json!({
        "summary": run::summary(&subevents.solution, config.catalogue.as_ref(), ("structure.toml", &citations)),
        "json": bodywave::export::json(&subevents.solution, &config),
        "waveforms": bodywave::export::waveforms(&subevents.solution),
        "quakeml": bodywave::export::quakeml(&subevents.solution, &config),
    })
    .to_string())
}
