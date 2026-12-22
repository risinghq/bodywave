# Output files

`bodywave run` writes these files beside the event file, and `bodywave sweep`
writes the inversion's into a directory per structure.

| Step | Files |
| --- | --- |
| Records | `stations.xml`, `waveforms.mseed`, `fort.1` |
| Green's functions | `fort.3` |
| Subevents | `solution.json`, `solution.xml`, `solution.svg`, `waveforms.json`, `waveforms.svg`, `fort.16`, `fort.4` |
| Slip | `slip.json`, `slip.svg`, `slip-waveforms.json`, `slip-waveforms.svg`, `fort.24`, `fort.37` |

The `fort.N` files have the names and formats of the
[reference programs](reference.md#program-chains), so either side can read the
other's.

## Subevents

The inversion prints the moment magnitude and the residual variance:

```text
 Mw, Var. =    6.92  0.4138
```

### solution.json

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

### waveforms.json

It holds what `waveforms.svg` draws: the sample `interval` in seconds, and for
each station its `name`, `phase`, `distance` and `azimuth` in degrees,
`weight`, and the `observed` and `synthetic` samples in micrometres.

### solution.xml

The same solution in QuakeML 1.2, which ObsPy and catalogue tools read. It
holds one event: the hypocentre as the origin, Mw, and a focal mechanism with
the summed tensor, its strike, dip and rake, and the residual variance.
QuakeML has no place for subevents, so they stay in `solution.json`.

The inversion type is `double couple` for the `double-couple`,
`vertical-double-couple` and `strike-slip` bases, `zero trace` for
`deviatoric` and `general` for `moment-tensor`.

### Figures

- `solution.svg`: the moment rate, the grid with each subevent's point, and
  one beachball per subevent and for the total. A ball's area follows its
  moment. Open circles are stations on the lower hemisphere.
- `waveforms.svg`: each station's observed record in black and the synthetic
  in red, eight to a column. Every record of one phase type shares one
  amplitude scale, so a station that dwarfs the rest stands out. The number
  under the name is the observed peak-to-peak.

## Slip

The slip inversion prints `mom3`'s summary:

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

A record whose sample interval is not `dt` adds a `Dt is not matched` line and
is fitted as if it were. `Nijk` counts the temporal rows when there are any.
The `ABIC` is `mom3`'s rough estimate, kept so the summary matches the
reference.

When `bodywave` [picks the smoothing](events.md#smoothing), it first prints the
ABIC through the chosen pair of weights, above the least.

With a [`[tsunami]`](events.md#tsunami-record) table, the summary adds the
record's fit before its last line. The variance is still the stations' alone.

```text
  Tsunami dart:32401: correlation 0.73, peak 0.031 m against 0.056 m observed
```

`fort.37` is the report: each subevent's time, position, rake and moment, then
the slip of each cell and the fit of each station. It ends with the observed
and synthetic sea level at each sample when there is a tsunami record.

### slip.json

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

Slip is the cell's moment over its area and the rigidity of the source layer at
`h0`, the layer the Green's functions radiate from.

The moment rate counts each subevent's moment along the rake of the whole
fault, so the curve adds up to `moment`. A cell slips in two directions 90
degrees apart, and adding those as plain numbers would give more than the
moment.

`slip-waveforms.json` holds the slip's fits in the form of
[`waveforms.json`](#waveformsjson).

### Slip figures

- `slip.svg`: the moment rate, then the fault seen from the hanging wall,
  strike to the right and down dip down. Each cell is coloured by its slip in
  metres, with an arrow along its rake, and the hypocentre is starred. The
  right axis gives the depth, and the header gives the rigidity. Hovering a
  cell shows its slip and rake.
- `slip-waveforms.svg`: the observed and synthetic records, drawn as in
  `waveforms.svg`.
