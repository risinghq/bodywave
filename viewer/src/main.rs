//! The bodywave viewer: the figures of each event in a folder.

#![cfg_attr(target_family = "wasm", no_main)]

mod paint;

use std::path::{Path, PathBuf};

use bodywave::plot::figure::Figure;
use gpui::{
    App, Bounds, Context, SharedString, Window, WindowBounds, WindowOptions, canvas, div,
    prelude::*, px, rgb, size,
};

struct Event {
    name: SharedString,
    dir: PathBuf,
}

struct Viewer {
    events: Vec<Event>,
    selected: usize,
    figures: Result<Vec<Figure>, String>,
}

impl Viewer {
    fn new(events: Vec<Event>) -> Self {
        let figures = match events.first() {
            Some(e) => figures(&e.dir),
            None => Err("no event folder with a fort.4".into()),
        };
        Self {
            events,
            selected: 0,
            figures,
        }
    }

    fn select(&mut self, k: usize, cx: &mut Context<Self>) {
        self.selected = k;
        self.figures = figures(&self.events[k].dir);
        cx.notify();
    }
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
        let pages = match &self.figures {
            Ok(figures) => figures
                .iter()
                .map(|f| page(f.clone()).into_any_element())
                .collect::<Vec<_>>(),
            Err(e) => vec![div().p_4().child(e.clone()).into_any_element()],
        };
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
                    .children(pages),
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

/// The solution and its waveform fits, from the event's `fort.4`.
fn figures(dir: &Path) -> Result<Vec<Figure>, String> {
    let path = dir.join("fort.4");
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let plot =
        bodywave::formats::plot::read(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(vec![
        bodywave::plot::solution(&plot),
        bodywave::plot::waveforms(&plot),
    ])
}

/// `root` itself when it holds a `fort.4`, else its folders that do.
fn events(root: &Path) -> Vec<Event> {
    let event = |dir: PathBuf| Event {
        name: dir
            .file_name()
            .map_or_else(|| dir.display().to_string(), |n| n.to_string_lossy().into())
            .into(),
        dir,
    };
    if root.join("fort.4").is_file() {
        return vec![event(root.to_path_buf())];
    }
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("fort.4").is_file())
        .collect();
    dirs.sort();
    dirs.into_iter().map(event).collect()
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
        if let Err(e) = cx.open_window(options, |_, cx| cx.new(|_| Viewer::new(events))) {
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
