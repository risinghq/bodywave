# Results

The three M7.1–7.2 thrusts off Atiquipa, Arequipa, Peru, each inverted under
the four structures in [structures/](../structures/). `mise run results`
regenerates every number here from FDSN data; the run on 2026-12-01 gave
these. Each `events/<event>/<structure>/` directory then holds the
`solution.svg` and `waveforms.svg` of that run.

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

`prep` skips a station whose signal-to-noise ratio is below 3, the default.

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
| | | arequipa-2001 | 6.88 | 0.52 | 0.496 | 128/53/98 | 17 |
| | | crust1-atiquipa | 6.92 | 0.60 | 0.414 | 120/53/100 | 22 |
| | | prem-ocean | 6.99 | 0.76 | 0.526 | 129/52/101 | 19 |
| 2018 | 7.11, 130/51/88 | ak135 | 7.07 | 0.87 | 0.464 | 161/45/89 | 31 |
| | | arequipa-2001 | 7.06 | 0.84 | 0.510 | 158/43/104 | 22 |
| | | crust1-atiquipa | 7.03 | 0.75 | 0.472 | 154/46/96 | 20 |
| | | prem-ocean | 7.14 | 1.11 | 0.498 | 154/44/102 | 19 |
| 2024 | 7.16, 164/77/99 | ak135 | 7.02 | 0.62 | 0.279 | 171/64/99 | 14 |
| | | arequipa-2001 | 7.00 | 0.57 | 0.222 | 169/65/104 | 13 |
| | | crust1-atiquipa | 6.96 | 0.49 | 0.223 | 169/66/106 | 13 |
| | | prem-ocean | 7.07 | 0.72 | 0.213 | 167/64/100 | 13 |

Over the three events:

| Structure | Mean variance | Mean Kagan |
| --- | --- | --- |
| crust1-atiquipa | 0.370 | 18 |
| ak135 | 0.379 | 20 |
| arequipa-2001 | 0.409 | 17 |
| prem-ocean | 0.413 | 17 |

## Findings

- The mechanism is robust. Every solution is a thrust within 13 to 22 degrees
  of USGS, except ak135 on 2018 at 31 degrees.
- The moment depends on the structure. prem-ocean, with water at the source,
  recovers the most (72 to 111 percent); the other structures recover 49 to
  87 percent.
- No structure fits every event best. ak135 fits 2013 best, prem-ocean fits
  2024 best. The event files use crust1-atiquipa, which has the least mean
  variance.
- Dropping the three stations below SNR 3 moves ak135 on 2018 from 38 to 31
  degrees of USGS and lowers the 2024 variance by 0.01 to 0.02 under every
  structure but ak135.
- The 2013 moment deficit is not the data. IRIS syngine synthetics from the
  GCMT tensor match the converted records' peak-to-peak within about 15
  percent on five stations. Source depth, subevent count, time function and
  Moho depth each leave it below 7.0. The remaining gap fits least-squares
  shrinkage: at variance near 0.5 the synthetics correlate about 0.7 with the
  data.
- Under crust1-atiquipa, 2024 ruptures about 20 km north-west along the
  trench in 8.5 s, as three thrust subevents.
