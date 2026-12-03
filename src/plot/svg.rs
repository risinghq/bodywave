//! A figure as an SVG document.

use std::fmt::Write as _;

use super::figure::{Anchor, Colour, Figure, Mark, Point, Stroke};

pub fn write(f: &Figure) -> String {
    let mut body = String::new();
    for (k, mark) in f.marks.iter().enumerate() {
        mark_svg(&mut body, k, mark);
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" \
         viewBox=\"0 0 {w} {h}\" font-family=\"Helvetica, Arial, sans-serif\">\n\
         <rect width=\"{w}\" height=\"{h}\" fill=\"white\"/>\n{body}</svg>\n",
        w = n(f.width),
        h = n(f.height),
    )
}

/// `k` names the clip path a mark needs.
fn mark_svg(out: &mut String, k: usize, mark: &Mark) {
    let _ = match mark {
        Mark::Polyline { points, stroke } => writeln!(
            out,
            "<polyline points=\"{}\" fill=\"none\"{}/>",
            points_svg(points),
            stroke_svg(Some(*stroke))
        ),
        Mark::Polygon {
            points,
            fill,
            stroke,
        } => writeln!(
            out,
            "<polygon points=\"{}\"{}{}/>",
            points_svg(points),
            fill_svg(*fill),
            stroke_svg(*stroke)
        ),
        Mark::Circle {
            centre,
            radius,
            fill,
            stroke,
        } => writeln!(
            out,
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\"{}{}/>",
            n(centre.0),
            n(centre.1),
            n(*radius),
            fill_svg(*fill),
            stroke_svg(*stroke)
        ),
        Mark::Rect {
            corner,
            size,
            fill,
            stroke,
            tip,
        } => {
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{}{}",
                n(corner.0),
                n(corner.1),
                n(size.0),
                n(size.1),
                fill_svg(Some(*fill)),
                stroke_svg(*stroke)
            );
            match tip {
                Some(tip) => writeln!(out, "><title>{}</title></rect>", escape(tip)),
                None => writeln!(out, "/>"),
            }
        }
        Mark::Bands { bands, fill, clip } => {
            let ((cx, cy), r) = *clip;
            let _ = writeln!(
                out,
                "<clipPath id=\"clip{k}\"><circle cx=\"{}\" cy=\"{}\" r=\"{}\"/></clipPath>",
                n(cx),
                n(cy),
                n(r)
            );
            let mut data = String::new();
            for ((x, y), (w, h)) in bands {
                let _ = write!(data, "M{},{}h{}v{}h{}Z", n(*x), n(*y), n(*w), n(*h), n(-w));
            }
            writeln!(
                out,
                "<path d=\"{data}\"{} clip-path=\"url(#clip{k})\"/>",
                fill_svg(Some(*fill))
            )
        }
        Mark::Text(t) => {
            let anchor = match t.anchor {
                Anchor::Start => "",
                Anchor::Middle => " text-anchor=\"middle\"",
                Anchor::End => " text-anchor=\"end\"",
            };
            let bold = if t.bold { " font-weight=\"bold\"" } else { "" };
            writeln!(
                out,
                "<text x=\"{}\" y=\"{}\" font-size=\"{}\"{anchor}{bold}{}>{}</text>",
                n(t.at.0),
                n(t.at.1),
                n(t.size),
                fill_svg(Some(t.colour)),
                escape(&t.text)
            )
        }
    };
}

fn points_svg(points: &[Point]) -> String {
    let points: Vec<String> = points
        .iter()
        .map(|(x, y)| format!("{},{}", n(*x), n(*y)))
        .collect();
    points.join(" ")
}

fn fill_svg(fill: Option<Colour>) -> String {
    match fill {
        None => " fill=\"none\"".into(),
        Some(c) if c.alpha < 1.0 => {
            format!(" fill=\"{}\" fill-opacity=\"{}\"", hex(c), c.alpha)
        }
        Some(c) => format!(" fill=\"{}\"", hex(c)),
    }
}

fn stroke_svg(stroke: Option<Stroke>) -> String {
    match stroke {
        None => " stroke=\"none\"".into(),
        Some(s) => format!(
            " stroke=\"{}\" stroke-width=\"{}\"",
            hex(s.colour),
            n(s.width)
        ),
    }
}

fn hex(c: Colour) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// A coordinate to two decimals, without trailing zeros.
fn n(value: f64) -> String {
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".into()
    } else {
        text.into()
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
