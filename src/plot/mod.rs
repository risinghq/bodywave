//! The figures `graphics` draws from `fort.4`: the solution (source time
//! function, grid and mechanisms) and the waveform fits.

pub mod figure;
pub mod slip;
pub mod sphere;
mod svg;

use crate::formats::inversion::Shape;
use crate::formats::plot::{Plot, Subevent, Trace};
use crate::formats::solution::Mechanism;
use figure::{BLACK, Colour, Figure, Point, Stroke, WHITE, stroke};

const WIDTH: f64 = 800.0;
const MARGIN: f64 = 30.0;
const SYNTHETIC: Colour = Colour::rgb(0xd62728);
const SHADE: Colour = Colour::rgb(0x999999).alpha(0.45);
const AXIS: Stroke = stroke(BLACK, 0.8);
/// The stations `graphics` puts in one column of the waveform fits.
pub const ROWS: usize = 8;
/// The height of the band that holds a figure's title.
const TITLE: f64 = 50.0;

/// The moment rate, the source grid and one mechanism per subevent.
pub fn solution(p: &Plot) -> Figure {
    let mut f = Figure::new();
    header(&mut f, p);
    moment_rate(&mut f, p, (MARGIN + 30.0, 100.0), (520.0, 110.0));
    if p.points.len() > 1 {
        grid(&mut f, p, (680.0, 160.0), 60.0);
    }
    f.height = mechanisms(&mut f, p, 290.0);
    f.width = WIDTH;
    f
}

/// Observed and synthetic records, `rows` stations to a column, each phase
/// type on a common amplitude scale as `graphics` draws with `norm` 2.
pub fn waveforms(p: &Plot, rows: usize) -> Figure {
    let mut f = Figure::new();
    header(&mut f, p);
    fits(
        &mut f,
        &p.stations,
        rows,
        p.source.len() as f64 * p.dt as f64,
    );
    f
}

/// The waveform page below a two-line header, `rows` stations to a column
/// and `duration` seconds a trace.
fn fits(f: &mut Figure, stations: &[Trace], rows: usize, duration: f64) {
    let rows = rows.max(1);
    const LABEL: f64 = 110.0;
    const TRACE: f64 = 280.0;
    const ROW: f64 = 68.0;
    const TOP: f64 = 140.0;
    legend(f, (MARGIN, 92.0));
    let scales = phase_scales(stations);
    let columns = stations.len().div_ceil(rows).max(1);
    for (c, chunk) in stations.chunks(rows).enumerate() {
        let left = MARGIN + c as f64 * (LABEL + TRACE + 20.0) + LABEL;
        time_axis(f, (left, TOP - 14.0), TRACE, duration, true);
        for (r, st) in chunk.iter().enumerate() {
            let middle = TOP + 20.0 + r as f64 * ROW;
            trace(
                f,
                st,
                (left, middle),
                TRACE,
                scales[(st.phase as usize).min(4)],
            );
        }
    }
    let width = MARGIN * 2.0 + columns as f64 * (LABEL + TRACE + 20.0) - 20.0;
    f.width = width.max(WIDTH);
    f.height = TOP + stations.len().min(rows) as f64 * ROW + 10.0;
}

fn header(f: &mut Figure, p: &Plot) {
    f.title = TITLE;
    f.text((MARGIN, 42.0), 22.0, &p.title).bold();
    let t = p.time_function;
    let line = format!(
        "{} time function, t1 {} s, t2 {} s · {} subevents · residual variance {:.4}",
        shape(t.shape),
        t.t1,
        t.t2,
        p.subevents.len(),
        p.variance
    );
    f.text((MARGIN, 66.0), 13.0, line).muted();
}

fn shape(s: Shape) -> &'static str {
    match s {
        Shape::Impulse => "impulse",
        Shape::Trapezoid => "trapezoid",
        Shape::Cosine => "cosine",
        Shape::Triangle => "triangle",
    }
}

