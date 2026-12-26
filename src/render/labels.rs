//! Link text is derived from the same effective values in previews and exports.
//! Layout is transient. No label changes an anchor, a route, or a user waypoint.
use super::*;
use std::collections::HashMap;

fn speed(value: &str) -> String {
    if let Some(number) = value.strip_suffix("GbE")
        && !number.is_empty()
        && number.bytes().all(|c| c.is_ascii_digit() || c == b'.')
    {
        format!("{number} GbE")
    } else {
        value.to_owned()
    }
}

fn ranges(ids: &mut Vec<u16>, out: &mut Vec<String>) {
    let mut rest = ids.as_slice();
    while let Some(&start) = rest.first() {
        let n = rest
            .iter()
            .enumerate()
            .take_while(|(i, n)| usize::from(**n) == usize::from(start) + i)
            .count();
        if n >= 3 {
            out.push(format!("{start}–{}", rest[n - 1]));
        } else {
            out.extend(rest[..n].iter().map(u16::to_string));
        }
        rest = &rest[n..];
    }
    ids.clear();
}

/// Only checked definitions are members. A previous single VLAN remains
/// stored on the link and must not silently become allowed or native.
fn networks<'a>(
    doc: &'a Document,
    allowed: &[Id],
    wires: impl Iterator<Item = &'a Link>,
    inventory: bool,
) -> String {
    let mut tags = Vec::new();
    let mut numbers = vec![];
    let mut names = vec![];
    let mut run = vec![];
    // Real logical wires supply their effective VLAN, including local
    // overrides. Additional allowed definitions need no separate wire.
    for l in wires {
        let p = l.diagram_preset(doc).and_then(|id| doc.preset(id).ok());
        let field = |k: &str| {
            l.attrs
                .get(k)
                .or_else(|| p.and_then(|p| p.attrs.get(k)))
                .map(|v| v.trim())
                .filter(|v| !v.is_empty())
        };
        if let Some(v) = field("vlan") {
            let key = p
                .filter(|p| p.attrs.get("vlan").is_some_and(|n| n.trim() == v))
                .and_then(|p| doc.network_key(p));
            tags.push((v, key));
        } else if let Some(value) =
            field("subnet").or_else(|| inventory.then(|| field("network")).flatten())
        {
            names.push(value.into());
        } else if let Some(p) = p.filter(|_| inventory) {
            names.push(doc.preset_title(p));
        }
    }
    for p in allowed.iter().filter_map(|id| doc.preset(*id).ok()) {
        let Some(v) = p
            .attrs
            .get("vlan")
            .map(|s| s.trim())
            .filter(|v| !v.is_empty())
        else {
            if inventory {
                names.push(doc.preset_title(p));
            } else if let Some(subnet) = p.attrs.get("subnet").filter(|s| !s.trim().is_empty()) {
                names.push(subnet.clone());
            }
            continue;
        };
        tags.push((v, doc.network_key(p)));
    }
    tags.sort_by(|a, b| {
        let order = |v: &str| v.parse::<u16>().unwrap_or(u16::MAX);
        order(a.0).cmp(&order(b.0)).then_with(|| a.cmp(b))
    });
    tags.dedup();
    for (v, key) in tags {
        if key.is_none()
            && let Ok(n) = v.parse::<u16>()
            && n.to_string() == v
        {
            run.push(n);
        } else {
            ranges(&mut run, &mut numbers);
            numbers.push(key.map_or_else(|| v.into(), |k| format!("{v} {k}")));
        }
    }
    ranges(&mut run, &mut numbers);
    if !numbers.is_empty() {
        names.insert(0, format!("VLAN {}", numbers.join(", ")));
    }
    names.join(" / ")
}

pub fn trunk_members(doc: &Document, link: &Link) -> String {
    networks(doc, link.allowed_networks(), std::iter::empty(), true)
}

