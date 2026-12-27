//! GUI-neutral, ordered drawing instructions in 96 dpi logical pixels.
use std::collections::{HashMap, HashSet};
mod icons;
mod labels;
use crate::palette::NetworkLabels;
pub use labels::{link_description, link_label, trunk_members};
mod shapes;
use crate::{
    geometry::{PITCH as U, text_width},
    *,
};
pub use icons::symbol;
pub use shapes::legend_sample;

pub const INK: &str = "#162D47";
pub const EDGE: &str = "#345A7B";
pub const BORDER: &str = "#93A5B7";
pub const FONT: &str = "Yu Gothic";
#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub const fn frame(x: f32, y: f32, w: f32, h: f32) -> Frame {
    Frame { x, y, w, h }
}
impl From<Rect> for Frame {
    fn from(r: Rect) -> Self {
        frame(
            r.x as f32 * U,
            r.y as f32 * U,
            r.w as f32 * U,
            r.h as f32 * U,
        )
    }
}
impl Frame {
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn mid(self) -> (f32, f32) {
        (self.x + self.w * 0.5, self.y + self.h * 0.5)
    }
    /// Lay out a vertical label as a horizontal block before rotating it.
    pub fn text_area(self, angle: i16) -> Self {
        if angle.rem_euclid(180) == 90 {
            let (cx, cy) = self.mid();
            frame(cx - self.h / 2., cy - self.w / 2., self.h, self.w)
        } else {
            self
        }
    }
    pub fn union(self, other: Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        frame(
            x,
            y,
            self.right().max(other.right()) - x,
            self.bottom().max(other.bottom()) - y,
        )
    }
    pub fn grow(self, p: f32) -> Self {
        frame(self.x - p, self.y - p, self.w + 2. * p, self.h + 2. * p)
    }
    pub fn inset(self, p: f32) -> Self {
        self.grow(-p.min(self.w * 0.5).min(self.h * 0.5))
    }
}

/// Grid routing ends at the bounding box. The renderer and the canvas
/// handles share the exact meeting point inside non-rectangular shapes.
pub fn anchor_xy(shape: &Shape, side: Side, offset: i32) -> Result<(f32, f32)> {
    let grid = xy(shape.anchor(side, offset)?);
    let r = shape.bounds;
    let t = offset as f32 / side.length(r).max(1) as f32;
    let (along, depth) = match shape.kind {
        Kind::AutoShape => shape
            .auto_shape
            .ok_or_else(|| Error::invalid("図形の種類がありません"))?
            .outline()
            .contact(side, t),
        Kind::Ellipse => (t, 0.5 - (t * (1. - t)).sqrt()),
        Kind::RoundRect if offset == 0 || offset == side.length(r) => {
            let n = side.normal();
            return Ok((grid.0 - n.x as f32 * 7., grid.1 - n.y as f32 * 7.));
        }
        _ => return Ok(grid),
    };
    let (x, y) = match side {
        Side::Top => (along, depth),
        Side::Bottom => (along, 1. - depth),
        Side::Left => (depth, along),
        Side::Right => (1. - depth, along),
    };
    let area = Frame::from(r);
    Ok((area.x + x * area.w, area.y + y * area.h))
}

