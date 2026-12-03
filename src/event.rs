//! The event file: the source, which stations to fetch, and how to cut and
//! filter their P windows. The fetched files live beside it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use libmseed::NsTime;
use serde::{Deserialize, Deserializer};

use crate::fetch;
use crate::fetch::miniseed::Trace;
use crate::fetch::stationxml::Channel;
use crate::formats::inversion::{Basis, Grid, Parameters, TimeFunction};
use crate::formats::slip::{self, Axis};
use crate::formats::solution::Mechanism;
use crate::formats::structure::{Layer, Structure};
use crate::formats::tsunami;
use crate::formats::waveforms::{Station, Waveforms};
use crate::green::{self, Line, Sampling};
use crate::prep::earth::{Earth, Phase};
use crate::prep::{self, Event, Motion, Quantity, Time, Window};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The `fort.1` title; the programs keep its first 20 characters.
    pub title: String,
    /// UTC, ISO 8601.
    #[serde(deserialize_with = "time")]
    pub origin: NsTime,
    pub latitude: f32,
    pub longitude: f32,
    /// Kilometres.
    pub depth: f32,
    #[serde(default)]
    pub output: Quantity,
    /// Degrees.
    #[serde(default = "distances")]
    pub distances: [f32; 2],
    #[serde(default)]
    pub stations: Stations,
    pub p: P,
    pub sh: Option<Sh>,
    /// A structure file, relative to the event file.
    pub structure: Option<PathBuf>,
    #[serde(default)]
    pub green: Green,
    pub inversion: Option<Inversion>,
    pub slip: Option<Slip>,
    pub tsunami: Option<Tsunami>,
    pub catalogue: Option<Catalogue>,
}

/// A tsunami record the slip inversion fits with the stations.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tsunami {
    /// The rows the tsunami repository's `python -m tsunami.events.joint`
    /// writes for the `[slip]` plane, relative to the event file.
    pub file: PathBuf,
    /// At 1 the record carries as much as an average station; 0 leaves it
    /// out of the fit and reports how the slip predicts it.
    #[serde(default = "one")]
    pub weight: f32,
}

/// A published solution to compare the inversion with.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalogue {
    pub source: String,
    /// Scalar moment in N m.
    pub moment: f32,
    /// Centroid depth in km.
    pub depth: f32,
    pub strike: f32,
    pub dip: f32,
    pub rake: f32,
}

/// The `i_inversion` parameters. [`Parameters`] documents each field.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inversion {
    /// Defaults to the event title.
    pub title: Option<String>,
    pub length: f32,
    pub max_velocity: f32,
    pub time_function: TimeFunction,
    pub spans: Vec<f32>,
    pub basis: Basis,
    #[serde(default)]
    pub shift: i32,
    /// The weight of every station not in `weights`.
    #[serde(default = "one")]
    pub weight: f32,
    /// Weights by station code.
    #[serde(default)]
    pub weights: BTreeMap<String, f32>,
    pub grid: Grid,
}

/// The `i_mom3` parameters. [`slip::Parameters`] documents each field.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slip {
    /// Defaults to the event title.
    pub title: Option<String>,
    pub start: f32,
    pub length: f32,
    /// Defaults to `p.dt`.
    pub dt: Option<f32>,
    /// Defaults to the event depth.
    pub h0: Option<f32>,
    pub strike: f32,
    pub dip: f32,
    pub rake: f32,
    pub strike_axis: Axis,
    pub dip_axis: Axis,
    pub velocity: f32,
    #[serde(default)]
    pub delay: f32,
    pub rise: f32,
    pub lag: f32,
    pub windows: usize,
    /// When absent, the slip inversion picks the weight of least ABIC.
    pub smoothing: Option<f32>,
    /// The smoothing between a cell's time windows. When absent, `bodywave
    /// slip` picks the weight of least ABIC, 0 among them.
    pub temporal: Option<f32>,
    #[serde(default)]
    pub free_edges: Vec<slip::Edge>,
    /// The weight of every record not in `weights`.
    #[serde(default = "one")]
    pub weight: f32,
    /// Weights by station code, for every record of the station.
    #[serde(default)]
    pub weights: BTreeMap<String, f32>,
    /// Defaults to `green.nt`.
    pub nt: Option<usize>,
}

