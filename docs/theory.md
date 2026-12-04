# Theory

`bodywave` fits teleseismic body waves with two source models. `inversion`
represents the earthquake as a few point subevents, each with its own onset,
position and moment tensor (Kikuchi and Kanamori 1982, 1991). `slip`
represents it as slip on one fault plane divided in cells (Kikuchi and
Kanamori 2003, `mom3`). Both rest on the same Green's functions and both
solve a linear least-squares problem for moments, searching over what is not
linear. This page gives the model, the equations and the file that computes
each one.

Notation: `d` is the data vector, `G` the matrix of synthetics, `m` the
moments, `ᵀ` the transpose. Axes are x north, y east, z down.

## Data

`prep` turns each record into ground displacement, velocity or acceleration
([events.md](events.md), `output`), band-passes it and resamples it. The
inversion fits a window of `length` seconds from each station's onset.

Each station's samples are multiplied by its weight from the event file and by
a scale factor of the station. The misfit is then the plain sum of squares
over every sample of every station:

```
E(m) = Σ_j Σ_t (d_j(t) − s_j(t; m))²
```

This treats every weighted sample as an independent error of one variance.
Nothing in the misfit models the error of the Green's functions themselves.

## Green's functions

A Green's function is the record a unit moment-tensor element at a source
point would leave at a station. [crates/bodywave/src/green/mod.rs](../crates/bodywave/src/green/mod.rs)
computes it in the frequency domain as a product of factors, then transforms
it back to time:

- **Radiation.** The far-field P, SV and SH amplitudes of a double couple
  leaving the source, both down-going and up-going
  ([radiation.rs](../crates/bodywave/src/green/radiation.rs)).
- **Source structure.** The source sits in a stack of flat layers. Haskell
  propagator matrices give the waves the layers send down to the receiver:
  the direct wave plus its reflections at the surface and the layer
  boundaries above the source, such as pP and sP
  ([propagator.rs](../crates/bodywave/src/green/propagator.rs)). These depth phases arrive a
  few seconds after P and are what fixes the depth.
- **Receiver structure.** A second layer stack turns the incoming wave into
  vertical or horizontal motion at the surface.
- **Attenuation.** A Futterman-type filter `exp(i 2f t* ln(i f / s))` with
  `t*` from the structure file (`tq_p`, `tq_s`): its amplitude is
  `exp(−π f t*)` and its phase disperses logarithmically
  ([response.rs](../crates/bodywave/src/green/response.rs), `qfm`).
- **Instrument.** The response from poles and zeros, or the WWSSN response.
- **Spreading.** Geometrical spreading and slowness from ray tracing through
  the Jeffreys-Bullen velocity profile, and travel times from its tables
  ([crates/bodywave/src/prep/earth.rs](../crates/bodywave/src/prep/earth.rs)). The amplitude carries
  `1/(4πρv³)` of the half-space under the source.

`green` computes the six base elements for each station's phase at each depth
of a line of depths down the fault dip. They are, in order, Mxy, Mzz−Myy, Myz, Mzx,
Mzz−Mxx and the isotropic Mxx+Myy+Mzz. Any moment tensor is a weighted sum of
them, so a synthetic is linear in its moments.

## Point subevents

### The model

The source is `ne` subevents. Subevent `s` has an onset `τ_s`, a point on the
horizontal grid `l_s`, a depth `k_s` and weights `a_s` on the `nm` base
elements of the chosen basis:

```
s_j(t) = Σ_s Σ_n a_sn · W_jn(t − τ_s − Δ_j(l_s, k_s); k_s) ∗ f(t)
```

`W_jn` is element `n`'s Green's function at station `j` and `f` the source
time function. `Δ_j` is the extra travel time from the grid point, for a ray
of slowness `p` leaving at azimuth `φ_j`:

```
Δ_j = −r p cos(φ_j − φ_l) − h_k (η sin δ + p cos δ sin(φ_j − φ_l)),
η = √(1/v² − p²)
```

with `r` the distance of the point from the hypocentre along azimuth `φ_l`,
`h_k` the offset down dip `δ`, and `v` the velocity at the source
([crates/bodywave/src/inversion/mod.rs](../crates/bodywave/src/inversion/mod.rs), `delay`). The onset moves
in whole samples, which fixes `τ_s`, `l_s` and `k_s` to a grid. Only `a_s` is
continuous.

The basis sets `nm` ([crates/bodywave/src/formats/inversion.rs](../crates/bodywave/src/formats/inversion.rs),
`Basis`):

| `basis` | Elements | Constraint |
| --- | --- | --- |
| `deviatoric` | the five deviatoric | none |
| `double-couple` | the five deviatoric | zero determinant |
| `strike-slip` | Mxy, Mxx−Myy | none |
| `moment-tensor` | all six | none |
| `vertical-double-couple` | four | zero determinant, a vertical nodal plane |

### Iterative deconvolution