#[derive(Debug, Clone)]
pub enum Geometry {
    AutoShape(AutoShape),
    /// A filled, built-in pictogram layer. Never parsed from document data.
    Symbol(&'static autoshape::Outline),
    Box,
    Round,
    Oval,
    Line {
        a: (f32, f32),
        b: (f32, f32),
    },
    Text {
        text: String,
        angle: i16,
    },
    Asset(Id),
}
#[derive(Debug, Clone)]
pub struct Primitive {
    pub frame: Frame,
    pub geom: Geometry,
    pub style: Style,
    pub name: String,
    pub port: Option<Id>,
    /// Only segments belonging to the affected route carry its ID.
    pub unresolved_route: Option<Id>,
    /// Device or port touched by each visible end of this segment.
    pub(crate) attachments: [Option<Box<Endpoint>>; 2],
}
impl Primitive {
    pub fn new(name: &str, geom: Geometry, frame: Frame, style: Style) -> Self {
        Self {
            name: name.into(),
            geom,
            frame,
            style,
            port: None,
            unresolved_route: None,
            attachments: [None, None],
        }
    }
    /// A round end at a device should touch its face, without losing
    /// half of the circle behind the device. Routing, snaps and native
    /// Excel connectors still use the original connection coordinates.
    pub fn circle_center(&self, start: bool) -> Option<(f32, f32)> {
        let Geometry::Line { a, b } = self.geom else {
            return None;
        };
        let index = usize::from(!start);
        let marker = self.style.markers(false)[index];
        if marker.kind != MarkerKind::Circle {
            return None;
        }
        let (at, from) = if start { (a, b) } else { (b, a) };
        if self.attachments[index].is_none() || at == from {
            return Some(at);
        }
        let (dx, dy) = (from.0 - at.0, from.1 - at.1);
        let radius = marker.extent(self.style.width.unwrap_or(1)) * 0.5;
        let ratio = (radius / dx.hypot(dy)).min(0.5);
        Some((at.0 + dx * ratio, at.1 + dy * ratio))
    }

    pub fn line(name: &str, a: (f32, f32), b: (f32, f32), style: &Style) -> Self {
        Self::new(
            name,
            Geometry::Line { a, b },
            frame(
                a.0.min(b.0),
                a.1.min(b.1),
                (a.0 - b.0).abs(),
                (a.1 - b.1).abs(),
            ),
            // Only the outside ends of a path get markers. Other lines can
            // share its stroke (edges, guides, legends) but not its direction.
            style.clone().without_markers(),
        )
    }
    pub fn text(name: &str, r: Frame, text: impl Into<String>, style: &Style, angle: i16) -> Self {
        Self::new(
            name,
            Geometry::Text {
                text: text.into(),
                angle,
            },
            r,
            style.clone(),
        )
    }
}
#[derive(Debug, Clone)]
pub struct Item {
    pub id: Id,
    pub name: String,
    /// Extra connection details used for hover and exported alternate text.
    pub description: Option<String>,
    pub bounds: Frame,
    pub parts: Vec<Primitive>,
    pub group: bool,
    /// Enclosing groups in the depth-first paint order, also used by Excel.
    pub(crate) depth: usize,
    pub unresolved: bool,
}
impl Item {
    /// Individual group marks. The bounding box may contain unrelated equipment.
    pub fn bundle_frames(&self) -> impl Iterator<Item = Frame> + '_ {
        self.parts
            .iter()
            .filter(|p| p.name == "リンクグループ")
            .map(|p| p.frame)
    }

