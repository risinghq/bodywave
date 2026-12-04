# bodywave-core

The library behind the [`bodywave`](https://crates.io/crates/bodywave)
command: the Kikuchi-Kanamori teleseismic body-wave inversion, the Green's
functions, the slip inversion, the record preparation, the figures and the
file formats of the Fortran package it replaces.

```toml
[dependencies]
bodywave-core = "0.0.4"
```

The `net` feature adds the catalogue, station and record requests and the
EarthScope login. Without it the crate does no network I/O.

`pipeline` runs an event file the way `bodywave run` does, without writing a
file: it returns the outputs and figures for the caller to write or show.

The [repository](https://github.com/risinghq/bodywave) holds the command, the
viewer, the documentation and the reference package the crate is tested
against.
