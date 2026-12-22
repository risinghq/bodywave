//! The event file's side of `prep`: the event and windows it describes, the
//! channels to fetch, and the `fort.1` waveforms of the fetched records.

use crate::fetch;
use crate::fetch::miniseed::Trace;
use crate::fetch::stationxml::Channel;
use crate::formats::waveforms::Waveforms;
use crate::prep::earth::{Earth, Phase};
use crate::prep::{self, Event, Motion, Time, Window};

use super::Config;

impl Config {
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
                false => fetch::record(self, earth, c, traces),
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
}