Kikuchi and Kanamori (1982) find the subevents one at a time. Each one is the
best single subevent that explains what the earlier ones left. For a trial
onset, point and depth, the moments solve the normal equations:

```
A a = b,
A_nm = Σ_j Σ_t W_jn(t) W_jm(t),
b_n  = Σ_j Σ_t W_jn(t − τ − Δ_j) x_j(t)
```

where `x_j` is the residual record. `A` does not depend on the onset or the
point, so `bodywave` inverts it once per depth. `b` is a cross-correlation,
computed for every lag at once before each subevent's search. The best fit
removes

```
ΔE = bᵀ A⁻¹ b
```

from the squared residual. The search scans every depth, point and onset, from
the earliest the rupture could reach the point (its distance over
`max_velocity`) to the latest the subevent's `spans` allows. It keeps the one
of largest `ΔE` and subtracts its synthetic from every record.

With a double-couple basis the free solution `a` is replaced by the tensor
`a′` of zero determinant nearest to it in the metric `A`. That costs

```
(a′ − a)ᵀ A (a′ − a)
```

which is subtracted from `ΔE` before the comparison.

### Refitting

With more than one subevent, two more rounds follow (Kikuchi and Kanamori
1991). Each round puts subevent `s` back into the residual and searches for
it again, against the records with the others removed. In the third round, a
subevent keeps its place unless a new one fits better than the old one
rescaled. The rounds let an early subevent give back what a later one
explains better.

### What `inversion` reports

The variance is the residual power over the data power, `Σ x² / Σ d²`, so
0 is a perfect fit and 1 explains nothing. `fort.16` lists it after each
subevent of the first round, as a convergence curve.

The total moment tensor is the sum of the subevents'. Its error estimate adds
one standard deviation to each element, `√(A⁻¹_nn σ̂²)`, with
`σ̂² = Σ x² / (N − nm · ne)` and `N` the samples fitted, then reports how far
the moment, strike, dip and rake move. It takes the errors as independent and
equal, as the misfit does, so it understates the error when they are
correlated.

The mechanism comes from the eigenvectors of the total tensor
([crates/bodywave/src/inversion/mechanism.rs](../crates/bodywave/src/inversion/mechanism.rs)), and
`Mw = (log₁₀ M₀ − 9.1) / 1.5` with `M₀` in N m.

## Slip on a fault plane

### The model

`slip` fixes the fault plane and the rupture front, and solves only for the
moment of each piece ([crates/bodywave/src/slip/mod.rs](../crates/bodywave/src/slip/mod.rs)). The plane, of
strike `φ` and dip `δ`, is divided in `nx` by `ny` cells. Each cell slips in
two directions, at the mean rake ±45°. Its slip rate in each direction is a
sum of `nw` triangles, one per time window. Window `w` of a cell at `(x, y)`
km from the hypocentre, along strike and down dip, starts at

```
t = √(x² + y²) / V + delay + w · lag
```

with `V` the rupture velocity. Every combination of cell, direction and window
is a column of `G`, so the model has `M = 2 nx ny nw` moments. A column is the
point-source synthetic of the cell's depth and rake, delayed by `t` and by
the cell's travel-time offset, the same `Δ` as for subevents with `x` along
strike and `y` down dip.

Slip runs one way, so the moments are nonnegative:

```
minimise |G m − d|²  subject to  m ≥ 0
```

[crates/bodywave/src/slip/nnls.rs](../crates/bodywave/src/slip/nnls.rs) solves this by the Lawson and Hanson
active-set method on the normal equations (Bro and de Jong 1997). A cell's
moment is the vector sum of its two directions, and its slip is that moment
over `μ` times the cell's area, `μ` the rigidity of the source layer.

### Smoothing

A free fit puts slip on whatever cells reduce the misfit most, in patterns the
stations cannot resolve. A prior on the roughness of the slip removes them.
[crates/bodywave/src/slip/roughness.rs](../crates/bodywave/src/slip/roughness.rs) builds two operators:

- `Ds`, the Laplacian between cells: 4 on a moment, −1 on the same direction
  and window in each of the four neighbouring cells (Ide, Takeo and Yoshida
  1996; Yoshida et al. 1996). Past a fixed edge the slip is taken as zero. Past
  a free edge the cell is mirrored, so slip may reach that edge.
- `Dt`, the second difference between a cell's windows: 2 on a moment, −1 on
  the window before and after. The slip rate is taken as zero before the first
  window and after the last.

They enter as extra rows of the system, with the data rows on top:

```
| G    |       | d |
| βs Ds| m  ≈  | 0 |
| βt Dt|       | 0 |
```

The weights in the event file are relative. `βs² = smoothing · (Σ G²) / (Σ Ds²)`,
the sums over every entry, so `smoothing = 1` puts the roughness rows on the
scale of the data rows; `βt` is the same with `temporal`.

### Choosing the weights: ABIC

