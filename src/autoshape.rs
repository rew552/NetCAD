//! Office preset identifiers on disk and in XLSX. NetCAD draws its own
//! responsive silhouettes on a 100 × 100 design grid. No user-supplied path
//! or markup is evaluated, only the built-in gallery below.
use crate::render::Frame;
use kurbo::{Affine, BezPath, PathEl, Point, Shape};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

mod catalog;
pub use catalog::AutoShape;
pub type Vertex = (f32, f32);

#[derive(Debug)]
pub struct Contour {
    pub points: Vec<Vertex>,
    pub closed: bool,
}

#[derive(Debug)]
pub struct Outline {
    /// Unit coordinates. The same normalized outline is used for swatches
    /// and canvas objects, including cutouts and independent line details.
    pub contours: Vec<Contour>,
    pub triangles: Vec<[Vertex; 3]>,
    pub(crate) filled: BezPath,
    lines: BezPath,
}

impl AutoShape {
    pub fn text_box(self, r: Frame) -> Frame {
        use AutoShape::*;
        let (x, y, w, h) = match self {
            WedgeRectCallout | WedgeRoundRectCallout | WedgeEllipseCallout | CloudCallout => {
                (0.08, 0.04, 0.84, 0.68)
            }
            RightArrowCallout => (0., 0., 0.55, 1.),
            LeftArrowCallout => (0.45, 0., 0.55, 1.),
            UpArrowCallout => (0., 0.45, 1., 0.55),
            DownArrowCallout => (0., 0., 1., 0.55),
            LeftRightArrowCallout => (0.25, 0., 0.5, 1.),
            UpDownArrowCallout => (0., 0.25, 1., 0.5),
            QuadArrowCallout => (0.22, 0.22, 0.56, 0.56),
            Triangle | FlowChartExtract => (0.2, 0.45, 0.6, 0.48),
            RtTriangle => (0., 0.48, 0.58, 0.52),
            FlowChartDocument | FlowChartMultidocument => (0.06, 0.10, 0.78, 0.62),
            FlowChartPredefinedProcess => (0.12, 0., 0.76, 1.),
            FlowChartInternalStorage => (0.15, 0.18, 0.85, 0.82),
            Cube => (0., 0.2, 0.77, 0.8),
            _ if self.group() == "吹き出し" => (0.34, 0., 0.66, 0.76),
            _ => return r,
        };
        crate::render::frame(r.x + x * r.w, r.y + y * r.h, r.w * w, r.h * h)
    }

    pub fn outline(self) -> &'static Outline {
        static SHAPES: LazyLock<Vec<Outline>> =
            LazyLock::new(|| AutoShape::ALL.iter().map(|s| Outline::new(*s)).collect());
        &SHAPES[self as usize]
    }
}

impl Outline {
    pub(crate) fn svg_paths(&self, r: Frame) -> [(bool, String); 2] {
        let scale = Affine::translate((r.x as f64, r.y as f64))
            * Affine::scale_non_uniform(r.w as f64, r.h as f64);
        [
            (true, (scale * &self.filled).to_svg()),
            (false, (scale * &self.lines).to_svg()),
        ]
    }
    /// First point on the silhouette looking inward from a side. If a
    /// compound symbol has a gap, use its closest visible edge.
    pub(crate) fn contact(&self, side: crate::Side, offset: f32) -> Vertex {
        use crate::Side;
        let local = |(x, y): Vertex| match side {
            Side::Top => (x, y),
            Side::Right => (y, 1. - x),
            Side::Bottom => (x, 1. - y),
            Side::Left => (y, x),
        };
        let mut best = (f32::INFINITY, f32::INFINITY, offset);
        for contour in &self.contours {
            let pts = &contour.points;
            let edges = if contour.closed {
                pts.len()
            } else {
                pts.len().saturating_sub(1)
            };
            for (&a, &b) in pts.iter().zip(pts.iter().cycle().skip(1)).take(edges) {
                let ((x, y), (u, v)) = (local(a), local(b));
                let along = offset.clamp(x.min(u), x.max(u));
                let depth = if x == u {
                    y.min(v)
                } else {
                    y + (v - y) * ((along - x) / (u - x))
                };
                let candidate = ((along - offset).abs(), depth, along);
                if candidate < best {
                    best = candidate;
                }
            }
        }
        (best.2.clamp(0., 1.), best.1.clamp(0., 1.))
    }

    fn new(shape: AutoShape) -> Self {
        let path = shape.path();
        let b = if shape.group() == "数式記号" || shape.group() == "吹き出し" {
            kurbo::Rect::new(0., 0., 100., 100.)
        } else {
            path.bounding_box()
        };
        Self::from_path(path, b)
    }

