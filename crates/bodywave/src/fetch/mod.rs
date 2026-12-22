//! The FDSN requests that collect an event's records, and the join of their
//! answers into [`Record`]s. The HTTP calls themselves live in `net`.

pub mod earthscope;
pub mod miniseed;
pub mod stationxml;

use std::collections::{BTreeMap, BTreeSet};

use libmseed::NsTime;
use libmseed::time::{Subseconds, TimeFormat};

use crate::event::Config;
use crate::prep::earth::{Earth, Phase};
use crate::prep::{Record, Time};
use miniseed::{Segment, Trace};
use stationxml::Channel;

/// Seconds of record requested on each side of the window, so a late onset
/// or a picking change still finds samples.
const MARGIN: f32 = 60.0;

/// The widest spread of window starts on one dataselect line, in seconds.
const SHARED: f32 = 60.0;

/// The fdsnws-station query for every channel the event's settings select
/// within its distance range, with responses.
pub fn station_url(config: &Config) -> String {
    let s = &config.stations;
    let origin = format_time(config.origin);
    format!(
        "{}/fdsnws/station/1/query?level=response&format=xml\
         &network={}&location={}&channel={}\
         &startbefore={origin}&endafter={origin}\
         &latitude={}&longitude={}&minradius={}&maxradius={}",
        s.service,
        s.networks,
        location(&s.location),
        config.channels(),
        config.latitude,
        config.longitude,
        config.distances[0],
        config.distances[1],
    )
}

pub fn dataselect_url(config: &Config) -> String {
    format!("{}/fdsnws/dataselect/1/query", config.stations.service)
}

/// A span of time, in seconds after the event's origin.
type Span = (f32, f32);

/// The channel's P or SH window with `MARGIN` on each side.
fn span(config: &Config, earth: &Earth, channel: &Channel) -> Span {
    let distance = earth
        .geometry(
            (config.latitude, config.longitude),
            (channel.latitude, channel.longitude),
        )
        .distance;
    let (phase, lead, duration) = match &config.sh {
        Some(sh) if config.is_sh(&channel.code) => (Phase::S, sh.lead, sh.duration),
        _ => (Phase::P, config.p.lead, config.p.duration),
    };
    let start = earth.travel(phase, distance) - lead - MARGIN;
    (start, start + duration + 2.0 * MARGIN)
}

/// The lines of the fdsnws-dataselect POST bodies. EarthScope answers a few
/// lines that name many stations several times sooner than one line for each
/// channel, although they return more bytes. Channels whose windows start
/// within `SHARED` seconds therefore share a line, and its window covers
/// theirs. A line also selects any other channel its lists combine to, which
/// [`record`] ignores.
pub fn bulk(config: &Config, earth: &Earth, channels: &[Channel]) -> Vec<String> {
    let mut groups: BTreeMap<_, Vec<(Span, &Channel)>> = BTreeMap::new();
    for c in channels {
        let band = &c.code[..c.code.len() - 1];
        let key = (config.is_sh(&c.code), location(&c.location), band);
        groups
            .entry(key)
            .or_default()
            .push((span(config, earth, c), c));
    }
    let mut lines = Vec::new();
    for ((_, location, _), mut group) in groups {
        group.sort_by(|(a, _), (b, _)| a.0.total_cmp(&b.0));
        let mut rest = group.as_slice();
        while let Some(((first, _), _)) = rest.first() {
            let shared = rest.partition_point(|((start, _), _)| start - first <= SHARED);
            let line;
            (line, rest) = rest.split_at(shared);
            let list = |field: fn(&Channel) -> &str| {
                let values: BTreeSet<&str> = line.iter().map(|(_, c)| field(c)).collect();
                values.into_iter().collect::<Vec<_>>().join(",")
            };
            let end = line.iter().map(|(s, _)| s.1).fold(f32::MIN, f32::max);
            lines.push(format!(
                "{} {} {location} {} {} {}\n",
                list(|c| &c.network),
                list(|c| &c.station),
                list(|c| &c.code),
                format_time(offset(config.origin, line[0].0.0)),
                format_time(offset(config.origin, end)),
            ));
        }
    }
    lines
}

/// The channel's record: the one segment of its trace that reaches into its
/// window, cut to it. The noise before the window counts in the
/// signal-to-noise ratio, so the rest of a shared line must not reach `prep`.
pub fn record(
    config: &Config,
    earth: &Earth,
    channel: &Channel,
    traces: &[Trace],
) -> Result<Record, String> {
    let response = channel.response.clone()?;
    let id = channel.id();
    let trace = traces
        .iter()
        .find(|t| t.id == id)
        .ok_or("no data returned")?;
    let span = span(config, earth, channel);
    let origin = Time::from_nanos(config.origin.as_nanos());
    let segments: Vec<_> = trace
        .segments
        .iter()
        .filter_map(|s| cut(s, origin, span))
        .collect();
    let [(start, dt, samples)] = segments.as_slice() else {
        return Err(match segments.len() {
            0 => "no data returned".into(),
            n => format!("{n} segments: the record has gaps"),
        });
    };
    Ok(Record {
        code: channel.station.clone(),
        channel: channel.code.clone(),
        latitude: channel.latitude,
        longitude: channel.longitude,
        azimuth: channel.azimuth,
        start: *start,
        dt: *dt,
        samples: samples.to_vec(),
        response,
    })
}

/// The samples of `segment` inside the span, after the time of the first and
/// their spacing. `None` when none is inside.
fn cut(segment: &Segment, origin: Time, (start, end): Span) -> Option<(Time, f32, &[f32])> {
    let dt = f64::from(segment.dt);
    let first = (segment.start.minute - origin.minute) as f64 * 60.0
        + f64::from(segment.start.second)
        - f64::from(origin.second);
    let index = |time: f32| ((f64::from(time) - first) / dt).ceil().max(0.0) as usize;
    let to = index(end).min(segment.samples.len());
    let from = index(start);
    let samples = segment.samples.get(from..to).filter(|s| !s.is_empty())?;
    let second = f64::from(segment.start.second) + from as f64 * dt;
    let time = Time {
        minute: segment.start.minute + (second / 60.0).floor() as i64,
        second: second.rem_euclid(60.0) as f32,
    };
    Some((time, segment.dt, samples))
}

/// The horizontal pairs of `channels` by index: two channels of one network,
/// station, location and band, ending in N and E or in 1 and 2. A sensor with
/// both pairs gives N and E.
pub fn horizontal_pairs(channels: &[Channel]) -> Vec<(usize, usize)> {
    let find = |c: &Channel, last: char| {
        let band = &c.code[..c.code.len() - 1];
        channels.iter().position(|o| {
            o.network == c.network
                && o.station == c.station
                && o.location == c.location
                && o.code.len() == c.code.len()
                && o.code.starts_with(band)
                && o.code.ends_with(last)
        })
    };
    let mut pairs = Vec::new();
    for (i, c) in channels.iter().enumerate() {
        let pair = if c.code.ends_with('N') {
            find(c, 'E')
        } else if c.code.ends_with('1') && find(c, 'N').is_none() {
            find(c, '2')
        } else {
            None
        };
        if let Some(j) = pair {
            pairs.push((i, j));
        }
    }
    pairs
}

/// FDSN writes the empty location code as `--`.
fn location(code: &str) -> &str {
    if code.is_empty() { "--" } else { code }
}

fn offset(time: NsTime, seconds: f32) -> NsTime {
    time.add_nanos((f64::from(seconds) * 1e9).round() as i64)
}

fn format_time(time: NsTime) -> String {
    time.format(TimeFormat::IsoMonthDay, Subseconds::Micro)
}