/// A structure file: the `fort.2` velocity structure. Each layer is `[vp, vs,
/// density, thickness]` in km/s, g/cm3 and km, top down; the last is the
/// half-space.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Model {
    pub title: String,
    pub tq_p: f32,
    pub tq_s: f32,
    pub source: Vec<[f32; 4]>,
    pub receiver: Vec<[f32; 4]>,
    pub bounce: Vec<[f32; 4]>,
    /// The publications the structure comes from, which `bodywave run`
    /// prints for the user to cite.
    #[serde(default)]
    pub citations: Vec<String>,
}

/// The sampling of the Green's functions and the line of source points.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Green {
    pub nt: usize,
    /// Defaults to `p.dt`.
    pub dt: Option<f32>,
    /// Depth of the reference point in km; defaults to the event depth.
    pub h0: Option<f32>,
    pub spacing: f32,
    pub points: usize,
    /// The point at `h0`, counted from 1.
    pub reference: i32,
    pub dip: f32,
}

impl Default for Green {
    fn default() -> Self {
        Self {
            nt: 256,
            dt: None,
            h0: None,
            spacing: 5.0,
            points: 1,
            reference: 1,
            dip: 90.0,
        }
    }
}

/// An FDSN web service and the channels to ask it for, in its query syntax.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Stations {
    pub service: String,
    pub networks: String,
    pub location: String,
    pub channel: String,
    /// Stations `prep` leaves out, as `STA` or `NET.STA`.
    pub exclude: Vec<String>,
}

impl Default for Stations {
    fn default() -> Self {
        Self {
            service: "https://service.earthscope.org".into(),
            networks: "IU,II".into(),
            location: "00".into(),
            channel: "BHZ".into(),
            exclude: Vec::new(),
        }
    }
}

impl Stations {
    pub fn excludes(&self, channel: &Channel) -> bool {
        let qualified = format!("{}.{}", channel.network, channel.station);
        self.exclude
            .iter()
            .any(|s| *s == channel.station || *s == qualified)
    }
}

/// The P window. The fields mean what [`Window`]'s do.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct P {
    pub lead: f32,
    pub duration: f32,
    pub dt: f32,
    #[serde(default)]
    pub low: f32,
    #[serde(default)]
    pub high: f32,
    /// `prep` skips a station whose signal-to-noise ratio is below this; 0
    /// keeps every station.
    #[serde(default = "min_snr")]
    pub min_snr: f32,
}

/// The SH window, on the transverse motion of each station's horizontals. It
/// shares `p.dt`; the other fields mean what [`P`]'s do.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sh {
    pub lead: f32,
    pub duration: f32,
    #[serde(default)]
    pub low: f32,
    #[serde(default)]
    pub high: f32,
    #[serde(default = "min_snr")]
    pub min_snr: f32,
    /// Degrees. Past about 80 degrees SKS reaches the window ahead of S.
    #[serde(default = "sh_distances")]
    pub distances: [f32; 2],
    /// Multiplies the inversion and slip weight of every SH record. Across the
    /// 110 shallow M7+ events of 2015-2025, 0.15 brings the most mechanisms
    /// within 20 degrees of USGS. At 1 the SH records outweigh P: as many
    /// events get worse as get better.
    #[serde(default = "sh_weight")]
    pub weight: f32,
}

/// The paths of an event's files.
pub struct Files {
    pub stations: PathBuf,
    pub waveforms: PathBuf,
    pub fort1: PathBuf,
    pub fort3: PathBuf,
    pub fort4: PathBuf,
    pub fort16: PathBuf,
    pub fort24: PathBuf,
    pub fort37: PathBuf,
    pub json: PathBuf,
    pub quakeml: PathBuf,
    pub solution: PathBuf,
    pub fits: PathBuf,
    pub slip: PathBuf,
    pub slip_fits: PathBuf,
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    pub fn event(&self) -> Event {
        Event {
            title: self.title.clone(),
            latitude: self.latitude,
            longitude: self.longitude,
            origin: Time::from_nanos(self.origin.as_nanos()),
            output: self.output,
            distances: self.distances[0]..=self.distances[1],
        }
    }