pub fn trunk_group(doc: &Document, sheet: &Sheet, group: &Shape, inventory: bool) -> String {
    networks(
        doc,
        &group.extra_networks,
        group.members.iter().filter_map(|id| sheet.link(*id).ok()),
        inventory,
    )
}

#[derive(PartialEq)]
enum Caption {
    Wire,
    SharedLan,
    TrunkHeading,
    Inventory,
}

pub fn link_label(doc: &Document, l: &Link) -> String {
    caption(doc, l, Caption::Wire)
}

/// The inventory can describe a network even when its line carries no text.
pub fn link_description(doc: &Document, l: &Link) -> String {
    caption(doc, l, Caption::Inventory)
}

fn caption(doc: &Document, l: &Link, context: Caption) -> String {
    let mut parts = Vec::new();
    let mut push = |s: String| {
        if !s.is_empty() && !parts.contains(&s) {
            parts.push(s);
        }
    };
    let mut a = doc.attributes(l.preset, &l.attrs);
    if l.is_trunk() {
        a.retain(|k, _| !matches!(k.as_str(), "network" | "vlan" | "subnet"));
    }
    if context != Caption::Inventory {
        a.retain(|k, _| l.diagram_field(k));
    }
    let value = |key: &str| a.get(key).map(|s| s.trim()).filter(|v| !v.is_empty());
    let explicit = l.name.trim();
    push(l.name.clone());
    if !l.hide_summary || context == Caption::Inventory {
        if l.relation == Relation::Storage {
            if let Some(protocol) = value("protocol") {
                push(protocol.to_owned());
            }
            if let Some(target) = l
                .end
                .owner()
                .and_then(|id| doc.sheets.iter().find_map(|s| s.shape(id).ok()))
                .filter(|s| !s.name.trim().is_empty())
            {
                push(target.name.clone());
            } else if value("protocol").is_none() && explicit.is_empty() {
                push("利用".into());
            }
        }
        if let Some(v) = value("speed") {
            push(speed(v));
        }
        if let Some(v) = value("medium")
            && !explicit
                .split_whitespace()
                .any(|word| word.eq_ignore_ascii_case(v))
        {
            push(v.into());
        }
        let vlan = value("vlan");
        let subnet = value("subnet");
        let choice = if l.relation == Relation::Network {
            l.network_label
        } else {
            Some(NetworkLabel::Both)
        };
        if context == Caption::Inventory && !l.is_trunk() {
            for label in doc.network_labels(l.preset, &a) {
                push(label);
            }
        } else if context == Caption::Wire
            && let Some(vlan) = vlan
            && (choice != Some(NetworkLabel::Subnet) || subnet.is_none())
        {
            let mut tag = format!("VLAN {vlan}");
            if let Some(p) = l.preset.and_then(|id| doc.preset(id).ok())
                && p.category == Category::Network
                && let Some(key) = doc.network_key(p)
            {
                tag.push(' ');
                tag.push_str(&key);
            }
            push(tag);
        }
        if context != Caption::SharedLan
            && let Some(subnet) = subnet
            && (vlan.is_none()
                || context == Caption::Inventory
                || matches!(choice, Some(NetworkLabel::Subnet | NetworkLabel::Both)))
        {
            push(subnet.to_owned());
        }
        if l.is_trunk() {
            let allowed = if context == Caption::Inventory
                || context != Caption::TrunkHeading && l.show_trunk_vlans
            {
                networks(
                    doc,
                    l.allowed_networks(),
                    std::iter::empty(),
                    context == Caption::Inventory,
                )
            } else {
                String::new()
            };
            push(if explicit == "トランク" {
                allowed
            } else if allowed.is_empty() {
                "トランク".to_owned()
            } else {
                format!("トランク {allowed}")
            });
        }
    }
    if l.show_details {
        for (k, v) in a {
            if Link::START_FIELDS.contains(&k.as_str()) || Link::END_FIELDS.contains(&k.as_str()) {
                continue;
            }
            if !matches!(
                k.as_str(),
                "medium" | "speed" | "vlan" | "network" | "subnet" | "role"
            ) && !(k == "protocol" && l.relation == Relation::Storage)
            {
                push(v);
            }
        }
    }
    parts.join("  ")
}

