bodywave 0.0.2 is out.

EarthScope's dataselect service, bodywave's default source of records,
refuses anonymous downloads from 2026-12-15. bodywave now logs in to it. Log
in once with the EarthScope CLI:

```sh
uvx --from earthscope-cli es login
```

`bodywave fetch` and `bodywave run` then send that login, and renew it when
it is about to expire. An access token in `EARTHSCOPE_TOKEN` takes its place.
Only earthscope.org hosts get the token, and a refused download says how to
log in. Station metadata needs no login.

Install it with `uv tool install bodywave`, `pip install bodywave` or
`cargo binstall bodywave`, or download a binary for Linux, macOS or Windows
below.

Report problems at https://github.com/risinghq/bodywave/issues.
