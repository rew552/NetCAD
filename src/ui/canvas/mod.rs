mod inline;
pub(super) mod paint;
mod resize;
use super::*;
use inline::EditClick;
use netcad::{
    geometry::PITCH as U,
    render::{Frame, Geometry, Scene},
};

/// Both the drag preview and the command pin the opposite end of the LAN.
fn lan_bounds(shape: &Shape, start: bool, to: Point) -> Rect {
    let mut r = shape.bounds;
    let (origin, length, at) = if shape.vertical {
        (&mut r.y, &mut r.h, to.y)
    } else {
        (&mut r.x, &mut r.w, to.x)
    };
    if start {
        let end = *origin + *length;
        *origin = at.min(end - 1);
        *length = end - *origin;
    } else {
        *length = (at - *origin).max(1);
    }
    r
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Hit {
    Cell,
    Object(Id),
    Port(Id, Id),
    Resize(Id, eg::Align2),
    End(Id, bool),
    Bend(Id, usize),
    Segment(Id, usize),
    Junction(Id),
    Branch(Id, Id),
}
impl Hit {
    fn id(self) -> Option<Id> {
        Some(match self {
            Self::Cell => return None,
            Self::Object(id)
            | Self::Port(id, _)
            | Self::Resize(id, _)
            | Self::End(id, _)
            | Self::Bend(id, _)
            | Self::Segment(id, _)
            | Self::Junction(id)
            | Self::Branch(id, _) => id,
        })
    }
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Map {
    pub zone: eg::Rect,
    offset: Vec2,
    pub zoom: f32,
}
fn distance(pos: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = ((pos - a).dot(ab) / ab.length_sq().max(0.0001)).clamp(0., 1.);
    pos.distance(a + t * ab)
}
impl Map {
    pub fn new(zone: eg::Rect, offset: Vec2, zoom: f32) -> Self {
        Self { zone, offset, zoom }
    }
    pub fn step(self) -> f32 {
        U * self.zoom
    }
    pub fn xy(self, x: f32, y: f32) -> Pos2 {
        // Subtract world coordinates before scaling so far-away adjacent grid
        // lines have exactly the same screen pitch as those near A1.
        self.zone.min + (vec2(x, y) - self.offset) * self.zoom
    }
    pub fn point(self, p: Point) -> Pos2 {
        self.xy(p.x as f32 * U, p.y as f32 * U)
    }
    pub fn rect(self, frame: Frame) -> eg::Rect {
        eg::Rect::from_min_size(
            self.xy(frame.x, frame.y),
            vec2(frame.w, frame.h) * self.zoom,
        )
    }
    pub fn zoom_offset(self, pointer: Pos2, next: f32) -> Vec2 {
        self.offset + (pointer - self.zone.min) * (self.zoom.recip() - next.recip())
    }
    fn grid_coordinates(self, pos: Pos2) -> (f64, f64) {
        let local = pos - self.zone.min;
        let axis = |v: f32, offset: f32| {
            (f64::from(offset) + f64::from(v) / f64::from(self.zoom)) / f64::from(U)
        };
        (axis(local.x, self.offset.x), axis(local.y, self.offset.y))
    }
    fn grid_position(self, pos: Pos2, corner: bool) -> Point {
        let (x, y) = self.grid_coordinates(pos);
        let grid = |value: f64, limit: i32| {
            if corner {
                (value.round() as i32).clamp(0, limit)
            } else {
                ((value + 1e-5).floor() as i32).clamp(0, limit - 1)
            }
        };
        pt(grid(x, COLS), grid(y, ROWS))
    }
    pub fn cell(self, pos: Pos2) -> Point {
        self.grid_position(pos, false)
    }
    pub fn snap(self, pos: Pos2) -> Point {
        self.grid_position(pos, true)
    }
    fn port(self, s: &Shape, pos: Pos2) -> Option<Id> {
        if s.ports.is_empty() {
            return None;
        }
        let ports = s.port_layout();
        ports
            .iter()
            .find(|p| self.point(p.point).distance(pos) <= 5.)
            .or_else(|| {
                ports
                    .iter()
                    .find(|p| self.rect(p.bounds.into()).contains(pos))
            })
            .map(|p| p.id)
    }
    pub fn target(self, sheet: &Sheet, scene: &Scene, pos: Pos2) -> Endpoint {
        self.target_excluding(sheet, scene, pos, None)
    }
    fn target_excluding(
        self,
        sheet: &Sheet,
        scene: &Scene,
        pos: Pos2,
        exclude: Option<Id>,
    ) -> Endpoint {
        let at = self.snap(pos);
        let intersection = self.point(at);
        for item in scene.items.iter().rev() {
            // Hit-test the same grid intersection as the guide. A fixed
            // pixel halo leaves unattached ends right on top of a device.
            if !self.rect(item.bounds).expand(0.01).contains(intersection) {
                continue;
            }
            let Ok(s) = sheet.shape(item.id) else {
                continue;
            };
            if !s.kind.connectable() || !s.bounds.covers(at) {
                continue;
            }
            if let Some(port) = self.port(s, pos) {
                return Endpoint::Port { shape: s.id, port };
            }
            if let Some(edge) = s.edge_target(at) {
                return edge;
            }
            if s.kind == Kind::Segment && s.thin {
                continue;
            }
            if s.container && self.rect(s.content_area().into()).shrink(5.).contains(pos) {
                continue;
            }
            return s.anchor_at(at);
        }
        // A stroke (not its bounding rectangle or caption) accepts a tap.
        // Prefer real ports to an incoming line at the exact same position.
        let mut closest = 5.1;
        let mut target = Endpoint::Free { at };
        for item in scene.items.iter().rev() {
            if Some(item.id) == exclude || !self.rect(item.bounds).expand(6.).contains(pos) {
                continue;
            }
            let Ok(link) = sheet.link(item.id) else {
                continue;
            };
            let d = link
                .route
                .points
                .windows(2)
                .map(|w| distance(pos, self.point(w[0]), self.point(w[1])))
                .fold(f32::INFINITY, f32::min);
            if d < closest {
                let (x, y) = self.grid_coordinates(pos);
                if let Some(tap) = link.tap_near(x, y) {
                    closest = d;
                    target = tap;
                }
            }
        }
        target
    }

    fn endpoint(self, sheet: &Sheet, e: &Endpoint) -> Option<Pos2> {
        if let Endpoint::Tap { link, position } = e {
            let (x, y) = sheet.link(*link).ok()?.tap_xy(*position).ok()?;
            return Some(self.xy(x as f32 * U, y as f32 * U));
        }
        if let Endpoint::Anchor {
            shape,
            side,
            offset,
        } = e
        {
            let (x, y) = render::anchor_xy(sheet.shape(*shape).ok()?, *side, *offset).ok()?;
            return Some(self.xy(x, y));
        }
        Some(self.point(sheet.resolve(e).ok()?.0))
    }
    fn wire_handle(
        self,
        sheet: &Sheet,
        scene: &Scene,
        pos: Pos2,
        selected: Option<Id>,
    ) -> Option<Hit> {
        // Drag a visible handle to reconnect. Click still addresses the underlying port.
        if let Some(id) = selected
            && (sheet.link(id).is_ok() || sheet.cable(id).is_ok())
            && let Some(hit) = self.handle(sheet, scene, id, pos)
        {
            return Some(hit);
        }
        let id = self.target(sheet, scene, pos).tap_link()?;
        self.handle(sheet, scene, id, pos)
            .or(Some(Hit::Segment(id, 0)))
    }
    fn circle_handle(self, item: &render::Item, start: bool) -> Option<(Pos2, f32)> {
        item.parts.iter().find_map(|part| {
            let (x, y) = part.circle_center(start)?;
            let marker = part.style.markers(false)[usize::from(!start)];
            let radius = marker.extent(part.style.width.unwrap_or(1)) * self.zoom * 0.5;
            Some((self.xy(x, y), radius))
        })
    }
    fn handle(self, sheet: &Sheet, scene: &Scene, id: Id, pos: Pos2) -> Option<Hit> {
        let near = |p| self.point(p).distance(pos) < 7.;
        if let Ok(s) = sheet.shape(id) {
            if matches!(s.kind, Kind::Line | Kind::Arrow) || s.is_lan_line() {
                let (a, b) = s.line_points();
                if near(a) || near(b) {
                    return Some(Hit::End(
                        id,
                        self.point(a).distance(pos) <= self.point(b).distance(pos),
                    ));
                }
            } else if let Some(grip) = self.resize_grip(s, pos) {
                return Some(Hit::Resize(id, grip));
            }
        }
        if let Ok(l) = sheet.link(id) {
            let points = &l.route.points;
            let end_near = |e: &Endpoint| {
                matches!(e, Endpoint::Tap { .. } | Endpoint::Anchor { .. })
                    && self
                        .endpoint(sheet, e)
                        .is_some_and(|p| p.distance(pos) < 7.)
            };
            if near(points[0]) || end_near(&l.start) {
                return Some(Hit::End(id, true));
            }
            if near(*points.last()?) || end_near(&l.end) {
                return Some(Hit::End(id, false));
            }
            if l.style
                .markers(false)
                .iter()
                .any(|m| m.kind == MarkerKind::Circle)
                && let Some(item) = scene.items.iter().find(|i| i.id == id)
            {
                for start in [true, false] {
                    if self
                        .circle_handle(item, start)
                        .is_some_and(|(center, r)| center.distance(pos) <= (r + 2.).max(7.))
                    {
                        return Some(Hit::End(id, start));
                    }
                }
            }
            for (i, &p) in points
                .iter()
                .enumerate()
                .skip(1)
                .take(points.len().saturating_sub(2))
            {
                if near(p) {
                    return Some(Hit::Bend(id, i));
                }
            }
            if l.mode == PathMode::Orthogonal {
                for (i, w) in points.windows(2).enumerate() {
                    if distance(pos, self.point(w[0]), self.point(w[1])) <= 5. {
                        return Some(Hit::Segment(id, i));
                    }
                }
            }
        }
        if let Ok(b) = sheet.cable(id) {
            if near(b.junction) {
                return Some(Hit::Junction(id));
            }
            for leg in b.ends() {
                if self.endpoint(sheet, &leg.end)?.distance(pos) < 7. {
                    return Some(Hit::Branch(id, leg.id));
                }
            }
        }
        None
    }
    // Dashed frames are thin. Keep both sides of the stroke draggable, without
    // reaching across the next grid line at small zoom levels.
    fn bundle_frame_at(self, item: &render::Item, pos: Pos2) -> Option<Frame> {
        let margin = 4_f32.min(self.step() * 0.25);
        item.bundle_frames()
            .find(|f| self.rect(*f).expand(margin).contains(pos))
    }
    pub fn hit(self, sheet: &Sheet, scene: &Scene, ids: &[Id], pos: Pos2) -> Hit {
        if let [id] = ids
            && let Some(hit) = self.handle(sheet, scene, *id, pos)
        {
            // A visible group label sits above the underlying segment. Keep
            // bends, endpoints and the transparent part of a loop editable.
            if matches!(hit, Hit::Segment(..))
                && let Some(group) = scene.items.iter().rev().find(|item| {
                    self.rect(item.bounds).contains(pos)
                        && sheet
                            .shape(item.id)
                            .is_ok_and(|s| matches!(s.kind, Kind::Lag | Kind::Team))
                        && item.parts.iter().any(|p| {
                            matches!(p.geom, Geometry::Box) && self.rect(p.frame).contains(pos)
                        })
                })
            {
                return Hit::Object(group.id);
            }
            return hit;
        }
        // A port connection point stays accessible even under an incoming line.
        for item in scene.items.iter().rev() {
            if !self.rect(item.bounds).expand(5.).contains(pos) {
                continue;
            }
            if let Ok(s) = sheet.shape(item.id)
                && let Some(port) = self.port(s, pos)
            {
                return Hit::Port(item.id, port);
            }
        }
        for item in scene.items.iter().rev() {
            let r = self.rect(item.bounds);
            if !r.expand(5.).contains(pos) {
                continue;
            }
            if let Ok(s) = sheet.shape(item.id) {
                if s.container && self.rect(s.content_area().into()).shrink(4.).contains(pos) {
                    continue;
                }
                match s.kind {
                    Kind::Trunk => {
                        // Only the outline and caption belong to the annotation.
                        // Empty space and wires inside it stay selectable.
                        let edge = self.rect(s.bounds.into());
                        let d = 4_f32.min(self.step() * 0.25);
                        if edge.expand(d).contains(pos) && !edge.shrink(d).contains(pos)
                            || item
                                .parts
                                .iter()
                                .any(|p| p.name == "トランク名" && self.rect(p.frame).contains(pos))
                        {
                            return Hit::Object(s.id);
                        }
                        continue;
                    }
                    Kind::Lag | Kind::Team => {
                        if self.bundle_frame_at(item, pos).is_some() {
                            return Hit::Object(s.id);
                        }
                        continue;
                    }
                    Kind::Region => {
                        if r.shrink(4.).contains(pos) && pos.y > r.top() + self.step() {
                            continue;
                        }
                    }
                    Kind::Line | Kind::Arrow => {}
                    Kind::Segment if s.thin => {}
                    _ => return Hit::Object(s.id),
                }
                if s.kind == Kind::Region {
                    return Hit::Object(s.id);
                }
            }
            if item.parts.iter().any(|p| match p.geom {
                Geometry::Line { a, b, .. } => {
                    distance(pos, self.xy(a.0, a.1), self.xy(b.0, b.1)) <= 5.
                }
                _ => self.rect(p.frame).contains(pos),
            }) {
                return Hit::Object(item.id);
            }
        }
        Hit::Cell
    }
}

#[derive(Clone, Debug)]
pub(super) enum Gesture {
    Pan { offset: Vec2, origin: Pos2 },
    Range,
    Fill(Rect),
    Header(Axis, i32),
    Marquee(Pos2),
    Move(Point),
    Draw(Tool, Point),
    Wire(Endpoint, PathMode),
    Handle(Hit, Point),
    Port(Id, Id),
}

/// Preview and commit use the same whole-block count. A partial object or
/// merge is never split to fill the last fraction of a drag.
fn fill_target(source: Rect, to: Point) -> Option<(Axis, u32, Rect)> {
    let dx = (to.x - source.right()).max(0);
    let dy = (to.y - source.bottom()).max(0);
    let mut area = source;
    let (axis, count) = if dx > dy {
        let n = (dx + source.w / 2) / source.w;
        area.w += n * source.w;
        (Axis::Column, n)
    } else {
        let n = (dy + source.h / 2) / source.h;
        area.h += n * source.h;
        (Axis::Row, n)
    };
    (count > 0).then_some((axis, count as u32, area))
}

mod input;
mod overlay;
const LEFT: f32 = 43.;
const TOP: f32 = 24.;
impl App {
    pub fn set_zoom(&mut self, z: f32, anchor: Option<Pos2>) {
        self.view.fitted = None;
        self.view.fit = false;
        let next = z.clamp(0.25, 3.);
        if let Some(map) = self.view.map {
            let target = anchor.unwrap_or_else(|| map.zone.center());
            self.view.offset = map.zoom_offset(target, next).max(Vec2::ZERO);
        }
        self.prefs.zoom = next;
    }
    fn selected_bounds(&self) -> Option<Rect> {
        let slot = self.single().zip(self.port).and_then(|(id, port)| {
            self.sheet()
                .shape(id)
                .ok()?
                .port_layout()
                .into_iter()
                .find(|slot| slot.id == port)
        });
        slot.map(|slot| slot.bounds)
            .or_else(|| self.sheet().selection_rect(&self.selection).ok())
    }
    pub fn focus_selection(&mut self) {
        self.view.jump = self.selected_bounds();
    }
    fn viewport(&mut self, zone: eg::Rect, scene: &Scene) -> Map {
        // Cocoa can clamp the requested size after the first frame. Continue
        // fitting only until the user pans, changes zoom, navigates or edits.
        if let Some(fitted) = self.view.fitted {
            if fitted != (self.edit().serial(), self.view.offset, self.prefs.zoom)
                || self.view.jump.is_some()
            {
                self.view.fitted = None;
            } else if self.view.map.is_some_and(|map| map.zone != zone) {
                self.view.fit = true;
            }
        }
        // An oversized first template opens its inspector on the next frame.
        // Fit once, against the final width.
        let fit = self.view.fit && self.needs_inspector() == self.view.inspector_open;
        if fit {
            self.view.fit = false;
            if !self.sheet().empty() {
                let frame = scene.bounds.grow(24.);
                self.prefs.zoom = (zone.width() / frame.w.max(1.))
                    .min(zone.height() / frame.h.max(1.))
                    .clamp(0.25, 1.25);
                self.view.offset = vec2(frame.x, frame.y).max(Vec2::ZERO);
                self.view.fitted = Some((self.edit().serial(), self.view.offset, self.prefs.zoom));
            } else {
                self.view.offset = Vec2::ZERO;
                self.prefs.zoom = 1.;
            }
        }
        let size = zone.size() / self.prefs.zoom;
        if let Some(r) = self.view.jump.take() {
            let rect = Map::new(zone, self.view.offset, self.prefs.zoom).rect(r.into());
            // When an insertion extends a visible device, reveal just the
            // clipped edge. Preserve context instead of centering the part.
            let inner = zone.shrink(10.);
            if !zone.contains_rect(rect)
                && zone.intersects(rect)
                && inner.size().x >= rect.width()
                && inner.size().y >= rect.height()
            {
                let shift =
                    (rect.max - inner.max).max(Vec2::ZERO) + (rect.min - inner.min).min(Vec2::ZERO);
                self.view.offset += shift / self.prefs.zoom;
            } else if !zone.contains_rect(rect) {
                let center = Frame::from(r).mid();
                self.view.offset = (vec2(center.0, center.1) - size * 0.5).max(Vec2::ZERO);
            }
        } else if !fit
            && self.view.inspector_open
            && self.view.map.is_some_and(|m| m.zone.right() > zone.right())
            && let Some(target) = self.selected_bounds()
        {
            // Reveal only the part covered by the inspector. Don't recenter
            // the diagram or change its scale just because of a selection.
            let bounds = Map::new(zone, self.view.offset, self.prefs.zoom).rect(target.into());
            let margin = 10.;
            let shift =
                (bounds.right() + margin - zone.right()).min(bounds.left() - zone.left() - margin);
            self.view.offset.x += shift.max(0.) / self.prefs.zoom;
        }
        self.view.offset = self.view.offset.clamp(
            Vec2::ZERO,
            (vec2(COLS as f32, ROWS as f32) * U - size).max(Vec2::ZERO),
        );
        let map = Map::new(zone, self.view.offset, self.prefs.zoom);
        self.view.map = Some(map);
        map
    }
    pub fn canvas(
        &mut self,
        ui: &mut Ui,
        accept_input: bool,
        mut after_click: Option<Vec<eg::Event>>,
    ) {
        let (whole, response) =
            ui.allocate_exact_size(ui.available_size(), eg::Sense::click_and_drag());
        let zone = eg::Rect::from_min_max(whole.min + vec2(LEFT, TOP), whole.max);
        if !zone.is_positive() {
            return;
        }
        let mut scene = self.scene();
        let map = self.viewport(zone, &scene);
        // A click outside the text field both commits the old edit and
        // selects the new target. Keep the selection if validation fails.
        let finishing = accept_input
            && self.dialog.is_none()
            && self.tool == Tool::Select
            && response.clicked()
            && self.view.primary.release_from(&response).is_some()
            && self.view.inline.is_some()
            && !properties::forms::hold_editor(ui.ctx());
        if finishing {
            after_click = ui.input_mut(|i| keys::split_selection_input(&mut i.events, true));
            self.inline(ui, map, EditClick::Finish);
            scene = self.scene();
        }
        let editing_before_pointer = self.view.inline.is_some();
        let pointer = ui.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()));
        self.view.hover = pointer
            .filter(|p| zone.contains(*p) && response.hovered())
            .map(|p| map.cell(p));
        if let Some(pos) = pointer
            && accept_input
            && self.dialog.is_none()
        {
            if response.hovered() && self.view.inline.is_none() {
                let (zoom, scroll) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta));
                if (zoom - 1.).abs() > 0.0001 {
                    self.set_zoom(map.zoom * zoom, Some(pos));
                } else if scroll != Vec2::ZERO {
                    self.view.offset -= scroll / map.zoom;
                }
            }
            // A click dismissing the examples menu must not change the
            // selection while the inspector is holding its original draft.
            if self.view.inline.is_none() && !properties::forms::hold_editor(ui.ctx()) {
                if (self.view.drag.is_some() || self.view.drop.is_some())
                    && let Some((end, mods)) = self.view.primary.previous_end
                {
                    // Finishing a placement resets its tool. Keep the next
                    // press intact so the new click can select another item.
                    let next = std::mem::take(&mut self.view.primary);
                    if let Some(tool) = self.view.drop.take() {
                        if zone.contains(end) {
                            self.place(tool, map.snap(end), None);
                        }
                    } else {
                        self.update_drag(ui, map, &scene, end, mods, true);
                    }
                    self.view.primary = next;
                    scene = self.scene();
                }
                if self.dialog.is_none()
                    && self.view.inline.is_none()
                    && self.view.drop.is_none()
                    && self.pointer(ui, &response, map, &scene, pos)
                    && let Some(events) = after_click
                {
                    ui.input_mut(|i| i.events.clone_from(&events));
                    self.dispatch_keys(ui.ctx(), events);
                }
            }
            if let Some((pos, _)) = self.view.primary.previous_end.or(self.view.primary.end)
                && let Some(tool) = self.view.drop.take()
                && zone.contains(pos)
            {
                self.place(tool, map.snap(pos), None);
            }
        }
        if self.view.drag.is_some() && ui.input(|i| !i.pointer.any_down()) {
            self.view.drag = None;
        }
        if accept_input && self.dialog.is_none() {
            response.context_menu(|ui| self.context_menu(ui));
            let id = ui.id().with("keyboard-context");
            if std::mem::take(&mut self.keyboard_menu) && !self.no_selection() {
                eg::Popup::open_id(ui.ctx(), id);
            }
            if eg::Popup::is_id_open(ui.ctx(), id) {
                let r = self
                    .sheet()
                    .selection_rect(&self.selection)
                    .unwrap_or_default();
                let at = map.point(r.origin()).clamp(zone.min, zone.max);
                eg::Popup::new(id, ui.ctx().clone(), at, ui.layer_id())
                    .kind(eg::PopupKind::Menu)
                    .open_memory(None)
                    .layout(eg::Layout::top_down_justified(eg::Align::Min))
                    .show(|ui| self.context_menu(ui));
            }
        }
        let scene = self.scene();
        let map = self.viewport(zone, &scene);
        let p = ui.painter_at(zone);
        self.grid(ui.painter(), whole, map);
        let doc = self.ws.editor.snapshot();
        for part in &scene.cells {
            paint::primitive(&p, map, part, Some((&mut self.view.images, &doc)));
        }
        if let Some(range) = self.selection.range() {
            let r = self.highlight(map, range);
            p.rect_filled(r, 0., Color::from_rgba_unmultiplied(4, 142, 143, 19));
        }
        let pos = pointer.filter(|p| {
            zone.contains(*p) && (response.hovered() || self.view.drop.is_some())
                || self.view.drag.is_some()
        });
        let draft = pos.and_then(|p| self.guide_command(map, &scene, p, ui.input(|i| i.modifiers)));
        let changed = self.edit().wire_preview().map(|(op, _)| op) != draft.as_ref();
        let error = self.ws.editor.preview_wire(draft).err();
        // Hit-test against the committed scene. Paint the simulated scene once
        // per snap change, with its real label placement, bundles and branches.
        if changed || self.view.wire_scene.is_none() && self.edit().wire_preview().is_some() {
            self.view.wire_scene = self
                .edit()
                .wire_preview()
                .map(|(_, d)| std::sync::Arc::new(render::render(&d.sheets[self.index()], d)));
        } else if self.edit().wire_preview().is_none() {
            self.view.wire_scene = None;
        }
        let adding = self.edit().wire_preview().and_then(|(op, _)| match op {
            Command::AddLink { link } => Some(link.id),
            _ => None,
        });
        let sheet = &doc.sheets[self.index()];
        let hover = pos
            .filter(|_| {
                self.view.inline.is_none() && !matches!(self.view.drag, Some(Gesture::Marquee(_)))
            })
            .map(|at| map.hit(sheet, &scene, self.selection.ids(), at))
            .unwrap_or(Hit::Cell);
        let members = self
            .single()
            .and_then(|id| sheet.shape(id).ok())
            .filter(|x| x.kind.is_bundle())
            .map(|x| x.members.as_slice())
            .unwrap_or_default();
        let scene = self.view.wire_scene.clone().unwrap_or(scene);
        for item in &scene.items {
            if !p.clip_rect().intersects(map.rect(item.bounds).expand(10.)) {
                continue;
            }
            // Highlight geometry below the wire itself and its label, preserving
            // the foreground order of text, VLAN tags and overlapping devices.
            if let Some(text) = &item.description
                && hover.id() == Some(item.id)
                && self.view.drag.is_none()
                && self.view.wire.is_none()
                && self.view.drop.is_none()
            {
                response.clone().on_hover_text(text);
            }
            self.wire_highlight(&p, map, item, hover, members, adding);
            for part in &item.parts {
                paint::primitive(&p, map, part, Some((&mut self.view.images, &doc)));
                if item.unresolved
                    && let Geometry::Line { a, b, .. } = part.geom
                {
                    line(
                        &p,
                        map.xy(a.0, a.1),
                        map.xy(b.0, b.1),
                        eg::Stroke::new(2.0_f32, AMBER),
                        true,
                    );
                }
            }
        }
        if let Some(pos) = pos {
            self.part_preview(&p, map, pos);
        }
        self.overlay(&p, map, &scene, pos, hover);
        if let Some(pos) = pos
            && let Some(error) = error
        {
            overlay::wire_caption(&p, map, pos, None, error.message);
        }
        if !finishing || !editing_before_pointer {
            let click = if !editing_before_pointer && self.view.primary.end.is_some() {
                EditClick::Open
            } else {
                EditClick::None
            };
            self.inline(ui, map, click);
        }
    }
}