    pub fn window(&self) -> Window {
        Window {
            phase: Phase::P,
            lead: self.p.lead,
            duration: self.p.duration,
            dt: self.p.dt,
            low: self.p.low,
            high: self.p.high,
        }
    }

    /// The `[sh]` table's event and window: its own distance range, P's
    /// sample interval.
    pub fn sh(&self) -> Option<(Event, Window)> {
        let sh = self.sh.as_ref()?;
        let event = Event {
            distances: sh.distances[0]..=sh.distances[1],
            ..self.event()
        };
        let window = Window {
            phase: Phase::S,
            lead: sh.lead,
            duration: sh.duration,
            dt: self.p.dt,
            low: sh.low,
            high: sh.high,
        };
        Some((event, window))
    }

    /// Whether the channel's record is cut for SH rather than P: with an
    /// `[sh]` table, every horizontal is.
    pub fn is_sh(&self, channel: &str) -> bool {
        self.sh.is_some() && !channel.ends_with('Z')
    }

    /// The records of `channels` in `traces` as `fort.1` waveforms: P from
    /// the verticals and, with an `[sh]` table, SH from each horizontal pair.
    /// Each record is listed with its signal-to-noise ratio, or why it was
    /// skipped.
    pub fn waveforms(
        &self,
        earth: &Earth,
        channels: &[Channel],
        traces: &[Trace],
    ) -> (Waveforms, Vec<(String, prep::Outcome)>) {
        let event = self.event();
        let records: Vec<_> = channels
            .iter()
            .map(|c| match self.stations.excludes(c) {
                true => Err("excluded in the event file".to_owned()),
                false => fetch::record(c, traces),
            })
            .collect();
        let p: Vec<usize> = (0..channels.len())
            .filter(|&i| !self.is_sh(&channels[i].code))
            .collect();
        let p_motions: Vec<_> = p
            .iter()
            .map(|&i| records[i].clone().map(Motion::from))
            .collect();
        let (mut stations, outcomes) =
            prep::stations(&event, earth, &p_motions, &self.window(), self.p.min_snr);
        let mut report: Vec<_> = p.iter().map(|&i| channels[i].id()).zip(outcomes).collect();
        if let (Some((sh_event, sh_window)), Some(sh)) = (self.sh(), &self.sh) {
            let pairs = fetch::horizontal_pairs(channels);
            let sh_motions: Vec<_> = pairs
                .iter()
                .map(|&(i, j)| match (&records[i], &records[j]) {
                    (Ok(a), Ok(b)) => prep::transverse(&sh_event, earth, a.clone(), b.clone()),
                    (Err(e), _) | (_, Err(e)) => Err(e.clone()),
                })
                .collect();
            let (sh_stations, outcomes) =
                prep::stations(&sh_event, earth, &sh_motions, &sh_window, sh.min_snr);
            stations.extend(sh_stations);
            report.extend(pairs.iter().zip(outcomes).map(|(&(i, j), outcome)| {
                let code = &channels[j].code;
                (format!("{}+{code} SH", channels[i].id()), outcome)
            }));
        }
        let waveforms = Waveforms {
            title: prep::title(&event, earth),
            stations,
        };
        (waveforms, report)
    }

    /// The channels to query: `stations.channel`, and with an `[sh]` table the
    /// horizontals beside each vertical code in it.
    pub fn channels(&self) -> String {
        let mut codes: Vec<String> = Vec::new();
        for code in self.stations.channel.split(',') {
            codes.push(code.to_owned());
            if let Some(band) = code.strip_suffix('Z')
                && self.sh.is_some()
            {
                codes.extend(['N', 'E', '1', '2'].map(|c| format!("{band}{c}")));
            }
        }
        codes.join(",")
    }

    /// The weight `[sh] weight` puts on a record, by its `fort.1` phase.
    fn phase_weight(&self, station: &Station) -> f32 {
        match &self.sh {
            Some(sh) if station.phase == 3 => sh.weight,
            _ => 1.0,
        }
    }

    /// The structure file the event file at `path` names.
    pub fn structure_path(&self, path: &Path) -> Result<PathBuf, String> {
        let file = self.structure.as_ref().ok_or("no structure file")?;
        Ok(path.parent().unwrap_or(Path::new(".")).join(file))
    }

