use crate::*;
use std::collections::{HashMap, HashSet};
impl Sheet {
    pub(crate) fn require_ids(&self, ids: &[Id], unlocked: bool) -> Result<()> {
        ensure!(
            !ids.is_empty() && crate::validation::unique(ids),
            "対象を重複せずに選択してください"
        );
        for id in ids {
            ensure!(self.order.contains(id), "対象がこのシートに存在しません");
            ensure!(!unlocked || !self.locked(*id), "ロックを解除してください");
        }
        Ok(())
    }
    pub(super) fn protect_cables(&self, changes: impl Fn(&Endpoint) -> bool) -> Result<()> {
        ensure!(
            !self
                .links
                .iter()
                .any(|l| l.locked && (changes(&l.start) || changes(&l.end)))
                && !self
                    .breakouts
                    .iter()
                    .any(|b| b.locked && b.ends().any(|leg| changes(&leg.end))),
            "接続中の配線のロックを解除してください"
        );
        Ok(())
    }
    /// A drag along a pair of device edges moves the attachment points together.
    /// A numbered port, a tap or the end of either edge stops that translation.
    pub fn sliding_ends(&self, link: &Link, delta: Point) -> Option<[Endpoint; 2]> {
        let slide = |end: &Endpoint| match *end {
            Endpoint::Free { at } => Some(Endpoint::Free {
                at: at.shifted(delta),
            }),
            Endpoint::Anchor {
                shape,
                side,
                offset,
            } => {
                let face = self.shape(shape).ok()?;
                let offset =
                    offset.checked_add(if side.horizontal() { delta.x } else { delta.y })?;
                let point = face.anchor(side, offset).ok()?;
                if (if side.horizontal() { delta.y } else { delta.x }) != 0
                    || (!face.ports.is_empty()
                        && face.port_layout().iter().any(|p| p.point == point))
                {
                    return None;
                }
                Some(Endpoint::Anchor {
                    shape,
                    side,
                    offset,
                })
            }
            _ => None,
        };
        Some([slide(&link.start)?, slide(&link.end)?])
    }

    // Leave a one-cell lead at each fixed end, just as for a segment drag.
    // Removing the offset with the opposite arrow also releases the two pins.
    fn offset_span(&self, l: &Link, delta: Point) -> Option<Vec<Point>> {
        if l.mode != PathMode::Orthogonal
            || l.start.target_id().is_none()
            || l.end.target_id().is_none()
        {
            return None;
        }
        let tip = |e: &Endpoint| {
            let (at, side) = self.resolve(e).ok()?;
            Some((at, side.map_or(at, |s| at.shifted(s.normal()))))
        };
        let ((a, start), (b, end)) = (tip(&l.start)?, tip(&l.end)?);
        let vertical = a.x == b.x && a.y != b.y && delta.y == 0;
        let horizontal = a.y == b.y && a.x != b.x && delta.x == 0;
        if !(vertical || horizontal)
            || (vertical
                && (start.x != end.x || (b.y - a.y).signum() != (end.y - start.y).signum()))
            || (horizontal
                && (start.y != end.y || (b.x - a.x).signum() != (end.x - start.x).signum()))
        {
            return None;
        }
        match l.route.via.as_slice() {
            [] if l.route.points.len() == 2 => Some(vec![start.shifted(delta), end.shifted(delta)]),
            [u, v] if u.shifted(delta) == start && v.shifted(delta) == end => Some(vec![]),
            _ => None,
        }
    }

    // Moving or copying a trunk by its enclosure carries the underlying
    // wires. Selecting a single wire or removing the enclosure does not.
    pub(super) fn with_trunk_wires(&self, ids: &[Id]) -> HashSet<Id> {
        let mut ids = self.with_contents(ids);
        if !ids.is_empty() {
            for trunk in self.shapes.iter().filter(|s| s.kind == Kind::Trunk) {
                if ids.contains(&trunk.id) {
                    ids.extend(&trunk.members);
                }
            }
        }
        ids
    }

