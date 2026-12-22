# Event files

`bodywave search` lists catalogue events to invert:

```bash
bodywave search --near -16.1,-74.7 --radius 8 -m 7 --from 2001 -n 5
```

```text
Id          Origin (UTC)         M         Depth    Fault model  Place
us6000n8tq  2024-06-28 05:36:36  7.2 mww     24 km  yes          10 km WSW of Atiquipa, Peru
us7000hcmn  2022-05-26 12:02:21  7.2 mww    236 km               10 km W of Azángaro, Peru
us1000j96d  2019-03-01 08:50:42  7.0 mww    267 km  yes          22 km NNE of Azángaro, Peru
us1000ggj4  2018-08-24 09:04:08  7.1 mww    630 km               136 km W of Iñapari, Peru
us2000cjfy  2018-01-14 09:18:45  7.1 mww     39 km  yes          37 km W of Atiquipa, Peru
Next: bodywave new us6000n8tq
```

- It asks USGS for events with a moment tensor, newest first, so every row
  has a catalogue solution to compare the inversion with.
- `Fault model` is `yes` when USGS also published a finite-fault model, whose
  plane a `[slip]` table can use and whose slip the inversion can be
  compared with.
- `--from` and `--to` take a year, a date or a UTC time. `--from` defaults
  to 1990-01-01 and `-m` to M6, under which the
  teleseismic P is likely too weak. `-n` caps the rows, 20 by default.
- `--near LAT,LON` keeps the events within `--radius` degrees, 5 by default.

`bodywave new` writes an event file for a catalogue event:

```bash
bodywave new us2000cjfy                           # a USGS event id, into us2000cjfy/
bodywave new igp:2026-0568 events/acari-2026      # an IGP ACELDAT-PERU report
bodywave new igp:20180114_091848 events/old       # a report before 2019, by its UTC time
```

