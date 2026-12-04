//! The viewer's palette and the controls its pages share. The colours match
//! the site's stylesheet.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, Div, ElementId, FontFeatures, FontWeight, Hsla,
    SharedString, Stateful, div, prelude::*, px, rgb, rgba,
};

pub const INK: u32 = 0x111111;
pub const MUTED: u32 = 0x55606e;
pub const PAGE: u32 = 0xf4f5f7;
pub const SURFACE: u32 = 0xffffff;
pub const HOVER: u32 = 0xeef1f4;
pub const SELECTED: u32 = 0xdde3ea;
pub const ACCENT: u32 = 0x0b5cad;
const ACCENT_HOVER: u32 = 0x094d91;
const ACCENT_PRESSED: u32 = 0x083f77;
const ACCENT_TINT: u32 = 0xe7f0fa;
pub const ERROR: u32 = 0xb3261e;
const ERROR_TINT: u32 = 0xfbeceb;

/// A border that recedes into the surface under it.
pub fn line() -> Hsla {
    rgba(0x1118271f).into()
}

/// Figures of one width, so numbers stack in columns.
pub fn tabular() -> FontFeatures {
    FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))
}

pub fn title(text: impl Into<SharedString>) -> Div {
    div()
        .text_xl()
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

pub fn heading(text: impl Into<SharedString>) -> Div {
    div()
        .text_base()
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

/// A small uppercase label over a group.
pub fn label(text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(MUTED))
        .child(text.into().to_uppercase())
}

pub fn text(text: impl Into<SharedString>, colour: u32) -> Div {
    div().text_color(rgb(colour)).child(text.into())
}

/// A white panel that holds one way to do something.
pub fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .bg(rgb(SURFACE))
        .border_1()
        .border_color(line())
        .rounded_lg()
}

#[derive(Clone, Copy, PartialEq)]
pub enum Weight {
    /// The one next step on a page.
    Primary,
    Secondary,
    /// A link-like action inside text or a row.
    Quiet,
}

/// A button. A disabled one looks inert and takes no hover; its caller
/// still decides whether a click does anything.
pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    weight: Weight,
    enabled: bool,
) -> Stateful<Div> {
    let base = div()
        .id(id)
        .flex_none()
        .self_start()
        .rounded_md()
        .font_weight(FontWeight::SEMIBOLD)
        .child(label.into());
    let base = match weight {
        Weight::Primary | Weight::Secondary => base.px_3().py(px(6.0)),
        Weight::Quiet => base,
    };
    if !enabled {
        return match weight {
            Weight::Primary => base.bg(rgb(SELECTED)).text_color(rgb(MUTED)),
            Weight::Secondary => base.border_1().border_color(line()).text_color(rgb(MUTED)),
            Weight::Quiet => base.text_color(rgb(MUTED)),
        };
    }
    let base = base.cursor_pointer();
    match weight {
        Weight::Primary => base
            .bg(rgb(ACCENT))
            .text_color(rgb(SURFACE))
            .hover(|s| s.bg(rgb(ACCENT_HOVER)))
            .active(|s| s.bg(rgb(ACCENT_PRESSED))),
        Weight::Secondary => base
            .bg(rgb(SURFACE))
            .border_1()
            .border_color(rgba(0x11182733))
            .hover(|s| s.bg(rgb(HOVER)))
            .active(|s| s.bg(rgb(SELECTED))),
        Weight::Quiet => base
            .text_color(rgb(ACCENT))
            .hover(|s| s.text_color(rgb(ACCENT_HOVER)))
            .active(|s| s.text_color(rgb(ACCENT_PRESSED))),
    }
}

/// A choice among several, such as a search preset. The selected one is
/// tinted, outlined and coloured, so it differs in more than one way. A
/// disabled one looks inert, as a disabled button does.
pub fn chip(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    enabled: bool,
) -> Stateful<Div> {
    let base = div()
        .id(id)
        .flex_none()
        .px_3()
        .py(px(6.0))
        .rounded_full()
        .border_1()
        .child(label.into());
    if !enabled {
        return base.border_color(line()).text_color(rgb(MUTED));
    }
    let base = base.cursor_pointer();
    if selected {
        base.bg(rgb(ACCENT_TINT))
            .border_color(rgb(ACCENT))
            .text_color(rgb(ACCENT))
    } else {
        base.bg(rgb(SURFACE))
            .border_color(rgba(0x11182733))
            .hover(|s| s.bg(rgb(HOVER)))
            .active(|s| s.bg(rgb(SELECTED)))
    }
}

