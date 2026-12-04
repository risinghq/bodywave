//! The bodywave viewer: each event in a folder, inverted and drawn.

// A release build on Windows opens no console window beside the viewer.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod about;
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

use bodywave_core::pipeline::Named;
use bodywave_core::plot::figure::Figure;
use gpui::{
    AnyElement, App, Bounds, Context, FocusHandle, KeyDownEvent, Pixels, Task, TitlebarOptions,
    Window, WindowBounds, WindowOptions, canvas, div, prelude::*, px, rgb, size,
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
    figures: Vec<Named>,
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

/// Where an update to the viewer stands, as the toast shows it.
enum Update {
    Downloading(String),
    /// In place of this viewer; a restart runs it.
    Ready(update::Installed),
    Failed(String),
    /// This run is the first of a newer version.
    Updated,
}

/// What the window title adds to the page's name.
const PRODUCT: &str = "bodywave: teleseismic body-wave inversion";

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
    update: Option<Update>,
    _update: Task<()>,
    /// The window's title as last set.
    title: String,
    /// Holds focus while no field does, so the window gets its shortcuts.
    focus: FocusHandle,
    filter: FocusHandle,
    /// What the sidebar's filter holds.
    query: String,
}

impl Viewer {
    fn new(root: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let updated = update::marker().is_some_and(|m| update::updated(&m));
        let mut viewer = Self {
            root: PathBuf::new(),
            events: Vec::new(),
            page: Page::Add,
            runs: HashMap::new(),
            add: add::Add::new(),
            update: updated.then_some(Update::Updated),
            _update: update(cx),
            title: String::new(),
            focus,
            filter: cx.focus_handle(),
            query: String::new(),
        };
        viewer.open(root, cx);
        viewer
    }

    /// The events whose title or origin holds the filter's text, any case.
    fn shown(&self) -> impl Iterator<Item = (usize, &Event)> {
        let query = self.query.to_lowercase();
        self.events.iter().enumerate().filter(move |(_, e)| {
            e.title.to_lowercase().contains(&query)
                || e.origin.as_ref().is_some_and(|o| o.contains(&query))
        })
    }

