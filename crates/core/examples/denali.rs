//! Times `green` and `inversion` on the Denali example in Rust and in the
//! reference Fortran, on the same inputs. Run it with
//! `cargo run --release -p bodywave-core --example denali`; it builds the Fortran with make
//! and gfortran.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use bodywave_core::formats::{greens, inversion, structure, waveforms};
use bodywave_core::green::{self, Line, Sampling};

const RUNS: usize = 20;

fn main() {
    let reference = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference");
    let input = reference.join("examples/input");
    let text = |name: &str| fs::read_to_string(input.join(name)).unwrap();
    let structure = structure::parse(&text("fort.2")).unwrap();
    let waveforms = waveforms::parse(&text("fort.1")).unwrap();
    let parameters = inversion::parse(&text("i_inversion")).unwrap();
    // `i_green`: 256 .5 15 5 1 1 90
    let sampling = Sampling { nt: 256, dt: 0.5 };
    let line = Line {
        h0: 15.0,
        dk: 5.0,
        nk: 1,
        k0: 1,
        dip: 90.0,
    };
    let greens = green::base(&structure, &waveforms, sampling, &line).unwrap();
    let rust_green = best(|| {
        green::base(&structure, &waveforms, sampling, &line).unwrap();
    });
    let rust_inversion = best(|| {
        bodywave_core::inversion::invert(&parameters, &waveforms, &greens).unwrap();
    });

    let status = Command::new("make")
        .args(["-C", reference.to_str().unwrap(), "--quiet", "all"])
        .status()
        .unwrap();
    assert!(status.success(), "make could not build the Fortran");
    let work = tempfile::tempdir().unwrap();
    for name in ["fort.1", "fort.2", "i_green", "i_inversion"] {
        fs::copy(input.join(name), work.path().join(name)).unwrap();
    }
    fs::write(work.path().join("fort.3"), greens::write(&greens)).unwrap();
    let program = |name: &str| reference.join("build/bin").join(name);
    let fortran_green = best(|| run(&program("green"), work.path()));
    let fortran_inversion = best(|| run(&program("inversion"), work.path()));

    println!("Best of {RUNS} runs on the Denali example");
    println!("Stage      Fortran      Rust");
    for (stage, fortran, rust) in [
        ("green", fortran_green, rust_green),
        ("inversion", fortran_inversion, rust_inversion),
    ] {
        println!("{stage:<9}  {:>7.1} ms  {:>5.1} ms", ms(fortran), ms(rust));
    }
}

fn best(mut f: impl FnMut()) -> Duration {
    (0..RUNS)
        .map(|_| {
            let start = Instant::now();
            f();
            start.elapsed()
        })
        .min()
        .unwrap()
}

/// The reference programs read and write fixed `fort.N` names in `dir`.
fn run(program: &PathBuf, dir: &Path) {
    let output = Command::new(program).current_dir(dir).output().unwrap();
    assert!(output.status.success(), "{} failed", program.display());
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}