#[derive(Clone, Copy)]
struct Span {
    owner: Id,
    a: (f32, f32),
    b: (f32, f32),
}
impl Span {
    fn at(&self, t: f32) -> (f32, f32) {
        (
            self.a.0 + (self.b.0 - self.a.0) * t,
            self.a.1 + (self.b.1 - self.a.1) * t,
        )
    }
    fn length(&self) -> f32 {
        (self.b.0 - self.a.0).hypot(self.b.1 - self.a.1)
    }
    fn crosses(self, r: Frame) -> bool {
        let (mut lo, mut hi) = (0_f32, 1_f32);
        for (a, b, min, max) in [
            (self.a.0, self.b.0, r.x, r.right()),
            (self.a.1, self.b.1, r.y, r.bottom()),
        ] {
            if a == b {
                if a < min || a > max {
                    return false;
                }
            } else {
                let (u, v) = ((min - a) / (b - a), (max - a) / (b - a));
                lo = lo.max(u.min(v));
                hi = hi.min(u.max(v));
                if hi < lo {
                    return false;
                }
            }
        }
        true
    }
}

impl Frame {
    pub fn overlaps(self, b: Frame) -> bool {
        self.x < b.right() && self.right() > b.x && self.y < b.bottom() && self.bottom() > b.y
    }
    fn centered(self, (x, y): (f32, f32)) -> Self {
        frame(x - self.w * 0.5, y - self.h * 0.5, self.w, self.h)
    }
}

#[derive(Default)]
struct Layout {
    taken: Vec<Frame>,
    paths: Vec<Span>,
}

impl Layout {
    fn new(sheet: &Sheet, cells: &[Primitive], items: &HashMap<Id, Item>) -> Self {
        let mut layout = Self::default();
        layout.taken.extend(
            cells
                .iter()
                .filter(|p| matches!(p.geom, Geometry::Text { .. }))
                .map(|p| p.frame),
        );
        for s in &sheet.shapes {
            let r = Frame::from(s.bounds);
            if s.kind == Kind::Segment && s.thin {
                let line = &items[&s.id].parts[0];
                layout.taken.push(
                    line.frame
                        .grow(f32::from(line.style.width.unwrap_or(4)) * 0.5),
                );
            } else if s.kind.is_bundle() {
                layout.taken.extend(items[&s.id].bundle_frames());
            } else if s.container {
                layout.taken.push(s.heading_box().into());
                layout
                    .taken
                    .extend(s.port_layout().iter().map(|p| Frame::from(p.bounds)));
            } else if s.kind == Kind::Region {
                layout.taken.push(frame(r.x, r.y, r.w, U));
            } else {
                layout.taken.push(r);
            }
        }
        for id in sheet
            .links
            .iter()
            .map(|l| l.id)
            .chain(sheet.breakouts.iter().map(|b| b.id))
        {
            for p in &items[&id].parts {
                if let Geometry::Line { a, b, .. } = p.geom {
                    layout.paths.push(Span { owner: id, a, b });
                } else {
                    layout.taken.push(p.frame);
                }
            }
        }
        layout
    }

    fn clear(&self, r: Frame, except: Option<Span>) -> bool {
        r.x >= 0.
            && r.y >= 0.
            && r.right() <= COLS as f32 * U
            && r.bottom() <= ROWS as f32 * U
            && !self.taken.iter().any(|b| b.overlaps(r.grow(2.)))
            && !self.paths.iter().any(|s| {
                !except.is_some_and(|e| s.owner == e.owner && s.a == e.a && s.b == e.b)
                    && s.crosses(r.grow(3.))
            })
    }

