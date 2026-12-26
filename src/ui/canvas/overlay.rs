use super::*;
use actions::bounds;
use eg::{Align2, FontId, Painter, Stroke, StrokeKind};
const GRID: Color = Color::from_rgb(230, 237, 243);
const TARGET: Color = Color::from_rgb(6, 132, 136);
fn handle(p: &Painter, pos: Pos2, color: Color) {
    p.rect(
        eg::Rect::from_center_size(pos, vec2(8., 8.)),
        1.,
        Color::WHITE,
        (1.5, color),
        StrokeKind::Middle,
    );
}
fn end_handle(p: &Painter, pos: Pos2, color: Color, marker: LineMarker, zoom: f32, width: u8) {
    if marker.kind == MarkerKind::None {
        handle(p, pos, color);
        return;
    }
    let diameter = if marker.kind == MarkerKind::Circle {
        (marker.extent(width) * zoom + 4.).clamp(10., 24.)
    } else {
        10.
    };
    p.rect_stroke(
        eg::Rect::from_center_size(pos, Vec2::splat(diameter)),
        2.,
        (1.5, color),
        StrokeKind::Outside,
    );
}
fn outline(p: &Painter, r: eg::Rect, color: Color) {
    p.rect_stroke(r, 1., (1.7, color), StrokeKind::Middle);
}

