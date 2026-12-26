//! A component has at most one owner. Shared resources are connected by
//! typed links, never by ownership or by a match on the displayed name.
use crate::*;
use std::collections::{HashMap, HashSet};

const MAX_DEPTH: usize = 32;

impl Shape {
    /// Rows reserved for the title, excluding any physical port bands.
    pub fn heading_rows(&self) -> i32 {
        if !self.container {
            return 0;
        }
        self.title_rows.unwrap_or_else(|| self.label_rows(None))
    }

    fn label_rows(&self, preset: Option<&Preset>) -> i32 {
        let n = self.central_label(preset).lines().count().max(1) as f32;
        let (padding, minimum) = if self.logical_role == Some(LogicalRole::Vrf) {
            (4., 1.)
        } else {
            (10., 2.)
        };
        ((n * self.font_size(preset, 14) as f32 * 1.4 + padding) / geometry::PITCH)
            .ceil()
            .max(minimum) as i32
    }

    pub(crate) fn preset_rows(&self, preset: Option<&Preset>) -> Option<i32> {
        if self.kind != Kind::Device || preset.is_none() {
            return None;
        }
        let rows = self.label_rows(preset);
        (rows != self.label_rows(None)).then_some(rows)
    }

    pub fn heading_box(&self) -> Rect {
        let c = self.center_box();
        if !self.container {
            return c;
        }
        let h = self.heading_rows().min(c.h);
        rect(
            c.x,
            if self.heading_bottom {
                c.bottom() - h
            } else {
                c.y
            },
            c.w,
            h,
        )
    }

    fn compact_slot(&self) -> bool {
        self.logical_role.is_some() || !self.ports.is_empty() && !self.container
    }

    fn enclosing(&self, children: Rect) -> Rect {
        let [_, bottom, _, right] = self.depths;
        let heading = if self.heading_bottom {
            self.heading_rows()
        } else {
            0
        };
        let old = self.bounds;
        old.union(rect(
            old.x,
            old.y,
            children.right() - old.x + right + 1,
            children.bottom() - old.y + bottom + 1 + heading,
        ))
    }

    pub fn resize_handle(&self) -> Point {
        if self.heading_bottom {
            pt(self.bounds.right(), self.bounds.y)
        } else {
            self.bounds.end()
        }
    }

    pub fn content_area(&self) -> Rect {
        let c = self.center_box();
        let h = self.heading_rows();
        rect(
            c.x,
            if self.heading_bottom { c.y } else { c.y + h },
            c.w,
            (c.h - h).max(0),
        )
    }
}

impl Sheet {
    /// Handle direct frame changes and drag updates with the same child movement.
    pub(super) fn replace_shape(&mut self, mut shape: Shape) -> Result<()> {
        let prev = self.shape(shape.id)?;
        if shape.kind.is_bundle() && shape.bounds != prev.bounds {
            shape.manual_bundle = true;
        }
        let mut delta = shape.bounds.origin().delta(prev.bounds.origin());
        if prev.container && shape.container {
            if prev.heading_bottom != shape.heading_bottom {
                delta.y += if shape.heading_bottom {
                    -prev.heading_rows()
                } else {
                    prev.heading_rows()
                };
            } else if prev.heading_bottom && shape.bounds.bottom() == prev.bounds.bottom() {
                // Dragging the upper edge resizes the frame, not its contents.
                delta.y = 0;
            }
        }
        // Dragging the leading end of a LAN changes the origin of every
        // offset. Preserve the drop positions along the remaining line.
        if prev.is_lan_line()
            && shape.is_lan_line()
            && shape.vertical == prev.vertical
            && shape.bounds.valid()
            && shape.line_points().1 == prev.line_points().1
            && delta != Point::default()
        {
            let shift = if shape.vertical { delta.y } else { delta.x };
            let ends = self
                .links
                .iter_mut()
                .flat_map(|l| [&mut l.start, &mut l.end]);
            let legs = self
                .breakouts
                .iter_mut()
                .flat_map(|b| b.ends_mut().map(|leg| &mut leg.end));
            for end in ends.chain(legs) {
                if let Endpoint::Anchor {
                    shape: id, offset, ..
                } = end
                    && *id == shape.id
                {
                    *offset = (*offset - shift).max(0);
                }
            }
        } else if delta != Point::default() {
            self.translate(&[shape.id], delta)?;
        }
        let target = self.shapes.iter_mut().find(|x| x.id == shape.id).unwrap();
        *target = shape;
        Ok(())
    }