    pub(super) fn translate(&mut self, ids: &[Id], delta: Point) -> Result<()> {
        self.require_ids(ids, true)?;
        let ids = self.with_trunk_wires(ids);
        if delta != Point::default() {
            self.protect_cables(|e| e.owner().is_some_and(|id| ids.contains(&id)))?;
        }
        ensure!(
            ids.iter().all(|id| !self.locked(*id)),
            "内部にロックされた部品があります"
        );
        ensure!(
            delta.x.unsigned_abs() <= COLS as u32 && delta.y.unsigned_abs() <= ROWS as u32,
            "移動先が範囲外です"
        );
        let shift = |e: &mut Endpoint| {
            if let Endpoint::Free { at } = e {
                *at = at.shifted(delta);
            }
        };
        let mut moved = ids.clone();
        for i in self.link_order()? {
            let l = &self.links[i];
            let direct = ids.contains(&l.id);
            let follows = |e: &Endpoint| e.target_id().map_or(direct, |id| moved.contains(&id));
            let moving_both = follows(&l.start) && follows(&l.end);
            if direct
                && !moving_both
                && delta != Point::default()
                && ![&l.start, &l.end]
                    .iter()
                    .any(|e| e.target_id().is_some_and(|id| moved.contains(&id)))
            {
                if let Some([start, end]) = self.sliding_ends(l, delta) {
                    let l = &mut self.links[i];
                    l.start = start;
                    l.end = end;
                    super::copy::offset_path(&mut l.route, delta);
                    continue;
                }
                if let Some(via) = self.offset_span(l, delta) {
                    self.links[i].route = Route {
                        via,
                        ..Default::default()
                    };
                    continue;
                }
            }
            let l = &mut self.links[i];
            if moving_both {
                // Both ends can be taps, including on wires which themselves
                // followed a parent. Check before moving the cached path.
                ensure!(
                    !l.locked || delta == Point::default(),
                    "接続中の配線のロックを解除してください"
                );
                moved.insert(l.id);
                shift(&mut l.start);
                shift(&mut l.end);
                super::copy::offset_path(&mut l.route, delta);
            } else if direct {
                shift(&mut l.start);
                shift(&mut l.end);
                if l.route.via.is_empty()
                    && l.mode == PathMode::Orthogonal
                    && l.route.points.len() > 2
                {
                    l.route.via = l.route.points[1..l.route.points.len() - 1].to_vec();
                }
                for p in &mut l.route.via {
                    *p = p.shifted(delta);
                }
                l.route.points.clear();
            }
        }
        for s in &mut self.shapes {
            if ids.contains(&s.id) {
                // Moving a mark with an annotation pins it. Moving the
                // underlying cables as well keeps automatic placement.
                if s.kind.is_bundle()
                    && delta != Point::default()
                    && !s.members.iter().any(|id| moved.contains(id))
                {
                    s.manual_bundle = true;
                }
                s.bounds = s.bounds.shifted(delta);
            }
        }
        for b in &mut self.breakouts {
            let direct = ids.contains(&b.id);
            if direct
                || b.ends()
                    .all(|e| e.end.target_id().is_some_and(|id| moved.contains(&id)))
            {
                ensure!(
                    !b.locked || delta == Point::default(),
                    "接続中の分岐配線のロックを解除してください"
                );
                b.junction = b.junction.shifted(delta);
                for leg in b.ends_mut() {
                    shift(&mut leg.end);
                    super::copy::offset_path(&mut leg.route, delta);
                }
            }
        }
        Ok(())
    }
    pub(super) fn delete_objects(
        &mut self,
        ids: &[Id],
        confirm: bool,
        detached: usize,
    ) -> Result<()> {
        self.require_ids(ids, true)?;
        let mut removed = self.with_contents(ids);

        // Only wiring contained in one removed assembly follows its owner.
        // Selecting an unrelated chassis must not remove external cables.
        let parents: HashMap<_, _> = self
            .shapes
            .iter()
            .filter_map(|s| s.parent.filter(|p| removed.contains(p)).map(|p| (s.id, p)))
            .collect();
        let mut assembly = HashMap::new();
        for &child in parents.keys() {
            let mut root = child;
            for _ in 0..parents.len() {
                let Some(&parent) = parents.get(&root) else {
                    break;
                };
                root = parent;
            }
            assembly.insert(child, root);
            assembly.insert(root, root);
        }
        let mut relations = 0;
        for i in self.link_order()? {
            let link = &self.links[i];
            let touches = |e: &Endpoint| e.owner().is_some_and(|id| removed.contains(&id));
            let owner = |e: &Endpoint| assembly.get(&e.target_id()?).copied();
            if let Some(root) = owner(&link.start)
                && owner(&link.end) == Some(root)
            {
                assembly.insert(link.id, root);
                removed.insert(link.id);
            } else if link.relation != Relation::Physical
                && (touches(&link.start) || touches(&link.end))
                && removed.insert(link.id)
            {
                relations += 1;
            }
        }
        let owner = |e: &Endpoint| assembly.get(&e.target_id()?).copied();
        for b in &self.breakouts {
            if let Some(root) = owner(&b.input.end)
                && b.outputs.iter().all(|leg| owner(&leg.end) == Some(root))
            {
                removed.insert(b.id);
            }
        }
        ensure!(
            removed.iter().all(|id| !self.locked(*id)),
            "ロックされた部品や配線を含んでいます"
        );
        for s in &mut self.shapes {
            if s.kind.is_bundle() {
                ensure!(
                    !s.locked || !s.members.iter().any(|id| removed.contains(id)),
                    "所属グループのロックを解除してください"
                );
                s.members.retain(|id| !removed.contains(id));
                if s.members.len() < 2 {
                    removed.insert(s.id);
                }
            }
        }
        self.protect_cables(|e| e.target_id().is_some_and(|id| removed.contains(&id)))?;
        let connected = self
            .links
            .iter()
            .filter(|l| !removed.contains(&l.id))
            .flat_map(|l| [&l.start, &l.end])
            .chain(
                self.breakouts
                    .iter()
                    .filter(|b| !removed.contains(&b.id))
                    .flat_map(|b| b.ends().map(|e| &e.end)),
            )
            .filter(|e| e.target_id().is_some_and(|id| removed.contains(&id)))
            .count();
        // A single confirmation accepts the whole operation. Count the
        // moving ends and every connection lost on the source before asking.
        if !confirm && (detached > 0 || relations > 0 || connected > 0) {
            let mut changes = Vec::new();
            if detached > 0 {
                changes.push(format!(
                    "選択外の接続先から端点を {detached} 個外して移動します。"
                ));
            }
            if relations > 0 {
                changes.push(format!("論理接続・利用関係 {relations} 件を削除します。"));
            }
            if connected > 0 {
                changes.push(format!("元の配線で未接続になる端点は {connected} 個です。"));
            }
            return Err(Error::confirm(changes.join("\n")));
        }
        let detach = |e: &mut Endpoint, p: Point| {
            if e.target_id().is_some_and(|id| removed.contains(&id)) {
                *e = Endpoint::Free { at: p };
            }
        };
        for l in &mut self.links {
            detach(&mut l.start, l.route.points[0]);
            detach(&mut l.end, *l.route.points.last().unwrap());
        }
        for b in &mut self.breakouts {
            for leg in b.ends_mut() {
                detach(&mut leg.end, leg.route.points[0]);
            }
        }
        self.links.retain(|l| !removed.contains(&l.id));
        self.shapes.retain(|s| !removed.contains(&s.id));
        self.breakouts.retain(|b| !removed.contains(&b.id));
        self.order.retain(|id| !removed.contains(id));
        self.clean_groups();
        Ok(())
    }
    pub(super) fn clean_groups(&mut self) {
        loop {
            let mut alive: HashSet<_> = self.order.iter().copied().collect();
            alive.extend(self.groups.iter().map(|g| g.id));
            let count = self.groups.len();
            self.groups.retain_mut(|g| {
                g.members.retain(|id| alive.contains(id));
                g.members.len() >= 2
            });
            if count == self.groups.len() {
                break;
            }
        }
    }
}