impl App {
    pub(super) fn highlight(&self, m: Map, r: Rect) -> eg::Rect {
        let mut rect = m.rect(r.into());
        if self.header == Some(Axis::Row) {
            rect.set_right(m.zone.right());
        }
        if self.header == Some(Axis::Column) {
            rect.set_bottom(m.zone.bottom());
        }
        rect
    }
    pub(super) fn grid(&self, p: &Painter, whole: eg::Rect, m: Map) {
        p.rect_filled(whole, 0., PAPER);
        let zone = m.zone;
        p.rect_filled(zone, 0., Color::WHITE);
        let (a, b) = (m.cell(zone.min), m.cell(zone.max));
        let top = p.with_clip_rect(eg::Rect::from_min_max(
            pos2(zone.left(), whole.top()),
            zone.right_top(),
        ));
        let left = p.with_clip_rect(eg::Rect::from_min_max(
            pos2(whole.left(), zone.top()),
            zone.left_bottom(),
        ));
        let grid = p.with_clip_rect(zone);
        let range = self.selection.range();
        let step = m.step();
        // A constant stride across the viewport avoids a collision at Z/AA
        // and ZZ/AAA. Keep the active cell visible in the sparse headings.
        let letters = column_name(b.x).len();
        let width = |size| {
            top.layout_no_wrap("W".repeat(letters), FontId::proportional(size), MUTED)
                .size()
                .x
        };
        let size = if step >= U && letters <= 2 && width(11.) + 2. > step {
            10.
        } else {
            11.
        };
        let font = FontId::proportional(size);
        let columns = ((width(size) + 2.) / step).ceil().max(1.) as i32;
        let rows = (18. / step).ceil().max(1.) as i32;
        let visible = |n: i32, stride: i32, current: i32, selected: bool| {
            (selected && n == current)
                || (n % stride == 0 && (!selected || (current - n).abs() >= stride))
        };
        let column_active = range.is_some()
            && self.header != Some(Axis::Row)
            && (a.x..=b.x).contains(&self.active.x);
        let row_active = range.is_some()
            && self.header != Some(Axis::Column)
            && (a.y..=b.y).contains(&self.active.y);
        // Paint the entire selection first. At low zoom, its label may span
        // more than one cell and must not be covered by the next fill.
        if let Some(r) = range {
            let selected = m.rect(r.into());
            if self.header != Some(Axis::Row) {
                top.rect_filled(
                    eg::Rect::from_x_y_ranges(selected.x_range(), whole.top()..=zone.top()),
                    0.,
                    ACTIVE,
                );
            }
            if self.header != Some(Axis::Column) {
                left.rect_filled(
                    eg::Rect::from_x_y_ranges(whole.left()..=zone.left(), selected.y_range()),
                    0.,
                    ACTIVE,
                );
            }
        }
        for x in a.x..=b.x {
            let pos = m.point(pt(x, 0)).x;
            let hot = range.is_some_and(|r| (r.x..r.right()).contains(&x))
                && self.header != Some(Axis::Row);
            let r = eg::Rect::from_min_size(pos2(pos, whole.top()), vec2(step, TOP));
            let tick = if columns == 1 {
                r.top()
            } else {
                r.bottom() - 4.
            };
            top.vline(pos, tick..=r.bottom(), (1., LINE));
            if visible(x, columns, self.active.x, column_active) {
                let color = if hot { ACCENT } else { MUTED };
                let label = top.layout_no_wrap(column_name(x), font.clone(), color);
                let mut at = r.center() - label.size() * 0.5;
                if hot && self.active.x == x && zone.width() >= label.size().x {
                    at.x = at.x.clamp(zone.left(), zone.right() - label.size().x);
                }
                top.galley(at, label, color);
            }
            if self.prefs.grid {
                grid.vline(pos, zone.y_range(), (1., GRID));
            }
        }
        for y in a.y..=b.y {
            let pos = m.point(pt(0, y)).y;
            let hot = range.is_some_and(|r| (r.y..r.bottom()).contains(&y))
                && self.header != Some(Axis::Column);
            let r = eg::Rect::from_min_size(pos2(whole.left(), pos), vec2(LEFT, step));
            let tick = if rows == 1 { r.left() } else { r.right() - 4. };
            left.hline(tick..=r.right(), pos, (1., LINE));
            if visible(y, rows, self.active.y, row_active) {
                let mut center = r.center();
                if hot && self.active.y == y && zone.height() >= 16. {
                    center.y = center.y.clamp(zone.top() + 8., zone.bottom() - 8.);
                }
                left.text(
                    center,
                    Align2::CENTER_CENTER,
                    (y + 1).to_string(),
                    FontId::proportional(if y >= 999_999 {
                        8.
                    } else if y >= 99_999 {
                        9.5
                    } else {
                        11.
                    }),
                    if hot { ACCENT } else { MUTED },
                );
            }
            if self.prefs.grid {
                grid.hline(zone.x_range(), pos, (1., GRID));
            }
        }
        // Merged cells have only an outside border.
        if self.prefs.grid {
            for &r in &self.sheet().merges {
                let area = m.rect(r.into());
                if zone.intersects(area) {
                    grid.rect_filled(area.shrink(0.6), 0., Color::WHITE);
                }
            }
        }
        p.hline(whole.x_range(), zone.top(), (1., LINE));
        p.vline(zone.left(), whole.y_range(), (1., LINE));
        let corner = zone.min - vec2(5., 5.);
        p.add(eg::Shape::convex_polygon(
            vec![corner, corner - vec2(9., 0.), corner - vec2(0., 9.)],
            LINE,
            Stroke::NONE,
        ));
    }
    pub(super) fn wire_highlight(
        &self,
        p: &Painter,
        m: Map,
        item: &render::Item,
        hover: Hit,
        members: &[Id],
        adding: Option<Id>,
    ) {
        let chosen = self.selection.ids().contains(&item.id);
        if !(chosen
            || adding == Some(item.id)
            || hover.id() == Some(item.id)
            || members.contains(&item.id))
            || self.sheet().shape(item.id).is_ok()
        {
            return;
        }
        let color = if self.sheet().locked(item.id) {
            AMBER
        } else if chosen {
            BLUE
        } else {
            TARGET
        };
        for part in &item.parts {
            if let Geometry::Line { a, b, .. } = part.geom {
                p.line_segment(
                    [m.xy(a.0, a.1), m.xy(b.0, b.1)],
                    Stroke::new(6.0_f32, color.gamma_multiply(0.28)),
                );
            }
        }
    }
    pub(super) fn overlay(
        &self,
        p: &Painter,
        m: Map,
        scene: &Scene,
        pos: Option<Pos2>,
        hover: Hit,
    ) {
        let s = self
            .edit()
            .wire_preview()
            .map(|(_, doc)| &doc.sheets[self.index()])
            .unwrap_or_else(|| self.sheet());
        let ids = self.selection.ids();
        if let Some(range) = self.selection.range() {
            let r = self.highlight(m, range);
            outline(p, r.shrink(0.65), ACCENT);
            let active = s.cell_rect(self.active);
            if active != range && range.contains(self.active) {
                p.rect_stroke(
                    m.rect(active.into()).shrink(1.),
                    0.,
                    (1., ACCENT),
                    StrokeKind::Inside,
                );
            }
            if self.header.is_none() {
                p.rect_filled(
                    eg::Rect::from_center_size(r.max, Vec2::splat(5.)),
                    0.,
                    ACCENT,
                );
            }
        }
        if let Some(clip) = &self.clip
            && clip.source == s.id
        {
            let stroke = Stroke::new(1.5_f32, if clip.cut { AMBER } else { ACCENT });
            let src = &clip.data.content;
            if clip.data.with_cells || src.shapes.iter().any(|s| !s.kind.is_bundle()) {
                dashed_box(p, m.rect(clip.data.area.into()).expand(1.), stroke);
            } else {
                // The bounds of a single cable look like a second route.
                // Mark the copied endpoints, leaving the wire labels clear.
                let mark = |at: &Point| {
                    p.circle_stroke(m.point(*at), 7., stroke);
                };
                for l in &src.links {
                    if let [a, .., b] = l.route.points.as_slice() {
                        mark(a);
                        mark(b);
                    }
                }
                for b in &src.breakouts {
                    b.ends()
                        .filter_map(|leg| leg.route.points.first())
                        .for_each(mark);
                }
            }
        }
        let selected = self.single();
        let mods = p.ctx().input(|i| i.modifiers);
        let show_connections = self.tool == Tool::Select
            && self.view.drag.is_none()
            && self.view.drop.is_none()
            && self.view.inline.is_none()
            && self.dialog.is_none();
        let origin = pos
            .filter(|_| show_connections)
            .and_then(|at| self.drag_connection(m, hover, at, mods))
            .and_then(|end| m.endpoint(s, &end));
        for item in &scene.items {
            let chosen = ids.contains(&item.id);
            let hovered = hover.id() == Some(item.id) && self.view.inline.is_none();
            if !(chosen || hovered) {
                continue;
            }
            let color = if s.locked(item.id) {
                AMBER
            } else if chosen {
                BLUE
            } else {
                TARGET
            };
            if let Ok(shape) = s.shape(item.id) {
                if shape.is_lan_line() {
                    let (a, b) = shape.line_points();
                    let ends = [m.point(a), m.point(b)];
                    p.line_segment(ends, (7., color.gamma_multiply(0.25)));
                    if chosen && selected.is_some() && !shape.locked && self.tool == Tool::Select {
                        for point in ends {
                            handle(p, point, color);
                        }
                    }
                    continue;
                }
                if shape.kind.is_bundle() {
                    for area in item.bundle_frames() {
                        let r = m.rect(area);
                        if chosen {
                            outline(p, r.expand(2.), color);
                            if selected.is_some()
                                && !shape.locked
                                && shape.kind != Kind::Trunk
                                && area == Frame::from(shape.bounds)
                            {
                                handle(p, r.max, color);
                            }
                        } else {
                            p.rect_stroke(r.expand(1.), 1., (1., color), StrokeKind::Middle);
                        }
                    }
                    continue;
                }
                let r = m.rect(shape.bounds.into());
                if chosen {
                    outline(p, r.expand(2.), color);
                    if selected.is_some() && !shape.locked {
                        if matches!(shape.kind, Kind::Line | Kind::Arrow) {
                            let (a, b) = shape.line_points();
                            let style = shape.display_style(self.edit().doc());
                            for (at, marker) in [a, b]
                                .into_iter()
                                .zip(style.markers(shape.kind == Kind::Arrow))
                            {
                                end_handle(
                                    p,
                                    m.point(at),
                                    color,
                                    marker,
                                    m.zoom,
                                    style.width.unwrap_or(1),
                                );
                            }
                        } else {
                            handle(p, m.point(shape.resize_handle()), color);
                        }
                    }
                } else {
                    p.rect_stroke(r.expand(1.), 1., (1., color), StrokeKind::Middle);
                }
                if shape.kind.connectable() {
                    // Circles connect. Keep the square resize handle distinct,
                    // and don't advertise covered or inactive anchors.
                    if show_connections
                        && hovered
                        && origin.is_none()
                        && !(mods.ctrl || mods.command || mods.shift)
                    {
                        for &side in Side::ALL {
                            if shape.ports.iter().any(|port| port.side == side) {
                                continue;
                            }
                            let Ok((x, y)) =
                                render::anchor_xy(shape, side, side.length(shape.bounds) / 2)
                            else {
                                continue;
                            };
                            let at = m.xy(x, y);
                            if m.zone.contains(at)
                                && m.hit(s, scene, ids, at) == Hit::Object(item.id)
                                && self
                                    .drag_connection(m, Hit::Object(item.id), at, mods)
                                    .is_some()
                            {
                                p.circle(at, 4., Color::WHITE, (1.5, TARGET));
                            }
                        }
                    }
                    for port in shape.port_layout() {
                        if self.port == Some(port.id) || hover == Hit::Port(shape.id, port.id) {
                            let area = m.rect(port.bounds.into());
                            p.rect_filled(area, 1., Color::from_rgba_unmultiplied(6, 114, 116, 30));
                            outline(p, area, TARGET);
                        }
                    }
                }
            } else if chosen && selected.is_some() {
                if let Ok(l) = s.link(item.id) {
                    let pts = &l.route.points;
                    let style = l.display_style(self.edit().doc());
                    let ends = style.markers(l.arrow);
                    for (i, &at) in pts.iter().enumerate() {
                        let endpoint = if i == 0 {
                            Some(&l.start)
                        } else if i + 1 == pts.len() {
                            Some(&l.end)
                        } else {
                            None
                        };
                        let pos = endpoint
                            .and_then(|e| m.endpoint(s, e))
                            .unwrap_or_else(|| m.point(at));
                        if endpoint.is_some() {
                            let pos = m
                                .circle_handle(item, i == 0)
                                .map_or(pos, |(center, _)| center);
                            end_handle(
                                p,
                                pos,
                                color,
                                ends[usize::from(i != 0)],
                                m.zoom,
                                style.width.unwrap_or(2),
                            );
                        } else {
                            handle(p, pos, color);
                        }
                    }
                    for &at in &l.route.via {
                        p.circle_filled(m.point(at), 3., AMBER);
                    }
                } else if let Ok(b) = s.cable(item.id) {
                    handle(p, m.point(b.junction), color);
                    for leg in b.ends() {
                        if let Some(at) = m.endpoint(s, &leg.end) {
                            handle(p, at, color);
                        }
                    }
                }
            }
        }
        if let Some(at) = origin {
            p.circle(at, 5., Color::WHITE, (2., TARGET));
            p.circle_filled(at, 2.5, TARGET);
        }
        if let Some(pos) = pos {
            self.preview(p, m, scene, pos);
        }
    }
}