    // A white text background may cover the selected span, never an adjacent
    // conductor or a bend. Look beyond the midpoint before using a leader.
    fn on_line(&self, spans: &[Span], dims: Frame) -> Option<Frame> {
        for span in spans {
            let length = span.length();
            let reach = if span.a.0 == span.b.0 { dims.h } else { dims.w };
            for t in [0.5_f32, 0.33, 0.67, 0.2, 0.8, 0.1, 0.9] {
                if length * t.min(1. - t) < reach * 0.5 + 5. {
                    continue;
                }
                let r = dims.centered(span.at(t));
                if self.clear(r, Some(*span)) {
                    return Some(r);
                }
            }
        }
        None
    }
    fn beside_trunk(&self, spans: &[Span], dims: Frame) -> Option<Frame> {
        for span in spans {
            let along_x = span.a.1 == span.b.1;
            if !along_x && span.a.0 != span.b.0 {
                continue;
            }
            for t in [0.5, 0.33, 0.67] {
                let (x, y) = span.at(t);
                for sign in [1., -1.] {
                    let at = if along_x {
                        (x, y - sign * (dims.h / 2. + 7.))
                    } else {
                        (x + sign * (dims.w / 2. + 7.), y)
                    };
                    let r = dims.centered(at);
                    if self.clear(r, None) {
                        return Some(r);
                    }
                }
            }
        }
        None
    }

    fn beside(&self, spans: &[Span], dims: Frame) -> Option<Frame> {
        // On parallel vertical wires keep the text next to its wire. A
        // leader would obscure the route and resemble another connection.
        for span in spans
            .iter()
            .filter(|s| s.a.0 == s.b.0 && s.length() >= dims.h + 12.)
        {
            for t in [0.5_f32, 0.33, 0.67] {
                let (x, y) = span.at(t);
                for sign in [1., -1.] {
                    let r = dims.centered((x + sign * (dims.w * 0.5 + 5.), y));
                    if self.clear(r, None) && self.clear(frame(x - 1., y - 1., 2., 2.), Some(*span))
                    {
                        return Some(r);
                    }
                }
            }
        }
        None
    }

    // Keep an address on the device side of the link. Starting the text just
    // beyond the edge leaves the middle free for a VLAN, even on a short drop.
    fn interface(&mut self, item: &mut Item, end: Span, text: &str, face: &Style) {
        let (x, y) = end.a;
        let dx = end.b.0 - x;
        let dy = end.b.1 - y;
        let vertical = dy.abs() >= dx.abs();
        let size = face.size.unwrap_or(12);
        let stacked = text.split_once("  ").map(|(a, b)| format!("{a}\n{b}"));
        for line in std::iter::once(text).chain(stacked.as_deref()) {
            let dims = measure(line, size);
            let (w, h) = (dims.w / 2., dims.h / 2.);
            for side in [1., -1.] {
                let center = if vertical {
                    (x + side * (w + 5.), y + dy.signum() * (h + 3.))
                } else {
                    (x + dx.signum() * (w + 3.), y - side * (h + 5.))
                };
                let r = dims.centered(center);
                if self.clear(r, None) {
                    self.note(item, r, "論理インターフェース", line, face);
                    return;
                }
            }
        }
        // A short leader points directly at this end. There is no separate
        // reference number to fit between two devices.
        let at = end.at((10. / end.length().max(1.)).min(0.25));
        self.leader(item, at, "論理インターフェース", text, face);
    }

    fn note(&mut self, item: &mut Item, r: Frame, name: &str, text: &str, face: &Style) {
        item.add(Primitive::new(
            "ラベル背景",
            Geometry::Box,
            r,
            fill("#FFFFFF"),
        ));
        item.add(Primitive::text(name, r, text, face, 0));
        self.taken.push(r);
    }

