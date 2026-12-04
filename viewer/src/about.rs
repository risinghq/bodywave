//! The About window: what the viewer is, its version, the method it
//! implements, and where its source lives. It opens apart from the main
//! window, so it never covers an event.

use std::time::Duration;

use gpui::{
    App, Bounds, ClipboardItem, Context, FocusHandle, Task, TitlebarOptions, Window, WindowBounds,
    WindowKind, WindowOptions, div, prelude::*, px, rgb, size,
};

use crate::ui::{self, Weight};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const PAPER: &str = "https://doi.org/10.1785/BSSA0810062335";
const SITE: &str = "https://bodywave.rising.sh";
const SOURCE: &str = "https://github.com/risinghq/bodywave";

pub struct About {
    focus: FocusHandle,
    /// Whether "Copy version" shows that it copied.
    copied: bool,
    _reset: Task<()>,
}

/// Brings the About window forward, opening it the first time.
pub fn open(cx: &mut App) {
    let open = cx.windows().into_iter().find_map(|w| w.downcast::<About>());
    if let Some(window) = open {
        let _ = window.update(cx, |_, window, _| window.activate_window());
        return;
    }
    let bounds = Bounds::centered(None, size(px(440.0), px(380.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("About bodywave".into()),
            ..Default::default()
        }),
        kind: WindowKind::Floating,
        is_resizable: false,
        is_minimizable: false,
        app_id: Some(crate::APP_ID.into()),
        icon: crate::icon(),
        ..Default::default()
    };
    let opened = cx.open_window(options, |window, cx| {
        cx.new(|cx| {
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            About {
                focus,
                copied: false,
                _reset: Task::ready(()),
            }
        })
    });
    if let Err(e) = opened {
        eprintln!("bodywave-viewer: about: {e:#}");
    }
}

impl About {
    fn copy(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(format!("bodywave {VERSION}")));
        self.copied = true;
        self._reset = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1500))
                .await;
            let _ = this.update(cx, |a, cx| {
                a.copied = false;
                cx.notify();
            });
        });
        cx.notify();
    }
}

/// A link that opens `url` in the browser.
fn link(id: &'static str, label: &'static str, url: &'static str) -> impl IntoElement {
    ui::button(id, label, Weight::Quiet, true).on_click(move |_, _, cx| cx.open_url(url))
}

impl Render for About {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let copy = if self.copied {
            "Copied"
        } else {
            "Copy version"
        };
        let citation = div()
            .flex()
            .flex_col()
            .gap_1()
            .text_xs()
            .child(ui::text(
                "It implements the method of Kikuchi and Kanamori (1991), \
                 Inversion of complex body waves, III. Bulletin of the \
                 Seismological Society of America 81(6), 2335–2350.",
                ui::MUTED,
            ))
            .child(link("paper", "doi:10.1785/BSSA0810062335", PAPER));
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|_, e: &gpui::KeyDownEvent, window, _| {
                if e.keystroke.key == "escape" {
                    window.remove_window();
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .gap_4()
            .p_6()
            .font_family(crate::paint::FONT)
            .text_sm()
            .text_color(rgb(ui::INK))
            .bg(rgb(ui::SURFACE))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap_3()
                    .child(crate::logo(px(48.0)))
                    .child(
                        div().flex().flex_col().child(ui::title("bodywave")).child(
                            ui::text(format!("Version {VERSION}"), ui::MUTED)
                                .font_features(ui::tabular()),
                        ),
                    )
                    .child(ui::text(
                        "Teleseismic body-wave inversion for earthquake sources.",
                        ui::INK,
                    ))
                    .child(citation)
                    .child(
                        div()
                            .flex()
                            .gap_4()
                            .text_xs()
                            .child(link("site", "Website", SITE))
                            .child(link("source", "Source", SOURCE))
                            .child(ui::text("Apache-2.0", ui::MUTED)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        ui::button("copy", copy, Weight::Secondary, true)
                            .w(px(116.0))
                            .flex()
                            .justify_center()
                            .on_click(cx.listener(|a, _, _, cx| a.copy(cx))),
                    )
                    .child(
                        ui::button("close", "Close", Weight::Primary, true)
                            .on_click(|_, window, _| window.remove_window()),
                    ),
            )
    }
}
