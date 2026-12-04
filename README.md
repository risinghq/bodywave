# bodywave

[![PyPI](https://img.shields.io/pypi/v/bodywave.svg)](https://pypi.org/project/bodywave/)
[![crates.io](https://img.shields.io/crates/v/bodywave.svg)](https://crates.io/crates/bodywave)
[![docs.rs](https://img.shields.io/docsrs/bodywave)](https://docs.rs/bodywave)
[![DOI](https://zenodo.org/badge/DOI/10.5281/zenodo.24797124.svg)](https://doi.org/10.5281/zenodo.24797124)

[Site](https://bodywave.rising.sh) ·
[Manual](https://github.com/risinghq/bodywave/tree/master/docs) ·
[PyPI](https://pypi.org/project/bodywave/) ·
[crates.io](https://crates.io/crates/bodywave) ·
[Library docs](https://docs.rs/bodywave)

`bodywave` inverts teleseismic body waves for earthquake sources with the
Kikuchi-Kanamori method. You give it a USGS event id. It downloads the P
records, and the SH records too for events shallower than 70 km, from FDSN
services and removes the instrument response. It then computes Green's
functions in a layered structure, inverts for the source and draws the
solution with its waveform fits. It is one binary: you need neither Fortran
nor SAC.

## Install

```bash
uv tool install bodywave
```

`pipx install bodywave` and `pip install bodywave` work too, as do
`cargo binstall bodywave` and `cargo install bodywave`. The
[releases page](https://github.com/risinghq/bodywave/releases) has
archives for Linux, macOS and Windows; the Linux binaries are static. The
macOS binaries are not signed: after a browser download, run
`xattr -d com.apple.quarantine bodywave` before the first run.

The viewer is a desktop app that inverts and draws each event in a folder. It
comes with the worked events, and downloads catalogue events and their
records after an EarthScope sign-in. It is one file that runs without
installing: download it for
[Windows](https://github.com/risinghq/bodywave/releases/latest/download/bodywave-viewer-windows-x86_64.exe),
macOS on
[Apple silicon](https://github.com/risinghq/bodywave/releases/latest/download/bodywave-viewer-macos-arm64.app.tar.gz)
or [Intel](https://github.com/risinghq/bodywave/releases/latest/download/bodywave-viewer-macos-x86_64.app.tar.gz),
or [Linux](https://github.com/risinghq/bodywave/releases/latest/download/bodywave-viewer-linux-x86_64.AppImage).
On Linux, mark the AppImage executable with `chmod +x`. The viewer is not
signed. Windows asks you to confirm with "More info", then "Run anyway". On
macOS, open the app once, then allow it under System Settings, Privacy &
Security, "Open Anyway". At each start the viewer replaces itself with the
latest release, which runs from the next start.

## Use

```bash
bodywave search --near -16.1,-74.7 -m 7   # M7 events within 5 degrees, newest first
bodywave new us2000cjfy                   # writes us2000cjfy/event.toml
bodywave run us2000cjfy                   # fetch, invert, draw
```

`run` prints the solution, its distance from the USGS moment tensor, and the
papers to cite. It writes the solution as JSON and QuakeML beside the
figures.

## Features

- Event files from a USGS event id or an IGP ACELDAT-PERU report, with a
  CRUST1.0 structure at the epicentre.
- Station screening by signal-to-noise ratio.
- A point source as a sequence of subevents, from P and SH records.
- Slip on a finite fault for large shallow events, optionally fitted jointly
  with a tide gauge or DART record.
- `bodywave sweep` repeats an inversion under every built-in velocity
  structure.
- Each stage gives the same numbers as the original Fortran programs; the
  tests check it.

[docs/results.md](docs/results.md) has six worked Peru events, and
[docs/benchmarks.md](docs/benchmarks.md) compares 153 events with the USGS
catalogue.

## Documentation

The manual starts at [docs/readme.md](docs/readme.md).
[docs/development.md](docs/development.md) covers building and testing. The
`bodywave` crate is the command and the library the viewer is built on; its
API is at [docs.rs](https://docs.rs/bodywave).

## Citing

```text
Duran, D. (2026). Bodywave: Teleseismic Body-Wave Inversion for Earthquake
Sources (Version 0.0.4) [Computer software].
https://doi.org/10.5281/zenodo.24797124
```

`bodywave run` prints this with the Kikuchi-Kanamori papers to cite.

bodywave is licensed under the Apache License 2.0; see [LICENSE](LICENSE).
`reference/` holds the Kikuchi-Kanamori package, which its manual says may be
freely copied; the licence covers only `reference/subroutine/sub.solvers.f`
there, which bodywave wrote.