    // Place a subnet once, next to its line. Start near the ends so the
    // middle remains available for devices above and below the segment.
    fn segment(&mut self, doc: &Document, lan: &Shape, item: &mut Item) {
        let text = lan.central_label(lan.preset.and_then(|id| doc.preset(id).ok()));
        if text.is_empty() {
            return;
        }
        let line = &item.parts[0];
        let rail = line.frame;
        let gap = f32::from(line.style.width.unwrap_or(4)) * 0.5 + 4.;
        let mut face = label(14, false).with(&doc.style(lan.preset, &lan.style));
        face.wrap = Some(false);
        let size = face.size.unwrap_or(14);
        let length = if lan.vertical { rail.h } else { rail.w };
        let stacked = text.split_once("  ").map(|(a, b)| format!("{a}\n{b}"));
        for title in std::iter::once(text.as_str()).chain(stacked.as_deref()) {
            let dims = measure(title, size);
            let slack = length - dims.w;
            if slack < 0. {
                continue;
            }
            for frac in [0., 1., 0.5, 0.25, 0.75, 0.125, 0.875, 0.375, 0.625] {
                for side in [-1., 1.] {
                    let along = slack * frac;
                    let across = if side < 0. { -dims.h - gap } else { gap };
                    let r = if lan.vertical {
                        frame(rail.x + across, rail.y + along, dims.h, dims.w)
                    } else {
                        frame(rail.x + along, rail.y + across, dims.w, dims.h)
                    };
                    if self.clear(r, None) {
                        item.add(Primitive::text(
                            "セグメント名",
                            r,
                            title,
                            &face,
                            if lan.vertical { -90 } else { 0 },
                        ));
                        self.taken.push(r);
                        return;
                    }
                }
            }
        }
        self.leader(item, rail.mid(), "セグメント名", &text, &face);
    }

    fn callout(&mut self, item: &mut Item, spans: &[Span], title: &str, key: &str, face: &Style) {
        let mark = label(11, true);
        let dims = measure(key, 11);
        let badge = self
            .on_line(spans, dims)
            .or_else(|| self.beside(spans, dims));
        let mut at = badge.map_or_else(|| spans[0].at(0.5), Frame::mid);
        if badge.is_none() {
            // A short line can still carry a leader. Avoid attaching it at a junction.
            for t in [0.5, 0.33, 0.67, 0.15, 0.85] {
                let pt = spans[0].at(t);
                if self.clear(frame(pt.0 - 1., pt.1 - 1., 2., 2.), Some(spans[0])) {
                    at = pt;
                    break;
                }
            }
        }
        let caption = if badge.is_some() {
            format!("{key}  {title}")
        } else {
            title.to_owned()
        };
        self.leader(item, at, "配線ラベル", &caption, face);
        if let Some(badge) = badge {
            self.note(item, badge, "対応記号", key, &mark);
        }
    }

    fn leader(&mut self, item: &mut Item, at: (f32, f32), name: &str, caption: &str, face: &Style) {
        let size = face.size.unwrap_or(13);
        let text = wrap_caption(caption, size);
        let dims = measure(&text, size);
        let mut selected = None;
        let mut fallback = None;
        for radius in 0..12 {
            let delta = radius as f32 * U;
            let (dx, dy) = (dims.w * 0.5 + 20. + delta, dims.h * 0.5 + 20. + delta);
            for (x, y) in [
                (0., -dy),
                (0., dy),
                (dx, 0.),
                (-dx, 0.),
                (dx, -dy),
                (-dx, -dy),
                (dx, dy),
                (-dx, dy),
            ] {
                let mut r = dims.centered((at.0 + x, at.1 + y));
                r.x = r.x.max(0.);
                r.y = r.y.max(0.);
                if !self.clear(r, None) {
                    continue;
                }
                let leader = Span {
                    owner: item.id,
                    a: at,
                    b: r.mid(),
                };
                fallback.get_or_insert(r);
                if !self.taken.iter().any(|b| leader.crosses(*b)) {
                    selected = Some(r);
                    break;
                }
            }
            if selected.is_some() {
                break;
            }
        }
        let r = selected.or(fallback).unwrap_or_else(|| {
            let bottom = self
                .taken
                .iter()
                .map(|r| r.bottom())
                .chain(self.paths.iter().map(|s| s.a.1.max(s.b.1)))
                .fold(0., f32::max);
            frame((at.0 - dims.w / 2.).max(0.), bottom + U, dims.w, dims.h)
        });
        let mut style = stroke("#64748B", 1);
        style.dashed = Some(true);
        item.add(Primitive::line("引き出し線", at, r.mid(), &style));
        self.paths.push(Span {
            owner: item.id,
            a: at,
            b: r.mid(),
        });
        self.note(item, r, name, &text, face);
    }
}