impl Sheet {
    pub fn expand_groups(&self, ids: &[Id]) -> Vec<Id> {
        let mut included: HashSet<_> = ids.iter().copied().collect();
        loop {
            let before = included.len();
            for group in &self.groups {
                if included.contains(&group.id)
                    || group.members.iter().any(|id| included.contains(id))
                {
                    included.insert(group.id);
                    included.extend(group.members.iter().copied());
                }
            }
            if included.len() == before {
                break;
            }
        }
        self.order
            .iter()
            .filter(|id| included.contains(*id))
            .copied()
            .collect()
    }
    pub(super) fn group_objects(&mut self, ids: &[Id]) -> Result<()> {
        self.require_ids(ids, true)?;
        let mut members = ids.to_vec();
        loop {
            let before = members.len();
            for g in &self.groups {
                if g.members.iter().all(|id| members.contains(id)) {
                    members.retain(|id| !g.members.contains(id));
                    members.push(g.id);
                }
            }
            if members.len() == before {
                break;
            }
        }
        ensure!(
            members.len() >= 2,
            "グループ化する対象を2つ以上選択してください"
        );
        self.groups.push(Group {
            id: Id::new_v4(),
            members,
        });
        Ok(())
    }
    pub(super) fn ungroup(&mut self, ids: &[Id]) -> Result<()> {
        self.require_ids(ids, true)?;
        let mut targets = self
            .groups
            .iter()
            .filter(|g| {
                self.expand_groups(&[g.id])
                    .iter()
                    .all(|id| ids.contains(id))
            })
            .map(|g| g.id)
            .collect::<HashSet<_>>();
        ensure!(!targets.is_empty(), "解除するグループを選択してください");
        for g in &self.groups {
            for id in &g.members {
                targets.remove(id);
            }
        }
        self.groups.retain(|g| !targets.contains(&g.id));
        Ok(())
    }
    /// Alignment moves a chassis and its contents together. The menu and the
    /// command must count the same independent shapes, excluding other items.
    pub fn alignment_targets(&self, ids: &[Id]) -> Result<Vec<(Id, Rect)>> {
        ensure!(ids.len() >= 2, "2個以上の図形を選択してください");
        let selected = ids.iter().copied().collect::<HashSet<_>>();
        let targets = ids
            .iter()
            .copied()
            .filter(|id| !self.has_ancestor_in(*id, &selected))
            .map(|id| self.shape(id).map(|s| (id, s.bounds)))
            .collect::<Result<Vec<_>>>()?;
        ensure!(
            targets.len() >= 2,
            "整列する機器または部品を2個以上選んでください"
        );
        Ok(targets)
    }
    pub(super) fn arrange(&mut self, ids: &[Id], action: Layout) -> Result<()> {
        self.require_ids(ids, true)?;
        use Layout::*;
        let contains = |id: &Id| ids.contains(id);
        match action {
            Front | Back => {
                self.order
                    .sort_by_key(|id| contains(id) == (action == Front));
                return Ok(());
            }
            Forward | Backward => {
                let parents = self.drawing_parents()?;
                let regions: HashSet<_> = self
                    .shapes
                    .iter()
                    .filter(|s| s.kind == Kind::Region)
                    .map(|s| s.id)
                    .collect();
                if action == Forward {
                    self.order.reverse();
                }
                // Step over one visible sibling, skipping the contents of
                // other assemblies that cannot be drawn in between.
                let mut last = HashMap::new();
                for k in 0..self.order.len() {
                    let id = self.order[k];
                    let layer = (parents.get(&id), regions.contains(&id));
                    if let Some(previous) = last.insert(layer, k)
                        && contains(&id)
                        && !contains(&self.order[previous])
                    {
                        self.order.swap(k, previous);
                    }
                }
                if action == Forward {
                    self.order.reverse();
                }
                return Ok(());
            }
            _ => {}
        }
        let targets = self.alignment_targets(ids)?;
        let mut bounds: Vec<_> = targets.iter().map(|&(_, rect)| rect).collect();
        let all = bounds.iter().copied().reduce(Rect::union).unwrap();
        let horizontal = action == DistributeX;
        let pos = |r: Rect| if horizontal { r.x } else { r.y };
        let len = |r: Rect| if horizontal { r.w } else { r.h };
        bounds.sort_by_key(|r| pos(*r));
        let space = len(all) - bounds.iter().copied().map(len).sum::<i32>();
        let mut cursor = pos(all);
        let mut placed = vec![];
        for (i, b) in bounds.iter().enumerate() {
            placed.push((
                *b,
                cursor + ((space as f64 * i as f64) / (targets.len() - 1) as f64).round() as i32,
            ));
            cursor += len(*b);
        }
        for (id, original) in targets {
            let mut target = original;
            let b = &mut target;
            match action {
                Left => b.x = all.x,
                Right => b.x = all.right() - b.w,
                Top => b.y = all.y,
                Bottom => b.y = all.bottom() - b.h,
                CenterX => b.x = all.x + (all.w - b.w) / 2,
                CenterY => b.y = all.y + (all.h - b.h) / 2,
                MirrorX => b.x = all.right() - (b.right() - all.x),
                MirrorY => b.y = all.bottom() - (b.bottom() - all.y),
                DistributeX | DistributeY => {
                    let idx = placed.iter().position(|(r, _)| r == b).unwrap();
                    let (_, value) = placed.remove(idx);
                    if horizontal {
                        b.x = value;
                    } else {
                        b.y = value;
                    }
                }
                _ => unreachable!(),
            }
            self.translate(&[id], target.origin().delta(original.origin()))?;
        }
        Ok(())
    }
}
