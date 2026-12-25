use super::*;
use eg::{CursorIcon, PointerButton};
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
    // The pointer can already be over the next port by the time a frame is drawn.
    // Keep the button coordinates, including when egui never saw a drag frame.
    fn wire_release(&mut self, ui: &Ui, r: &eg::Response, m: Map) -> Option<(Pos2, Pos2)> {
        ui.input(|i| {
            if i.key_pressed(eg::Key::Escape) {
                self.view.wire_press = None;
                return None;
            }
            for event in &i.events {
                let eg::Event::PointerButton {
                    button: PointerButton::Primary,
                    pos,
                    pressed,
                    modifiers,
                } = event
                else {
                    continue;
                };
                if *pressed {
                    self.view.wire_press =
                        (r.hovered() && m.zone.contains(*pos) && !modifiers.alt).then_some(*pos);
                } else if let Some(start) = self.view.wire_press.take() {
                    return Some((start, *pos));
                }
            }
            None
        })
    }
    pub(super) fn pointer(&mut self, ui: &Ui, r: &eg::Response, m: Map, scene: &Scene, pos: Pos2) {
        let release = self.wire_release(ui, r, m);
        let fast_wire = release.filter(|(start, end)| {
            self.view.drag.is_none()
                && r.hovered()
                && m.zone.contains(*end)
                && !ui.input(|i| i.pointer.any_click() || i.modifiers.alt)
                && (matches!(self.tool, Tool::Link(_))
                    || (self.tool == Tool::Select
                        && self.fill_at(m, *start).is_none()
                        && matches!(self.hit(m, scene, *start), Hit::Port(..))))
        });
        let drag_start = if r.drag_started() && !r.drag_started_by(PointerButton::Secondary) {
            Some(ui.input(|i| i.pointer.press_origin().unwrap_or(pos)))
        } else {
            fast_wire.map(|(start, _)| start)
        };
        if r.clicked() || drag_start.is_some() || r.secondary_clicked() {
            self.focus = Focus::Canvas;
            self.end_mode = false;
        }
        if r.hovered() && m.zone.contains(pos) {
            let icon = match self.tool {
                Tool::Pan => CursorIcon::Grab,
                Tool::Select if self.fill_at(m, pos).is_some() => {
                    r.clone()
                        .on_hover_text("下または右へドラッグして範囲を繰り返す");
                    CursorIcon::ResizeNwSe
                }
                Tool::Select => match self.hit(m, scene, pos) {
                    Hit::Cell => CursorIcon::Crosshair,
                    Hit::Resize(_) => CursorIcon::ResizeNwSe,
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
                    // Keys may already be up when this frame processes the click.
                    let mods = ui.input(|i| {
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
                    });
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
                    let end = m.target(self.sheet(), scene, release.map_or(pos, |(_, end)| end));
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
                self.start_drag(m, scene, start, ui.input(|i| i.modifiers))
            };
            self.view.drag = Some(drag);
        }
        if let Some(op) = self.view.drag.clone() {
            match op {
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
                let end = match (&op, release) {
                    (Gesture::Wire(..), Some((_, at))) => at,
                    _ => pos,
                };
                self.finish_drag(op, m, scene, end);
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
        let hit = self.hit(m, scene, start);
        let at = m.snap(start);
        match self.tool {
            Tool::Link(mode) => Gesture::Wire(
                self.view
                    .wire
                    .take()
                    .unwrap_or_else(|| m.target(self.sheet(), scene, start)),
                mode,
            ),
            Tool::Select => match hit {
                Hit::Cell if mods.alt => Gesture::Marquee(start),
                Hit::Cell => {
                    self.cell(m.cell(start), mods.shift);
                    Gesture::Range
                }
                Hit::Port(id, p) if mods.alt => Gesture::Port(id, p),
                Hit::Port(id, port) => {
                    Gesture::Wire(Endpoint::Port { shape: id, port }, PathMode::Orthogonal)
                }
                Hit::Object(id) => {
                    if let Ok(s) = self.sheet().shape(id)
                        && s.kind.connectable()
                        && !matches!(s.kind, Kind::Line | Kind::Arrow)
                    {
                        let anchor = s.anchor_at(at);
                        if let Ok((point, _)) = self.sheet().resolve(&anchor)
                            && m.point(point).distance(start) <= 5.
                        {
                            return Gesture::Wire(anchor, PathMode::Orthogonal);
                        }
                    }
                    if !self.selection.ids().contains(&id) {
                        self.select_object(id, None, mods.command || mods.ctrl || mods.shift);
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
                _ => Gesture::Handle(hit, at),
            },
            tool => Gesture::Draw(tool, at),
        }
    }
    fn finish_drag(&mut self, drag: Gesture, m: Map, scene: &Scene, pos: Pos2) {
        let to = m.snap(pos);
        match drag {
            Gesture::Range | Gesture::Header(..) | Gesture::Pan { .. } => {}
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
            Gesture::Move(at) => self.move_selection(to.delta(at)),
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
                self.drag_handle(hit, at, to, m.target(self.sheet(), scene, pos))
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
    pub(super) fn drag_handle(&mut self, hit: Hit, at: Point, to: Point, target: Endpoint) {
        let sheet = self.sheet();
        let op = match hit {
            Hit::Resize(id) => {
                let Ok(s) = sheet.shape(id) else { return };
                let r = s.bounds;
                Command::Resize {
                    id,
                    bounds: rect(r.x, r.y, (to.x - r.x).max(1), (to.y - r.y).max(1)),
                }
            }
            Hit::End(id, start) => {
                if let Ok(mut shape) = sheet.shape(id).cloned() {
                    let (a, b) = shape.line_points();
                    if start {
                        shape.set_line(to, b)
                    } else {
                        shape.set_line(a, to)
                    }
                    Command::UpdateShape { shape }
                } else {
                    let Ok(mut link) = sheet.link(id).cloned() else {
                        return;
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
                let Ok(link) = sheet.link(id) else { return };
                let p = &link.route.points;
                let mut via = vec![];
                // Preserve earlier manual constraints in path order. Do not pin auto-generated corners.
                for (j, &v) in p.iter().enumerate() {
                    if j < i || j > i + usize::from(matches!(hit, Hit::Segment(..))) {
                        if link.route.via.contains(&v) {
                            via.push(v);
                        }
                    } else if matches!(hit, Hit::Bend(..)) {
                        via.push(to);
                    } else if p[i].x == p[i + 1].x {
                        via.push(pt(to.x, v.y));
                    } else {
                        via.push(pt(v.x, to.y));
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
                    return;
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
            _ => return,
        };
        if to != at || matches!(hit, Hit::Branch(..) | Hit::End(..)) {
            self.exec(op);
        }
    }
}