    fn new(id: Id, name: impl Into<String>, bounds: Frame) -> Self {
        Self {
            id,
            name: name.into(),
            description: None,
            bounds,
            parts: vec![],
            group: true,
            depth: 0,
            unresolved: false,
        }
    }
    fn add(&mut self, p: Primitive) {
        self.bounds = self.bounds.union(p.frame);
        self.parts.push(p);
    }
    fn finish_endpoint(&mut self, sheet: &Sheet, e: &Endpoint, index: usize, start: bool) {
        let tip = usize::from(!start);
        if e.owner().is_some()
            && let Some(part) = self.parts.get_mut(index)
        {
            part.attachments[tip] = Some(Box::new(e.clone()));
        }
        if let Endpoint::Anchor {
            shape,
            side,
            offset,
        } = e
            && let Ok(s) = sheet.shape(*shape)
            && let Ok(point) = anchor_xy(s, *side, *offset)
            && let Some(part) = self.parts.get_mut(index)
            && let Geometry::Line { a, b } = part.geom
        {
            let (at, other) = if start { (a, b) } else { (b, a) };
            if point == at {
                return;
            }
            // Continue the segment without restarting a dash pattern.
            if at.0 == other.0 && at.0 == point.0 || at.1 == other.1 && at.1 == point.1 {
                let (a, b) = if start { (point, b) } else { (a, point) };
                part.frame = frame(
                    a.0.min(b.0),
                    a.1.min(b.1),
                    (a.0 - b.0).abs(),
                    (a.1 - b.1).abs(),
                );
                part.geom = Geometry::Line { a, b };
                self.bounds = self.bounds.union(part.frame);
            } else {
                let (from, to) = if start { (point, at) } else { (at, point) };
                let mut stem = Primitive::line("接続部", from, to, &part.style);
                stem.attachments[tip] = part.attachments[tip].take();
                if start {
                    stem.style.start_marker = part.style.start_marker.take();
                } else {
                    stem.style.end_marker = part.style.end_marker.take();
                }
                self.add(stem);
            }
            return;
        }
        let Endpoint::Tap { link, position } = e else {
            return;
        };
        let Ok((x, y)) = sheet.link(*link).and_then(|l| l.tap_xy(*position)) else {
            return;
        };
        let actual = (x as f32 * U, y as f32 * U);
        let snapped = (x.round() as f32 * U, y.round() as f32 * U);
        let custom = self
            .parts
            .get(index)
            .is_some_and(|p| p.style.markers(false)[usize::from(!start)].kind != MarkerKind::None);
        if actual != snapped {
            let (a, b) = if start {
                (actual, snapped)
            } else {
                (snapped, actual)
            };
            let mut stem = Primitive::line("接続部", a, b, &stroke("#202D40", 2));
            if let Some(part) = self.parts.get_mut(index) {
                if start {
                    stem.style.start_marker = part.style.start_marker.take();
                } else {
                    stem.style.end_marker = part.style.end_marker.take();
                }
                if custom {
                    stem.style.stroke.clone_from(&part.style.stroke);
                    stem.style.width = part.style.width;
                }
            }
            self.add(stem);
        }
        // A custom tip already marks the branch point. The ordinary
        // junction disk would hide small circles and cover arrow heads.
        if !custom {
            self.junction(actual, "#202D40");
        }
    }
    fn junction(&mut self, actual: (f32, f32), color: &str) {
        let size = 8.;
        self.add(Primitive::new(
            "接続点",
            Geometry::Oval,
            frame(
                (actual.0 - size / 2.).clamp(0., COLS as f32 * U - size),
                (actual.1 - size / 2.).clamp(0., ROWS as f32 * U - size),
                size,
                size,
            ),
            fill(color),
        ));
    }
    fn polyline(&mut self, points: &[Point], style: &Style) {
        for w in points.windows(2) {
            self.add(Primitive::line("配線", xy(w[0]), xy(w[1]), style));
        }
    }
}
#[derive(Debug, Clone)]
pub struct Scene {
    pub cells: Vec<Primitive>,
    pub items: Vec<Item>,
    pub bounds: Frame,
}
fn xy(p: Point) -> (f32, f32) {
    (p.x as f32 * U, p.y as f32 * U)
}
impl LineMarker {
    /// Logical pixels at 100% zoom. Keep thin markers legible, including
    /// against a thick stroke, and use the same proportions for image export.
    pub fn extent(self, width: u8) -> f32 {
        let scale = match self.size {
            MarkerSize::Small => 0.68,
            MarkerSize::Medium => 1.,
            MarkerSize::Large => 1.45,
        };
        let width = width as f32;
        match self.kind {
            MarkerKind::None => 0.,
            MarkerKind::Circle => (7. + width * 1.4) * scale,
            MarkerKind::Arrow => (8. + width * 1.8) * scale,
        }
    }
}
pub fn stroke(color: &str, width: u8) -> Style {
    Style {
        stroke: Some(color.into()),
        width: Some(width),
        ..Default::default()
    }
}
pub fn fill(color: &str) -> Style {
    Style {
        fill: Some(color.into()),
        stroke: Some("none".into()),
        ..Default::default()
    }
}
fn label(size: u8, bold: bool) -> Style {
    Style {
        color: Some(INK.into()),
        size: Some(size),
        align: Some(Align::Center),
        bold: Some(bold),
        ..Default::default()
    }
}
pub fn tint(hex: &str, alpha: f32) -> String {
    if !crate::validation::valid_color(hex) {
        return "#F4F6FA".into();
    }
    let part = |i| {
        let n = u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
        (255. - (255. - n as f32) * alpha).round() as u8
    };
    format!("#{:02X}{:02X}{:02X}", part(1), part(3), part(5))
}
/// Break on character boundaries only when wrapping is explicitly enabled.
pub fn lines(text: &str, style: &Style, width: f32) -> Vec<String> {
    let mut result = vec![];
    let size = style.size.unwrap_or(14);
    for line in text.split('\n') {
        if !style.wrap.unwrap_or(false) {
            result.push(line.into());
            continue;
        }
        let mut s = String::new();
        let mut w = 0.;
        for c in line.chars() {
            let next = text_width(c.encode_utf8(&mut [0; 4]), size);
            if w + next > width && !s.is_empty() {
                result.push(std::mem::take(&mut s));
                w = 0.;
            }
            w += next;
            s.push(c);
        }
        result.push(s);
    }
    result
}
pub fn text_lines(text: &str, style: &Style, r: Frame) -> Vec<(f32, f32, String)> {
    let size = f32::from(style.size.unwrap_or(14));
    let lines = lines(text, style, (r.w - 6.).max(1.));
    let h = size * 1.22;
    let len = lines.len() as f32 * h;
    // Prefer the entire line box when the frame only fits part of its padding.
    let margin = ((r.h - len) * 0.5).clamp(0., 2.);
    let y = match style.vertical.unwrap_or_default() {
        Vertical::Middle => r.mid().1 - len / 2.,
        Vertical::Top => r.y + margin,
        Vertical::Bottom => r.bottom() - len - margin,
    };
    let x = match style.align.unwrap_or_default() {
        Align::Left => r.x + 3.,
        Align::Center => r.mid().0,
        Align::Right => r.right() - 3.,
    };
    lines
        .into_iter()
        .enumerate()
        .map(|(i, s)| (x, y + (i as f32 + 0.5) * h, s))
        .collect()
}