/// Each subevent's time function, scaled by its moment and shifted to its
/// onset, shaded, and their sum outlined.
fn moment_rate(f: &mut Figure, p: &Plot, origin: Point, size: Point) {
    let (left, top) = origin;
    let (width, height) = size;
    let nt = p.source.len();
    let dt = p.dt as f64;
    let rates: Vec<Vec<f64>> = p
        .subevents
        .iter()
        .map(|e| {
            shifted(
                &p.source,
                (e.time as f64 / dt).round() as isize,
                e.mechanism,
            )
        })
        .collect();
    let total: Vec<f64> = (0..nt).map(|i| rates.iter().map(|r| r[i]).sum()).collect();
    let peak = total.iter().cloned().fold(0.0, f64::max);
    let peak = if peak > 0.0 { peak } else { 1.0 };
    let base = top + height;
    let x = |i: usize| left + width * i as f64 / nt as f64;
    let y = |v: f64| base - height * v / peak;
    f.text((left, top - 8.0), 13.0, "Moment rate").bold();
    for rate in &rates {
        let outline = (0..nt).map(|i| (x(i), y(rate[i])));
        let closed = outline.chain([(x(nt - 1), base), (x(0), base)]);
        f.polygon(closed, Some(SHADE), None);
    }
    f.polyline((0..nt).map(|i| (x(i), y(total[i]))), stroke(BLACK, 1.5));
    time_axis(f, (left, base), width, nt as f64 * dt, false);
    let moment = p.total.moment as f64;
    let mw = crate::compare::magnitude(moment * 1e18);
    let label = format!("Mo {} N·m   Mw {mw:.2}", scientific(moment * 1e18));
    f.text((left + width, top - 8.0), 13.0, label).end();
}

fn shifted(source: &[f32], shift: isize, m: Mechanism) -> Vec<f64> {
    (0..source.len() as isize)
        .map(|i| match usize::try_from(i - shift) {
            Ok(k) if k < source.len() => source[k] as f64 * m.moment as f64,
            _ => 0.0,
        })
        .collect()
}

/// A time axis of `duration` seconds, ticks below it, or above when `above`.
fn time_axis(f: &mut Figure, origin: Point, width: f64, duration: f64, above: bool) {
    let (left, y) = origin;
    f.line((left, y), (left + width, y), AXIS);
    let step = tick_step(duration);
    let (tick, text) = if above { (-4.0, -7.0) } else { (4.0, 16.0) };
    let mut t = 0.0;
    while t <= duration + 1e-6 {
        let x = left + width * t / duration;
        f.line((x, y), (x, y + tick), AXIS);
        f.text((x, y + text), 10.0, format!("{t}")).middle();
        t += step;
    }
    f.text((left + width + 6.0, y + text), 10.0, "s");
}

/// The smallest round step that gives at most six intervals.
fn tick_step(duration: f64) -> f64 {
    [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0]
        .into_iter()
        .find(|&s| duration / s <= 6.0)
        .unwrap_or(1000.0)
}

/// The searched points and the subevents in map view, north up, about the
/// hypocentre.
fn grid(f: &mut Figure, p: &Plot, centre: Point, radius: f64) {
    let (cx, cy) = centre;
    let far = p
        .points
        .iter()
        .map(|&(r, _)| r)
        .chain(p.subevents.iter().map(|e| e.distance))
        .fold(0.0, f32::max) as f64;
    let scale = if far > 0.0 { radius / far } else { 1.0 };
    let at = |r: f32, azimuth: f32| {
        let (s, c) = (azimuth as f64).to_radians().sin_cos();
        (cx + r as f64 * scale * s, cy - r as f64 * scale * c)
    };
    f.text((cx - radius, cy - radius - 18.0), 13.0, "Grid")
        .bold();
    f.polyline(
        p.points.iter().map(|&(r, a)| at(r, a)),
        stroke(Colour::rgb(0x999999), 0.8),
    );
    for &(r, a) in &p.points {
        f.circle(
            at(r, a),
            3.0,
            Some(WHITE),
            Some(stroke(Colour::rgb(0x666666), 1.0)),
        );
    }
    let cross = stroke(BLACK, 1.0);
    f.line((cx - 6.0, cy), (cx + 6.0, cy), cross);
    f.line((cx, cy - 6.0), (cx, cy + 6.0), cross);
    for (n, e) in p.subevents.iter().enumerate() {
        let (x, y) = at(e.distance, e.azimuth);
        f.circle((x, y), 3.5, Some(BLACK), None);
        f.text((x + 5.0, y - 5.0), 10.0, (n + 1).to_string());
    }
    let (nx, ny) = (cx + radius + 4.0, cy - radius + 8.0);
    f.polygon(
        [(nx, ny - 12.0), (nx - 4.0, ny), (nx + 4.0, ny)],
        Some(BLACK),
        None,
    );
    f.text((nx, ny + 12.0), 11.0, "N").middle();
    let km = format!("{} km", (far.round()) as i64);
    f.text((cx, cy + radius + 18.0), 10.0, km).middle().muted();
    f.line(
        (cx, cy + radius + 6.0),
        (cx + radius, cy + radius + 6.0),
        cross,
    );
}