// Keep the destination visible while dragging, even beside a sheet edge.
fn connection_label(
    p: &Painter,
    m: Map,
    pos: Pos2,
    doc: &Document,
    sheet: &Sheet,
    link: &Link,
    preset: Option<String>,
) {
    let label = |endpoint| properties::links::endpoint_label(doc, sheet, endpoint);
    let caption = format!("{}   →   {}", label(&link.start), label(&link.end));
    wire_caption(p, m, pos, preset, caption);
}

pub(super) fn wire_caption(
    p: &Painter,
    m: Map,
    pos: Pos2,
    preset: Option<String>,
    mut caption: String,
) {
    if let Some(title) = preset {
        caption = format!("{title}　{caption}");
    }
    let mut job =
        eg::text::LayoutJob::simple_singleline(caption, FontId::proportional(12.), Color::WHITE);
    job.wrap.max_width = (m.zone.width() - 24.).clamp(40., 520.);
    job.wrap.max_rows = 2;
    let galley = p.layout_job(job);
    let size = galley.size() + vec2(18., 12.);
    let y = if pos.y + size.y + 21. < m.zone.bottom() {
        pos.y + 18.
    } else {
        pos.y - size.y - 18.
    };
    let at = pos2(pos.x + 10., y)
        .min(m.zone.max - size - Vec2::splat(3.))
        .max(m.zone.min + Vec2::splat(3.));
    p.rect_filled(eg::Rect::from_min_size(at, size), 5., INK);
    p.galley(at + vec2(9., 6.), galley, Color::WHITE);
}