pub fn legend_item(doc: &Document, legend: &Shape) -> Item {
    shapes::shape(doc, legend, &[])
}

fn wire_item(sheet: &Sheet, doc: &Document, l: &Link) -> Item {
    let mut item = shapes::link(doc, l);
    item.finish_endpoint(sheet, &l.start, 0, true);
    item.finish_endpoint(sheet, &l.end, l.route.points.len().saturating_sub(2), false);
    item
}
fn breakout_item(sheet: &Sheet, doc: &Document, b: &Breakout) -> Item {
    let mut item = shapes::breakout(doc, b);
    let mut index = 0;
    for leg in b.ends() {
        item.finish_endpoint(sheet, &leg.end, index, true);
        index += leg.route.points.len().saturating_sub(1);
    }
    item
}

// Only group actual descendants. Unrelated shapes must be able to move
// behind a host as well as in front of it.
fn paint_order(sheet: &Sheet, mut items: HashMap<Id, Item>) -> Vec<Item> {
    let mut order: Vec<_> = sheet
        .order
        .iter()
        .filter_map(|id| items.remove(id))
        .collect();
    let regions: HashSet<_> = sheet
        .shapes
        .iter()
        .filter(|s| s.kind == Kind::Region)
        .map(|s| s.id)
        .collect();
    if !regions.is_empty() {
        order.sort_by_key(|i| !regions.contains(&i.id));
    }
    let Ok(owner) = sheet.drawing_parents() else {
        return order;
    };
    if owner.is_empty() {
        return order;
    }
    let mut groups: HashMap<Option<Id>, Vec<Item>> = HashMap::new();
    let mut result = Vec::with_capacity(order.len());
    for item in order {
        groups
            .entry(owner.get(&item.id).copied())
            .or_default()
            .push(item);
    }
    let mut stack = groups.remove(&None).unwrap_or_default();
    stack.reverse();
    while let Some(item) = stack.pop() {
        if let Some(children) = groups.remove(&Some(item.id)) {
            stack.extend(children.into_iter().rev().map(|mut child| {
                child.depth = item.depth + 1;
                child
            }));
        }
        result.push(item);
    }
    result
}

