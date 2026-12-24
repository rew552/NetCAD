use super::*;
const LINK_COLOR: &str = "#42617D";
fn cable_styles(base: &Style, output: &Style) -> (Style, Style) {
    (
        stroke("#2563EB", 3).with(base),
        stroke("#16803D", 2).with(base).with(output),
    )
}

/// The dialog, canvas and all exporters share the same sample geometry.
pub fn legend_sample(doc: &Document, entry: &Entry, r: Frame) -> Vec<Primitive> {
    let base = doc.style(entry.preset, &entry.style);
    let (x, y) = r.mid();
    let name = "凡例見本";
    match &entry.sample {
        Some(LegendSample::Breakout { output }) => {
            let (incoming, outgoing) = cable_styles(&base, output);
            vec![
                Primitive::line(name, (r.x, y), (x - 4., y), &incoming),
                Primitive::line(name, (x, y - 5.), (x, y + 5.), &outgoing),
                Primitive::line(name, (x, y - 5.), (r.right(), y - 5.), &outgoing),
                Primitive::line(name, (x, y + 5.), (r.right(), y + 5.), &outgoing),
                Primitive::new(
                    name,
                    Geometry::Round,
                    frame(x - 5., y - 4., 7., 8.),
                    fill(incoming.stroke.as_deref().unwrap_or(EDGE)),
                ),
            ]
        }
        Some(LegendSample::Region {}) => {
            let mut region = stroke(EDGE, 1).with(&base);
            region.dashed.get_or_insert(true);
            region.fill.get_or_insert("none".into());
            vec![Primitive::new(name, Geometry::Box, r, region)]
        }
        None if base.fill.is_some() => vec![Primitive::new(
            name,
            Geometry::Box,
            r,
            stroke(EDGE, 1).with(&base),
        )],
        None if entry
            .preset
            .and_then(|id| doc.preset(id).ok())
            .is_some_and(|p| p.category == Category::Network) =>
        {
            let c = base
                .stroke
                .as_deref()
                .filter(|c| *c != "none")
                .unwrap_or(EDGE);
            vec![
                Primitive::line(name, (r.x, y), (r.right(), y), &stroke(EDGE, 2).with(&base)),
                Primitive::new(name, Geometry::Box, frame(x - 7., y - 4., 14., 8.), fill(c)),
            ]
        }
        None => vec![Primitive::line(
            name,
            (r.x, y),
            (r.right(), y),
            &stroke(LINK_COLOR, 2).with(&base),
        )],
    }
}
fn text(body: &mut Item, r: Frame, s: &str, style: &Style) {
    if !s.is_empty() {
        body.add(Primitive::text(s, r, s, style, 0));
    }
}
fn icon(item: &mut Item, s: &Shape, r: Frame, color: &str) {
    if let Some(id) = s.asset {
        let side = r.w.min(r.h);
        let (x, y) = r.mid();
        item.add(Primitive::new(
            "アイコン",
            Geometry::Asset(id),
            frame(x - side / 2., y - side / 2., side, side),
            Style::default(),
        ));
    } else {
        item.parts.extend(symbol(&s.icon, r, color));
    }
}

