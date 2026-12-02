//! The figures `gr3` draws from the slip inversion: the slip on the fault
//! under the moment rate, and the waveform fits.

use super::svg::{self, Svg};
use super::{BLACK, MARGIN, WIDTH, fits, scientific, tick_step, time_axis};
use crate::formats::plot::Trace;
use crate::formats::slip::Slip;

/// ColorBrewer's YlOrRd, from no slip to the largest.
const RAMP: [(f64, f64, f64); 5] = [
    (255.0, 255.0, 204.0),
    (254.0, 217.0, 118.0),
    (253.0, 141.0, 60.0),
    (227.0, 26.0, 28.0),
    (128.0, 0.0, 38.0),
];

/// The moment rate, and the slip of each cell with its rake.
pub fn map(s: &Slip) -> String {
    let mut svg = Svg::new();
    header(&mut svg, s);
    moment_rate(&mut svg, s, (MARGIN + 30.0, 110.0), (520.0, 110.0));
    let height = fault(&mut svg, s, 300.0);
    svg.finish(WIDTH, height)
}

/// Observed and synthetic records, as `waveforms` draws them for `fort.4`.
pub fn waveforms(s: &Slip) -> String {
    let mut svg = Svg::new();
    header(&mut svg, s);
    let traces: Vec<Trace> = s.stations.iter().map(|st| Trace::from(&st.fit)).collect();
    let samples = traces.first().map_or(0, |t| t.observed.len());
    fits(svg, &traces, samples as f64 * s.parameters.dt as f64)
}

fn header(svg: &mut Svg, s: &Slip) {
    let p = &s.parameters;
    svg.text((MARGIN, 42.0), 22.0, &p.title, "font-weight=\"bold\"");
    let line = format!(
        "Fault {:.0}/{:.0}/{:.0} · smoothing {}, temporal {} · residual variance {:.4} · rigidity {:.1} GPa",
        p.strike,
        p.dip,
        p.rake,
        p.smoothing,
        p.temporal,
        s.variance,
        s.rigidity / 1e9
    );
    svg.text((MARGIN, 66.0), 13.0, &line, "fill=\"#444\"");
}

/// The sum of every subevent's triangle, in seconds after the onset.
fn moment_rate(svg: &mut Svg, s: &Slip, origin: (f64, f64), size: (f64, f64)) {
    let (left, top) = origin;
    let (width, height) = size;
    let p = &s.parameters;
    let rise = (p.rise as f64).max(p.dt as f64);
    let step = (rise / 8.0).min(p.dt as f64);
    let last = s
        .subevents
        .iter()
        .map(|e| e.time as f64)
        .fold(0.0, f64::max);
    let duration = last + 2.0 * rise;
    let n = (duration / step).ceil() as usize + 1;
    // Units of 1e18 N m/s.
    let rate: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 * step;
            s.subevents
                .iter()
                .map(|e| e.moment as f64 * triangle(t - e.time as f64, rise))
                .sum()
        })
        .collect();
    let peak = rate.iter().cloned().fold(0.0, f64::max);
    let scale = if peak > 0.0 { peak } else { 1.0 };
    let base = top + height;
    let x = |i: usize| left + width * (i as f64 * step) / duration;
    let y = |v: f64| base - height * v / scale;
    svg.text(
        (left, top - 8.0),
        13.0,
        "Moment rate",
        "font-weight=\"bold\"",
    );
    let outline = (0..n).map(|i| (x(i), y(rate[i])));
    svg.polygon(
        outline.clone().chain([(x(n - 1), base), (x(0), base)]),
        "fill=\"#999\" fill-opacity=\"0.45\" stroke=\"none\"",
    );
    svg.polyline(
        outline,
        &format!("fill=\"none\" stroke=\"{BLACK}\" stroke-width=\"1.5\""),
    );
    time_axis(svg, (left, base), width, duration, false);
    let label = format!(
        "Mo {} N·m · Mw {:.2} · peak {} N·m/s",
        scientific(s.moment as f64),
        s.magnitude,
        scientific(peak * 1e18)
    );
    svg.text(
        (left + width, top - 8.0),
        13.0,
        &label,
        "text-anchor=\"end\"",
    );
}

