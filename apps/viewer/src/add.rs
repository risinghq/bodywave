//! The page that adds events to the folder the viewer reads: the worked
//! events it carries, or a catalogue event with its records. It also owns
//! the EarthScope login, which serves the records, and the choice of folder.

use bodywave_core::catalogue::usgs;
use bodywave_core::net::{self, login};
use gpui::{
    AnyElement, Context, FontWeight, PathPromptOptions, SharedString, Task, div, prelude::*, px,
    rgb,
};

use crate::ui::{self, Notice, Weight};
use crate::{Page, Viewer, get};

/// The page's state between frames.
pub struct Add {
    /// The download or search that runs. One at a time.
    work: Option<(Work, Task<()>)>,
    /// How the last one ended: a message, and whether it is an error.
    outcome: Option<(String, bool)>,
    /// The preset whose events `found` holds.
    preset: Option<usize>,
    found: Vec<usgs::Listed>,
    login: Login,
    _login: Option<Task<()>>,
}

enum Work {
    Worked,
    Search(usize),
    /// Downloading the catalogue event with this id.
    Catalogue(String),
}

impl Work {
    fn label(&self) -> String {
        match self {
            Work::Worked => "Adding the worked events".into(),
            Work::Search(k) => format!("Searching {}", get::PRESETS[*k].label),
            Work::Catalogue(id) => format!("Downloading {id} and its records"),
        }
    }
}

enum Login {
    Out,
    Starting,
    /// Waiting for the user to confirm `code` at `address`.
    Waiting {
        code: SharedString,
        address: SharedString,
    },
    In,
}

impl Add {
    pub fn new() -> Self {
        Self {
            work: None,
            outcome: None,
            preset: None,
            found: Vec::new(),
            login: if login::signed_in() {
                Login::In
            } else {
                Login::Out
            },
            _login: None,
        }
    }
}

/// What the page says after `error`.
fn failure(error: &net::Error) -> (String, bool) {
    match error {
        net::Error::Login(m) => (
            format!("{m}. Sign in to EarthScope to download records."),
            true,
        ),
        net::Error::Failed(m) => (m.clone(), true),
    }
}

