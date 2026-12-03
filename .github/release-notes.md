bodywave 0.0.4 is out.

The viewer now installs like any desktop app. It has its own name and
icon. Download it below: `setup.exe` for Windows, a `dmg` for macOS on
Apple silicon or Intel, and an `AppImage` or a `deb` for Linux. The viewer
downloads events itself. It fetches the worked events from the site, or it
lists USGS events with a moment tensor, in Peru from M6 or worldwide from
M7.5. Pick one, and it writes the event file and downloads the records. It
runs an event's inversions when you select it.

EarthScope requires a login for its records from 2026-12-15. Sign in from
the viewer, or run `bodywave login` on the command line. Both store the login
where `bodywave fetch` reads it.

Each event file now places its CRUST1.0 cell under GMRT's surface at the
epicentre. The worked events in docs/results.md were run again under it.

https://bodywave.rising.sh shows the worked events, with their figures and
files, laid out like the viewer and readable on a phone.

The installers are not signed. Windows asks you to confirm with "More info",
then "Run anyway". On macOS, open the app once, then allow it under System
Settings, Privacy & Security, "Open Anyway".

Each file below carries a build provenance attestation. Check one with
`gh attestation verify FILE --repo risinghq/bodywave`.

Install the command line with `uv tool install bodywave`,
`pip install bodywave` or `cargo binstall bodywave`, or download a binary
below.

Report problems at https://github.com/risinghq/bodywave/issues.