/// The window's trapezoid with equal sides, `rise` seconds each: a triangle
/// of unit area.
fn triangle(t: f64, rise: f64) -> f64 {
    if t <= 0.0 || t >= 2.0 * rise {
        0.0
    } else {
        (rise - (t - rise).abs()) / (rise * rise)
    }
}

/// The cells seen from the hanging wall, strike to the right and down dip
/// down, coloured by slip with an arrow along the rake, the hypocentre
/// starred. Returns the height used.
fn fault(svg: &mut Svg, s: &Slip, top: f64) -> f64 {
    let p = &s.parameters;
    let (sx, sy) = (p.strike_axis, p.dip_axis);
    let (dx, dy) = (sx.spacing as f64, sy.spacing as f64);
    let (along, down) = (sx.count as f64 * dx, sy.count as f64 * dy);
    let scale = (520.0 / along).min(360.0 / down);
    let left = MARGIN + 60.0;
    let top = top + 10.0;
    // Edges of the first cell, in km from the hypocentre.
    let x0 = -(sx.reference as f64 - 0.5) * dx;
    let y0 = -(sy.reference as f64 - 0.5) * dy;
    let px = |x: f64| left + (x - x0) * scale;
    let py = |y: f64| top + (y - y0) * scale;
    let (right, bottom) = (px(x0 + along), py(y0 + down));
    let peak = s.cells.iter().map(|c| c.slip).fold(0.0, f32::max) as f64;
    let share = |slip: f32| {
        if peak > 0.0 { slip as f64 / peak } else { 0.0 }
    };
    svg.text((MARGIN, top - 18.0), 13.0, "Slip", "font-weight=\"bold\"");
    for c in &s.cells {
        let (x, y) = (c.x as f64, c.y as f64);
        let tip = format!(
            "{x:.0} km along strike, {y:.0} km down dip: {:.2} m at rake {:.0}°",
            c.slip, c.rake
        );
        svg.rect(
            (px(x - dx / 2.0), py(y - dy / 2.0)),
            (dx * scale, dy * scale),
            &format!(
                "fill=\"{}\" stroke=\"white\" stroke-width=\"0.5\"",
                colour(share(c.slip))
            ),
            &tip,
        );
    }
    for c in &s.cells {
        let length = 0.8 * dx.min(dy) * scale * share(c.slip);
        if length >= 4.0 {
            arrow(svg, (px(c.x as f64), py(c.y as f64)), length, c.rake as f64);
        }
    }
    star(svg, (px(0.0), py(0.0)));
    let stroke = format!("stroke=\"{BLACK}\" stroke-width=\"0.8\"");
    svg.polygon(
        [(left, top), (right, top), (right, bottom), (left, bottom)],
        &format!("fill=\"none\" {stroke}"),
    );
    for x in ticks(x0, x0 + along) {
        svg.line((px(x), bottom), (px(x), bottom + 4.0), &stroke);
        let label = format!("{x}");
        svg.text(
            (px(x), bottom + 16.0),
            10.0,
            &label,
            "text-anchor=\"middle\"",
        );
    }
    let middle = (left + right) / 2.0;
    let label = "along strike, km";
    svg.text(
        (middle, bottom + 32.0),
        11.0,
        label,
        "text-anchor=\"middle\"",
    );
    let sin_dip = (p.dip as f64).to_radians().sin();
    for y in ticks(y0, y0 + down) {
        svg.line((left - 4.0, py(y)), (left, py(y)), &stroke);
        svg.line((right, py(y)), (right + 4.0, py(y)), &stroke);
        let label = format!("{y}");
        svg.text(
            (left - 7.0, py(y) + 3.5),
            10.0,
            &label,
            "text-anchor=\"end\"",
        );
        let depth = format!("{:.0}", p.h0 as f64 + y * sin_dip);
        svg.text((right + 7.0, py(y) + 3.5), 10.0, &depth, "");
    }
    let centre = (top + bottom) / 2.0;
    upright(svg, (left - 40.0, centre), "down dip, km");
    upright(svg, (right + 40.0, centre), "depth, km");
    colour_bar(svg, (right + 70.0, top), bottom - top, peak);
    bottom + 50.0
}

