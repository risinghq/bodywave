//! A tsunami gauge's record and its Green's functions on the cells of the
//! slip plane, as the tsunami repository's `python -m tsunami.events.joint`
//! writes them in JSON.
//!
//! Sea-surface uplift is linear in the slip vector, so the record of a metre
//! of slip at rake `r` on a cell is `cos r` times its `rake0` row plus
//! `sin r` times its `rake90` row.

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Rows {
    /// Where the record comes from, such as `dart:32401`.
    pub record: String,
    pub gauge: Gauge,
    /// Seconds after the origin of the first sample, and between samples.
    pub start: f32,
    pub interval: f32,
    pub strike_count: usize,
    pub dip_count: usize,
    /// The detided record, in metres.
    pub observed: Vec<f32>,
    /// One row per cell, along strike fastest, in metres of sea surface per
    /// metre of slip at rake 0 and at rake 90.
    pub rake0: Vec<Vec<f32>>,
    pub rake90: Vec<Vec<f32>>,
}

/// Where the tsunami model sampled the sea surface.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Gauge {
    pub name: String,
    pub lon: f32,
    pub lat: f32,
    /// Of the model cell, in metres.
    pub depth: f32,
}

/// Rows that join a slip inversion, and their weight: at 1 the record
/// carries as much as an average station.
#[derive(Debug, Clone, PartialEq)]
pub struct Tsunami {
    pub rows: Rows,
    pub weight: f32,
}

/// Parse the JSON and check that every row holds one value per sample.
pub fn parse(text: &str) -> Result<Rows, String> {
    let rows: Rows = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let cells = rows.strike_count * rows.dip_count;
    if rows.rake0.len() != cells || rows.rake90.len() != cells {
        return Err(format!(
            "{} and {} rows for {cells} cells",
            rows.rake0.len(),
            rows.rake90.len()
        ));
    }
    let samples = rows.observed.len();
    if samples == 0 {
        return Err("the record holds no sample".into());
    }
    if let Some(row) = rows
        .rake0
        .iter()
        .chain(&rows.rake90)
        .find(|row| row.len() != samples)
    {
        return Err(format!(
            "a row of {} values for {samples} samples",
            row.len()
        ));
    }
    Ok(rows)
}
