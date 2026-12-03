//! The page that adds events to the folder the viewer reads: the site's
//! worked events, a catalogue event with its records, or another folder. It
//! also signs in to EarthScope, which serves the records.

use bodywave::catalogue::usgs;
use bodywave::net::{self, login};
use gpui::{
    AnyElement, Context, Div, ElementId, PathPromptOptions, SharedString, Stateful, Task, div,
    prelude::*, rgb,
};

use crate::{Page, Viewer, get, note};

/// The page's state between frames.
pub struct Add {
    /// The download or search that runs, and what it does. One at a time.
    work: Option<(SharedString, Task<()>)>,
    /// How the last one ended: a message, and whether it is an error.
    outcome: Option<(String, bool)>,
    found: Vec<usgs::Listed>,
    login: Login,
    _login: Option<Task<()>>,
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

/// What the page says after `error`. EarthScope's refusal points to the
/// sign-in on the same page.
fn failure(error: net::Error) -> (String, bool) {
    match error {
        net::Error::Login(m) => (format!("{m}. Sign in to EarthScope below."), true),
        net::Error::Failed(m) => (m, true),
    }
}

impl Viewer {
    /// Runs `job` on the background executor, unless another runs, then
    /// hands its result to `done`.
    fn work<T: Send + 'static>(
        &mut self,
        label: impl Into<SharedString>,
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
                    Err(e) => v.add.outcome = Some(failure(e)),
                }
                cx.notify();
            });
        });
        self.add.work = Some((label.into(), task));
        cx.notify();
    }

    fn worked(&mut self, cx: &mut Context<Self>) {
        let root = self.root.clone();
        self.work(
            "Downloading the worked events",
            cx,
            move || get::worked(&root),
            |v, added, cx| {
                v.reload(cx);
                let message = match added {
                    0 => "The folder holds every worked event already.".into(),
                    1 => "Added 1 event.".into(),
                    n => format!("Added {n} events."),
                };
                v.add.outcome = Some((message, false));
            },
        );
    }

    fn search(&mut self, k: usize, cx: &mut Context<Self>) {
        let preset = &get::PRESETS[k];
        let query = (preset.search)();
        self.add.found.clear();
        self.work(
            format!("Searching {}", preset.label),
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
        self.work(
            format!("Downloading {id} and its records"),
            cx,
            move || get::catalogue(&root, &id),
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

    /// The page, as the column's children.
    pub fn add_page(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut column = vec![
            heading("Worked events"),
            note(
                "The events the site shows, with their records and structures.",
                MUTED,
            ),
            button("worked", "Download the worked events")
                .on_click(cx.listener(|v, _, _, cx| v.worked(cx)))
                .into_any_element(),
            heading("Catalogue"),
            note(
                "USGS events with a moment tensor. Choosing one writes its event file \
                 and structure and downloads its records from EarthScope.",
                MUTED,
            ),
            div()
                .flex()
                .gap_2()
                .children(get::PRESETS.iter().enumerate().map(|(k, p)| {
                    button(("preset", k), p.label)
                        .on_click(cx.listener(move |v, _, _, cx| v.search(k, cx)))
                }))
                .into_any_element(),
        ];
        column.extend(self.add.found.iter().enumerate().map(|(k, e)| {
            let h = &e.hypocentre;
            let id = e.id.clone();
            div()
                .id(("found", k))
                .px_2()
                .py_1()
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0xeef1f4)))
                .child(format!(
                    "{}   M {:.1}   {:.0} km   {}",
                    h.when(),
                    h.magnitude,
                    h.depth,
                    e.place
                ))
                .on_click(cx.listener(move |v, _, _, cx| v.catalogue(id.clone(), cx)))
                .into_any_element()
        }));
        column.push(heading("EarthScope"));
        column.push(match &self.add.login {
            Login::Out => button("sign-in", "Sign in to EarthScope")
                .on_click(cx.listener(|v, _, _, cx| v.sign_in(cx)))
                .into_any_element(),
            Login::Starting => note("Asking EarthScope for a code…", MUTED),
            Login::Waiting { code, address } => note(
                format!("Confirm the code {code} at {address}. The page is open in your browser."),
                0x111111,
            ),
            Login::In => note("Signed in. The records come from your account.", MUTED),
        });
        column.push(heading("Folder"));
        column.push(note(
            format!("The viewer reads {}.", self.root.display()),
            MUTED,
        ));
        column.push(
            button("open", "Open another folder…")
                .on_click(cx.listener(|v, _, _, cx| v.open_folder(cx)))
                .into_any_element(),
        );
        if let Some((label, _)) = &self.add.work {
            column.push(note(format!("{label}…"), MUTED));
        }
        if let Some((message, error)) = &self.add.outcome {
            column.push(note(message.clone(), if *error { ERROR } else { 0x111111 }));
        }
        column
    }
}

fn signed_out(this: &gpui::WeakEntity<Viewer>, cx: &mut gpui::AsyncApp, error: net::Error) {
    let _ = this.update(cx, |v, cx| {
        v.add.login = Login::Out;
        v.add.outcome = Some(failure(error));
        cx.notify();
    });
}

const MUTED: u32 = 0x55606e;
const ERROR: u32 = 0xb3261e;

fn heading(text: &'static str) -> AnyElement {
    div()
        .pt_2()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .child(text)
        .into_any_element()
}

fn button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .self_start()
        .px_3()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(rgb(0xc4cad2))
        .bg(rgb(0xffffff))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(0xeef1f4)))
        .child(label.into())
}