    /// Pin the header while the free edge moves through it. On a flip, keep
    /// the entire contents together, in their original reading order.
    pub fn resize_container(&self, s: &Shape, to: Point, preset: Option<&Preset>) -> Shape {
        let mut next = s.clone();
        let heading = s.heading_box();
        let b = s.bounds;
        let [t, bottom, _, right] = s.depths;
        let above = if s.heading_bottom {
            to.y < heading.bottom()
        } else {
            to.y <= heading.y
        };
        let min = s.min_size(preset);
        let mut w = min.x.max(to.x - b.x);
        let mut h = min.y;
        let flip = above != s.heading_bottom;
        if flip {
            h = h.max(t + heading.h + bottom + 1);
        }
        for child in self.children(s.id) {
            w = w.max(child.bounds.right() + right - b.x);
            let body = if above && s.heading_bottom {
                heading.y - child.bounds.y
            } else {
                child.bounds.bottom() - s.content_area().y
            };
            h = h.max(t + body + heading.h + bottom);
        }
        let top = heading.y - t;
        let base = heading.bottom() + bottom;
        let requested = if above { base - to.y } else { to.y - top };
        // If the children cannot fit on the new side of the pinned heading,
        // flip inside the existing height. Keep the corner under the pointer
        // so the return handle doesn't disappear behind the sheet headers.
        let keep_height = flip && requested < h;
        let height = if keep_height {
            h.max(b.h)
        } else {
            h.max(requested)
        };
        let y = if keep_height {
            if above { to.y } else { to.y - height }
        } else if above {
            base - height
        } else {
            top
        };
        let y = y.clamp(0, (ROWS - height).max(0));
        next.bounds = rect(b.x, y, w, height);
        next.heading_bottom = above;
        next
    }

    pub fn children(&self, owner: Id) -> impl Iterator<Item = &Shape> {
        self.shapes.iter().filter(move |s| s.parent == Some(owner))
    }

    pub fn with_contents(&self, ids: &[Id]) -> HashSet<Id> {
        let mut result: HashSet<_> = ids.iter().copied().collect();
        if result.is_empty() {
            return result;
        }
        for _ in 0..MAX_DEPTH {
            let previous = result.len();
            for s in &self.shapes {
                if s.parent.is_some_and(|p| result.contains(&p)) {
                    result.insert(s.id);
                }
            }
            if previous == result.len() {
                break;
            }
        }
        result
    }

    /// Paint and reorder each assembly as one unit, including its internal
    /// cables. A cable with a free end or an external peer stays on the sheet.
    pub(crate) fn drawing_parents(&self) -> Result<HashMap<Id, Id>> {
        let mut owner: HashMap<_, _> = self
            .shapes
            .iter()
            .filter_map(|s| s.parent.map(|p| (s.id, p)))
            .collect();
        if owner.is_empty() {
            return Ok(owner);
        }
        let containers: HashSet<_> = self
            .shapes
            .iter()
            .filter(|s| s.container)
            .map(|s| s.id)
            .collect();
        // Cables stay inside the nearest enclosure shared by *all* endpoints.
        let mut add_cable = |id: Id, ends: &[Option<Id>]| {
            let Some(Some(first)) = ends.first() else {
                return;
            };
            let ancestors = |node| {
                std::iter::successors(Some(node), |n| owner.get(n).copied()).take(MAX_DEPTH + 1)
            };
            let parent = ancestors(*first).find(|p| {
                containers.contains(p)
                    && ends
                        .iter()
                        .all(|end| end.is_some_and(|n| ancestors(n).any(|a| a == *p)))
            });
            if let Some(parent) = parent {
                owner.insert(id, parent);
            }
        };
        // A tap inherits the enclosure of its parent wire, regardless of z-order.
        for index in self.link_order()? {
            let link = &self.links[index];
            add_cable(link.id, &[link.start.target_id(), link.end.target_id()]);
        }
        for cable in &self.breakouts {
            add_cable(
                cable.id,
                &cable
                    .ends()
                    .map(|leg| leg.end.target_id())
                    .collect::<Vec<_>>(),
            );
        }
        Ok(owner)
    }

    pub(super) fn has_ancestor_in(&self, child: Id, set: &HashSet<Id>) -> bool {
        let mut id = child;
        for _ in 0..MAX_DEPTH {
            let Some(parent) = self.shape(id).ok().and_then(|s| s.parent) else {
                return false;
            };
            if set.contains(&parent) {
                return true;
            }
            id = parent;
        }
        false
    }