impl Viewer {
    /// Runs `job` on the background executor, unless another runs, then
    /// hands its result to `done`.
    fn work<T: Send + 'static>(
        &mut self,
        work: Work,
        cx: &mut Context<Self>,
        job: impl FnOnce() -> Result<T, net::Error> + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        if self.add.work.is_some() {
            return;
        }
        self.add.outcome = None;
        let task = cx.spawn(async move |this, cx| {
            let result = cx.background_executor().spawn(async move { job() }).await;
            let _ = this.update(cx, |v, cx| {
                v.add.work = None;
                match result {
                    Ok(t) => done(v, t, cx),
                    Err(e) => {
                        if matches!(e, net::Error::Login(_)) {
                            v.add.login = Login::Out;
                        }
                        v.add.outcome = Some(failure(&e));
                    }
                }
                cx.notify();
            });
        });
        self.add.work = Some((work, task));
        cx.notify();
    }

    fn busy(&self) -> bool {
        self.add.work.is_some()
    }

    fn signed_in(&self) -> bool {
        matches!(self.add.login, Login::In)
    }

    fn worked(&mut self, cx: &mut Context<Self>) {
        let root = self.root.clone();
        self.work(
            Work::Worked,
            cx,
            move || get::worked(&root).map_err(|e| format!("{}: {e}", root.display()).into()),
            |v, added, cx| {
                v.reload(cx);
                let message = match added {
                    0 => "The folder holds every worked event already.".into(),
                    1 => "Added 1 event. It is in the sidebar.".into(),
                    n => format!("Added {n} events. They are in the sidebar."),
                };
                v.add.outcome = Some((message, false));
            },
        );
    }

    fn search(&mut self, k: usize, cx: &mut Context<Self>) {
        if self.busy() || !self.signed_in() {
            return;
        }
        let query = (get::PRESETS[k].search)();
        self.add.preset = Some(k);
        self.add.found.clear();
        self.work(
            Work::Search(k),
            cx,
            move || net::search(&query),
            |v, found, _| {
                if found.is_empty() {
                    v.add.outcome = Some(("USGS lists no such event.".into(), false));
                }
                v.add.found = found;
            },
        );
    }

    /// Writes catalogue event `id` with its records into the folder, then
    /// shows it.
    fn catalogue(&mut self, id: String, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let job_id = id.clone();
        self.work(
            Work::Catalogue(id),
            cx,
            move || get::catalogue(&root, &job_id),
            |v, dir, cx| {
                v.reload(cx);
                v.show(Page::Event(dir.join("event.toml")), cx);
            },
        );
    }

    fn open_folder(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(dir) = paths.into_iter().next()
            {
                let _ = this.update(cx, |v, cx| v.open(dir, cx));
            }
        })
        .detach();
    }

    /// Signs in to EarthScope: shows the code to confirm, opens the page
    /// that asks for it, and waits for the confirmation.
    fn sign_in(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.add.login, Login::Out) {
            return;
        }
        self.add.login = Login::Starting;
        self.add._login = Some(cx.spawn(async move |this, cx| {
            let pool = cx.background_executor().clone();
            let device = match pool.spawn(async { login::start() }).await {
                Ok(device) => device,
                Err(e) => return signed_out(&this, cx, e),
            };
            let shown = this.update(cx, |v, cx| {
                cx.open_url(&device.address);
                v.add.login = Login::Waiting {
                    code: device.code.clone().into(),
                    address: device.address.clone().into(),
                };
                cx.notify();
            });
            if shown.is_err() {
                return;
            }
            match pool.spawn(async move { login::finish(&device) }).await {
                Ok(()) => {
                    let _ = this.update(cx, |v, cx| {
                        v.add.login = Login::In;
                        cx.notify();
                    });
                }
                Err(e) => signed_out(&this, cx, e),
            }
        }));
        cx.notify();
    }

    /// The page that adds events.
    pub fn add_page(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(ui::title("Add events"))
                    .child(ui::text(
                        "Events you add appear in the sidebar. Opening one runs its inversions.",
                        ui::MUTED,
                    )),
            )
            .children(self.add_notice())
            .child(self.worked_card(cx))
            .child(self.catalogue_card(cx))
            .into_any_element()
    }

    fn add_notice(&self) -> Option<AnyElement> {
        if let Some((work, _)) = &self.add.work {
            return Some(ui::notice("add-work", Notice::Working(work.label().into())));
        }
        let (message, error) = self.add.outcome.as_ref()?;
        let message = SharedString::from(message.clone());
        Some(ui::notice(
            "add-outcome",
            if *error {
                Notice::Failed(message)
            } else {
                Notice::Done(message)
            },
        ))
    }

    fn worked_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let count = get::bundled();
        let text = match count {
            0 => "This build of the viewer carries no worked events.".into(),
            n => format!(
                "The {n} events the site shows, with their records and structures. \
                 They come with the viewer: no account or download needed."
            ),
        };
        ui::card()
            .child(ui::heading("Worked events"))
            .child(ui::text(text, ui::MUTED).max_w(px(560.0)))
            .child(
                ui::button(
                    "worked",
                    "Add the worked events",
                    Weight::Primary,
                    count > 0 && !self.busy(),
                )
                .on_click(cx.listener(|v, _, _, cx| v.worked(cx))),
            )
            .into_any_element()
    }

    fn catalogue_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let enabled = self.signed_in();
        let presets = div()
            .flex()
            .gap_2()
            .children(get::PRESETS.iter().enumerate().map(|(k, p)| {
                ui::chip(("preset", k), p.label, self.add.preset == Some(k), enabled)
                    .on_click(cx.listener(move |v, _, _, cx| v.search(k, cx)))
            }));
        ui::card()
            .child(ui::heading("USGS catalogue"))
            .child(
                ui::text(
                    "Events with a USGS moment tensor. Adding one writes its event file and \
                 structure, then downloads its records from EarthScope.",
                    ui::MUTED,
                )
                .max_w(px(560.0)),
            )
            .children(self.sign_in_prompt(cx))
            .child(presets)
            .child(self.found_table(cx))
            .into_any_element()
    }

    /// What the catalogue card says while the records need a login.
    fn sign_in_prompt(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let row = div()
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .py_2()
            .rounded_md()
            .bg(rgb(ui::PAGE));
        Some(
            match &self.add.login {
                Login::In => return None,
                Login::Out => row
                    .child(
                        div().flex_1().child(
                            "EarthScope serves the records. Sign in to search the catalogue.",
                        ),
                    )
                    .child(
                        ui::button("sign-in", "Sign in to EarthScope", Weight::Secondary, true)
                            .on_click(cx.listener(|v, _, _, cx| v.sign_in(cx))),
                    ),
                Login::Starting => row
                    .child(ui::pulse("sign-in-start"))
                    .child("Asking EarthScope for a code…"),
                Login::Waiting { code, address } => row.child(ui::pulse("sign-in-wait")).child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child("Confirm the code")
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .font_features(ui::tabular())
                                        .child(code.clone()),
                                )
                                .child("in your browser."),
                        )
                        .child(ui::text(format!("The page {address} is open."), ui::MUTED)),
                ),
            }
            .into_any_element(),
        )
    }

    /// The events the last search found, one row each, with the action
    /// that adds or opens it.
    fn found_table(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.add.preset.is_none() {
            if !self.signed_in() {
                return div().into_any_element();
            }
            return ui::text("Choose a search to list its events.", ui::MUTED).into_any_element();
        }
        if self.add.found.is_empty() {
            return div().into_any_element();
        }
        let columns = |date: AnyElement, mw: AnyElement, depth: AnyElement, place, action| {
            div()
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .py(px(6.0))
                .child(div().w(px(132.0)).flex_none().child(date))
                .child(div().w(px(36.0)).flex_none().flex().justify_end().child(mw))
                .child(
                    div()
                        .w(px(56.0))
                        .flex_none()
                        .flex()
                        .justify_end()
                        .child(depth),
                )
                .child(div().flex_1().min_w_0().truncate().child(place))
                .child(
                    div()
                        .w(px(72.0))
                        .flex_none()
                        .flex()
                        .justify_end()
                        .child(action),
                )
        };
        let head = columns(
            ui::label("Date (UTC)").into_any_element(),
            ui::label("Mw").into_any_element(),
            ui::label("Depth").into_any_element(),
            ui::label("Place").into_any_element(),
            div().into_any_element(),
        )
        .bg(rgb(ui::PAGE));
        let rows = self.add.found.iter().enumerate().map(|(k, e)| {
            let h = &e.hypocentre;
            let dir = self.root.join(get::folder(&e.id));
            let added = self
                .events
                .iter()
                .any(|v| v.file.parent() == Some(dir.as_path()));
            let adding = matches!(&self.add.work, Some((Work::Catalogue(id), _)) if *id == e.id);
            // The row takes the click; the button names what it does.
            let action = if adding {
                ui::text("Adding…", ui::MUTED).into_any_element()
            } else if added {
                ui::button(("open", k), "Open", Weight::Quiet, true).into_any_element()
            } else {
                ui::button(("add", k), "Add", Weight::Secondary, !self.busy())
                    .text_xs()
                    .py(px(2.0))
                    .into_any_element()
            };
            let id = e.id.clone();
            let file = dir.join("event.toml");
            columns(
                div().child(h.when()[..16].to_string()).into_any_element(),
                div()
                    .child(format!("{:.1}", h.magnitude))
                    .into_any_element(),
                div().child(format!("{:.0} km", h.depth)).into_any_element(),
                div().child(e.place.clone()).into_any_element(),
                action,
            )
            .id(("found", k))
            .border_t_1()
            .border_color(ui::line())
            .font_features(ui::tabular())
            .cursor_pointer()
            .hover(|s| s.bg(rgb(ui::HOVER)))
            .on_click(cx.listener(move |v, _, _, cx| {
                if added {
                    v.show(Page::Event(file.clone()), cx);
                } else {
                    v.catalogue(id.clone(), cx);
                }
            }))
        });
        div()
            .flex()
            .flex_col()
            .border_1()
            .border_color(ui::line())
            .rounded_md()
            .overflow_hidden()
            .child(head)
            .children(rows)
            .into_any_element()
    }

    /// The sidebar's footer: the EarthScope account and the folder.
    pub fn settings(&self, cx: &mut Context<Self>) -> gpui::Div {
        let account = match &self.add.login {
            Login::In => ui::text("Signed in", ui::MUTED).into_any_element(),
            Login::Out => ui::button("footer-sign-in", "Sign in", Weight::Quiet, true)
                .on_click(cx.listener(|v, _, _, cx| v.sign_in(cx)))
                .into_any_element(),
            Login::Starting => ui::text("Signing in…", ui::MUTED).into_any_element(),
            Login::Waiting { code, .. } => {
                ui::text(format!("Confirm {code}"), ui::MUTED).into_any_element()
            }
        };
        let setting = |name: &'static str, value: AnyElement| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(div().text_color(rgb(ui::MUTED)).child(name))
                .child(value)
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .border_t_1()
            .border_color(ui::line())
            .text_xs()
            .child(setting("EarthScope", account))
            .child(setting(
                "Folder",
                ui::button("folder", "Change…", Weight::Quiet, true)
                    .on_click(cx.listener(|v, _, _, cx| v.open_folder(cx)))
                    .into_any_element(),
            ))
            .child(
                div()
                    .id("root")
                    .w_full()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis_start()
                    .text_color(rgb(ui::MUTED))
                    .cursor_pointer()
                    .hover(|s| s.text_color(rgb(ui::INK)))
                    .on_click(cx.listener(|v, _, _, cx| cx.open_with_system(&v.root)))
                    .child(self.root.display().to_string()),
            )
    }
}

fn signed_out(this: &gpui::WeakEntity<Viewer>, cx: &mut gpui::AsyncApp, error: net::Error) {
    let _ = this.update(cx, |v, cx| {
        v.add.login = Login::Out;
        v.add.outcome = Some(failure(&error));
        cx.notify();
    });
}
