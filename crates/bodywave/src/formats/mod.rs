//! The files of the Kikuchi-Kanamori programs.

pub mod fixed;
pub mod fortran;
pub mod greens;
pub mod inversion;
pub mod plot;
pub mod records;
pub mod slip;
pub mod solution;
pub mod structure;
pub mod tsunami;
pub mod unformatted;
pub mod waveforms;

use std::fmt::Write as _;

/// `f32` Display prints the shortest decimal that parses back to the same
/// bits, so a Fortran program reads the exact value.
fn reals(values: &[f32]) -> String {
    let mut out = String::new();
    for value in values {
        let _ = write!(out, " {value:>7}");
    }
    out
}

fn write_rows(out: &mut String, values: &[f32], per_row: usize) {
    for row in values.chunks(per_row) {
        let _ = writeln!(out, "{}", reals(row));
    }
}
