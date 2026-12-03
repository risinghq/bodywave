use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::builder::styling::{AnsiColor, Styles};
use clap::builder::{PossibleValue, PossibleValuesParser};
use clap::{Args, Parser, Subcommand};
use libmseed::NsTime;

use bodywave::catalogue::{self, igp, usgs};
use bodywave::event::{self, Config, Files};
use bodywave::export;
use bodywave::fetch::{self, earthscope, miniseed, stationxml};
use bodywave::formats::greens::{self, Greens};
use bodywave::formats::plot::{self, Plot};
use bodywave::formats::slip;
use bodywave::formats::solution::{self, Solution};
use bodywave::formats::structure::Structure;
use bodywave::formats::waveforms::{self, Waveforms};
use bodywave::prep::{self, Motion, earth::Tables};
use bodywave::structures::Model;
use bodywave::sweep::{self, Row};
use bodywave::{green, inversion, run};

mod login;
mod ui;

use ui::{Failure, Spinner, Steps};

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
  \x1b[1;36mbodywave search -m 7\x1b[0m             List M7 events with a moment tensor
  \x1b[1;36mbodywave new us2000cjfy\x1b[0m          Write us2000cjfy/event.toml for a USGS event
  \x1b[1;36mbodywave run us2000cjfy\x1b[0m          Fetch its records and invert them
  \x1b[1;36mbodywave run\x1b[0m                     Run the event.toml here or in a parent directory
  \x1b[1;36mbodywave sweep\x1b[0m                   Invert it under every built-in structure
  \x1b[1;36mbodywave sweep -s ak135 my.toml\x1b[0m  Invert it under the structures named";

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
    /// The event file or its directory, such as events/atiquipa-2018. When
    /// left out, the event.toml in the current directory or the nearest
    /// parent. Every other file is read and written beside it.
    event: Option<PathBuf>,
}

impl Target {
    fn locate(self) -> Result<PathBuf, Failure> {
        match self.event {
            Some(path) if path.is_dir() => Ok(path.join("event.toml")),
            Some(path) => Ok(path),
            None => nearest_event(),
        }
    }
}

#[derive(Subcommand)]
enum Command {
    /// List catalogue events to invert.
    ///
    /// Asks USGS for the events with a moment tensor, newest first. Each row
    /// gives the id `bodywave new` takes.
    Search {
        /// The earliest origin: a year, a date such as 2001-06-23 or a UTC
        /// time.
        #[arg(long, default_value = "1990-01-01", value_parser = date)]
        from: String,
        /// The latest origin. Now when left out.
        #[arg(long, value_parser = date)]
        to: Option<String>,
        /// The smallest magnitude.
        #[arg(short, long, default_value_t = catalogue::SMALLEST)]
        min_magnitude: f32,
        /// Only events within --radius of this point, as LAT,LON, such as
        /// -16.1,-74.7.
        #[arg(long, value_name = "LAT,LON", allow_hyphen_values = true, value_parser = point)]
        near: Option<(f32, f32)>,
        /// The radius around --near, in degrees.
        #[arg(long, default_value_t = 5.0, requires = "near")]
        radius: f32,
        /// The most events to list.
        #[arg(short = 'n', long, default_value_t = 20)]
        limit: usize,
    },
    /// Write an event file for a catalogue event.
    ///
    /// Writes event.toml and structure.toml into DIR.
    New {
        /// A USGS event id, such as us2000cjfy, or igp:REPORT for an IGP
        /// ACELDAT-PERU report, such as igp:2026-0830.
        event: String,
        /// The directory to write into. It must not hold an event.toml.
        /// Named for the event when left out, such as igp-2026-0830.
        dir: Option<PathBuf>,
        /// The structure to write as structure.toml.
        #[arg(short, long, default_value = "crust1", value_parser = models())]
        structure: String,
    },
    /// Invert an event as its event file asks.
    ///
    /// Fetches the records when none are beside the event file and converts
    /// them into fort.1. Then inverts for subevents when the file has an
    /// [inversion] table, writing solution.json, solution.xml, solution.svg
    /// and waveforms.svg, and for slip on a fault plane when it has a [slip]
    /// table, writing slip.svg and slip-waveforms.svg. With no records but a
    /// fort.1, uses that fort.1 as it is.
    Run(Target),
    /// Download the stations and records again.
    ///
    /// `run` fetches them only when there are none, so this is how to fetch
    /// after changing what the event file selects.
    Fetch(Target),
    /// Invert an event under several structures.
    ///
    /// Converts the records as `run` does, then inverts for subevents once
    /// per structure, each into a directory named for the structure beside
    /// the event file. Prints one line per structure and writes sweep.csv.
    Sweep {
        #[command(flatten)]
        target: Target,
        /// Built-in structures (crust1, ak135, prem-ocean) or structure
        /// files, such as structures/arequipa-2001.toml. Every built-in one
        /// when left out.
        #[arg(short, long = "structure", value_name = "STRUCTURE", num_args = 1..)]
        structures: Vec<String>,
    },
}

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
        } => search(&usgs::Search {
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
        } => new(
            &event,
            dir,
            structure.parse().expect("clap checked the name"),
        ),
        Command::Run(t) => t.locate().and_then(|path| run(&path)),
        Command::Fetch(t) => t.locate().and_then(|path| {
            let config = config(&path)?;
            fetch(&config, &Files::beside(&path))
        }),
        Command::Sweep { target, structures } => {
            target.locate().and_then(|path| sweep(&path, &structures))
        }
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

/// The nearest event.toml in the current directory or a parent, as a path
/// relative to the current directory.
fn nearest_event() -> Result<PathBuf, Failure> {
    let cwd = std::env::current_dir().map_err(|e| format!("the current directory: {e}"))?;
    let mut up = PathBuf::new();
    for dir in cwd.ancestors() {
        if dir.join("event.toml").is_file() {
            return Ok(up.join("event.toml"));
        }
        up.push("..");
    }
    Err(
        Failure::from("no event.toml in the current directory or a parent").with_hint(
            "name the event file, or write one with `bodywave new EVENT`, such as `bodywave new us2000cjfy`",
        ),
    )
}

/// A year, date or UTC time for `search`, as the ISO 8601 time USGS takes.
fn date(text: &str) -> Result<String, String> {
    let time = match text.len() {
        4 => format!("{text}-01-01T00:00:00"),
        10 => format!("{text}T00:00:00"),
        _ => text.to_string(),
    };
    NsTime::parse(&time).map(|_| time).map_err(|_| {
        "expected a year such as 2001, a date such as 2001-06-23 or a time such as \
         2001-06-23T20:33:14"
            .into()
    })
}

/// LAT,LON in degrees.
fn point(text: &str) -> Result<(f32, f32), String> {
    let bad = || "expected LAT,LON in degrees, such as -16.1,-74.7".to_string();
    let (latitude, longitude) = text.split_once(',').ok_or_else(bad)?;
    let latitude: f32 = latitude.trim().parse().map_err(|_| bad())?;
    let longitude: f32 = longitude.trim().parse().map_err(|_| bad())?;
    if latitude.abs() > 90.0 || longitude.abs() > 180.0 {
        return Err(bad());
    }
    Ok((latitude, longitude))
}

fn search(query: &usgs::Search) -> Result<(), Failure> {
    let url = usgs::list_url(query);
    let found = {
        let _spinner = Spinner::start("Asking USGS");
        get(&url)?
    };
    let events = match found {
        Some(body) => usgs::listing(&text(Some(body), &url)?)?,
        None => Vec::new(),
    };
    if events.is_empty() {
        return Err(
            Failure::from("USGS lists no event with a moment tensor for that search").with_hint(
                "widen it with an earlier --from, a smaller --min-magnitude or a larger --radius",
            ),
        );
    }
    print!("{}", catalogue::table(&events));
    ui::notice(format_args!("Next: bodywave new {}", events[0].id));
    Ok(())
}

fn new(id: &str, dir: Option<PathBuf>, model: Model) -> Result<(), Failure> {
    let dir = dir.unwrap_or_else(|| PathBuf::from(id.replace(':', "-")));
    let dir = dir.as_path();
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
    let structure = model.toml(h.latitude, h.longitude, h.depth);
    let title = event::structure(&structure)
        .map_err(|e| format!("the built-in {}: {e}", model.name()))?
        .title;
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    write(&file, catalogue::event_file(&event, local).as_bytes())?;
    write(&dir.join("structure.toml"), structure.as_bytes())?;
    ui::notice(format_args!(
        "{} written, with structure.toml from {title}. Next: bodywave run {}",
        file.display(),
        dir.display()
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
    let source = match config.inversion {
        Some(_) => Some(source_structure(&config, &config.structure_path(path)?)?),
        None => None,
    };
    let mut steps = Steps::start();
    let waveforms = records(&config, &files, &mut steps)?;
    if source.is_none() && config.slip.is_none() {
        ui::notice(format_args!(
            "{} has neither an [inversion] nor a [slip] table, so nothing to invert",
            path.display()
        ));
    }
    if let Some(structure) = source {
        subevents(path, &config, &structure, &waveforms, &files, &mut steps)?;
    }
    if config.slip.is_some() {
        slip(path, &config, &waveforms, &files)?;
        steps.done("slip");
    }
    Ok(())
}

/// The event's waveforms: the records beside the event file converted into
/// fort.1, fetched first when there are none. With no records but a fort.1,
/// that fort.1 as it is.
fn records(config: &Config, files: &Files, steps: &mut Steps) -> Result<Waveforms, Failure> {
    let dir = files.fort1.parent().expect("a directory").display();
    if files.stations.exists() && files.waveforms.exists() {
        ui::notice(format_args!(
            "Using the records already fetched into {dir}. `bodywave fetch` fetches them again."
        ));
    } else if files.fort1.exists() {
        ui::notice(format_args!(
            "Using {} as it is: there are no records in {dir} to convert.",
            files.fort1.display()
        ));
        return fort1(files);
    } else {
        fetch(config, files)?;
        steps.done("fetch");
    }
    let waveforms = prep(config, files)?;
    steps.done("prep");
    Ok(waveforms)
}

/// Inverts for subevents, writes the solution and its figures, and prints
/// the summary and the citations.
fn subevents(
    path: &Path,
    config: &Config,
    structure: &Structure,
    waveforms: &Waveforms,
    files: &Files,
    steps: &mut Steps,
) -> Result<(), Failure> {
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
        compute(config, structure, waveforms, files)?
    };
    steps.done("green");
    let solution = {
        let _spinner = Spinner::start("Inverting");
        solve(config, waveforms, &greens, files)?
    };
    steps.done("invert");
    figures(&(&solution).into(), files)?;
    steps.done("plot");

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

fn fetch(config: &Config, files: &Files) -> Result<(), Failure> {
    let tables = Tables::jb();
    let earth = tables.at(config.depth).map_err(|e| e.to_string())?;

    let spinner = Spinner::start("Fetching the station list");
    let xml = get(&fetch::station_url(config))?.ok_or("no station matches the event file")?;
    let xml = String::from_utf8(xml).map_err(|e| format!("station response: {e}"))?;
    let channels = stationxml::parse(&xml).map_err(|e| format!("station response: {e}"))?;
    write(&files.stations, xml.as_bytes())?;
    drop(spinner);

    let spinner = Spinner::start("Fetching the records");
    let body = fetch::bulk(config, &earth, &channels);
    let data = dataselect(&fetch::dataselect_url(config), &body)?.unwrap_or_default();
    write(&files.waveforms, &data)?;
    drop(spinner);
    ui::notice(format_args!(
        "{} channels, {} bytes of miniSEED",
        channels.len(),
        data.len()
    ));
    Ok(())
}

/// The records converted into waveforms, written to fort.1.
fn prep(config: &Config, files: &Files) -> Result<Waveforms, Failure> {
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
    let p: Vec<usize> = (0..channels.len())
        .filter(|&i| !config.is_sh(&channels[i].code))
        .collect();
    let p_motions: Vec<_> = p
        .iter()
        .map(|&i| records[i].clone().map(Motion::from))
        .collect();
    let (mut stations, outcomes) = prep::stations(
        &event,
        &earth,
        &p_motions,
        &config.window(),
        config.p.min_snr,
    );
    let mut report: Vec<_> = p.iter().map(|&i| channels[i].id()).zip(outcomes).collect();
    if let (Some((sh_event, sh_window)), Some(sh)) = (config.sh(), &config.sh) {
        let pairs = fetch::horizontal_pairs(&channels);
        let sh_motions: Vec<_> = pairs
            .iter()
            .map(|&(i, j)| match (&records[i], &records[j]) {
                (Ok(a), Ok(b)) => prep::transverse(&sh_event, &earth, a.clone(), b.clone()),
                (Err(e), _) | (_, Err(e)) => Err(e.clone()),
            })
            .collect();
        let (sh_stations, outcomes) =
            prep::stations(&sh_event, &earth, &sh_motions, &sh_window, sh.min_snr);
        stations.extend(sh_stations);
        report.extend(pairs.iter().zip(outcomes).map(|(&(i, j), outcome)| {
            let code = &channels[j].code;
            (format!("{}+{code} SH", channels[i].id()), outcome)
        }));
    }
    for (id, outcome) in &report {
        match outcome {
            Ok(Some(snr)) => ui::detail(format_args!("{id}  converted, SNR {snr:.1}")),
            Ok(None) => ui::detail(format_args!("{id}  converted, SNR unknown")),
            Err(e) => ui::detail(format_args!("{id}  skipped: {e}")),
        }
    }
    let waveforms = Waveforms {
        title: prep::title(&event, &earth),
        stations,
    };
    write(&files.fort1, waveforms::write(&waveforms).as_bytes())?;
    ui::notice(format_args!(
        "{} of {} records written to {}",
        waveforms.stations.len(),
        report.len(),
        files.fort1.display()
    ));
    Ok(waveforms)
}

/// Inverts for slip on the [slip] table's plane, writes the slip and its
/// figures, and prints the summary.
fn slip(path: &Path, config: &Config, waveforms: &Waveforms, files: &Files) -> Result<(), Failure> {
    let structure = structure(&config.structure_path(path)?)?;
    let mut parameters = config.slip(waveforms)?;
    if let Some(file) = config.tsunami_path(path) {
        parameters.tsunami = config
            .tsunami(&read_to_string(&file)?)
            .map_err(|e| format!("{}: {e}", file.display()))?;
    }
    let searched = bodywave::slip::Searched {
        smoothing: config.slip.as_ref().is_some_and(|s| s.smoothing.is_none()),
        temporal: config.slip.as_ref().is_some_and(|s| s.temporal.is_none()),
    };
    let spinner = Spinner::start("Inverting for slip");
    let slip = if !searched.smoothing && !searched.temporal {
        bodywave::slip::invert(&parameters, &structure, waveforms).map_err(|e| e.to_string())?
    } else {
        let search = bodywave::slip::search(&parameters, &structure, waveforms, searched)
            .map_err(|e| e.to_string())?;
        drop(spinner);
        print!("{}", slip::trials(&search));
        search.slip
    };
    write(&files.fort24, &slip::fort24(&slip))?;
    write(&files.fort37, slip::report(&slip).as_bytes())?;
    write(
        &files.slip,
        bodywave::plot::slip::map(&slip).svg().as_bytes(),
    )?;
    write(
        &files.slip_fits,
        bodywave::plot::slip::waveforms(&slip).svg().as_bytes(),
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
    let built_in: Vec<String>;
    let structures = if structures.is_empty() {
        built_in = Model::ALL.map(|m| m.name().to_owned()).to_vec();
        &built_in
    } else {
        structures
    };
    // Every structure is checked before the fetch, which takes minutes.
    let models = structures
        .iter()
        .map(|arg| named_structure(&config, arg))
        .collect::<Result<Vec<_>, _>>()?;
    let waveforms = records(&config, &beside, &mut Steps::start())?;
    if let Some(c) = &config.catalogue {
        println!("{}", sweep::catalogue(c));
    }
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
    write(
        &files.solution,
        bodywave::plot::solution(data).svg().as_bytes(),
    )?;
    write(
        &files.fits,
        bodywave::plot::waveforms(data).svg().as_bytes(),
    )
}

fn config(path: &Path) -> Result<Config, Failure> {
    let text = fs::read_to_string(path).map_err(|e| {
        let failure = Failure::from(format!("{}: {e}", path.display()));
        match e.kind() {
            ErrorKind::NotFound => failure.with_hint(
                "write an event file with `bodywave new EVENT`, such as `bodywave new us2000cjfy`",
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
        let text = model.toml(config.latitude, config.longitude, config.line().h0);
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

/// A dataselect request, with the EarthScope login when the service is
/// EarthScope's.
fn dataselect(url: &str, body_text: &str) -> Result<Option<Vec<u8>>, Failure> {
    let earthscope = earthscope::serves(url);
    let mut request = ureq::post(url);
    if earthscope && let Some(token) = login::token()? {
        request = request.header("Authorization", format!("Bearer {token}"));
    }
    match request.send(body_text) {
        Err(ureq::Error::StatusCode(code @ (401 | 403))) if earthscope => Err(Failure::from(
            format!("{url}: EarthScope refused the download ({code}) without a valid login"),
        )
        .with_hint(login::HINT)),
        response => Ok(body(response, url)?),
    }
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
    fs::read(path).map_err(|e| Failure::from(format!("{}: {e}", path.display())))
}

fn read_to_string(path: &Path) -> Result<String, Failure> {
    fs::read_to_string(path).map_err(|e| Failure::from(format!("{}: {e}", path.display())))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    fs::write(path, bytes).map_err(|e| Failure::from(format!("{}: {e}", path.display())))
}
