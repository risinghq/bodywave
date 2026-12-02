# Benchmarks

Speed against the reference Fortran, run times on the worked events, and the
solutions against published Kikuchi-Kanamori ones. Every number here was
measured on 2026-12-02 on an Intel Core i5-4570 (4 cores, 3.2 GHz).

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

[examples/denali.rs](../examples/denali.rs) runs `green` and `inversion` on
the Denali example in [reference/](../reference/), in Rust and in the
reference programs, which make builds with gfortran 15.2 and `-O`. Both give
the same numbers; [reference.md](reference.md) describes the tests that check
it. The Fortran times include starting each program and reading and writing
its `fort.N` files; the Rust times are the library calls alone.

## Worked events

`bodywave run` prints each step's time. The release build, on a fresh copy of
each event file in [events/](../events/):

| Event | Fetch | Prep | Invert | Slip | Total |
| --- | --- | --- | --- | --- | --- |
| `yauca-2013` | 5.6 s | 0.0 s | 0.0 s | 1.4 s | 7.0 s |
| `yauca-2018` | 5.9 s | 0.1 s | 0.0 s | 3.5 s | 9.5 s |
| `yauca-2024` | 8.2 s | 0.1 s | 0.0 s | 6.9 s | 15 s |
| `arequipa-2001` | 4.9 s | 0.1 s | 0.5 s | | 5.5 s |
| `pisco-2007` | 6.5 s | 0.1 s | 0.2 s | | 6.9 s |
| `loreto-2019` | 12 s | 0.1 s | 0.1 s | | 12 s |

- Fetch is the download from the FDSN services, and its time is theirs. A
  second `run` reuses the records: `arequipa-2001` then takes 0.6 s.
- Green and plot take under 0.05 s on every event.
- Slip is the `[slip]` inversion, which only the Atiquipa event files ask
  for. Its ABIC search inverts once for each smoothing weight it tries, so
  it takes the longest of the computed steps.
- No run used more than 21 MB of memory.

## Against published solutions

[results.md](results.md) compares every solution with the USGS W-phase one.
Kikuchi and Yamanaka's rapid body-wave solutions cover two of the worked
events:

| Event | Published M0 | Published strike/dip/rake | bodywave M0 | bodywave strike/dip/rake |
| --- | --- | --- | --- | --- |
| Arequipa 2001 | 2.2 × 10²¹ N m [1] | 309/21/61 | 1.24 × 10²¹ N m | 310/27/76 |
| Pisco 2007 | 1.9 × 10²¹ N m [2] | | 0.68 × 10²¹ N m | 334/30/69 |

The bodywave planes are the shallow nodal planes of the total double
couples in [results.md](results.md#larger-events).

- The mechanisms agree: the Arequipa planes differ by 1 degree in strike, 6
  in dip and 15 in rake.
- bodywave recovers 56 percent of the published moment for Arequipa and 36
  percent for Pisco. Both published solutions are finite-fault slip models,
  with a 107 s source for Arequipa; bodywave inverts these two for
  point-source subevents.
- On the Atiquipa events the slip inversion comes closer to the USGS moment
  than the subevents do ([results.md](results.md#slip)).

1. Kikuchi, M. and Yamanaka, Y. (2001). EIC seismological note No. 105, revised
   2001-07-12. <http://wwweic.eri.u-tokyo.ac.jp/EIC/EIC_News/105E.html>
2. Yamanaka, Y. (2007). NGY seismological note No. 3, as cited by Lay, T.,
   Ammon, C. J., Hutko, A. R. and Kanamori, H. (2010). Effects of kinematic
   constraints on teleseismic finite-source rupture inversions: Great
   Peruvian earthquakes of 23 June 2001 and 15 August 2007. Bull. Seism.
   Soc. Am., 100, 969-994. <https://doi.org/10.1785/0120090274>