    /// Attach explicitly. A frame around a shape does not imply membership.
    pub(super) fn set_parent(&mut self, id: Id, parent: Option<Id>) -> Result<()> {
        self.require_ids(&[id], true)?;
        let child = self.shape(id)?;
        if child.parent == parent {
            return Ok(());
        }
        if let Some(prev) = child.parent {
            self.require_ids(&[prev], true)?;
        }
        if let Some(owner) = parent {
            self.require_ids(&[owner], true)?;
            ensure!(
                !self.with_contents(&[id]).contains(&owner),
                "親子関係を循環させることはできません"
            );
            let p = self
                .shapes
                .iter_mut()
                .find(|s| s.id == owner && s.kind == Kind::Device)
                .ok_or_else(|| Error::invalid("追加先の機器を選択してください"))?;
            p.container = true;
            let child = self.shape(id)?;
            let mut pos = self.next_slot(owner)?;
            if child.compact_slot() {
                pos = self.card_slot(owner, child.bounds, pos)?;
            }
            let delta = pos.delta(self.shape(id)?.bounds.origin());
            self.translate(&[id], delta)?;
        }
        self.shapes.iter_mut().find(|s| s.id == id).unwrap().parent = parent;
        if let Some(owner) = parent {
            self.make_room(owner)?;
        }
        Ok(())
    }

    pub fn next_slot(&self, id: Id) -> Result<Point> {
        let mut parent = self.shape(id)?.clone();
        ensure!(
            parent.kind == Kind::Device && !parent.locked,
            "追加先の機器とロックを確認してください"
        );
        parent.container = true;
        let area = parent.content_area();
        let bottom = self
            .children(id)
            .map(|s| s.bounds.bottom())
            .max()
            .unwrap_or(area.y);
        Ok(pt(area.x + 1, bottom + 1))
    }

    // Siblings inside an assembly can move together. An independent
    // enclosure outside it must stay put, so prefer another free column.
    fn room_for(&self, parent: &Shape, slot: Rect) -> bool {
        let expanded = parent.enclosing(slot);
        expanded.valid()
            && (parent.parent.is_some()
                || expanded == parent.bounds
                || !self.shapes.iter().any(|s| {
                    s.parent.is_none()
                        && s.kind == Kind::Device
                        && !parent.bounds.intersects(s.bounds)
                        && expanded.intersects(s.bounds)
                }))
    }

    // Try the free intervals in each row, left to right. Include the
    // outlines themselves so adjacent ports have a one-cell wiring gap.
    fn card_slot(&self, owner: Id, card: Rect, fallback: Point) -> Result<Point> {
        let mut parent = self.shape(owner)?.clone();
        parent.container = true;
        let area = parent.content_area();
        let left = area.x + 1;
        let right = (area.right() - 1).max(left + card.w);
        let top = area.y + 1;
        let mut last = (area.bottom() - card.h - 1).max(fallback.y);
        // If cables block the entire row, allow up to one extra column
        // or row. Never grow to the far end of a long through cable.
        let wider = right + card.w + 1;
        let mut blocks = Vec::new();
        for child in self.children(owner) {
            let mut r = child.bounds;
            // Leave a grid line for an adapter to turn out of its row,
            // including when it is connected after installing the next one.
            if child.component == Some(ComponentKind::Interface) && child.logical_role.is_none() {
                r.h += 1;
                last = last.max(r.bottom() + 1);
            }
            blocks.push(r);
        }
        let lower = last + card.h + 1;
        let routes = self.links.iter().map(|l| &l.route).chain(
            self.breakouts
                .iter()
                .flat_map(Breakout::ends)
                .map(|b| &b.route),
        );
        for route in routes {
            for points in route.points.windows(2) {
                let (a, b) = (points[0], points[1]);
                let r = rect(
                    a.x.min(b.x),
                    a.y.min(b.y),
                    (a.x - b.x).abs(),
                    (a.y - b.y).abs(),
                );
                if r.right() >= left && r.x <= wider && r.bottom() >= top && r.y <= lower + card.h {
                    blocks.push(r);
                }
            }
        }
        blocks.sort_unstable_by_key(|r| r.x);
        for (right, last) in [(right, last), (wider, lower)] {
            let mut y = top;
            while y <= last {
                let mut x = left;
                let mut next = last + 1;
                for r in &blocks {
                    if x + card.w < r.x {
                        break;
                    }
                    if r.bottom() >= y && r.y <= y + card.h && r.right() >= x {
                        x = r.right() + 1;
                        next = next.min(r.bottom() + 1);
                        if x + card.w > right {
                            break;
                        }
                    }
                }
                if x + card.w <= right && self.room_for(&parent, rect(x, y, card.w, card.h)) {
                    return Ok(pt(x, y));
                }
                y = next;
            }
        }
        Ok(fallback)
    }

