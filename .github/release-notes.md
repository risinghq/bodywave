bodywave 0.0.3 is out.

bodywave has a viewer. It lists the events in a folder, runs each event's
inversions when you select it, and draws the figures as each stage finishes:
the moment rate, the grid, the mechanisms, the waveform fits and the slip
map. It reads the event folders and writes nothing to them.

- On the desktop, download `bodywave-viewer` for Linux, macOS or Windows
  below. `bodywave-viewer DIR` opens the events in `DIR`, and
  `bodywave-viewer` alone opens `events`.
- In the browser, https://bodywave.rising.sh runs the worked events, with the
  slip search on all your cores.

Each archive below carries a build provenance attestation. Check one with
`gh attestation verify FILE --repo risinghq/bodywave`.

The library builds without the command line, and for WebAssembly, with
`default-features = false`.

Install the command line with `uv tool install bodywave`,
`pip install bodywave` or `cargo binstall bodywave`, or download a binary
below.

Report problems at https://github.com/risinghq/bodywave/issues.
