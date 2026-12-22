# Event files

An event file is a TOML file, `event.toml`, that names an earthquake and sets
how [`bodywave run`](run.md) inverts it. `bodywave new`
[writes one](new-event.md#new) from a catalogue. The file in
[events/yauca-2013/](../events/yauca-2013/event.toml) starts:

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

| Table | Sets |
| --- | --- |
| [top level](#event) | The hypocentre, the structure and the output quantity. |
| [`[p]`](#p) | The P window and its filter. |
| [`[sh]`](#sh) | SH records beside P. |
| [`[stations]`](#stations) | The channels to fetch and the stations to leave out. |
| [`[green]`](#green) | The sampling and the source depths. |
| [`[inversion]`](#inversion) | The inversion for subevents. |
| [`[slip]`](#slip) | The inversion for slip on a fault plane. |
| [`[tsunami]`](#tsunami-record) | A sea-level record in the slip inversion. |
| [`[catalogue]`](#catalogue) | The published solution to compare with. |

The [structure file](#structure-files) holds the layers.

## Event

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

## P

| Field | Meaning | Default |
| --- | --- | --- |
| `p.lead` | Seconds kept before the P onset. | required |
| `p.duration` | Seconds kept from the window start. | required |
| `p.dt` | Output sample interval in seconds, a whole multiple of the record's. | required |
| `p.low`, `p.high` | Band-pass corners in Hz; 0 leaves that side open. | `0` |
| `p.min_snr` | Skip a station whose signal-to-noise ratio is below this; 0 keeps every station. | `3` |

## SH

An `[sh]` table adds SH records to the inversion and the slip:

```toml
[sh]
lead = 10
duration = 120
low = 0.002
high = 1.0
```

| Field | Meaning | Default |
| --- | --- | --- |
| `sh.lead`, `sh.duration`, `sh.low`, `sh.high`, `sh.min_snr` | As for `[p]`, around the S onset. The interval is `p.dt`. | as `[p]` |
| `sh.distances` | Epicentral distance range in degrees. Past about 80° SKS arrives ahead of S. | `[30, 80]` |
| `sh.weight` | Multiplies the weight of every SH record. | `0.15` |

At weight 1 the SH records outweigh P, and as many catalogue mechanisms get
worse as get better. Of the weights tried, 0.15 brings the most mechanisms
within 20 degrees of USGS. See
[benchmarks](benchmarks.md#against-the-usgs-catalogue).

`fetch` then also asks for the horizontals beside each vertical code in
`stations.channel`: `BHN`, `BHE`, `BH1` and `BH2` beside `BHZ`. It cuts every
horizontal around S.

The conversion rotates each pair of one sensor, N with E or 1 with 2, to the
transverse motion and writes it as an SH record. It skips a pair whose sample
intervals differ, or whose azimuths are not at right angles. The station line
names both channels:

```text
II.AAK.00.BH1+BH2 SH  converted, SNR 18.9
```

## Stations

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

## Green

The `[green]` table sets the sampling of the Green's functions and the line of
source points. Every field is optional:

| Field | Meaning | Default |
| --- | --- | --- |
| `nt` | Samples per trace, a power of two. | `256` |
| `dt` | Sample interval in seconds. | `p.dt` |
| `h0` | Depth of the reference point in km. | `depth` |
| `spacing` | Distance between points along the line, in km. | `5` |
| `points` | Number of points. | `1` |
| `reference` | The point at `h0`, counted from 1. | `1` |
| `dip` | Dip of the line in degrees; 90 is vertical. | `90` |

`run` and `sweep` refuse a line with a point above the surface or in a source
layer with `vs` below 2 km/s, before anything else runs:

- Water (`vs = 0`) gives no S radiation to compute.
- Sediment multiplies the radiated amplitude by the cube of its velocity
  contrast with the rock below, so the inversion would put its subevents in
  it.

The error names the first such point and its layer. Move `h0` deeper or
shorten the line.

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

[outputs.md](outputs.md#subevents) describes the result.

## Slip

The `[slip]` table asks for the slip on one fault plane, inverted from `fort.1`
as `mom3` does. It computes its own Green's functions from the structure file,
so it needs no `[inversion]` table:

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

`temporal = 0` with no free edge gives `mom3`'s system.

[outputs.md](outputs.md#slip) describes the result.

### Smoothing

The slip inversion picks each of `smoothing` and `temporal` that the table
leaves out. It tries weights 10^(k/4) from 0.001 to 100, and also 0 for
`temporal`, and keeps the pair of least
[ABIC](theory.md#choosing-the-weights-abic). It prints the ABIC through the
chosen pair, above the least. The Peru example gives:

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

When the least is the last weight, or the first nonzero one, the range missed
it: set the weight by hand.

### Tsunami record

A `[tsunami]` table adds a tide gauge or DART record to the slip inversion:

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
(`python -m tsunami.events.joint`). It holds:

- The record's name, and the gauge's `name`, `lon`, `lat` and `depth`.
- The `start` and `interval` of the samples in seconds, and the `observed` sea
  level in metres.
- The plane's `strike_count` and `dip_count`. The grid must be the `[slip]`
  table's.
- `rake0` and `rake90`: one row per cell, counted along strike fastest, of the
  sea level at the gauge from 1 m of slip at that rake.

## Catalogue

The `[catalogue]` table holds a published solution. The summary of a run and
the [sweep](run.md#sweep) compare the total moment and mechanism with it:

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
| `source` | The catalogue and solution type, printed before the solution. |
| `moment` | Scalar moment in N m. |
| `depth` | Centroid depth in km. |
| `strike`, `dip`, `rake` | Either nodal plane, in degrees. |

## Structure files

The Green's functions need a velocity structure, the reference's `fort.2`. The
event file names it with a path relative to itself:

```toml
structure = "../../structures/chimbote-1996.toml"
```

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

[structures/](../structures/) holds three:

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
| `ak135` | [ak135](../crates/bodywave/data/structures/ak135.toml)'s 35 km continental crust at the source and under the receivers. |
| `prem-ocean` | [PREM](../crates/bodywave/data/structures/prem-ocean.toml)'s crust under 3 km of water at the source, its continental crust under the receivers. |

Each worked event uses the `structure.toml` beside it, which `bodywave new`
wrote from `crust1`. On the Atiquipa events it fits within 0.001 of the least
mean residual variance ([results.md](results.md)).

A CRUST1.0 cell averages its water and land over a degree, so its surface can
sit a kilometre off the epicentre's. `bodywave new` asks GMRT's point service
(Ryan et al. 2009) for the surface at the epicentre and records it as
`elevation`. The cell then goes under that surface:

- Water fills down to it.
- The solid layers keep their depths below sea level, cut or thickened at the
  top.
- The structure's depths count from the top of the column, not from sea level.
  The comment in the written file gives the column's top.

Each built-in structure ends its source column in a half-space under the
crust. When the hypocentre lies below the top of that half-space, the written
column continues through ak135's mantle. One layer stands for each ak135 depth
interval above the source, at the interval's middle. The new half-space starts
at the last ak135 depth node above the source and takes ak135's values at the
source depth. A source at 600 km then sits in rock at 10.0 km/s, not at the
Moho's 8 km/s, and its pP arrives within a few seconds of ak135's time.
