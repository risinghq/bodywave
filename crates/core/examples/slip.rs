//! Times the slip search on a synthetic event the size of Arequipa 2001: the
//! Peru stations of the reference example, 12 by 6 cells with five time
//! windows, 720 unknowns, a checkerboard of slip and 5 percent noise. It needs
//! no network. Run it with `mise run bench`, or under a profiler with
//! `mise run profile`.

use std::fs;
use std::path::Path;
use std::time::Instant;

use bodywave_core::formats::slip::{Axis, Parameters};
use bodywave_core::formats::{slip, structure, waveforms};

fn main() {
    let input = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference/examples/input");
    let text = |name: &str| fs::read_to_string(input.join(name)).unwrap();
    let structure = structure::parse(&text("fort.2.Peru")).unwrap();
    let waveforms = waveforms::parse(&text("fort.1.Peru")).unwrap();
    let parameters = Parameters {
        strike_axis: Axis {
            count: 12,
            reference: 10,
            spacing: 30.0,
        },
        dip_axis: Axis {
            count: 6,
            reference: 3,
            spacing: 25.0,
        },
        rise: 6.0,
        lag: 6.0,
        windows: 5,
        // BOSA, TUC and SSPA are records 17, 19 and 22.
        weights: (1..=22)
            .map(|n| if [17, 19, 22].contains(&n) { 0.2 } else { 1.0 })
            .collect(),
        ..slip::parse(&text("i_mom3")).unwrap()
    };
    let moments: Vec<f32> = bodywave_core::slip::grid(&parameters)
        .iter()
        .enumerate()
        .map(|(n, s)| {
            let i = (s.x / parameters.strike_axis.spacing).round() as i32;
            let j = (s.y / parameters.dip_axis.spacing).round() as i32;
            let on = (i + j).rem_euclid(2) == 0;
            if n % parameters.windows == 0 && on {
                100.0
            } else {
                0.0
            }
        })
        .collect();
    let mut data =
        bodywave_core::slip::forward(&parameters, &structure, &waveforms, &moments).unwrap();
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    for station in &mut data.stations {
        let rms = (station.samples.iter().map(|v| v * v).sum::<f32>()
            / station.samples.len() as f32)
            .sqrt();
        for v in &mut station.samples {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *v += 0.05 * rms * ((state >> 40) as f32 / (1u64 << 23) as f32 - 1.0);
        }
    }
    let searched = bodywave_core::slip::Searched {
        smoothing: true,
        temporal: true,
    };
    let start = Instant::now();
    let search = bodywave_core::slip::search(&parameters, &structure, &data, searched).unwrap();
    let elapsed = start.elapsed();
    let slip = &search.slip;
    println!(
        "{} unknowns, {} equations, {} trials",
        slip.subevents.len(),
        slip.equations,
        search.trials.len()
    );
    println!(
        "smoothing {} temporal {} Mw {:.3} variance {:.4}",
        slip.parameters.smoothing, slip.parameters.temporal, slip.magnitude, slip.variance
    );
    println!("search {:.2} s", elapsed.as_secs_f64());
}
