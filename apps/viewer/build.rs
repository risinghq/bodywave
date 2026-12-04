//! Packs the worked events into the viewer, and embeds the icon and version
//! information in the Windows executable.

use std::fs::{self, File};
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo::rerun-if-changed=assets/icon.ico");
    println!("cargo::rerun-if-changed=../../events");
    println!("cargo::rerun-if-env-changed=BODYWAVE_BUNDLE");
    bundle();
    // CARGO_CFG_TARGET_OS names the target; cfg!(windows) here would name the
    // machine that runs the build script.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        windows();
    }
}

/// Writes each event in ../../events with every file its inversion reads to
/// `$OUT_DIR/events.tar.gz`, the event file last, and their number to
/// `$OUT_DIR/events.count`. The records are not in git: an event without
/// them is left out with a warning, or fails the build when
/// `BODYWAVE_BUNDLE=all`, as the release workflow sets.
fn bundle() {
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let all = std::env::var("BODYWAVE_BUNDLE").as_deref() == Ok("all");
    let file = File::create(out.join("events.tar.gz")).expect("create events.tar.gz");
    let gzip = flate2::write::GzEncoder::new(file, flate2::Compression::best());
    let mut archive = tar::Builder::new(gzip);
    archive.mode(tar::HeaderMode::Deterministic);
    let mut dirs: Vec<PathBuf> = fs::read_dir("../../events")
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("event.toml").is_file())
        .collect();
    dirs.sort();
    let mut count = 0;
    for dir in dirs {
        let name = Path::new(dir.file_name().expect("an event folder has a name"));
        let files = match inputs(&dir) {
            Ok(files) => files,
            Err(e) if all => panic!("{}: {e}", dir.display()),
            Err(e) => {
                println!(
                    "cargo::warning={}: {e}; the viewer leaves it out",
                    dir.display()
                );
                continue;
            }
        };
        for file in files.iter().chain([&PathBuf::from("event.toml")]) {
            archive
                .append_path_with_name(dir.join(file), name.join(file))
                .expect("add an event file");
        }
        count += 1;
    }
    archive
        .into_inner()
        .and_then(|gzip| gzip.finish())
        .expect("write events.tar.gz");
    fs::write(out.join("events.count"), count.to_string()).expect("write events.count");
}

/// The files beside the event file in `dir` that an inversion reads, when
/// all are there. The records' names are those `bodywave_core::event::Files`
/// gives.
fn inputs(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let text = fs::read_to_string(dir.join("event.toml")).map_err(|e| e.to_string())?;
    let config: toml::Table = text.parse().map_err(|e| format!("event.toml: {e}"))?;
    let mut names = vec![PathBuf::from("stations.xml"), "waveforms.mseed".into()];
    let named = [
        config.get("structure"),
        config.get("tsunami").and_then(|t| t.get("file")),
    ];
    names.extend(
        named
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str())
            .map(PathBuf::from),
    );
    match names.iter().find(|n| !dir.join(n).is_file()) {
        Some(missing) => Err(format!("no {}", missing.display())),
        None => Ok(names),
    }
}

#[cfg(windows)]
fn windows() {
    // GPUI loads the window icon from resource id 1.
    winresource::WindowsResource::new()
        .set_icon_with_id("assets/icon.ico", "1")
        .set("ProductName", "bodywave")
        .set("FileDescription", "bodywave")
        .compile()
        .expect("embed the Windows resources");
}

#[cfg(not(windows))]
fn windows() {}
