# Results

The three M7.1–7.2 thrusts off Atiquipa, Arequipa, Peru, each inverted under
six structures (the three files in [structures/](../structures/) and the
built-in ak135, crust1 and prem-ocean), and three larger Peru
events under their own structures. `mise run results` regenerates every number
here from FDSN data; the runs on 2026-12-03 gave these. Each
`events/<event>/<structure>/` directory then holds the `solution.svg` and
`waveforms.svg` of that run.

## Setup

Every event is inverted the same way:

- P on IU and II BHZ channels between 30 and 90 degrees, in displacement,
  band-passed 0.002 to 1 Hz and sampled at 0.5 s.
- 60 s of each record, a 2/4 s trapezoid source time function, double-couple
  subevents.
- Source points on a line of five, 10 km apart along azimuth 310, the trench
  strike, with the hypocentre third.

Two subevents for 2013 and 2018. 2024 takes a third, which lowers the
variance from 0.28 to 0.22, and its reference depth is 36 km, near the USGS
centroids, not the 24 km hypocentre. At 18 km the variance is 0.27.

The conversion skips a station whose signal-to-noise ratio is below 3, the default.

| Event | Origin (UTC) | Stations kept | Skipped |
| --- | --- | --- | --- |
| `yauca-2013` | 2013-09-25 16:42:43 | 34 of 39 | four with no data; IU.RCBR, amplitude 22 times the median |
| `yauca-2018` | 2018-01-14 09:18:45 | 35 of 38 | II.ASCN, no data; IU.SLBS, amplitude 7 times the median; IU.KIP, SNR 2.2 |
| `yauca-2024` | 2024-06-28 05:36:36 | 35 of 40 | three with no data; IU.RAR, SNR 1.8; IU.TRIS, SNR 2.5 |

## Solutions

The catalogue is the USGS W-phase solution (Mww). Ratio is the inverted
moment over the catalogue's; Kagan is the rotation, in degrees, from the
catalogue's double couple to the total one.

| Event | USGS Mww | Structure | Mw | Ratio | Variance | Strike/dip/rake | Kagan |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 2013 | 7.07, 125/67/87 | ak135 | 6.91 | 0.59 | 0.394 | 132/55/96 | 14 |
| | | crust1 | 6.92 | 0.61 | 0.422 | 118/52/100 | 23 |
| | | arequipa-2001 | 6.88 | 0.52 | 0.496 | 128/53/98 | 17 |
| | | chimbote-1996 | 6.86 | 0.50 | 0.429 | 118/52/104 | 26 |
| | | crust1-atiquipa | 6.92 | 0.60 | 0.414 | 120/53/100 | 22 |
| | | prem-ocean | 6.98 | 0.74 | 0.525 | 129/53/101 | 19 |
| 2018 | 7.11, 130/51/88 | ak135 | 7.07 | 0.87 | 0.464 | 161/45/89 | 31 |
| | | crust1 | 7.03 | 0.76 | 0.469 | 154/45/97 | 20 |
| | | arequipa-2001 | 7.06 | 0.84 | 0.510 | 158/43/104 | 22 |
| | | chimbote-1996 | 7.02 | 0.73 | 0.463 | 146/44/99 | 14 |
| | | crust1-atiquipa | 7.03 | 0.75 | 0.472 | 154/46/96 | 20 |
| | | prem-ocean | 7.13 | 1.07 | 0.499 | 154/44/102 | 19 |
| 2024 | 7.16, 164/77/99 | ak135 | 7.02 | 0.62 | 0.279 | 171/64/99 | 14 |
| | | crust1 | 6.96 | 0.49 | 0.222 | 168/66/106 | 13 |
| | | arequipa-2001 | 7.00 | 0.57 | 0.222 | 169/65/104 | 13 |
| | | chimbote-1996 | 6.97 | 0.51 | 0.244 | 168/66/107 | 13 |
| | | crust1-atiquipa | 6.96 | 0.49 | 0.223 | 169/66/106 | 13 |
| | | prem-ocean | 7.07 | 0.73 | 0.223 | 167/65/106 | 13 |