    /// Reserve a one-cell gutter on insertion. Only displace adjacent rows
    /// or columns of siblings if an enclosure grows into them. Equipment
    /// outside the assembly always stays in place.
    pub(super) fn make_room(&mut self, mut owner: Id) -> Result<()> {
        for _ in 0..MAX_DEPTH {
            let parent = self.shape(owner)?;
            let old = parent.bounds;
            let next = parent.parent;
            let Some(children) = self.children(owner).map(|s| s.bounds).reduce(Rect::union) else {
                return Ok(());
            };
            let expanded = parent.enclosing(children);
            if old == expanded {
                return Ok(());
            }
            ensure!(
                expanded.valid() && !parent.locked,
                "追加先の空き領域とロックを確認してください"
            );
            self.shapes
                .iter_mut()
                .find(|s| s.id == owner)
                .unwrap()
                .bounds = expanded;
            let Some(outer) = next else {
                return Ok(());
            };
            self.shift_neighbours(outer, old, expanded)?;
            owner = outer;
        }
        Ok(())
    }

    /// Growing an address label can require the same space as a newly
    /// inserted part. Move only the siblings reached by its new bounds.
    pub(super) fn shift_neighbours(&mut self, outer: Id, old: Rect, expanded: Rect) -> Result<()> {
        let right = self
            .children(outer)
            .filter(|s| {
                s.bounds.x >= old.right()
                    && s.bounds.y < old.bottom()
                    && expanded.intersects(s.bounds)
            })
            .map(|s| s.bounds.x)
            .min();
        if let Some(x) = right {
            let ids = self
                .children(outer)
                .filter(|s| {
                    s.bounds.x >= x && s.bounds.y < old.bottom() && s.bounds.bottom() > old.y
                })
                .map(|s| s.id)
                .collect::<Vec<_>>();
            self.translate(&ids, pt(expanded.right() + 1 - x, 0))?;
        }
        let first = self
            .children(outer)
            .filter(|s| s.bounds.y >= old.bottom() && expanded.intersects(s.bounds))
            .map(|s| s.bounds.y)
            .min();
        if let Some(first) = first {
            let ids = self
                .children(outer)
                .filter(|s| s.bounds.y >= first)
                .map(|s| s.id)
                .collect::<Vec<_>>();
            self.translate(&ids, pt(0, expanded.bottom() + 1 - first))?;
        }
        Ok(())
    }

    /// Return children before parents so nested enclosures grow in one pass.
    fn ownership(&self) -> Result<Vec<(usize, usize)>> {
        if !self
            .shapes
            .iter()
            .any(|s| s.parent.is_some() || s.container || s.part.is_some())
        {
            return Ok(Vec::new());
        }
        let indices: HashMap<_, _> = self
            .shapes
            .iter()
            .enumerate()
            .map(|(i, s)| (s.id, i))
            .collect();
        let mut edges = vec![];
        for (i, s) in self.shapes.iter().enumerate() {
            ensure!(
                !s.container || s.kind == Kind::Device,
                "機器以外には部品を内蔵できません"
            );
            ensure!(
                s.part.is_none_or(|id| !id.is_nil()),
                "部品集の識別子が不正です"
            );
            let mut node = s;
            let mut depth = 0;
            while let Some(id) = node.parent {
                depth += 1;
                ensure!(
                    depth <= MAX_DEPTH && id != s.id,
                    "所属が循環しているか階層が深すぎます"
                );
                let &p = indices
                    .get(&id)
                    .ok_or_else(|| Error::invalid("所属先の機器が見つかりません"))?;
                node = &self.shapes[p];
                ensure!(
                    node.container && node.kind == Kind::Device,
                    "所属先には内部構成を持つ機器を指定してください"
                );
            }
            if let Some(parent) = s.parent {
                edges.push((depth, i, indices[&parent]));
            }
        }
        edges.sort_unstable_by_key(|&(n, _, _)| std::cmp::Reverse(n));
        Ok(edges.into_iter().map(|(_, c, p)| (c, p)).collect())
    }
    pub(crate) fn check_ownership(&self) -> Result<()> {
        for (c, p) in self.ownership()? {
            ensure!(
                self.shapes[p]
                    .content_area()
                    .encloses(self.shapes[c].bounds),
                "部品が所属先の内側に収まっていません"
            );
        }
        Ok(())
    }

