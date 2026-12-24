//! A component has at most one owner. Shared resources are connected by
//! typed links, never by ownership or by a match on the displayed name.
use crate::*;
use std::collections::{HashMap, HashSet};

const MAX_DEPTH: usize = 32;

impl Shape {
    /// Leading rows reserved for the title, excluding any physical port bands.
    pub fn heading_rows(&self) -> i32 {
        if !self.container {
            return 0;
        }
        self.title_rows.unwrap_or_else(|| self.label_rows(None))
    }

    fn label_rows(&self, preset: Option<&Preset>) -> i32 {
        let n = self.central_label(preset).lines().count().max(1) as f32;
        ((n * self.font_size(preset, 14) as f32 * 1.4 + 10.) / geometry::PITCH)
            .ceil()
            .max(2.) as i32
    }

    pub(crate) fn preset_rows(&self, preset: Option<&Preset>) -> Option<i32> {
        if self.kind != Kind::Device || preset.is_none() {
            return None;
        }
        let rows = self.label_rows(preset);
        (rows != self.label_rows(None)).then_some(rows)
    }

    pub fn content_area(&self) -> Rect {
        let c = self.center_box();
        let h = self.heading_rows();
        rect(c.x, c.y + h, c.w, (c.h - h).max(0))
    }
}

impl Sheet {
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
            let pos = self.next_slot(owner)?;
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
            let [_, bottom, _, right] = parent.depths;
            let expanded = old.union(rect(
                old.x,
                old.y,
                children.right() - old.x + right + 1,
                children.bottom() - old.y + bottom + 1,
            ));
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
                .filter(|s| {
                    s.id != owner && s.bounds.y >= old.bottom() && expanded.intersects(s.bounds)
                })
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
            owner = outer;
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
                child.y - top - header,
                child.w + left + right,
                child.h + top + header + bottom,
            );
            ensure!(
                needed.valid(),
                "部品をシート内の見出しより下に置いてください"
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