Over the three events:

| Structure | Mean variance | Mean Kagan |
| --- | --- | --- |
| crust1-atiquipa | 0.370 | 18 |
| crust1 | 0.371 | 19 |
| chimbote-1996 | 0.378 | 18 |
| ak135 | 0.379 | 20 |
| arequipa-2001 | 0.409 | 17 |
| prem-ocean | 0.415 | 17 |

## Findings

- The mechanism is robust. Every solution is a thrust within 13 to 23 degrees
  of USGS, except chimbote-1996 on 2013 at 26 degrees and ak135 on 2018 at
  31.
- The moment depends on the structure. prem-ocean, with 3 km of water at the
  source, recovers the most (73 to 107 percent); the other structures recover
  49 to 87 percent.
- No structure fits every event best. ak135 fits 2013 best, chimbote-1996
  2018, and arequipa-2001 and crust1 tie on 2024. The event files use crust1,
  whose mean variance is within 0.001 of the least.
- The water GMRT puts over the cell barely moves the solutions. crust1 and
  crust1-atiquipa are the same cell, one under GMRT's seafloor 0.12 to 0.89
  km down, the other with its solid top at sea level. Between them Mw moves
  by at most 0.01, the mechanism by at most 2 degrees and the variance by
  less than 0.01.
- Dropping the three stations below SNR 3 moves ak135 on 2018 from 38 to 31
  degrees of USGS and lowers the 2024 variance by 0.01 to 0.02 under every
  structure but ak135.
- The 2013 moment deficit is not the data. IRIS syngine synthetics from the
  GCMT tensor match the converted records' peak-to-peak within about 15
  percent on five stations. Source depth, subevent count, time function and
  Moho depth each leave it below 7.0. The remaining gap fits least-squares
  shrinkage: at variance near 0.5 the synthetics correlate about 0.7 with the
  data.
- Under crust1, 2024 ruptures about 20 km north-west along the
  trench in 8.5 s, as three thrust subevents.

## Slip

`mise run results` also inverts 2018 and 2024 for slip under crust1, on the
plane of each event's USGS finite-fault model: 313/35/92 for us2000cjfy and
310/20/55 for us6000n8tq. Each fault has 7 by 5 cells of 10 km, the
hypocentre in the middle, three windows of 2 s per cell and a rupture
velocity of 2.5 km/s. ABIC picks both smoothing weights.

The USGS numbers come from the `complete_inversion.fsp` of each
finite-fault product. USGS inverts teleseismic body and surface waves on
finer cells: 7 by 5 km for 2018 and 4.4 by 3.6 km for 2024. The centroid is the moment-weighted
mean position of the cells, in km from each model's own hypocentre, along
strike and down dip. The area counts cells whose slip is above a fifth of
the peak.

| Event | Model | Mw | Peak slip | Centroid | Area | Smoothing, temporal | Variance |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 2018 | USGS | 7.10 | 1.66 m | −6.0, +5.1 | 840 km² | | |
| | bodywave | 7.11 | 1.60 m | −3.0, +0.9 | 1100 km² | 0.1, 0.056 | 0.468 |
| 2024 | USGS | 7.12 | 1.69 m | +2.8, +2.4 | 1090 km² | | |
| | bodywave | 7.05 | 2.29 m | −0.6, +3.9 | 1200 km² | 0.01, 0.032 | 0.171 |

- The moment matches USGS within 0.07 in Mw, closer than the point-source
  inversions above.
- The centroids agree within 5.2 km, about half a cell. The hypocentres the
  two models start from also differ by about 5 km.
- On 2024 the slip lowers the variance to 0.171 from 0.222 for three point
  subevents. On 2018 it barely does: 0.468 against 0.469.
