use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};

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
use bodywave::sweep::{self, Row};
use bodywave::{green, inversion, run};

/// Kikuchi-Kanamori teleseismic body-wave inversion.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Write event.toml and structure.toml into DIR for a catalogue event: a
    /// USGS event id, such as us2000cjfy, or igp:REPORT for an IGP
    /// ACELDAT-PERU report, such as igp:2026-0830.
    New { event: String, dir: PathBuf },
    /// Run fetch, prep, green, invert and plot, then print a summary and the
    /// citations. Records already fetched beside the event file are reused.
    Run { event: PathBuf },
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
    /// Invert fort.1 for the slip on a fault plane into fort.24, fort.37,
    /// slip.svg and slip-waveforms.svg, beside the event file.
    Slip { event: PathBuf },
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
        Command::New { event, dir } => new(&event, &dir),
        Command::Run { event } => run(&event),
        Command::Fetch { event } => fetch(&event),
        Command::Prep { event } => prep(&event),
        Command::Green { event } => green(&event),
        Command::Invert { event } => invert(&event),
        Command::Plot { event } => draw(&event),
        Command::Slip { event } => slip(&event),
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

fn new(id: &str, dir: &Path) -> Result<(), String> {
    let file = dir.join("event.toml");
    if file.exists() {
        return Err(format!("{} exists", file.display()));
    }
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
    let local = local.as_ref().map(|(name, h)| (name.as_str(), h));
    let magnitude = local.map_or(&event.hypocentre, |(_, h)| h).magnitude;
    if magnitude < catalogue::SMALLEST {
        eprintln!(
            "bodywave: M{magnitude:.1} is under M{}: its teleseismic P may be too weak to invert",
            catalogue::SMALLEST
        );
    }
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    write(&file, catalogue::event_file(&event, local).as_bytes())?;
    write(&dir.join("structure.toml"), catalogue::STRUCTURE.as_bytes())?;
    println!("{} written. Next: bodywave run {0}", file.display());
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

fn run(path: &Path) -> Result<(), String> {
    let files = Files::beside(path);
    let config = config(path)?;
    // Before the fetch, which takes minutes.
    source_structure(&config, &config.structure_path(path)?)?;
    if files.stations.exists() && files.waveforms.exists() {
        println!(
            "Using the records already fetched into {}. Delete them to fetch again.",
            files.waveforms.parent().expect("a directory").display()
        );
    } else {
        fetch(path)?;
    }
    prep(path)?;
    green(path)?;

    let waveforms = fort1(&files)?;
    let greens = greens::read(&read(&files.fort3)?)
        .map_err(|e| format!("{}: {e}", files.fort3.display()))?;
    let solution = solve(&config, &waveforms, &greens, &files)?;
    figures(&(&solution).into(), &files)?;

    let structure = config.structure_path(path)?;
    let citations = event::citations(&read_to_string(&structure)?)
        .map_err(|e| format!("{}: {e}", structure.display()))?;
    let name = structure.file_name().unwrap_or_default().to_string_lossy();
    print!(
        "{}",
        run::summary(&solution, config.catalogue.as_ref(), (&name, &citations))
    );
    println!(
        "\n{}, {}, {}, {} and {} written",
        files.fort16.display(),
        files.json.display(),
        files.quakeml.display(),
        files.solution.display(),
        files.fits.display()
    );
    Ok(())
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
            Ok(Some(snr)) => println!("{}  converted, SNR {snr:.1}", channel.id()),
            Ok(None) => println!("{}  converted, SNR unknown", channel.id()),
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
    let structure = source_structure(&config, &config.structure_path(path)?)?;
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

fn slip(path: &Path) -> Result<(), String> {
    let config = config(path)?;
    let files = Files::beside(path);
    let structure = structure(&config.structure_path(path)?)?;
    let waveforms = fort1(&files)?;
    let parameters = config.slip(&waveforms)?;
    let searched = bodywave::slip::Searched {
        smoothing: config.slip.as_ref().is_some_and(|s| s.smoothing.is_none()),
        temporal: config.slip.as_ref().is_some_and(|s| s.temporal.is_none()),
    };
    let slip = if !searched.smoothing && !searched.temporal {
        bodywave::slip::invert(&parameters, &structure, &waveforms)
    } else {
        bodywave::slip::search(&parameters, &structure, &waveforms, searched).map(|search| {
            print!("{}", slip::trials(&search));
            search.slip
        })
    }
    .map_err(|e| e.to_string())?;
    write(&files.fort24, &slip::fort24(&slip))?;
    write(&files.fort37, slip::report(&slip).as_bytes())?;
    write(&files.slip, bodywave::plot::slip::map(&slip).as_bytes())?;
    write(
        &files.slip_fits,
        bodywave::plot::slip::waveforms(&slip).as_bytes(),
    )?;
    print!("{}", slip::summary(&slip));
    println!(
        "{}, {}, {} and {} written",
        files.fort24.display(),
        files.fort37.display(),
        files.slip.display(),
        files.slip_fits.display()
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
    // Every structure is checked before the first is computed.
    let models = structures
        .iter()
        .map(|file| source_structure(&config, file))
        .collect::<Result<Vec<_>, _>>()?;
    println!("{}", Row::header());
    let mut rows = Vec::new();
    for (file, model) in structures.iter().zip(&models) {
        let name = file
            .file_stem()
            .ok_or_else(|| format!("{}: not a file", file.display()))?;
        let files = beside.under(&beside.fort1.with_file_name(name));
        fs::create_dir_all(files.fort3.parent().expect("a directory"))
            .map_err(|e| format!("{}: {e}", files.fort3.display()))?;
        let greens = compute(&config, model, &waveforms, &files)?;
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

/// The inversion of `waveforms` and `greens`, written to `fort.16`,
/// `solution.json`, `solution.xml` and `fort.4`.
fn solve(
    config: &Config,
    waveforms: &Waveforms,
    greens: &Greens,
    files: &Files,
) -> Result<Solution, String> {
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

/// The structure at `path`, refused when a point of the event's source line
/// cannot be a source in it.
fn source_structure(config: &Config, path: &Path) -> Result<Structure, String> {
    let structure = structure(path)?;
    config
        .line()
        .check(&structure.source)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(structure)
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

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn read_to_string(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}
