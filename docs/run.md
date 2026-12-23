# Running an event

```bash
bodywave run events/atiquipa-2018   # or bodywave run inside that directory
```

Every command takes the [event file](events.md) or its directory. With neither,
it uses the `event.toml` in the current directory or the nearest parent, the way
`cargo` finds `Cargo.toml`. Every other file is read and written beside the
event file. Git tracks only the event file.

`bodywave run` does what the event file asks:

1. It fetches `stations.xml` and `waveforms.mseed` from FDSN, unless they are
   already there. `bodywave fetch` fetches them again, after a change to what
   the event file selects.
2. It converts them into `fort.1`. With no records but a `fort.1`, it uses that
   `fort.1` as it is.
3. With an [`[inversion]`](events.md#inversion) table, it builds the Green's
   functions and inverts for subevents.
4. With a [`[slip]`](events.md#slip) table, it inverts for slip on one fault
   plane.

[outputs.md](outputs.md) describes the files each step writes. The run ends with
a summary:

```text
Mw 7.07, M0 5.09e19 N m, variance 0.4650, 36 stations
Total double couple: strike 161, dip 45, rake 88
USGS Mww: M0 5.90e19 N m, Mw 7.11, 314/39/92, 40 km
Moment ratio 0.86, Kagan angle 31 degrees

Cite:
- Duran, D. (2026). Bodywave: Teleseismic Body-Wave Inversion for Earthquake Sources (Version 0.0.4) ...
- Kikuchi, M. and Kanamori, H. (1991). Inversion of complex body waves - III. ...
- Kikuchi, M. and Kanamori, H. (2003). Note on teleseismic body-wave inversion program. ...
- Kennett, B. L. N., Engdahl, E. R. and Buland, R. (1995). Constraints on seismic velocities ...
```

The citations are bodywave itself, as `CITATION.cff` gives it, the method, the
program as its manual asks, and the structure file's `citations`.

The summary, tables and station lines go to standard output. Notices, the time
of each step, the spinner and errors go to standard error, so
`bodywave run > summary.txt` keeps the results. `-q` drops the station lines
and notices.

## Skipped stations

The conversion prints one line per channel:

```text
II.ASCN.00.BHZ  skipped: no data returned
II.CMLA.00.BHZ  converted, SNR 10.0
II.EFI.00.BHZ  converted, SNR 51.8
...
IU.RCBR.00.BHZ  skipped: amplitude 22 times the network median
...
34 of 39 channels written to events/yauca-2013/fort.1
```

A station with data is skipped in three cases:

- Its signal-to-noise ratio is below `p.min_snr`. The ratio is the RMS of the
  filtered P window over the RMS of the same filtered record before it, up to
  `p.duration` seconds of it. `fetch` asks for 60 s more than the window on
  each side. A record with less than 20 s before the window has no ratio and
  is kept.
- Its peak, corrected for geometrical spreading, is more than 5 times the
  median of the stations on its component. P radiation cannot put a working
  channel that far above the rest. Yauca's good stations span 0.7 to 1.5 times
  the median.
- `stations.exclude` names it.

The Green's functions then print one line per `fort.1` station. Like the
reference, they skip a station whose onset is past its last sample.

## EarthScope login

EarthScope's dataselect answers without an account, up to 1 GiB a day for
each network address ([user limits](https://docs.earthscope.org/user-limits)).
The records of a worked event take under 1 MB. A free account raises the limit
to 1 TiB a day. To use one, log in once:

```sh
bodywave login
```

It prints an address and a code to confirm there, then keeps the login in
`~/.earthscope/bodywave/tokens.json`. The viewer's "Sign in" does the same, and
the two share the login. The EarthScope CLI keeps a login of its own, which
bodywave does not read.

`fetch` sends the token in `EARTHSCOPE_TOKEN` when it is set, and otherwise
the stored login, renewed when it is within five minutes of expiry. Only
earthscope.org hosts get the token. When EarthScope refuses to renew a login,
bodywave removes it and asks you to log in again.

## Sweep

`bodywave sweep` converts the records as `run` does, then inverts for subevents
once per structure, a file or a
[built-in name](events.md#built-in-structures):

```bash
bodywave sweep events/yauca-2013 -s ak135 crust1 structures/*.toml prem-ocean
```

```text
USGS Mww: M0 5.00e19 N m, Mw 7.07, 125/67/87, 45 km
structure               Mw M0/e19 ratio    var. strike/dip/rk  kagan
ak135                 6.91   2.96  0.59  0.3941     132/55/96     14
crust1                6.92   3.03  0.61  0.4215    118/52/100     23
arequipa-2001         6.88   2.59  0.52  0.4956     128/53/98     17
chimbote-1996         6.86   2.48  0.50  0.4285    118/52/104     26
crust1-atiquipa       6.92   2.99  0.60  0.4138    120/53/100     22
prem-ocean            6.98   3.70  0.74  0.5248    129/53/101     19
events/yauca-2013/sweep.csv written
```

With no structure named, it sweeps the three built-in ones.

`ratio` is the total moment over the catalogue's. `kagan` is the smallest
rotation, in degrees, between the total double couple and the catalogue's. Both
need the [`[catalogue]`](events.md#catalogue) table.

Each run writes its files into a directory beside the event file, named for the
structure file or the built-in name. The same rows go to `sweep.csv` beside the
event file, with the moment in N m and empty `ratio` and `kagan` cells when the
event file has no catalogue.

[results.md](results.md#findings) compares the structures on the worked
events.
