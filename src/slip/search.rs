//! The search for the smoothing weights of least ABIC.

use std::collections::HashMap;

use rayon::prelude::*;

use crate::formats::slip::{Parameters, Search, Trial};
use crate::formats::structure::Structure;
use crate::formats::waveforms::Waveforms;

use super::system::{System, system};
use super::{Error, abic, error, solve};

/// Which weights `search` chooses; it keeps the others from the parameters.
#[derive(Debug, Clone, Copy)]
pub struct Searched {
    pub smoothing: bool,
    pub temporal: bool,
}

/// The candidate weights, 10^(k/4) from 0.001 to 100.
const GRID: std::ops::RangeInclusive<i32> = -12..=8;

/// Rounds of alternating sweeps before the search stops where it is.
const ROUNDS: usize = 5;

/// Inverts with the weights `searched` names taken from 10^(k/4), 0.001 to
/// 100, and 0 for `temporal`, and keeps the pair of least ABIC. With both,
/// it sweeps one weight at the best of the other, in turn, until neither
/// moves.
pub fn search(
    p: &Parameters,
    structure: &Structure,
    waveforms: &Waveforms,
    searched: Searched,
) -> Result<Search, Error> {
    let system = system(p, structure, waveforms)?;
    let grid = || GRID.map(|k| 10f32.powf(k as f32 / 4.0));
    let smoothings = if searched.smoothing {
        grid().collect()
    } else {
        vec![p.smoothing]
    };
    let temporals = if searched.temporal && p.windows > 1 {
        std::iter::once(0.0).chain(grid()).collect()
    } else {
        vec![p.temporal]
    };
    let mut trials = Trials {
        prior: abic::Prior {
            rows: system.rows(),
            gtg: &system.normal.ata,
            spatial: &system.spatial_square,
            temporal: &system.temporal_square,
            n: system.normal.n,
        },
        system: &system,
        smoothings,
        temporals,
        abic: HashMap::new(),
        moments: HashMap::new(),
        last: None,
    };
    let mut i = trials.smoothing_at(0)?;
    let mut j = 0;
    for _ in 0..ROUNDS {
        let next_j = trials.temporal_at(i)?;
        let next_i = trials.smoothing_at(next_j)?;
        let moved = (next_i, next_j) != (i, j);
        (i, j) = (next_i, next_j);
        if !moved {
            break;
        }
    }
    if !trials.abic[&(i, j)].is_finite() {
        return Err(error("ABIC: no weight gives a positive definite prior"));
    }
    let (smoothing, temporal) = (trials.smoothings[i], trials.temporals[j]);
    let slip = solve(
        p,
        &system,
        smoothing,
        temporal,
        Some(&trials.moments[&(i, j)]),
    )?;
    let mut tried: Vec<Trial> = trials
        .abic
        .iter()
        .map(|(&(i, j), &abic)| Trial {
            smoothing: trials.smoothings[i],
            temporal: trials.temporals[j],
            abic,
        })
        .collect();
    tried.sort_by(|a, b| {
        (a.smoothing, a.temporal)
            .partial_cmp(&(b.smoothing, b.temporal))
            .unwrap()
    });
    Ok(Search {
        slip,
        trials: tried,
    })
}

/// The ABIC of each pair of candidate weights tried, by index.
struct Trials<'a> {
    system: &'a System,
    prior: abic::Prior<'a>,
    smoothings: Vec<f32>,
    temporals: Vec<f32>,
    abic: HashMap<(usize, usize), f64>,
    /// The subevent moments of each pair tried.
    moments: HashMap<(usize, usize), Vec<f32>>,
    /// The moments of the pair solved last, where the next solve starts.
    last: Option<Vec<f32>>,
}

impl Trials<'_> {
    /// The smoothing of least ABIC at temporal `j`, the first of a tie.
    fn smoothing_at(&mut self, j: usize) -> Result<usize, Error> {
        let pairs: Vec<_> = (0..self.smoothings.len()).map(|i| (i, j)).collect();
        self.sweep(&pairs)
    }

    fn temporal_at(&mut self, i: usize) -> Result<usize, Error> {
        let pairs: Vec<_> = (0..self.temporals.len()).map(|j| (i, j)).collect();
        self.sweep(&pairs)
    }

    /// The roughness weights `beta` and `beta_t` of smoothing `i` and
    /// temporal `j`.
    fn weights(&self, i: usize, j: usize) -> (f32, f32) {
        let system = self.system;
        (
            system.beta(&system.spatial, self.smoothings[i]),
            system.beta(&system.temporal, self.temporals[j]),
        )
    }

    /// Tries the `pairs` not tried yet and returns the index in `pairs` of
    /// the least ABIC, the first of a tie. The solves run in order, each
    /// from the moments of the pair tried before it: neighbouring weights
    /// have close solutions, and a solve from a distant one costs several.
    /// The determinants need no solution and run on the other threads.
    fn sweep(&mut self, pairs: &[(usize, usize)]) -> Result<usize, Error> {
        let new: Vec<(usize, usize)> = pairs
            .iter()
            .filter(|pair| !self.abic.contains_key(pair))
            .copied()
            .collect();
        let weights: Vec<(f32, f32)> = new.iter().map(|&(i, j)| self.weights(i, j)).collect();
        let (prior, system) = (&self.prior, self.system);
        let (determinants, solutions) = rayon::join(
            || {
                weights
                    .par_iter()
                    .map(|&(beta, beta_t)| prior.determinants(beta, beta_t))
                    .collect::<Vec<_>>()
            },
            || {
                let mut last = self.last.clone();
                let mut solutions = Vec::with_capacity(weights.len());
                for &(beta, beta_t) in &weights {
                    let solution = system.solution(beta, beta_t, last.as_deref())?;
                    last = Some(solution.moments.clone());
                    solutions.push(solution);
                }
                Ok::<_, Error>(solutions)
            },
        );
        let solutions = solutions?;
        for ((pair, determinants), solution) in new.into_iter().zip(determinants).zip(solutions) {
            let abic = determinants.map_or(f64::INFINITY, |d| self.prior.abic(d, solution.rnorm));
            self.abic.insert(pair, abic);
            self.last = Some(solution.moments.clone());
            self.moments.insert(pair, solution.moments);
        }
        let mut best = (0, f64::INFINITY);
        for (n, pair) in pairs.iter().enumerate() {
            if self.abic[pair] < best.1 {
                best = (n, self.abic[pair]);
            }
        }
        Ok(best.0)
    }
}
