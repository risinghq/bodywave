//! The command line: the commands, their arguments and the parsers that
//! check them.

use std::path::PathBuf;

use clap::builder::styling::{AnsiColor, Styles};
use clap::builder::{PossibleValue, PossibleValuesParser};
use clap::{Args, Parser, Subcommand};
use libmseed::NsTime;

use bodywave::catalogue;
use bodywave::structures::Model;

use crate::ui::Failure;

const STYLES: Styles = Styles::styled()
    .header(AnsiColor::Green.on_default().bold())
    .usage(AnsiColor::Green.on_default().bold())
    .literal(AnsiColor::Cyan.on_default().bold())
    .placeholder(AnsiColor::Cyan.on_default())
    .error(AnsiColor::Red.on_default().bold())
    .valid(AnsiColor::Cyan.on_default().bold())
    .invalid(AnsiColor::Yellow.on_default().bold());

// clap strips the escapes when colour is off.
const EXAMPLES: &str = "\x1b[1;32mExamples:\x1b[0m
  \x1b[1;36mbodywave search -m 7\x1b[0m             List M7 events with a moment tensor
  \x1b[1;36mbodywave new us2000cjfy\x1b[0m          Write us2000cjfy/event.toml for a USGS event
  \x1b[1;36mbodywave run us2000cjfy\x1b[0m          Fetch its records and invert them
  \x1b[1;36mbodywave run\x1b[0m                     Run the event.toml here or in a parent directory
  \x1b[1;36mbodywave sweep\x1b[0m                   Invert it under every built-in structure
  \x1b[1;36mbodywave sweep my.toml -s ak135\x1b[0m  Invert it under the structures named";

/// Kikuchi-Kanamori teleseismic body-wave inversion.
#[derive(Parser)]
#[command(version, styles = STYLES, after_help = EXAMPLES)]
pub struct Cli {
    /// Print only results, warnings and errors.
    #[arg(short, long, global = true)]
    pub quiet: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Args)]
pub struct Target {
    /// The event file or its directory, such as events/arequipa-2001. When
    /// left out, the event.toml in the current directory or the nearest
    /// parent. Every other file is read and written beside it.
    event: Option<PathBuf>,
}

impl Target {
    pub fn locate(self) -> Result<PathBuf, Failure> {
        match self.event {
            Some(path) if path.is_dir() => Ok(path.join("event.toml")),
            Some(path) => Ok(path),
            None => nearest_event(),
        }
    }
}

#[derive(Subcommand)]
pub enum Command {
    /// List catalogue events to invert.
    ///
    /// Asks USGS for the events with a moment tensor, newest first. Each row
    /// gives the id `bodywave new` takes.
    Search {
        /// The earliest origin: a year, a date such as 2001-06-23 or a UTC
        /// time.
        #[arg(long, default_value = "1990-01-01", value_parser = date)]
        from: String,
        /// The latest origin. Now when left out.
        #[arg(long, value_parser = date)]
        to: Option<String>,
        /// The smallest magnitude.
        #[arg(short, long, default_value_t = catalogue::SMALLEST)]
        min_magnitude: f32,
        /// Only events within --radius of this point, as LAT,LON, such as
        /// -16.1,-74.7.
        #[arg(long, value_name = "LAT,LON", allow_hyphen_values = true, value_parser = point)]
        near: Option<(f32, f32)>,
        /// The radius around --near, in degrees.
        #[arg(long, default_value_t = 5.0, requires = "near")]
        radius: f32,
        /// The most events to list.
        #[arg(short = 'n', long, default_value_t = 20)]
        limit: usize,
    },
    /// Write an event file for a catalogue event.
    ///
    /// Writes event.toml and structure.toml into DIR.
    New {
        /// A USGS event id, such as us2000cjfy, or igp:REPORT for an IGP
        /// ACELDAT-PERU report, such as igp:2026-0830.
        event: String,
        /// The directory to write into. It must not hold an event.toml.
        /// Named for the event when left out, such as igp-2026-0830.
        dir: Option<PathBuf>,
        /// The structure to write as structure.toml.
        #[arg(short, long, default_value = "crust1", value_parser = models())]
        structure: String,
    },
    /// Invert an event as its event file asks.
    ///
    /// Fetches the records when none are beside the event file and converts
    /// them into fort.1. Then inverts for subevents when the file has an
    /// [inversion] table, writing solution.json, solution.xml, solution.svg
    /// and waveforms as .json and .svg, and for slip on a fault plane when it
    /// has a [slip] table, writing slip and slip-waveforms as .json and .svg.
    /// With no records but a fort.1, uses that fort.1 as it is.
    Run(Target),
    /// Download the stations and records again.
    ///
    /// `run` fetches them only when there are none, so this is how to fetch
    /// after changing what the event file selects.
    Fetch(Target),
    /// Invert an event under several structures.
    ///
    /// Converts the records as `run` does, then inverts for subevents once
    /// per structure, each into a directory named for the structure beside
    /// the event file. Prints one line per structure and writes sweep.csv.
    #[command(override_usage = "bodywave sweep [OPTIONS] [EVENT] [-s <STRUCTURE>...]")]
    Sweep {
        #[command(flatten)]
        target: Target,
        /// Built-in structures (crust1, ak135, prem-ocean) or structure
        /// files, such as structures/arequipa-2001.toml. Every built-in one
        /// when left out. It takes every value after it, so EVENT comes
        /// before it.
        #[arg(short, long = "structure", value_name = "STRUCTURE", num_args = 1..)]
        structures: Vec<String>,
    },
    /// Log in to EarthScope, to download more than 1 GiB of records a day.
    ///
    /// Prints an address and a code to confirm there, then waits and keeps
    /// the login in ~/.earthscope/default/tokens.json, where `fetch` reads it.
    Login,
}

/// The built-in structures, for `--help` and the check of a name.
fn models() -> PossibleValuesParser {
    Model::ALL
        .map(|m| PossibleValue::new(m.name()).help(m.about()))
        .into()
}

/// The nearest event.toml in the current directory or a parent, as a path
/// relative to the current directory.
fn nearest_event() -> Result<PathBuf, Failure> {
    let cwd = std::env::current_dir().map_err(|e| format!("the current directory: {e}"))?;
    let mut up = PathBuf::new();
    for dir in cwd.ancestors() {
        if dir.join("event.toml").is_file() {
            return Ok(up.join("event.toml"));
        }
        up.push("..");
    }
    Err(
        Failure::from("no event.toml in the current directory or a parent").with_hint(
            "name the event file, or write one with `bodywave new EVENT`, such as `bodywave new us2000cjfy`",
        ),
    )
}

/// A year, date or UTC time for `search`, as the ISO 8601 time USGS takes.
fn date(text: &str) -> Result<String, String> {
    let time = match text.len() {
        4 => format!("{text}-01-01T00:00:00"),
        10 => format!("{text}T00:00:00"),
        _ => text.to_string(),
    };
    NsTime::parse(&time).map(|_| time).map_err(|_| {
        "expected a year such as 2001, a date such as 2001-06-23 or a time such as \
         2001-06-23T20:33:14"
            .into()
    })
}

/// LAT,LON in degrees.
fn point(text: &str) -> Result<(f32, f32), String> {
    let bad = || "expected LAT,LON in degrees, such as -16.1,-74.7".to_string();
    let (latitude, longitude) = text.split_once(',').ok_or_else(bad)?;
    let latitude: f32 = latitude.trim().parse().map_err(|_| bad())?;
    let longitude: f32 = longitude.trim().parse().map_err(|_| bad())?;
    if latitude.abs() > 90.0 || longitude.abs() > 180.0 {
        return Err(bad());
    }
    Ok((latitude, longitude))
}
