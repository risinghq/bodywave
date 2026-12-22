//! The inputs the event file gives the later stages: the Green's function
//! sampling and line, the inversion and slip parameters, and the files the
//! event file names.

use std::path::{Path, PathBuf};

use crate::formats::inversion::Parameters;
use crate::formats::slip;
use crate::formats::tsunami;
use crate::formats::waveforms::{Station, Waveforms};
use crate::green::{self, Line, Sampling};

use super::Config;

impl Config {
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

    pub fn line(&self) -> Line {
        Line {
            h0: self.green.h0.unwrap_or(self.depth),
            dk: self.green.spacing,
            nk: self.green.points,
            k0: self.green.reference,
            dip: self.green.dip,
        }
    }

    /// The inversion parameters for the stations of `waveforms`, one set per
    /// time function to try. Weights follow the stations `green` kept, in
    /// order.
    pub fn parameters(&self, waveforms: &Waveforms) -> Result<Vec<Parameters>, String> {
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
        let time_functions = if inv.rises.is_empty() {
            vec![inv.time_function]
        } else if inv.time_function.t1 <= 0.0 || inv.rises.iter().any(|&t1| t1 <= 0.0) {
            return Err("inversion.rises needs a positive t1 in every time function".into());
        } else {
            let stretched = |&t1| inv.time_function.stretched(t1);
            inv.rises.iter().map(stretched).collect()
        };
        let weights: Vec<f32> = kept
            .iter()
            .map(|(code, s)| {
                inv.weights.get(code).copied().unwrap_or(inv.weight) * self.phase_weight(s)
            })
            .collect();
        let with = |time_function| Parameters {
            title: inv.title.clone().unwrap_or_else(|| self.title.clone()),
            length: inv.length,
            max_velocity: inv.max_velocity,
            time_function,
            spans: inv.spans.clone(),
            weights: weights.clone(),
            shift: inv.shift,
            basis: inv.basis,
            grid: inv.grid.clone(),
        };
        Ok(time_functions.into_iter().map(with).collect())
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

    /// The weight `[sh] weight` puts on a record, by its `fort.1` phase.
    fn phase_weight(&self, station: &Station) -> f32 {
        match &self.sh {
            Some(sh) if station.phase == 3 => sh.weight,
            _ => 1.0,
        }
    }
}
