# bodywave

Teleseismic body-wave inversion for earthquake sources, after Kikuchi and
Kanamori. `bodywave` fetches broadband P records from FDSN services, removes
the instrument response, computes Green's functions in layered structures,
and inverts the records for a sequence of subevents. It is a Rust port of the
Kikuchi-Kanamori Fortran 77 programs, and each stage is checked against them
bit for bit.

The repository also holds a study of the three M7.1–7.2 thrusts off Atiquipa,
Arequipa, Peru, in 2013, 2018 and 2024, inverted under four velocity
structures. [docs/results.md](docs/results.md) gives the solutions.

```bash
mise install
mise run check
```

That pins Rust, lints the crate, and runs the tests. The parity tests need
gfortran: they build the reference programs and run them on files the Rust
writers produced.

```bash
cargo run -- fetch events/yauca-2013/event.toml   # FDSN stations and records
cargo run -- prep events/yauca-2013/event.toml    # fort.1
cargo run -- green events/yauca-2013/event.toml   # fort.3
cargo run -- invert events/yauca-2013/event.toml  # fort.16 and fort.4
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
