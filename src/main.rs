use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use bodywave::event::{self, Config, Files};
use bodywave::fetch::{self, miniseed, stationxml};
use bodywave::formats::greens::{self, Greens};
use bodywave::formats::plot::{self, Plot};
use bodywave::formats::solution::{self, Solution};
use bodywave::formats::structure::Structure;
use bodywave::formats::waveforms::{self, Waveforms};
use bodywave::prep::{self, earth::Tables};
use bodywave::sweep::{self, Row};
use bodywave::{green, inversion};

/// Kikuchi-Kanamori teleseismic body-wave inversion.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Download the stations and records an event file selects, beside it.
    Fetch { event: PathBuf },
    /// Convert the fetched records into fort.1, beside the event file.
    Prep { event: PathBuf },
    /// Compute the Green's functions of fort.1 into fort.3, beside the event
    /// file.
    Green { event: PathBuf },
    /// Invert fort.1 and fort.3 for the subevents into fort.16 and fort.4,
    /// beside the event file.
    Invert { event: PathBuf },
    /// Draw fort.4 as solution.svg and waveforms.svg, beside the event file.
    Plot { event: PathBuf },
    /// Run green, invert and plot once per structure file, each into a
    /// directory named for the file beside the event file, and print one
    /// line per structure.
    Sweep {
        event: PathBuf,
        #[arg(required = true)]
        structures: Vec<PathBuf>,
    },
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Fetch { event } => fetch(&event),
        Command::Prep { event } => prep(&event),
        Command::Green { event } => green(&event),
        Command::Invert { event } => invert(&event),
        Command::Plot { event } => draw(&event),
        Command::Sweep { event, structures } => sweep(&event, &structures),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("bodywave: {e}");
            ExitCode::FAILURE
        }
    }
}

fn fetch(path: &Path) -> Result<(), String> {
    let config = config(path)?;
    let files = Files::beside(path);
    let tables = Tables::jb();
    let earth = tables.at(config.depth).map_err(|e| e.to_string())?;

    let xml = get(&fetch::station_url(&config))?.ok_or("no station matches the event file")?;
    let xml = String::from_utf8(xml).map_err(|e| format!("station response: {e}"))?;
    let channels = stationxml::parse(&xml).map_err(|e| format!("station response: {e}"))?;
    write(&files.stations, xml.as_bytes())?;

    let body = fetch::bulk(&config, &earth, &channels);
    let data = post(&fetch::dataselect_url(&config), &body)?.unwrap_or_default();
    write(&files.waveforms, &data)?;
    println!(
        "{} channels, {} bytes of miniSEED",
        channels.len(),
        data.len()
    );
    Ok(())
}

fn prep(path: &Path) -> Result<(), String> {
    let config = config(path)?;
    let files = Files::beside(path);
    let tables = Tables::jb();
    let earth = tables.at(config.depth).map_err(|e| e.to_string())?;
    let channels = stationxml::parse(&read_to_string(&files.stations)?)
        .map_err(|e| format!("{}: {e}", files.stations.display()))?;
    let traces = miniseed::read(&read(&files.waveforms)?)
        .map_err(|e| format!("{}: {e}", files.waveforms.display()))?;

    let event = config.event();
    let records: Vec<_> = channels.iter().map(|c| fetch::record(c, &traces)).collect();
    let (stations, outcomes) = prep::stations(&event, &earth, &records, &config.window());
    for (channel, outcome) in channels.iter().zip(&outcomes) {
        match outcome {
            Ok(()) => println!("{}  converted", channel.id()),
            Err(e) => println!("{}  skipped: {e}", channel.id()),
        }
    }
    let waveforms = Waveforms {
        title: prep::title(&event, &earth),
        stations,
    };
    write(&files.fort1, waveforms::write(&waveforms).as_bytes())?;
    println!(
        "{} of {} channels written to {}",
        waveforms.stations.len(),
        channels.len(),
        files.fort1.display()
    );
    Ok(())
}

fn green(path: &Path) -> Result<(), String> {
    let config = config(path)?;
    let files = Files::beside(path);
    let structure = structure(&config.structure_path(path)?)?;
    let waveforms = fort1(&files)?;
    for station in &waveforms.stations {
        let note = if green::is_skipped(station) {
            "skipped: onset past the last sample"
        } else {
            "computed"
        };
        println!("{}  {note}", green::short_name(station).trim_end());
    }
    let greens = compute(&config, &structure, &waveforms, &files)?;
    println!(
        "{} stations, {} depths, written to {}",
        greens.stations.len(),
        greens.nk,
        files.fort3.display()
    );
    Ok(())
}

