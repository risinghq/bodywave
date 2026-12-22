//! The network side of an event: the catalogue search, the files written for
//! a catalogue event, and the station list and records an inversion starts
//! from. Every call blocks until its answer is in.

pub mod http;
pub mod login;

use std::fmt;

use crate::catalogue::{self, igp, usgs};
use crate::event::{self, Config};
use crate::fetch::{self, earthscope, stationxml};
use crate::prep::earth::Tables;
use crate::structures::{Model, gmrt};
use http::{Request, Response};

/// A failed request. `Login` means EarthScope refused it without a valid
/// login, which `login::start` gives.
#[derive(Debug)]
pub enum Error {
    Login(String),
    Failed(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Login(m) | Error::Failed(m) => f.write_str(m),
        }
    }
}

impl From<String> for Error {
    fn from(message: String) -> Self {
        Error::Failed(message)
    }
}

impl From<&str> for Error {
    fn from(message: &str) -> Self {
        Error::Failed(message.to_owned())
    }
}

/// The USGS events with a moment tensor that `query` selects, newest first.
pub fn search(query: &usgs::Search) -> Result<Vec<usgs::Listed>, Error> {
    let url = usgs::list_url(query);
    match get(&url)? {
        Some(body) => Ok(usgs::listing(&text(Some(body), &url)?)?),
        None => Ok(Vec::new()),
    }
}

/// The files `bodywave new` writes for a catalogue event.
pub struct NewEvent {
    pub event: String,
    pub structure: String,
    /// The structure's title, such as "CRUST1.0 at -16.10, -74.70".
    pub title: String,
    pub magnitude: f32,
}

/// The event file and structure file for `id`: a USGS event id, or
/// `igp:REPORT` for an IGP report, located by IGP and given USGS's moment
/// tensor.
pub fn new_event(id: &str, model: Model) -> Result<NewEvent, Error> {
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
    let local = local.as_ref().map(|(name, h)| (name.as_str(), h));
    let h = local.map_or(&event.hypocentre, |(_, h)| h);
    let elevation = elevation(h.latitude, h.longitude)?;
    let structure = model.toml(h.latitude, h.longitude, h.depth, Some(elevation));
    let title = event::structure(&structure)
        .map_err(|e| format!("the built-in {}: {e}", model.name()))?
        .title;
    Ok(NewEvent {
        event: catalogue::event_file(&event, local, elevation),
        structure,
        title,
        magnitude: h.magnitude,
    })
}

/// The station list an event file selects, as the service sent it and
/// parsed.
pub struct Stations {
    pub xml: String,
    pub channels: Vec<stationxml::Channel>,
}

pub fn stations(config: &Config) -> Result<Stations, Error> {
    let xml = get(&fetch::station_url(config))?.ok_or("no station matches the event file")?;
    let xml = String::from_utf8(xml).map_err(|e| format!("station response: {e}"))?;
    let channels = stationxml::parse(&xml).map_err(|e| format!("station response: {e}"))?;
    Ok(Stations { xml, channels })
}

/// Lines in one dataselect request. EarthScope answers 504 to a request that
/// takes it about a minute, and parts sent at once arrive sooner than the
/// whole.
const LINES: usize = 12;

/// The miniSEED records of `channels` around the event's P arrivals, empty
/// when the service holds none. EarthScope gets the login when there is one;
/// a browser build has none.
pub fn records(config: &Config, channels: &[stationxml::Channel]) -> Result<Vec<u8>, Error> {
    let url = fetch::dataselect_url(config);
    #[cfg(not(target_family = "wasm"))]
    let token = if earthscope::serves(&url) {
        login::token()?
    } else {
        None
    };
    #[cfg(target_family = "wasm")]
    let token: Option<String> = None;
    let tables = Tables::jb();
    let earth = tables.at(config.depth).map_err(|e| e.to_string())?;
    let requests: Vec<Request> = fetch::bulk(config, &earth, channels)
        .chunks(LINES)
        .map(|lines| dataselect(&url, &lines.concat(), token.as_deref()))
        .collect();
    let mut records = Vec::new();
    for group in requests.chunks(http::AT_ONCE) {
        for answer in http::send_all(group) {
            records.extend(selected(answer?, &url, token.is_some())?);
        }
    }
    Ok(records)
}

/// The body of a successful answer, or `None` for 204 No Content, which FDSN
/// services send when nothing matches.
pub fn get(url: &str) -> Result<Option<Vec<u8>>, String> {
    body(Request::get(url).send()?, url)
}

fn usgs_event(id: &str) -> Result<usgs::Event, String> {
    let url = usgs::event_url(id);
    let answer = Request::get(&url).send()?;
    if answer.status == 404 {
        return Err(format!("USGS lists no event {id}"));
    }
    let json = text(body(answer, &url)?, &url)?;
    usgs::event(&json).map_err(|e| format!("USGS event {id}: {e}"))
}

/// A dataselect request, with the EarthScope `token` when the service is
/// EarthScope's.
fn dataselect(url: &str, lines: &str, token: Option<&str>) -> Request {
    let request = Request::post(url, lines);
    match token {
        Some(token) if earthscope::serves(url) => {
            request.header("Authorization", format!("Bearer {token}"))
        }
        _ => request,
    }
}

/// The records in a dataselect answer. EarthScope's refusals ask for a login.
fn selected(answer: Response, url: &str, logged_in: bool) -> Result<Vec<u8>, Error> {
    let earthscope = earthscope::serves(url);
    match answer.status {
        429 if earthscope && !logged_in => Err(Error::Login(format!(
            "{url}: EarthScope's limit for downloads without a login, 1 GiB a day for each \
             network address, is used up until 00:00 UTC"
        ))),
        code @ (401 | 403) if earthscope => Err(Error::Login(format!(
            "{url}: EarthScope refused the download ({code}) without a valid login"
        ))),
        _ => Ok(body(answer, url)?.unwrap_or_default()),
    }
}

/// GMRT's elevation at an epicentre, in km above sea level.
fn elevation(latitude: f32, longitude: f32) -> Result<f32, String> {
    let url = gmrt::url(latitude, longitude);
    gmrt::elevation(&text(get(&url)?, &url)?)
}

fn post_json(url: &str, json: &str) -> Result<Option<Vec<u8>>, String> {
    body(
        Request::post(url, json)
            .header("Content-Type", "application/json")
            .send()?,
        url,
    )
}

/// A body as text, refused when there is none.
fn text(body: Option<Vec<u8>>, url: &str) -> Result<String, String> {
    String::from_utf8(body.ok_or_else(|| format!("{url}: no content"))?)
        .map_err(|e| format!("{url}: {e}"))
}

/// The body of a successful answer, `None` for 204.
fn body(answer: Response, url: &str) -> Result<Option<Vec<u8>>, String> {
    match answer.status {
        204 => Ok(None),
        200..=299 => Ok(Some(answer.body)),
        status => Err(format!("{url}: http status: {status}")),
    }
}
