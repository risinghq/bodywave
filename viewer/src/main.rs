//! The bodywave viewer: each event in a folder, inverted and drawn.

#![cfg_attr(target_family = "wasm", no_main)]

mod job;
mod paint;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bodywave::plot::figure::Figure;
use gpui::{
    App, Bounds, Context, SharedString, Task, Window, WindowBounds, WindowOptions, canvas, div,
    prelude::*, px, rgb, size,
};

struct Event {
    name: SharedString,
    path: PathBuf,
}

enum Status {
    Running(&'static str),
    Done,
    Failed(String),
}

/// An event's inversions: the figures so far and where the job stands.
struct Run {
    figures: Vec<Figure>,
    status: Status,
    _task: Task<()>,
}

struct Viewer {
    events: Vec<Event>,
    selected: usize,
    /// One per event, started the first time the event is selected and kept.
    runs: Vec<Option<Run>>,
}

impl Viewer {
    fn new(events: Vec<Event>, cx: &mut Context<Self>) -> Self {
        let runs = events.iter().map(|_| None).collect();
        let mut viewer = Self {
            events,
            selected: 0,
            runs,
        };
        if !viewer.events.is_empty() {
            viewer.select(0, cx);
        }
        viewer
    }

    fn select(&mut self, k: usize, cx: &mut Context<Self>) {
        self.selected = k;
        if self.runs[k].is_none() {
            self.runs[k] = Some(Run {
                figures: Vec::new(),
                status: Status::Running("Reading the records"),
                _task: launch(self.events[k].path.clone(), k, cx),
            });
        }
        cx.notify();
    }

    fn report(&mut self, k: usize, cx: &mut Context<Self>, f: impl FnOnce(&mut Run)) {
        if let Some(run) = &mut self.runs[k] {
            f(run);
            cx.notify();
        }
    }
}

/// Runs the event at `path` off the main thread, reporting each stage to
/// run `k` as it finishes.
fn launch(path: PathBuf, k: usize, cx: &mut Context<Viewer>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        let pool = cx.background_executor().clone();
        let input = match pool.spawn(async move { job::load(&path) }).await {
            Ok(input) => Arc::new(input),
            Err(e) => {
                let _ = this.update(cx, |v, cx| {
                    v.report(k, cx, |r| r.status = Status::Failed(e))
                });
                return;
            }
        };
        for stage in job::Stage::ALL {
            let running = Status::Running(stage.name());
            if this
                .update(cx, |v, cx| v.report(k, cx, |r| r.status = running))
                .is_err()
            {
                return;
            }
            let input = input.clone();
            let result = pool.spawn(async move { stage.run(&input) }).await;
            let failed = result.is_err();
            let _ = this.update(cx, |v, cx| {
                v.report(k, cx, |r| match result {
                    Ok(figures) => r.figures.extend(figures.into_iter().flatten()),
                    Err(e) => r.status = Status::Failed(format!("{}: {e}", stage.name())),
                })
            });
            if failed {
                return;
            }
        }
        let _ = this.update(cx, |v, cx| v.report(k, cx, |r| r.status = Status::Done));
    })
}

impl Render for Viewer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = self.events.iter().enumerate().map(|(k, e)| {
            let row = div()
                .id(k)
                .px_3()
                .py_1()
                .cursor_pointer()
                .child(e.name.clone())
                .on_click(cx.listener(move |this, _, _, cx| this.select(k, cx)));
            if k == self.selected {
                row.bg(rgb(0xdde3ea))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
            } else {
                row.hover(|s| s.bg(rgb(0xeef1f4)))
            }
        });
        let mut column = Vec::new();
        match self.runs.get(self.selected).and_then(Option::as_ref) {
            None => column.push(note("No folder here holds an event.toml.", 0x111111)),
            Some(run) => {
                match &run.status {
                    Status::Running(stage) => column.push(note(format!("{stage}…"), 0x55606e)),
                    Status::Failed(e) => column.push(note(e.clone(), 0xb3261e)),
                    Status::Done if run.figures.is_empty() => column.push(note(
                        "The event file has neither an [inversion] nor a [slip] table.",
                        0x111111,
                    )),
                    Status::Done => {}
                }
                column.extend(
                    run.figures
                        .iter()
                        .map(|f| page(f.clone()).into_any_element()),
                );
            }
        }
        div()
            .flex()
            .size_full()
            .font_family(paint::FONT)
            .text_sm()
            .text_color(rgb(0x111111))
            .bg(rgb(0xf4f5f7))
            .child(
                div()
                    .id("events")
                    .w(px(200.0))
                    .h_full()
                    .py_2()
                    .border_r_1()
                    .border_color(rgb(0xd0d4da))
                    .overflow_y_scroll()
                    .children(list),
            )
            .child(
                div()
                    .id("figures")
                    .flex_1()
                    .h_full()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .overflow_y_scroll()
                    .children(column),
            )
    }
}

fn note(text: impl Into<SharedString>, colour: u32) -> gpui::AnyElement {
    div()
        .text_color(rgb(colour))
        .child(text.into())
        .into_any_element()
}

/// A canvas as wide as the column, up to `f`'s own width, in `f`'s
/// proportions.
fn page(f: Figure) -> impl IntoElement {
    let (w, ratio) = (px(f.width as f32), (f.width / f.height) as f32);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| paint::figure(&f, bounds, window, cx),
    )
    .w_full()
    .max_w(w)
    .aspect_ratio(ratio)
    .flex_none()
}

/// The event file in `root`, or else those in its folders, by folder name.
fn events(root: &Path) -> Vec<Event> {
    let event = |dir: &Path| Event {
        name: dir
            .canonicalize()
            .unwrap_or_else(|_| dir.to_path_buf())
            .file_name()
            .map_or_else(|| dir.display().to_string(), |n| n.to_string_lossy().into())
            .into(),
        path: dir.join("event.toml"),
    };
    if root.join("event.toml").is_file() {
        return vec![event(root)];
    }
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("event.toml").is_file())
        .collect();
    dirs.sort();
    dirs.iter().map(|d| event(d)).collect()
}

fn fonts(cx: &App) -> anyhow::Result<()> {
    cx.text_system().add_fonts(vec![
        include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf")
            .as_slice()
            .into(),
        include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf")
            .as_slice()
            .into(),
    ])
}

fn run(events: Vec<Event>) {
    gpui_platform::application().run(move |cx: &mut App| {
        if let Err(e) = fonts(cx) {
            eprintln!("bodywave-viewer: fonts: {e:#}");
        }
        let bounds = Bounds::centered(None, size(px(1200.0), px(900.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        if let Err(e) = cx.open_window(options, |_, cx| cx.new(|cx| Viewer::new(events, cx))) {
            eprintln!("bodywave-viewer: {e:#}");
            cx.quit();
        }
        cx.activate(true);
    });
}

#[cfg(not(target_family = "wasm"))]
fn main() {
    let root = std::env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from("events"), PathBuf::from);
    run(events(&root));
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    gpui_platform::web_init();
    run(Vec::new());
}
