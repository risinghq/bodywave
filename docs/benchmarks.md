# Benchmarks

Speed against the reference Fortran, run times on the worked events, and the
solutions against published Kikuchi-Kanamori ones and the USGS catalogue.
Every number here was measured on 2026-12-02 on an Intel Core i5-4570 (4
cores, 3.2 GHz).

## Against the Fortran

```bash
cargo run --release --example denali
```

```text
Best of 20 runs on the Denali example
Stage      Fortran      Rust
green         27.5 ms    2.5 ms
inversion     59.2 ms   28.6 ms
```

[crates/bodywave/examples/denali.rs](../crates/bodywave/examples/denali.rs) runs `green` and `inversion` on
the Denali example in [reference/](../reference/), in Rust and in the
reference programs, which make builds with gfortran 15.2 and `-O`. Both give
the same numbers; [reference.md](reference.md) describes the tests that check
it. The Fortran times include starting each program and reading and writing
its `fort.N` files; the Rust times are the library calls alone.

## Slip search

```bash
mise run bench
```

```text
720 unknowns, 7320 equations, 42 trials
smoothing 0.001 temporal 0 Mw 8.414 variance 0.0009
search 2.90 s
```

[crates/bodywave/examples/slip.rs](../crates/bodywave/examples/slip.rs) forwards a checkerboard of slip with
5 percent noise on an Arequipa-sized fault and times the ABIC search that
inverts it. It needs no network. `mise run profile` records the same run
with `perf` into `perf.data`; `perf report` reads it.

## Worked events

`bodywave run` prints each step's time. The release build, on each event in
[events/](../events/) with its records already fetched, so `run` skips the
download:

| Event | Prep | Invert | Slip | Total |
| --- | --- | --- | --- | --- |
| `yauca-2013` | 0.0 s | 0.0 s | 0.1 s | 0.2 s |
| `yauca-2018` | 0.1 s | 0.0 s | 0.2 s | 0.3 s |
| `yauca-2024` | 0.1 s | 0.0 s | 0.2 s | 0.4 s |
| `arequipa-2001` | 0.1 s | 0.5 s | 7.4 s | 8.0 s |
| `pisco-2007` | 0.0 s | 0.2 s | 3.6 s | 3.9 s |
| `loreto-2019` | 0.1 s | 0.1 s | | 0.2 s |

- Green and plot take under 0.05 s on every event.
- Slip is the `[slip]` inversion; `loreto-2019` does not ask for it. Its
  ABIC search inverts once for each pair of smoothing weights it tries, each
  inversion starting from the last one's solution. It takes the longest of
  the computed steps: Arequipa solves for 720 unknowns, 12 by 6 cells with
  five windows each.
- The point-source runs use at most 21 MB of memory. The slip inversion holds
  its system and normal matrix in memory: Arequipa peaks at 107 MB and Pisco
  at 96 MB.

## Against published solutions

[results.md](results.md) compares every solution with the USGS W-phase one.
Kikuchi and Yamanaka's rapid body-wave solutions and the USGS finite-fault
models cover two of the worked events. Moments in 10²¹ N m:

| Event | Kikuchi-Yamanaka | USGS finite fault | USGS Mww | bodywave subevents | bodywave slip |
| --- | --- | --- | --- | --- | --- |
| Arequipa 2001 | 2.2 [1] | 4.86 | 4.95 | 5.82 | 4.89 |
| Pisco 2007 | 1.9 [2] | 2.33 | 2.24 | 0.74 | 1.84 |

- The slip inversion matches the USGS moment for Arequipa within 1 percent
  and recovers 79 percent of it for Pisco, close to Yamanaka's 1.9.