fn measure(text: &str, size: u8) -> Frame {
    use unicode_width::UnicodeWidthChar;
    // Full-width captions occupy one em per character. The general-purpose
    // estimate reserves extra space for Latin fonts, enough to unnecessarily
    // push a six-character name off a standard two-cell port pitch.
    let width = text
        .lines()
        .map(|line| {
            if line.chars().all(|c| c.width() == Some(2)) {
                line.chars().count() as f32 * f32::from(size) + 8.
            } else {
                text_width(line, size) + 12.
            }
        })
        .fold(0., f32::max);
    frame(
        0.,
        0.,
        width,
        (f32::from(size) * 1.4 * text.lines().count().max(1) as f32).ceil() + 2.,
    )
}

// Break at list separators, never within a VLAN number, range or
// disambiguating key. Balance the rows so the last ID isn't stranded.
fn trunk_caption(head: &str, ids: &str, size: u8) -> String {
    if ids.is_empty() {
        return head.to_owned();
    }
    let mut lines = vec![head.to_owned()];
    let values: Vec<_> = ids.split(", ").collect();
    let n = values.len();
    let mut row = String::new();
    let limit = if n <= 5 {
        205.
    } else {
        (text_width(ids, size) / (text_width(ids, size) / 200.).ceil()).clamp(116., 200.) + 8.
    };
    for value in values {
        if !row.is_empty() {
            row.push(',');
            if text_width(&row, size) + text_width(value, size) > limit {
                lines.push(std::mem::take(&mut row));
            } else {
                row.push(' ');
            }
        }
        row.push_str(value);
    }
    lines.push(row);
    lines.join("\n")
}