impl App {
    pub(super) fn part_preview(&mut self, p: &Painter, map: Map, pos: Pos2) {
        let (id, at) = match self.view.drag {
            Some(Gesture::Draw(Tool::Part(id), a)) => (id, a),
            None if self.view.inline.is_none() && map.zone.contains(pos) => {
                let Tool::Part(id) = self.view.drop.unwrap_or(self.tool) else {
                    return;
                };
                (id, map.snap(pos))
            }
            _ => return,
        };
        let Some(part) = self.catalog.all.get(id) else {
            return;
        };
        if self
            .view
            .preview
            .as_ref()
            .is_none_or(|ghost| ghost.id != id)
        {
            let doc = part.document();
            let scene = render::render(&part.drawing, &doc);
            self.view.preview = Some(PartPreview {
                id,
                doc,
                scene,
                images: Default::default(),
            });
        }
        let ghost = self.view.preview.as_mut().unwrap();
        let mut painter = p.clone();
        painter.set_opacity(0.72);
        let delta = part.bounds().origin().delta(at);
        let map = Map::new(
            map.zone,
            map.offset + vec2(delta.x as f32, delta.y as f32) * U,
            map.zoom,
        );
        for item in &ghost.scene.items {
            if map.rect(item.bounds).intersects(p.clip_rect()) {
                for primitive in &item.parts {
                    paint::primitive(
                        &painter,
                        map,
                        primitive,
                        Some((&mut ghost.images, &ghost.doc)),
                    );
                }
            }
        }
    }

