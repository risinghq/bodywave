//! The bodywave viewer: each event in a folder, inverted and drawn.

// A release build on Windows opens no console window beside the viewer.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod add;
mod get;
mod job;
mod paint;
mod source;
mod ui;
mod update;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bodywave::plot::figure::Figure;
use gpui::{
    AnyElement, App, Bounds, Context, FontWeight, Task, TitlebarOptions, Window, WindowBounds,
    WindowOptions, canvas, div, prelude::*, px, rgb, size,
};
use source::Event;

enum Status {
    /// At `step` of [`STEPS`], doing `what`.
    Running {
        step: usize,
        what: &'static str,
    },
    Done,
    Failed(String),
}

/// Reading the records, then each stage.
const STEPS: usize = 1 + job::Stage::ALL.len();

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
    /// The newer version this one installed over itself.
    updated: Option<update::Installed>,
    _update: Task<()>,
}

impl Viewer {
    fn new(root: PathBuf, cx: &mut Context<Self>) -> Self {
        let mut viewer = Self {
            root: PathBuf::new(),
            events: Vec::new(),
            page: Page::Add,
            runs: HashMap::new(),
            add: add::Add::new(),
            updated: None,
            _update: update(cx),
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
                status: Status::Running {
                    step: 1,
                    what: "Reading the records",
                },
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

/// Installs a newer release off the main thread. A failure only logs: the
/// viewer works as it is.
fn update(cx: &mut Context<Viewer>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        let pool = cx.background_executor().clone();
        match pool.spawn(async { update::run() }).await {
            Ok(Some(installed)) => {
                let _ = this.update(cx, |v, cx| {
                    v.updated = Some(installed);
                    cx.notify();
                });
            }
            Ok(None) => {}
            Err(e) => eprintln!("bodywave-viewer: update: {e}"),
        }
    })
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
        for (k, stage) in job::Stage::ALL.into_iter().enumerate() {
            let running = Status::Running {
                step: k + 2,
                what: stage.name(),
            };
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

impl Viewer {
    /// The brand, the way to add events, the events, and the settings.
    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let add = ui::button("add", "+  Add events", ui::Weight::Secondary, true)
            .w_full()
            .flex()
            .justify_center()
            .on_click(cx.listener(|v, _, _, cx| v.show(Page::Add, cx)));
        let add = if self.page == Page::Add {
            add.bg(rgb(ui::SELECTED))
        } else {
            add
        };
        let rows = self
            .events
            .iter()
            .enumerate()
            .map(|(k, e)| self.event_row(k, e, cx).into_any_element())
            .collect::<Vec<_>>();
        div()
            .w(px(240.0))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(ui::line())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_3()
                    .child(ui::heading("bodywave"))
                    .child(add),
            )
            .child(
                div()
                    .px_3()
                    .pt_2()
                    .pb_1()
                    .child(ui::label(format!("Events · {}", self.events.len()))),
            )
            .child(
                div()
                    .id("events")
                    .flex_1()
                    .overflow_y_scroll()
                    .children(rows)
                    .when(self.events.is_empty(), |list| {
                        list.child(div().px_3().py_1().child(ui::text(
                            "No events yet. Add the worked events to start.",
                            ui::MUTED,
                        )))
                    }),
            )
            .children(self.updated.as_ref().map(|u| updated(u, cx)))
            .child(self.settings(cx))
    }

    /// An event's title and summary, with a pulsing dot while it runs.
    fn event_row(&self, k: usize, e: &Event, cx: &mut Context<Self>) -> impl IntoElement {
        let page = Page::Event(e.file.clone());
        let selected = page == self.page;
        let running = matches!(
            self.runs.get(&e.file).map(|r| &r.status),
            Some(Status::Running { .. })
        );
        let text = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .truncate()
                    .when(selected, |t| t.font_weight(FontWeight::SEMIBOLD))
                    .child(e.title.clone()),
            )
            .children(e.summary().map(|s| {
                div()
                    .text_xs()
                    .text_color(rgb(ui::MUTED))
                    .font_features(ui::tabular())
                    .child(s)
            }));
        let row = div()
            .id(("event", k))
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .py(px(6.0))
            .child(text)
            .when(running, |r| r.child(ui::pulse(("running", k))));
        if selected {
            row.bg(rgb(ui::SELECTED))
        } else {
            row.cursor_pointer()
                .hover(|s| s.bg(rgb(ui::HOVER)))
                .on_click(cx.listener(move |v, _, _, cx| v.show(page.clone(), cx)))
        }
    }

    /// The event's title and summary, where its run stands, then its
    /// figures.
    fn event_page(&self, file: &Path) -> AnyElement {
        let (Some(event), Some(run)) = (
            self.events.iter().find(|e| e.file == file),
            self.runs.get(file),
        ) else {
            return ui::text("The event file is gone.", ui::INK).into_any_element();
        };
        let facts = [
            event.origin.as_ref().map(|o| format!("{o} UTC")),
            event.magnitude.map(|m| format!("Mw {m:.1}")),
            event.depth.map(|d| format!("{d:.0} km deep")),
        ];
        let facts = facts.into_iter().flatten().collect::<Vec<_>>().join(" · ");
        let notice = match &run.status {
            Status::Running { step, what } => Some(ui::Notice::Working(
                format!("Step {step} of {STEPS}: {what}").into(),
            )),
            Status::Failed(e) => Some(ui::Notice::Failed(e.clone().into())),
            Status::Done if run.figures.is_empty() => Some(ui::Notice::Done(
                "The event file has neither an [inversion] nor a [slip] table.".into(),
            )),
            Status::Done => None,
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(ui::title(event.title.clone()))
                    .child(ui::text(facts, ui::MUTED).font_features(ui::tabular())),
            )
            .children(notice.map(|n| ui::notice("event-status", n)))
            .children(run.figures.iter().map(|f| page(f.clone())))
            .into_any_element()
    }
}

/// Says a newer version is in place and offers to start it.
fn updated(installed: &update::Installed, cx: &mut Context<Viewer>) -> impl IntoElement {
    let restart = ui::button("restart", "Restart", ui::Weight::Quiet, true).on_click(cx.listener(
        |v, _, _, cx| match v.updated.as_ref().map(update::Installed::relaunch) {
            Some(Ok(())) => cx.quit(),
            Some(Err(e)) => eprintln!("bodywave-viewer: restart: {e}"),
            None => {}
        },
    ));
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .p_3()
        .border_t_1()
        .border_color(ui::line())
        .text_xs()
        .child(ui::text(
            format!("Version {} is installed", installed.version),
            ui::INK,
        ))
        .child(restart)
}

impl Render for Viewer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.page {
            Page::Add => self.add_page(cx),
            Page::Event(file) => self.event_page(file),
        };
        div()
            .flex()
            .size_full()
            .font_family(paint::FONT)
            .text_sm()
            .text_color(rgb(ui::INK))
            .bg(rgb(ui::PAGE))
            .child(self.sidebar(cx))
            .child(
                div()
                    .id("page")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .child(div().max_w(px(1000.0)).px_8().py_6().child(content)),
            )
    }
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

/// The Wayland app id and X11 class. It names the AppImage's desktop entry,
/// which gives the window its icon on Wayland once the desktop has
/// integrated the AppImage.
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
