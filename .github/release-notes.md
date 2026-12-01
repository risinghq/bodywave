bodywave 0.1.0 is out.

This is the first release. It is the first time you can run bodywave without
a Rust toolchain: download one binary for Linux, macOS or Windows and run it.

bodywave runs a Kikuchi-Kanamori body-wave inversion from one event file.
`bodywave new us2000cjfy DIR` writes that file from a USGS event id, or from
an IGP ACELDAT-PERU report with `igp:REPORT`. `bodywave run DIR/event.toml`
then fetches the P records from an FDSN service, removes the instrument
response, computes the Green's functions, inverts for the subevents and draws
the solution and the waveform fits. It prints the solution, its distance from
the catalogue solution, and the papers to cite. The solution is also written
as JSON and QuakeML.

`prep` screens the stations. It skips a station whose P window has a
signal-to-noise ratio below `p.min_snr` (3 by default), and any station named
in `[stations] exclude`.

Each stage gives the same numbers as the original 2003 Fortran programs. The
tests build those programs with gfortran and compare the outputs.

Known problems: only the point-source chain is ported. The multi-window
programs (inversion2, inversion3, mom3) are not, so there is no slip model
yet. The macOS binaries are not signed; the README says how to clear the
quarantine flag.

Report problems at https://github.com/totallynotdavid/bodywave/issues.
