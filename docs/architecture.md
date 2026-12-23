# Architecture

bodywave is one published crate and two apps outside its workspace:

- `bodywave` in [crates/bodywave/](../crates/bodywave/src/lib.rs): the
  library, and the `bodywave` command behind the default `cli` feature.
- The [viewer](viewer.md) in `apps/viewer/`, a cargo workspace of its own.
- The [site](site.md) in `apps/site/`, which runs the library in the browser
  through `crates/bodywave-wasm`.

The library's modules replace the Fortran programs in `reference/` one stage
at a time. Each stage is [checked](reference.md#parity-tests) against those
programs. The `fort.N` files are the interface between stages, as they are
between the programs, and keep their names, so a stage's output can be fed to
the Fortran program it replaces. Their types live in `formats/`, so a stage
depends on the files it reads and writes, not on another stage.

Every decision is in the library. The command,
[src/bin/bodywave/](../crates/bodywave/src/bin/bodywave/main.rs), holds the
rest:

- [cli.rs](../crates/bodywave/src/bin/bodywave/cli.rs) is the command line.
  `Target::locate` finds the event file, or the nearest `event.toml` when none
  is given.
- [files.rs](../crates/bodywave/src/bin/bodywave/files.rs) is the file I/O.
- [ui.rs](../crates/bodywave/src/bin/bodywave/ui.rs) decides what is printed
  and to which stream.
- Each command has a module of its own.

The requests to the catalogues and data centres and the EarthScope login are
in [net/](../crates/bodywave/src/net/mod.rs), behind the `net` feature, which
the command and the viewer turn on. Without it the library makes no network
request.

The stages below are in the order a run takes them.

## Formats

[formats/](../crates/bodywave/src/formats/mod.rs) reads and writes the files of
the program chains. The inputs are:

- [records.rs](../crates/bodywave/src/formats/records.rs): Fortran
  list-directed input. A `Records` hands out one `Read` per Fortran `READ`
  statement. The read pulls values across records and drops the rest of the
  record it stops in. Repeat counts (`3*0.0`) and `/` are refused with their
  line number; no example file uses them.
- [waveforms.rs](../crates/bodywave/src/formats/waveforms.rs): `fort.1`, a
  title, then per station its geometry, a WWSSN or GDSN instrument, and the
  samples.
- [structure.rs](../crates/bodywave/src/formats/structure.rs): `fort.2`, a
  title, the attenuation times, and the source, receiver and bounce-point
  layers. The programs read only the first model in the file, and so does
  `parse`.
- [inversion.rs](../crates/bodywave/src/formats/inversion.rs) and
  [slip.rs](../crates/bodywave/src/formats/slip.rs): the parameters of
  `i_inversion` and `i_mom3`. `slip.rs` also writes `fort.24`, `fort.37` and
  the slip summary.
- [tsunami.rs](../crates/bodywave/src/formats/tsunami.rs): the JSON rows a
  tsunami record adds to the slip inversion. The reference has no such input.

The results are:

- [greens.rs](../crates/bodywave/src/formats/greens.rs) and
  [fixed.rs](../crates/bodywave/src/formats/fixed.rs): `fort.3` and `fort.33`,
  gfortran unformatted files whose records
  [unformatted.rs](../crates/bodywave/src/formats/unformatted.rs) reads and
  writes.
- [solution.rs](../crates/bodywave/src/formats/solution.rs): `fort.16` and the
  summary line.
- [plot.rs](../crates/bodywave/src/formats/plot.rs): `fort.4`.

A writer of an input emits each real as Rust's shortest round-trip decimal,
which gfortran reads back to the same bits. The results are printed by
[fortran.rs](../crates/bodywave/src/formats/fortran.rs), as gfortran's `F` and
`I` descriptors do.

[export.rs](../crates/bodywave/src/export.rs) writes the JSON and QuakeML
[outputs](outputs.md). It turns the tensors from the inversion's x north,
y east, z down into GCMT's r up, t south, p east. It places each subevent on a
sphere from its distance and azimuth, and in depth from its offset along the
line of depths.

## Search and new

`bodywave search` and `bodywave new` are in the command's
[catalogue.rs](../crates/bodywave/src/bin/bodywave/catalogue.rs), which calls
`net::search` and `net::new_event`.
[catalogue/](../crates/bodywave/src/catalogue/mod.rs) builds the requests,
reads the answers and writes the table and the file.

- [usgs.rs](../crates/bodywave/src/catalogue/usgs.rs) reads a USGS FDSN event
  in GeoJSON: the hypocentre and the moment tensor with the highest
  `preferredWeight`. It also finds the USGS event that matches another
  catalogue's hypocentre, and lists the events `search` asks for.
- [igp.rs](../crates/bodywave/src/catalogue/igp.rs) reads the report list
  behind IGP's ACELDAT-PERU page, which gives only a hypocentre.
- `catalogue::event_file` [sizes the fit](new-event.md#how-new-sizes-the-fit)
  from the moment and writes the event file.

[structures/](../crates/bodywave/src/structures/mod.rs) holds the
[built-in structures](events.md#built-in-structures). `Model::toml` gives a
structure file for an epicentre.

- ak135 and prem-ocean are the files in `crates/bodywave/data/structures/`.
- [crust1.rs](../crates/bodywave/src/structures/crust1.rs) reads the CRUST1.0
  column of the epicentre's cell from the gzipped files in
  `crates/bodywave/data/crust1.0/` and puts it under the event file's
  `elevation`.
- [gmrt.rs](../crates/bodywave/src/structures/gmrt.rs) builds the request for
  that elevation. Only `new` makes it, so `sweep` needs no network for a
  structure.
- [mantle.rs](../crates/bodywave/src/structures/mantle.rs) continues a source
  column through ak135's mantle when the source lies below the column's
  half-space.

All the data files are built into the binary.

## Fetch

[event/](../crates/bodywave/src/event/mod.rs) parses the
[event file](events.md) into a `Config`, which gives the `Event` and P
`Window`. [fetch/](../crates/bodywave/src/fetch/mod.rs) builds the requests and
reads the answers.

1. `fetch::station_url` asks fdsnws-station for the selected channels within
   the event's distance range, at `level=response`.
2. [stationxml.rs](../crates/bodywave/src/fetch/stationxml.rs) reads each
   channel's coordinates and its first poles-and-zeros stage. A stage written
   in Hz is converted to rad/s. A channel whose response cannot be used keeps
   the reason, and the conversion reports it.
3. `fetch::bulk` writes the fdsnws-dataselect lines. A channel needs its P or
   SH window with 60 s on each side.
4. `net::records` sends them, with the EarthScope access token its caller
   passes. [earthscope.rs](../crates/bodywave/src/fetch/earthscope.rs) decides
   which hosts are EarthScope's, and no other host gets the token. The command
   and the viewer get it from `net::login::token`, and the site from
   [its sign-in](site.md#earthscope-sign-in).
5. [miniseed.rs](../crates/bodywave/src/fetch/miniseed.rs) decodes the answer
   with EarthScope's `libmseed` crate into one trace per channel.
6. `fetch::record` joins a channel to its trace and cuts it to the channel's
   own window, so a result does not depend on which channels shared a line. A
   channel with no samples in its window, or with a gap in it, is skipped.

EarthScope's service sets the shape of the requests:

- It answers a few lines that name many stations several times sooner than a
  line for each. Channels whose windows start within 60 s of each other share
  a line.
- It answers 504 to a request that takes it about a minute, so a request holds
  12 lines.
- A native build has four requests open at once, and a browser one.

## EarthScope login

[login.rs](../crates/bodywave/src/net/login.rs) signs the command and the
viewer in by device authorization and
[stores the tokens](run.md#earthscope-login). A wasm build leaves it out,
because a browser has no file to keep them in.

EarthScope replaces the refresh token at each renewal. When a replaced one comes
back more than 30 seconds later, it cancels every token of that login. So
`access_token` locks `tokens.lock` while it reads, renews and saves, and reads
the file only once it holds the lock. It gives up on a renewal after ten
seconds, so a stalled connection does not hold the lock. It removes a login only
when the answer's `error` is `invalid_grant`. A login survives every other
answer, and no answer at all.

## Prep

[prep/](../crates/bodywave/src/prep/mod.rs) is `conv.sac.farm`: it turns one
record into one `fort.1` station block. `convert` takes an `Event`, the `Earth`
for its depth, a `Motion` and a `Window`. It returns a `Station` or the `Skip`
that names why the record was dropped.

1. [earth.rs](../crates/bodywave/src/prep/earth.rs) reads the J-B tables
   `jb.ptime`, `jb.stime` and `jb.table`; `Tables::jb()` parses the copies
   built into the binary. `Tables::at(depth)` traces the rays for that depth.
   `Earth::geometry` gives azimuths, distance, slowness and spreading, and
   `Earth::travel` the P or S onset.
2. `convert` cuts `duration` seconds from `lead` seconds before the onset and
   removes the mean.
3. It divides out the response, band-passes with an eighth-order zero-phase
   filter, and converts to the event's quantity in the frequency domain.
   [fft.rs](../crates/bodywave/src/fft.rs) holds the FFT and the complex
   arithmetic, which `green` shares.
4. It decimates to the window's interval and normalises by the peak.

A `Motion` is one record, or the records of one sensor summed with gains after
each is deconvolved through its own response. That is how SH is made:

- `fetch::horizontal_pairs` pairs a sensor's N and E, or 1 and 2.
- `prep::transverse` rotates them to the transverse motion on a channel ending
  in T, as `rotSH.f` does.
- `convert` writes a T channel's S window as SH, phase 3, with P's slowness
  times 3^(1/2). An S window on any other channel stays SV, as `conv.sac.farm`
  writes it.
- `Config::phase_weight` scales the SH records by `sh.weight` in the inversion
  and the slip.

The reference leaves bad channels to the analyst. `stations` converts every
record, applies the [rules for skipping one](run.md#skipped-stations), and
returns each channel's outcome and ratio for the command to print. `snr`
filters the record before the window with the window's own filter, so the ratio
is measured in the band the inversion fits.

`convert` differs from `conv.sac.farm` in four places:

- The station's `power` is the number of times the output quantity
  differentiates displacement, which is how `green` reads it. The reference
  writes 1 for velocity and 0 otherwise, so `green` computes displacement
  synthetics for acceleration records.
- Samples keep full precision. The reference prints three decimals.
- An output interval shorter than the record's is refused as
  `Skip::Upsampling`. The reference interpolates.
- Counts without deconvolution (`id = 3`) are not offered.

## Green

[green/](../crates/bodywave/src/green/mod.rs) is `green` and `green3`. It reads
`fort.1` and the event file's structure. `base` gives the six base
moment-tensor elements per station and source point, for `fort.3`. `fixed`
gives one mechanism, for `fort.33`. Each synthetic is built in the frequency
domain and transformed back with `cfft`:

1. [response.rs](../crates/bodywave/src/green/response.rs) gives Q (`qfm`) and
   the instrument, from poles and zeros (`instg`) or the WWSSN constants
   (`instw`).
2. [radiation.rs](../crates/bodywave/src/green/radiation.rs) is `radp`: the P,
   SV and SH radiation of a mechanism, up- and down-going.
3. [propagator.rs](../crates/bodywave/src/green/propagator.rs) applies
   Haskell's layer matrices. `refl` and `reflsh` give the source-side up- and
   down-going waves for the depth phases, and `refl` the PP bounce point.
   `cnvr` and `cnvrsh` convert the incident wave to ground motion under the
   receiver.
4. `Model::bodyw` combines them as `sub.bodyw.f` does.

The port mirrors gfortran's `-O` arithmetic to reach bit parity: a real
operand in a complex expression is widened to complex first, products and
quotients are full complex operations with Smith's division, and `x**3` is
`(x*x)*x`.

`bodyw` differs from the reference in one place. The reference computes the P
delay `tp` for P and PP only, so an SV synthetic uses the `tp` its previous
call saved (`-fno-automatic`). `bodyw` gives SV its own.

## Inversion

[inversion/](../crates/bodywave/src/inversion/mod.rs) is `inversion`. It reads
`fort.1` and `fort.3`. `Config::parameters` turns the event file's
`[inversion]` table into the `i_inversion` `Parameters`, with the station-code
weights expanded to one per station `green` kept, in `fort.1` order. `invert`
runs these stages:

1. `stime` builds the source time function. `records` convolves it with each
   station's base elements and gives the station's delay at every grid point
   and depth.
2. `spd_inverse` inverts the normal equations at each depth by Cholesky
   factorisation.
3. `search` finds each subevent: the grid point, onset and weights that most
   reduce the residual. With more than one subevent, two more rounds refit
   each one against the records with the others removed.
4. `solution` sums the subevents and gives the standard deviation and the
   moment magnitude.

`forward` gives the records the inversion would read for a set of known
sources, for tests that recover them.

[linalg.rs](../crates/bodywave/src/inversion/linalg.rs) holds the Cholesky
inverse, the 3 by 3 eigensolver and the cubic and quadratic solvers. The first
two match `reference/subroutine/sub.solvers.f` bit for bit.
[mechanism.rs](../crates/bodywave/src/inversion/mechanism.rs) holds the
determinants, the double-couple constraint `zmom`, and `dcp`, which splits a
tensor into a double couple and its axes.

Fortran `REAL` is `f32`, so the port computes in `f32`. It keeps the
reference's constants, its order of operations, and comparisons that send NaN
down the same branch. The module allows the clippy lints those choices trip.

`invert` differs from the reference where the reference reads past an array or
runs on bad input:

- A phase outside 1 to 4, a first round with no fitting grid point, singular
  normal equations, and a tensor whose eigenvalues do not converge are errors.
  The reference runs on with stale values or pauses.
- An onset that puts a correlation lag outside the record reads 0.
- A source-time flank longer than the record is cut at the record.
- A reference point `k0` outside the line of depths gives zero weights for the
  standard deviation.
- There are no array limits. The reference holds 1024 samples, 11 grid points
  and 11 depths, 50 subevents and 40 stations.
- The reference calls `dcp` at every improved grid point and discards the
  result. `invert` calls it once per subevent.

## Slip

[slip/](../crates/bodywave/src/slip/mod.rs) is `mom3`. It reads `fort.1` and the
structure file. `Config::slip` turns the event file's `[slip]` table into the
`i_mom3` `Parameters`, with one weight per `fort.1` record.
[theory.md](theory.md#slip-on-a-fault-plane) gives the equations. `invert` runs
these stages:

1. `grid` lays out the subevents: each cell, slip direction and time window,
   timed by the rupture front from the hypocentre cell.
2. `record` computes each weighted station's synthetic for a unit subevent with
   `green`'s `Model`, once per row of cells and slip direction, and the lag of
   each subevent.
3. `system` stacks the data rows, which hold each subevent's synthetic at its
   lag. [roughness.rs](../crates/bodywave/src/slip/roughness.rs) gives the
   smoothing rows across the cells and, when `temporal` is above 0, across each
   cell's time windows.
4. [nnls.rs](../crates/bodywave/src/slip/nnls.rs) solves for nonnegative
   moments on the normal equations in `f64`, with the same operations as
   `fnnls` in `reference/subroutine/sub.solvers.f`. It builds `GᵀG` once, its
   rows split across threads, and updates the Cholesky factor of the passive
   columns as they enter and leave.
5. `cells` sums each cell's subevents and divides by the cell area and the
   rigidity for the slip, and `fitted` gives each station's synthetic and
   residual. `mom3` leaves slip to `gr3`.

The rigidity is that of the source layer at `h0`, from `Model`. The Green's
functions radiate from that layer, so the moment and the slip rest on one
medium.

`search` runs in place of `invert` when the `[slip]` table leaves out either
weight. [search.rs](../crates/bodywave/src/slip/search.rs) builds the data rows
and their normal equations once, then solves with each trial pair of weights,
and [abic.rs](../crates/bodywave/src/slip/abic.rs) scores each solution. It
scans one weight at a time and caches each pair. A scan solves its pairs in
order, each from the previous active set, while the other threads compute the
pairs' log determinants, which need no solution.

An event file's `[tsunami]` table sets `Parameters.tsunami`, the rows and their
weight, which `Config::tsunami` reads from the file beside the event file.
`system` adds the record's samples below the station rows, and `solve` reports
the record's fit in `Slip.tsunami`. The plane and grid must match the rows'.

`forward` runs the first two stages and writes the synthetics of given moments,
one per subevent of `grid`, into a copy of the waveforms. The resolution test
is built on it.

`invert` differs from the reference in its limits:

- A grid or window with no cell, sample or window is an error. So are a sample
  interval, cell size or rupture velocity that is not positive, and an `nt`
  that is not a power of two.
- A solver that does not converge is an error. The reference stops.
- There are no array limits.

## Plot

[plot/](../crates/bodywave/src/plot/mod.rs) replaces `graphics` and `gr3`, which
write PostScript. It lays out each figure as a
[Figure](../crates/bodywave/src/plot/figure.rs): a page size and a list of marks
in pixels. The marks are polylines, polygons, circles, rectangles with a hover
tip, beachball bands clipped to a circle, and horizontal text. Text never
rotates, so any renderer that fills paths and lays out a line of text can draw
a figure. [svg.rs](../crates/bodywave/src/plot/svg.rs) writes a figure as SVG;
there is no drawing crate.

- The subevent figures come from `fort.4`, read into a
  [Plot](../crates/bodywave/src/formats/plot.rs).
- [slip.rs](../crates/bodywave/src/plot/slip.rs) draws the slip figures: the
  moment rate from `Slip::moment_rate`, the cells coloured by slip, and the
  fits through the same `fits` as `waveforms.svg`.

[sphere.rs](../crates/bodywave/src/plot/sphere.rs) holds the focal sphere in
the reference's frame: x north, y east, z down, on a lower-hemisphere
equal-area net. A ball fills where the tensor's P amplitude `dᵀMd` is positive,
row by row, and draws the nodal planes from strike, dip and slip with Aki and
Richards' normal and slip vectors. Stations sit at their azimuth and the
takeoff angle `asin(p v)`, where `fort.4` stores the slowness times the source
velocity.

## Run

[pipeline.rs](../crates/bodywave/src/pipeline.rs) holds the chain every
frontend runs, and does no I/O:

- `waveforms` converts the records' bytes.
- `subevents` runs green and invert.
- `slip` runs the slip inversion or the weight search.

Each reports a `Progress` to a callback as its steps start and end. The figures
come back as `Named` figures for a window, and the files as `Output`s, each a
path among the event's `Files` and its bytes, for the caller to write.

`bodywave run` ([run.rs](../crates/bodywave/src/bin/bodywave/run.rs)) runs the
stages the event file asks for and writes their outputs.
[records.rs](../crates/bodywave/src/bin/bodywave/records.rs) fetches and
converts the records, or takes an existing `fort.1`. `bodywave fetch` calls
only the fetch stage. `Progress` and `Steps` in `ui.rs` show a spinner while a
step runs and print each step's time.

The library's [run.rs](../crates/bodywave/src/run.rs) writes the closing
summary: the solution, the moment ratio and Kagan angle against `[catalogue]`,
and the citations from `run::SOFTWARE`, `run::METHOD` and the structure file.

## Sweep

`bodywave sweep` ([sweep.rs](../crates/bodywave/src/bin/bodywave/sweep.rs))
gets `fort.1` once and runs `subevents` for each structure. `Files::under` in
[event/files.rs](../crates/bodywave/src/event/files.rs) moves the outputs into a
directory per structure.

[compare.rs](../crates/bodywave/src/compare.rs) gives Kagan's angle between the
total and the catalogue's double couple, from the T, P and B axes of each, and
the Hanks-Kanamori magnitude. `Row` in the library's
[sweep.rs](../crates/bodywave/src/sweep.rs) holds one structure's result and
prints it both as the table line and as a `sweep.csv` row.