It writes `event.toml` and `structure.toml` into the directory, which defaults
to the event's name with `:` turned into `-`. It will not replace an existing
`event.toml`. `-s` or `--structure` picks the structure, one of
the [built-in structures](#built-in-structures); the default is `crust1`,
CRUST1.0 at the epicentre:

```bash
bodywave new us2000cjfy events/atiquipa-2018 --structure ak135
```

- From USGS it takes the hypocentre, the magnitude and the preferred moment
  tensor. The tensor fills `[catalogue]`.
- From IGP it takes the hypocentre and the magnitude. The moment tensor comes
  from the USGS event within 120 s and 2° of it. When there is none, as for an
  IGP drill, `new` stops with an error. IGP and USGS can differ: for report
  2026-0568 IGP gives M7.2 at 108 km, USGS Mww 6.7 at 70.5 km.
- The fit length, the spans, the grid and `nt` grow with the moment. For a
  hypocentre shallower than 300 km, the subevents' trapezoids together last
  1.5 times the GCMT source duration. Deeper events rupture faster than that
  scaling, so they keep a shorter rise: 2 s for each 15 s of half
  duration. Their fit lasts at least a quarter of the depth in seconds, so
  it holds pP: 150 s at 600 km.
- The grid is a line of points 10 km apart along the strike of the shallower
  nodal plane, with the hypocentre in the middle. With no moment tensor it is
  the hypocentre alone.
- With the hypocentre above 70 km, it adds an [`[sh]`](#sh) table. P alone
  leaves the rake of a shallow source loosely bound.
- From Mw 7.6 with the hypocentre above 70 km, it adds a [`[slip]`](#slip)
  table on the same plane: 13 cells along strike and 5 down dip, sized to a
  2.5 km/s rupture lasting two half durations. The P window grows to cover
  the slip window.
- Under M6 it warns: the teleseismic P is likely too weak to invert.

IGP's API is undocumented and lists reports from 2015. The reports'
accelerograms are local records, so `bodywave` does not use them.

Then run it:

```bash
bodywave run events/atiquipa-2018   # or bodywave run inside that directory
```

Every command takes the event file or its directory. With neither, it uses the
`event.toml` in the current directory or the nearest parent, the way `cargo`
finds `Cargo.toml`. Every other file is read and written beside the event
file. Git tracks only the event file.

`bodywave run` does what the event file asks:

1. It fetches `stations.xml` and `waveforms.mseed` from FDSN, unless they are
   already there. `bodywave fetch` fetches them again, after a change to what
   the event file selects.
2. It converts them into `fort.1`. With no records but a `fort.1`, it uses that
   `fort.1` as it is.
3. With an [`[inversion]`](#inversion) table, it builds the Green's functions
   (`fort.3`), inverts for subevents (`fort.16`, `fort.4`, `solution.json`,
   `solution.xml`, `waveforms.json`) and draws `solution.svg` and
   `waveforms.svg`.
4. With a [`[slip]`](#slip) table, it inverts for slip on one fault plane
   (`fort.24`, `fort.37`, `slip.json`, `slip-waveforms.json`) and draws
   `slip.svg` and `slip-waveforms.svg`.

It ends with a summary:

```text
Mw 7.07, M0 5.09e19 N m, variance 0.4650, 36 stations
Total double couple: strike 161, dip 45, rake 88
USGS Mww: M0 5.90e19 N m, Mw 7.11, 314/39/92, 40 km
Moment ratio 0.86, Kagan angle 31 degrees

Cite:
- Duran, D. (2026). Bodywave: Teleseismic Body-Wave Inversion for Earthquake Sources (Version 0.0.4) ...
- Kikuchi, M. and Kanamori, H. (1991). Inversion of complex body waves - III. ...
- Kikuchi, M. and Kanamori, H. (2003). Note on teleseismic body-wave inversion program. ...
- Kennett, B. L. N., Engdahl, E. R. and Buland, R. (1995). Constraints on seismic velocities ...
```

The citations are bodywave itself, as `CITATION.cff` gives it, the method,
the program as its manual asks, and the structure file's `citations`.

The summary, tables and station lines go to standard output. Notices, the
time of each step, the spinner and errors go to standard error, so
`bodywave run > summary.txt` keeps the results. `-q` drops the station lines
and notices.

The conversion prints one line per channel:

```text
II.ASCN.00.BHZ  skipped: no data returned
II.CMLA.00.BHZ  converted, SNR 10.0
II.EFI.00.BHZ  converted, SNR 51.8
...
IU.RCBR.00.BHZ  skipped: amplitude 22 times the network median
...
34 of 39 channels written to events/yauca-2013/fort.1
```

A station is skipped in three cases:

- Its signal-to-noise ratio is below `p.min_snr`. The ratio is the RMS of the
  filtered P window over the RMS of the same filtered record before it, up to
  `p.duration` seconds of it. `fetch` asks for 60 s more than the window on
  each side. A record with less than 20 s before the window has no ratio and
  is kept.
- Its peak, corrected for geometrical spreading, is more than 5 times the
  median of the stations on its component. P radiation cannot put a working
  channel that far above the rest.
- `stations.exclude` names it.

## Fields

[events/](../events/) holds the three M7.1–7.2 thrusts off Atiquipa:
`yauca-2013`, `yauca-2018` and `yauca-2024`. The 2013 file starts:

```toml
title = "Yauca 2013"
origin = "2013-09-25T16:42:43.5"
latitude = -15.84
longitude = -74.51
depth = 40
elevation = -0.514
structure = "structure.toml"

[p]
lead = 10
duration = 120
dt = 0.5
low = 0.002
high = 1.0
```

| Field | Meaning | Default |
| --- | --- | --- |
| `title` | The `fort.1` title. The programs keep 20 characters. | required |
| `origin` | Origin time, UTC, ISO 8601. | required |
| `latitude`, `longitude` | Epicentre in degrees. | required |
| `depth` | Source depth in km. It selects the J-B travel-time column. | required |
| `elevation` | The land or seafloor surface at the epicentre in km above sea level, from GMRT. `bodywave new` writes it; the built-in `crust1` puts its cell under it. | none: `crust1` keeps CRUST1.0's surface |
| `structure` | The structure file, relative to the event file. `[inversion]` and `[slip]` need it. | none |
| `output` | `displacement`, `velocity` or `acceleration`. | `displacement` |
| `distances` | Epicentral distance range in degrees. | `[30, 90]` |
| `p.lead` | Seconds kept before the P onset. | required |
| `p.duration` | Seconds kept from the window start. | required |
| `p.dt` | Output sample interval in seconds, a whole multiple of the record's. | required |
| `p.low`, `p.high` | Band-pass corners in Hz; 0 leaves that side open. | `0` |
| `p.min_snr` | Skip a station whose signal-to-noise ratio is below this; 0 keeps every station. | `3` |

The `[stations]` table selects the channels, in FDSN query syntax, and the
stations the conversion leaves out:

| Field | Default |
| --- | --- |
| `service` | `https://service.earthscope.org` |
| `networks` | `IU,II` |
| `location` | `00` |
| `channel` | `BHZ` |
| `exclude` | `[]`, a list of `STA` or `NET.STA`, such as `["IU.KIP", "RAR"]` |

`fetch` still downloads an excluded station, so removing it from `exclude`
needs no new fetch.

EarthScope's dataselect answers without an account, up to 1 GiB a day for
each network address ([user limits](https://docs.earthscope.org/user-limits)).
The records of a worked event take under 1 MB. A free account raises the limit
to 1 TiB a day. To use one, log in once:

```sh
bodywave login
```

It prints an address and a code to confirm there, then keeps the login in
`~/.earthscope/default/tokens.json`, the file the EarthScope CLI's `es login`
also writes. The viewer's "Sign in" does the same.

`fetch` sends the token in `EARTHSCOPE_TOKEN` when it is set, and otherwise
the stored login, renewed when it is within five minutes of expiry. Only earthscope.org hosts
get the token.

### SH

An `[sh]` table adds SH records to the inversion and the slip:

```toml
[sh]
lead = 10
duration = 120
low = 0.002
high = 1.0
```

`fetch` then also asks for the horizontals beside each vertical code in
`stations.channel`: `BHN`, `BHE`, `BH1` and `BH2` beside `BHZ`. It cuts every
horizontal around S. The conversion rotates each pair of one sensor, N with E
or 1 with 2, to the transverse motion and writes it as an SH record. A pair
whose sample intervals differ, or whose azimuths are not at right angles, is
skipped. Its line names both channels:

```text
II.AAK.00.BH1+BH2 SH  converted, SNR 18.9
```

| Field | Meaning | Default |
| --- | --- | --- |
| `sh.lead`, `sh.duration`, `sh.low`, `sh.high`, `sh.min_snr` | As for `[p]`, around the S onset. The interval is `p.dt`. | as `[p]` |
| `sh.distances` | Epicentral distance range in degrees. Past about 80° SKS arrives ahead of S. | `[30, 80]` |
| `sh.weight` | Multiplies the weight of every SH record. | `0.15` |

At weight 1 the SH records outweigh P, and as many catalogue mechanisms get
worse as get better. See [benchmarks](benchmarks.md#against-the-usgs-catalogue).

## Green's functions

The Green's functions need a structure file, which is the `fort.2` velocity structure.
The event file names it with a path relative to itself:

```toml
structure = "../../structures/chimbote-1996.toml"
```

Each worked event uses the `structure.toml` beside it, which `bodywave new`
wrote from the built-in [`crust1`](#built-in-structures) under the epicentre's
GMRT surface. On the Atiquipa events it fits within 0.001 of the least mean
residual variance ([results.md](results.md)).

[structures/](../structures/) holds three structure files:

| File | Structure |
| --- | --- |
| `arequipa-2001.toml` | The reference's 2001 Arequipa example: 3 km of water over one 15 km crustal layer. |
| `chimbote-1996.toml` | Jiménez, Calvo and Tavera's (2015) northern Peru structure: 4.2 km of water over five crustal layers, Moho at 54 km. |
| `crust1-atiquipa.toml` | CRUST1.0's cell holding the Atiquipa epicentres at the source, its solid top at sea level, 40 km of crust; ak135 under the receivers. |

### Built-in structures

`bodywave new -s` and `bodywave sweep -s` take these by name:

| Name | Structure |
| --- | --- |
| `crust1` | CRUST1.0 (Laske et al. 2013) in the 1-degree cell holding the epicentre, with its sediment, under GMRT's surface at the epicentre; ak135 under the receivers. |
| `ak135` | ak135's 35 km continental crust at the source and under the receivers ([crates/bodywave/data/structures/ak135.toml](../crates/bodywave/data/structures/ak135.toml)). |
| `prem-ocean` | PREM's crust under 3 km of water at the source, PREM's continental crust under the receivers ([crates/bodywave/data/structures/prem-ocean.toml](../crates/bodywave/data/structures/prem-ocean.toml)). |

`crust1` reads the cell from the CRUST1.0 files in
[crates/bodywave/data/crust1.0/](../crates/bodywave/data/crust1.0/), which are built into the binary. A cell
averages its water and land over a degree, so its surface can sit a kilometre
off the epicentre's. `bodywave new` asks GMRT's point service (Ryan et al.
2009) for the elevation at the epicentre and records it as `elevation`. The
cell then goes under that surface: water fills down to it, and the solid
layers keep their depths below sea level, cut or thickened at the top
([crates/bodywave/src/structures/crust1.rs](../crates/bodywave/src/structures/crust1.rs)). Its depths count
from the top of the column, not from sea level; the comment in the written
file gives the column's top. Without `elevation`, the cell goes in as CRUST1.0
gives it.

Each built-in structure ends its source column in a half-space under the crust.
When the hypocentre lies below that half-space's top, the written source column
continues through ak135's mantle
([crates/bodywave/src/structures/mantle.rs](../crates/bodywave/src/structures/mantle.rs)). The half-space is
replaced with one layer for each ak135 depth interval above the source, at the
interval's middle. A new half-space then starts at the last ak135 depth node
above the source and takes ak135's values at the source depth. A source at
600 km therefore sits in rock at 10.0 km/s, not at the Moho's 8 km/s, and its
pP arrives within a few seconds of ak135's time.

A structure file holds these fields:

```toml
title = "Arequipa 2001: 2 layers+3km water"
tq_p = 1.0
tq_s = 4.0
source = [[1.50, 0.00, 1.00, 3.0], [6.50, 3.74, 2.87, 15.0], [7.80, 4.40, 3.30, 0.0]]
receiver = [[5.57, 3.36, 2.65, 15.0], [6.50, 3.74, 2.87, 18.0], [7.80, 4.40, 3.30, 0.0]]
bounce = [[6.50, 3.74, 2.87, 0.0]]
```

| Field | Meaning |
| --- | --- |
| `title` | The `fort.3` title. 40 characters are kept. |
| `citations` | The papers the structure comes from. `bodywave run` prints them. Optional. |
| `tq_p`, `tq_s` | Attenuation t* for P and S, in seconds. |
| `source`, `receiver`, `bounce` | Layers at the source, under the receivers and at the PP bounce point, top down. Each is `[vp, vs, density, thickness]` in km/s, g/cm3 and km. The last layer is the half-space; its thickness is ignored. A source layer with `vs = 0` is water. |

The `[green]` table sets the sampling and the line of source points. Every
field is optional:

| Field | Meaning | Default |
| --- | --- | --- |
| `nt` | Samples per trace, a power of two. | `256` |
| `dt` | Sample interval in seconds. | `p.dt` |
| `h0` | Depth of the reference point in km. | `depth` |
| `spacing` | Distance between points along the line, in km. | `5` |
| `points` | Number of points. | `1` |
| `reference` | The point at `h0`, counted from 1. | `1` |
| `dip` | Dip of the line in degrees; 90 is vertical. | `90` |

`run` and `sweep` refuse a line with a point above the surface or in a
source layer with `vs` below 2 km/s. They check this before anything else runs.
Water (`vs = 0`) gives no S radiation to compute. Sediment multiplies the
radiated amplitude by the cube of its velocity contrast with the rock below,
so the inversion would put its subevents in it. The error names the first such
point and its layer. Move `h0` deeper or shorten the line.

`bodywave run` prints one line per `fort.1` station as it builds them. Like the reference, it skips
a station whose onset is past its last sample:

```text
CMLA  computed
EFI  computed
FFC  computed
...
34 stations, 1 depths, written to events/yauca-2013/fort.3
```

## Inversion

The `[inversion]` table asks for subevents. It holds the `i_inversion`
parameters:

```toml
[inversion]
length = 60
max_velocity = 4.0
time_function = { shape = "trapezoid", t1 = 2, t2 = 4 }
spans = [20, 20]
basis = "double-couple"
shift = -10
grid = { line = { azimuth = 310, spacing = 10, count = 5, reference = 3 } }
```

| Field | Meaning | Default |
| --- | --- | --- |
| `title` | The `fort.16` title. 40 characters are kept. | `title` |
| `length` | Seconds of each record fitted. | required |
| `max_velocity` | A subevent starts no earlier than its distance from the hypocentre over this velocity, in km/s. | required |
| `time_function` | The source time function: `shape`, and `t1`, `t2` in seconds. | required |
| `rises` | Values of `t1` to try, in seconds. `t2` stretches in proportion, and the fit with the least variance is kept. | `[]` |
| `spans` | The latest onset searched for each subevent, in seconds; one value per subevent. | required |
| `basis` | The moment-tensor elements each subevent combines. | required |
| `shift` | Samples added to every station's onset. | `0` |
| `weight` | The weight of each station the Green's functions kept. | `1` |
| `weights` | Weights by station code, such as `{ CMLA = 0.5, RPN = 0 }`. Weight 0 leaves the station out. A code the Green's functions did not keep is an error. | `{}` |
| `grid` | The source points searched at each depth of `fort.3`. | required |

The time function `shape` is one of:

| `shape` | Function |
| --- | --- |
| `impulse` | One sample of area 1. |
| `trapezoid` | Rise `t1`, top `t2 - t1`, fall `t1`. A ramp of rise `t1` if `t2 < t1`. |
| `cosine` | The trapezoid with cosine flanks. |
| `triangle` | A triangle peaking at `t1` and ending at `t2`. |

The `basis` is one of:

| `basis` | Elements |
| --- | --- |
| `deviatoric` | The five deviatoric elements. |
| `double-couple` | The five deviatoric elements, constrained to a double couple. |
| `strike-slip` | Mxy and Mxx-Myy: vertical strike-slip. |
| `moment-tensor` | All six elements, with the isotropic part. |
| `vertical-double-couple` | Four elements, constrained to a double couple with a vertical nodal plane. |

The `grid` is a list of points or a line:

```toml
grid = { points = [[0, 0], [30, 120]] }   # [distance km, azimuth deg] from the hypocentre
grid = { line = { azimuth = 310, spacing = 10, count = 5, reference = 3 } }
```

A line has `count` points `spacing` km apart along `azimuth`. Point
`reference`, counted from 1, is at the hypocentre; it defaults to `1`.

The inversion writes the subevents to `fort.16` and the plot data to `fort.4`.
It prints the moment magnitude and the residual variance:

```text
 Mw, Var. =    6.92  0.4138
```

It also writes `solution.json` for other programs to read:

| Key | Meaning |
| --- | --- |
| `event` | The event file's title, origin, latitude, longitude and depth. |
| `structure` | The structure title. |
| `basis` | The `[inversion]` basis. |
| `time_function` | The source time function of every subevent: `shape`, and `t1`, `t2` in seconds. With `rises`, the one the fit kept. |
| `magnitude`, `variance` | Mw and the residual variance relative to the data. |
| `mechanism` | The sum of the subevents: `moment` in N m, `strike`, `dip`, `rake`, and `intermediate`, the middle eigenvalue in N m, zero for a double couple. Under `moment-tensor` it holds `isotropic`, the isotropic weight in N m, in place of `intermediate`. |
| `tensor` | The summed moment tensor in N m: `mrr`, `mtt`, `mpp`, `mrt`, `mrp`, `mtp`, with r up, t south and p east as in GCMT and QuakeML. |
| `subevents` | Each subevent's onset `time` in seconds, its `latitude`, `longitude` and `depth`, its `distance` in km and `azimuth` from the hypocentre, its `mechanism` and `tensor`, and the `variance` once it is removed. |
| `stations` | Each fitted station's `name`, `distance` and `azimuth` in degrees, and `weight`. |

`waveforms.json` holds what `waveforms.svg` draws: the sample `interval` in
seconds, and for each station its `name`, `phase`, `distance` and `azimuth` in
degrees, `weight`, and the `observed` and `synthetic` samples in micrometres.

`solution.xml` is the same solution in QuakeML 1.2, which ObsPy and catalogue
tools read. It holds one event: the hypocentre as the origin, Mw, and a focal
mechanism with the summed tensor, its strike, dip and rake, and the residual
variance. QuakeML has no place for subevents, so they stay in
`solution.json`. The inversion type is `double couple` for the
`double-couple`, `vertical-double-couple` and `strike-slip` bases,
`zero trace` for `deviatoric` and `general` for `moment-tensor`.

## Slip

The `[slip]` table asks for the slip on one fault plane, inverted from
`fort.1` as `mom3` does. It computes its own Green's functions from the structure file, so it
needs no `fort.3`. It reads the `[slip]` table:

```toml
[slip]
start = -5
length = 150
strike = 309
dip = 21
rake = 59
strike_axis = { count = 8, reference = 8, spacing = 30 }
dip_axis = { count = 5, reference = 3, spacing = 30 }
velocity = 2.5
delay = 5
rise = 4
lag = 4
windows = 4
smoothing = 0.5
temporal = 0
```

| Field | Meaning | Default |
| --- | --- | --- |
| `title` | The `fort.37` title. 40 characters are kept. | `title` |
| `start`, `length` | The window fitted, in seconds from each onset. | required |
| `dt` | Sample interval in seconds. | `p.dt` |
| `h0` | Depth of the hypocentre cell in km. | `depth` |
| `strike`, `dip` | The fault plane, in degrees. | required |
| `rake` | The mean rake in degrees. Each cell slips in two directions, 45 degrees either side. | required |
| `strike_axis`, `dip_axis` | The cells along strike and down dip: `count`, `spacing` in km, and `reference`, the cell at the hypocentre counted from 1. | required |
| `velocity` | Rupture velocity in km/s. A cell starts when the front from the hypocentre reaches it. | required |
| `delay` | The rupture's start, in seconds after the onset. | `0` |
| `rise` | Rise time of each window's trapezoid, in seconds. | required |
| `lag` | Seconds between a cell's time windows. | required |
| `windows` | Time windows per cell. | required |
| `smoothing` | The weight of the smoothing between neighbouring cells, relative to the data. | the least ABIC |
| `temporal` | The weight of the smoothing between a cell's neighbouring time windows. `0` turns it off, as in `mom3`. | the least ABIC |
| `free_edges` | Fault edges where slip may reach the edge: any of `top`, `bottom`, `left`, `right`, as seen from the hanging wall with `top` up dip. The other edges hold zero slip past them. | `[]` |
| `weight` | The weight of each `fort.1` record. | `1` |
| `weights` | Weights by station code, for every record of the station. Weight 0 leaves the station out. A code not in `fort.1` is an error. | `{}` |
| `nt` | Samples of each Green's function, a power of two. | `green.nt` |

The slip inversion writes `fort.24` and the `fort.37` report: each subevent's
time, position, rake and moment, then the slip of each cell and the fit of
each station. It draws two figures in place of `gr3`:

- `slip.svg`: the moment rate, then the fault seen from the hanging wall,
  strike to the right and down dip down. Each cell is coloured by its slip
  in metres, with an arrow along its rake, and the hypocentre is starred.
  The right axis gives the depth. Hovering a cell shows its slip and rake.
- `slip-waveforms.svg`: the observed and synthetic records, drawn as in
  `waveforms.svg`.

`slip.json` holds the same result for other programs to read:

| Key | Meaning |
| --- | --- |
| `structure` | The structure title. |
| `magnitude`, `moment`, `variance`, `rake` | Mw, the moment in N m, the residual variance relative to the data, and the rake of the whole fault. |
| `rigidity` | The rigidity of the source layer in Pa. |
| `smoothing`, `temporal` | The smoothing weights used. |
| `plane` | `strike`, `dip`, the given `rake`, the hypocentre's `depth`, and the cells `along_strike` and `down_dip`: their `count`, the `reference` cell at the hypocentre counted from 1, and their `spacing` in km. |
| `moment_rate` | The sample `interval` in seconds and the `values` in N m/s. |
| `cells` | Each cell's centre `x` along strike and `y` down dip from the hypocentre in km, its `latitude`, `longitude` and `depth`, its `slip` in metres, `rake` and `moment` in N m. |
| `tsunami` | With a `[tsunami]` table, the `record`, the `start` in seconds after the origin, the `interval`, and the `observed` and `synthetic` heights in metres. |

`slip-waveforms.json` holds the slip's fits in the form of `waveforms.json`.

The moment rate counts each subevent's moment along the rake of the whole
fault, so the curve adds up to `moment`. A cell slips in two directions 90
degrees apart, and adding those as plain numbers would give more than the
moment.

Slip is the cell's moment over its area and the rigidity of the source
layer at `h0`, the layer the Green's functions radiate from. The header of
`slip.svg` gives that rigidity. It prints `mom3`'s summary:

```text
  Observed record = fort.1
  Green functions are now being calculated for
    Str, dip, rake =   309.0   21.0   59.0
  Number of Data Nij & unknowns Ne =         6600         320
  Number of observation equations: Nijk =        6920
beta0,var.,ABIC,rnorm**2  =   5.000E-01  2.831E-01  1.3289E+05  2.2218E+08
  Mo, Mw, Rake, Variance =   0.291E+22   8.24  38.33  0.2831
  ***** Inversion is completed *****
```

A record whose sample interval is not `dt` adds a `Dt is not matched` line
and is fitted as if it were. The `ABIC` in the summary is `mom3`'s rough
estimate, kept so the summary matches the reference.

`temporal = 0` with no free edge gives `mom3`'s system. The summary's
`Nijk` counts the temporal rows when there are any.

The slip inversion picks each of `smoothing` and `temporal` that the table
leaves out. It tries weights 10^(k/4) from 0.001 to 100, and also 0 for
`temporal`, and keeps the pair of least ABIC, Akaike's Bayesian information
criterion with one weight per smoothing (Fukahata, Yagi and Matsu'ura 2003,
GRL 30, 1305). It searches one weight at a time, holding the other, until
neither moves. It prints the ABIC through the chosen pair, above the least,
before the summary. The Peru example gives:

```text
smoothing      ABIC  at temporal 0.1
   0.0010       3.8
   0.0018       1.1
   0.0032       0.0  <
   0.0056       3.3
   ...
 temporal      ABIC  at smoothing 0.0031622776
   0.0000     530.5
   ...
   0.0562       6.2
   0.1000       0.0  <
   0.1778      19.3
   ...
```

This ABIC assumes Gaussian errors and no bound on the moments. The moments
are nonnegative, which biases the choice towards less smoothing (Fukuda and
Johnson 2008, BSSA 98, 1128). When the least is the last weight, or the
first nonzero one, the range missed it: set the weight by hand.

### Tsunami record

A `[tsunami]` table adds a tide gauge or DART record to the slip
inversion:

```toml
[tsunami]
file = "dart-rows.json"
weight = 3
```

| Field | Meaning | Default |
| --- | --- | --- |
| `file` | The rows, relative to the event file. | required |
| `weight` | The record's weight against an average station. `0` fits the stations alone and still reports the record's fit. | `1` |

The tsunami repository writes the file
(`python -m tsunami.events.joint`). It holds the record's name, the gauge's
`name`, `lon`, `lat` and `depth`, the `start` and `interval` of the samples
in seconds, the plane's `strike_count` and `dip_count`, the `observed` sea
level in metres, and `rake0` and `rake90`: one row per cell, counted along
strike fastest, of the sea level at the gauge from 1 m of slip at rake 0
and rake 90. The grid must be the `[slip]` table's.

The summary adds the record's fit before its last line:

```text
  Tsunami dart:32401: correlation 0.73, peak 0.031 m against 0.056 m observed
```

`fort.37` ends with the observed and synthetic sea level at each sample.
The variance in the summary is still the stations' alone.

## Sweep

`bodywave sweep` converts the records as `run` does, then inverts for
subevents once per structure, a file or a
[built-in name](#built-in-structures). Each run writes its files into a
directory beside the event file, named for the structure file or the built-in
name, and prints one line. The same rows go to `sweep.csv` beside
the event file, with the moment in N m and empty `ratio` and `kagan` cells
when the event file has no catalogue:

```bash
bodywave sweep events/yauca-2013 -s ak135 crust1 structures/*.toml prem-ocean
```

```text
USGS Mww: M0 5.00e19 N m, Mw 7.07, 125/67/87, 45 km
structure               Mw M0/e19 ratio    var. strike/dip/rk  kagan
ak135                 6.91   2.96  0.59  0.3941     132/55/96     14
crust1                6.92   3.03  0.61  0.4215    118/52/100     23
arequipa-2001         6.88   2.59  0.52  0.4956     128/53/98     17
chimbote-1996         6.86   2.48  0.50  0.4285    118/52/104     26
crust1-atiquipa       6.92   2.99  0.60  0.4138    120/53/100     22
prem-ocean            6.98   3.70  0.74  0.5248    129/53/101     19
events/yauca-2013/sweep.csv written
```

With no structure named, it sweeps the three built-in ones:

```bash
bodywave sweep events/yauca-2013
```

`mise run results` fetches, runs and sweeps the three events over every
structure. [results.md](results.md) reads its `sweep.csv` files.

`ratio` is the total moment over the catalogue's. `kagan` is the smallest
rotation, in degrees, between the total double couple and the catalogue's.
Both need the `[catalogue]` table:

```toml
[catalogue]
source = "USGS Mww"
moment = 5.0e19
depth = 45
strike = 125
dip = 67
rake = 87
```

| Field | Meaning |
| --- | --- |
| `source` | The catalogue and solution type, printed on the first line. |
| `moment` | Scalar moment in N m. |
| `depth` | Centroid depth in km. |
| `strike`, `dip`, `rake` | Either nodal plane, in degrees. |

## Plot

The inversion draws `fort.4` as two figures:

- `solution.svg`: the moment rate, the grid with each subevent's point, and
  one beachball per subevent and for the total. A ball's area follows its
  moment. Open circles are stations on the lower hemisphere.
- `waveforms.svg`: each station's observed record in black and the synthetic
  in red, eight to a column. Every record of one phase type shares one
  amplitude scale, so a station that dwarfs the rest stands out. The number
  under the name is the observed peak-to-peak.
