//! A bodywave figure drawn with GPUI's paths, quads and shaped text.

use bodywave_core::plot::figure::{Anchor, Colour, Figure, Mark, Point, Stroke, Text};
use gpui::{
    App, BorderStyle, Bounds, ContentMask, FontWeight, Hsla, PathBuilder, Pixels, Rgba,
    SharedString, TextAlign, TextRun, Window, fill, font, point, px, quad, size,
};

pub const FONT: &str = "IBM Plex Sans";

/// Where a figure lands in the window: figure units times `scale`, from
/// `origin`.
#[derive(Clone, Copy)]
struct Page {
    origin: gpui::Point<Pixels>,
    scale: f32,
}

impl Page {
    fn at(self, p: Point) -> gpui::Point<Pixels> {
        point(self.origin.x + self.len(p.0), self.origin.y + self.len(p.1))
    }

    fn len(self, v: f64) -> Pixels {
        px(v as f32 * self.scale)
    }
}

/// The height of `f` below its title band, in figure units: the page names
/// the figure instead.
pub fn height(f: &Figure) -> f64 {
    f.height - f.title
}

/// Paints `f` without its title band, scaled to fill the width of `bounds`.
pub fn figure(f: &Figure, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let scale = f32::from(bounds.size.width) / f.width as f32;
    let page = Page {
        origin: point(
            bounds.origin.x,
            bounds.origin.y - px(f.title as f32 * scale),
        ),
        scale,
    };
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        window.paint_quad(fill(bounds, colour(bodywave_core::plot::figure::WHITE)));
        marks(f, page, window, cx);
    });
}

fn marks(f: &Figure, page: Page, window: &mut Window, cx: &mut App) {
    for mark in &f.marks {
        match mark {
            Mark::Polyline { points, stroke } => outline(points, false, *stroke, page, window),
            Mark::Polygon {
                points,
                fill,
                stroke,
            } => {
                if let Some(c) = fill {
                    let mut path = PathBuilder::fill();
                    path.add_polygon(
                        &points.iter().map(|p| page.at(*p)).collect::<Vec<_>>(),
                        true,
                    );
                    paint(path, *c, window);
                }
                if let Some(s) = stroke {
                    outline(points, true, *s, page, window);
                }
            }
            Mark::Circle {
                centre,
                radius,
                fill,
                stroke,
            } => {
                let (centre, radius) = (page.at(*centre), page.len(*radius));
                if let Some(c) = fill {
                    paint(circle(centre, radius, PathBuilder::fill()), *c, window);
                }
                if let Some(s) = stroke {
                    let path = circle(centre, radius, PathBuilder::stroke(page.len(s.width)));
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
                let bounds = Bounds::new(page.at(*corner), size(page.len(*w), page.len(*h)));
                let (width, border) = match stroke {
                    Some(s) => (page.len(s.width), colour(s.colour)),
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
                        path.add_polygon(&corners.map(|p| page.at(p)), true);
                    }
                }
                paint(path, *fill, window);
            }
            Mark::Text(t) => text(t, page, window, cx),
        }
    }
}

fn outline(points: &[Point], closed: bool, s: Stroke, page: Page, window: &mut Window) {
    if points.len() < 2 {
        return;
    }
    let mut path = PathBuilder::stroke(page.len(s.width));
    path.add_polygon(
        &points.iter().map(|p| page.at(*p)).collect::<Vec<_>>(),
        closed,
    );
    paint(path, s.colour, window);
}

fn circle(centre: gpui::Point<Pixels>, r: Pixels, mut path: PathBuilder) -> PathBuilder {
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

fn text(t: &Text, page: Page, window: &mut Window, cx: &mut App) {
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
        .shape_line(content, page.len(t.size), &[run], None);
    let shift = match t.anchor {
        Anchor::Start => px(0.0),
        Anchor::Middle => line.width / 2.0,
        Anchor::End => line.width,
    };
    let baseline = page.at(t.at);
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
