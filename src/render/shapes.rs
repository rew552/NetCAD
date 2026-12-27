use super::*;
const LINK_COLOR: &str = "#42617D";
const NETWORK_COLOR: &str = "#176CAB";
fn cable_styles(base: &Style, output: &Style) -> (Style, Style) {
    (
        stroke("#2563EB", 3).with(base),
        stroke("#16803D", 2).with(base).with(output),
    )
}

impl Breakout {
    /// Input and output have distinct defaults until a common style is applied.
    pub fn display_styles(&self, doc: &Document) -> (Style, Style) {
        cable_styles(&doc.style(self.preset, &self.style), &self.output_style)
    }
}

/// The dialog, canvas and all exporters share the same sample geometry.
pub fn legend_sample(doc: &Document, entry: &Entry, r: Frame) -> Vec<Primitive> {
    let base = doc.entry_style(entry);
    let (x, y) = r.mid();
    let name = "凡例見本";
    let network = entry
        .preset
        .and_then(|id| doc.preset(id).ok())
        .is_some_and(|p| p.category == Category::Network)
        || matches!(
            entry.sample,
            Some(LegendSample::Link {
                relation: Relation::Network,
                ..
            })
        ) && ["network", "vlan", "subnet"].iter().any(|key| {
            entry
                .attrs
                .get(*key)
                .is_some_and(|value| !value.trim().is_empty())
        });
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
        None | Some(LegendSample::Link { .. }) if network => {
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
        None | Some(LegendSample::Link { .. }) => vec![Primitive::line(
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

impl Style {
    /// Palette, placement guide and final drawing share the same defaults.
    pub fn lan_line(preset: Option<&Preset>) -> Self {
        let mut style = preset.map(|p| p.style.clone()).unwrap_or_default();
        style.stroke.get_or_insert_with(|| NETWORK_COLOR.into());
        style.width = Some(style.width.unwrap_or(2).max(4));
        style
    }
}

impl Shape {
    pub fn display_style(&self, doc: &Document) -> Style {
        if self.is_lan_line() {
            let preset = self.preset.and_then(|id| doc.preset(id).ok());
            Style::lan_line(preset).with(&self.style)
        } else {
            let mut style = doc.style(self.preset, &self.style);
            if self.kind == Kind::Trunk {
                style.dashed.get_or_insert(true);
                style.fill = Some("none".into());
            }
            style
        }
    }
}

pub(super) fn shape(doc: &Document, s: &Shape, marks: &[bundles::Mark]) -> Item {
    let r = Frame::from(marks.first().map_or(s.bounds, |m| m.area));
    let mut body = Item::new(
        s.id,
        if s.name.is_empty() {
            format!("{:?}", s.kind)
        } else {
            s.name.clone()
        },
        r,
    );
    let style = s.display_style(doc);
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
            let mut central = Frame::from(s.heading_box());
            if s.container {
                let edge = if s.heading_bottom {
                    central.y
                } else {
                    central.bottom()
                };
                let panel = style.fill.clone().unwrap_or_else(|| tint(color, 0.10));
                body.add(Primitive::new(
                    "機器見出し",
                    Geometry::Box,
                    central,
                    fill(&panel),
                ));
                body.add(Primitive::line(
                    "見出し境界",
                    (central.x, edge),
                    (central.right(), edge),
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
            if let Some(table) = doc.network_table(s, size)
                && s.bounds.w >= table.size().x
                && s.bounds.h >= table.size().y + doc.legend_title_rows(s)
            {
                let mut header = item_style.clone();
                header.bold = Some(true);
                let stride = table.stride;
                body.add(Primitive::new(
                    "凡例の列見出し",
                    Geometry::Box,
                    frame(r.x + 1., y, r.w - 2., stride),
                    fill("#EFF5F9"),
                ));
                for (i, row) in table.rows.iter().enumerate() {
                    if i > 0 {
                        for part in legend_sample(
                            doc,
                            &s.entries[i - 1],
                            frame(x, y + stride / 2. - 6., 48., 12.),
                        ) {
                            body.add(part);
                        }
                    }
                    let mut left = x + 58.;
                    for (cell, width) in row.iter().zip(table.widths) {
                        if width == 0 {
                            continue;
                        }
                        let w = width as f32 * U;
                        text(
                            &mut body,
                            frame(left, y, w - 8., stride),
                            cell,
                            if i == 0 { &header } else { &item_style },
                        );
                        left += w;
                    }
                    y += stride;
                }
                return body;
            }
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
            // The label of a line has to avoid incoming connections, which
            // are only known once the whole sheet has been assembled.
            if !s.thin && !name.is_empty() {
                body.add(Primitive::text(
                    "セグメント名",
                    r,
                    name,
                    &face,
                    if s.vertical { -90 } else { 0 },
                ));
            }
        }
        Kind::Trunk => {
            body.add(Primitive::new("トランク枠", Geometry::Round, r, outline));
        }
        Kind::Lag | Kind::Team => {
            let face = label(13, true).with(&style);
            for m in marks {
                let r = Frame::from(m.area);
                if let Some(at) = m.leader {
                    body.add(Primitive::line(
                        "引き出し線",
                        xy(at),
                        r.mid(),
                        &stroke(color, 1),
                    ));
                }
                let tag = if marks.len() == 1 {
                    outline.dashed.get_or_insert(true);
                    outline.fill = Some("none".into());
                    body.add(Primitive::new(
                        "リンクグループ",
                        Geometry::Round,
                        r,
                        outline.clone(),
                    ));
                    let w = (text_width(&name, face.size.unwrap_or(13)) + 10.).min(r.w - 4.);
                    let h = bundles::label_height(&name, face.size.unwrap_or(13)).min(r.h - 4.);
                    let tag = frame(r.mid().0 - w / 2., r.mid().1 - h / 2., w, h);
                    body.add(Primitive::new(
                        "ラベル背景",
                        Geometry::Box,
                        tag,
                        fill("#FFFFFF"),
                    ));
                    tag
                } else {
                    outline.fill = Some("#FFFFFF".into());
                    body.add(Primitive::new(
                        "リンクグループ",
                        Geometry::Box,
                        r,
                        outline.clone(),
                    ));
                    r
                };
                text(&mut body, tag, &name, &face);
            }
        }
        Kind::Line | Kind::Arrow => {
            let (a, b) = s.line_points();
            let mut p = Primitive::line("線", xy(a), xy(b), &outline);
            let [start, end] = style.markers(s.kind == Kind::Arrow);
            p.style.start_marker = (start.kind != MarkerKind::None).then_some(start);
            p.style.end_marker = (end.kind != MarkerKind::None).then_some(end);
            body.add(p);
            text(&mut body, r, &name, &face);
        }
        _ => {
            if s.kind != Kind::Text || style.fill.is_some() {
                let geom = match s.kind {
                    Kind::RoundRect => Geometry::Round,
                    Kind::Ellipse => Geometry::Oval,
                    Kind::AutoShape => Geometry::AutoShape(s.auto_shape.expect("validated preset")),
                    _ => Geometry::Box,
                };
                if s.kind == Kind::Text {
                    outline.stroke = Some("none".into());
                }
                outline.fill.get_or_insert("#FFFFFF".into());
                body.add(Primitive::new(
                    s.auto_shape.map_or("図形", AutoShape::name),
                    geom,
                    r,
                    outline,
                ));
            }
            text(
                &mut body,
                s.auto_shape.map_or(r, |auto| auto.text_box(r)),
                &name,
                &face,
            );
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
impl Relation {
    pub fn line_style(self, mut style: Style) -> Style {
        let stroke_color = match self {
            Relation::Physical => LINK_COLOR,
            Relation::Network => NETWORK_COLOR,
            Relation::Storage => "#7D4598",
        };
        style.stroke.get_or_insert_with(|| stroke_color.into());
        style.width.get_or_insert(2);
        if self != Relation::Physical {
            style.dashed.get_or_insert(self == Relation::Storage);
        }
        style
    }

    pub(crate) fn wire_style(self, base: Style, trunk: bool) -> Style {
        let mut style = self.line_style(base);
        if trunk {
            style.width = Some(style.width.unwrap_or(2).max(4));
            style.dashed = Some(false);
        }
        style
    }
}
impl Link {
    pub fn display_style(&self, doc: &Document) -> Style {
        let base = doc.style(self.diagram_preset(doc), &self.style);
        self.relation.wire_style(base, self.is_trunk())
    }
}
pub fn link(doc: &Document, l: &Link) -> Item {
    let p = &l.route.points;
    let anchor = xy(p[0]);
    let mut item = Item::new(
        l.id,
        if l.name.is_empty() { "接続" } else { &l.name },
        frame(anchor.0, anchor.1, 0., 0.),
    );
    item.group = false;
    item.unresolved = l.route.unresolved;
    if l.is_trunk() {
        item.description = Some(if l.trunk.is_empty() {
            "トランク　許可 VLAN は未指定".into()
        } else {
            format!("トランク　許可ネットワーク  {}", trunk_members(doc, l))
        });
    }
    let style = l.display_style(doc);
    item.polyline(p, &style);
    if l.route.unresolved {
        for part in &mut item.parts {
            part.unresolved_route = Some(l.id);
        }
    }
    let [start, end] = style.markers(l.arrow);
    if let Some(first) = item.parts.first_mut()
        && start.kind != MarkerKind::None
    {
        first.style.start_marker = Some(start);
    }
    if let Some(last) = item.parts.last_mut()
        && end.kind != MarkerKind::None
    {
        last.style.end_marker = Some(end);
    }
    item
}
pub fn breakout(doc: &Document, b: &Breakout) -> Item {
    let (x, y) = xy(b.junction);
    let mut item = Item::new(b.id, "ブレークアウト", frame(x, y, 0., 0.));
    let (input, style) = b.display_styles(doc);
    item.polyline(&b.input.route.points, &input);
    for p in &mut item.parts {
        p.name = "分岐元".into();
        p.unresolved_route = b.input.route.unresolved.then_some(b.input.id);
    }
    for (index, leg) in b.outputs.iter().enumerate() {
        let first = item.parts.len();
        item.polyline(&leg.route.points, &style);
        for p in &mut item.parts[first..] {
            p.name = format!("分岐先 {}", index + 1);
            p.unresolved_route = leg.route.unresolved.then_some(leg.id);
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
        let base = doc.style(b.preset, &b.style);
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