    pub(super) fn fit_containers(&mut self, previous: &routing::Before) -> Result<()> {
        let edges = self.ownership()?;
        // A taller heading or a new port band must not push the enclosure
        // off the top/left of the sheet. Move its contents as a unit only
        // when the additional space would otherwise cover a child.
        let mut shifted = HashSet::new();
        for &(_, p) in &edges {
            let parent = &self.shapes[p];
            if !shifted.insert(parent.id) {
                continue;
            }
            let Some(old) = previous.insets.get(&parent.id) else {
                continue;
            };
            let start = parent.content_area().origin();
            let inset = start.delta(parent.bounds.origin());
            if inset.x <= old.x && inset.y <= old.y {
                continue;
            }
            let children = self.children(parent.id).collect::<Vec<_>>();
            let mut delta = Point::default();
            for child in &children {
                if inset.x > old.x {
                    delta.x = delta.x.max(start.x - child.bounds.x);
                }
                if inset.y > old.y {
                    delta.y = delta.y.max(start.y - child.bounds.y);
                }
            }
            if delta != Point::default() {
                let ids = children.iter().map(|c| c.id).collect::<Vec<_>>();
                self.translate(&ids, delta)?;
            }
        }
        for (c, p) in edges {
            let child = self.shapes[c].bounds;
            let parent = &mut self.shapes[p];
            let [top, bottom, left, right] = parent.depths;
            let header = parent.heading_rows();
            let needed = rect(
                child.x - left,
                child.y - top - if parent.heading_bottom { 0 } else { header },
                child.w + left + right,
                child.h + top + header + bottom,
            );
            ensure!(
                needed.valid(),
                "部品をシート内の見出しと重ならない位置に置いてください"
            );
            let next = parent.bounds.union(needed);
            ensure!(
                !parent.locked || next == parent.bounds,
                "所属先のサイズを変えるにはロックを解除してください"
            );
            parent.bounds = next;
        }
        Ok(())
    }
}

impl Sheet {
    fn unlocked_path(&self, id: Id) -> Result<()> {
        let mut current = Some(id);
        while let Some(id) = current {
            let s = self.shape(id)?;
            ensure!(!s.locked, "「{}」のロックを解除してください", s.name);
            current = s.parent;
        }
        Ok(())
    }

    // An assembly can reserve space next to the first instance. Prefer this
    // slot to placing a new adapter below all switches and cabling.
    fn assembly_slot(&self, owner: Id, part: &parts::Part) -> Result<Point> {
        let fallback = self.next_slot(owner)?;
        let bounds = part.bounds();
        let wired = |slot| {
            self.links.iter().any(|l| {
                // A direct lead on the outside of the enclosure moves
                // with its edge. It does not occupy an internal slot.
                let outside = l.mode == PathMode::Orthogonal
                    && !l.route.unresolved
                    && l.route.points.len() == 2
                    && (l.start.owner() == Some(owner) || l.end.owner() == Some(owner));
                !outside && routing::hits(&l.route.points, slot)
            }) || self
                .breakouts
                .iter()
                .flat_map(Breakout::ends)
                .any(|b| routing::hits(&b.route.points, slot))
        };
        if part.connection.is_none() {
            let slot = rect(fallback.x, fallback.y, bounds.w, bounds.h);
            if matches!(part.drawing.shapes.as_slice(), [card] if card.compact_slot())
                || wired(slot)
                || !self.room_for(self.shape(owner)?, slot)
            {
                return self.card_slot(owner, bounds, fallback);
            }
            return Ok(fallback);
        }
        let area = self.shape(owner)?.content_area();
        let occupied: Vec<_> = self.children(owner).collect();
        for existing in occupied.iter().filter(|s| s.part == Some(part.id())) {
            // Prefer the compact slot. If occupied, leave room for two
            // parallel cables, or one if the enclosure is too narrow.
            for gap in [1, 3, 2] {
                let slot = rect(
                    existing.bounds.right() + gap,
                    existing.bounds.y,
                    bounds.w,
                    bounds.h,
                );
                if area.encloses(slot)
                    && occupied.iter().all(|s| !s.bounds.intersects(slot))
                    && !wired(slot)
                {
                    return Ok(slot.origin());
                }
            }
        }
        Ok(fallback)
    }
}