pub fn render(sheet: &Sheet, doc: &Document) -> Scene {
    let mut cells = vec![];
    let mut borders = vec![];
    let mut texts = vec![];
    let mut blockers: HashMap<i32, Vec<i32>> = HashMap::new();
    for c in &sheet.cells {
        if !c.text.is_empty() {
            blockers.entry(c.at.y).or_default().push(c.at.x);
        }
    }
    for c in &sheet.cells {
        let at = c.at;
        let r = Frame::from(rect(at.x, at.y, 1, 1));
        let merged = sheet.merged(at);
        if let Some(color) = &c.style.fill {
            let area = merged.filter(|m| m.origin() == at).map_or(r, Frame::from);
            cells.push(Primitive::new("セル", Geometry::Box, area, fill(color)));
        }
        if let Some(mask) = c.style.borders {
            let points = [
                (r.x, r.y),
                (r.right(), r.y),
                (r.right(), r.bottom()),
                (r.x, r.bottom()),
            ];
            for i in 0..4 {
                if mask & (1 << i) == 0 {
                    continue;
                }
                if let Some(m) = merged
                    && ![
                        at.y == m.y,
                        at.x == m.right() - 1,
                        at.y == m.bottom() - 1,
                        at.x == m.x,
                    ][i]
                {
                    continue;
                }
                let line = stroke(BORDER, 1).with(&c.style);
                borders.push(Primitive::line(
                    "罫線",
                    points[i],
                    points[(i + 1) % 4],
                    &line,
                ));
            }
        }
        if c.text.is_empty() {
            continue;
        }
        let mut area = merged.map_or(r, Frame::from);
        let style = Style {
            align: Some(Align::Left),
            ..label(14, false)
        }
        .with(&c.style);
        if merged.is_none() && !style.wrap.unwrap_or_default() {
            let width = (text_width(&c.text, style.size.unwrap_or(14)) + 8.).max(area.w);
            let row = &blockers[&at.y];
            let i = row.partition_point(|x| *x < at.x);
            let mut left = i.checked_sub(1).map_or(0, |i| row[i] + 1);
            let mut right = row.get(i + 1).copied().unwrap_or(COLS);
            for m in sheet
                .merges
                .iter()
                .filter(|m| (m.y..m.bottom()).contains(&at.y))
            {
                if m.right() <= at.x {
                    left = left.max(m.right())
                } else if m.x > at.x {
                    right = right.min(m.x);
                }
            }
            let old_right = area.right();
            match style.align.unwrap_or_default() {
                Align::Left => area.w = width.min((right - at.x) as f32 * U),
                Align::Right => {
                    area.w = width.min((at.x + 1 - left) as f32 * U);
                    area.x = old_right - area.w;
                }
                Align::Center => {
                    let extra =
                        ((width - U) * 0.5).min((at.x - left).min(right - at.x - 1) as f32 * U);
                    area.x -= extra;
                    area.w += extra * 2.;
                }
            }
        }
        texts.push(Primitive::text("セル文字", area, &c.text, &style, 0));
    }
    cells.extend(borders);
    cells.extend(texts);
    let mut items = HashMap::new();
    let bundles = sheet.bundle_layout(&doc.presets);
    for s in &sheet.shapes {
        items.insert(
            s.id,
            shapes::shape(doc, s, bundles.get(&s.id).map_or(&[], Vec::as_slice)),
        );
    }
    for l in &sheet.links {
        items.insert(l.id, wire_item(sheet, doc, l));
    }
    for b in &sheet.breakouts {
        items.insert(b.id, breakout_item(sheet, doc, b));
    }
    labels::place(doc, sheet, &cells, &mut items);
    let items = paint_order(sheet, items);
    let bounds = cells
        .iter()
        .map(|c| c.frame)
        .chain(items.iter().map(|i| i.bounds))
        .chain(sheet.merges.iter().copied().map(Frame::from))
        .reduce(Frame::union)
        .unwrap_or(frame(0., 0., U, U));
    Scene {
        cells,
        items,
        bounds,
    }
}
