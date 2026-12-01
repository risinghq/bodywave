//! The result of one structure in `sweep`, as a table line and a CSV row.

use crate::compare;
use crate::event::Catalogue;
use crate::formats::solution::Solution;

const CSV_HEADER: &str = "structure,mw,moment,ratio,variance,strike,dip,rake,kagan\n";

pub struct Row {
    structure: String,
    magnitude: f32,
    /// Total moment in N m.
    moment: f32,
    variance: f32,
    strike: f32,
    dip: f32,
    rake: f32,
    /// Total moment over the catalogue's, and the Kagan angle to it.
    catalogue: Option<(f32, f64)>,
}

impl Row {
    /// The table header that `line` fills.
    pub fn header() -> String {
        format!(
            "{:<20} {:>5} {:>6} {:>5} {:>7} {:>13} {:>6}",
            "structure", "Mw", "M0/e19", "ratio", "var.", "strike/dip/rk", "kagan"
        )
    }

    pub fn new(structure: &str, solution: &Solution, catalogue: Option<&Catalogue>) -> Self {
        let total = solution.total;
        let moment = total.moment * 1e18;
        Self {
            structure: structure.to_string(),
            magnitude: solution.magnitude,
            moment,
            variance: solution.variance,
            strike: total.strike,
            dip: total.dip,
            rake: total.slip,
            catalogue: catalogue.map(|c| (moment / c.moment, compare::kagan(total, c.mechanism()))),
        }
    }

    pub fn line(&self) -> String {
        let (ratio, kagan) = match self.catalogue {
            Some((r, k)) => (format!("{r:.2}"), format!("{k:.0}")),
            None => ("-".into(), "-".into()),
        };
        format!(
            "{:<20} {:>5.2} {:>6.2} {:>5} {:>7.4} {:>13} {:>6}",
            self.structure,
            self.magnitude,
            self.moment / 1e19,
            ratio,
            self.variance,
            format!("{:.0}/{:.0}/{:.0}", self.strike, self.dip, self.rake),
            kagan
        )
    }

    /// The rows as CSV, at the precision `line` prints. Without a catalogue
    /// the ratio and kagan cells are empty.
    pub fn csv(rows: &[Self]) -> String {
        let mut text = String::from(CSV_HEADER);
        for r in rows {
            let (ratio, kagan) = match r.catalogue {
                Some((ratio, kagan)) => (format!("{ratio:.2}"), format!("{kagan:.0}")),
                None => (String::new(), String::new()),
            };
            text += &format!(
                "{},{:.2},{:.3e},{ratio},{:.4},{:.0},{:.0},{:.0},{kagan}\n",
                r.structure, r.magnitude, r.moment, r.variance, r.strike, r.dip, r.rake
            );
        }
        text
    }
}

/// The catalogue solution, in the units the table prints.
pub fn catalogue(c: &Catalogue) -> String {
    format!(
        "{}: M0 {:.2}e19 N m, Mw {:.2}, {:.0}/{:.0}/{:.0}, {:.0} km",
        c.source,
        c.moment / 1e19,
        compare::magnitude(f64::from(c.moment)),
        c.strike,
        c.dip,
        c.rake,
        c.depth
    )
}