Too little smoothing fits the noise; too much smears the slip. Akaike's
Bayesian information criterion picks the weights from the data (Akaike 1980;
Yabuki and Matsu'ura 1992). Take the errors as Gaussian of variance `σ²`, and
the roughness `Ds m` and `Dt m` as Gaussian of variances `σ²/βs²` and
`σ²/βt²`. The marginal likelihood of the weights, with `m` integrated out and
`σ²` at its maximum, gives

```
ABIC(βs, βt) = N ln s − ln det P + ln det(GᵀG + P) + constant,
P = βs² DsᵀDs + βt² DtᵀDt
```

where `N` is the data rows and `s` the squared residual of the stacked system
at its solution (Fukahata, Yagi and Matsu'ura 2003). The weights of least
ABIC are the most probable.

[crates/bodywave/src/slip/abic.rs](../crates/bodywave/src/slip/abic.rs) evaluates this.
[crates/bodywave/src/slip/mod.rs](../crates/bodywave/src/slip/mod.rs), `search`, tries each weight on
`10^(k/4)` for `k` from −12 to 8, and `temporal = 0`. It first sweeps
`smoothing` at `temporal = 0`, then alternates: the best `temporal` at the current `smoothing`, the best
`smoothing` at that `temporal`, until neither moves or five rounds pass.

The formula assumes the Gaussian solution. `slip` uses the nonnegative one, so
its residual is larger than the formula expects where the constraint binds.
Fukuda and Johnson (2008) show that positivity biases ABIC towards less
smoothing.

### A tsunami record

P waves resolve the rupture's timing well and its slip near the trench
poorly; a tsunami record does the reverse. The two are fitted jointly by
adding the record's samples as data rows. A cell's sea level at the gauge
is linear in its slip: `η = slip (cos r · η0 + sin r · η90)`, where `η0` and
`η90` are the cell's rows for 1 m of slip at rake 0 and 90 and `r` the
subevent's rake. A subevent's moment `M` is slip `M / (μ A)`, with the
rigidity `μ` of the source layer and the cell area `A`. So each subevent's
column holds `η / (μ A)`, the same for each of its time windows: the
tsunami's period is long beside the rupture.

The record's rows are scaled by `s = w √(x̄ / Σ o²)`, where `x̄` is the
mean over stations of `Σ x²` and `o` the record. Weight `w = 1` gives the
record the energy of an average station. The ABIC's residual includes the
record's scaled residual, so the smoothing is chosen for both data sets.
The reported variance is the stations' alone, so it stays comparable to a
P-only run.

### Resolution

`slip::forward` computes the records a given slip would leave, with the same
`G`. Inverting them shows which patterns the stations resolve. The tests
recover a checkerboard of single 30 km cells on the Peru grid with 5% noise
([crates/bodywave/tests/slip.rs](../crates/bodywave/tests/slip.rs), `search_recovers_a_checkerboard`).

## References

- Akaike, H. (1980). Likelihood and the Bayes procedure. In *Bayesian
  Statistics*, 143–166. University Press, Valencia.
- Bro, R. and de Jong, S. (1997). A fast non-negativity-constrained least
  squares algorithm. *J. Chemometrics*, 11, 393–401.
- Fukahata, Y., Yagi, Y. and Matsu'ura, M. (2003). Waveform inversion for
  seismic source processes using ABIC with two sorts of prior constraints:
  comparison between proper and improper formulations. *Geophys. Res. Lett.*,
  30, 1305.
- Fukuda, J. and Johnson, K. M. (2008). A fully Bayesian inversion for
  spatial distribution of fault slip with objective smoothing. *Bull. Seismol.
  Soc. Am.*, 98, 1128–1146.
- Ide, S., Takeo, M. and Yoshida, Y. (1996). Source process of the 1995
  Kobe earthquake. *Bull. Seismol. Soc. Am.*, 86, 547–566.
- Kikuchi, M. and Kanamori, H. (1982). Inversion of complex body waves.
  *Bull. Seismol. Soc. Am.*, 72, 491–506.
- Kikuchi, M. and Kanamori, H. (1991). Inversion of complex body waves—III.
  *Bull. Seismol. Soc. Am.*, 81, 2335–2350.
- Kikuchi, M. and Kanamori, H. (2003). Note on teleseismic body-wave
  inversion program. The manual in [reference/](../reference/).
- Lawson, C. L. and Hanson, R. J. (1974). *Solving Least Squares Problems*.
  Prentice-Hall.
- Yabuki, T. and Matsu'ura, M. (1992). Geodetic data inversion using a
  Bayesian information criterion for spatial distribution of fault slip.
  *Geophys. J. Int.*, 109, 363–375.
- Yoshida, S., Koketsu, K., Shibazaki, B. et al. (1996). Joint inversion of
  near- and far-field waveforms and geodetic data for the rupture process of
  the 1995 Kobe earthquake. *J. Phys. Earth*, 44, 437–454.
