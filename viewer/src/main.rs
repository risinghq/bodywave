//! The bodywave viewer: each event in a folder, inverted and drawn.

// A release build on Windows opens no console window beside the viewer.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod add;
mod get;
mod job;
mod paint;
mod source;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bodywave::plot::figure::Figure;
use gpui::{
    App, Bounds, Context, SharedString, Task, TitlebarOptions, Window, WindowBounds, WindowOptions,
    canvas, div, prelude::*, px, rgb, size,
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

#[derive(Clone, PartialEq)]
enum Page {
    /// The event with this event file.
    Event(PathBuf),
    Add,
}

struct Viewer {
    /// The folder whose events the sidebar lists.
    root: PathBuf,
    events: Vec<Event>,
    page: Page,
    /// By event file, started the first time the event is shown and kept.
    runs: HashMap<PathBuf, Run>,
    add: add::Add,
}

impl Viewer {
    fn new(root: PathBuf, cx: &mut Context<Self>) -> Self {
        let mut viewer = Self {
            root: PathBuf::new(),
            events: Vec::new(),
            page: Page::Add,
            runs: HashMap::new(),
            add: add::Add::new(),
        };
        viewer.open(root, cx);
        viewer
    }

    /// Lists the events in `root` and shows the first, or the page that adds
    /// events when there is none.
    fn open(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        self.root = root;
        self.reload(cx);
        let page = match self.events.first() {
            Some(e) => Page::Event(e.file.clone()),
            None => Page::Add,
        };
        self.show(page, cx);
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.events = source::events(&self.root);
        cx.notify();
    }

    fn show(&mut self, page: Page, cx: &mut Context<Self>) {
        if let Page::Event(file) = &page
            && !self.runs.contains_key(file)
            && let Some(event) = self.events.iter().find(|e| &e.file == file)
        {
            let run = Run {
                figures: Vec::new(),
                status: Status::Running("Reading the records"),
                _task: launch(event.clone(), cx),
            };
            self.runs.insert(file.clone(), run);
        }
        self.page = page;
        cx.notify();
    }

    fn report(&mut self, file: &Path, cx: &mut Context<Self>, f: impl FnOnce(&mut Run)) {
        if let Some(run) = self.runs.get_mut(file) {
            f(run);
            cx.notify();
        }
    }
}

/// Runs `event` off the main thread, reporting each stage to its run as it
/// finishes.
fn launch(event: Event, cx: &mut Context<Viewer>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        let file = &event.file;
        let pool = cx.background_executor().clone();
        let input = match event.input(&pool).await {
            Ok(input) => Arc::new(input),
            Err(e) => {
                let _ = this.update(cx, |v, cx| {
                    v.report(file, cx, |r| r.status = Status::Failed(e))
                });
                return;
            }
        };
        for stage in job::Stage::ALL {
            let running = Status::Running(stage.name());
            if this
                .update(cx, |v, cx| v.report(file, cx, |r| r.status = running))
                .is_err()
            {
                return;
            }
            let input = input.clone();
            let result = pool.spawn(async move { stage.run(&input) }).await;
            let failed = result.is_err();
            let _ = this.update(cx, |v, cx| {
                v.report(file, cx, |r| match result {
                    Ok(figures) => r.figures.extend(figures.into_iter().flatten()),
                    Err(e) => r.status = Status::Failed(format!("{}: {e}", stage.name())),
                })
            });
            if failed {
                return;
            }
        }
        let _ = this.update(cx, |v, cx| v.report(file, cx, |r| r.status = Status::Done));
    })
}

impl Render for Viewer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pages = std::iter::once((Page::Add, "Add events".into()))
            .chain(
                self.events
                    .iter()
                    .map(|e| (Page::Event(e.file.clone()), e.name.clone())),
            )
            .enumerate()
            .map(|(k, (page, name))| {
                let row = div().id(k).px_3().py_1().cursor_pointer().child(name);
                if page == self.page {
                    row.bg(rgb(0xdde3ea))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                } else {
                    row.hover(|s| s.bg(rgb(0xeef1f4)))
                        .on_click(cx.listener(move |this, _, _, cx| this.show(page.clone(), cx)))
                }
            })
            .collect::<Vec<_>>();
        let mut column = Vec::new();
        match &self.page {
            Page::Add => column = self.add_page(cx),
            Page::Event(file) => match self.runs.get(file) {
                None => column.push(note("The event file is gone.", 0x111111)),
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
            },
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
                    .children(pages),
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

/// The Wayland app id and X11 class. It names the desktop entry the Linux
/// packages install, which gives the window its icon on Wayland.
const APP_ID: &str = "bodywave-viewer";

/// The window icon. Only X11 reads it from the window: Windows takes it from
/// the executable's resources (build.rs) and macOS from the app bundle.
fn icon() -> Option<Arc<image::RgbaImage>> {
    let png = include_bytes!("../assets/icon.png");
    image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .ok()
        .map(|i| Arc::new(i.into_rgba8()))
}

fn main() {
    let root = std::env::args_os()
        .nth(1)
        .map_or_else(get::home, PathBuf::from);
    gpui_platform::application().run(move |cx: &mut App| {
        if let Err(e) = fonts(cx) {
            eprintln!("bodywave-viewer: fonts: {e:#}");
        }
        let bounds = Bounds::centered(None, size(px(1200.0), px(900.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("bodywave".into()),
                ..Default::default()
            }),
            app_id: Some(APP_ID.into()),
            icon: icon(),
            ..Default::default()
        };
        if let Err(e) = cx.open_window(options, |_, cx| cx.new(|cx| Viewer::new(root, cx))) {
            eprintln!("bodywave-viewer: {e:#}");
            cx.quit();
        }
        cx.activate(true);
    });
}