    pub(super) fn guide_command(
        &self,
        m: Map,
        scene: &Scene,
        pos: Pos2,
        mods: eg::Modifiers,
    ) -> Option<Command> {
        if self.dialog.is_some() || self.view.inline.is_some() {
            return None;
        }
        let wire = |start: &Endpoint, mode| {
            let drag = self.tool == Tool::Select && start.port_id().is_some();
            let end = m.target(self.sheet(), scene, pos);
            Command::AddLink {
                link: self.proposed_link(start.clone(), end, mode, drag),
            }
        };
        match &self.view.drag {
            Some(Gesture::Wire(start, mode)) => Some(wire(start, *mode)),
            Some(Gesture::Move(at)) if !mods.ctrl && !mods.command => {
                let id = self.single()?;
                if self.sheet().link(id).is_err()
                    && !self.sheet().shape(id).is_ok_and(|s| s.kind == Kind::Trunk)
                {
                    return None;
                }
                Some(Command::Move {
                    ids: vec![id],
                    delta: input::drag_delta(*at, m.snap(pos), mods),
                })
            }
            Some(Gesture::Handle(hit, at))
                if hit.id().is_some_and(|id| self.sheet().shape(id).is_err()) =>
            {
                let target = m.target_excluding(self.sheet(), scene, pos, hit.id());
                self.handle_command(*hit, *at, m.snap(pos), target)
            }
            None if m.zone.contains(pos) => {
                let Tool::Link(mode) = self.tool else {
                    return None;
                };
                Some(wire(self.view.wire.as_ref()?, mode))
            }
            _ => None,
        }
    }

    fn draw_wire_guide(&self, p: &Painter, m: Map, pos: Pos2, op: &Command, doc: &Document) {
        let s = &doc.sheets[self.index()];
        match op {
            Command::AddLink { link } | Command::UpdateLink { link } => {
                if let (Some(a), Some(b)) = (m.endpoint(s, &link.start), m.endpoint(s, &link.end)) {
                    handle(p, a, BLUE);
                    handle(p, b, TARGET);
                }
                let title = if matches!(op, Command::AddLink { .. }) {
                    self.wiring_title()
                } else {
                    None
                };
                connection_label(p, m, pos, doc, s, link, title);
            }
            Command::Move { ids, .. } => {
                if let Some(link) = ids.first().and_then(|id| s.link(*id).ok()) {
                    for end in [&link.start, &link.end] {
                        if let Some(at) = m.endpoint(s, end) {
                            handle(p, at, TARGET);
                        }
                    }
                }
            }
            Command::SetPath { .. } | Command::UpdateBreakout { .. } => {
                handle(p, m.point(m.snap(pos)), TARGET)
            }
            _ => {}
        }
    }