/// An axis label centred on `at`, reading bottom to top.
fn upright(svg: &mut Svg, at: (f64, f64), text: &str) {
    let turn = format!(
        "text-anchor=\"middle\" transform=\"rotate(-90 {} {})\"",
        svg::n(at.0),
        svg::n(at.1)
    );
    svg.text(at, 11.0, text, &turn);
}

/// Round values from `from` to `to`, at most six intervals apart.
fn ticks(from: f64, to: f64) -> Vec<f64> {
    let step = tick_step(to - from);
    let first = (from / step).ceil() as i64;
    let last = (to / step).floor() as i64;
    (first..=last).map(|k| k as f64 * step).collect()
}

/// The hanging wall's motion: rake 0 along strike, 90 up dip.
fn arrow(svg: &mut Svg, centre: (f64, f64), length: f64, rake: f64) {
    let (sin, cos) = rake.to_radians().sin_cos();
    let (ux, uy) = (cos, -sin);
    let half = length / 2.0;
    let tail = (centre.0 - ux * half, centre.1 - uy * half);
    let tip = (centre.0 + ux * half, centre.1 + uy * half);
    let head = 5.0_f64.min(length / 2.0);
    let back = (tip.0 - ux * head, tip.1 - uy * head);
    let side = (-uy * head * 0.5, ux * head * 0.5);
    svg.line(
        tail,
        back,
        &format!("stroke=\"{BLACK}\" stroke-width=\"1.2\""),
    );
    svg.polygon(
        [
            tip,
            (back.0 + side.0, back.1 + side.1),
            (back.0 - side.0, back.1 - side.1),
        ],
        &format!("fill=\"{BLACK}\""),
    );
}

fn star(svg: &mut Svg, centre: (f64, f64)) {
    let points = (0..10).map(|k| {
        let r = if k % 2 == 0 { 9.0 } else { 3.8 };
        let a = (k as f64 * 36.0).to_radians();
        (centre.0 + r * a.sin(), centre.1 - r * a.cos())
    });
    svg.polygon(points, "fill=\"white\" stroke=\"#111\" stroke-width=\"1\"");
}

/// A vertical bar from no slip at the bottom to `peak` metres at the top.
fn colour_bar(svg: &mut Svg, origin: (f64, f64), height: f64, peak: f64) {
    const STEPS: usize = 40;
    const WIDTH: f64 = 14.0;
    let (left, top) = origin;
    for k in 0..STEPS {
        let share = (k as f64 + 0.5) / STEPS as f64;
        let y = top + height * (1.0 - (k + 1) as f64 / STEPS as f64);
        svg.rect(
            (left, y),
            (WIDTH, height / STEPS as f64 + 0.5),
            &format!("fill=\"{}\"", colour(share)),
            &format!("{:.2} m", share * peak),
        );
    }
    let stroke = format!("stroke=\"{BLACK}\" stroke-width=\"0.8\"");
    svg.polygon(
        [
            (left, top),
            (left + WIDTH, top),
            (left + WIDTH, top + height),
            (left, top + height),
        ],
        &format!("fill=\"none\" {stroke}"),
    );
    for (share, y) in [(0.0, top + height), (0.5, top + height / 2.0), (1.0, top)] {
        svg.line((left + WIDTH, y), (left + WIDTH + 4.0, y), &stroke);
        let label = format!("{:.2}", share * peak);
        svg.text((left + WIDTH + 7.0, y + 3.5), 10.0, &label, "");
    }
    svg.text((left, top - 8.0), 11.0, "slip, m", "");
}

/// `share` from 0 to 1 along the ramp, as `#rrggbb`.
fn colour(share: f64) -> String {
    let at = share.clamp(0.0, 1.0) * (RAMP.len() - 1) as f64;
    let k = (at.floor() as usize).min(RAMP.len() - 2);
    let f = at - k as f64;
    let (a, b) = (RAMP[k], RAMP[k + 1]);
    let mix = |u: f64, v: f64| (u + (v - u) * f).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        mix(a.0, b.0),
        mix(a.1, b.1),
        mix(a.2, b.2)
    )
}
