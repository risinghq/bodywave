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
    AnyElement, App, Bounds, Context, Task, TitlebarOptions, Window, WindowBounds, WindowOptions,
    canvas, div, prelude::*, px, rgb, size,
};
use source::Event;

#[derive(Clone, PartialEq)]
enum Step {
    Pending,
    Running,
    Done,
    /// The event file has no table for the stage.
    Skipped,
    Failed(String),
}

/// Reading the records, then each stage.
const STEPS: usize = 1 + job::Stage::ALL.len();

/// What step `k` does.
fn step_name(k: usize) -> &'static str {
    match k.checked_sub(1) {
        None => "Read the records",
        Some(s) => job::Stage::ALL[s].name(),
    }
}

/// An event's inversions: the figures so far and where each step stands.
struct Run {
    figures: Vec<job::Named>,
    steps: [Step; STEPS],
    /// The figure the page shows, kept while the user moves between events.
    shown: usize,
    _task: Task<()>,
}

impl Run {
    fn running(&self) -> bool {
        self.steps.contains(&Step::Running)
    }

    fn failed(&self) -> bool {
        self.steps.iter().any(|s| matches!(s, Step::Failed(_)))
    }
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
            let mut steps = std::array::from_fn(|_| Step::Pending);
            steps[0] = Step::Running;
            let run = Run {
                figures: Vec::new(),
                steps,
                shown: 0,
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
        let input = event.input(&pool).await;
        let read = match &input {
            Ok(_) => Step::Done,
            Err(e) => Step::Failed(e.clone()),
        };
        let _ = this.update(cx, |v, cx| v.report(file, cx, |r| r.steps[0] = read));
        let Ok(input) = input.map(Arc::new) else {
            return;
        };
        for (k, stage) in job::Stage::ALL.into_iter().enumerate() {
            if this
                .update(cx, |v, cx| {
                    v.report(file, cx, |r| r.steps[k + 1] = Step::Running)
                })
                .is_err()
            {
                return;
            }
            let input = input.clone();
            let result = pool.spawn(async move { stage.run(&input) }).await;
            let failed = result.is_err();
            let _ = this.update(cx, |v, cx| {
                v.report(file, cx, |r| {
                    r.steps[k + 1] = match result {
                        Ok(Some(figures)) => {
                            r.figures.extend(figures);
                            Step::Done
                        }
                        Ok(None) => Step::Skipped,
                        Err(e) => Step::Failed(e),
                    }
                })
            });
            if failed {
                return;
            }
        }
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
                    .child(brand())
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

    /// An event's title and summary, with a pulsing dot while it runs and a
    /// red one when it failed.
    fn event_row(&self, k: usize, e: &Event, cx: &mut Context<Self>) -> impl IntoElement {
        let page = Page::Event(e.file.clone());
        let selected = page == self.page;
        let run = self.runs.get(&e.file);
        let running = run.is_some_and(Run::running);
        let failed = run.is_some_and(Run::failed);
        let text = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(div().truncate().child(e.title.clone()))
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
            .when(running, |r| r.child(ui::pulse(("running", k))))
            .when(failed, |r| r.child(ui::dot(ui::ERROR)));
        if selected {
            row.bg(rgb(ui::SELECTED))
        } else {
            row.cursor_pointer()
                .hover(|s| s.bg(rgb(ui::HOVER)))
                .on_click(cx.listener(move |v, _, _, cx| v.show(page.clone(), cx)))
        }
    }

    /// The event's title and summary, then its steps until a figure is
    /// ready, then one figure at a time under a strip that names them.
    fn event_page(&self, file: &Path, cx: &mut Context<Self>) -> AnyElement {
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
        let header = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(ui::title(event.title.clone()))
            .child(ui::text(facts, ui::MUTED).font_features(ui::tabular()));
        let page = div().flex().flex_col().gap_4().child(header);
        let page = if run.figures.is_empty() || run.failed() {
            page.child(steps(run))
        } else {
            page
        };
        if run.figures.is_empty() {
            return page.into_any_element();
        }
        let shown = run.shown.min(run.figures.len() - 1);
        let this = cx.entity().downgrade();
        let key = file.to_path_buf();
        let strip = ui::segments(
            "figure",
            run.figures.iter().map(|f| f.name.into()),
            shown,
            move |k, _, cx| {
                let _ = this.update(cx, |v, cx| v.report(&key, cx, |r| r.shown = k));
            },
        );
        let working = run.steps.iter().position(|s| *s == Step::Running).map(|k| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_color(rgb(ui::MUTED))
                .child(ui::pulse("figure-working"))
                .child(format!("{}…", step_name(k)))
        });
        page.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(strip)
                .children(working),
        )
        .child(
            div()
                .p_4()
                .bg(rgb(ui::SURFACE))
                .border_1()
                .border_color(ui::line())
                .rounded_lg()
                .child(figure(run.figures[shown].figure.clone())),
        )
        .into_any_element()
    }
}

/// The run's steps, one row each, with the reason a step failed or was
/// skipped beside it.
fn steps(run: &Run) -> impl IntoElement {
    let rows = run.steps.iter().enumerate().map(|(k, s)| {
        let (mark, note) = match s {
            Step::Pending => (ui::Mark::Pending, None),
            Step::Running => (ui::Mark::Running, None),
            Step::Done => (ui::Mark::Done, None),
            Step::Skipped => (
                ui::Mark::Skipped,
                Some(ui::text(
                    format!(
                        "The event file has no {} table.",
                        job::Stage::ALL[k - 1].table()
                    ),
                    ui::MUTED,
                )),
            ),
            Step::Failed(e) => (ui::Mark::Failed, Some(ui::text(e.clone(), ui::ERROR))),
        };
        let name = ui::text(
            step_name(k),
            if *s == Step::Pending || *s == Step::Skipped {
                ui::MUTED
            } else {
                ui::INK
            },
        );
        div()
            .flex()
            .items_start()
            .gap_3()
            .child(ui::mark(("step", k), mark))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(name)
                    .children(note.map(|n| n.max_w(px(560.0)))),
            )
    });
    ui::card().child(ui::label("Steps")).children(rows)
}

/// The app's icon and name.
fn brand() -> impl IntoElement {
    let icon = Arc::new(gpui::Image::from_bytes(
        gpui::ImageFormat::Png,
        include_bytes!("../assets/icon.png").to_vec(),
    ));
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(gpui::img(icon).size(px(22.0)).flex_none())
        .child(ui::heading("bodywave"))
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
            Page::Event(file) => self.event_page(&file.clone(), cx),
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

/// A canvas as wide as the column, up to `f`'s own width, in the
/// proportions of `f` below its title.
fn figure(f: Figure) -> impl IntoElement {
    let (w, ratio) = (px(f.width as f32), (f.width / paint::height(&f)) as f32);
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

/// `path` from the filesystem root with `.` and `..` removed, so the footer
/// shows a folder a reader recognises. `canonicalize` would also do it, but
/// on Windows it returns a `\\?\` path.
fn absolute(path: &Path) -> PathBuf {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut tidy = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                tidy.pop();
            }
            other => tidy.push(other),
        }
    }
    tidy
}

fn main() {
    let root = std::env::args_os()
        .nth(1)
        .map_or_else(get::home, |p| absolute(Path::new(&p)));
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