pub fn shape(doc: &Document, s: &Shape) -> Item {
    let r = Frame::from(s.bounds);
    let mut body = Item::new(
        s.id,
        if s.name.is_empty() {
            format!("{:?}", s.kind)
        } else {
            s.name.clone()
        },
        r,
    );
    let style = doc.style(s.preset, &s.style);
    let color = style.stroke.as_deref().unwrap_or(EDGE);
    let mut outline = stroke(color, 1).with(&style);
    let face = label(14, s.kind == Kind::Device).with(&style);
    let name = s.central_label(s.preset.and_then(|id| doc.preset(id).ok()));
    match s.kind {
        Kind::Device => {
            let color = if !s.ports.is_empty() && color == "none" {
                outline.stroke = Some(EDGE.into());
                EDGE
            } else {
                color
            };
            let base = if s.container {
                "none"
            } else {
                style.fill.as_deref().unwrap_or("#FFFFFF")
            };
            body.add(Primitive::new("機器外形", Geometry::Box, r, fill(base)));
            let mut central = Frame::from(s.center_box());
            if s.container {
                central.h = (s.heading_rows() as f32 * U).min(central.h);
                let panel = style.fill.clone().unwrap_or_else(|| tint(color, 0.10));
                body.add(Primitive::new(
                    "機器見出し",
                    Geometry::Box,
                    central,
                    fill(&panel),
                ));
                body.add(Primitive::line(
                    "見出し境界",
                    (central.x, central.bottom()),
                    (central.right(), central.bottom()),
                    &stroke(color, 1),
                ));
            }
            let placements = s.port_layout();
            let mut edges = Edges::default();
            for (p, b) in s.ports.iter().zip(placements) {
                let f = Frame::from(b.bounds);
                let mut band =
                    Primitive::new("ポート区画", Geometry::Box, f, fill(&tint(color, 0.105)));
                band.port = Some(p.id);
                body.add(band);
                let port_text = label(style.size.unwrap_or(13), false).with(&Style {
                    bold: Some(false),
                    align: Some(Align::Center),
                    vertical: Some(Vertical::Middle),
                    wrap: Some(false),
                    ..style.clone()
                });
                let mut port = Primitive::text("ポート名", f, p.label(), &port_text, b.angle);
                port.port = Some(p.id);
                body.add(port);
                edges.add(f, r);
            }
            body.parts.extend(edges.into_lines(color));
            outline.fill = Some("none".into());
            body.add(Primitive::new("機器枠", Geometry::Box, r, outline));
            if !s.hide_icon && (s.asset.is_some() || !s.icon.is_empty()) {
                icon(
                    &mut body,
                    s,
                    frame(central.x + 5., central.mid().1 - 16., 32., 32.),
                    color,
                );
                central.x += 40.;
                central.w -= 40.;
            }
            text(&mut body, central, &name, &face);
        }
        Kind::Icon => {
            let h = if s.name.is_empty() {
                0.
            } else {
                U.min(r.h / 2.)
            };
            icon(&mut body, s, frame(r.x, r.y, r.w, r.h - h).inset(1.), color);
            text(&mut body, frame(r.x, r.bottom() - h, r.w, h), &name, &face);
        }
        Kind::Legend => {
            outline.fill.get_or_insert("#FFFFFF".into());
            body.add(Primitive::new("凡例枠", Geometry::Box, r, outline));
            let mut title = label(14, true).with(&style);
            let title_height = doc.legend_title_rows(s) as f32 * U;
            title.align = Some(Align::Left);
            text(
                &mut body,
                frame(r.x + 9., r.y + 4., r.w - 18., title_height),
                &s.name,
                &title,
            );
            let mut x = r.x + 12.;
            let mut y = r.y + title_height + 6.;
            let mut item_style = label(13, false).with(&style);
            item_style.align = Some(Align::Left);
            let size = item_style.size.unwrap_or(13);
            for e in &s.entries {
                let (desc, _) = doc.entry_info(e);
                let dims = Document::legend_item_size(&desc, size);
                let stride = dims.y as f32 * U;
                let w = if s.vertical {
                    dims.x as f32 * U
                } else {
                    r.w - 24.
                };
                let mid = y + stride / 2.;
                for part in legend_sample(doc, e, frame(x, mid - 6., 48., 12.)) {
                    body.add(part);
                }
                text(
                    &mut body,
                    frame(
                        x + 58.,
                        y,
                        w - 58. - if s.vertical { 16. } else { 0. },
                        stride,
                    ),
                    &desc,
                    &item_style,
                );
                if s.vertical {
                    x += w;
                } else {
                    y += stride;
                }
            }
        }
        Kind::Region => {
            outline.dashed.get_or_insert(true);
            outline.fill.get_or_insert("none".into());
            body.add(Primitive::new("領域", Geometry::Box, r, outline));
            let mut title = label(13, true).with(&style);
            title.align = Some(Align::Left);
            text(&mut body, frame(r.x + 5., r.y, r.w - 10., U), &name, &title);
        }
        Kind::Segment => {
            if s.thin {
                outline.width.get_or_insert(3);
                let end = if s.vertical {
                    (r.x, r.bottom())
                } else {
                    (r.right(), r.y)
                };
                body.add(Primitive::line("セグメント", (r.x, r.y), end, &outline));
            } else {
                outline.fill.get_or_insert_with(|| tint(color, 0.12));
                body.add(Primitive::new("セグメント", Geometry::Box, r, outline));
            }
            if !name.is_empty() {
                body.add(Primitive::text(
                    "セグメント名",
                    r,
                    name,
                    &face,
                    if s.vertical { -90 } else { 0 },
                ));
            }
        }
        Kind::Lag | Kind::Team => {
            outline.dashed.get_or_insert(true);
            outline.fill = Some("none".into());
            body.add(Primitive::new(
                "リンクグループ",
                Geometry::Round,
                r,
                outline,
            ));
            let w = (text_width(&s.name, 13) + 10.).min(r.w - 4.);
            let tag = frame(r.mid().0 - w / 2., r.mid().1 - 9., w, 18.);
            body.add(Primitive::new(
                "ラベル背景",
                Geometry::Box,
                tag,
                fill("#FFFFFF"),
            ));
            text(&mut body, tag, &name, &label(13, true).with(&style));
        }
        Kind::Line | Kind::Arrow => {
            let (a, b) = s.line_points();
            let mut p = Primitive::line("線", xy(a), xy(b), &outline);
            if let Geometry::Line { arrow, .. } = &mut p.geom {
                *arrow = s.kind == Kind::Arrow;
            }
            body.add(p);
            text(&mut body, r, &name, &face);
        }
        _ => {
            if s.kind != Kind::Text || style.fill.is_some() {
                let geom = match s.kind {
                    Kind::RoundRect => Geometry::Round,
                    Kind::Ellipse => Geometry::Oval,
                    _ => Geometry::Box,
                };
                if s.kind == Kind::Text {
                    outline.stroke = Some("none".into());
                }
                outline.fill.get_or_insert("#FFFFFF".into());
                body.add(Primitive::new("図形", geom, r, outline));
            }
            text(&mut body, r, &name, &face);
        }
    }
    body
}

