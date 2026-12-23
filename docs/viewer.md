# Viewer

[apps/viewer/](../apps/viewer) is a GPUI app that runs event files and shows
their figures in a window. It is a cargo workspace of its own, so building the
crate never builds zed, and it links the library without the `cli` feature.
[development.md](development.md) gives the commands that build and check it.

## Events

[source.rs](../apps/viewer/src/source.rs) reads the folder the viewer is given,
or `bodywave/events` in the user's data folder. It lists each directory there
that holds an `event.toml`, with the event's title, origin, depth and catalogue
magnitude.

The sidebar filters that list by title or origin as the user types. Ctrl+F, or
Cmd+F on macOS, focuses the filter, Enter opens the first match, and Escape
clears it.

## Running an event

[job.rs](../apps/viewer/src/job.rs) converts the raw records beside the event
file into waveforms, or reads `fort.1` when there are none. It then runs the
subevent and slip inversions through the same
[pipeline](architecture.md#run) as `bodywave run`. The results stay in the
window: the viewer writes nothing to the event's folder.

Each stage runs on GPUI's background pool and appends its figures as it
finishes. The page lists the stages with their marks until the first figure
arrives, and again when a stage fails. It shows one figure at a time behind a
segmented control.

[paint.rs](../apps/viewer/src/paint.rs) draws a
[Figure](../crates/bodywave/src/plot/figure.rs) with GPUI paths, quads and
shaped text, scaled to the column width, so the viewer and the SVG files show
the same marks. It differs from the files in two ways:

- It leaves out the figure's title band (`Figure::title`), because the page
  header already names the event.
- It lays the waveform fits out in two columns. The files stack `plot::ROWS`
  stations to a column.

[ui.rs](../apps/viewer/src/ui.rs) holds the palette and the controls the pages
share.

## Adding events

The "Add events" page, [add.rs](../apps/viewer/src/add.rs), has one card per
source, and [get.rs](../apps/viewer/src/get.rs) writes the folders:

- The worked events, unpacked from the executable into a folder that lacks
  them.
- The USGS catalogue, which lists a search's events in a table. An event is
  written with `net::new_event`, `net::stations` and `net::records`, as
  `bodywave new` and `bodywave fetch` do.

The event file is written last, so a cut download or unpack leaves no folder
the viewer lists.

The sidebar's footer signs in to EarthScope with `net::login`, which only
raises the [download limit](run.md#earthscope-login). A download that needs a
login says so, and the footer offers "Sign in" again. The footer also changes
the folder and opens the About window ([about.rs](../apps/viewer/src/about.rs)).

## Bundled events

[build.rs](../apps/viewer/build.rs) packs each folder in `events/` with its
records and structure into a gzipped tar that the executable embeds. At its
first run on the default folder the viewer unpacks them there.

The records are not in git, so a local build leaves out an event without them.
The release workflow downloads them from the site and sets
`BODYWAVE_BUNDLE=all`, which fails the build when one is missing.

## Updates

[update.rs](../apps/viewer/src/update.rs) keeps a release build current. At
launch it reads the latest GitHub release. When that release is newer it
downloads this platform's file, checks it against the SHA-256 the release
gives, and moves it in place of the file the viewer runs from.

A toast shows the download and then offers a restart into the new version. The
first run of a newer version, which `update::marker` records, shows a toast
that links to its release notes.
