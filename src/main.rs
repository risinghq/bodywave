use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::builder::styling::{AnsiColor, Styles};
use clap::builder::{PossibleValue, PossibleValuesParser};
use clap::{Args, Parser, Subcommand};

use bodywave::catalogue::{self, igp, usgs};
use bodywave::event::{self, Config, Files};
use bodywave::export;
use bodywave::fetch::{self, miniseed, stationxml};
use bodywave::formats::greens::{self, Greens};
use bodywave::formats::plot::{self, Plot};
use bodywave::formats::slip;
use bodywave::formats::solution::{self, Solution};
use bodywave::formats::structure::Structure;
use bodywave::formats::waveforms::{self, Waveforms};
use bodywave::prep::{self, earth::Tables};
use bodywave::structures::Model;
use bodywave::sweep::{self, Row};
use bodywave::{green, inversion, run};

mod ui;

use ui::{Failure, Spinner};

const STYLES: Styles = Styles::styled()
    .header(AnsiColor::Green.on_default().bold())
    .usage(AnsiColor::Green.on_default().bold())
    .literal(AnsiColor::Cyan.on_default().bold())
    .placeholder(AnsiColor::Cyan.on_default())
    .error(AnsiColor::Red.on_default().bold())
    .valid(AnsiColor::Cyan.on_default().bold())
    .invalid(AnsiColor::Yellow.on_default().bold());

