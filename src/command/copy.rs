use crate::*;
use std::collections::HashMap;
impl Sheet {
    pub(super) fn remap_ids(&mut self) -> Result<HashMap<Id, Id>> {
        let ids: HashMap<_, _> = self
            .order
            .iter()
            .copied()
            .chain(
                self.shapes
                    .iter()
                    .flat_map(|s| s.ports.iter().map(|p| p.id)),
            )
            .chain(
                self.breakouts
                    .iter()
                    .flat_map(|b| b.ends().map(|leg| leg.id)),
            )
            .chain(self.groups.iter().map(|g| g.id))
            .map(|id| (id, Id::new_v4()))
            .collect();
        let swap = |id: &mut Id| -> Result<()> {
            *id = *ids
                .get(id)
                .ok_or_else(|| Error::invalid("複製元に接続対象がありません"))?;
            Ok(())
        };
        let endpoint = |e: &mut Endpoint| -> Result<()> {
            match e {
                Endpoint::Free { .. } => Ok(()),
                Endpoint::Tap { link, .. } => swap(link),
                Endpoint::Anchor { shape, .. } => swap(shape),
                Endpoint::Port { shape, port } => {
                    swap(shape)?;
                    swap(port)
                }
            }
        };
        for id in &mut self.order {
            swap(id)?;
        }
        for s in &mut self.shapes {
            swap(&mut s.id)?;
            if let Some(parent) = &mut s.parent {
                swap(parent)?;
            }
            for p in &mut s.ports {
                swap(&mut p.id)?;
            }
            for m in &mut s.members {
                swap(m)?;
            }
        }
        for g in &mut self.groups {
            swap(&mut g.id)?;
            for m in &mut g.members {
                swap(m)?;
            }
        }
        for l in &mut self.links {
            swap(&mut l.id)?;
            endpoint(&mut l.start)?;
            endpoint(&mut l.end)?;
        }
        for b in &mut self.breakouts {
            swap(&mut b.id)?;
            for leg in b.ends_mut() {
                swap(&mut leg.id)?;
                endpoint(&mut leg.end)?;
            }
        }
        Ok(ids)
    }
}
use std::collections::HashSet;
pub fn increment(name: &str, step: u32) -> String {
    // A guest's display name may be an address. Neither adding a sibling
    // nor repeating a selection should allocate an IP or change its prefix.
    let label = name.trim();
    let address = label
        .split_once('/')
        .filter(|(_, prefix)| prefix.parse::<u8>().is_ok())
        .map_or(label, |(ip, _)| ip);
    if address.parse::<std::net::IpAddr>().is_ok() {
        return name.to_owned();
    }
    let prefix = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let suffix = &name[prefix.len()..];
    let Some(n) = suffix
        .parse::<u64>()
        .ok()
        .and_then(|n| n.checked_add(step as u64))
    else {
        return name.to_string();
    };
    format!("{prefix}{n:0width$}", width = suffix.len())
}
fn moved_endpoint(e: &mut Endpoint, delta: Point) {
    if let Endpoint::Free { at } = e {
        *at = at.shifted(delta);
    }
}
pub(super) fn offset_path(r: &mut Route, delta: Point) {
    for p in r.points.iter_mut().chain(r.via.iter_mut()) {
        *p = p.shifted(delta);
    }
}
impl Sheet {
    pub fn object_rect(&self, id: Id) -> Option<Rect> {
        if let Ok(s) = self.shape(id) {
            return Some(s.bounds);
        }
        // The last grid intersection belongs to the last cell. Keep the
        // actual route on the edge and clamp only its selection rectangle.
        let bounds = |p: &Point| rect(p.x.min(COLS - 1), p.y.min(ROWS - 1), 1, 1);
        if let Ok(l) = self.link(id) {
            return l.route.points.iter().map(bounds).reduce(Rect::union);
        }
        self.cable(id)
            .ok()?
            .ends()
            .flat_map(|leg| leg.route.points.iter().map(bounds))
            .reduce(Rect::union)
    }
    // Work out which cables travel with the selection before choosing its
    // origin. A return path can extend to the left or above every device.
    fn selection_contents(&self, selection: &Selection) -> Result<(Rect, HashSet<Id>)> {
        let range = selection.range();
        let mut ids = match selection {
            Selection::Cells { range } => {
                ensure!(range.valid(), "選択範囲がシート外です");
                self.shapes
                    .iter()
                    .filter(|s| range.encloses(s.bounds))
                    .map(|s| s.id)
                    .collect()
            }
            Selection::Objects { ids } => {
                self.require_ids(ids, false)?;
                self.with_contents(ids)
            }
        };
        // Explicit wires are already in the set. Visit tap parents first.
        for i in self.link_order()? {
            let l = &self.links[i];
            let ends = [l.start.target_id(), l.end.target_id()];
            if ends.iter().flatten().all(|id| ids.contains(id))
                && (ends.iter().all(Option::is_some)
                    || range.is_some_and(|r| l.route.points.iter().all(|p| r.covers(*p))))
            {
                ids.insert(l.id);
            }
        }
        for cable in &self.breakouts {
            if cable
                .ends()
                .all(|leg| leg.end.target_id().is_none_or(|id| ids.contains(&id)))
                && (cable.ends().all(|leg| leg.end.target_id().is_some())
                    || range.is_some_and(|r| {
                        cable
                            .ends()
                            .all(|leg| leg.route.points.iter().all(|p| r.covers(*p)))
                    }))
            {
                ids.insert(cable.id);
            }
        }
        for s in self.shapes.iter().filter(|s| s.kind.is_bundle()) {
            if s.members.iter().all(|id| ids.contains(id))
                && range.is_none_or(|r| r.encloses(s.bounds))
            {
                ids.insert(s.id);
            }
        }
        let area = match range {
            Some(r) => r,
            None => self
                .drawing_bounds(|id| ids.contains(&id))
                .ok_or_else(|| Error::invalid("選択対象がありません"))?,
        };
        ensure!(area.valid(), "選択範囲がシート外です");
        Ok((area, ids))
    }