    pub(crate) fn from_path(mut path: BezPath, b: kurbo::Rect) -> Self {
        let sx = 1. / b.width().max(0.01);
        let sy = 1. / b.height().max(0.01);
        path.apply_affine(Affine::scale_non_uniform(sx, sy) * Affine::translate((-b.x0, -b.y0)));
        let mut filled = BezPath::new();
        let mut lines = BezPath::new();
        let mut contours = vec![];
        let mut rest = path.elements();
        while !rest.is_empty() {
            let n = rest
                .iter()
                .skip(1)
                .position(|e| matches!(e, PathEl::MoveTo(_)))
                .map_or(rest.len(), |i| i + 1);
            let (piece, tail) = rest.split_at(n);
            rest = tail;
            let closed = matches!(piece.last(), Some(PathEl::ClosePath));
            let target = if closed { &mut filled } else { &mut lines };
            target.extend(piece.iter().copied());
            let mut points = vec![];
            kurbo::flatten(piece.iter().copied(), 0.00075, |el| {
                if let PathEl::MoveTo(p) | PathEl::LineTo(p) = el {
                    points.push((p.x as f32, p.y as f32));
                }
            });
            if closed && points.first() == points.last() {
                points.pop();
            }
            contours.push(Contour { points, closed });
        }
        let triangles = triangulate(&contours);
        Self {
            filled,
            lines,
            contours,
            triangles,
        }
    }
}

/// Sweep between successive vertex rows. Pairing intersections by even/odd
/// parity gives the same holes in a frame or ring as SVG's evenodd fill.
fn triangulate(contours: &[Contour]) -> Vec<[Vertex; 3]> {
    let mut edges = vec![];
    let mut rows = vec![];
    for path in contours.iter().filter(|c| c.closed) {
        for (&a, &b) in path.points.iter().zip(path.points.iter().cycle().skip(1)) {
            rows.push(a.1);
            if a.1 != b.1 {
                edges.push(if a.1 < b.1 { (a, b) } else { (b, a) });
            }
        }
    }
    rows.sort_by(f32::total_cmp);
    rows.dedup();
    let mut faces = vec![];
    let mut pairs = vec![];
    for levels in rows.windows(2) {
        let (y, z) = (levels[0], levels[1]);
        pairs.clear();
        for &(a, b) in &edges {
            if a.1 <= y && b.1 >= z {
                let x = |t: f32| a.0 + (b.0 - a.0) * ((t - a.1) / (b.1 - a.1));
                pairs.push((x(y), x(z)));
            }
        }
        pairs.sort_by(|a, b| (a.0 + a.1).total_cmp(&(b.0 + b.1)));
        for pair in pairs.as_chunks::<2>().0 {
            let (l, r) = (pair[0], pair[1]);
            if r.0 > l.0 {
                faces.push([(l.0, y), (r.0, y), (l.1, z)]);
            }
            if r.1 > l.1 {
                faces.push([(r.0, y), (r.1, z), (l.1, z)]);
            }
        }
    }
    faces
}

fn path(data: &str) -> BezPath {
    BezPath::from_svg(data).expect("static shape outline")
}
fn rotate(p: BezPath, quarters: i32) -> BezPath {
    Affine::rotate_about(
        f64::from(quarters) * std::f64::consts::FRAC_PI_2,
        (50., 50.),
    ) * p
}
fn flip(p: BezPath) -> BezPath {
    Affine::FLIP_X * p
}
fn polygon(n: usize, inner: f64, offset: f64) -> BezPath {
    let mut p = BezPath::new();
    for i in 0..n * 2 {
        if i % 2 == 1 && inner == 1. {
            continue;
        }
        let a = (i as f64 + offset) * std::f64::consts::PI / n as f64;
        let r = if i % 2 == 0 { 50. } else { 50. * inner };
        let pt = Point::new(50. + r * a.sin(), 50. - r * a.cos());
        if i == 0 {
            p.move_to(pt);
        } else {
            p.line_to(pt);
        }
    }
    p.close_path();
    p
}
fn gear(n: usize) -> BezPath {
    let mut p = BezPath::new();
    for i in 0..n {
        for (delta, r) in [
            (-0.34, 36.),
            (-0.20, 37.),
            (-0.13, 50.),
            (0.13, 50.),
            (0.20, 37.),
            (0.34, 36.),
        ] {
            let a = (i as f64 + delta) * std::f64::consts::TAU / n as f64;
            let xy = (50. + r * a.sin(), 50. - r * a.cos());
            if p.elements().is_empty() {
                p.move_to(xy);
            } else {
                p.line_to(xy);
            }
        }
    }
    p.close_path();
    p.extend(path("M34 50 A16 16 0 1 0 66 50 A16 16 0 1 0 34 50 Z"));
    p
}
