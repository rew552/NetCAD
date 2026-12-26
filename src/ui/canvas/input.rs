use super::*;
use eg::{CursorIcon, PointerButton};

// A button release and a modifier key-up may arrive in one redraw.
fn pointer_modifiers(i: &eg::InputState) -> eg::Modifiers {
    i.events
        .iter()
        .rev()
        .find_map(|event| match event {
            eg::Event::PointerButton {
                button: PointerButton::Primary,
                pressed: false,
                modifiers,
                ..
            } => Some(*modifiers),
            _ => None,
        })
        .unwrap_or(i.modifiers)
}

pub(super) fn drag_delta(at: Point, to: Point, mods: eg::Modifiers) -> Point {
    let d = to.delta(at);
    if !mods.shift {
        d
    } else if d.x.abs() >= d.y.abs() {
        pt(d.x, 0)
    } else {
        pt(0, d.y)
    }
}

impl App {
    fn fill_at(&self, m: Map, p: Pos2) -> Option<Rect> {
        let r = self.selection.range()?;
        (self.header.is_none() && m.point(r.end()).distance(p) < 5_f32.min(m.step() * 0.45))
            .then_some(r)
    }
    fn hit(&self, m: Map, scene: &Scene, p: Pos2) -> Hit {
        m.hit(self.sheet(), scene, self.selection.ids(), p)
    }
    // Use the same snapped origin for the cursor, the dot and the actual drag.
    pub(super) fn drag_connection(
        &self,
        m: Map,
        hit: Hit,
        pos: Pos2,
        mods: eg::Modifiers,
    ) -> Option<Endpoint> {
        if !mods.alt && self.fill_at(m, pos).is_some() {
            return None;
        }
        match hit {
            Hit::Port(shape, port) if !mods.alt => Some(Endpoint::Port { shape, port }),
            Hit::Object(id) if !(mods.ctrl || mods.command || mods.shift) => {
                let shape = self.sheet().shape(id).ok()?;
                if !shape.kind.connectable()
                    || (shape.is_lan_line() && self.selection.ids().contains(&id))
                {
                    return None;
                }
                let anchor = shape.anchor_at(m.snap(pos));
                (m.endpoint(self.sheet(), &anchor)?.distance(pos) <= 5.).then_some(anchor)
            }
            _ => None,
        }
    }
    fn header_at(&self, m: Map, p: Pos2) -> Option<(Axis, i32)> {
        if p.y < m.zone.top() {
            Some((Axis::Column, m.cell(p).x))
        } else if p.x < m.zone.left() {
            Some((Axis::Row, m.cell(p).y))
        } else {
            None
        }
    }
    pub(super) fn pointer(&mut self, ui: &Ui, r: &eg::Response, m: Map, scene: &Scene, pos: Pos2) {
        let release = self
            .view
            .primary
            .release_from(r)
            .filter(|(p, _)| m.zone.contains(*p));
        // A rapid drag can begin and end within the same redraw. Treat a
        // corner handle, a port, and the drawing tools consistently.
        let pos = release.map_or(pos, |(_, end)| end);
        let mods = ui.input(pointer_modifiers);
        let copy = mods.ctrl || mods.command;
        let drag_start = if r.drag_started() && !r.drag_started_by(PointerButton::Secondary) {
            Some(release.map_or_else(
                || ui.input(|i| i.pointer.press_origin().unwrap_or(pos)),
                |(start, _)| start,
            ))
        } else if self.view.drag.is_none()
            && r.hovered()
            && m.zone.contains(pos)
            && !ui.input(|i| i.pointer.any_click() || i.modifiers.alt)
        {
            release
                .map(|(start, _)| start)
                .filter(|&start| start != pos)
        } else {
            None
        };
        if r.clicked() || drag_start.is_some() || r.secondary_clicked() {
            self.focus = Focus::Canvas;
            self.end_mode = false;
        }
        if r.hovered() && m.zone.contains(pos) {
            let icon = match self.tool {
                Tool::Pan => CursorIcon::Grab,
                Tool::Link(_)
                    if self.view.wire.is_none()
                        && m.wire_handle(self.sheet(), scene, pos, self.single())
                            .is_some() =>
                {
                    CursorIcon::Grab
                }
                Tool::Select if self.fill_at(m, pos).is_some() => {
                    r.clone()
                        .on_hover_text("下または右へドラッグして範囲を繰り返す");
                    CursorIcon::Crosshair
                }
                Tool::Select => match self.hit(m, scene, pos) {
                    Hit::Cell => CursorIcon::Default,
                    hit if self.drag_connection(m, hit, pos, mods).is_some() => {
                        if self.view.drag.is_none() {
                            r.clone().on_hover_text(if matches!(hit, Hit::Port(..)) {
                                "ドラッグで配線　クリックでポートを編集"
                            } else {
                                "ドラッグして接続"
                            });
                        }
                        CursorIcon::Crosshair
                    }
                    Hit::Port(..) if mods.alt => CursorIcon::Move,
                    Hit::Resize(id) => {
                        let above = self.sheet().shape(id).is_ok_and(|s| s.heading_bottom);
                        if self.sheet().shape(id).is_ok_and(|s| s.container) {
                            r.clone().on_hover_text(
                                "見出しを越えてドラッグすると内部の配置が上下に切り替わります",
                            );
                        }
                        if above {
                            CursorIcon::ResizeNeSw
                        } else {
                            CursorIcon::ResizeNwSe
                        }
                    }
                    Hit::Object(_) | Hit::Segment(..) | Hit::Bend(..) | Hit::Junction(_)
                        if copy =>
                    {
                        CursorIcon::Copy
                    }
                    Hit::End(id, _) if self.sheet().shape(id).is_ok_and(Shape::is_lan_line) => {
                        if self.sheet().shape(id).unwrap().vertical {
                            CursorIcon::ResizeVertical
                        } else {
                            CursorIcon::ResizeHorizontal
                        }
                    }
                    Hit::Object(_) => CursorIcon::Move,
                    Hit::Segment(_, _) | Hit::Bend(_, _) | Hit::Junction(_) => CursorIcon::Grab,
                    _ => CursorIcon::Crosshair,
                },
                _ => CursorIcon::Crosshair,
            };
            ui.ctx().set_cursor_icon(icon);
        }
        if r.secondary_clicked() {
            if let Some((axis, n)) = self.header_at(m, pos) {
                if self.header != Some(axis)
                    || self
                        .selection
                        .range()
                        .is_none_or(|r| !r.contains(m.cell(pos)))
                {
                    self.header(axis, n, n);
                }
            } else {
                let hit = self.hit(m, scene, pos);
                if let Some(id) = hit.id() {
                    let target_port = if let Hit::Port(_, p) = hit {
                        Some(p)
                    } else {
                        None
                    };
                    if !self.selection.ids().contains(&id)
                        || (self.single() == Some(id) && self.port != target_port)
                    {
                        self.select_object(id, target_port, false);
                    }
                } else if self
                    .selection
                    .range()
                    .is_none_or(|range| !range.contains(m.cell(pos)))
                {
                    self.cell(m.cell(pos), false);
                }
            }
        }
        if r.clicked() || r.double_clicked() {
            if let Some((axis, n)) = self.header_at(m, pos) {
                self.header(axis, n, n);
                return;
            }
            if !m.zone.contains(pos) {
                return;
            }
            let hit = self.hit(m, scene, pos);
            match self.tool {
                Tool::Pan => {}
                Tool::Select => {
                    let before = self.target();
                    if let Some(id) = hit.id() {
                        let port = if let Hit::Port(_, p) = hit {
                            Some(p)
                        } else {
                            None
                        };
                        self.select_object(id, port, mods.command || mods.ctrl || mods.shift);
                    } else {
                        self.cell(m.cell(pos), mods.shift || self.extending);
                    }
                    if r.double_clicked() && before == self.target() && !self.extending {
                        self.begin_text(None);
                    }
                }
                Tool::Link(mode) => {
                    let end = m.target(self.sheet(), scene, pos);
                    if let Some(start) = self.view.wire.take() {
                        self.connect(start, end, mode);
                    } else {
                        self.view.wire = Some(end);
                    }
                }
                tool => self.place(tool, m.snap(pos), None),
            }
        }
        if let Some(start) = drag_start {
            let drag = if self.tool == Tool::Pan || r.drag_started_by(PointerButton::Middle) {
                Gesture::Pan {
                    offset: self.view.offset,
                    origin: start,
                }
            } else if let Some((axis, n)) = self.header_at(m, start) {
                Gesture::Header(axis, n)
            } else {
                self.start_drag(m, scene, start, mods)
            };
            self.view.drag = Some(drag);
        }
        if let Some(op) = self.view.drag.clone() {
            match op {
                Gesture::Move(_) => {
                    ui.ctx().set_cursor_icon(if copy {
                        CursorIcon::Copy
                    } else {
                        CursorIcon::Move
                    });
                }
                Gesture::Range => self.cell(m.cell(pos), true),
                Gesture::Header(axis, start) => self.header(
                    axis,
                    start,
                    if axis == Axis::Row {
                        m.cell(pos).y
                    } else {
                        m.cell(pos).x
                    },
                ),
                Gesture::Pan { offset, origin } => {
                    self.view.offset = offset - (pos - origin) / m.zoom;
                    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                }
                _ => {}
            }
            if r.drag_stopped() || ui.input(|i| i.pointer.any_released()) {
                self.view.drag = None;
                self.finish_drag(op, m, scene, pos, mods);
            }
        }
    }
    fn start_drag(&mut self, m: Map, scene: &Scene, start: Pos2, mods: eg::Modifiers) -> Gesture {
        if self.tool == Tool::Select
            && !mods.alt
            && let Some(r) = self.fill_at(m, start)
        {
            return Gesture::Fill(r);
        }
        let hit = match self.hit(m, scene, start) {
            Hit::Segment(id, _) | Hit::Bend(id, _) | Hit::Junction(id)
                if mods.command || mods.ctrl =>
            {
                Hit::Object(id)
            }
            hit => hit,
        };
        let at = m.snap(start);
        if self.tool == Tool::Select
            && let Some(origin) = self.drag_connection(m, hit, start, mods)
        {
            return Gesture::Wire(origin, PathMode::Orthogonal);
        }
        match self.tool {
            Tool::Link(mode) => {
                if let Some(origin) = self.view.wire.take() {
                    return Gesture::Wire(origin, mode);
                }
                if let Some(handle) = m.wire_handle(self.sheet(), scene, start, self.single()) {
                    if let Some(id) = handle.id() {
                        self.objects(vec![id], None);
                    }
                    return Gesture::Handle(handle, at);
                }
                let end = m.target(self.sheet(), scene, start);
                if end.tap_link().is_some_and(|id| self.sheet().locked(id)) {
                    self.warn("経路はロック中です。クリックでこの線に接続できます。");
                    return Gesture::Blocked;
                }
                Gesture::Wire(end, mode)
            }
            Tool::Select => match hit {
                Hit::Cell if mods.alt => Gesture::Marquee(start),
                Hit::Cell => {
                    self.cell(m.cell(start), mods.shift);
                    Gesture::Range
                }
                Hit::Port(id, p) => Gesture::Port(id, p),
                Hit::Object(id) => {
                    if !self.selection.ids().contains(&id) {
                        self.select_object(id, None, false);
                    }
                    if self.single() == Some(id)
                        && let Ok(s) = self.sheet().shape(id)
                        && s.kind.is_bundle()
                        && let Some(frame) =
                            scene.items.iter().find(|i| i.id == id).and_then(|i| {
                                i.bundle_frames().find(|f| m.rect(*f).contains(start))
                            })
                    {
                        let origin = m.snap(m.rect(frame).min);
                        return Gesture::Move(at.delta(origin.delta(s.bounds.origin())));
                    }
                    Gesture::Move(at)
                }
                Hit::Segment(id, _) | Hit::Bend(id, _) => {
                    if !self.selection.ids().contains(&id) {
                        self.objects(vec![id], None);
                    }
                    Gesture::Handle(hit, at)
                }
                _ => Gesture::Handle(hit, at),
            },
            tool => Gesture::Draw(tool, at),
        }
    }
    fn finish_drag(
        &mut self,
        drag: Gesture,
        m: Map,
        scene: &Scene,
        pos: Pos2,
        mods: eg::Modifiers,
    ) {
        let to = m.snap(pos);
        match drag {
            Gesture::Blocked | Gesture::Range | Gesture::Header(..) | Gesture::Pan { .. } => {}
            Gesture::Fill(r) => {
                if let Some((axis, count, area)) = fill_target(r, to) {
                    let cmd = Command::Repeat {
                        selection: Selection::cells(r),
                        axis,
                        count,
                        gap: 0,
                        number: false,
                    };
                    if self.exec(cmd) {
                        self.remember(Repeatable::Repeat(axis, count, 0, false));
                        self.cell(r.origin(), false);
                        self.cell(area.last(), true);
                    }
                }
            }
            Gesture::Draw(tool, at) => self.place(tool, at, Some(to)),
            Gesture::Wire(start, mode) => {
                let port_drag = self.tool == Tool::Select && start.port_id().is_some();
                self.connect_gesture(start, m.target(self.sheet(), scene, pos), mode, port_drag)
            }
            Gesture::Move(at) => {
                let delta = drag_delta(at, to, mods);
                if mods.ctrl || mods.command {
                    self.drag_copy(delta)
                } else {
                    self.move_selection(delta)
                }
            }
            Gesture::Marquee(start) => {
                let r = eg::Rect::from_two_pos(start, pos);
                let ids = scene
                    .items
                    .iter()
                    .filter(|item| {
                        r.contains_rect(m.rect(item.bounds)) && !self.sheet().locked(item.id)
                    })
                    .map(|item| item.id)
                    .collect();
                self.objects(ids, None)
            }
            Gesture::Port(id, p) => self.reorder_port(id, p, to),
            Gesture::Handle(hit, at) => {
                let target = m.target_excluding(self.sheet(), scene, pos, hit.id());
                if let Some(cmd) = self.handle_command(hit, at, to, target) {
                    let corner = match &cmd {
                        Command::UpdateShape { shape } if shape.container => {
                            Some(m.point(shape.resize_handle()))
                        }
                        _ => None,
                    };
                    if self.exec(cmd)
                        && let Some(p) = corner
                    {
                        // A snapped corner can be just under a column or row heading.
                        // Scroll only enough to expose the return handle.
                        let inside = m.zone.shrink(6.);
                        if inside.is_positive() && m.zone.expand(m.step()).contains(p) {
                            self.view.offset += (p - p.clamp(inside.min, inside.max)) / m.zoom;
                        }
                    }
                }
            }
        }
    }
    fn reorder_port(&mut self, id: Id, p: Id, to: Point) {
        let Ok(s) = self.sheet().shape(id) else {
            return;
        };
        let Endpoint::Anchor { side, .. } = s.anchor_at(to) else {
            return;
        };
        let mut ports = s.ports.clone();
        let Some(i) = ports.iter().position(|x| x.id == p) else {
            return;
        };
        let mut port = ports.remove(i);
        port.side = side;
        let slot = if side.horizontal() {
            to.x - s.bounds.x
        } else {
            to.y - s.center_box().y
        };
        let idx = ports
            .iter()
            .enumerate()
            .filter(|(_, x)| x.side == side)
            .nth((slot.max(0) / 2) as usize)
            .map_or(ports.len(), |(i, _)| i);
        ports.insert(idx, port);
        if self.exec(Command::SetPorts {
            shape: id,
            ports,
            confirm: false,
        }) {
            self.objects(vec![id], Some(p));
        }
    }
}

