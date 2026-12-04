//! What the binary prints. Standard output carries what a command found:
//! the station verdicts, summaries and tables. Standard error carries the
//! rest: notices, step times, the spinner, warnings and errors. `--quiet`
//! keeps only the summaries, tables, warnings and errors. Colour follows
//! anstream: none when the stream is not a terminal or NO_COLOR is set.

use std::fmt::Display;
use std::io::IsTerminal;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anstream::{eprintln, println};
use anstyle::{AnsiColor, Style};
use bodywave_core::pipeline;
use indicatif::{ProgressBar, ProgressStyle};

static QUIET: AtomicBool = AtomicBool::new(false);

const ERROR: Style = AnsiColor::Red.on_default().bold();
const WARNING: Style = AnsiColor::Yellow.on_default().bold();
const HINT: Style = AnsiColor::Cyan.on_default().bold();
const DONE: Style = AnsiColor::Green.on_default().bold();
const DIM: Style = Style::new().dimmed();

pub fn set_quiet(quiet: bool) {
    QUIET.store(quiet, Ordering::Relaxed);
}

fn quiet() -> bool {
    QUIET.load(Ordering::Relaxed)
}

/// A line of what a command found that `--quiet` drops, such as one
/// station's verdict.
pub fn detail(line: impl Display) {
    if !quiet() {
        println!("{line}");
    }
}

/// A notice on standard error, such as which files were written.
pub fn notice(line: impl Display) {
    if !quiet() {
        eprintln!("{line}");
    }
}

pub fn warn(line: impl Display) {
    eprintln!("{WARNING}warning:{WARNING:#} {line}");
}

/// Times the steps of a command and prints a line as each ends.
pub struct Steps(Instant);

impl Steps {
    pub fn start() -> Self {
        Self(Instant::now())
    }

    /// Prints that the step `name` ended, with the time since the last one.
    pub fn done(&mut self, name: &str) {
        notice(format_args!(
            "{DONE}✓{DONE:#} {name:<7}{DIM}{}{DIM:#}",
            seconds(self.0.elapsed())
        ));
        self.0 = Instant::now();
    }
}

pub fn finished(start: Instant) {
    notice(format_args!(
        "{DIM}Finished in {}{DIM:#}",
        seconds(start.elapsed())
    ));
}

fn seconds(took: Duration) -> String {
    match took.as_secs_f64() {
        s if s < 10.0 => format!("{s:.1} s"),
        s if s < 120.0 => format!("{s:.0} s"),
        s => format!("{} min {:.0} s", (s / 60.0) as u64, s % 60.0),
    }
}

/// A spinner on standard error while a long step runs. It shows only on a
/// terminal and without `--quiet`, and clears when dropped.
pub struct Spinner(ProgressBar);

impl Spinner {
    pub fn start(message: &'static str) -> Self {
        if quiet() || !std::io::stderr().is_terminal() {
            return Self(ProgressBar::hidden());
        }
        let bar = ProgressBar::new_spinner()
            .with_style(
                ProgressStyle::with_template("{spinner} {msg} {elapsed}")
                    .expect("a valid template"),
            )
            .with_message(message);
        bar.enable_steady_tick(Duration::from_millis(100));
        Self(bar)
    }
}

impl Drop for Spinner {
    fn drop(&mut self) {
        self.0.finish_and_clear();
    }
}

/// A pipeline stage's progress: a spinner while a step runs, and the step's
/// line in `steps` when it ends.
pub struct Progress<'a> {
    steps: &'a mut Steps,
    spinner: Option<Spinner>,
}

impl<'a> Progress<'a> {
    pub fn new(steps: &'a mut Steps) -> Self {
        Self {
            steps,
            spinner: None,
        }
    }

    pub fn report(&mut self, progress: pipeline::Progress) {
        match progress {
            pipeline::Progress::Started(step) => self.spinner = Some(Spinner::start(step.doing())),
            pipeline::Progress::Finished(step) => {
                self.spinner = None;
                self.steps.done(step.name());
            }
        }
    }
}

/// A command's failure, and what to do about it when that is known.
pub struct Failure {
    message: String,
    hint: Option<String>,
}

impl Failure {
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn report(&self) {
        eprintln!("{ERROR}error:{ERROR:#} {}", self.message);
        if let Some(hint) = &self.hint {
            eprintln!("{HINT}hint:{HINT:#} {hint}");
        }
    }
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self {
            message,
            hint: None,
        }
    }
}

impl From<bodywave_core::net::Error> for Failure {
    fn from(error: bodywave_core::net::Error) -> Self {
        match error {
            bodywave_core::net::Error::Login(m) => Failure::from(m)
                .with_hint("run `bodywave login`, or set EARTHSCOPE_TOKEN to an access token"),
            bodywave_core::net::Error::Failed(m) => m.into(),
        }
    }
}

impl From<&str> for Failure {
    fn from(message: &str) -> Self {
        message.to_owned().into()
    }
}
