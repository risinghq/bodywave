//! The summary `bodywave run` prints when the chain ends: the solution, its
//! distance from the catalogue's, and what the user should cite.

use std::fmt::Write as _;

use crate::compare;
use crate::event::Catalogue;
use crate::formats::solution::Solution;

/// bodywave itself, in APA style. The CLI's run test holds it to
/// CITATION.cff, which GitHub and Zenodo cite from.
pub const SOFTWARE: &str = concat!(
    "Duran, D. (2026). Bodywave: Teleseismic Body-Wave Inversion for Earthquake Sources (Version ",
    env!("CARGO_PKG_VERSION"),
    ") [Computer software]. https://doi.org/10.5281/zenodo.24797124"
);

/// The method and the program, as the package manual asks to be
/// acknowledged (reference/manual.pdf).
pub const METHOD: [&str; 2] = [
    "Kikuchi, M. and Kanamori, H. (1991). Inversion of complex body waves - III. Bull. Seism. Soc. Am., 81, 2335-2350.",
    "Kikuchi, M. and Kanamori, H. (2003). Note on teleseismic body-wave inversion program. https://wwweic.eri.u-tokyo.ac.jp/ETAL/KIKUCHI/",
];

/// `structure` is the structure file's name and its citations.
pub fn summary(
    solution: &Solution,
    catalogue: Option<&Catalogue>,
    structure: (&str, &[String]),
) -> String {
    let t = solution.total;
    let moment = t.moment * 1e18;
    let mut out = format!(
        "Mw {:.2}, M0 {:.2}e19 N m, variance {:.4}, {} stations\n\
         Total double couple: strike {:.0}, dip {:.0}, rake {:.0}\n",
        solution.magnitude,
        moment / 1e19,
        solution.variance,
        solution.stations.len(),
        t.strike,
        t.dip,
        t.slip
    );
    if let Some(c) = catalogue {
        let _ = writeln!(
            out,
            "{}\nMoment ratio {:.2}, Kagan angle {:.0} degrees",
            crate::sweep::catalogue(c),
            moment / c.moment,
            compare::kagan(t, c.mechanism())
        );
    }

    out += "\nCite:\n";
    let (name, citations) = structure;
    for c in std::iter::once(SOFTWARE)
        .chain(METHOD)
        .chain(citations.iter().map(String::as_str))
    {
        let _ = writeln!(out, "- {c}");
    }
    if citations.is_empty() {
        let _ = writeln!(out, "- the source of {name}, which lists no citations");
    }
    out
}
