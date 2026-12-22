//! The USGS FDSN event service, in its GeoJSON form: an event's hypocentre
//! and preferred moment tensor, and the events near a hypocentre.

use std::collections::BTreeMap;

use libmseed::NsTime;
use libmseed::time::{Subseconds, TimeFormat};
use serde::Deserialize;

use super::{Hypocentre, Plane, Tensor};

const SERVICE: &str = "https://earthquake.usgs.gov/fdsnws/event/1/query";

/// How far from another catalogue's hypocentre a USGS event may be and
/// still be the same earthquake.
const SECONDS: i64 = 120;
const DEGREES: f32 = 2.0;

#[derive(Debug)]
pub struct Event {
    pub id: String,
    pub hypocentre: Hypocentre,
    pub tensor: Option<Tensor>,
}

#[derive(Deserialize)]
struct Collection {
    features: Vec<Feature>,
}

#[derive(Deserialize)]
struct Feature {
    id: String,
    geometry: Geometry,
    properties: Properties,
}

#[derive(Deserialize)]
struct Geometry {
    /// Longitude, latitude, depth in km.
    coordinates: [f32; 3],
}

#[derive(Deserialize)]
struct Properties {
    mag: Option<f32>,
    #[serde(rename = "magType")]
    mag_type: Option<String>,
    place: Option<String>,
    /// Milliseconds since 1970.
    time: i64,
    /// The event's product types, comma-separated with a leading and a
    /// trailing comma.
    #[serde(default)]
    types: String,
    #[serde(default)]
    products: Products,
}

/// The events `search` lists.
#[derive(Debug, Clone, PartialEq)]
pub struct Search {
    /// ISO 8601 dates or times.
    pub from: String,
    pub to: Option<String>,
    pub min_magnitude: f32,
    /// A centre, latitude and longitude, and a radius, all in degrees.
    pub near: Option<(f32, f32, f32)>,
    pub limit: usize,
}

/// A row of a `search` answer.
#[derive(Debug, PartialEq)]
pub struct Listed {
    pub id: String,
    pub hypocentre: Hypocentre,
    /// The magnitude type, such as `mww`.
    pub kind: String,
    pub place: String,
    /// Whether USGS also published a finite-fault model.
    pub finite_fault: bool,
}

#[derive(Deserialize, Default)]
struct Products {
    #[serde(rename = "moment-tensor", default)]
    moment_tensor: Vec<Product>,
}

#[derive(Deserialize)]
struct Product {
    #[serde(rename = "preferredWeight")]
    preferred_weight: i64,
    properties: BTreeMap<String, String>,
}

pub fn event_url(id: &str) -> String {
    format!("{SERVICE}?format=geojson&eventid={id}")
}

/// The query for the USGS events near `h`.
pub fn search_url(h: &Hypocentre) -> String {
    let time = |s: i64| {
        h.origin
            .add_nanos(s * 1_000_000_000)
            .format(TimeFormat::IsoMonthDay, Subseconds::None)
    };
    format!(
        "{SERVICE}?format=geojson&starttime={}&endtime={}\
         &latitude={}&longitude={}&maxradius={DEGREES}",
        time(-SECONDS),
        time(SECONDS),
        h.latitude,
        h.longitude,
    )
}

/// The query for `s`: the events with a moment tensor, newest first, so
/// each has a catalogue solution to compare an inversion with.
pub fn list_url(s: &Search) -> String {
    let mut url = format!(
        "{SERVICE}?format=geojson&producttype=moment-tensor&orderby=time\
         &starttime={}&minmagnitude={}&limit={}",
        s.from, s.min_magnitude, s.limit
    );
    if let Some(to) = &s.to {
        url += &format!("&endtime={to}");
    }
    if let Some((latitude, longitude, radius)) = s.near {
        url += &format!("&latitude={latitude}&longitude={longitude}&maxradius={radius}");
    }
    url
}

/// The events of a `list_url` answer, in its order.
pub fn listing(json: &str) -> Result<Vec<Listed>, String> {
    let c: Collection = serde_json::from_str(json).map_err(|e| e.to_string())?;
    c.features
        .into_iter()
        .map(|f| {
            Ok(Listed {
                hypocentre: hypocentre(&f)?,
                kind: f.properties.mag_type.unwrap_or_default(),
                place: f.properties.place.unwrap_or_default(),
                finite_fault: f.properties.types.contains(",finite-fault,"),
                id: f.id,
            })
        })
        .collect()
}

/// The event of an `event_url` answer, with its preferred moment tensor.
pub fn event(json: &str) -> Result<Event, String> {
    let f: Feature = serde_json::from_str(json).map_err(|e| e.to_string())?;
    Ok(Event {
        hypocentre: hypocentre(&f)?,
        tensor: preferred(&f.properties.products.moment_tensor)?,
        id: f.id,
    })
}

/// The heaviest product that holds a whole solution. A regional network's
/// tensor can outweigh the USGS ones without nodal planes or a magnitude
/// type, as CI's TMTS does for Ridgecrest 2019. The error of the heaviest
/// product when none is whole.
fn preferred(products: &[Product]) -> Result<Option<Tensor>, String> {
    let mut ranked: Vec<&Product> = products.iter().collect();
    ranked.sort_by_key(|p| std::cmp::Reverse(p.preferred_weight));
    let mut first = None;
    for p in ranked {
        match tensor(p) {
            Ok(t) => return Ok(Some(t)),
            Err(e) => {
                first.get_or_insert(e);
            }
        }
    }
    first.map_or(Ok(None), Err)
}

/// The id of the `search_url` answer's event closest in time to `h`.
pub fn nearest(json: &str, h: &Hypocentre) -> Result<String, String> {
    let c: Collection = serde_json::from_str(json).map_err(|e| e.to_string())?;
    c.features
        .into_iter()
        .min_by_key(|f| (f.properties.time * 1_000_000 - h.origin.as_nanos()).abs())
        .map(|f| f.id)
        .ok_or_else(|| none_near(h))
}

pub fn none_near(h: &Hypocentre) -> String {
    format!(
        "USGS has no event within {SECONDS} s and {DEGREES} degrees of {}",
        h.origin.format(TimeFormat::IsoMonthDay, Subseconds::None)
    )
}

fn hypocentre(f: &Feature) -> Result<Hypocentre, String> {
    let [longitude, latitude, depth] = f.geometry.coordinates;
    Ok(Hypocentre {
        origin: NsTime::from_nanos(f.properties.time * 1_000_000),
        latitude,
        longitude,
        depth,
        magnitude: f.properties.mag.ok_or("the event has no magnitude")?,
    })
}

fn tensor(p: &Product) -> Result<Tensor, String> {
    let text = |key: &str| {
        p.properties
            .get(key)
            .ok_or_else(|| format!("moment tensor: no {key}"))
    };
    let number = |key: &str| -> Result<f32, String> {
        text(key)?
            .parse()
            .map_err(|e| format!("moment tensor {key}: {e}"))
    };
    let plane = |n: u8| -> Result<Plane, String> {
        Ok(Plane {
            strike: number(&format!("nodal-plane-{n}-strike"))?,
            dip: number(&format!("nodal-plane-{n}-dip"))?,
            rake: number(&format!("nodal-plane-{n}-rake"))?,
        })
    };
    Ok(Tensor {
        // Some older products give the type only for the beach ball they carry.
        kind: text("derived-magnitude-type")
            .or_else(|_| text("beachball-type"))?
            .clone(),
        moment: number("scalar-moment")?,
        depth: number("derived-depth")?,
        planes: [plane(1)?, plane(2)?],
    })
}
