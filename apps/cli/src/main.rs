use std::process::ExitCode;
use std::time::Instant;

use clap::Parser;

use bodywave_core::catalogue::usgs;
use bodywave_core::event::Files;

mod catalogue;
mod cli;
mod files;
mod login;
mod records;
mod run;
mod sweep;
mod ui;

use cli::{Cli, Command};

fn main() -> ExitCode {
    let start = Instant::now();
    let cli = Cli::parse();
    ui::set_quiet(cli.quiet);
    let result = match cli.command {
        Command::Search {
            from,
            to,
            min_magnitude,
            near,
            radius,
            limit,
        } => catalogue::search(&usgs::Search {
            from,
            to,
            min_magnitude,
            near: near.map(|(latitude, longitude)| (latitude, longitude, radius)),
            limit,
        }),
        Command::New {
            event,
            dir,
            structure,
        } => catalogue::new(
            &event,
            dir,
            structure.parse().expect("clap checked the name"),
        ),
        Command::Run(t) => t.locate().and_then(|path| run::run(&path)),
        Command::Fetch(t) => t.locate().and_then(|path| {
            let config = files::config(&path)?;
            records::fetch(&config, &Files::beside(&path))
        }),
        Command::Sweep { target, structures } => target
            .locate()
            .map_err(|failure| {
                // With no EVENT, -s may have taken the event as a structure.
                if structures.is_empty() {
                    failure
                } else {
                    failure.with_hint(
                        "name the event before -s, which takes every value after it, \
                         such as `bodywave sweep my.toml -s ak135`",
                    )
                }
            })
            .and_then(|path| sweep::sweep(&path, &structures)),
        Command::Login => login::login(),
    };
    match result {
        Ok(()) => {
            ui::finished(start);
            ExitCode::SUCCESS
        }
        Err(failure) => {
            failure.report();
            ExitCode::FAILURE
        }
    }
}
