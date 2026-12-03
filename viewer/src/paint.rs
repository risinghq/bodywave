//! A bodywave figure drawn with GPUI's paths, quads and shaped text.

use bodywave::plot::figure::{Anchor, Colour, Figure, Mark, Point, Stroke, Text};
use gpui::{
    App, BorderStyle, Bounds, FontWeight, Hsla, PathBuilder, Pixels, Rgba, SharedString,
    TextAlign, TextRun, Window, fill, font, point, px, quad, size,
};

pub const FONT: &str = "IBM Plex Sans";

/// Paints `f` with its top left corner at `origin`.
pub fn figure(f: &Figure, origin: gpui::Point<Pixels>, window: &mut Window, cx: &mut App) {
    let page = Bounds::new(origin, size(px(f.width as f32), px(f.height as f32)));
    window.paint_quad(fill(page, colour(bodywave::plot::figure::WHITE)));
    let at = |p: Point| point(origin.x + px(p.0 as f32), origin.y + px(p.1 as f32));
    for mark in &f.marks {
        match mark {
            Mark::Polyline { points, stroke } => {
                outline(points, false, *stroke, &at, window);
            }
            Mark::Polygon {
                points,
                fill,
                stroke,
            } => {
                if let Some(c) = fill {
                    let mut path = PathBuilder::fill();
                    path.add_polygon(&points.iter().map(|p| at(*p)).collect::<Vec<_>>(), true);
                    paint(path, *c, window);
                }
                if let Some(s) = stroke {
                    outline(points, true, *s, &at, window);
                }
            }
            Mark::Circle {
                centre,
                radius,
                fill,
                stroke,
            } => {
                if let Some(c) = fill {
                    paint(circle(at(*centre), *radius, PathBuilder::fill()), *c, window);
                }
                if let Some(s) = stroke {
                    let path = circle(at(*centre), *radius, PathBuilder::stroke(px(s.width as f32)));
                    paint(path, s.colour, window);
                }
            }
            Mark::Rect {
                corner,
                size: (w, h),
                fill,
                stroke,
                ..
            } => {
                let bounds = Bounds::new(at(*corner), size(px(*w as f32), px(*h as f32)));
                let (width, border) = match stroke {
                    Some(s) => (px(s.width as f32), colour(s.colour)),
                    None => (px(0.0), colour(*fill)),
                };
                window.paint_quad(quad(
                    bounds,
                    px(0.0),
                    colour(*fill),
                    width,
                    border,
                    BorderStyle::Solid,
                ));
            }
            Mark::Bands { bands, fill, clip } => {
                let mut path = PathBuilder::fill();
                for band in bands {
                    if let Some(corners) = clipped(*band, *clip) {
                        path.add_polygon(&corners.map(&at), true);
                    }
                }
                paint(path, *fill, window);
            }
            Mark::Text(t) => text(t, &at, window, cx),
        }
    }
}

fn outline(
    points: &[Point],
    closed: bool,
    s: Stroke,
    at: &impl Fn(Point) -> gpui::Point<Pixels>,
    window: &mut Window,
) {
    if points.len() < 2 {
        return;
    }
    let mut path = PathBuilder::stroke(px(s.width as f32));
    path.add_polygon(&points.iter().map(|p| at(*p)).collect::<Vec<_>>(), closed);
    paint(path, s.colour, window);
}

fn circle(centre: gpui::Point<Pixels>, radius: f64, mut path: PathBuilder) -> PathBuilder {
    let r = px(radius as f32);
    let radii = point(r, r);
    path.move_to(point(centre.x - r, centre.y));
    path.arc_to(radii, px(0.0), false, true, point(centre.x + r, centre.y));
    path.arc_to(radii, px(0.0), false, true, point(centre.x - r, centre.y));
    path.close();
    path
}

/// A band cut to the circle, as a trapezoid from the chords at its top and
/// bottom edges. Bands are half a pixel high, so the straight sides stay
/// under the antialiasing.
fn clipped(band: (Point, Point), clip: (Point, f64)) -> Option<[Point; 4]> {
    let ((x, y), (w, h)) = band;
    let ((cx, cy), r) = clip;
    let chord = |y: f64| {
        let half = (r * r - (y - cy) * (y - cy)).max(0.0).sqrt();
        (x.max(cx - half), (x + w).min(cx + half))
    };
    let (top, bottom) = (chord(y), chord(y + h));
    if top.0 >= top.1 && bottom.0 >= bottom.1 {
        return None;
    }
    Some([
        (top.0, y),
        (top.1.max(top.0), y),
        (bottom.1.max(bottom.0), y + h),
        (bottom.0, y + h),
    ])
}

fn text(
    t: &Text,
    at: &impl Fn(Point) -> gpui::Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let mut style = font(FONT);
    if t.bold {
        style.weight = FontWeight::SEMIBOLD;
    }
    let run = TextRun {
        len: t.text.len(),
        font: style,
        color: colour(t.colour),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let content = SharedString::from(t.text.clone());
    let line = window
        .text_system()
        .shape_line(content, px(t.size as f32), &[run], None);
    let shift = match t.anchor {
        Anchor::Start => px(0.0),
        Anchor::Middle => line.width / 2.0,
        Anchor::End => line.width,
    };
    let baseline = at(t.at);
    // A line height of ascent plus descent puts the baseline at the top
    // plus the ascent.
    let origin = point(baseline.x - shift, baseline.y - line.ascent);
    let height = line.ascent + line.descent;
    let _ = line.paint(origin, height, TextAlign::Left, None, window, cx);
}

fn paint(path: PathBuilder, c: Colour, window: &mut Window) {
    if let Ok(path) = path.build() {
        window.paint_path(path, colour(c));
    }
}

fn colour(c: Colour) -> Hsla {
    Rgba {
        r: c.r as f32 / 255.0,
        g: c.g as f32 / 255.0,
        b: c.b as f32 / 255.0,
        a: c.alpha,
    }
    .into()
}