// Port boundaries are on whole-cell coordinates. Merge partial overlaps at corners
// before painting, so both the screen and the workbook have a single stroke.
#[derive(Default)]
struct Edges(std::collections::BTreeMap<(bool, i32), Vec<(i32, i32)>>);
impl Edges {
    fn add(&mut self, f: Frame, outer: Frame) {
        for y in [f.y, f.bottom()] {
            if y > outer.y && y < outer.bottom() {
                self.0
                    .entry((true, y as i32))
                    .or_default()
                    .push((f.x as i32, f.right() as i32));
            }
        }
        for x in [f.x, f.right()] {
            if x > outer.x && x < outer.right() {
                self.0
                    .entry((false, x as i32))
                    .or_default()
                    .push((f.y as i32, f.bottom() as i32));
            }
        }
    }
    fn into_lines(self, color: &str) -> Vec<Primitive> {
        let mut result = vec![];
        for ((horizontal, offset), mut segments) in self.0 {
            let pos = |v: i32| {
                if horizontal {
                    (v as f32, offset as f32)
                } else {
                    (offset as f32, v as f32)
                }
            };
            let mut push = |a, b| {
                result.push(Primitive::line(
                    "ポート境界",
                    pos(a),
                    pos(b),
                    &stroke(color, 1),
                ))
            };
            segments.sort_unstable();
            let (mut a, mut b) = segments[0];
            for &(left, right) in &segments[1..] {
                if left > b {
                    push(a, b);
                    a = left;
                }
                b = b.max(right);
            }
            push(a, b);
        }
        result
    }
}
impl Link {
    pub fn display_style(&self, doc: &Document) -> Style {
        let stroke_color = match self.relation {
            Relation::Physical => LINK_COLOR,
            Relation::Network => "#176CAB",
            Relation::Storage => "#7D4598",
        };
        let mut style = stroke(stroke_color, 2).with(&doc.style(self.preset, &self.style));
        if self.relation != Relation::Physical && self.style.dashed.is_none() {
            style.dashed = Some(true);
        }
        style
    }
}
pub fn link(doc: &Document, l: &Link, tags: &std::collections::HashMap<Id, String>) -> Item {
    let p = &l.route.points;
    let anchor = xy(p[0]);
    let mut item = Item::new(
        l.id,
        if l.name.is_empty() { "接続" } else { &l.name },
        frame(anchor.0, anchor.1, 0., 0.),
    );
    item.group = false;
    item.unresolved = l.route.unresolved;
    let style = l.display_style(doc);
    item.polyline(p, &style);
    let (x, y) = item
        .parts
        .iter()
        .max_by_key(|p| (p.frame.w + p.frame.h) as i32)
        .unwrap()
        .frame
        .mid();
    let mut title = l.name.clone();
    if title.is_empty() && l.relation == Relation::Storage {
        title = "利用".into();
    }
    if l.show_details {
        for (k, v) in doc.attributes(l.preset, &l.attrs) {
            if !v.is_empty() {
                if !title.is_empty() {
                    title.push(' ');
                }
                if k == "vlan" {
                    title.push_str("VLAN ");
                }
                title.push_str(&v);
            }
        }
    }
    let mut tag_y = y + 11.;
    if !title.trim().is_empty() {
        let size = style.size.unwrap_or(13);
        let w = text_width(&title, size) + 12.;
        let h = (f32::from(size) * 1.4 * title.lines().count().max(1) as f32).ceil() + 2.;
        let box_ = frame((x - w / 2.).max(0.), (y - h / 2.).max(0.), w, h);
        item.add(Primitive::new(
            "リンク名背景",
            Geometry::Box,
            box_,
            fill("#FFFFFF"),
        ));
        tag_y = box_.bottom() + 2.;
        text(&mut item, box_, &title, &label(13, false).with(&style));
    }
    let mut offset = 0.;
    for (i, &id) in l.trunk.iter().enumerate() {
        let Ok(p) = doc.preset(id) else {
            continue;
        };
        let color = p.tag_color();
        let tag = tags.get(&id);
        let w = tag.map_or(15., |s| text_width(s, 11) + 10.);
        if i % 6 == 0 {
            offset = 0.;
        }
        let r = frame(
            (x - 12.).max(0.) + offset,
            tag_y + (i / 6) as f32 * 19.,
            w,
            if tag.is_some() { 16. } else { 10. },
        );
        item.add(Primitive::new(
            &format!("トランク {}", p.name),
            Geometry::Box,
            r,
            fill(color),
        ));
        if let Some(tag) = tag {
            let rgb = u32::from_str_radix(color.trim_start_matches('#'), 16).unwrap_or(0);
            let light = (rgb >> 16) * 299 + ((rgb >> 8) & 255) * 587 + (rgb & 255) * 114;
            text(
                &mut item,
                r,
                tag,
                &Style {
                    color: Some(if light > 145000 { INK } else { "#FFFFFF" }.into()),
                    ..label(11, true)
                },
            );
        }
        offset += w + 3.;
    }
    item
}
pub fn breakout(doc: &Document, b: &Breakout) -> Item {
    let (x, y) = xy(b.junction);
    let mut item = Item::new(b.id, "ブレークアウト", frame(x, y, 0., 0.));
    let base = doc.style(b.preset, &b.style);
    let (input, style) = cable_styles(&base, &b.output_style);
    item.polyline(&b.input.route.points, &input);
    for p in &mut item.parts {
        p.name = "分岐元".into();
    }
    for (index, leg) in b.outputs.iter().enumerate() {
        let first = item.parts.len();
        item.polyline(&leg.route.points, &style);
        for p in &mut item.parts[first..] {
            p.name = format!("分岐先 {}", index + 1);
        }
    }
    let (w, h) = if b.direction.horizontal() {
        (14., 9.)
    } else {
        (9., 14.)
    };
    let casing = frame(
        (x - w / 2.).clamp(0., COLS as f32 * U - w),
        (y - h / 2.).clamp(0., ROWS as f32 * U - h),
        w,
        h,
    );
    item.add(Primitive::new(
        "分岐部",
        Geometry::Round,
        casing,
        fill(input.stroke.as_deref().unwrap_or(EDGE)),
    ));
    item.unresolved = b.ends().any(|x| x.route.unresolved);
    if !b.name.is_empty() {
        let size = base.size.unwrap_or(13);
        let w = text_width(&b.name, size) + 12.;
        let h = (f32::from(size) * 1.4 * b.name.lines().count().max(1) as f32).ceil() + 3.;
        text(
            &mut item,
            frame(
                (x + 8.).min((COLS as f32 * U - w).max(0.)),
                (y - h - 5.).max(0.),
                w,
                h,
            ),
            &b.name,
            &label(13, false).with(&base),
        );
    }
    item
}