fn wrap_caption(text: &str, size: u8) -> String {
    if text_width(text, size) <= 360. {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut width = 0.;
    for word in text.split_inclusive([',', ' ', '\n']) {
        let w = text_width(word, size);
        if width > 0. && width + w > 360. {
            out.push('\n');
            width = 0.;
        }
        out.push_str(word);
        width = if word.ends_with('\n') { 0. } else { width + w };
    }
    out
}

fn segments(l: &Link) -> Vec<Span> {
    let mut spans = l
        .route
        .points
        .windows(2)
        .map(|pair| Span {
            owner: l.id,
            a: xy(pair[0]),
            b: xy(pair[1]),
        })
        .collect::<Vec<_>>();
    spans.sort_by(|a, b| b.length().total_cmp(&a.length()));
    spans
}

// Put a short VLAN ID on its own editable wire, only when each lane
// has room. A crowded set needs a single, complete caption instead.
fn lane_tags(
    doc: &Document,
    sheet: &Sheet,
    g: &Shape,
    area: Frame,
) -> Option<Vec<(Id, Frame, String)>> {
    if !g.extra_networks.is_empty() || g.members.len() > 3 {
        return None;
    }
    let vertical = area.w > area.h;
    let mut tags = Vec::<(Id, Frame, String)>::new();
    for id in &g.members {
        let l = sheet.link(*id).ok()?;
        let attrs = doc.attributes(l.preset, &l.attrs);
        let vlan = attrs.get("vlan")?.trim();
        if vlan.parse::<u16>().is_err()
            || vlan.len() > 4
            || l.preset
                .and_then(|id| doc.preset(id).ok())
                .and_then(|p| doc.network_key(p))
                .is_some()
        {
            return None;
        }
        let lanes = segments(l)
            .into_iter()
            .filter(|s| s.crosses(area.grow(-1.)))
            .collect::<Vec<_>>();
        let [span] = lanes.as_slice() else {
            return None;
        };
        let (x, y) = area.mid();
        let center = if vertical && span.a.0 == span.b.0 {
            (span.a.0, y)
        } else if !vertical && span.a.1 == span.b.1 {
            (x, span.a.1)
        } else {
            return None;
        };
        let r = frame(0., 0., vlan.len() as f32 * 8. + 6., 18.).centered(center);
        if r.x < area.x + 2.
            || r.right() > area.right() - 2.
            || r.y < area.y + 2.
            || r.bottom() > area.bottom() - 2.
            || tags
                .iter()
                .any(|(_, other, text)| text == vlan || r.grow(3.).overlaps(*other))
        {
            return None;
        }
        tags.push((*id, r, vlan.to_string()));
    }
    Some(tags)
}

pub(super) fn place(
    doc: &Document,
    sheet: &Sheet,
    cells: &[Primitive],
    items: &mut HashMap<Id, Item>,
) {
    let mut layout = Layout::new(sheet, cells, items);
    let lans: HashMap<_, _> = sheet
        .shapes
        .iter()
        .filter(|s| s.kind == Kind::Segment)
        .map(|s| (s.id, s))
        .collect();
    if !lans.is_empty() {
        let mut dots = HashSet::new();
        for end in sheet.links.iter().flat_map(|l| [&l.start, &l.end]) {
            if let Endpoint::Anchor {
                shape,
                side,
                offset,
            } = end
                && let Some(lan) = lans.get(shape)
                && lan.thin
                && dots.insert((*shape, *offset))
                && let Ok(at) = lan.anchor(*side, *offset)
            {
                let item = items.get_mut(shape).unwrap();
                let color = item.parts[0]
                    .style
                    .stroke
                    .clone()
                    .unwrap_or_else(|| EDGE.into());
                item.junction(xy(at), &color);
                layout.taken.push(item.parts.last().unwrap().frame);
            }
        }
        for s in sheet
            .shapes
            .iter()
            .filter(|s| s.kind == Kind::Segment && s.thin)
        {
            layout.segment(doc, s, items.get_mut(&s.id).unwrap());
        }
    }
    // End annotations have less freedom than a centre caption. Reserve their
    // places first, independently of whether the line has a caption.
    for l in &sheet.links {
        if l.relation != Relation::Network || l.attrs.is_empty() {
            continue;
        }
        let [start, end] = l.interface_labels();
        if start.is_empty() && end.is_empty() {
            continue;
        }
        let item = items.get_mut(&l.id).unwrap();
        let mut face = label(12, false).with(&l.display_style(doc));
        face.wrap = Some(false);
        let pts = &l.route.points;
        let last = pts.len() - 1;
        for (a, b, text) in [(0, 1, start), (last, last - 1, end)] {
            if !text.is_empty() {
                let span = Span {
                    owner: l.id,
                    a: xy(pts[a]),
                    b: xy(pts[b]),
                };
                layout.interface(item, span, &text, &face);
            }
        }
    }
    let mut grouped = HashSet::new();
    for g in sheet.shapes.iter().filter(|s| s.kind == Kind::Trunk) {
        // Hover and exported alternative text still identify each lane
        // when only the trunk name is printed.
        for l in g.members.iter().filter_map(|id| sheet.link(*id).ok()) {
            let label = link_description(doc, l);
            if !label.is_empty() {
                items.get_mut(&l.id).unwrap().description =
                    Some(format!("{}　{label}", g.name).trim().into());
            }
        }
        let item = items.get_mut(&g.id).unwrap();
        let all = trunk_group(doc, sheet, g, true);
        item.description = Some(format!("{}　{}", g.name, all).trim().into());
        if item.bundle_frames().count() != 1 {
            // After a move there may be no shared span. In that case,
            // let each separated run carry its normal label again.
            continue;
        }
        grouped.extend(g.members.iter().copied());
        let area = item.bundle_frames().next().unwrap();
        let mut detail = String::new();
        if g.show_details {
            if let Some(tags) = lane_tags(doc, sheet, g, area) {
                for (id, r, text) in tags {
                    layout.note(
                        items.get_mut(&id).unwrap(),
                        r,
                        "VLAN ID",
                        &text,
                        &label(12, true),
                    );
                }
            } else {
                detail = trunk_group(doc, sheet, g, false);
            }
        }
        let item = items.get_mut(&g.id).unwrap();
        let mut face = label(13, true).with(&g.display_style(doc));
        face.wrap = Some(false);
        let size = face.size.unwrap_or(13);
        let title = trunk_caption(&g.name, &detail, size);
        if title.is_empty() {
            continue;
        }
        let dims = measure(&title, size);
        let (x, y) = area.mid();
        let dx = (area.w + dims.w) * 0.5 + 7.;
        let dy = (area.h + dims.h) * 0.5 + 7.;
        if let Some(r) = [(x, y - dy), (x + dx, y), (x, y + dy), (x - dx, y)]
            .into_iter()
            .map(|center| dims.centered(center))
            .find(|r| layout.clear(*r, None))
        {
            layout.note(item, r, "トランク名", &title, &face);
        } else {
            layout.leader(item, (area.right(), y), "トランク名", &title, &face);
        }
    }

    let networks = NetworkLabels::new(sheet);
    for (i, l) in sheet.links.iter().enumerate() {
        let already_labelled =
            grouped.contains(&l.id) || l.network_label.is_none() && networks.shared(doc, l);
        let title = if l.is_trunk() {
            caption(doc, l, Caption::TrunkHeading)
        } else if already_labelled {
            caption(doc, l, Caption::SharedLan)
        } else {
            link_label(doc, l)
        };
        if title.trim().is_empty() {
            continue;
        }
        let item = items.get_mut(&l.id).unwrap();
        let spans = segments(l);
        let mut face = label(13, false).with(&l.display_style(doc));
        face.wrap = Some(false);
        let size = face.size.unwrap_or(13);
        let dims = measure(&title, size);
        if l.is_trunk() && !l.hide_summary {
            let allowed = if l.show_trunk_vlans {
                self::networks(doc, l.allowed_networks(), std::iter::empty(), false)
            } else {
                String::new()
            };
            let stacked = trunk_caption(&title, &allowed, size);
            if let Some(r) = layout.beside_trunk(&spans, measure(&stacked, size)) {
                layout.note(item, r, "配線ラベル", &stacked, &face);
                continue;
            }
            layout.leader(item, spans[0].at(0.5), "配線ラベル", &stacked, &face);
            continue;
        }
        if dims.w <= 372. || !l.is_trunk() {
            if let Some(r) = layout.on_line(&spans, dims) {
                layout.note(item, r, "配線ラベル", &title, &face);
                continue;
            }
            // Keep the VLAN and subnet (or speed and medium) together
            // without splitting a value or changing the saved name.
            if !title.contains('\n') && !l.name.contains("  ") && title.matches("  ").count() == 1 {
                let stacked = title.replace("  ", "\n");
                if let Some(r) = layout.on_line(&spans, measure(&stacked, size)) {
                    layout.note(item, r, "配線ラベル", &stacked, &face);
                    continue;
                }
            }
            if let Some(r) = layout.beside(&spans, dims) {
                layout.note(item, r, "配線ラベル", &title, &face);
                continue;
            }
        }
        layout.callout(item, &spans, &title, &format!("[{}]", i + 1), &face);
    }
}
