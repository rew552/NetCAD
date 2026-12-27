use super::*;
use eg::{CursorIcon, PointerButton};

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
    fn header_at(&self, m: Map, p: Pos2) -> Option<(Axis, i32)> {
        if p.y < m.zone.top() {
            Some((Axis::Column, m.cell(p).x))
        } else if p.x < m.zone.left() {
            Some((Axis::Row, m.cell(p).y))
        } else {
            None
        }
    }
    /// Returns true only when this gesture committed a selection or edit. A key
    /// arriving with the release must not edit through an unrelated widget.
    pub(super) fn pointer(
        &mut self,
        ui: &Ui,
        r: &eg::Response,
        m: Map,
        scene: &Scene,
        pos: Pos2,
    ) -> bool {
        let mut selected = false;
        // The canvas response also owns the row and column headers.
        let release = self.view.primary.release_from(r);
        // A rapid drag can begin and end within the same redraw. Treat a
        // corner handle, a port, and the drawing tools consistently.
        let pos = release.map_or(pos, |(_, end)| end);
        // egui's any_click() may refer to a previous press in this frame.
        let moved = release.is_some_and(|(start, end)| {
            start.distance(end) > ui.ctx().options(|o| o.input_options.max_click_dist)
        });
        // A later hover can make egui report a click on the canvas even
        // when the button was pressed and released in a different pane.
        let clicked = release.is_some() && !moved && (r.clicked() || r.double_clicked());
        let mods = self
            .view
            .primary
            .end
            .map_or_else(|| ui.input(|i| i.modifiers), |(_, mods)| mods);
        let copy = mods.ctrl || mods.command;
        let drag_start = if r.drag_started() && !r.drag_started_by(PointerButton::Secondary) {
            Some(release.map_or_else(
                || ui.input(|i| i.pointer.press_origin().unwrap_or(pos)),
                |(start, _)| start,
            ))
        } else if self.view.drag.is_none()
            && !ui.input(|i| {
                !moved && i.pointer.any_click() || i.modifiers.alt && self.tool != Tool::Select
            })
        {
            // A range or marquee belongs to the canvas that received the
            // press, even if the pointer ends over a header or a pane.
            release.map(|(start, _)| start).filter(|&start| {
                start != pos
                    && (r.hovered() && m.zone.contains(pos)
                        || self.tool == Tool::Select
                            && (self.marquee_requested() || self.fill_at(m, start).is_none())
                            && matches!(self.hit(m, scene, start), Hit::Cell))
            })
        } else {
            None
        };
        if clicked || drag_start.is_some() || r.secondary_clicked() {
            self.focus = Focus::Canvas;
            self.end_mode = false;
        }
        if r.hovered() && m.zone.contains(pos) {
            let icon = match self.tool {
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
                    Hit::Port(..) if mods.alt => CursorIcon::Move,
                    Hit::Port(..) => {
                        r.clone()
                            .on_hover_text("クリックでポートを編集　Alt＋ドラッグでポートを移動");
                        CursorIcon::PointingHand
                    }
                    Hit::Resize(id, grip) => {
                        if self
                            .sheet()
                            .shape(id)
                            .is_ok_and(|s| resize::can_flip(s, grip))
                        {
                            r.clone().on_hover_text(
                                "見出しを越えてドラッグすると内部の配置が上下に切り替わります",
                            );
                        }
                        resize::cursor(grip)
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
        if clicked {
            if let Some((axis, n)) = self.header_at(m, pos) {
                self.header(axis, n, n);
                return true;
            }
            if !m.zone.contains(pos) {
                return false;
            }
            let hit = self.hit(m, scene, pos);
            match self.tool {
                Tool::Select => {
                    let before = self.target();
                    if let Some(id) = hit.id() {
                        let port = if let Hit::Port(_, p) = hit {
                            Some(p)
                        } else {
                            None
                        };
                        self.select_object(id, port, mods.command || mods.ctrl || mods.shift);
                        selected = !self.selection.ids().is_empty();
                    } else if self.view.object_select {
                        self.objects(Vec::new(), None);
                    } else {
                        self.cell(m.cell(pos), mods.shift || self.extending);
                        selected = true;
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
            let drag = if r.drag_started_by(PointerButton::Middle) {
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
        if self.view.drag.is_some() {
            let done = ui.input(|i| {
                !i.pointer.primary_down() && (r.drag_stopped() || i.pointer.any_released())
            });
            return self.update_drag(ui, m, scene, pos, mods, done);
        }
        selected
    }
    pub(super) fn update_drag(
        &mut self,
        ui: &Ui,
        m: Map,
        scene: &Scene,
        pos: Pos2,
        mods: eg::Modifiers,
        done: bool,
    ) -> bool {
        let mut selected = false;
        if let Some(op) = self.view.drag.clone() {
            let copy = mods.ctrl || mods.command;
            match op {
                Gesture::Move(_) => {
                    ui.ctx().set_cursor_icon(if copy {
                        CursorIcon::Copy
                    } else {
                        CursorIcon::Move
                    });
                }
                Gesture::Handle(Hit::Resize(_, grip), _) => {
                    ui.ctx().set_cursor_icon(resize::cursor(grip))
                }
                Gesture::Range => self.cell(m.cell(pos), true),
                Gesture::Marquee(start) => {
                    let area = eg::Rect::from_two_pos(start, pos).intersect(m.zone);
                    let ids: Vec<_> = scene
                        .items
                        .iter()
                        .filter(|item| area.contains_rect(m.rect(item.bounds)))
                        .map(|item| item.id)
                        .collect();
                    self.objects(ids, None);
                }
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
            if done {
                self.view.drag = None;
                selected = match op {
                    Gesture::Range | Gesture::Header(..) => true,
                    Gesture::Marquee(_) => !self.no_selection(),
                    _ => false,
                };
                // A key following a committed move belongs to that edit.
                // A pan or an unsuccessful drag must not undo an older edit.
                let serial = self.edit().serial();
                self.finish_drag(op, m, scene, pos, mods);
                selected |= self.edit().serial() != serial;
            }
        }
        selected
    }
    fn start_drag(&mut self, m: Map, scene: &Scene, start: Pos2, mods: eg::Modifiers) -> Gesture {
        // Choose the selection domain at mouse-down. Releasing Option
        // before the first movement must not turn a marquee into a cell edit.
        let marquee = self.marquee_requested();
        if self.tool == Tool::Select
            && !marquee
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
                Gesture::Wire(end, mode)
            }
            Tool::Select => match hit {
                Hit::Cell if marquee => Gesture::Marquee(start),
                Hit::Cell => {
                    self.cell(m.cell(start), mods.shift);
                    Gesture::Range
                }
                Hit::Port(id, p) if mods.alt => Gesture::Port(id, p),
                Hit::Port(id, _) | Hit::Object(id) => {
                    if !self.selection.ids().contains(&id) {
                        self.select_object(id, None, false);
                    }
                    if self.single() == Some(id)
                        && let Ok(s) = self.sheet().shape(id)
                        && s.kind.is_bundle()
                        && let Some(frame) = scene
                            .items
                            .iter()
                            .find(|i| i.id == id)
                            .and_then(|i| m.bundle_frame_at(i, start))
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
            Gesture::Range | Gesture::Marquee(_) | Gesture::Header(..) | Gesture::Pan { .. } => {}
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
                self.connect(start, m.target(self.sheet(), scene, pos), mode)
            }
            Gesture::Move(at) => {
                let delta = drag_delta(at, to, mods);
                if mods.ctrl || mods.command {
                    self.drag_copy(delta)
                } else {
                    self.move_selection(delta)
                }
            }
            Gesture::Port(id, p) => self.reorder_port(id, p, to),
            Gesture::Handle(hit, at) => {
                let target = m.target_excluding(self.sheet(), scene, pos, hit.id());
                if let Some(cmd) = self.handle_command(hit, at, to, target) {
                    let corner = match hit {
                        Hit::Resize(id, grip) => self
                            .sheet()
                            .shape(id)
                            .ok()
                            .filter(|s| resize::can_flip(s, grip))
                            .map(|s| s.id),
                        _ => None,
                    };
                    if self.exec(cmd)
                        && let Some(id) = corner
                        && let Ok(shape) = self.sheet().shape(id)
                    {
                        // A snapped corner can be just under a column or row heading.
                        // Scroll only enough to expose the return handle.
                        let p = m.point(shape.resize_handle());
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
    pub(super) fn handle_command(
        &self,
        hit: Hit,
        at: Point,
        to: Point,
        target: Endpoint,
    ) -> Option<Command> {
        let sheet = self.sheet();
        let op = match hit {
            Hit::Resize(id, grip) => {
                let s = sheet.shape(id).ok()?;
                let shape = self.resize_preview(s, grip, to);
                if shape == *s {
                    return None;
                }
                // Ordinary resizing can reclaim space from shortened port labels.
                // Only flipping the heading requires replacing the shape.
                if shape.heading_bottom != s.heading_bottom {
                    Command::UpdateShape { shape }
                } else {
                    Command::Resize {
                        id,
                        bounds: shape.bounds,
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