// clap strips the escapes when colour is off.
const EXAMPLES: &str = "\x1b[1;32mExamples:\x1b[0m
  \x1b[1;36mbodywave new us2000cjfy events/atiquipa-2018\x1b[0m    Write an event file for a USGS event
  \x1b[1;36mbodywave run events/atiquipa-2018/event.toml\x1b[0m    Fetch, invert and plot it
  \x1b[1;36mbodywave slip events/atiquipa-2018/event.toml\x1b[0m   Invert it for slip on a fault plane
  \x1b[1;36mbodywave sweep events/atiquipa-2018/event.toml\x1b[0m  Invert it under every built-in structure";

/// Kikuchi-Kanamori teleseismic body-wave inversion.
#[derive(Parser)]
#[command(version, styles = STYLES, after_help = EXAMPLES)]
struct Cli {
    /// Print only results, warnings and errors.
    #[arg(short, long, global = true)]
    quiet: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Args)]
struct Target {
    /// The event file, such as events/atiquipa-2018/event.toml. Every other
    /// file is read and written beside it.
    event: PathBuf,
}

#[derive(Subcommand)]
enum Command {
    /// Write an event file for a catalogue event.
    ///
    /// Writes event.toml and structure.toml into DIR.
    New {
        /// A USGS event id, such as us2000cjfy, or igp:REPORT for an IGP
        /// ACELDAT-PERU report, such as igp:2026-0830.
        event: String,
        /// The directory to write into. It must not hold an event.toml.
        dir: PathBuf,
        /// The structure to write as structure.toml.
        #[arg(long, default_value = "crust1", value_parser = models())]
        structure: String,
    },
    /// Fetch, prepare, invert and plot an event.
    ///
    /// Runs fetch, prep, green, invert and plot, then prints a summary and
    /// the citations. Records already fetched beside the event file are
    /// reused.
    Run(Target),
    /// Download the stations and records an event file selects.
    Fetch(Target),
    /// Convert the fetched records into fort.1.
    Prep(Target),
    /// Compute the Green's functions of fort.1 into fort.3.
    Green(Target),
    /// Invert fort.1 and fort.3 for the subevents.
    ///
    /// Writes fort.16, fort.4, solution.json and solution.xml.
    Invert(Target),
    /// Draw fort.4 as solution.svg and waveforms.svg.
    Plot(Target),
    /// Invert fort.1 for the slip on a fault plane.
    ///
    /// Writes fort.24, fort.37, slip.svg and slip-waveforms.svg. ABIC picks
    /// a smoothing weight the [slip] table leaves out.
    Slip(Target),
    /// Invert an event under several structures.
    ///
    /// Runs green, invert and plot once per structure, each into a directory
    /// named for the structure beside the event file, prints one line per
    /// structure and writes sweep.csv.
    Sweep {
        /// The event file, such as events/atiquipa-2018/event.toml.
        event: PathBuf,
        /// Built-in structures (crust1, ak135, prem-ocean) or structure files,
        /// such as structures/arequipa-2001.toml. Every built-in one when
        /// none is given.
        structures: Vec<String>,
    },
}

fn main() -> ExitCode {
    let start = Instant::now();
    let cli = Cli::parse();
    ui::set_quiet(cli.quiet);
    let result = match cli.command {
        Command::New {
            event,
            dir,
            structure,
        } => new(
            &event,
            &dir,
            structure.parse().expect("clap checked the name"),
        ),
        Command::Run(t) => run(&t.event),
        Command::Fetch(t) => fetch(&t.event),
        Command::Prep(t) => prep(&t.event),
        Command::Green(t) => green(&t.event),
        Command::Invert(t) => invert(&t.event),
        Command::Plot(t) => draw(&t.event),
        Command::Slip(t) => slip(&t.event),
        Command::Sweep { event, structures } => sweep(&event, &structures),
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

/// The built-in structures, for `--help` and the check of a name.
fn models() -> PossibleValuesParser {
    Model::ALL
        .map(|m| PossibleValue::new(m.name()).help(m.about()))
        .into()
}

fn new(id: &str, dir: &Path, model: Model) -> Result<(), Failure> {
    let file = dir.join("event.toml");
    if file.exists() {
        return Err(Failure::from(format!("{} exists", file.display()))
            .with_hint("pick another directory, or delete the file to write it again"));
    }
    let spinner = Spinner::start("Asking the catalogues");
    let (event, local) = match id.strip_prefix("igp:") {
        Some(report) => {
            let report = igp::Report::parse(report)?;
            let list = text(post_json(igp::URL, &igp::body(&report))?, igp::URL)?;
            let h = igp::hypocentre(&list, &report)?;
            let url = usgs::search_url(&h);
            let found = get(&url)?.ok_or_else(|| usgs::none_near(&h))?;
            let id = usgs::nearest(&text(Some(found), &url)?, &h)?;
            (usgs_event(&id)?, Some((format!("IGP report {report}"), h)))
        }
        None => (usgs_event(id)?, None),
    };
    drop(spinner);
    let local = local.as_ref().map(|(name, h)| (name.as_str(), h));
    let h = local.map_or(&event.hypocentre, |(_, h)| h);
    if h.magnitude < catalogue::SMALLEST {
        ui::warn(format_args!(
            "M{:.1} is under M{}: its teleseismic P may be too weak to invert",
            h.magnitude,
            catalogue::SMALLEST
        ));
    }
    let structure = model.toml(h.latitude, h.longitude);
    let title = event::structure(&structure)
        .map_err(|e| format!("the built-in {}: {e}", model.name()))?
        .title;
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    write(&file, catalogue::event_file(&event, local).as_bytes())?;
    write(&dir.join("structure.toml"), structure.as_bytes())?;
    ui::notice(format_args!(
        "{} written, with structure.toml from {title}. Next: bodywave run {0}",
        file.display()
    ));
    Ok(())
}

fn usgs_event(id: &str) -> Result<usgs::Event, String> {
    let url = usgs::event_url(id);
    let json = text(get(&url)?, &url)?;
    usgs::event(&json).map_err(|e| format!("USGS event {id}: {e}"))
}

fn text(body: Option<Vec<u8>>, url: &str) -> Result<String, String> {
    String::from_utf8(body.ok_or_else(|| format!("{url}: no content"))?)
        .map_err(|e| format!("{url}: {e}"))
}

fn run(path: &Path) -> Result<(), Failure> {
    let files = Files::beside(path);
    let config = config(path)?;
    // Before the fetch, which takes minutes.
    source_structure(&config, &config.structure_path(path)?)?;
    let mut clock = Instant::now();
    let mut step = |name| {
        ui::step(name, clock.elapsed());
        clock = Instant::now();
    };
    if files.stations.exists() && files.waveforms.exists() {
        ui::notice(format_args!(
            "Using the records already fetched into {}. Delete them to fetch again.",
            files.waveforms.parent().expect("a directory").display()
        ));
    } else {
        fetch(path)?;
        step("fetch");
    }
    prep(path)?;
    step("prep");
    green(path)?;
    step("green");

    let waveforms = fort1(&files)?;
    let greens = greens::read(&read(&files.fort3)?)
        .map_err(|e| format!("{}: {e}", files.fort3.display()))?;
    let solution = {
        let _spinner = Spinner::start("Inverting");
        solve(&config, &waveforms, &greens, &files)?
    };
    step("invert");
    figures(&(&solution).into(), &files)?;
    step("plot");

    let structure = config.structure_path(path)?;
    let citations = event::citations(&read_to_string(&structure)?)
        .map_err(|e| format!("{}: {e}", structure.display()))?;
    let name = structure.file_name().unwrap_or_default().to_string_lossy();
    // Sets the summary apart from the station lines.
    ui::detail("");
    print!(
        "{}",
        run::summary(&solution, config.catalogue.as_ref(), (&name, &citations))
    );
    ui::notice(format_args!(
        "{}, {}, {}, {} and {} written",
        files.fort16.display(),
        files.json.display(),
        files.quakeml.display(),
        files.solution.display(),
        files.fits.display()
    ));
    Ok(())
}

fn fetch(path: &Path) -> Result<(), Failure> {
    let config = config(path)?;
    let files = Files::beside(path);
    let tables = Tables::jb();
    let earth = tables.at(config.depth).map_err(|e| e.to_string())?;

    let spinner = Spinner::start("Fetching the station list");
    let xml = get(&fetch::station_url(&config))?.ok_or("no station matches the event file")?;
    let xml = String::from_utf8(xml).map_err(|e| format!("station response: {e}"))?;
    let channels = stationxml::parse(&xml).map_err(|e| format!("station response: {e}"))?;
    write(&files.stations, xml.as_bytes())?;
    drop(spinner);

    let spinner = Spinner::start("Fetching the records");
    let body = fetch::bulk(&config, &earth, &channels);
    let data = post(&fetch::dataselect_url(&config), &body)?.unwrap_or_default();
    write(&files.waveforms, &data)?;
    drop(spinner);
    ui::notice(format_args!(
        "{} channels, {} bytes of miniSEED",
        channels.len(),
        data.len()
    ));
    Ok(())
}

fn prep(path: &Path) -> Result<(), Failure> {
    let config = config(path)?;
    let files = Files::beside(path);
    let tables = Tables::jb();
    let earth = tables.at(config.depth).map_err(|e| e.to_string())?;
    let channels = stationxml::parse(&read_to_string(&files.stations)?)
        .map_err(|e| format!("{}: {e}", files.stations.display()))?;
    let traces = miniseed::read(&read(&files.waveforms)?)
        .map_err(|e| format!("{}: {e}", files.waveforms.display()))?;

    let event = config.event();
    let records: Vec<_> = channels
        .iter()
        .map(|c| match config.stations.excludes(c) {
            true => Err("excluded in the event file".to_owned()),
            false => fetch::record(c, &traces),
        })
        .collect();
    let (stations, outcomes) =
        prep::stations(&event, &earth, &records, &config.window(), config.p.min_snr);
    for (channel, outcome) in channels.iter().zip(&outcomes) {
        match outcome {
            Ok(Some(snr)) => ui::detail(format_args!("{}  converted, SNR {snr:.1}", channel.id())),
            Ok(None) => ui::detail(format_args!("{}  converted, SNR unknown", channel.id())),
            Err(e) => ui::detail(format_args!("{}  skipped: {e}", channel.id())),
        }
    }
    let waveforms = Waveforms {
        title: prep::title(&event, &earth),
        stations,
    };
    write(&files.fort1, waveforms::write(&waveforms).as_bytes())?;
    ui::notice(format_args!(
        "{} of {} channels written to {}",
        waveforms.stations.len(),
        channels.len(),
        files.fort1.display()
    ));
    Ok(())
}

fn green(path: &Path) -> Result<(), Failure> {
    let config = config(path)?;
    let files = Files::beside(path);
    let structure = source_structure(&config, &config.structure_path(path)?)?;
    let waveforms = fort1(&files)?;
    for station in &waveforms.stations {
        let note = if green::is_skipped(station) {
            "skipped: onset past the last sample"
        } else {
            "computed"
        };
        ui::detail(format_args!(
            "{}  {note}",
            green::short_name(station).trim_end()
        ));
    }
    let greens = {
        let _spinner = Spinner::start("Computing the Green's functions");
        compute(&config, &structure, &waveforms, &files)?
    };
    ui::notice(format_args!(
        "{} stations, {} depths, written to {}",
        greens.stations.len(),
        greens.nk,
        files.fort3.display()
    ));
    Ok(())
}

fn invert(path: &Path) -> Result<(), Failure> {
    let config = config(path)?;
    let files = Files::beside(path);
    let waveforms = fort1(&files)?;
    let greens = greens::read(&read(&files.fort3)?)
        .map_err(|e| format!("{}: {e}", files.fort3.display()))?;
    let solution = {
        let _spinner = Spinner::start("Inverting");
        solve(&config, &waveforms, &greens, &files)?
    };
    print!("{}", solution::summary(&solution));
    Ok(())
}

fn draw(path: &Path) -> Result<(), Failure> {
    let files = Files::beside(path);
    let data =
        plot::read(&read(&files.fort4)?).map_err(|e| format!("{}: {e}", files.fort4.display()))?;
    figures(&data, &files)?;
    ui::notice(format_args!(
        "{} and {} written",
        files.solution.display(),
        files.fits.display()
    ));
    Ok(())
}

fn slip(path: &Path) -> Result<(), Failure> {
    let config = config(path)?;
    let files = Files::beside(path);
    let structure = structure(&config.structure_path(path)?)?;
    let waveforms = fort1(&files)?;
    let parameters = config.slip(&waveforms)?;
    let searched = bodywave::slip::Searched {
        smoothing: config.slip.as_ref().is_some_and(|s| s.smoothing.is_none()),
        temporal: config.slip.as_ref().is_some_and(|s| s.temporal.is_none()),
    };
    let spinner = Spinner::start("Inverting for slip");
    let slip = if !searched.smoothing && !searched.temporal {
        bodywave::slip::invert(&parameters, &structure, &waveforms).map_err(|e| e.to_string())?
    } else {
        let search = bodywave::slip::search(&parameters, &structure, &waveforms, searched)
            .map_err(|e| e.to_string())?;
        drop(spinner);
        print!("{}", slip::trials(&search));
        search.slip
    };
    write(&files.fort24, &slip::fort24(&slip))?;
    write(&files.fort37, slip::report(&slip).as_bytes())?;
    write(&files.slip, bodywave::plot::slip::map(&slip).as_bytes())?;
    write(
        &files.slip_fits,
        bodywave::plot::slip::waveforms(&slip).as_bytes(),
    )?;
    print!("{}", slip::summary(&slip));
    ui::notice(format_args!(
        "{}, {}, {} and {} written",
        files.fort24.display(),
        files.fort37.display(),
        files.slip.display(),
        files.slip_fits.display()
    ));
    Ok(())
}

fn sweep(path: &Path, structures: &[String]) -> Result<(), Failure> {
    let config = config(path)?;
    let beside = Files::beside(path);
    let waveforms = fort1(&beside)?;
    if let Some(c) = &config.catalogue {
        println!("{}", sweep::catalogue(c));
    }
    let built_in: Vec<String>;
    let structures = if structures.is_empty() {
        built_in = Model::ALL.map(|m| m.name().to_owned()).to_vec();
        &built_in
    } else {
        structures
    };
    // Every structure is checked before the first is computed.
    let models = structures
        .iter()
        .map(|arg| named_structure(&config, arg))
        .collect::<Result<Vec<_>, _>>()?;
    println!("{}", Row::header());
    let mut rows = Vec::new();
    for (name, model) in &models {
        let files = beside.under(&beside.fort1.with_file_name(name));
        fs::create_dir_all(files.fort3.parent().expect("a directory"))
            .map_err(|e| format!("{}: {e}", files.fort3.display()))?;
        let solution = {
            let _spinner = Spinner::start("Computing and inverting");
            let greens = compute(&config, model, &waveforms, &files)?;
            let solution = solve(&config, &waveforms, &greens, &files)?;
            figures(&(&solution).into(), &files)?;
            solution
        };
        let row = Row::new(name, &solution, config.catalogue.as_ref());
        println!("{}", row.line());
        rows.push(row);
    }
    let table = beside.fort1.with_file_name("sweep.csv");
    write(&table, Row::csv(&rows).as_bytes())?;
    ui::notice(format_args!("{} written", table.display()));
    Ok(())
}

/// The Green's functions of `waveforms`, written to `fort.3`.
fn compute(
    config: &Config,
    structure: &Structure,
    waveforms: &Waveforms,
    files: &Files,
) -> Result<Greens, Failure> {
    let sampling = config.sampling()?;
    let greens =
        green::base(structure, waveforms, sampling, &config.line()).map_err(|e| e.to_string())?;
    write(&files.fort3, &greens::write(&greens))?;
    Ok(greens)
}

/// The inversion of `waveforms` and `greens`, written to `fort.16`,
/// `solution.json`, `solution.xml` and `fort.4`.
fn solve(
    config: &Config,
    waveforms: &Waveforms,
    greens: &Greens,
    files: &Files,
) -> Result<Solution, Failure> {
    let parameters = config.parameters(waveforms)?;
    let solution = inversion::invert(&parameters, waveforms, greens).map_err(|e| e.to_string())?;
    write(&files.fort16, solution::report(&solution).as_bytes())?;
    write(&files.json, export::json(&solution, config).as_bytes())?;
    write(
        &files.quakeml,
        export::quakeml(&solution, config).as_bytes(),
    )?;
    write(&files.fort4, &plot::write(&(&solution).into()))?;
    Ok(solution)
}

fn figures(data: &Plot, files: &Files) -> Result<(), Failure> {
    write(&files.solution, bodywave::plot::solution(data).as_bytes())?;
    write(&files.fits, bodywave::plot::waveforms(data).as_bytes())
}

fn config(path: &Path) -> Result<Config, Failure> {
    let text = fs::read_to_string(path).map_err(|e| {
        let failure = Failure::from(format!("{}: {e}", path.display()));
        match e.kind() {
            ErrorKind::NotFound => failure.with_hint(
                "write an event file with `bodywave new EVENT DIR`, such as `bodywave new us2000cjfy events/atiquipa-2018`",
            ),
            _ => failure,
        }
    })?;
    Ok(Config::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?)
}

fn structure(path: &Path) -> Result<Structure, Failure> {
    Ok(event::structure(&read_to_string(path)?).map_err(|e| format!("{}: {e}", path.display()))?)
}

/// The structure at `path`, refused when a point of the event's source line
/// cannot be a source in it.
fn source_structure(config: &Config, path: &Path) -> Result<Structure, Failure> {
    checked(config, structure(path)?, &path.display())
}

/// A `sweep` argument's name and structure: a built-in structure at the
/// epicentre, or the file at that path, named for its stem.
fn named_structure(config: &Config, arg: &str) -> Result<(String, Structure), Failure> {
    if let Ok(model) = arg.parse::<Model>() {
        let text = model.toml(config.latitude, config.longitude);
        let structure = event::structure(&text).map_err(|e| format!("{arg}: {e}"))?;
        return Ok((arg.to_owned(), checked(config, structure, &arg)?));
    }
    let path = Path::new(arg);
    let name = path
        .file_stem()
        .ok_or_else(|| format!("{arg}: neither a built-in structure nor a file"))?;
    Ok((
        name.to_string_lossy().into_owned(),
        source_structure(config, path)?,
    ))
}

/// `structure`, refused when a point of the event's source line cannot be a
/// source in it.
fn checked(
    config: &Config,
    structure: Structure,
    name: &dyn std::fmt::Display,
) -> Result<Structure, Failure> {
    config
        .line()
        .check(&structure.source)
        .map_err(|e| format!("{name}: {e}"))?;
    Ok(structure)
}

fn fort1(files: &Files) -> Result<Waveforms, Failure> {
    Ok(waveforms::parse(&read_to_string(&files.fort1)?)
        .map_err(|e| format!("{}: {e}", files.fort1.display()))?)
}

/// The body of a successful answer, or `None` for 204 No Content, which FDSN
/// services send when nothing matches.
fn get(url: &str) -> Result<Option<Vec<u8>>, String> {
    body(ureq::get(url).call(), url)
}

fn post(url: &str, body_text: &str) -> Result<Option<Vec<u8>>, String> {
    body(ureq::post(url).send(body_text), url)
}

fn post_json(url: &str, json: &str) -> Result<Option<Vec<u8>>, String> {
    body(
        ureq::post(url)
            .header("Content-Type", "application/json")
            .send(json),
        url,
    )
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

fn read(path: &Path) -> Result<Vec<u8>, Failure> {
    fs::read(path).map_err(|e| unreadable(path, e))
}

fn read_to_string(path: &Path) -> Result<String, Failure> {
    fs::read_to_string(path).map_err(|e| unreadable(path, e))
}

/// The failure to read `path`, with the command that writes it when it is
/// a stage's output that is missing.
fn unreadable(path: &Path, e: std::io::Error) -> Failure {
    let failure = Failure::from(format!("{}: {e}", path.display()));
    let writer = match path.file_name().and_then(|name| name.to_str()) {
        Some("stations.xml" | "waveforms.mseed") => "fetch",
        Some("fort.1") => "prep",
        Some("fort.3") => "green",
        Some("fort.4") => "invert",
        _ => return failure,
    };
    match e.kind() {
        ErrorKind::NotFound => failure.with_hint(format!(
            "run `bodywave {writer}` on the event file first, or `bodywave run` for every step"
        )),
        _ => failure,
    }
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    fs::write(path, bytes).map_err(|e| Failure::from(format!("{}: {e}", path.display())))
}
