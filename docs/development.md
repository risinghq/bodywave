# Development

```bash
mise install
mise run check
```

`mise install` pins Rust and Bun. `mise run check` lints the workspace and
runs the tests. The parity tests need gfortran and make: they build the
reference programs and run them on files the Rust writers produced.
`cargo run --` stands in for `bodywave` in the manual's commands.
`mise run results` fetches and runs the six worked events and sweeps the
Atiquipa ones.

- `crates/bodywave/`: the one published crate. Its library holds the
  inversion, the file formats, the structures and, behind the `net` feature,
  the requests to the data centres. `src/bin/bodywave/` is the command,
  behind the default `cli` feature. `cargo install bodywave`,
  `cargo binstall bodywave` and `pip install bodywave` give the command.
  - `data/`: what the library embeds: the CRUST1.0 model in `crust1.0/`, the
    built-in structures in `structures/` and the Jeffreys-Bullen tables in
    `jb/`, a copy of the reference ones that a test keeps identical.
  - `examples/`: `denali.rs` times the Rust against the Fortran and `slip.rs`
    the slip search; see [benchmarks.md](benchmarks.md).
- `apps/viewer/`: the desktop viewer, a separate cargo workspace on zed's
  GPUI. It is not published.
- `apps/site/`: the static site at <https://bodywave.rising.sh>, in Solid and
  Vite. It is not published.
- `events/`: the worked events, one directory per event. Each holds its
  `event.toml`; the CLI writes its records and results beside it.
- `catalogue/`: the large earthquakes since 2000 that the site shows, laid out
  the same way, with the settings `bodywave new` wrote. `usgs.json` gives the
  USGS id and magnitude of every event here and in `events/`.
- `structures/`: velocity structure files that event files and
  `bodywave sweep` name by path.
- `reference/`: the Kikuchi-Kanamori Fortran 77 programs, example inputs and
  golden outputs.

`mise run viewer` opens the viewer on `events/`. Its first build compiles
GPUI and takes several minutes. On Linux it needs the fontconfig, freetype,
wayland, x11-xcb and xkbcommon-x11 development packages. `mise run
lint-viewer` checks it; `mise run check` leaves it out.

`mise run site` builds the [site](site.md) into `apps/site/dist`,
`mise run site-dev` serves it with live reload, and `mise run lint-site`
type-checks it. The build reads each event's outputs, so run the events first.
A folder with an `event.toml` and no `solution.json`, or with no line in
`catalogue/usgs.json`, fails the build. `lint-site` needs no outputs.

A push to master that touches the code, the site or the events runs
[deploy.yml](../.github/workflows/deploy.yml). It fetches each event's
records, runs each event, builds the site and uploads it to the `bodywave`
Worker.

A fork that deploys its own site:

1. Creates a Cloudflare API token from the "Edit Cloudflare Workers" template,
   and saves it and the account id as the repository secrets
   `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID`.
2. Puts its own host in `routes` in
   [wrangler.jsonc](../apps/site/wrangler.jsonc). Its domain has to be an active
   Cloudflare zone of yours.
3. [Registers its own EarthScope clients](site.md#signing-in-on-your-own-site).
   Without them its sign-in does not work.

[architecture.md](architecture.md) maps the library and the command,
[viewer.md](viewer.md) and [site.md](site.md) the apps.
[reference.md](reference.md) gives the reference build, the program chains and
the file formats.

## Release

A tag `vX.Y.Z` runs [release.yml](../.github/workflows/release.yml). The tag,
the first line of [release-notes.md](../.github/release-notes.md),
`CITATION.cff`, `apps/viewer/Cargo.toml` and the citations in `README.md`
and `crates/bodywave/README.md` must match the version in `Cargo.toml`,
and `date-released` in `CITATION.cff` gives the day of the tag. The workflow
then:

- builds the command-line archives and the viewer files for five platforms,
  attests their build provenance, and creates the GitHub release. The viewer
  build first downloads the worked events' records from the site, and fails
  when the site serves an `event.toml` that differs from the one in git;
- builds the wheels and the source distribution and publishes them to PyPI,
  which trusts the workflow's `pypi` environment;
- publishes `bodywave` to crates.io with the `CARGO_REGISTRY_TOKEN` secret
  of its `crates-io` environment.

A pull request that edits the release notes or the workflow runs the same
builds without publishing, and checks that the crate packages with
`cargo publish --dry-run`; so does a manual run of the workflow.

CI runs each check only when its inputs change: `mise run check` for the
workspace, `mise run lint-viewer` for the viewer or the library it links, and
`mise run lint-site` for the site.