/// One focal sphere per subevent in onset order, sized by the square root of
/// its moment, then the total. Returns the height used.
fn mechanisms(f: &mut Figure, p: &Plot, top: f64) -> f64 {
    const PER_ROW: usize = 5;
    const CELL: (f64, f64) = (148.0, 190.0);
    const LARGEST: f64 = 55.0;
    f.text((MARGIN, top - 10.0), 13.0, "Mechanisms").bold();
    let largest = p
        .subevents
        .iter()
        .map(|e| e.mechanism.moment.abs())
        .fold(0.0, f32::max);
    let mut order: Vec<usize> = (0..p.subevents.len()).collect();
    order.sort_by(|&a, &b| p.subevents[a].time.total_cmp(&p.subevents[b].time));
    let mut balls: Vec<Ball> = order
        .iter()
        .map(|&n| {
            let e = &p.subevents[n];
            let share = if largest > 0.0 {
                (e.mechanism.moment.abs() / largest).sqrt() as f64
            } else {
                1.0
            };
            Ball::subevent(n, e, (share * LARGEST).max(6.0))
        })
        .collect();
    if p.subevents.len() > 1 {
        balls.push(Ball {
            label: "Total".into(),
            note: None,
            mechanism: p.total,
            tensor: p.tensor,
            radius: LARGEST,
        });
    }
    for (k, ball) in balls.iter().enumerate() {
        let (row, column) = (k / PER_ROW, k % PER_ROW);
        let centre = (
            MARGIN + CELL.0 * (column as f64 + 0.5),
            top + 25.0 + CELL.1 * row as f64 + LARGEST,
        );
        ball.draw(f, centre, &p.stations);
    }
    top + CELL.1 * balls.len().div_ceil(PER_ROW) as f64 + 10.0
}

struct Ball {
    label: String,
    note: Option<String>,
    mechanism: Mechanism,
    tensor: [f32; 9],
    radius: f64,
}

impl Ball {
    fn subevent(n: usize, e: &Subevent, radius: f64) -> Self {
        Self {
            label: format!("{}  at {:.1} s", n + 1, e.time),
            note: Some(format!("{:.0} km, {:.0}°", e.distance, e.azimuth)),
            mechanism: e.mechanism,
            tensor: e.tensor,
            radius,
        }
    }

