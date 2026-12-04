//! The least-squares system: one row per weighted sample of the stations and
//! the tsunami, one column per subevent, and the roughness rows that smooth
//! it.

use crate::formats::slip::Parameters;
use crate::formats::slip::Subevent;
use crate::formats::structure::Structure;
use crate::formats::waveforms::Waveforms;

use super::record::{Record, delayed, records};
use super::roughness::{self, Roughness};
use super::tsunami::{Tsunami, gauge};
use super::{Error, abic, error, grid, nnls};

/// The system up to the smoothing weight, which `solve` adds.
pub(super) struct System {
    pub(super) structure: String,
    /// In Pa, of the layer the Green's functions radiate from.
    pub(super) rigidity: f32,
    pub(super) mismatched: usize,
    pub(super) subevents: Vec<Subevent>,
    pub(super) records: Vec<Record>,
    pub(super) tsunami: Option<Tsunami>,
    /// The data rows by columns, `nn` per record and then the tsunami's
    /// rows, one column per subevent.
    data: Vec<f32>,
    /// The weighted records, one row per sample.
    rh: Vec<f32>,
    /// The sum of squares of the station rows of `rh` and of `data`; the
    /// smoothing weights and the variance are relative to the stations.
    pub(super) xp: f32,
    pub(super) rd0: f32,
    pub(super) spatial: Roughness,
    pub(super) temporal: Roughness,
    /// `DᵀD` of `spatial` and of `temporal`, by rows.
    pub(super) spatial_square: Vec<f64>,
    pub(super) temporal_square: Vec<f64>,
    /// The normal equations of the data rows, which every weight shares.
    pub(super) normal: nnls::Normal,
}

/// The moments of one pair of weights, in 1e18 N m, and the residual norm
/// of the smoothed system there.
pub(super) struct Solution {
    pub(super) moments: Vec<f32>,
    pub(super) rnorm: f32,
}

impl System {
    pub(super) fn rows(&self) -> usize {
        self.rh.len()
    }

    /// The factor on the rows of `roughness` for a weight relative to the
    /// data. 0 for no rows.
    pub(super) fn beta(&self, roughness: &Roughness, weight: f32) -> f32 {
        if roughness.squares == 0 {
            return 0.0;
        }
        ((self.rd0 / roughness.squares as f32) * weight).sqrt()
    }

    /// The residual norm of the smoothed system at `x`: the data rows, and
    /// the roughness rows weighted by `bs` and `bt`, squared, whose data are
    /// zero.
    fn rnorm(&self, x: &[f64], bs: f64, bt: f64) -> f64 {
        let nij = self.rows();
        let mut residual: Vec<f64> = self.rh.iter().map(|&v| f64::from(v)).collect();
        for (j, &xj) in x.iter().enumerate() {
            if xj != 0.0 {
                let column = &self.data[j * nij..(j + 1) * nij];
                for (r, &a) in residual.iter_mut().zip(column) {
                    *r -= f64::from(a) * xj;
                }
            }
        }
        let n = x.len();
        let roughness: f64 = (0..n)
            .map(|i| {
                let row = |square: &[f64]| nnls::dot(&square[i * n..(i + 1) * n], x);
                x[i] * (bs * row(&self.spatial_square) + bt * row(&self.temporal_square))
            })
            .sum();
        (nnls::dot(&residual, &residual) + roughness).sqrt()
    }

    /// The nonnegative moments that fit the data rows and the roughness rows
    /// weighted by `beta` and `beta_t`, from the guess `start`.
    pub(super) fn solution(
        &self,
        beta: f32,
        beta_t: f32,
        start: Option<&[f32]>,
    ) -> Result<Solution, Error> {
        let (bs, bt) = (f64::from(beta).powi(2), f64::from(beta_t).powi(2));
        let mut normal = self.normal.clone();
        normal.add(&self.spatial_square, bs);
        normal.add(&self.temporal_square, bt);
        let x = nnls::fnnls(&normal, start).map_err(|_| error("slip: NNLS did not converge"))?;
        Ok(Solution {
            moments: x.iter().map(|&v| v as f32).collect(),
            rnorm: self.rnorm(&x, bs, bt) as f32,
        })
    }
}

pub(super) fn system(
    p: &Parameters,
    structure: &Structure,
    waveforms: &Waveforms,
) -> Result<System, Error> {
    let subevents = grid(p);
    let (model, records) = records(p, structure, waveforms, &subevents)?;
    let nn = (p.length / p.dt + 0.5) as usize;
    let mismatched = waveforms.stations.iter().filter(|s| s.dt != p.dt).count();
    let ne = subevents.len();
    let nwx = p.windows * p.strike_axis.count;
    let xp: f32 = records.iter().flat_map(|r| &r.x).map(|x| x * x).sum();
    let rigidity = model.rigidity(p.h0);
    let tsunami = match &p.tsunami {
        Some(joint) => {
            let squares = if records.is_empty() {
                0.0
            } else {
                xp / records.len() as f32
            };
            Some(gauge(p, joint, &subevents, rigidity, squares)?)
        }
        None => None,
    };
    let nij = records.len() * nn + tsunami.as_ref().map_or(0, Tsunami::rows);
    let mut data = vec![0f32; nij * ne];
    let mut rh = vec![0f32; nij];
    let mut rd0 = 0f32;
    let mut k = 0;
    for r in &records {
        for i in 0..nn {
            for n in 0..ne {
                let value = delayed(&r.w[n / nwx], i, r.lags[n]);
                data[k + n * nij] = value;
                rd0 += value * value;
            }
            rh[k] = r.x[i];
            k += 1;
        }
    }
    if let Some(t) = tsunami.as_ref().filter(|t| t.rows() > 0) {
        let nt = t.samples();
        for i in 0..nt {
            for n in 0..ne {
                data[k + n * nij] = t.scale * t.columns[n * nt + i];
            }
            rh[k] = t.scale * t.observed[i];
            k += 1;
        }
    }
    let spatial = roughness::spatial(p, &subevents);
    let temporal = roughness::temporal(p, &subevents);
    let columns = nnls::Columns {
        values: &data,
        m: nij,
        n: ne,
    };
    let normal = nnls::Normal::new(&columns, &rh);
    Ok(System {
        spatial_square: abic::square(&spatial, ne),
        temporal_square: abic::square(&temporal, ne),
        normal,
        structure: structure.title.clone(),
        rigidity,
        mismatched,
        subevents,
        records,
        tsunami,
        data,
        rh,
        xp,
        rd0,
        spatial,
        temporal,
    })
}