impl App {
    pub(super) fn resized_container(&self, s: &Shape, to: Point) -> Shape {
        self.sheet().resize_container(
            s,
            to,
            s.preset.and_then(|id| self.edit().doc().preset(id).ok()),
        )
    }

    pub(super) fn handle_command(
        &self,
        hit: Hit,
        at: Point,
        to: Point,
        target: Endpoint,
    ) -> Option<Command> {
        let sheet = self.sheet();
        let op = match hit {
            Hit::Resize(id) => {
                let Ok(s) = sheet.shape(id) else { return None };
                if s.container {
                    Command::UpdateShape {
                        shape: self.resized_container(s, to),
                    }
                } else {
                    let r = s.bounds;
                    Command::Resize {
                        id,
                        bounds: rect(r.x, r.y, (to.x - r.x).max(1), (to.y - r.y).max(1)),
                    }
                }
            }
            Hit::End(id, start) => {
                if let Ok(mut shape) = sheet.shape(id).cloned() {
                    if shape.is_lan_line() {
                        let bounds = lan_bounds(&shape, start, to);
                        return (shape.bounds != bounds).then_some(Command::Resize { id, bounds });
                    }
                    let (a, b) = shape.line_points();
                    if start {
                        shape.set_line(to, b)
                    } else {
                        shape.set_line(a, to)
                    }
                    Command::UpdateShape { shape }
                } else {
                    let Ok(mut link) = sheet.link(id).cloned() else {
                        return None;
                    };
                    if start {
                        link.start = target
                    } else {
                        link.end = target
                    }
                    Command::UpdateLink { link }
                }
            }
            Hit::Bend(id, i) | Hit::Segment(id, i) => {
                let Ok(link) = sheet.link(id) else {
                    return None;
                };
                let p = &link.route.points;
                if matches!(hit, Hit::Segment(..)) && p.len() == 2 {
                    let mut delta = to.delta(at);
                    // Ignore small motion along the line. Free ends can move in
                    // both axes, but an attached end must stay on its own face.
                    for end in [&link.start, &link.end] {
                        if let Endpoint::Anchor { side, .. } = end {
                            if side.horizontal() {
                                delta.y = 0;
                            } else {
                                delta.x = 0;
                            }
                        }
                    }
                    if delta != Point::default() && sheet.sliding_ends(link, delta).is_some() {
                        return Some(Command::Move {
                            ids: vec![id],
                            delta,
                        });
                    }
                }
                if link.mode == PathMode::Straight && p[0].x != p[1].x && p[0].y != p[1].y {
                    return Some(Command::SetPath {
                        id,
                        mode: PathMode::Orthogonal,
                        via: vec![to],
                    });
                }
                if matches!(hit, Hit::Segment(..))
                    && (p[i].x == p[i + 1].x && to.x == p[i].x
                        || p[i].y == p[i + 1].y && to.y == p[i].y)
                {
                    return None;
                }
                let mut via = vec![];
                // Preserve earlier manual constraints in path order. Do not pin auto-generated corners.
                for (j, &v) in p.iter().enumerate() {
                    if j < i || j > i + usize::from(matches!(hit, Hit::Segment(..))) {
                        if link.route.via.contains(&v) {
                            via.push(v);
                        }
                    } else if matches!(hit, Hit::Bend(..)) {
                        via.push(to);
                    } else {
                        // Keep the one-cell exit from an attached device. A waypoint
                        // directly over the port folds the cable back over itself.
                        let end = if j == 0 {
                            Some(&link.start)
                        } else if j + 1 == p.len() {
                            Some(&link.end)
                        } else {
                            None
                        };
                        let tip = end
                            .and_then(|e| sheet.resolve(e).ok()?.1)
                            .map(|side| v.shifted(side.normal()))
                            .filter(|p| p.inside())
                            .unwrap_or(v);
                        if p[i].x == p[i + 1].x {
                            via.push(pt(to.x, tip.y));
                        } else {
                            via.push(pt(tip.x, to.y));
                        }
                    }
                }
                via.dedup();
                Command::SetPath {
                    id,
                    mode: PathMode::Orthogonal,
                    via,
                }
            }
            Hit::Junction(id) | Hit::Branch(id, _) => {
                let Ok(mut cable) = sheet.cable(id).cloned() else {
                    return None;
                };
                if let Hit::Branch(_, branch) = hit {
                    if let Some(leg) = cable.ends_mut().find(|l| l.id == branch) {
                        leg.end = target;
                    }
                } else {
                    cable.junction = to;
                }
                Command::UpdateBreakout {
                    cable,
                    confirm: false,
                }
            }
            _ => return None,
        };
        (to != at || matches!(hit, Hit::Branch(..) | Hit::End(..))).then_some(op)
    }
}
