//! A figure as a list of marks in pixels, y down, on a white page. The SVG
//! writer and the viewer draw the same list.

pub type Point = (f64, f64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colour {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    /// Opacity from 0 to 1.
    pub alpha: f32,
}

impl Colour {
    pub const fn rgb(hex: u32) -> Self {
        Self {
            r: (hex >> 16) as u8,
            g: (hex >> 8) as u8,
            b: hex as u8,
            alpha: 1.0,
        }
    }

    pub const fn alpha(self, alpha: f32) -> Self {
        Self { alpha, ..self }
    }
}

pub const BLACK: Colour = Colour::rgb(0x111111);
pub const WHITE: Colour = Colour::rgb(0xffffff);
/// Secondary text.
pub const MUTED: Colour = Colour::rgb(0x444444);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub colour: Colour,
    pub width: f64,
}

pub const fn stroke(colour: Colour, width: f64) -> Stroke {
    Stroke { colour, width }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    /// The baseline point that `anchor` names.
    pub at: Point,
    pub size: f64,
    pub text: String,
    pub anchor: Anchor,
    pub bold: bool,
    pub colour: Colour,
}

impl Text {
    pub fn bold(&mut self) -> &mut Self {
        self.bold = true;
        self
    }

    pub fn middle(&mut self) -> &mut Self {
        self.anchor = Anchor::Middle;
        self
    }

    pub fn end(&mut self) -> &mut Self {
        self.anchor = Anchor::End;
        self
    }

    pub fn muted(&mut self) -> &mut Self {
        self.colour = MUTED;
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    Polyline {
        points: Vec<Point>,
        stroke: Stroke,
    },
    Polygon {
        points: Vec<Point>,
        fill: Option<Colour>,
        stroke: Option<Stroke>,
    },
    Circle {
        centre: Point,
        radius: f64,
        fill: Option<Colour>,
        stroke: Option<Stroke>,
    },
    /// A rectangle that names `tip` under the pointer.
    Rect {
        corner: Point,
        size: Point,
        fill: Colour,
        stroke: Option<Stroke>,
        tip: Option<String>,
    },
    /// Rectangles of one colour, as `(corner, size)`, cut to a circle.
    Bands {
        bands: Vec<(Point, Point)>,
        fill: Colour,
        clip: (Point, f64),
    },
    Text(Text),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Figure {
    pub width: f64,
    pub height: f64,
    /// The height of the band at the top that holds the title. A page that
    /// names the figure itself leaves the band out.
    pub title: f64,
    pub marks: Vec<Mark>,
}

impl Figure {
    pub fn new() -> Self {
        Self::default()
    }

    /// The figure as an SVG document.
    pub fn svg(&self) -> String {
        super::svg::write(self)
    }

    pub fn polyline(&mut self, points: impl IntoIterator<Item = Point>, stroke: Stroke) {
        self.marks.push(Mark::Polyline {
            points: points.into_iter().collect(),
            stroke,
        });
    }

    pub fn line(&mut self, from: Point, to: Point, stroke: Stroke) {
        self.polyline([from, to], stroke);
    }

    pub fn polygon(
        &mut self,
        points: impl IntoIterator<Item = Point>,
        fill: Option<Colour>,
        stroke: Option<Stroke>,
    ) {
        self.marks.push(Mark::Polygon {
            points: points.into_iter().collect(),
            fill,
            stroke,
        });
    }

    pub fn circle(
        &mut self,
        centre: Point,
        radius: f64,
        fill: Option<Colour>,
        stroke: Option<Stroke>,
    ) {
        self.marks.push(Mark::Circle {
            centre,
            radius,
            fill,
            stroke,
        });
    }

    pub fn rect(
        &mut self,
        corner: Point,
        size: Point,
        fill: Colour,
        stroke: Option<Stroke>,
        tip: impl Into<String>,
    ) {
        self.marks.push(Mark::Rect {
            corner,
            size,
            fill,
            stroke,
            tip: Some(tip.into()),
        });
    }

    pub fn bands(&mut self, bands: Vec<(Point, Point)>, fill: Colour, clip: (Point, f64)) {
        if !bands.is_empty() {
            self.marks.push(Mark::Bands { bands, fill, clip });
        }
    }

    /// Black text starting at `at`; the returned text takes the rest of its
    /// style.
    pub fn text(&mut self, at: Point, size: f64, text: impl Into<String>) -> &mut Text {
        self.marks.push(Mark::Text(Text {
            at,
            size,
            text: text.into(),
            anchor: Anchor::Start,
            bold: false,
            colour: BLACK,
        }));
        match self.marks.last_mut() {
            Some(Mark::Text(t)) => t,
            _ => unreachable!(),
        }
    }
}
