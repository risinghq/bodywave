# Architecture

bodywave is one published crate, plus two apps outside its workspace:

- `bodywave` in [crates/bodywave/](../crates/bodywave/src/lib.rs): the
  library, and the `bodywave` command in
  [src/bin/bodywave/](../crates/bodywave/src/bin/bodywave/main.rs) behind
  the default `cli` feature. The library's modules replace the Fortran
  tooling in `reference/` one stage at a time, and each stage is checked
  against the golden outputs that [reference.md](reference.md) describes.
- The [viewer](#viewer) in `apps/viewer/`, a cargo workspace of its own.
- The [site](#site) in `apps/site/`, which runs the library in the browser
  through `crates/bodywave-wasm`.

The `fort.N` files are the interface between stages, as they are between the
reference programs. Their types live in [crates/bodywave/src/formats/](../crates/bodywave/src/formats/mod.rs),
so a stage depends on the files it reads and writes, not on another stage.
The files keep their reference names, so a stage's output can be fed to the
Fortran program it replaces. The command,
[src/bin/bodywave/](../crates/bodywave/src/bin/bodywave/main.rs), holds only the command line
([cli.rs](../crates/bodywave/src/bin/bodywave/cli.rs)), one module per command, and the file
I/O ([files.rs](../crates/bodywave/src/bin/bodywave/files.rs)).
[ui.rs](../crates/bodywave/src/bin/bodywave/ui.rs) decides what it prints and to which
stream. Every decision is in the library. The requests to the catalogues and
data centres and the EarthScope login are in [crates/bodywave/src/net/](../crates/bodywave/src/net/mod.rs),
behind the `net` feature, which the command and the viewer turn on. Without
it the library makes no network request.

## Formats

[crates/bodywave/src/formats/](../crates/bodywave/src/formats/mod.rs) reads and writes the two inputs of every
program chain.

- [records.rs](../crates/bodywave/src/formats/records.rs) is Fortran list-directed input. A
  `Records` hands out one `Read` per Fortran `READ` statement. The read pulls
  values across records and drops the rest of the record it stops in. Repeat
  counts (`3*0.0`) and `/` are refused with their line number; no example file
  uses them.
- [waveforms.rs](../crates/bodywave/src/formats/waveforms.rs) is `fort.1`: a title, then per
  station its geometry, a WWSSN or GDSN instrument, and the samples.
- [structure.rs](../crates/bodywave/src/formats/structure.rs) is `fort.2`: a title, the
  attenuation times, and the source, receiver and bounce-point layers. The
  programs read only the first model in the file, and so does `parse`.
- [tsunami.rs](../crates/bodywave/src/formats/tsunami.rs) is the JSON rows a tsunami record
  adds to the slip inversion. They are not a program input of the reference.

A writer emits each real as Rust's shortest round-trip decimal. gfortran reads
it back to the same bits.

## Search and new

`bodywave search` lists catalogue events, and `bodywave new` writes an event
file from one; both are in [catalogue.rs](../crates/bodywave/src/bin/bodywave/catalogue.rs),
which calls `net::search` and `net::new_event`.
[crates/bodywave/src/catalogue/](../crates/bodywave/src/catalogue/mod.rs) builds the requests, reads the
answers and writes the table and the file.

- [usgs.rs](../crates/bodywave/src/catalogue/usgs.rs) reads a USGS FDSN event in GeoJSON: the
  hypocentre and the moment tensor with the highest `preferredWeight`. It also
  finds the USGS event within 120 s and 2° of another catalogue's hypocentre,
  and lists the events with a moment tensor that `search` asks for.
- [igp.rs](../crates/bodywave/src/catalogue/igp.rs) reads the report list behind IGP's
  ACELDAT-PERU page. It gives only a hypocentre, so `new` takes the moment
  tensor from the matching USGS event.
- `catalogue::event_file` scales the fit length, the spans, the grid and `nt`
  from the GCMT half duration of the moment. At M7.1 it gives the worked
  events' values. The grid line follows the strike of the shallower nodal
  plane.

[crates/bodywave/src/structures/](../crates/bodywave/src/structures/mod.rs) holds the built-in structures that
`new -s` writes and `sweep -s` takes by name. `Model::toml` gives a
structure file for an epicentre. ak135 and prem-ocean are the files in
`crates/bodywave/data/structures/`, built in. [crust1.rs](../crates/bodywave/src/structures/crust1.rs) reads the
CRUST1.0 column of the cell holding the epicentre from the gzipped files in
`crates/bodywave/data/crust1.0/`, which are built into the binary, and puts it under the event
file's `elevation`. `new` gets that elevation from GMRT's point service
([gmrt.rs](../crates/bodywave/src/structures/gmrt.rs)), so `run` and `sweep` stay offline.
[mantle.rs](../crates/bodywave/src/structures/mantle.rs) continues a source column through
ak135's mantle when the source lies below the column's half-space.

## Fetch

Every command but `search` and `new` takes an event file, [docs/events.md](events.md), or
its directory; `Target::locate` in [cli.rs](../crates/bodywave/src/bin/bodywave/cli.rs) finds
the nearest `event.toml` when none is given. [crates/bodywave/src/event/](../crates/bodywave/src/event/mod.rs)
parses it into a `Config`, which gives the `Event` and P `Window` that `prep`
in [records.rs](../crates/bodywave/src/bin/bodywave/records.rs) reads.
[crates/bodywave/src/fetch/](../crates/bodywave/src/fetch/mod.rs) builds the requests and reads the answers.

1. `fetch::station_url` asks fdsnws-station for the selected channels within
   the event's distance range, at `level=response`.
2. [stationxml.rs](../crates/bodywave/src/fetch/stationxml.rs) reads each channel's
   coordinates and its first poles-and-zeros stage. A stage written in Hz is
   converted to rad/s. A channel whose response cannot be used keeps the
   reason, and `prep` reports it.
3. `fetch::bulk` writes the fdsnws-dataselect lines. A channel needs its P or SH
   window with 60 s on each side. Channels whose windows start within 60 s of
   each other share a line, because EarthScope answers a few lines that name
   many stations several times sooner than a line for each. `net::records`
   puts 12 lines in a request, because EarthScope answers 504 to one that
   takes it about a minute. A native build has four requests open at once, and
   a browser one.
   When the service is EarthScope's and there is a login,
   [login.rs](../crates/bodywave/src/net/login.rs) adds the access token, which
   [earthscope.rs](../crates/bodywave/src/fetch/earthscope.rs) checks and renews.
4. [miniseed.rs](../crates/bodywave/src/fetch/miniseed.rs) decodes the answer with EarthScope's
   `libmseed` crate into one trace per channel.
5. `fetch::record` joins a channel to its trace and cuts it to the channel's own
   window, so a result does not depend on which channels shared a line. A
   channel with no samples in its window, or with a gap in it, is skipped.

## Prep

[crates/bodywave/src/prep/](../crates/bodywave/src/prep/mod.rs) is `conv.sac.farm`: it turns one record into
one `fort.1` station block. `convert` takes an `Event`, the `Earth` for its
depth, a `Record` that carries its own poles and zeros, and a `Window`. It
returns a `Station` or the `Skip` that names why the record was dropped.

1. [earth.rs](../crates/bodywave/src/prep/earth.rs) reads `jb.ptime`, `jb.stime` and
   `jb.table`; `Tables::jb()` parses the copies built into the binary. `Tables::at(depth)` traces the rays for that depth.
   `Earth::geometry` gives azimuths, distance, slowness and spreading.
   `Earth::travel` gives the P or S onset.
2. `convert` cuts `duration` seconds from `lead` seconds before the onset and
   removes the mean.
3. It divides out the response, band-passes with an eighth-order zero-phase
   filter, and converts to the event's quantity in the frequency domain. The
   FFT and the complex arithmetic, shared with `green`, are in
   [crates/bodywave/src/fft.rs](../crates/bodywave/src/fft.rs).
4. It decimates to the window's interval and normalises by the peak.

`convert` takes a `Motion`: one record, or the records of one sensor summed
with gains after each is deconvolved through its own response. With an
`[sh]` table, `fetch::horizontal_pairs` pairs a sensor's N and E, or 1 and 2,
and `prep::transverse` rotates them to the transverse motion on a channel
ending in T, as `rotSH.f` does. `convert` writes a T channel's S window as SH,
phase 3, with P's slowness times 3^(1/2). An S window on any other channel
stays SV, as `conv.sac.farm` writes it. `Config::phase_weight` scales the SH
records by `sh.weight` in the inversion and the slip.

`convert` differs from `conv.sac.farm` in four places:

- The station's `power` is the number of times the output quantity
  differentiates displacement, which is how `green` reads it. The reference
  writes 1 for velocity and 0 otherwise, so `green` computes displacement
  synthetics for acceleration records.
- Samples keep full precision. The reference prints three decimals.
- An output interval shorter than the record's is refused as
  `Skip::Upsampling`. The reference interpolates.
- Counts without deconvolution (`id = 3`) are not offered.

The reference leaves bad channels to the analyst. `stations` converts every
record, skips one whose `snr` is below the event file's `p.min_snr`
(`Skip::Noise`), then `outliers` drops the bad ones, and returns each
channel's outcome and ratio for `prep` to print. `snr` filters the record
before the window with the window's own filter, so the ratio is measured in
the band the inversion fits. `main` turns a channel `stations.exclude` names
into a skipped record before `stations` sees it. A station whose peak over its spreading factor
is more than `OUTLIER` (5) times the median of its component's stations is
skipped as `Skip::Amplitude`. Yauca's good stations span 0.7 to 1.5 times the
median; IU.RCBR, whose borehole channel drifts with no zero crossing, is 22.

## Green

The Green's functions stage reads `fort.1` and the event file's structure and writes `fort.3`.
[crates/bodywave/src/green/](../crates/bodywave/src/green/mod.rs) is `green` and `green3`. `base` gives the
six base moment-tensor elements per station and source point, for `fort.3`.
`fixed` gives one mechanism, for `fort.33`. Each synthetic is built in the
frequency domain and transformed back with `cfft`:

1. [response.rs](../crates/bodywave/src/green/response.rs) gives Q (`qfm`) and the instrument,
   from poles and zeros (`instg`) or the WWSSN constants (`instw`).
2. [radiation.rs](../crates/bodywave/src/green/radiation.rs) is `radp`: the P, SV and SH
   radiation of a mechanism, up- and down-going.
3. [propagator.rs](../crates/bodywave/src/green/propagator.rs) applies Haskell's layer
   matrices: `refl` and `reflsh` give the source-side up- and down-going
   waves for the depth phases, `cnvr` and `cnvrsh` convert the incident wave
   to ground motion under the receiver, and `refl` gives the PP bounce
   point.
4. `Model::bodyw` combines them as `sub.bodyw.f` does.

The port mirrors gfortran's `-O` arithmetic to reach bit parity: a real
operand in a complex expression is widened to complex first, products and
quotients are full complex operations with Smith's division, and `x**3` is
`(x*x)*x`.

`bodyw` differs from the reference in one place. The reference computes the
P delay `tp` for P and PP only, so an SV synthetic uses the `tp` its previous
call saved (`-fno-automatic`). `bodyw` gives SV its own.

[crates/bodywave/src/formats/greens.rs](../crates/bodywave/src/formats/greens.rs) and
[fixed.rs](../crates/bodywave/src/formats/fixed.rs) are `fort.3` and `fort.33`, gfortran
unformatted files; [unformatted.rs](../crates/bodywave/src/formats/unformatted.rs) reads and
writes their records.

## Inversion

The inversion reads `fort.1`, `fort.3` and the event file's `[inversion]` table
and writes `fort.16`, `solution.json`, `solution.xml` and `fort.4`. `Config::parameters` in
[crates/bodywave/src/event/](../crates/bodywave/src/event/mod.rs) turns the table into the `i_inversion`
[Parameters](../crates/bodywave/src/formats/inversion.rs). It expands the station-code weights
to one per station `green` kept, in `fort.1` order.

[crates/bodywave/src/inversion/](../crates/bodywave/src/inversion/mod.rs) is `inversion`. `invert` runs these
stages:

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

[linalg.rs](../crates/bodywave/src/inversion/linalg.rs) holds the Cholesky inverse, the 3 by 3
eigensolver and the cubic and quadratic solvers. The first two match
`reference/subroutine/sub.solvers.f` bit for bit. [mechanism.rs](../crates/bodywave/src/inversion/mechanism.rs)
holds the determinants, the double-couple constraint `zmom`, and `dcp`, which
splits a tensor into a double couple and its axes.
[crates/bodywave/src/formats/solution.rs](../crates/bodywave/src/formats/solution.rs) writes the `Solution`
as `fort.16` and the summary line, and [plot.rs](../crates/bodywave/src/formats/plot.rs) as
`fort.4`. [fortran.rs](../crates/bodywave/src/formats/fortran.rs)
formats reals and integers as gfortran's `F` and `I` descriptors do.
[crates/bodywave/src/export.rs](../crates/bodywave/src/export.rs) writes the `Solution` as `solution.json`
and as QuakeML 1.2 in `solution.xml`, the `Slip` as `slip.json`, and the fits
of each as `waveforms.json` and `slip-waveforms.json`.
It turns the tensors from the inversion's x north, y east, z down into GCMT's
r up, t south, p east, and places each subevent from its distance and
azimuth on a sphere and its offset along the line of depths.

Fortran `REAL` is `f32`, so the port computes in `f32`. It keeps the
reference's constants, its order of operations, and comparisons that send NaN
down the same branch. The module allows the clippy lints those choices trip.

`invert` differs from the reference where the reference reads past an array
or runs on bad input:

- A phase outside 1 to 4, a first round with no fitting grid point, singular
  normal equations, and a tensor whose eigenvalues do not converge are
  errors. The reference runs on with stale values or pauses.
- An onset that puts a correlation lag outside the record reads 0.
- A source-time flank longer than the record is cut at the record.
- A reference point `k0` outside the line of depths gives zero weights for
  the standard deviation.
- There are no array limits. The reference holds 1024 samples, 11 grid points
  and 11 depths, 50 subevents and 40 stations.
- The reference calls `dcp` at every improved grid point and discards the
  result. `invert` calls it once per subevent.

## Slip

The slip inversion reads `fort.1`, the structure file and the event file's
`[slip]` table and writes `fort.24`, `fort.37` and two figures.
`Config::slip` in
[crates/bodywave/src/event/](../crates/bodywave/src/event/mod.rs) turns the table into the `i_mom3`
[Parameters](../crates/bodywave/src/formats/slip.rs), with one weight per `fort.1` record.

[crates/bodywave/src/slip/](../crates/bodywave/src/slip/mod.rs) is `mom3`. `invert` runs these stages:

1. `grid` lays out the subevents: each cell, slip direction and time window,
   timed by the rupture front from the hypocentre cell.
2. `record` computes each weighted station's synthetic for a unit subevent
   with `green`'s `Model`, once per row of cells and slip direction, and the
   lag of each subevent.
3. The data rows hold each subevent's synthetic at its lag.
   [roughness.rs](../crates/bodywave/src/slip/roughness.rs) gives the smoothing rows: one
   Laplacian row per subevent across the cells, scaled by `smoothing`, and,
   when `temporal` is above 0, one second-difference row per subevent across
   its time windows. A free edge mirrors the cell instead of counting zero
   slip past it.
4. [nnls.rs](../crates/bodywave/src/slip/nnls.rs) solves the system for nonnegative moments,
   with the same operations as `fnnls` in
   `reference/subroutine/sub.solvers.f`.
5. `cells` sums each cell's subevents and divides by the cell area and the
   rigidity for the slip, and `fitted` gives each station's synthetic and
   residual.

An event file's `[tsunami]` table sets `Parameters.tsunami`, the rows of
[formats/tsunami.rs](../crates/bodywave/src/formats/tsunami.rs) and their weight.
`Config::tsunami` reads the file beside the event file. `system` adds the
record's samples below the station rows, each subevent's column taken from
its cell's rake 0 and rake 90 rows, and `solve` reports the record's fit in
`Slip.tsunami`. The plane and grid must match the rows'.

The rigidity is that of the source layer at `h0`, from `Model`. The Green's
functions radiate from that layer, so the moment and the slip rest on one
medium. `mom3` leaves slip to `gr3`.

`search` builds the data rows and their normal equations once, then solves
with each trial pair of weights. [abic.rs](../crates/bodywave/src/slip/abic.rs) scores each
solution from the residual and the log determinants of the prior
`P = βs²DsᵀDs + βt²DtᵀDt` and of `GᵀG + P`. Coordinate descent finds the
pair: it scans the spatial weight, then the temporal, and repeats until
neither moves, caching each pair's ABIC. Each scan solves its pairs in order,
each starting from the previous active set, while the other threads compute
the pairs' log determinants, which need no solution. The command runs
`search` when the `[slip]` table leaves out either weight.

`forward` runs the first two stages and writes the synthetics of given
moments, one per subevent of `grid`, into a copy of the waveforms.
[crates/bodywave/tests/slip.rs](../crates/bodywave/tests/slip.rs) inverts a checkerboard made this way to test
what the Peru stations resolve.

[crates/bodywave/src/formats/slip.rs](../crates/bodywave/src/formats/slip.rs) reads and writes `i_mom3` and
writes the `fort.24` record, the `fort.37` report and the summary.
[crates/bodywave/src/slip/nnls.rs](../crates/bodywave/src/slip/nnls.rs) solves the nonnegative least squares
on the normal equations in `f64`, adding the smoothing as `βs² DsᵀDs + βt²
DtᵀDt` and updating the Cholesky factor of the passive columns as they enter
and leave. It builds `GᵀG` once, its rows split across threads. [crates/bodywave/tests/slip.rs](../crates/bodywave/tests/slip.rs) matches the Peru golden byte
for byte and the reference program on WWSSN, SV and horizontal records, a station past its
record, mismatched sample intervals and grids from one cell up.

`invert` differs from the reference in its limits. A grid or window with no
cell, sample or window, a sample interval, cell size or rupture velocity that
is not positive, and an `nt` that is not a power of two are errors. There are
no array limits, and a solver that does not converge is an error where the
reference stops.

## Plot

The plot stage reads `fort.4` into a [Plot](../crates/bodywave/src/formats/plot.rs) and draws it as
two SVG files. It replaces `graphics`, which writes PostScript.
[crates/bodywave/src/plot/mod.rs](../crates/bodywave/src/plot/mod.rs) lays out each figure as a
[Figure](../crates/bodywave/src/plot/figure.rs): a page size and a list of marks in pixels
(polylines, polygons, circles, rectangles with a hover tip, beachball bands
clipped to a circle, and horizontal text). [svg.rs](../crates/bodywave/src/plot/svg.rs) writes
a figure as SVG; there is no drawing crate. Text never rotates, so any
renderer that fills paths and lays out a line of text can draw a figure.

[sphere.rs](../crates/bodywave/src/plot/sphere.rs) holds the focal sphere in the reference's
frame: x north, y east, z down, on a lower-hemisphere equal-area net. A ball
fills where the tensor's P amplitude `dᵀMd` is positive, row by row, and draws
the nodal planes from strike, dip and slip with Aki and Richards' normal and
slip vectors. Stations sit at their azimuth and the takeoff angle
`asin(p v)`, where `fort.4` stores the slowness times the source velocity. [crates/bodywave/tests/plot.rs](../crates/bodywave/tests/plot.rs) checks on the
Denali `fort.4` that each nodal plane lies where its tensor radiates nothing
and that the T axis is compressional.

[slip.rs](../crates/bodywave/src/plot/slip.rs) draws the slip inversion's figures in place of
`gr3`: the moment rate from `Slip::moment_rate`, the cells
coloured by slip, and the fits through the same `fits` as `waveforms.svg`.
`Trace::from(&Fit)` turns a slip fit into the waveform figure's trace.
[crates/bodywave/tests/slip.rs](../crates/bodywave/tests/slip.rs) reads each cell's slip back from the SVG
and checks it against the moment, the area and the layer rigidity.

## Run

[crates/bodywave/src/pipeline.rs](../crates/bodywave/src/pipeline.rs) holds the chain every frontend runs, and
does no I/O. `waveforms` converts the records' bytes, `subevents` runs green
and invert, and `slip` runs the slip inversion or the weight search. Each
reports a `Progress` to a callback as its steps start and end. The figures
come back as `Named` figures for a window, and the files as `Output`s, each a
path among the event's `Files` and its bytes, for the caller to write.

`bodywave run` ([run.rs](../crates/bodywave/src/bin/bodywave/run.rs)) runs each stage the event file
asks for. `records` fetches the records unless they are on disk and converts
them into `fort.1`, or takes an existing `fort.1` when there are no records.
`subevents` runs the pipeline's green and invert and writes its outputs when
there is an `[inversion]` table, and `fault_slip` runs when there is a `[slip]`
table. `bodywave sweep` runs the same `subevents` once per structure.
`bodywave fetch` calls only the fetch stage. `Progress` and `Steps` in
[ui.rs](../crates/bodywave/src/bin/bodywave/ui.rs) show a spinner while a step runs and print
each step's time.
[crates/bodywave/src/run.rs](../crates/bodywave/src/run.rs) writes the closing summary: the solution, the
moment ratio and Kagan angle against `[catalogue]`, and the citations from
`run::SOFTWARE`, `run::METHOD` and the structure file.

## Viewer

[apps/viewer/](../apps/viewer) is a GPUI app in its own cargo workspace, so
the crate never builds zed. It links the library without the `cli`
feature. It reads the folder it is given, or `bodywave/events` in the
user's data folder, lists each directory under it that holds an `event.toml`,
and runs the selected event's inversions without writing to its folder.
[job.rs](../apps/viewer/src/job.rs) converts the raw records beside the
event file into waveforms, or reads `fort.1` when there are none, then runs
the subevent and slip inversions through the same pipeline as
`bodywave run`. Each stage runs on GPUI's background pool and appends its
figures as it finishes. The viewer lays the waveform fits out in two columns,
where the files `bodywave run` writes stack `plot::ROWS` stations to a column.
The event page lists each stage with its mark until the first figure arrives,
and again when a stage fails. It shows one figure at a time behind a segmented control.
[paint.rs](../apps/viewer/src/paint.rs) draws a [Figure](../crates/bodywave/src/plot/figure.rs)
with GPUI paths, quads and shaped text, scaled to the column width, so the
viewer and the SVG files show the same marks. It leaves out the figure's title
band (`Figure::title`), because the page header already names the event.

[source.rs](../apps/viewer/src/source.rs) lists the event folders with each event
file's title, origin, depth and catalogue magnitude, which the sidebar and the
event page show. `job::read` reads an event's files from disk.
[ui.rs](../apps/viewer/src/ui.rs) holds the palette and the controls the pages
share: buttons in three weights, cards, chips for a preset, the segmented
control, the step marks, and the notice strip that reports work in progress,
completion and errors.

The viewer carries the worked events. [build.rs](../apps/viewer/build.rs) packs
each folder in `events/` with its records and structure into a gzipped tar
that the executable embeds. The records are not in git, so a local build
leaves out an event without them, and the release workflow downloads them
from the site and sets `BODYWAVE_BUNDLE=all`, which fails the build instead.
At its first run on the default folder the viewer unpacks them there.

The "Add events" page, [add.rs](../apps/viewer/src/add.rs), writes new event
folders. It has one card per source: the worked events, which
[get.rs](../apps/viewer/src/get.rs) unpacks again into a folder that lacks them,
and the USGS catalogue, which lists a search's events in a table. get.rs writes a catalogue event with `net::new_event`,
`net::stations` and `net::records`, as `bodywave new` and `bodywave fetch` do.
Each event file is written last, so a cut download or unpack leaves no folder
the viewer lists. The sidebar's footer signs in to EarthScope with
`net::login`, which only raises the download limit; it also changes the folder and opens
the About window ([about.rs](../apps/viewer/src/about.rs)), which floats apart from
the main window.

The sidebar filters the event list by title or origin as the user types;
Ctrl+F (Cmd+F on macOS) focuses the filter, Escape clears it, and Enter opens
the first match. The window title names the page and the product.

[update.rs](../apps/viewer/src/update.rs) keeps a release build current. At launch
it reads the latest GitHub release, and when that release is newer it downloads
this platform's file, checks it against the SHA-256 the release gives, and
moves it in place of the file the viewer runs from. A toast in the corner of
the page shows the download and then offers a restart into the new version.
The first run of a newer version, which `update::marker` records, shows a
toast that links to its release notes.

## Site

[apps/site/](../apps/site) is a static Solid app. It runs an inversion in the
browser and shows two sets of events run ahead of time: the worked events in
`events/`, tuned by hand, and the large earthquakes since 2000 in `catalogue/`,
run with the settings `bodywave new` writes. `catalogue/usgs.json` gives the
USGS id and magnitude of every event in both.

`catalogue/` holds the earthquakes USGS lists at 7.8 and over. It leaves out
the worked ones, and those whose solution has a variance above 0.85: there the
model explains too little of the records, often because a larger earthquake was
still shaking the stations.

[router.ts](../apps/site/src/router.ts) maps these routes:

- `/` is the front page: "Find an earthquake". It opens on the past year's
  earthquakes of magnitude 7 and over, from `/recent.json`. The form searches
  the USGS catalogue from the browser. A result opens at `/NAME` when the site
  holds that event, else at `/run/:id`. The large earthquakes are listed below,
  with our magnitude beside the USGS one. `/run` is the same page, kept because
  it is the EarthScope redirect address.
- `/run/:id` prepares that event and offers one button, "Analyse this
  earthquake". The crust model and the event file sit under "Advanced". It has
  its own URL, so a link shares the run.
- `/NAME` shows one event of either set. A list gives its magnitude, depth, moment,
  variance, mechanism and crust structure. The slip figure follows, with a note
  on how to read it. The moment tensor and stations, the waveform fit, a short
  list of terms and the files are closed sections. A copy-command block shows
  how to run it locally, and links lead to the previous and next event of its
  set. The page says when an event was not tuned by hand.

A sidebar lists the worked events. On a phone a select takes its place.

[server/index.ts](../apps/site/server/index.ts) is the Worker script that
answers `/recent.json`. It keeps the USGS answer for an hour, so visits to the
front page do not reach USGS. Every other path is a static file.

A run happens in a Web Worker ([worker.ts](../apps/site/src/worker.ts)), which
loads the wasm build of the library from `crates/bodywave-wasm`. The wasm
`invert(event, structure, report)` calls `report` as each stage starts and
ends: `stations`, `records`, `waveforms`, `green` and `invert`.
[engine.ts](../apps/site/src/engine.ts) passes those messages to the page, and
[pages/run.tsx](../apps/site/src/pages/run.tsx) shows them as a stage list.
When a run ends, the page shows the result and a "Next" block with the
`bodywave run <id>` command and a link to the viewer releases.

[errors.ts](../apps/site/src/errors.ts) turns an engine error into a plain
message and keeps the original text under "Details". It knows EarthScope's
daily limit for downloads without a login, an EarthScope refusal, a USGS id
with no event, and a failed network request.

[figures/](../apps/site/src/figures) draws every figure from the JSON files,
at the width of the page: the slip map, the moment rate, the subevents along
the fault, the station map, the beach balls and the waveform fits. A run in the
browser draws its result with the same components. The crate's SVGs stay as
downloads.

[events.ts](../apps/site/events.ts) is a Vite plugin: at build time it copies
the files of both sets into the build under `/events/NAME/`, and gives the
pages each event's name, magnitude and file list as the `virtual:events`
module. `/events.json` lists the worked events only, for viewers up to 0.0.4.
An event's page fetches its `solution.json` and `slip.json`, and
`waveforms.json` or `slip-waveforms.json` when the reader opens the fits.

The deploy runs every event with the current library. It keeps the outputs in
the Actions cache, so a change to the site alone does not run them again.

## Sweep

`bodywave sweep` ([sweep.rs](../crates/bodywave/src/bin/bodywave/sweep.rs)) gets `fort.1` through `records` once and runs
the Green's functions, the inversion and the figures for each structure, a
file or a built-in name, or every built-in one when none is given.
`Files::under` in [crates/bodywave/src/event/files.rs](../crates/bodywave/src/event/files.rs) moves the outputs into a
directory per structure. [crates/bodywave/src/compare.rs](../crates/bodywave/src/compare.rs) gives Kagan's
angle between the total and the event file's `[catalogue]` double couple,
from the T, P and B axes of each, and the Hanks-Kanamori magnitude. `Row` in
[crates/bodywave/src/sweep.rs](../crates/bodywave/src/sweep.rs) holds one structure's result and prints it
both as the table line and as a `sweep.csv` row.

## Parity

[crates/bodywave/tests/parity.rs](../crates/bodywave/tests/parity.rs) parses the four example inputs, writes
them back with the Rust writers, and runs
[reference/regenerate-golden](../reference/regenerate-golden) on the result.
Every output file must equal its golden byte for byte. A change of 0.01 km/s in
one layer velocity changes all nine Denali outputs, so a writer that loses
precision fails the test.

[crates/bodywave/tests/prep.rs](../crates/bodywave/tests/prep.rs) builds a copy of `conv.sac.farm` whose
`fort.22` formats print nine significant digits, enough to identify an `f32`.
It writes six synthetic SAC records and a station inside 30 degrees, runs
the copy and `convert` on them for three output quantities and depths, and
requires every value to be equal. A one-ulp change in pi fails it.

[crates/bodywave/tests/green.rs](../crates/bodywave/tests/green.rs) requires `base` on the Denali example
and `fixed` on the Peru example to write the golden `fort.3` and `fort.33`
byte for byte. The goldens hold only P vertical and SH records on GDSN
instruments without poles, so the test also builds `green` with an SV `tp`
patched in. It runs that build on Denali stations rewritten to SV, PP,
horizontal components, WWSSN and poles and zeros, over four depths, under two
structures. Every sample must match.

[crates/bodywave/tests/inversion.rs](../crates/bodywave/tests/inversion.rs) requires `invert` on the Denali
example to write the golden `fort.16`, `fort.4` and summary line byte for
byte. The golden runs one basis, one time function and one depth, so the test
also builds the reference `inversion` and runs both on Denali over six cases.
The cases cover every basis and time function, points and lines, one and three
depths, one to thirteen subevents, and stations left out by weight 0.
