# Development

```bash
mise install
mise run check
```

`mise install` pins Rust. `mise run check` lints the crate and runs the
tests. The parity tests need gfortran: they build the reference programs and
run them on files the Rust writers produced. `cargo run --` stands in for
`bodywave` in the manual's commands. `mise run results` fetches and runs the
six worked events and sweeps the Atiquipa ones.

- `src/`: the `bodywave` crate.
- `events/`: the worked events, one directory per event. Each holds its
  `event.toml`; the CLI writes its records and results beside it.
- `structures/`: velocity structure files that event files and
  `bodywave sweep` name by path.
- `data/`: what the binary embeds: the CRUST1.0 model in `crust1.0/` and
  the built-in structures in `structures/`.
- `reference/`: the Kikuchi-Kanamori Fortran 77 programs, example inputs and
  golden outputs.
- `examples/`: `denali.rs` times the Rust against the Fortran and `slip.rs`
  the slip search; see [benchmarks.md](benchmarks.md).
- `viewer/`: the desktop viewer, a separate cargo workspace on zed's GPUI.

`mise run viewer` opens the viewer on `events/`. Its first build compiles
GPUI and takes several minutes. On Linux it needs the fontconfig, freetype,
wayland, x11-xcb and xkbcommon-x11 development packages. `mise run
lint-viewer` checks it; `mise run check` leaves it out.

`mise run web` builds the viewer for the browser into `viewer/target/site`,
with `structures/` and each folder under `events/` beside it. It needs the
nightly toolchain that task names, with the `rust-src` component and the
`wasm32-unknown-unknown` target. The page uses web workers that share its
memory, so its server must send the headers in
[viewer/web/_headers](../viewer/web/_headers). A push to master that touches
the code or the events runs [deploy.yml](../.github/workflows/deploy.yml),
which fetches each event's records, builds the site and uploads it to the
`bodywave` Worker at <https://bodywave.rising.sh>.

The code map is in [architecture.md](architecture.md). The reference build,
the program chains and the file formats are in [reference.md](reference.md).

## Release

A tag `vX.Y.Z` runs [release.yml](../.github/workflows/release.yml). The tag,
the first line of [release-notes.md](../.github/release-notes.md),
`CITATION.cff` and `viewer/Cargo.toml` must match the version in `Cargo.toml`,
and `date-released` in `CITATION.cff` gives the day of the tag. The workflow
then:

- builds the command-line and viewer archives for five platforms, attests
  their build provenance, and creates the GitHub release;
- builds the wheels and the source distribution and publishes them to PyPI,
  which trusts the workflow's `pypi` environment;
- publishes the crate to crates.io with the `CARGO_REGISTRY_TOKEN` secret of
  its `crates-io` environment.

A pull request runs the same builds without publishing, and checks that the
crate packages with `cargo publish --dry-run`.
