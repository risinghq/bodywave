bodywave 0.0.1 is out.

This is the first release. Install it with `uv tool install bodywave`,
`pip install bodywave` or `cargo binstall bodywave`, or download a binary for
Linux, macOS or Windows below.

bodywave runs a Kikuchi-Kanamori body-wave inversion from one event file.
`bodywave search` lists catalogue events with a moment tensor. `bodywave new
us2000cjfy` writes the event file from a USGS event id, or from an IGP
ACELDAT-PERU report with `igp:REPORT`. `bodywave run us2000cjfy` fetches the
records from FDSN services, removes the instrument response, computes the
Green's functions, inverts and draws the solution with its waveform fits. It
prints the solution, its distance from the USGS moment tensor, and the papers
to cite, and writes the solution as JSON and QuakeML.

- The point source is a sequence of subevents fitted to P records, and to SH
  records too for events shallower than 70 km.
- A `[slip]` table inverts for slip on a fault plane; `new` adds one for
  shallow events of Mw 7.6 or more. A `[tsunami]` table fits a tide gauge or
  DART record jointly with it.
- `bodywave sweep` repeats an inversion under every built-in structure.

Each stage gives the same numbers as the original 2003 Fortran programs; the
tests build them with gfortran and compare. On 153 USGS events of M7 or more
from 2015 to 2025, the median moment is 0.04 magnitude units under USGS and
the median Kagan angle 14 degrees (docs/benchmarks.md).

The macOS binaries in the archives are not signed; the README says how to
clear the quarantine flag.

bodywave is licensed under Apache-2.0. CITATION.cff says how to cite it.

Report problems at https://github.com/risinghq/bodywave/issues.