- The point-source subevents give 1.18 times the USGS moment for Arequipa and
  a third of it for Pisco. Arequipa's moment depends on the time function
  ([below](#the-time-function)). Pisco's records fit nearly as well at twice
  the moment ([results.md](results.md#why-pisco-is-low)).
- Kikuchi and Yamanaka give 309/21/61 for Arequipa. The shallow plane of
  bodywave's total double couple is 303/24/54
  ([results.md](results.md#larger-events)).

1. Kikuchi, M. and Yamanaka, Y. (2001). EIC seismological note No. 105, revised
   2001-07-12. <http://wwweic.eri.u-tokyo.ac.jp/EIC/EIC_News/105E.html>
2. Yamanaka, Y. (2007). NGY seismological note No. 3, as cited by Lay, T.,
   Ammon, C. J., Hutko, A. R. and Kanamori, H. (2010). Effects of kinematic
   constraints on teleseismic finite-source rupture inversions: Great
   Peruvian earthquakes of 23 June 2001 and 15 August 2007. Bull. Seism.
   Soc. Am., 100, 969-994. <https://doi.org/10.1785/0120090274>

## The time function

Every subevent shares one source time function. When it is shorter than the
rupture's own pulses, the fit misses their long-period moment. Arequipa 2001,
with each `t1` alone:

| `t1` (s) | Ratio to USGS moment | Variance |
| --- | --- | --- |
| 6 | 0.25 | 0.666 |
| 12 | 0.73 | 0.586 |
| 16 | 0.98 | 0.590 |
| 20 | 1.18 | 0.551 |
| 24 | 1.22 | 0.576 |
| 30 | 1.36 | 0.594 |
| 40 | 1.75 | 0.604 |

The moment grows with `t1`, and the variance picks 20 s. The
[`rises`](events.md#inversion) field makes this scan part of the fit.

`new` writes `rises` as 1, 1.5 and 2 times the scaled `t1` for an event
shallower than 70 km with a half duration of 15 s or more. The scaled `t1`
alone against that scan, on 56 events shallower than 70 km from the list in
the next section, taken largest first:

| Half duration | n | Fit | ΔMw median | Within ±0.2 | Mean abs. ΔMw | Kagan median | Under 20° | Under 30° |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 15 s or more | 15 | One `t1` | −0.08 | 67% | 0.150 | 24° | 40% | 60% |
| | | Scan | −0.04 | 80% | 0.099 | 17° | 53% | 67% |
| Under 15 s | 41 | One `t1` | −0.05 | 93% | 0.086 | 17° | 56% | 80% |
| | | Scan | −0.05 | 95% | 0.096 | 19° | 54% | 73% |

The scan helps the larger events and not the smaller ones, so the smaller ones
keep one `t1`. Deeper events do not gain either: on 13 at 70 km or more, the
mean absolute ΔMw goes from 0.111 to 0.135.

## Against the USGS catalogue

Every USGS event of M7 or more from 2015 to 2025, through `new` and `run`:

```bash
bodywave search --from 2015 --to 2025-12-31 -m 7 -n 300
bodywave new ID runs/ID
bodywave run runs/ID
```

The search lists 153 events, and all run. The 111 shallower than 70 km get
an [`[sh]`](events.md#sh) table, and 25 of them
[`rises`](events.md#inversion). On records already fetched, the 22 events that
get a `[slip]` table run in 7 s at the median and 30 s at most. The other 131
run in 0.2 s at the median and 0.6 s at most. The median event keeps 39 P
records, and the median shallow event 31 SH records besides.

Each point-source solution is compared with the USGS moment tensor that `new`
writes into the event file's `[catalogue]` table. ΔMw is bodywave's Mw minus
the Mw of the USGS moment. The Kagan angle is the smallest rotation between the
two double couples.

| Events | n | ΔMw median | Within ±0.2 | Kagan median | Under 20° | Under 30° |
| --- | --- | --- | --- | --- | --- | --- |
| All | 153 | −0.03 | 88% | 14° | 65% | 83% |
| 0–70 km deep | 111 | −0.05 | 87% | 15° | 66% | 81% |
| 70–300 km deep | 28 | −0.01 | 96% | 11° | 75% | 89% |
| 300 km or deeper | 14 | +0.01 | 79% | 20° | 43% | 86% |
| Under Mw 7.0 | 21 | −0.01 | 90% | 16° | 62% | 81% |
| Mw 7.0–7.3 | 64 | −0.03 | 94% | 12° | 75% | 89% |
| Mw 7.3–7.6 | 38 | −0.05 | 89% | 17° | 58% | 84% |
| Mw 7.6–7.9 | 20 | −0.05 | 70% | 20° | 50% | 60% |
| Mw 7.9 or more | 10 | −0.02 | 80% | 13° | 70% | 90% |

- The Mw rows use the USGS moment. It puts 21 events under 7.0 that the search
  lists at M7 or more.
- bodywave's point-source Mw is 0.03 under USGS at the median. Events at
  300 km or deeper fit a
  [window that holds pP](new-event.md#how-new-sizes-the-fit); without it their
  moment runs 0.17 low. Their four events of Mw 7.6 or more swing with the
  window length, and two of them land 0.37 and 0.29 high.
- Without the `[sh]` table, the shallow events give a Kagan median of 20°
  and 50% under 20°, with a ΔMw median of −0.03. One of them,
  `us6000f53e`, keeps a single P record and does not run without its SH.
- On the 25 events that get `rises`, the scan brings the ΔMw median from −0.13
  to −0.06 and the events within ±0.2 from 16 to 20. The Kagan median goes from
  19° to 16°, but two events turn away from USGS by more than 15°:
  `us20009x42` (44° to 67°) and `us6000rgf4` (41° to 72°).
- The subevents of a point source on a line miss part of a long rupture's
  moment, and `[slip]` recovers it. The 22 events that get the table, Mw 7.6
  or more and shallower than 70 km, give a slip ΔMw median of +0.04 with 20
  within ±0.2. Their point-source subevents give −0.06 with 17 within.
- The largest misses fall in three groups. An event inside a sequence takes
  energy from its neighbour: the M7.0 Illapel aftershock of 2015
  (`us20003k7w`, ΔMw +1.69, 108°). Ruptures across several faults fit no
  single double couple: Kaikōura 2016 (`us1000778i`, 73°). Ruptures hundreds
  of kilometres long lose moment, mechanism or both in the point source:
  Mandalay 2025 (`us7000pn9s`, ΔMw −0.30, 62°) and the M8.8 Kamchatka event
  of 2025 (`us6000qw60`, ΔMw −0.44, 68°). Their slip moments are within 0.25
  of USGS.
- With `p.min_snr = 0` and `sh.min_snr = 0`, which keep every record that
  downloads, the median event keeps 64 records against 60 and the table
  barely moves: ΔMw median −0.03, Kagan median 14°, 68% under 20°.
