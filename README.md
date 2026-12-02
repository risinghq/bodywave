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

Three worked events are included: the M7.1–7.2 thrusts off Atiquipa,
Arequipa, Peru, in 2013, 2018 and 2024. Each is inverted under four velocity
structures, and [docs/results.md](docs/results.md) gives the solutions.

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

`bodywave new` writes the event file from a USGS event id or an IGP
ACELDAT-PERU report:

```bash
bodywave new us2000cjfy atiquipa-2018         # event.toml and structure.toml, CRUST1.0 at the epicentre
bodywave run atiquipa-2018/event.toml         # the whole chain
```

`bodywave run` fetches the records, builds the Green's functions, inverts and
draws the figures. It ends with the solution, its distance from the
catalogue's, and the papers to cite. Each stage also runs on its own:

```bash
bodywave fetch events/yauca-2013/event.toml   # FDSN stations and records
bodywave prep events/yauca-2013/event.toml    # fort.1
bodywave green events/yauca-2013/event.toml   # fort.3
bodywave invert events/yauca-2013/event.toml  # fort.16, solution.json, solution.xml and fort.4
bodywave plot events/yauca-2013/event.toml    # solution.svg and waveforms.svg
bodywave slip events/yauca-2013/event.toml    # slip.svg: slip on a fault plane
bodywave sweep events/yauca-2013/event.toml structures/*.toml  # one run per structure
```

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
above. `mise run results` runs fetch, prep and sweep for the three events.

- `src/`: the `bodywave` crate.
- `events/`: event files, one directory per event.
- `structures/`: velocity structures for `bodywave green` and `bodywave sweep`.
- `data/crust1.0/`: the CRUST1.0 model, which `bodywave new` reads.
- `reference/`: the Kikuchi-Kanamori Fortran 77 programs, example inputs and
  golden outputs.

The code map is in [docs/architecture.md](docs/architecture.md). The reference
build, the program chains and the file formats are in
[docs/reference.md](docs/reference.md).

## Licence

bodywave is licensed under the Apache License 2.0; see [LICENSE](LICENSE).
`reference/` holds the Kikuchi-Kanamori package, which its manual says may be
freely copied; the licence covers only `reference/subroutine/sub.solvers.f`
there, which bodywave wrote.
