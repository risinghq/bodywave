//! The roughness operators the smoothing rows apply: the Laplacian of the
//! slip between neighbouring cells, and the second difference of each cell's
//! slip between its time windows (Ide, Takeo and Yoshida 1996, BSSA 86, 547;
//! Yoshida, Koketsu, Shibazaki et al. 1996, J. Phys. Earth 44, 437).

use crate::formats::slip::{Edge, Parameters, Subevent};

/// One row per subevent: its own entry and each neighbour's.
pub(super) struct Roughness {
    pub rows: Vec<Row>,
    /// The sum of the squared entries, which scales the weight against the
    /// data. `mom3` calls it `nsm0`.
    pub squares: i32,
}

pub(super) struct Row {
    pub diagonal: i32,
    pub neighbours: Vec<usize>,
}

impl Roughness {
    fn new(rows: Vec<Row>) -> Roughness {
        let squares = rows
            .iter()
            .map(|r| r.diagonal * r.diagonal + r.neighbours.len() as i32)
            .sum();
        Roughness { rows, squares }
    }

    /// Each row's entries by subevent, the neighbours at −1.
    pub fn entries(&self) -> impl Iterator<Item = impl Iterator<Item = (usize, f32)>> {
        self.rows.iter().enumerate().map(|(n, r)| {
            let near = r.neighbours.iter().map(|&m| (m, -1.0));
            std::iter::once((n, r.diagonal as f32)).chain(near)
        })
    }
}

/// The cell of a subevent along strike and down dip, counted from 1, as the
/// smoothing loop computes it.
pub(super) fn cell(p: &Parameters, e: &Subevent) -> (i32, i32) {
    let (sx, sy) = (p.strike_axis, p.dip_axis);
    (
        ((e.x / sx.spacing + sx.reference as f32) + 0.5) as i32,
        ((e.y / sy.spacing + sy.reference as f32) + 0.5) as i32,
    )
}

/// `mom3`'s Laplacian, 4 on the subevent and −1 on the same window and
/// direction in each neighbouring cell. Past a fixed edge the slip is taken
/// as zero, as in `mom3`; past a free edge it mirrors the cell, so the
/// diagonal drops by one and the edge slips freely.
pub(super) fn spatial(p: &Parameters, subevents: &[Subevent]) -> Roughness {
    let (nx, ny) = (p.strike_axis.count as i32, p.dip_axis.count as i32);
    let (nw, nwx2) = (p.windows, 2 * p.windows * p.strike_axis.count);
    let rows = subevents
        .iter()
        .enumerate()
        .map(|(n, e)| {
            let (ix, iy) = cell(p, e);
            let sides = [
                (ix >= 2, Edge::Left, n.wrapping_sub(nw)),
                (ix < nx, Edge::Right, n + nw),
                (iy >= 2, Edge::Top, n.wrapping_sub(nwx2)),
                (iy < ny, Edge::Bottom, n + nwx2),
            ];
            let mut row = Row {
                diagonal: 4,
                neighbours: Vec::new(),
            };
            for (inside, edge, m) in sides {
                if inside {
                    row.neighbours.push(m);
                } else if p.free_edges.contains(&edge) {
                    row.diagonal -= 1;
                }
            }
            row
        })
        .collect();
    Roughness::new(rows)
}

/// 2 on the subevent and −1 on the window before and after in the same cell
/// and direction. The slip rate is taken as zero before the first window and
/// after the last. Empty with one window.
pub(super) fn temporal(p: &Parameters, subevents: &[Subevent]) -> Roughness {
    if p.windows < 2 {
        return Roughness::new(Vec::new());
    }
    let rows = (0..subevents.len())
        .map(|n| {
            let k = n % p.windows;
            let mut neighbours = Vec::new();
            if k > 0 {
                neighbours.push(n - 1);
            }
            if k + 1 < p.windows {
                neighbours.push(n + 1);
            }
            Row {
                diagonal: 2,
                neighbours,
            }
        })
        .collect();
    Roughness::new(rows)
}
