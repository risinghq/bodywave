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

```bash
mise install
mise run check
```

That pins Rust, lints the crate, and runs the tests. The parity tests need
gfortran: they build the reference programs and run them on files the Rust
writers produced.

`bodywave new` writes the event file from a USGS event id or an IGP
ACELDAT-PERU report:

```bash
cargo run -- new us2000cjfy events/atiquipa-2018  # event.toml and structure.toml
cargo run -- run events/atiquipa-2018/event.toml  # the whole chain
```

`bodywave run` fetches the records, builds the Green's functions, inverts and
draws the figures. It ends with the solution, its distance from the
catalogue's, and the papers to cite. Each stage also runs on its own:

```bash
cargo run -- fetch events/yauca-2013/event.toml   # FDSN stations and records
cargo run -- prep events/yauca-2013/event.toml    # fort.1
cargo run -- green events/yauca-2013/event.toml   # fort.3
cargo run -- invert events/yauca-2013/event.toml  # fort.16, solution.json, solution.xml and fort.4
cargo run -- plot events/yauca-2013/event.toml    # solution.svg and waveforms.svg
cargo run -- sweep events/yauca-2013/event.toml structures/*.toml  # one run per structure
```

`mise run results` runs fetch, prep and sweep for the three events.
[docs/events.md](docs/events.md) describes the event file.

- `src/`: the `bodywave` crate.
- `events/`: event files, one directory per event.
- `structures/`: velocity structures for `bodywave green` and `bodywave sweep`.
- `reference/`: the Kikuchi-Kanamori Fortran 77 programs, example inputs and
  golden outputs.

The code map is in [docs/architecture.md](docs/architecture.md). The reference
build, the program chains and the file formats are in
[docs/reference.md](docs/reference.md).