impl Document {
    pub(super) fn insert_part(
        &mut self,
        index: usize,
        part: &parts::Part,
        at: Option<Point>,
        parent: Option<Id>,
        connection: Option<(Id, Id)>,
    ) -> Result<Option<Id>> {
        let fragment = part.prepare(self)?;
        let sheet = &mut self.sheets[index];
        let Some(parent) = parent else {
            sheet.paste(&fragment, at.unwrap_or_default(), 0)?;
            return Ok(None);
        };
        sheet.unlocked_path(parent)?;
        let slot = match at {
            Some(pos) => pos,
            None => sheet.assembly_slot(parent, part)?,
        };
        let heading_bottom = sheet.shape(parent)?.heading_bottom;
        let single_card = at.is_none()
            && part.connection.is_none()
            && fragment.content.links.is_empty()
            && fragment.content.breakouts.is_empty()
            && matches!(fragment.content.shapes.as_slice(), [s] if !s.container && !s.ports.is_empty());
        let first = sheet.shapes.len();
        let mut names: HashSet<String> = sheet.children(parent).map(|s| s.name.clone()).collect();
        let ids = sheet.paste(&fragment, slot, 0)?;
        sheet
            .shapes
            .iter_mut()
            .find(|s| s.id == parent)
            .unwrap()
            .container = true;
        for s in &mut sheet.shapes[first..] {
            if s.parent.is_none() {
                s.parent = Some(parent);
                if single_card && heading_bottom && s.ports.iter().all(|p| p.side == Side::Bottom) {
                    for p in &mut s.ports {
                        p.side = Side::Top;
                    }
                    s.depths.swap(Side::Top as usize, Side::Bottom as usize);
                }
                // Plain adapter names such as vNIC0 are numbered within
                // their host. A VLAN suffix (a0a-100) is part of the ID.
                let adapter = at.is_none()
                    && s.component == Some(ComponentKind::Interface)
                    && s.logical_role.is_none()
                    && !s.attrs.contains_key("vlan");
                if (part.connection.is_some()
                    || adapter
                    || single_card
                    || s.logical_role == Some(LogicalRole::Vrf))
                    && names.contains(&s.name)
                {
                    let original = s.name.clone();
                    for step in 1..=names.len() as u32 {
                        let name = super::increment(&original, step);
                        if name == original || names.insert(name.clone()) {
                            s.name = name;
                            break;
                        }
                    }
                }
            }
        }
        sheet.make_room(parent)?;
        if let Some((source, target)) = connection {
            let hint = part
                .connection
                .as_ref()
                .ok_or_else(|| Error::invalid("部品に接続先候補がありません"))?;
            ensure!(
                source == hint.source
                    && hint
                        .candidates(sheet, parent)
                        .iter()
                        .any(|p| p.id == target)
                    && sheet.shapes[..first].iter().any(|s| s.id == target),
                "追加先の接続元と接続先を確認してください"
            );
            let new = *ids
                .get(&source)
                .ok_or_else(|| Error::invalid("追加部品の接続元がありません"))?;
            sheet.unlocked_path(new)?;
            sheet.unlocked_path(target)?;
            let a = sheet.shape(new)?;
            let b = sheet.shape(target)?;
            let link = if (b.bounds.x + 1..b.bounds.right()).contains(&a.bounds.center().x)
                && (a.bounds.bottom() <= b.bounds.y || b.bounds.bottom() <= a.bounds.y)
            {
                let (from, to) = if a.bounds.y < b.bounds.y {
                    (Side::Bottom, Side::Top)
                } else {
                    (Side::Top, Side::Bottom)
                };
                hint.link(
                    Endpoint::Anchor {
                        shape: new,
                        side: from,
                        offset: a.bounds.w / 2,
                    },
                    Endpoint::Anchor {
                        shape: target,
                        side: to,
                        offset: a.bounds.center().x - b.bounds.x,
                    },
                )
            } else {
                hint.link(
                    a.anchor_towards(b.bounds.center()),
                    b.anchor_towards(a.bounds.center()),
                )
            };
            let id = link.id;
            sheet.upsert_link(link, true)?;
            return Ok(Some(id));
        }
        Ok(None)
    }
}
