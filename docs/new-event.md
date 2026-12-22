# Finding an event

`bodywave search` lists catalogue events, and `bodywave new` writes an
[event file](events.md) for one of them.

## Search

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

It asks USGS for events with a moment tensor, newest first, so every row has a
catalogue solution to compare the inversion with. `Fault model` is `yes` when
USGS also published a finite-fault model. A `[slip]` table can use that
model's plane, and the inversion can be compared with its slip.

| Option | Meaning | Default |
| --- | --- | --- |
| `--from`, `--to` | A year, a date or a UTC time. | from 1990-01-01 |
| `-m` | The least magnitude. | 6 |
| `-n` | The most rows. | 20 |
| `--near LAT,LON` | Keep the events around this point. | everywhere |
| `--radius` | Degrees around `--near`. | 5 |

Under M6 the teleseismic P is likely too weak to invert.

## New

```bash
bodywave new us2000cjfy                           # a USGS event id, into us2000cjfy/
bodywave new igp:2026-0568 events/acari-2026      # an IGP ACELDAT-PERU report
bodywave new igp:20180114_091848 events/old       # a report before 2019, by its UTC time
bodywave new us2000cjfy events/atiquipa-2018 --structure ak135
```

It writes `event.toml` and `structure.toml` into the directory, which defaults
to the event's name with `:` turned into `-`. It will not replace an existing
`event.toml`. `-s` or `--structure` picks one of the
[built-in structures](events.md#built-in-structures). The default is `crust1`,
CRUST1.0 at the epicentre. An event under M6 gets a warning.

- From USGS it takes the hypocentre, the magnitude and the preferred moment
  tensor. The tensor fills [`[catalogue]`](events.md#catalogue).
- From IGP it takes the hypocentre and the magnitude. The moment tensor comes
  from the USGS event within 120 s and 2° of it. When there is none, as for an
  IGP drill, `new` stops with an error.

IGP and USGS can differ. For report 2026-0568 IGP gives M7.2 at 108 km, and
USGS gives Mww 6.7 at 70.5 km. IGP's API is undocumented and lists reports from
2015. The reports' accelerograms are local records, so `bodywave` does not use
them.

Next, [run the event](run.md).

## How `new` sizes the fit

`new` scales the `[inversion]` and `[slip]` tables with the GCMT half duration
of the moment, `h = 1.05e-8 M0^(1/3)` seconds with `M0` in dyne cm (Ekström et
al. 2012). At M7.1 this gives the settings of the worked
Atiquipa events: 60 s fitted, two subevents, and five points 10 km apart.

| Setting | Value |
| --- | --- |
| `length` | 4.5 `h`, rounded up to 10 s, and at least 60 s. From 300 km down, also at least a quarter of the depth in seconds. |
| `spans` | One subevent for each 5 s of `h`, and at least two. Each is searched over 3 `h`, rounded down to 10 s, and at least 20 s. |
| `time_function`, above 300 km | `t1` is `h` over the number of subevents, and `t2` twice that. |
| `time_function`, from 300 km down | `t1` is 2 s for each 15 s of `h`, and `t2` twice that. |
| `rises` | 1, 1.5 and 2 times `t1`, for a hypocentre above 70 km and `h` of 15 s or more, about M7.6. |
| `grid` | Points 10 km apart along the strike of the shallower nodal plane, with the hypocentre in the middle. The line holds a 2.5 km/s rupture lasting `h` on each side, and at least five points. With no moment tensor it is the hypocentre alone. |
| `p.duration` | 60 s more than the longer of the fitted windows. |
| `green.nt` | The power of two that holds `p.duration`, and at least 256. |

- Above 300 km the subevents' trapezoids together last 1.5 times the GCMT
  source duration. Deeper events rupture faster than the scaling, so they keep
  a shorter rise.
- The longer window of a deep event holds pP: 150 s at 600 km. Without pP
  the moment [runs low](benchmarks.md#against-the-usgs-catalogue).
- Longer onset spans fit worse. Two 60 s spans turn the Pisco 2007 mechanism
  80° away from USGS, and 30 s spans fit Yauca 2024 worse than 20 s.
- A `t1` that is too short loses moment, which is why the larger shallow events
  try three. [The time function](benchmarks.md#the-time-function) has the
  comparison.

A hypocentre above 70 km gets an [`[sh]`](events.md#sh) table. P alone leaves
the rake of a shallow source loosely bound.

From Mw 7.6, a hypocentre above 70 km also gets a [`[slip]`](events.md#slip)
table on the shallower nodal plane. The point-source subevents miss part of
such a rupture's moment, and slip recovers it.

- The window fitted is 30 s longer than `[inversion]`'s.
- The plane has 13 cells along strike and 5 down dip. A cell is a sixth of the
  length of a 2.5 km/s rupture lasting 2 `h`, in steps of 5 km, so the 13 cells
  hold that rupture in either direction. This gives 25 km cells for
  Pisco 2007 and 30 km for Arequipa 2001.
- The hypocentre has at most two rows of cells above it, as many as keep the
  top of the fault below the surface.
