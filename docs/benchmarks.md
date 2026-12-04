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
| Arequipa 2001 | 2.2 [1] | 4.86 | 4.95 | 1.24 | 4.89 |
| Pisco 2007 | 1.9 [2] | 2.33 | 2.24 | 0.68 | 1.84 |

- The slip inversion matches the USGS moment for Arequipa within 1 percent
  and recovers 79 percent of it for Pisco, more than Yamanaka's 1.9.
- The point-source subevents recover a quarter of the moment for Arequipa
  and under a third for Pisco. Doubling the length of their grid line does
  not recover it: Arequipa reaches 0.33 of the USGS moment and Pisco falls to
  0.14.
- Kikuchi and Yamanaka give 309/21/61 for Arequipa. The shallow plane of
  bodywave's total double couple is 310/27/76
  ([results.md](results.md#larger-events)).

1. Kikuchi, M. and Yamanaka, Y. (2001). EIC seismological note No. 105, revised
   2001-07-12. <http://wwweic.eri.u-tokyo.ac.jp/EIC/EIC_News/105E.html>
2. Yamanaka, Y. (2007). NGY seismological note No. 3, as cited by Lay, T.,
   Ammon, C. J., Hutko, A. R. and Kanamori, H. (2010). Effects of kinematic
   constraints on teleseismic finite-source rupture inversions: Great
   Peruvian earthquakes of 23 June 2001 and 15 August 2007. Bull. Seism.
   Soc. Am., 100, 969-994. <https://doi.org/10.1785/0120090274>

## Against the USGS catalogue

Every USGS event of M7 or more from 2015 to 2025, through `new` and `run`
with their defaults:

```bash
bodywave search --from 2015 --to 2025-12-31 -m 7 -n 300
bodywave new ID runs/ID
bodywave run runs/ID
```

The search lists 153 events, and all run. The 111 shallower than 70 km get
an [`[sh]`](events.md#sh) table. On records already fetched, the 22 events
that get a `[slip]` table run in 7 s at the median and 20 s at most; the
other 131 run in 0.2 s at the median and 0.5 s at most. The median event
keeps 39 P records, and the median shallow event 31 SH records besides.

Each point-source solution is compared with the USGS moment tensor that `new` writes into
the event file's `[catalogue]` table. ΔMw is bodywave's Mw minus the Mw of the
USGS moment. The Kagan angle is the smallest rotation between the two double
couples.

| Events | n | ΔMw median | Within ±0.2 | Kagan median | Under 20° | Under 30° |
| --- | --- | --- | --- | --- | --- | --- |
| All | 153 | −0.04 | 88% | 14° | 67% | 82% |
| 0–70 km deep | 111 | −0.05 | 85% | 15° | 66% | 82% |
| 70–300 km deep | 28 | −0.02 | 100% | 12° | 79% | 86% |
| 300 km or deeper | 14 | +0.01 | 86% | 20° | 50% | 79% |
| Mw 7.0–7.3 | 63 | −0.04 | 95% | 12° | 78% | 89% |
| Mw 7.3–7.6 | 38 | −0.05 | 89% | 14° | 66% | 87% |
| Mw 7.6–7.9 | 22 | −0.08 | 73% | 19° | 50% | 59% |
| Mw 7.9 or more | 10 | −0.06 | 50% | 18° | 50% | 80% |

- bodywave's point-source Mw is 0.04 under USGS at the median. Events at
  300 km or deeper fit a window that holds pP ([events.md](events.md));
  without it their moment runs 0.17 low. Their four events of Mw 7.6 or more
  swing with the window length, and two of them land 0.37 high.
- Without the `[sh]` table, the shallow events give a Kagan median of 19°
  and 55% under 20°, with a ΔMw median of −0.04.
- The subevents of a point source on a line miss part of a long rupture's
  moment, and `[slip]` recovers it. The 22 events that get the table, Mw 7.6
  or more and shallower than 70 km, give a slip ΔMw median of +0.10 with 20
  within ±0.2. Their point-source subevents give −0.14 with 13 within.
- The largest misses fall in three groups. An event inside a sequence takes
  energy from its neighbour: the M7.0 Illapel aftershock of 2015
  (`us20003k7w`, ΔMw +1.69, 108°). Ruptures across several faults fit no
  single double couple: Kaikōura 2016 (`us1000778i`, 92°). Ruptures hundreds
  of kilometres long lose moment, mechanism or both in the point source:
  Mandalay 2025 (`us7000pn9s`, ΔMw −0.44, 68°) and the M8.8 Kamchatka event
  of 2025 (`us6000qw60`, ΔMw −0.65, 62°). Their slip moments are within 0.25
  of USGS.
- With `p.min_snr = 0` and `sh.min_snr = 0`, which keep every record that
  downloads, the median event keeps 64 records against 60 and the table
  barely moves: ΔMw median −0.05, Kagan median 14°, 65% under 20°.