    /// The `[tsunami]` table's file, beside the event file at `path`.
    pub fn tsunami_path(&self, path: &Path) -> Option<PathBuf> {
        let t = self.tsunami.as_ref()?;
        Some(path.parent().unwrap_or(Path::new(".")).join(&t.file))
    }

    /// The `[tsunami]` table's rows from the `text` of its file.
    pub fn tsunami(&self, text: &str) -> Result<Option<tsunami::Tsunami>, String> {
        let Some(t) = &self.tsunami else {
            return Ok(None);
        };
        Ok(Some(tsunami::Tsunami {
            rows: tsunami::parse(text)?,
            weight: t.weight,
        }))
    }

    pub fn sampling(&self) -> Result<Sampling, String> {
        let nt = self.green.nt;
        if nt < 2 || !nt.is_power_of_two() {
            return Err(format!("green.nt is {nt}, not a power of two"));
        }
        Ok(Sampling {
            nt,
            dt: self.green.dt.unwrap_or(self.p.dt),
        })
    }

    /// The inversion parameters for the stations of `waveforms`. Weights
    /// follow the stations `green` kept, in order.
    pub fn parameters(&self, waveforms: &Waveforms) -> Result<Parameters, String> {
        let inv = self.inversion.as_ref().ok_or("no [inversion] table")?;
        let kept: Vec<_> = waveforms
            .stations
            .iter()
            .filter(|s| !green::is_skipped(s))
            .map(|s| (green::short_name(s).trim_end().to_owned(), s))
            .collect();
        if let Some(code) = inv
            .weights
            .keys()
            .find(|code| !kept.iter().any(|(c, _)| c == *code))
        {
            return Err(format!("inversion.weights: no kept station {code}"));
        }
        if inv.spans.is_empty() {
            return Err("inversion.spans is empty".into());
        }
        let weights = kept
            .iter()
            .map(|(code, s)| {
                inv.weights.get(code).copied().unwrap_or(inv.weight) * self.phase_weight(s)
            })
            .collect();
        Ok(Parameters {
            title: inv.title.clone().unwrap_or_else(|| self.title.clone()),
            length: inv.length,
            max_velocity: inv.max_velocity,
            time_function: inv.time_function,
            spans: inv.spans.clone(),
            weights,
            shift: inv.shift,
            basis: inv.basis,
            grid: inv.grid.clone(),
        })
    }

    /// The slip parameters for the records of `waveforms`, one weight per
    /// record in `fort.1` order.
    pub fn slip(&self, waveforms: &Waveforms) -> Result<slip::Parameters, String> {
        let s = self.slip.as_ref().ok_or("no [slip] table")?;
        let codes: Vec<String> = waveforms
            .stations
            .iter()
            .map(|st| green::short_name(st).trim_end().to_owned())
            .collect();
        if let Some(code) = s.weights.keys().find(|code| !codes.contains(code)) {
            return Err(format!("slip.weights: no station {code} in fort.1"));
        }
        let weights = codes
            .iter()
            .zip(&waveforms.stations)
            .map(|(code, st)| {
                s.weights.get(code).copied().unwrap_or(s.weight) * self.phase_weight(st)
            })
            .collect();
        Ok(slip::Parameters {
            title: s.title.clone().unwrap_or_else(|| self.title.clone()),
            records: "fort.1".into(),
            start: s.start,
            length: s.length,
            dt: s.dt.unwrap_or(self.p.dt),
            h0: s.h0.unwrap_or(self.depth),
            strike: s.strike,
            dip: s.dip,
            rake: s.rake,
            strike_axis: s.strike_axis,
            dip_axis: s.dip_axis,
            velocity: s.velocity,
            delay: s.delay,
            rise: s.rise,
            lag: s.lag,
            windows: s.windows,
            // The search does not read an absent weight.
            smoothing: s.smoothing.unwrap_or(0.0),
            temporal: s.temporal.unwrap_or(0.0),
            free_edges: s.free_edges.clone(),
            weights,
            nt: s.nt.unwrap_or(self.green.nt),
            tsunami: None,
        })
    }

