# Site

[apps/site/](../apps/site) is a static Solid app at
<https://bodywave.rising.sh/>. It runs an inversion in the browser and shows
events run ahead of time. [development.md](development.md) gives the commands
that build and check it.

## Events

The site holds two sets of events:

- `events/`: the worked events, tuned by hand.
- `catalogue/`: the large earthquakes since 2000, run with the settings
  [`bodywave new`](new-event.md#how-new-sizes-the-fit) writes.

`catalogue/` holds the earthquakes USGS lists at 7.8 and over. It leaves out
the worked ones, and those whose solution has a variance above 0.85. There the
model explains too little of the records, often because a larger earthquake was
still shaking the stations. `catalogue/usgs.json` gives the USGS id and
magnitude of every event in both sets.

[events.ts](../apps/site/events.ts) is a Vite plugin. At build time it copies
the files of both sets into the build under `/events/NAME/`, and gives the
pages each event's name, magnitude and file list as the `virtual:events`
module. `/events.json` lists the worked events only, for viewers up to 0.0.4.

The deploy runs every event with the current library. It keeps the outputs in
the Actions cache, so a change to the site alone does not run them again.

## Pages

[router.ts](../apps/site/src/router.ts) maps the routes:

| Route | Page |
| --- | --- |
| `/` | "Find an earthquake": the past year's earthquakes of magnitude 7 and over, a search of the USGS catalogue, and the large earthquakes with our magnitude beside the USGS one. A result opens at `/NAME` when the site holds that event, else at `/run/:id`. |
| `/run` | Where the [sign-in](#earthscope-sign-in) returns. Opened by itself, it is the same page as `/`. |
| `/run/:id` | One event to analyse, with the crust model and the event file under "Advanced". Its own URL lets a link share the run. |
| `/NAME` | One event of either set. |

An event's page gives its magnitude, depth, moment, variance, mechanism and
crust structure, then the slip figure, or the subevents when there is no slip.
The moment tensor and stations, the waveform fit, the terms and the files are
closed sections. The page says when an event was not tuned by hand. It fetches
`solution.json` and `slip.json` at once, and the waveforms when the reader
opens the fits.

A sidebar lists the worked events. On a phone a select takes its place.

## Running in the browser

A run happens in a Web Worker ([worker.ts](../apps/site/src/worker.ts)), which
loads the wasm build of the library from `crates/bodywave-wasm`:

1. The wasm `invert(event, structure, token, report)` calls `report` as each
   stage starts: `stations`, `records`, `waveforms`, `green` and `invert`.
   `token` is the access token of a signed-in reader, or nothing.
2. [engine.ts](../apps/site/src/engine.ts) passes those messages to the page.
3. [pages/run.tsx](../apps/site/src/pages/run.tsx) shows them as a stage list,
   then the result with the `bodywave run <id>` command and a link to the
   viewer releases.

[errors.ts](../apps/site/src/errors.ts) turns an engine error into a plain
message and keeps the original text under "Details". It knows EarthScope's
daily limit for downloads without a login, an EarthScope refusal, a USGS id
with no event, and a failed network request. The daily limit offers the
sign-in, and the refusal of a signed-in download offers it again.

## EarthScope sign-in

A run needs no account. Signing in raises EarthScope's
[download limit](run.md#earthscope-login) from a limit for each network address
to a larger one for each account. The run page offers it under the "Analyse
this earthquake" button.

[earthscope.ts](../apps/site/src/earthscope.ts) signs in with Auth0's SPA
library, by the authorization code flow with PKCE:

1. The page keeps the event's id and event file in the tab's session storage and
   goes to EarthScope.
2. EarthScope returns to `/run`. [pages/return.tsx](../apps/site/src/pages/return.tsx)
   goes back to `/run/:id` with the event file as it was, even when the sign-in
   did not finish.
3. Each run asks for a new access token, which has to last the download. Only
   earthscope.org hosts get it, whatever service the event file names.
4. When there is no token to be had, the run goes on without one and the page
   says so. A refused refresh also ends the sign-in.

The library keeps the sign-in in the browser's local storage, so tabs share it.
One lock covers renewing and signing out in every tab, so a renewal cannot
store a sign-in that another tab has just ended. "Sign out" revokes the refresh
token and forgets it. The next sign-in asks to log in again, even while EarthScope's
own session lasts. A browser downloads the library only to sign in, to sign out
or to run signed in.

### Signing in on your own site

The client ids in the code belong to bodywave, and EarthScope accepts only the
return addresses registered for them. A fork asks EarthScope to register two
public clients, with no secret, for the audience `https://api.earthscope.org`.
The [user limits](https://docs.earthscope.org/user-limits) page gives their help
address.

| Client | Ask for | Put its id in |
| --- | --- | --- |
| Site | A single-page app: authorization code with PKCE, and rotating refresh tokens. Callback URLs `https://YOUR-HOST/run` and `http://localhost:5173/run`, and both origins allowed. | `clientId` in [earthscope.ts](../apps/site/src/earthscope.ts) |
| Command and viewer | A native app: the device authorization flow, and rotating refresh tokens. | `CLIENT_ID` in [fetch/earthscope.rs](../crates/bodywave/src/fetch/earthscope.rs) |

The site builds the return address from the host it is served on. The dev server
takes port 5173 and no other, because the address must match exactly.

## Figures

[figures/](../apps/site/src/figures) draws every figure from the
[JSON files](outputs.md), at the width of the page: the slip map, the moment
rate, the subevents along the fault, the station map, the beach balls and the
waveform fits. A run in the browser draws its result with the same components.
The crate's SVGs stay as downloads.

## Worker

[server/index.ts](../apps/site/server/index.ts) is the Worker script that
answers `/recent.json`, the past year's list. It keeps the USGS answer for an
hour, so visits to the front page do not reach USGS. Every other path is a
static file.