    fn draw(&self, f: &mut Figure, centre: Point, stations: &[Trace]) {
        const PLANE_POINTS: usize = 90;
        let r = self.radius;
        let m = self.mechanism;
        let (cx, cy) = centre;
        let at = |x: f64, y: f64| (cx + x * r, cy - y * r);
        // Half-pixel rows keep the stairs of a shallow boundary under the
        // antialiasing.
        let rows = (4.0 * r).ceil() as usize;
        let height = 2.0 * r / rows as f64;
        let bands = sphere::compressions(&sphere::tensor(&self.tensor), rows)
            .into_iter()
            .map(|(up, left, right)| {
                (
                    at(left, up + 1.0 / rows as f64),
                    ((right - left) * r, height),
                )
            })
            .collect();
        f.bands(bands, Colour::rgb(0x555555), (centre, r));
        let (normal, slip) = sphere::normal_and_slip(m);
        for pole in [normal, slip] {
            f.polyline(
                sphere::great_circle(pole, PLANE_POINTS)
                    .into_iter()
                    .map(|(x, y)| at(x, y)),
                stroke(BLACK, 0.9),
            );
        }
        f.circle(centre, r, None, Some(stroke(BLACK, 1.2)));
        for st in stations {
            let ray = sphere::ray(
                (st.azimuth as f64).to_radians(),
                (st.ray as f64).clamp(-1.0, 1.0).asin(),
            );
            let (x, y) = sphere::project(ray);
            f.circle(at(x, y), 2.2, Some(WHITE), Some(stroke(BLACK, 0.7)));
        }
        f.text((cx, cy - r - 8.0), 12.0, &self.label)
            .middle()
            .bold();
        let below = format!("{:.0}/{:.0}/{:.0}", m.strike, m.dip, m.slip);
        f.text((cx, cy + r + 16.0), 11.0, below).middle();
        let moment = format!("Mo {} N·m", scientific(m.moment as f64 * 1e18));
        f.text((cx, cy + r + 30.0), 10.0, moment).middle().muted();
        if let Some(note) = &self.note {
            f.text((cx, cy + r + 43.0), 10.0, note).middle().muted();
        }
    }
}

/// The largest peak-to-peak record of each phase type, by `ib`.
fn phase_scales(stations: &[Trace]) -> [f64; 5] {
    let mut scales = [0.0; 5];
    for st in stations {
        let k = (st.phase as usize).min(4);
        scales[k] = f64::max(scales[k], peak_to_peak(&st.observed));
    }
    scales.map(|s| if s > 0.0 { s } else { 1.0 })
}

fn peak_to_peak(x: &[f32]) -> f64 {
    let max = x.iter().cloned().fold(f32::MIN, f32::max);
    let min = x.iter().cloned().fold(f32::MAX, f32::min);
    if x.is_empty() {
        0.0
    } else {
        (max - min) as f64
    }
}

fn trace(f: &mut Figure, st: &Trace, origin: Point, width: f64, scale: f64) {
    const HEIGHT: f64 = 50.0;
    let (left, middle) = origin;
    let nt = st.observed.len().max(1);
    let x = |i: usize| left + width * i as f64 / nt as f64;
    let y = |v: f32| middle - HEIGHT * v as f64 / scale;
    let phase = ["?", "P", "SV", "SH", "PP"][(st.phase as usize).min(4)];
    let azimuth = if st.azimuth < 0.0 {
        st.azimuth + 360.0
    } else {
        st.azimuth
    };
    let label = left - 104.0;
    f.text((label, middle - 4.0), 13.0, st.name.trim()).bold();
    let line = format!("{phase}  {azimuth:.1}°");
    f.text((label, middle + 10.0), 10.0, line).muted();
    let amplitude = scientific(peak_to_peak(&st.observed));
    f.text((label, middle + 22.0), 10.0, amplitude).muted();
    f.polyline(
        st.observed.iter().enumerate().map(|(i, &v)| (x(i), y(v))),
        stroke(BLACK, 1.3),
    );
    f.polyline(
        st.observed
            .iter()
            .zip(&st.residual)
            .enumerate()
            .map(|(i, (&o, &r))| (x(i), y(o - r))),
        stroke(SYNTHETIC, 1.0),
    );
}

fn legend(f: &mut Figure, origin: Point) {
    let (x, y) = origin;
    f.line((x, y - 4.0), (x + 24.0, y - 4.0), stroke(BLACK, 1.3));
    f.text((x + 30.0, y), 11.0, "observed");
    f.line(
        (x + 100.0, y - 4.0),
        (x + 124.0, y - 4.0),
        stroke(SYNTHETIC, 1.0),
    );
    f.text((x + 130.0, y), 11.0, "synthetic");
    let note = "peak-to-peak amplitude under each name; one scale per phase type";
    f.text((x + 210.0, y), 11.0, note).muted();
}

/// Three significant figures, as `1.23e20`.
fn scientific(value: f64) -> String {
    format!("{value:.2e}")
}