- 2024's peak slip is a third higher than USGS's on a similar area: one
  10 km cell holds what USGS spreads over several of its smaller cells.

## IGP reports

The Instituto Geofísico del Perú (IGP) reports 2018 and 2024:

- H. Tavera, [Sismo de Lomas - Yauca del 14 de Enero del 2018 (Caravelí -
  Arequipa): Aspectos Sismológicos](https://repositorio.igp.gob.pe/bitstreams/bea99f08-539d-4dcc-ac2f-72f0b1d72a04/download),
  IGP, 2018.
- H. Tavera and C. Mamani, [Sismotectónica del sismo de Yauca del 28 de
  junio 2024 (M7.0) y niveles de sacudimiento del
  suelo](https://sigrid.cenepred.gob.pe/sigridv3/documento/17731/descargar),
  Informe Técnico N°023-2024/IGP.

The hypocentres, magnitudes and aftershocks come from IGP's Red Sísmica
Nacional, whose waveforms are not public. bodywave can compare only the
moment, the mechanism and the rupture size.

| Quantity | 2018 | 2024 | bodywave |
| --- | --- | --- | --- |
| Hypocentre | −16.052, −74.903, 26 km | −16.11, −74.72, 42 km | Not reproducible |
| Magnitude | 6.8 mb, 7.1 Mw | M7.0, type not given | Mw from the moment |
| Moment | 7.9e26 dyn·cm | Not given | Compared below |
| Mechanism | USGS's: a thrust, planes striking NW–SE | Not given | [Solutions](#solutions) |
| Rupture | Not given | 55 by 70 km, from 48 h of aftershocks | [Slip](#slip) |

- 7.9e26 dyn·cm is Mw 7.20, not the 7.1 the 2018 report states. USGS's Mww
  7.11 is 5.8e26 dyn·cm. The slip model's Mw 7.11 is 75 percent of IGP's
  moment; the point source's 7.03 is 57 percent.
- 2024's aftershocks cover 3850 km², 3.2 to 3.5 times the area that slips
  more than a fifth of the peak in the USGS model (1090 km²) and bodywave's
  (1200 km²).

## Larger events

Three larger Peru events. `bodywave new` wrote each event file from its USGS
id, with the CRUST1.0 structure at the epicentre beside it, and scaled the fit
length, subevents and time function from the moment
([crates/bodywave/src/catalogue/mod.rs](../crates/bodywave/src/catalogue/mod.rs), `window`). The `rises` of
all three and Arequipa's fit length are set by hand. The P setup is the one
[above](#setup).

| Event | USGS id | Origin (UTC) | Stations kept | Skipped |
| --- | --- | --- | --- | --- |
| `arequipa-2001` | official20010623203314130_33 | 2001-06-23 20:33:14 | 25 of 32 | six with no data; IU.XMAS, amplitude 5 times the median |
| `pisco-2007` | usp000fjta | 2007-08-15 23:40:57 | 30 of 38 | eight with no data |
| `loreto-2019` | us60003sc0 | 2019-05-26 07:41:15 | 36 of 39 | two with no data; IU.SBA, at 90.0 degrees |

| Event | USGS Mww | Fit | Mw | Ratio | Variance | Strike/dip/rake | Kagan |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 2001 | 8.40, 315/16/70 | 200 s, 8 subevents | 8.44 | 1.18 | 0.551 | 161/71/105 | 10 |
| 2007 | 8.17, 324/14/63 | 140 s, 6 subevents | 7.85 | 0.33 | 0.308 | 182/61/104 | 20 |
| 2019 | 7.97, 166/37/−93 | 110 s, 5 subevents | 7.99 | 1.08 | 0.217 | 158/33/−100 | 6 |

- Every mechanism is within 20 degrees of USGS.
- Each event file lists several `t1` to try ([events.md](events.md), `rises`).
  The fit keeps 20 s for Arequipa, 5 s for Pisco and 8 s for Loreto.
- Arequipa and Loreto come within 18 percent of the USGS moment. Pisco
  recovers a third of it, because its records barely constrain the moment
  ([below](#why-pisco-is-low)).
- From 160 to 220 s of fit length, Arequipa keeps the same `t1` and stays 10
  to 16 degrees from USGS. Its event file sets 200 s, at 10 degrees, in place
  of the scaled 180 s, at 14.
- Chimbote 1996 (Mw 7.5) is not included. IU and II return five stations in
  range for it, and its solutions fall 69 to 80 degrees from USGS.

### Slip of the larger events

Arequipa and Pisco also invert for slip, on the planes 310/21/65 and
324/20/65. Arequipa's fault has 12 by 6 cells of 30 by 25 km and a rupture
velocity of 2.5 km/s; Pisco's has 10 by 6 cells of 25 km and 2.0 km/s. Each
cell has five windows of 6 s. The USGS numbers come from each event's
finite-fault product, as [above](#slip). Pisco's USGS model has three
segments of different dip, so the centroid is given as the distance along
strike from the hypocentre and the depth.

| Event | Model | Mw | Peak slip | Centroid | Area | Smoothing, temporal | Variance |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 2001 | USGS | 8.39 | 5.70 m | −132 km, 34 km deep | 22 500 km² | | |
| | bodywave | 8.40 | 9.04 m | −143 km, 35 km deep | 22 500 km² | 0.056, 0.056 | 0.567 |
| 2007 | USGS | 8.18 | 6.38 m | −37 km, 29 km deep | 13 200 km² | | |
| | bodywave | 8.11 | 5.93 m | −80 km, 39 km deep | 9 400 km² | 0.0056, 0.01 | 0.273 |

- For Arequipa the slip and the subevents agree: Mw 8.40 against 8.44, with
  variance 0.567 against 0.551. For Pisco the slip recovers moment the
  subevents miss: Mw 8.11 against 7.85, with variance 0.273 against 0.308.
- Arequipa's slip lies south-east of the hypocentre, as in the USGS model,
  and its moment rate peaks about 75 s after the origin.
- Pisco slips in two places: at the hypocentre, and about 100 km south-east
  some 70 s later. That second patch pulls the centroid 43 km further
  south-east than USGS's.

### Why Pisco is low

The subevents of a fit share one depth, which `bodywave new` sets to the
hypocentre's: 39 km for Pisco. The records fit almost as well at any depth from
20 to 45 km, while the moment doubles:

| Depth | Moment (10²¹ N·m) | Mw | Variance |
| --- | --- | --- | --- |
| 20 km | 1.42 | 8.04 | 0.311 |
| 26 km | 1.51 | 8.05 | 0.321 |
| 32 km | 1.25 | 8.00 | 0.307 |
| 39 km, as run | 0.74 | 7.85 | 0.308 |
| 45 km | 0.84 | 7.88 | 0.297 |

- The variance differs by at most 0.024 between depths, so the fit cannot choose
  one. Under a shallow source P and its surface reflection pP nearly cancel at
  long periods, so the records hold little of the long-period moment.
- Dip trades with moment too, and M0·sin 2δ is better constrained than M0. USGS
  dips 14 degrees and the subevents 61, on the other nodal plane. That product is
  1.05 for USGS and 0.64 here: a ratio of 0.61, against 0.33 for the moment.
- Twelve subevents in place of six bring the variance to 0.256 and the moment
  only to 0.77.
- The slip fit gives each row of cells its own depth and fixes the dip. Its
  moment stays between 1.75 and 1.95 for dips of 14 to 28 degrees, so it is the
  moment to use for this event.
- The catalogue's centroid depth is not a better default. Over 18 large shallow
  events of the [catalogue comparison](benchmarks.md#against-the-usgs-catalogue)
  it raised the mean Mw error from 0.10 to 0.12, so `new` keeps the hypocentre's.
