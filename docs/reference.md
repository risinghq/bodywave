# Reference programs

`reference/` holds the Kikuchi and Kanamori inversion package from the ETAL
distribution of the Earthquake Research Institute, University of Tokyo
(<https://wwweic.eri.u-tokyo.ac.jp/ETAL/KIKUCHI/>). The manual,
`reference/manual.pdf`, says the package may be freely copied; work that uses it
acknowledges M. Kikuchi and H. Kanamori.

## Build and regenerate the goldens

```bash
make -C reference            # programs in reference/build/bin/
make -C reference golden     # reruns both examples into reference/golden/
```

The build needs gfortran. [reference/Makefile](../reference/Makefile) compiles
`subroutine/*.f` into `mylib.a`, then links each program in `main/` against
it.

[reference/regenerate-golden](../reference/regenerate-golden) runs each example
in a scratch directory and copies every file the programs wrote, plus their
console output as `stdout`, into `reference/golden/<case>/`. Two runs give
identical bytes. `--inputs DIR` takes the four waveform and structure files
from `DIR`, and `--out DIR` writes the cases under `DIR`; the parity test uses
both.

| Case | Input | Chain | Result in `stdout` |
| --- | --- | --- | --- |
| `denali` | `fort.1`, `fort.2` | `green`, `inversion`, `graphics`, `inversion2`, `graphics2`, `plotcm` | Mw 7.78, variance 0.2606 |
| `peru` | `fort.1.Peru`, `fort.2.Peru` | `green3`, `inversion3`, `graphics3`, `mom3`, `gr3` | Mw 8.25, maximum slip 5.33 m |

## Program chains

Each program reads and writes fixed `fort.N` names in the working directory.
Most open their parameter file `i_<program>` themselves; `graphics`,
`graphics2` and `inversion2` read it from stdin.

| Program | Reads | Writes |
| --- | --- | --- |
| `green` | `fort.1`, `fort.2`, `i_green` | `fort.3` (Green's functions, binary) |
| `inversion` | `fort.1`, `fort.3`, `i_inversion` | `fort.16` (subevents), `fort.4` |
| `graphics` | `fort.4`, stdin | `plot8` (PostScript) |
| `inversion2` | `fort.1`, `fort.2`, stdin | `fort.24`, `fort.26` |
| `graphics2` | `fort.24`, stdin | `plot28` (PostScript) |
| `plotcm` | `fort.1`, `fort.3`, `i_plotcm` | `plot_cm.ps` |
| `green3` | `fort.1`, `fort.2`, `i_green3` | `fort.33` (binary) |
| `inversion3` | `fort.1`, `fort.33`, `i_inversion3` | `fort.36`, `fort.34` |
| `graphics3` | `fort.34`, `i_graphics3` | `plot38.ps` |
| `mom3` | `fort.1`, `fort.2`, `i_mom3` | `fort.24`, `fort.37` (slip in space and time) |
| `gr3` | `fort.1`, `fort.24`, `i_gr3` | `plot3.ps`, `fort.46` (slip of each cell) |
| `plotw` | `fort.1`, `i_plotw` | `plot_w.ps` |
| `gregra` | `fort.3`, `i_gregra` | `plot_g.ps` |

`conv.sac.farm` and `conv.sac.iris` turn SAC records into `fort.1`, using the
J-B tables `jb.ptime`, `jb.stime` and `jb.table`. `rotSH` rotates horizontal
records to SH. `lists` and `listg` print `fort.1` and `fort.3`. The scripts in
`reference/workflow/` (`mk_conv.farm.pl`, `rdseed2sac`, `sacmacro`) drove that
conversion with rdseed and SAC. [architecture.md](architecture.md#prep)
describes the port of `conv.sac.farm`.

## Input files

`fort.1` holds one block per station after a header line with the event: ID,
station name, then azimuth, back azimuth, distance, slowness, geometrical
factor and `ix0`; the `im ib ic` and `izp izz ip` flags; magnification and
normalisation; maximum amplitude, sample count and sample interval; then the
samples. `fort.2` holds the structure: an ID line, then `TQP`, `TQS` and the
source layers, the receiver layers, and the PP bounce layers. The manual gives
every field.

## Changes from the distribution

- `main/conv.sac.iris.f`: in `GEOM`, `IMPLICIT REAL*8` moved above the
  `PARAMETER` statement. gfortran rejects the original order.
- `subroutine/sub.solvers.f` replaces the four Numerical Recipes routines the
  programs called, whose licence forbids sharing them. `spdinv` inverts the
  normal-equation matrix by Cholesky factorisation in double precision, in
  `inversion`, `inversion2` and `plotcm`. `symeig3` finds the eigensystem of a
  moment tensor by cyclic Jacobi rotations in double precision, for `eig1`.
  Against the original denali run, `fort.16` and the stdout summary are
  unchanged. Single-precision words in `fort.4` and `fort.24` differ by at
  most 0.16 % relative. In two `plot28` beachballs, one compression-grid point
  that sits on a nodal line changes side.
- `subroutine/sub.solvers.f` also replaces the Lawson-Hanson `nnls` (JPL,
  1973), which carries no licence. `fnnls` solves the nonnegative least
  squares in `mom3` with the same active-set method, run on the normal
  equations in double precision (Bro and de Jong 1997). Against the
  original peru run, the same 201 of 320 coefficients are positive, each
  moves by at most 7e-7 of the largest, and `fort.37`, `plot3.ps` and the
  stdout summary are unchanged. `mom3` now stops when the solver does not
  converge.
- The build uses `-fno-automatic -finit-local-zero`. The code reads locals
  before it sets them and expects them to keep their values between calls.
  Without the flags, `plotcm`, `mom3` and `gr3` give different output on each
  run.

## Parity tests

These tests in [crates/bodywave/tests/](../crates/bodywave/tests/) compare the
Rust with the Fortran. They need gfortran.

[parity.rs](../crates/bodywave/tests/parity.rs) parses the four example inputs,
writes them back with the Rust writers, and runs
[regenerate-golden](../reference/regenerate-golden) on the result. Every output
file must equal its golden byte for byte. A change of 0.01 km/s in one layer
velocity changes all nine Denali outputs, so a writer that loses precision
fails the test.

[prep.rs](../crates/bodywave/tests/prep.rs) builds a copy of `conv.sac.farm`
whose `fort.22` formats print nine significant digits, enough to identify an
`f32`. It writes six synthetic SAC records and a station inside 30 degrees, and
runs the copy and `convert` on them for three output quantities and depths.
Every value must be equal. A one-ulp change in pi fails it.

[green.rs](../crates/bodywave/tests/green.rs) requires `base` on the Denali
example and `fixed` on the Peru example to write the golden `fort.3` and
`fort.33` byte for byte. The goldens hold only P vertical and SH records on GDSN
instruments without poles, so the test also builds `green` with an SV `tp`
patched in. It runs that build on Denali stations rewritten to SV, PP,
horizontal components, WWSSN and poles and zeros, over four depths, under two
structures. Every sample must match.

[inversion.rs](../crates/bodywave/tests/inversion.rs) requires `invert` on the
Denali example to write the golden `fort.16`, `fort.4` and summary line byte for
byte. The golden runs one basis, one time function and one depth, so the test
also builds the reference `inversion` and runs both on Denali over six cases.
The cases cover every basis and time function, points and lines, one and three
depths, one to thirteen subevents, and stations left out by weight 0.

[slip.rs](../crates/bodywave/tests/slip.rs) requires `slip::invert` on the Peru
example to write its golden files. The golden fits GDSN P and SH records with
one grid, so the test also runs the reference `mom3`, with the same `tp` patch
as `green`. Its cases cover WWSSN, SV and horizontal P records, a station left
out by weight, one past its record, sample intervals that do not match, and
grids from one cell to a hypocentre on the edge.
