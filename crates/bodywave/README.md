# bodywave

[![crates.io](https://img.shields.io/crates/v/bodywave.svg)](https://crates.io/crates/bodywave)
[![docs.rs](https://img.shields.io/docsrs/bodywave)](https://docs.rs/bodywave)

The `bodywave` command inverts teleseismic body waves for earthquake sources
with the Kikuchi-Kanamori method, and this crate is both the command and the
library it is built on. Give it a USGS event id. It downloads the P records,
and the SH records too for events shallower than 70 km, from FDSN services
and removes the instrument response. It then computes Green's functions in a
layered structure, inverts for the source and draws the solution with its
waveform fits. Each stage gives the same numbers as the original Fortran
programs.

The manual, worked events and benchmarks are at
<https://bodywave.rising.sh> and in the
[repository](https://github.com/risinghq/bodywave).

## Command

```bash
cargo binstall bodywave   # a prebuilt binary from the GitHub release
cargo install bodywave    # built from source
```

```bash
bodywave search --near -16.1,-74.7 -m 7   # M7 events within 5 degrees, newest first
bodywave new us2000cjfy                   # writes us2000cjfy/event.toml
bodywave run us2000cjfy                   # fetch, invert, draw
```

`run` prints the solution, its distance from the USGS moment tensor, and the
papers to cite. It writes the solution as JSON and QuakeML beside the
figures.

## Library

Turn off the default `cli` feature to link the library without the command's
dependencies:

```toml
[dependencies]
bodywave = { version = "0.0.4", default-features = false }
```

Invert an event whose records `bodywave run` has already converted into
`fort.1`:

```rust,no_run
use std::fs;

use bodywave::event::{self, Config};
use bodywave::formats::waveforms;
use bodywave::pipeline;

let read = |file: &str| fs::read_to_string(format!("events/yauca-2013/{file}"));
let config = Config::parse(&read("event.toml")?)?;
let structure = event::structure(&read("structure.toml")?)?;
let records = waveforms::parse(&read("fort.1")?)?;

let subevents = pipeline::subevents(&config, &structure, &records, &mut |_| {})?;
println!("Mw {:.2}", subevents.solution.magnitude);
# Ok::<(), Box<dyn std::error::Error>>(())
```

`pipeline` runs an event file the way `bodywave run` does, without writing a
file: it returns the outputs and figures for the caller to write or show.

- `pipeline`: the chain an event file asks for, from records to solutions,
  figures and output files.
- `event`: the event file and the files beside it.
- `green`, `inversion` and `slip`: the Green's functions, the subevent
  inversion and the slip inversion.
- `prep` and `fetch`: raw records into `fort.1` station blocks, and the FDSN
  requests that collect them.
- `formats`: the Kikuchi-Kanamori text files, read and written as the Fortran
  programs do.
- `structures`: the built-in CRUST1.0, ak135 and PREM structures.
- `plot` and `export`: the figures as SVG, and the solution as JSON and
  QuakeML.

## Features

- `cli` (default): the `bodywave` command. It turns on `net`.
- `net`: the catalogue, station and record requests and the EarthScope login,
  in the `net` module. A wasm build has no login. Without the feature the
  library does no network I/O.

## Citing

```text
Duran, D. (2026). Bodywave: Teleseismic Body-Wave Inversion for Earthquake
Sources (Version 0.0.4) [Computer software].
https://doi.org/10.5281/zenodo.24797124
```

Cite the Kikuchi-Kanamori papers too; `bodywave run` prints them and
`bodywave::run::METHOD` lists them.
