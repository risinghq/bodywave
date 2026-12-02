# bodywave

`bodywave` inverts teleseismic body waves for earthquake sources with the
Kikuchi-Kanamori method. You describe the event in one TOML file. `bodywave`
downloads the P records from FDSN services, removes the instrument response,
and computes Green's functions in a layered structure. It then inverts the
records for a sequence of subevents and plots the solution with the waveform
fits.

It is one Rust binary. You do not need Fortran or SAC to run it. The tests
build the original Kikuchi-Kanamori Fortran programs and check that each
stage gives the same numbers.

Six worked Peru events are included: the M7.1–7.2 thrusts off Atiquipa in
2013, 2018 and 2024, each inverted under five velocity structures, and
Arequipa 2001 (Mw 8.4), Pisco 2007 (Mw 8.2) and Loreto 2019 (Mw 8.0).
[docs/results.md](docs/results.md) gives the solutions.

## Install

Download the archive for your system from the
[releases page](https://github.com/totallynotdavid/bodywave/releases) and put
`bodywave` on your `PATH`. Each archive also holds the `structures/` folder.
The Linux binaries are static and run on any distribution. On Linux x86-64:

```bash
curl -L https://github.com/totallynotdavid/bodywave/releases/latest/download/bodywave-x86_64-unknown-linux-musl.tar.gz | tar xz
```

The other archives are `bodywave-aarch64-unknown-linux-musl.tar.gz`,
`bodywave-aarch64-apple-darwin.tar.gz` (Apple silicon),
`bodywave-x86_64-apple-darwin.tar.gz` (Intel Mac) and
`bodywave-x86_64-pc-windows-msvc.zip`. The macOS binaries are not signed: if
you downloaded one with a browser, run
`xattr -d com.apple.quarantine bodywave` before the first run.

## Use

`bodywave search` lists catalogue events with a moment tensor. `bodywave new`
writes the event file from a USGS event id or an IGP ACELDAT-PERU report:

```bash
bodywave search --near -16.1,-74.7 -m 7   # M7 and larger within 5 degrees, newest first
bodywave new us2000cjfy   # us2000cjfy/event.toml and structure.toml, CRUST1.0 at the epicentre
cd us2000cjfy
bodywave run              # fetch, invert, draw
bodywave sweep            # the same inversion under every built-in structure
```

`bodywave run` fetches the records, builds the Green's functions, inverts and
draws the figures. It ends with the solution, its distance from the
catalogue's, and the papers to cite. With no argument, a command uses the
`event.toml` in the current directory or the nearest parent; it also takes an
event file or its directory, such as `bodywave run events/yauca-2013`.

[docs/events.md](docs/events.md) describes the event file and
[docs/theory.md](docs/theory.md) the models and equations. The manual's index
is [docs/readme.md](docs/readme.md).

## Develop

```bash
mise install
mise run check
```

That pins Rust, lints the crate, and runs the tests. The parity tests need
gfortran: they build the reference programs and run them on files the Rust
writers produced. `cargo run --` stands in for `bodywave` in the commands
above. `mise run results` fetches and runs the six events and sweeps the
Atiquipa ones.

- `src/`: the `bodywave` crate.
- `events/`: event files, one directory per event.
- `structures/`: velocity structures for event files and `bodywave sweep`.
- `data/crust1.0/`: the CRUST1.0 model, which `bodywave new` reads.
- `reference/`: the Kikuchi-Kanamori Fortran 77 programs, example inputs and
  golden outputs.
- `examples/denali.rs`: times the Rust against the Fortran; see
  [docs/benchmarks.md](docs/benchmarks.md).

The code map is in [docs/architecture.md](docs/architecture.md). The reference
build, the program chains and the file formats are in
[docs/reference.md](docs/reference.md).

## Licence

bodywave is licensed under the Apache License 2.0; see [LICENSE](LICENSE).
`reference/` holds the Kikuchi-Kanamori package, which its manual says may be
freely copied; the licence covers only `reference/subroutine/sub.solvers.f`
there, which bodywave wrote.
