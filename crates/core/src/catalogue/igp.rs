//! The reports of IGP's ACELDAT-PERU strong-motion network
//! (igp.gob.pe/servicios/aceldat-peru), from the API behind its report list.
//! The API is undocumented: `mes` 20 asks for every month and `paginacion`
//! -1 for one page, as the site sends them. It lists reports from 2015.
//!
//! Only the hypocentre is used. The network's accelerograms are local, and
//! the inversion fits teleseismic P.

use std::fmt;

use libmseed::NsTime;
use serde::Deserialize;

use super::Hypocentre;

pub const URL: &str = "https://www.igp.gob.pe/servicios/api-acelerometrica/ran/breadcrumbevents";

/// A report by its number, `2026-0830`, or by its UTC time,
/// `20180114_091848`, which is all a report before 2019 has.
#[derive(Debug, Clone, PartialEq)]
pub enum Report {
    Number { year: i32, serial: u32 },
    Time(String),
}

#[derive(Deserialize)]
struct List {
    events: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    /// UTC, `24-11-2026 22:36:29`.
    fec: String,
    pos: Position,
    /// Depth in km.
    pro: f32,
    mag: f32,
    /// UTC, `20261124_223629`.
    val: String,
    /// The report number as one integer, `20260830`.
    num: Option<u32>,
}

#[derive(Deserialize)]
struct Position {
    /// Longitude, latitude.
    coordinates: [f32; 2],
}

impl Report {
    pub fn parse(text: &str) -> Result<Self, String> {
        let bad = || format!("{text}: not an IGP report, such as 2026-0830 or 20180114_091848");
        if let Some((year, serial)) = text.split_once('-') {
            return Ok(Self::Number {
                year: year.parse().map_err(|_| bad())?,
                serial: serial.parse().map_err(|_| bad())?,
            });
        }
        let digits = text.chars().filter(char::is_ascii_digit).count();
        if text.len() == 15 && digits == 14 && text.as_bytes()[8] == b'_' {
            return Ok(Self::Time(text.into()));
        }
        Err(bad())
    }

    fn year(&self) -> i32 {
        match self {
            Self::Number { year, .. } => *year,
            Self::Time(t) => t[..4].parse().expect("four digits"),
        }
    }

    fn matches(&self, e: &Entry) -> bool {
        match self {
            Self::Number { year, serial } => e
                .num
                .is_some_and(|n| i64::from(n) == i64::from(*year) * 10_000 + i64::from(*serial)),
            Self::Time(t) => e.val == *t,
        }
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Number { year, serial } => write!(f, "{year}-{serial:04}"),
            Self::Time(t) => f.write_str(t),
        }
    }
}

/// The POST body that lists the reports of `report`'s year.
pub fn body(report: &Report) -> String {
    format!(r#"{{"mes":20,"paginacion":-1,"year":{}}}"#, report.year())
}

/// The hypocentre of `report` in a `body` answer.
pub fn hypocentre(json: &str, report: &Report) -> Result<Hypocentre, String> {
    let list: List = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let e = list
        .events
        .iter()
        .find(|e| report.matches(e))
        .ok_or_else(|| format!("IGP lists no report {report}"))?;
    let [longitude, latitude] = e.pos.coordinates;
    Ok(Hypocentre {
        origin: time(&e.fec)?,
        latitude,
        longitude,
        depth: e.pro,
        magnitude: e.mag,
    })
}

fn time(fec: &str) -> Result<NsTime, String> {
    let bad = || format!("IGP time {fec}");
    let (date, clock) = fec.split_once(' ').ok_or_else(bad)?;
    let [day, month, year] = date.split('-').collect::<Vec<_>>()[..] else {
        return Err(bad());
    };
    NsTime::parse(&format!("{year}-{month}-{day}T{clock}")).map_err(|_| bad())
}