/// A segmented control: one segment per view of the same thing. The
/// selected segment is raised on a white face; every label keeps its weight
/// so the strip never reflows.
pub fn segments(
    id: &'static str,
    labels: impl IntoIterator<Item = SharedString>,
    selected: usize,
    on_select: impl Fn(usize, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Div {
    let on_select = std::rc::Rc::new(on_select);
    div()
        .flex()
        .flex_none()
        .self_start()
        .gap(px(2.0))
        .p(px(3.0))
        .rounded_lg()
        .bg(rgb(SELECTED))
        .children(labels.into_iter().enumerate().map(|(k, label)| {
            let segment = div()
                .id((id, k))
                .px_3()
                .py(px(5.0))
                .rounded_md()
                .child(label);
            if k == selected {
                segment
                    .bg(rgb(SURFACE))
                    .border_1()
                    .border_color(line())
                    .text_color(rgb(INK))
            } else {
                let on_select = on_select.clone();
                segment
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .text_color(rgb(MUTED))
                    .cursor_pointer()
                    .hover(|s| s.text_color(rgb(INK)).bg(rgb(HOVER)))
                    .on_click(move |_, window, cx| on_select(k, window, cx))
            }
        }))
}

/// Where one step of a job stands.
#[derive(Clone, Copy, PartialEq)]
pub enum Mark {
    Pending,
    Running,
    Done,
    Skipped,
    Failed,
}

/// The mark before a step: a tick, a pulse, a cross, or an empty ring. Each
/// has its own shape as well as its colour.
pub fn mark(id: impl Into<ElementId>, mark: Mark) -> AnyElement {
    let slot = div()
        .flex_none()
        .size(px(18.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full();
    match mark {
        Mark::Running => slot.child(pulse(id)),
        Mark::Done => slot
            .bg(rgb(ACCENT))
            .text_color(rgb(SURFACE))
            .text_xs()
            .child("✓"),
        Mark::Failed => slot
            .bg(rgb(ERROR))
            .text_color(rgb(SURFACE))
            .text_xs()
            .child("×"),
        Mark::Pending | Mark::Skipped => slot.border_1().border_color(rgba(0x11182740)),
    }
    .into_any_element()
}

/// A small dot that marks a row, such as an event whose run failed.
pub fn dot(colour: u32) -> AnyElement {
    div()
        .flex_none()
        .size(px(8.0))
        .rounded_full()
        .bg(rgb(colour))
        .into_any_element()
}

/// A dot that pulses while work runs.
pub fn pulse(id: impl Into<ElementId>) -> AnyElement {
    div()
        .flex_none()
        .size(px(8.0))
        .rounded_full()
        .bg(rgb(ACCENT))
        .with_animation(
            id,
            Animation::new(Duration::from_millis(1200))
                .repeat()
                .with_easing(gpui::pulsating_between(0.3, 1.0)),
            |dot, delta| dot.opacity(delta),
        )
        .into_any_element()
}

/// What a page says about its work: running, done, or failed.
pub enum Notice {
    Working(SharedString),
    Done(SharedString),
    Failed(SharedString),
}

/// A strip at the top of a page. A failure says so in words as well as
/// colour.
pub fn notice(id: impl Into<ElementId>, notice: Notice) -> AnyElement {
    let strip = div()
        .flex()
        .items_center()
        .gap_2()
        .px_3()
        .py_2()
        .rounded_md()
        .border_1();
    match notice {
        Notice::Working(message) => strip
            .bg(rgb(ACCENT_TINT))
            .border_color(rgba(0x0b5cad33))
            .child(pulse(id))
            .child(format!("{message}…")),
        Notice::Done(message) => strip.bg(rgb(SURFACE)).border_color(line()).child(message),
        Notice::Failed(message) => strip
            .bg(rgb(ERROR_TINT))
            .border_color(rgba(0xb3261e40))
            .text_color(rgb(ERROR))
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Error"))
            .child(div().flex_1().child(message)),
    }
    .into_any_element()
}