    pub fn selection_rect(&self, selection: &Selection) -> Result<Rect> {
        if let Some(range) = selection.range() {
            ensure!(range.valid(), "選択範囲がシート外です");
            return Ok(range);
        }
        self.selection_contents(selection).map(|(area, _)| area)
    }

    pub fn copy(&self, selection: &Selection) -> Result<Fragment> {
        let (mut area, mut ids) = self.selection_contents(selection)?;
        let with_cells = selection.range().is_some();
        // Select All stays highlighted across the sheet. Both the clipboard
        // and Cut use the same occupied rectangle, including free cable ends.
        if with_cells && area == rect(0, 0, COLS, ROWS) {
            area = self
                .used_cells()
                .into_iter()
                .chain(self.drawing_bounds(|_| true))
                .reduce(Rect::union)
                .ok_or_else(|| Error::invalid("空のシートです。コピーする内容がありません"))?;
        }
        // A bundle frame can be selected independently for focus and
        // editing, but only travels with its full set of cables.
        for s in self.shapes.iter().filter(|s| s.kind.is_bundle()) {
            if !s.members.iter().all(|id| ids.contains(id)) {
                ids.remove(&s.id);
            }
        }
        ensure!(
            with_cells || !ids.is_empty(),
            "まとめた配線も一緒に選択してください"
        );
        let mut out = Sheet::new("複製");
        if with_cells {
            ensure!(
                self.merges
                    .iter()
                    .all(|m| !m.intersects(area) || area.encloses(*m)),
                "結合セル全体を選択してください"
            );
            out.cells = self
                .cells
                .iter()
                .filter(|c| area.contains(c.at))
                .cloned()
                .collect();
            out.merges = self
                .merges
                .iter()
                .filter(|r| area.encloses(**r))
                .copied()
                .collect();
        }
        out.links = self
            .links
            .iter()
            .filter(|l| ids.contains(&l.id))
            .cloned()
            .collect();
        out.breakouts = self
            .breakouts
            .iter()
            .filter(|b| ids.contains(&b.id))
            .cloned()
            .collect();
        out.detach_external_ends(&ids);
        for s in &self.shapes {
            if ids.contains(&s.id) {
                let mut shape = s.clone();
                shape.parent = shape.parent.filter(|id| ids.contains(id));
                out.shapes.push(shape);
            }
        }
        out.order = self
            .order
            .iter()
            .filter(|id| ids.contains(id))
            .copied()
            .collect();
        loop {
            let prev = ids.len();
            for g in &self.groups {
                if !ids.contains(&g.id) && g.members.iter().all(|m| ids.contains(m)) {
                    ids.insert(g.id);
                    out.groups.push(g.clone());
                }
            }
            if prev == ids.len() {
                break;
            }
        }
        Ok(Fragment {
            content: out,
            area,
            with_cells,
        })
    }
    // Cached routes include the resolved positions of ports, anchors and
    // taps. Freeze only the external ends of explicitly selected cables.
    fn detach_external_ends(&mut self, ids: &HashSet<Id>) -> usize {
        let mut count = 0;
        let mut detach = |end: &mut Endpoint, at: Option<&Point>| {
            if end.target_id().is_some_and(|id| !ids.contains(&id))
                && let Some(&at) = at
            {
                *end = Endpoint::Free { at };
                count += 1;
            }
        };
        for l in self.links.iter_mut().filter(|l| ids.contains(&l.id)) {
            detach(&mut l.start, l.route.points.first());
            detach(&mut l.end, l.route.points.last());
        }
        for b in self.breakouts.iter_mut().filter(|b| ids.contains(&b.id)) {
            for leg in b.ends_mut() {
                detach(&mut leg.end, leg.route.points.first());
            }
        }
        count
    }
    fn paste_cells(&mut self, data: &Fragment, delta: Point) -> Result<()> {
        if !data.with_cells {
            return Ok(());
        }
        let dst = data.area.shifted(delta);
        ensure!(dst.valid(), "貼り付け先がシート外です");
        ensure!(
            self.merges
                .iter()
                .all(|m| !m.intersects(dst) || dst.encloses(*m)),
            "既存の結合セルが分割されます"
        );
        self.clear_cells(dst, true)?;
        self.merges.retain(|m| !dst.encloses(*m));
        self.merges
            .extend(data.content.merges.iter().map(|r| r.shifted(delta)));
        self.merges.sort_unstable_by_key(|r| (r.y, r.x));
        self.cells
            .extend(data.content.cells.iter().cloned().map(|mut c| {
                c.at = c.at.shifted(delta);
                c
            }));
        self.sort_cells();
        Ok(())
    }
    pub(super) fn paste(
        &mut self,
        data: &Fragment,
        to: Point,
        step: u32,
    ) -> Result<HashMap<Id, Id>> {
        ensure!(
            data.area.valid() && to.cell(),
            "貼り付け範囲を確認してください"
        );
        ensure!(
            data.content.cells.iter().all(|c| data.area.contains(c.at))
                && data.content.merges.iter().all(|m| data.area.encloses(*m)),
            "クリップボードの範囲が不正です"
        );
        let delta = to.delta(data.area.origin());
        self.paste_cells(data, delta)?;
        let mut src = data.content.clone();
        let ids = src.remap_ids()?;
        for s in &mut src.shapes {
            s.bounds = s.bounds.shifted(delta);
            if step > 0 {
                s.name = increment(&s.name, step);
            }
        }
        for l in &mut src.links {
            moved_endpoint(&mut l.start, delta);
            moved_endpoint(&mut l.end, delta);
            offset_path(&mut l.route, delta);
        }
        for b in &mut src.breakouts {
            b.junction = b.junction.shifted(delta);
            for leg in b.ends_mut() {
                moved_endpoint(&mut leg.end, delta);
                offset_path(&mut leg.route, delta);
            }
        }
        self.shapes.extend(src.shapes);
        self.links.extend(src.links);
        self.breakouts.extend(src.breakouts);
        self.groups.extend(src.groups);
        self.order.extend(src.order);
        Ok(ids)
    }
    pub(super) fn repeat(
        &mut self,
        selection: &Selection,
        axis: Axis,
        count: u32,
        gap: i32,
        number: bool,
    ) -> Result<()> {
        ensure!(
            (1..=256).contains(&count) && (0..=ROWS).contains(&gap),
            "展開回数か間隔が範囲外です"
        );
        let fragment = self.copy(selection)?;
        ensure!(
            fragment.content.order.len() * count as usize + self.order.len() <= MAX_OBJECTS
                && fragment.content.cells.len() * count as usize + self.cells.len() <= MAX_CELLS,
            "展開対象が多すぎます"
        );
        ensure!(
            storage::encoded_size(&fragment.content)? <= MAX_DOCUMENT / count as usize,
            "展開後の文書が 32 MiB を超えます。回数を減らしてください"
        );
        let r = fragment.area;
        for i in 1..=count {
            let delta = if axis == Axis::Row {
                pt(0, (r.h + gap) * i as i32)
            } else {
                pt((r.w + gap) * i as i32, 0)
            };
            self.paste(
                &fragment,
                r.origin().shifted(delta),
                if number { i } else { 0 },
            )?;
        }
        Ok(())
    }
}
impl Document {
    pub(super) fn cut(
        &mut self,
        index: usize,
        source: Id,
        sel: &Selection,
        to: Point,
        confirm: bool,
    ) -> Result<()> {
        ensure!(to.cell(), "移動先が不正です");
        let src = self.sheet_index(source)?;
        let data = self.sheets[src].copy(sel)?;
        let sheet = &mut self.sheets[src];
        let detached = if !data.with_cells && (src != index || to != data.area.origin()) {
            let ids = data.content.order.iter().copied().collect();
            sheet.detach_external_ends(&ids)
        } else {
            0
        };
        if data.with_cells {
            sheet.clear_cells(data.area, true)?;
            sheet.merges.retain(|m| !data.area.encloses(*m));
        }
        if src == index {
            if detached > 0 && !confirm {
                return Err(Error::confirm(format!(
                    "選択外の接続先から端点を {detached} 個外して移動します。元の配線を残すにはコピーを使ってください"
                )));
            }
            let delta = to.delta(data.area.origin());
            if !data.content.order.is_empty() {
                sheet.translate(&data.content.order, delta)?;
            }
            sheet.paste_cells(&data, delta)?;
        } else {
            if !data.content.order.is_empty() {
                // The caller refreshes the destination only. Recalculate
                // routes and bundle positions on the source just as Delete does.
                let previous = routing::Before::new(sheet, false);
                sheet.delete_objects(&data.content.order, confirm, detached)?;
                self.fit_sheet(src, &previous, None)?;
            }
            self.sheets[index].paste(&data, to, 0)?;
        }
        Ok(())
    }
}