    /// The slip weights the event leaves out, which the inversion searches.
    pub fn searched(&self) -> crate::slip::Searched {
        crate::slip::Searched {
            smoothing: self.slip.as_ref().is_some_and(|s| s.smoothing.is_none()),
            temporal: self.slip.as_ref().is_some_and(|s| s.temporal.is_none()),
        }
    }

    pub fn line(&self) -> Line {
        Line {
            h0: self.green.h0.unwrap_or(self.depth),
            dk: self.green.spacing,
            nk: self.green.points,
            k0: self.green.reference,
            dip: self.green.dip,
        }
    }
}

impl Catalogue {
    /// The catalogue double couple, with the moment in 1e18 N m as
    /// `inversion` gives it.
    pub fn mechanism(&self) -> Mechanism {
        Mechanism {
            moment: self.moment / 1e18,
            second: 0.0,
            strike: self.strike,
            dip: self.dip,
            slip: self.rake,
        }
    }
}

/// The `citations` of a structure file.
pub fn citations(text: &str) -> Result<Vec<String>, String> {
    let model: Model = toml::from_str(text).map_err(|e| e.to_string())?;
    Ok(model.citations)
}

/// Parse a structure file.
pub fn structure(text: &str) -> Result<Structure, String> {
    let model: Model = toml::from_str(text).map_err(|e| e.to_string())?;
    let layers = |rows: &[[f32; 4]], name: &str| -> Result<Vec<Layer>, String> {
        if rows.is_empty() {
            return Err(format!("{name} has no layers"));
        }
        Ok(rows
            .iter()
            .map(|&[vp, vs, density, thickness]| Layer {
                vp,
                vs,
                density,
                thickness,
            })
            .collect())
    };
    Ok(Structure {
        title: model.title,
        tq_p: model.tq_p,
        tq_s: model.tq_s,
        source: layers(&model.source, "source")?,
        receiver: layers(&model.receiver, "receiver")?,
        bounce: layers(&model.bounce, "bounce")?,
    })
}

impl Files {
    /// The same files, with the Green's functions, the inversion and the
    /// figures moved into `dir`. The records and `fort.1` stay.
    pub fn under(&self, dir: &Path) -> Self {
        let name = |p: &Path| dir.join(p.file_name().expect("a file path"));
        Self {
            stations: self.stations.clone(),
            waveforms: self.waveforms.clone(),
            fort1: self.fort1.clone(),
            fort3: name(&self.fort3),
            fort4: name(&self.fort4),
            fort16: name(&self.fort16),
            fort24: name(&self.fort24),
            fort37: name(&self.fort37),
            json: name(&self.json),
            quakeml: name(&self.quakeml),
            solution: name(&self.solution),
            fits: name(&self.fits),
            slip: name(&self.slip),
            slip_fits: name(&self.slip_fits),
        }
    }

    /// The files beside the event file at `path`.
    pub fn beside(path: &Path) -> Self {
        let dir = path.parent().unwrap_or(Path::new("."));
        Self {
            stations: dir.join("stations.xml"),
            waveforms: dir.join("waveforms.mseed"),
            fort1: dir.join("fort.1"),
            fort3: dir.join("fort.3"),
            fort4: dir.join("fort.4"),
            fort16: dir.join("fort.16"),
            fort24: dir.join("fort.24"),
            fort37: dir.join("fort.37"),
            json: dir.join("solution.json"),
            quakeml: dir.join("solution.xml"),
            solution: dir.join("solution.svg"),
            fits: dir.join("waveforms.svg"),
            slip: dir.join("slip.svg"),
            slip_fits: dir.join("slip-waveforms.svg"),
        }
    }
}

fn distances() -> [f32; 2] {
    [30.0, 90.0]
}

fn sh_distances() -> [f32; 2] {
    [30.0, 80.0]
}

fn sh_weight() -> f32 {
    0.15
}

fn min_snr() -> f32 {
    3.0
}

fn one() -> f32 {
    1.0
}

fn time<'de, D: Deserializer<'de>>(d: D) -> Result<NsTime, D::Error> {
    let text = String::deserialize(d)?;
    NsTime::parse(&text).map_err(serde::de::Error::custom)
}
