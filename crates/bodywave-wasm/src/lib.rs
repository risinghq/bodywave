//! The calls the site's Web Worker makes: search USGS, write an event's
//! files, and run the inversion. Each blocks on its requests, which a
//! dedicated worker may do. Answers are JSON text.

use bodywave::catalogue::usgs;
use bodywave::event::{self, Config, Files};
use bodywave::net;
use bodywave::structures::Model;
use bodywave::{pipeline, run};
use serde_json::json;
use wasm_bindgen::prelude::*;

fn failed(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

/// The USGS events with a moment tensor from `from` (an ISO 8601 date) of at
/// least `min_magnitude`, newest first.
#[wasm_bindgen]
pub fn search(
    from: &str,
    to: Option<String>,
    min_magnitude: f32,
    limit: usize,
) -> Result<String, JsError> {
    let query = usgs::Search {
        from: from.to_owned(),
        to,
        min_magnitude,
        near: None,
        limit,
    };
    let listed = net::search(&query).map_err(failed)?;
    let rows: Vec<_> = listed
        .iter()
        .map(|e| {
            json!({
                "id": e.id,
                "when": e.hypocentre.when(),
                "latitude": e.hypocentre.latitude,
                "longitude": e.hypocentre.longitude,
                "depth": e.hypocentre.depth,
                "magnitude": e.hypocentre.magnitude,
                "kind": e.kind,
                "place": e.place,
            })
        })
        .collect();
    Ok(json!(rows).to_string())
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
/// in `structure`, and answers `{summary, solution, fits, json, quakeml}`.
/// `report` is called with the name of each stage as it starts: `stations`,
/// `records`, `waveforms`, `green`, `invert` and `figures`.
#[wasm_bindgen]
pub fn invert(event: &str, structure: &str, report: &js_sys::Function) -> Result<String, JsError> {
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
    let records = net::records(&config, &stations.channels).map_err(failed)?;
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
    stage("figures");
    let [solution, fits] = subevents.figures(bodywave::plot::ROWS);
    Ok(json!({
        "summary": run::summary(&subevents.solution, config.catalogue.as_ref(), ("structure.toml", &citations)),
        "solution": solution.figure.svg(),
        "fits": fits.figure.svg(),
        "json": bodywave::export::json(&subevents.solution, &config),
        "quakeml": bodywave::export::quakeml(&subevents.solution, &config),
    })
    .to_string())
}