    /// Edits the filter as a text field would. Enter opens the first event
    /// it shows, and Escape clears it.
    fn filter_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &e.keystroke;
        match key.key.as_str() {
            "escape" => {
                self.query.clear();
                window.focus(&self.focus, cx);
            }
            "backspace" => {
                self.query.pop();
            }
            "enter" => {
                let first = self.shown().next().map(|(_, e)| e.file.clone());
                if let Some(file) = first {
                    self.show(Page::Event(file), cx);
                }
            }
            _ if key.modifiers.secondary(cx) => return,
            _ => match &key.key_char {
                Some(c) if !c.chars().any(char::is_control) => self.query.push_str(c),
                _ => return,
            },
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// The window's title: the page, then what the viewer is.
    fn window_title(&self) -> String {
        let page = match &self.page {
            Page::Add => "Add events".into(),
            Page::Event(file) => match self.events.iter().find(|e| &e.file == file) {
                Some(e) => e.title.to_string(),
                None => return PRODUCT.into(),
            },
        };
        format!("{page} — {PRODUCT}")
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

/// Installs a newer release off the main thread and shows each stage in the
/// toast. A failed check only logs: the viewer works as it is, and the user
/// has nothing to act on.
fn update(cx: &mut Context<Viewer>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        let pool = cx.background_executor().clone();
        let available = match pool.spawn(async { update::check() }).await {
            Ok(Some(available)) => available,
            Ok(None) => return,
            Err(e) => return eprintln!("bodywave-viewer: update: {e}"),
        };
        let version = available.version.clone();
        let show = |state: Update, cx: &mut gpui::AsyncApp| {
            let _ = this.update(cx, |v, cx| {
                v.update = Some(state);
                cx.notify();
            });
        };
        show(Update::Downloading(version.clone()), cx);
        let state = match pool.spawn(async move { available.install() }).await {
            Ok(installed) => Update::Ready(installed),
            Err(e) => Update::Failed(format!("The update to {version} failed: {e}")),
        };
        show(state, cx);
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
    /// The brand, the way to add events, the events under their filter, and
    /// the settings.
    fn sidebar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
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
            .shown()
            .map(|(k, e)| self.event_row(k, e, cx).into_any_element())
            .collect::<Vec<_>>();
        let empty = if self.events.is_empty() {
            Some("No events yet. Add the worked events to start.".to_string())
        } else if rows.is_empty() {
            Some(format!("No event matches “{}”.", self.query))
        } else {
            None
        };
        let about = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                ui::text(format!("v{}", env!("CARGO_PKG_VERSION")), ui::MUTED)
                    .font_features(ui::tabular()),
            )
            .child(
                ui::button("about", "About", ui::Weight::Quiet, true)
                    .on_click(|_, _, cx| about::open(cx)),
            );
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
            .when(!self.events.is_empty(), |s| {
                s.child(self.filter_field(window, cx))
            })
            .child(
                div()
                    .id("events")
                    .flex_1()
                    .overflow_y_scroll()
                    .children(rows)
                    .children(empty.map(|t| div().px_3().py_1().child(ui::text(t, ui::MUTED)))),
            )
            .child(self.settings(cx).child(about))
    }

    /// A one-line field that narrows the event list. It takes focus on a
    /// click or the secondary modifier with F.
    fn filter_field(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.filter.is_focused(window);
        let text = if self.query.is_empty() && !focused {
            ui::text("Filter events", ui::MUTED)
        } else {
            ui::text(self.query.clone(), ui::INK)
        };
        let caret = div().w(px(1.0)).h(px(16.0)).bg(rgb(ui::ACCENT));
        div().px_3().pb_2().child(
            div()
                .id("filter")
                .track_focus(&self.filter)
                .on_key_down(cx.listener(Self::filter_key))
                .flex()
                .items_center()
                .h(px(30.0))
                .px_2()
                .rounded_md()
                .bg(rgb(ui::SURFACE))
                .border_1()
                .border_color(if focused {
                    rgb(ui::ACCENT).into()
                } else {
                    ui::line()
                })
                .cursor_text()
                .overflow_hidden()
                .child(text.whitespace_nowrap())
                .when(focused, |f| f.child(caret)),
        )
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

/// The app's icon at `size`.
fn logo(size: Pixels) -> impl IntoElement {
    let icon = Arc::new(gpui::Image::from_bytes(
        gpui::ImageFormat::Png,
        include_bytes!("../assets/icon.png").to_vec(),
    ));
    gpui::img(icon).size(size).flex_none()
}

/// The app's icon and name.
fn brand() -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(logo(px(22.0)))
        .child(ui::heading("bodywave"))
}

impl Viewer {
    /// A card in the page's corner that follows an update from download to
    /// restart, and greets the first run of a new version. It never blocks
    /// the page, and only a ready update asks for anything.
    fn toast(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let (message, action): (String, Option<AnyElement>) = match self.update.as_ref()? {
            Update::Downloading(v) => (format!("Downloading bodywave {v}…"), None),
            Update::Ready(installed) => (
                format!("bodywave {} is ready.", installed.version),
                Some(
                    ui::button("restart", "Restart to update", ui::Weight::Primary, true)
                        .on_click(cx.listener(|v, _, _, cx| v.restart(cx)))
                        .into_any_element(),
                ),
            ),
            Update::Failed(e) => (e.clone(), None),
            Update::Updated => {
                let version = env!("CARGO_PKG_VERSION");
                (
                    format!("Updated to bodywave {version}."),
                    Some(
                        ui::button("notes", "What's new", ui::Weight::Quiet, true)
                            .on_click(move |_, _, cx| cx.open_url(&update::notes(version)))
                            .into_any_element(),
                    ),
                )
            }
        };
        let colour = match self.update {
            Some(Update::Failed(_)) => ui::ERROR,
            _ => ui::INK,
        };
        let working = matches!(self.update, Some(Update::Downloading(_)));
        let dismiss = div()
            .id("dismiss")
            .flex_none()
            .size(px(20.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded_md()
            .text_color(rgb(ui::MUTED))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(ui::HOVER)).text_color(rgb(ui::INK)))
            .on_click(cx.listener(|v, _, _, cx| {
                v.update = None;
                cx.notify();
            }))
            .child("×");
        Some(
            div()
                .absolute()
                .bottom_4()
                .right_4()
                .w(px(320.0))
                .flex()
                .flex_col()
                .gap_3()
                .p_3()
                .bg(rgb(ui::SURFACE))
                .border_1()
                .border_color(ui::line())
                .rounded_lg()
                .shadow_lg()
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap_2()
                        .when(working, |r| {
                            r.child(div().pt(px(6.0)).child(ui::pulse("toast")))
                        })
                        .child(ui::text(message, colour).flex_1().min_w_0())
                        .child(dismiss),
                )
                .children(action),
        )
    }

    fn restart(&mut self, cx: &mut Context<Self>) {
        let Some(Update::Ready(installed)) = &self.update else {
            return;
        };
        match installed.relaunch() {
            Ok(()) => cx.quit(),
            Err(e) => {
                self.update = Some(Update::Failed(format!("The restart failed: {e}")));
                cx.notify();
            }
        }
    }
}

impl Render for Viewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = self.window_title();
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
        let content = match &self.page {
            Page::Add => self.add_page(cx),
            Page::Event(file) => self.event_page(&file.clone(), cx),
        };
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|v, e: &KeyDownEvent, window, cx| {
                if e.keystroke.modifiers.secondary(cx) && e.keystroke.key == "f" {
                    window.focus(&v.filter, cx);
                    cx.notify();
                }
            }))
            .flex()
            .size_full()
            .font_family(paint::FONT)
            .text_sm()
            .text_color(rgb(ui::INK))
            .bg(rgb(ui::PAGE))
            .child(self.sidebar(window, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(
                        div()
                            .id("page")
                            .size_full()
                            .overflow_y_scroll()
                            .child(div().max_w(px(1000.0)).px_8().py_6().child(content)),
                    )
                    .children(self.toast(cx)),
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
    let given = std::env::args_os().nth(1);
    let root = given
        .as_ref()
        .map_or_else(get::home, |p| absolute(Path::new(p)));
    // The first run without a folder starts with the worked events, so the
    // viewer opens on an event and not on an empty list.
    if given.is_none()
        && !root.exists()
        && let Err(e) = get::worked(&root)
    {
        eprintln!("bodywave-viewer: {}: {e}", root.display());
    }
    gpui_platform::application().run(move |cx: &mut App| {
        if let Err(e) = fonts(cx) {
            eprintln!("bodywave-viewer: fonts: {e:#}");
        }
        let bounds = Bounds::centered(None, size(px(1200.0), px(900.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(PRODUCT.into()),
                ..Default::default()
            }),
            app_id: Some(APP_ID.into()),
            icon: icon(),
            ..Default::default()
        };
        let opened = cx.open_window(options, |window, cx| {
            cx.new(|cx| Viewer::new(root, window, cx))
        });
        if let Err(e) = opened {
            eprintln!("bodywave-viewer: {e:#}");
            cx.quit();
        }
        cx.activate(true);
    });
}