    fn preview(&self, p: &Painter, m: Map, scene: &Scene, pos: Pos2) {
        let s = self.sheet();
        let to = m.snap(pos);
        let pointer = m.point(to);
        let stroke = Stroke::new(1.6_f32, BLUE);
        let preview_line = |kind, a, b| {
            if kind == Kind::Arrow && a != b {
                p.arrow(a, b - a, stroke);
            } else {
                line(p, a, b, stroke, true);
            }
        };
        let preview_segment = |at, end| {
            let r = bounds(Tool::Draw(Kind::Segment), at, end);
            let a = m.point(r.origin());
            let b = m.point(if actions::vertical_lan(at, end) {
                pt(r.x, r.bottom())
            } else {
                pt(r.right(), r.y)
            });
            let preset = self
                .wire_definition()
                .filter(|p| p.category == Category::Network);
            let style = self.lib.wire.preview(preset, true);
            let color = rgb(style.stroke.as_deref().unwrap_or(render::EDGE));
            let width = f32::from(style.width.unwrap_or(4)) * m.zoom;
            line(
                p,
                a,
                b,
                Stroke::new(width, color),
                style.dashed.unwrap_or(false),
            );
            handle(p, a, color);
            handle(p, b, color);
        };
        let shadow = |r: eg::Rect| {
            p.rect_filled(r, 1., Color::from_rgba_unmultiplied(28, 119, 180, 24));
            dashed_box(p, r, stroke);
        };
        let preset = match &self.view.drag {
            Some(Gesture::Draw(t @ Tool::AutoShape(auto), at)) => {
                Some((*auto, bounds(*t, *at, Some(to))))
            }
            None if m.zone.contains(pos) && self.view.inline.is_none() => {
                match self.view.drop.unwrap_or(self.tool) {
                    t @ Tool::AutoShape(auto) => Some((auto, bounds(t, to, None))),
                    _ => None,
                }
            }
            _ => None,
        };
        if let Some((auto, r)) = preset {
            paint::preset(
                p,
                m.rect(r.into()),
                auto,
                Color::from_rgba_unmultiplied(28, 119, 180, 26),
                stroke,
                false,
            );
            return;
        }
        let legend = match &self.view.drag {
            Some(Gesture::Draw(Tool::Draw(Kind::Legend), at)) => {
                Some(self.planned_legend(*at, Some(to)))
            }
            None if self.tool == Tool::Draw(Kind::Legend) && m.zone.contains(pos) => {
                Some(self.planned_legend(to, None))
            }
            _ => None,
        };
        if let Some(legend) = legend {
            let mut painter = p.clone();
            painter.set_opacity(0.84);
            let item = render::legend_item(self.edit().doc(), &legend);
            for part in &item.parts {
                paint::primitive(&painter, m, part, None);
            }
            dashed_box(p, m.rect(item.bounds), stroke);
            return;
        }
        if let Some((op, doc)) = self.edit().wire_preview() {
            self.draw_wire_guide(p, m, pos, op, doc);
            return;
        }
        match &self.view.drag {
            Some(Gesture::Marquee(start)) => shadow(eg::Rect::from_two_pos(*start, pos)),
            Some(Gesture::Fill(r)) => {
                if let Some((axis, count, area)) = fill_target(*r, to) {
                    shadow(m.rect(area.into()));
                    let caption = format!(
                        "{}へ {} 回",
                        if axis == Axis::Row { "下" } else { "右" },
                        count
                    );
                    let badge = eg::Rect::from_min_size(pointer + vec2(10., 10.), vec2(95., 25.));
                    let badge = eg::Rect::from_min_size(
                        badge.min.min(m.zone.max - badge.size()).max(m.zone.min),
                        badge.size(),
                    );
                    p.rect_filled(badge, 4., INK);
                    p.text(
                        badge.center(),
                        Align2::CENTER_CENTER,
                        caption,
                        FontId::proportional(12.),
                        Color::WHITE,
                    );
                }
            }
            Some(Gesture::Move(a)) => {
                let mods = p.ctx().input(|i| i.modifiers);
                let delta = input::drag_delta(*a, to, mods);
                let d = m.point(a.shifted(delta)) - m.point(*a);
                for id in self.selection.ids() {
                    let path = |r: &Route| {
                        for pair in r.points.windows(2) {
                            line(p, m.point(pair[0]) + d, m.point(pair[1]) + d, stroke, true);
                        }
                    };
                    if let Ok(l) = s.link(*id) {
                        path(&l.route);
                    } else if let Ok(cable) = s.cable(*id) {
                        for leg in cable.ends() {
                            path(&leg.route);
                        }
                    } else if let Ok(shape) = s.shape(*id) {
                        if shape.kind == Kind::Trunk {
                            for lane in &shape.members {
                                if let Ok(l) = s.link(*lane) {
                                    path(&l.route);
                                }
                            }
                            shadow(m.rect(shape.bounds.into()).translate(d));
                        } else if shape.is_lan_line() {
                            let (a, b) = shape.line_points();
                            preview_line(shape.kind, m.point(a) + d, m.point(b) + d);
                        } else {
                            shadow(m.rect(shape.bounds.into()).translate(d));
                        }
                    }
                }
            }
            Some(Gesture::Draw(Tool::Draw(k @ (Kind::Arrow | Kind::Line)), a)) => {
                preview_line(*k, m.point(*a), pointer)
            }
            Some(Gesture::Draw(Tool::Draw(Kind::Segment), a)) => preview_segment(*a, Some(to)),
            Some(Gesture::Draw(Tool::Part(id), a)) => {
                if let Some(part) = self.catalog.all.get(*id) {
                    let r = part.bounds();
                    shadow(m.rect(rect(a.x, a.y, r.w, r.h).into()));
                }
            }
            Some(Gesture::Draw(t, a)) => shadow(m.rect(bounds(*t, *a, Some(to)).into())),
            Some(Gesture::Port(id, _)) => {
                if let Ok(shape) = s.shape(*id)
                    && let Ok((q, _)) = s.resolve(&shape.anchor_at(to))
                {
                    handle(p, m.point(q), TARGET);
                }
            }
            Some(Gesture::Handle(hit, _)) => match *hit {
                Hit::Resize(id) => {
                    if let Ok(shape) = s.shape(id) {
                        if shape.container {
                            let next = self.resized_container(shape, to);
                            shadow(m.rect(next.bounds.into()));
                            p.rect_filled(
                                m.rect(next.heading_box().into()),
                                0.,
                                BLUE.gamma_multiply(0.28),
                            );
                            handle(p, m.point(next.resize_handle()), BLUE);
                        } else {
                            shadow(eg::Rect::from_two_pos(
                                m.point(shape.bounds.origin()),
                                pointer,
                            ));
                        }
                    }
                }
                Hit::End(id, start) => {
                    if let Ok(shape) = s.shape(id) {
                        if shape.is_lan_line() {
                            let mut next = shape.clone();
                            next.bounds = lan_bounds(shape, start, to);
                            let (a, b) = next.line_points();
                            preview_line(shape.kind, m.point(a), m.point(b));
                            handle(p, m.point(if start { a } else { b }), BLUE);
                            return;
                        }
                        let (a, b) = shape.line_points();
                        if start {
                            preview_line(shape.kind, pointer, m.point(b));
                        } else {
                            preview_line(shape.kind, m.point(a), pointer);
                        }
                    }
                }
                _ => {}
            },
            None if m.zone.contains(pos) && self.view.inline.is_none() => {
                match self.view.drop.unwrap_or(self.tool) {
                    Tool::Draw(Kind::Segment) => preview_segment(to, None),
                    t @ Tool::Draw(k @ (Kind::Arrow | Kind::Line)) => {
                        let r = bounds(t, to, None);
                        preview_line(k, m.point(pt(r.x, r.bottom())), m.point(pt(r.right(), r.y)));
                    }
                    Tool::Part(id) => {
                        if let Some(part) = self.catalog.all.get(id) {
                            let r = part.bounds();
                            shadow(m.rect(rect(to.x, to.y, r.w, r.h).into()));
                        }
                    }
                    Tool::Draw(_) | Tool::Asset(_) => {
                        shadow(m.rect(bounds(self.view.drop.unwrap_or(self.tool), to, None).into()))
                    }
                    Tool::Cable => handle(p, pointer, BLUE),
                    Tool::Link(_) if self.view.wire.is_none() => {
                        let end = m.target(s, scene, pos);
                        if let Some(q) = m.endpoint(s, &end) {
                            handle(p, q, TARGET);
                        }
                        let title = self.wiring_title();
                        if matches!(
                            m.wire_handle(s, scene, pos, self.single()),
                            Some(Hit::End(..) | Hit::Branch(..))
                        ) && end.tap_link().is_none()
                        {
                            wire_caption(
                                p,
                                m,
                                pos,
                                title,
                                "クリックで新規　ドラッグでつなぎ替え".into(),
                            );
                        } else if let Some(id) = end.tap_link() {
                            let caption = if s.locked(id) {
                                "クリックで分岐　経路はロック中"
                            } else {
                                "クリックで分岐　ドラッグで経路調整"
                            };
                            wire_caption(p, m, pos, title, caption.into());
                        } else if let Some(title) = title {
                            wire_caption(p, m, pos, None, title);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}
