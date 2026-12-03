//! The bodywave viewer: each event in a folder, inverted and drawn.

#![cfg_attr(target_family = "wasm", no_main)]

mod job;
mod paint;
mod source;

use std::future::Future;
use std::sync::Arc;

use bodywave::plot::figure::Figure;
use gpui::{
    App, Bounds, Context, SharedString, Task, Window, WindowBounds, WindowOptions, canvas, div,
    prelude::*, px, rgb, size,
};
use source::Event;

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
    /// Where finding the events stands.
    listing: Status,
    events: Vec<Event>,
    selected: usize,
    /// One per event, started the first time the event is selected and kept.
    runs: Vec<Option<Run>>,
    _listing: Task<()>,
}

impl Viewer {
    fn new(
        events: impl Future<Output = Result<Vec<Event>, String>> + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            listing: Status::Running("Finding the events"),
            events: Vec::new(),
            selected: 0,
            runs: Vec::new(),
            _listing: cx.spawn(async move |this, cx| {
                let events = events.await;
                let _ = this.update(cx, |v, cx| v.list(events, cx));
            }),
        }
    }

    fn list(&mut self, events: Result<Vec<Event>, String>, cx: &mut Context<Self>) {
        match events {
            Ok(events) => {
                self.listing = Status::Done;
                self.runs = events.iter().map(|_| None).collect();
                self.events = events;
                if !self.events.is_empty() {
                    self.select(0, cx);
                }
            }
            Err(e) => self.listing = Status::Failed(e),
        }
        cx.notify();
    }

    fn select(&mut self, k: usize, cx: &mut Context<Self>) {
        self.selected = k;
        if self.runs[k].is_none() {
            self.runs[k] = Some(Run {
                figures: Vec::new(),
                status: Status::Running("Reading the records"),
                _task: launch(self.events[k].clone(), k, cx),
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

/// Runs `event` off the main thread, reporting each stage to run `k` as it
/// finishes.
fn launch(event: Event, k: usize, cx: &mut Context<Viewer>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        let pool = cx.background_executor().clone();
        let input = match event.input(&pool).await {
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
        match (
            &self.listing,
            self.runs.get(self.selected).and_then(Option::as_ref),
        ) {
            (Status::Running(stage), _) => column.push(note(format!("{stage}…"), 0x55606e)),
            (Status::Failed(e), _) => column.push(note(e.clone(), 0xb3261e)),
            (Status::Done, None) => column.push(note(NO_EVENTS, 0x111111)),
            (Status::Done, Some(run)) => {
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

#[cfg(not(target_family = "wasm"))]
const NO_EVENTS: &str = "No folder here holds an event.toml.";
#[cfg(target_family = "wasm")]
const NO_EVENTS: &str = "The site lists no events.";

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

fn run(events: impl Future<Output = Result<Vec<Event>, String>> + 'static) {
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
        .map_or_else(|| "events".into(), std::path::PathBuf::from);
    let events = source::events(&root);
    run(async { Ok(events) });
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    gpui_platform::web_init();
    threads();
    run(source::events());
}

/// Gives rayon, which the slip search runs on, one web worker per core.
/// Without them rayon runs everything on the thread that asks.
///
/// `build_global` blocks until every worker has started, and the page's main
/// thread may not block, so a worker builds the pool. Its spawns reach the
/// main thread as messages, which keeps the main thread free to start them.
#[cfg(target_family = "wasm")]
fn threads() {
    let cores = web_sys::window()
        .map(|w| w.navigator().hardware_concurrency() as usize)
        .unwrap_or(1)
        .max(1);
    let build = move || {
        rayon::ThreadPoolBuilder::new()
            .num_threads(cores)
            .spawn_handler(|thread| {
                wasm_thread::Builder::new()
                    .name(format!("rayon-{}", thread.index()))
                    .spawn(move || thread.run())
                    .map(|_| ())
            })
            .build_global()
            .map_err(|e| e.to_string())
    };
    let built = wasm_thread::Builder::new()
        .name("rayon-build".into())
        .spawn(move || {
            if let Err(e) = build() {
                warn(&e);
            }
        });
    if let Err(e) = built {
        warn(&e.to_string());
    }
}

#[cfg(target_family = "wasm")]
fn warn(e: &str) {
    web_sys::console::warn_1(&format!("bodywave-viewer: rayon: {e}").into());
}