fn invert(path: &Path) -> Result<(), String> {
    let config = config(path)?;
    let files = Files::beside(path);
    let waveforms = fort1(&files)?;
    let greens = greens::read(&read(&files.fort3)?)
        .map_err(|e| format!("{}: {e}", files.fort3.display()))?;
    let solution = solve(&config, &waveforms, &greens, &files)?;
    print!("{}", solution::summary(&solution));
    Ok(())
}

fn draw(path: &Path) -> Result<(), String> {
    let files = Files::beside(path);
    let data =
        plot::read(&read(&files.fort4)?).map_err(|e| format!("{}: {e}", files.fort4.display()))?;
    figures(&data, &files)?;
    println!(
        "{} and {} written",
        files.solution.display(),
        files.fits.display()
    );
    Ok(())
}

fn sweep(path: &Path, structures: &[PathBuf]) -> Result<(), String> {
    let config = config(path)?;
    let beside = Files::beside(path);
    let waveforms = fort1(&beside)?;
    if let Some(c) = &config.catalogue {
        println!("{}", sweep::catalogue(c));
    }
    println!("{}", Row::header());
    let mut rows = Vec::new();
    for file in structures {
        let name = file
            .file_stem()
            .ok_or_else(|| format!("{}: not a file", file.display()))?;
        let files = beside.under(&beside.fort1.with_file_name(name));
        fs::create_dir_all(files.fort3.parent().expect("a directory"))
            .map_err(|e| format!("{}: {e}", files.fort3.display()))?;
        let greens = compute(&config, &structure(file)?, &waveforms, &files)?;
        let solution = solve(&config, &waveforms, &greens, &files)?;
        figures(&(&solution).into(), &files)?;
        let row = Row::new(
            &name.to_string_lossy(),
            &solution,
            config.catalogue.as_ref(),
        );
        println!("{}", row.line());
        rows.push(row);
    }
    let table = beside.fort1.with_file_name("sweep.csv");
    write(&table, Row::csv(&rows).as_bytes())?;
    println!("{} written", table.display());
    Ok(())
}

/// The Green's functions of `waveforms`, written to `fort.3`.
fn compute(
    config: &Config,
    structure: &Structure,
    waveforms: &Waveforms,
    files: &Files,
) -> Result<Greens, String> {
    let sampling = config.sampling()?;
    let greens =
        green::base(structure, waveforms, sampling, &config.line()).map_err(|e| e.to_string())?;
    write(&files.fort3, &greens::write(&greens))?;
    Ok(greens)
}

/// The inversion of `waveforms` and `greens`, written to `fort.16` and
/// `fort.4`.
fn solve(
    config: &Config,
    waveforms: &Waveforms,
    greens: &Greens,
    files: &Files,
) -> Result<Solution, String> {
    let parameters = config.parameters(waveforms)?;
    let solution = inversion::invert(&parameters, waveforms, greens).map_err(|e| e.to_string())?;
    write(&files.fort16, solution::report(&solution).as_bytes())?;
    write(&files.fort4, &plot::write(&(&solution).into()))?;
    Ok(solution)
}

fn figures(data: &Plot, files: &Files) -> Result<(), String> {
    write(&files.solution, bodywave::plot::solution(data).as_bytes())?;
    write(&files.fits, bodywave::plot::waveforms(data).as_bytes())
}

fn config(path: &Path) -> Result<Config, String> {
    Config::parse(&read_to_string(path)?).map_err(|e| format!("{}: {e}", path.display()))
}

fn structure(path: &Path) -> Result<Structure, String> {
    event::structure(&read_to_string(path)?).map_err(|e| format!("{}: {e}", path.display()))
}

fn fort1(files: &Files) -> Result<Waveforms, String> {
    waveforms::parse(&read_to_string(&files.fort1)?)
        .map_err(|e| format!("{}: {e}", files.fort1.display()))
}

/// The body of a successful answer, or `None` for 204 No Content, which FDSN
/// services send when nothing matches.
fn get(url: &str) -> Result<Option<Vec<u8>>, String> {
    body(ureq::get(url).call(), url)
}

fn post(url: &str, body_text: &str) -> Result<Option<Vec<u8>>, String> {
    body(ureq::post(url).send(body_text), url)
}

fn body(
    response: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    url: &str,
) -> Result<Option<Vec<u8>>, String> {
    const LIMIT: u64 = 1 << 30;
    let mut response = response.map_err(|e| format!("{url}: {e}"))?;
    if response.status() == 204 {
        return Ok(None);
    }
    response
        .body_mut()
        .with_config()
        .limit(LIMIT)
        .read_to_vec()
        .map(Some)
        .map_err(|e| format!("{url}: {e}"))
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn read_to_string(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}
