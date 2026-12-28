use super::*;
use std::collections::HashMap;

// A breakout is selected as a whole, but each leg has its own route and ID.
struct RouteStop<'a> {
    object: Id,
    id: Id,
    branch: Option<usize>,
    route: &'a Route,
}

fn routes(sheet: &Sheet) -> impl Iterator<Item = RouteStop<'_>> {
    sheet
        .links
        .iter()
        .map(|link| RouteStop {
            object: link.id,
            id: link.id,
            branch: None,
            route: &link.route,
        })
        .chain(sheet.breakouts.iter().flat_map(|cable| {
            cable.ends().enumerate().map(move |(index, leg)| RouteStop {
                object: cable.id,
                id: leg.id,
                branch: Some(index),
                route: &leg.route,
            })
        }))
}

/// Determine the rectangular block around the cursor without traversing
/// empty rows down to the worksheet limit.
fn current_region(sheet: &Sheet, at: Point) -> Option<Rect> {
    let mut rows: HashMap<i32, Vec<i32>> = HashMap::new();
    let mut columns: HashMap<i32, Vec<i32>> = HashMap::new();
    for c in sheet.cells.iter().filter(|c| !c.text.is_empty()) {
        rows.entry(c.at.y).or_default().push(c.at.x);
        columns.entry(c.at.x).or_default().push(c.at.y);
    }
    let present = |values: Option<&Vec<i32>>, min, max| {
        values.is_some_and(|v| {
            let pos = v.partition_point(|&x| x < min);
            v.get(pos).is_some_and(|&x| x <= max)
        })
    };
    let mut area = sheet.cell_rect(at);
    loop {
        let mut r = area;
        for y in [area.y - 1, area.bottom()] {
            if present(rows.get(&y), area.x - 1, area.right()) {
                r = r.union(rect(area.x, y, 1, 1));
            }
        }
        for x in [area.x - 1, area.right()] {
            if present(columns.get(&x), area.y - 1, area.bottom()) {
                r = r.union(rect(x, area.y, 1, 1));
            }
        }
        if r == area {
            break;
        }
        area = r;
    }
    sheet
        .cells
        .iter()
        .any(|c| !c.text.is_empty() && area.contains(c.at))
        .then_some(area)
}

impl App {
    pub(super) fn route_status(&self) -> (usize, Option<String>) {
        let mut count = 0;
        let mut current = None;
        for stop in routes(self.sheet()).filter(|s| s.route.unresolved) {
            count += 1;
            if self.view.visited_route == Some(stop.id) && self.single() == Some(stop.object) {
                let name = match stop.branch {
                    None => "配線".into(),
                    Some(0) => "分岐配線　入力".into(),
                    Some(n) => format!("分岐配線　出力 {n}"),
                };
                current = Some((name, count));
            }
        }
        (
            count,
            current.map(|(name, i)| format!("{name}　{i}/{count}")),
        )
    }

    pub(super) fn next_unresolved(&mut self) {
        if !self.commit_text() {
            return;
        }
        // Resolve against the live sheet, including changes since the last click.
        // A repaired route can still mark where to resume the scan.
        let next = self
            .view
            .visited_route
            .and_then(|last| {
                let mut all = routes(self.sheet());
                all.find(|s| s.id == last)?;
                all.find(|s| s.route.unresolved)
            })
            .or_else(|| routes(self.sheet()).find(|s| s.route.unresolved));
        let Some(stop) = next else { return };
        let (object, id) = (stop.object, stop.id);
        let mut cells = stop
            .route
            .points
            .iter()
            .map(|p| rect(p.x.min(COLS - 1), p.y.min(ROWS - 1), 1, 1));
        let Some(end) = cells.next() else { return };
        let bounds = cells.fold(end, Rect::union);
        // The centre of a long, bent route can be entirely empty.
        let target = if self.view.map.is_some_and(|m| {
            let size = m.rect(bounds.into()).size();
            let inspector = if self.prefs.right && !self.view.inspector_open {
                420.
            } else {
                0.
            };
            size.x > m.zone.width() - inspector || size.y > m.zone.height()
        }) {
            end
        } else {
            bounds
        };
        self.cancel();
        self.objects(vec![object], None);
        self.view.visited_route = Some(id);
        self.view.fit = false;
        self.view.jump = Some(target);
        self.focus = Focus::Canvas;
    }

    pub fn select_range(&mut self, r: Rect) {
        self.cell(r.origin(), false);
        self.cell(r.last(), true);
    }
    pub fn select_region(&mut self) {
        let at = self.active;
        if let Some(r) = current_region(self.sheet(), at) {
            self.select_range(r);
            self.active = at;
            self.pivot = at;
            self.cursor = at;
        }
    }
    pub fn next_corner(&mut self) {
        let Some(r) = self.selection.range() else {
            return;
        };
        let end = r.last();
        let corners = [r.origin(), pt(end.x, r.y), end, pt(r.x, end.y)];
        let current = corners
            .iter()
            .position(|p| self.sheet().cell_rect(*p).contains(self.active));
        for n in 1..=4 {
            let at = corners[(current.unwrap_or(3) + n) % 4];
            let next = self.sheet().cell_rect(at);
            if next.origin() != self.active {
                self.active = next.origin();
                self.cursor = self.active;
                self.pivot = self.active;
                self.view.jump = Some(next);
                break;
            }
        }
    }
    pub fn select_header(&mut self, axis: Axis) {
        let Some(r) = self.selection.range() else {
            return;
        };
        let active = self.active;
        if axis == Axis::Row {
            self.header(axis, r.y, r.last().y);
        } else {
            self.header(axis, r.x, r.last().x);
        }
        // The visible highlight spans the sheet. Keep the command range
        // sparse, but never discard selected cells beyond the used extent.
        self.selection = Selection::cells(self.selection.range().unwrap().union(r));
        self.active = active;
        self.pivot = active;
        self.cursor = active;
    }
    pub fn select_all(&mut self) {
        // A missed Option marquee stays unselected for Delete, but it
        // doesn't change what Select All means in cell mode.
        if self.no_selection() && !self.view.object_select {
            self.cell(self.active, false);
        }
        if let Some(selected) = self.selection.range() {
            let at = self.active;
            let r = current_region(self.sheet(), at)
                .filter(|r| *r != selected && !selected.encloses(*r))
                .unwrap_or(rect(0, 0, COLS, ROWS));
            self.select_range(r);
            self.active = at;
            self.pivot = at;
            self.cursor = at;
        } else {
            self.objects(self.sheet().order.clone(), None);
        }
    }
    pub fn cycle_object(&mut self, back: bool, first: bool) {
        let ids = &self.sheet().order;
        if ids.is_empty() {
            return;
        }
        let current = self
            .single()
            .and_then(|id| ids.iter().position(|key| *key == id));
        let i = if first {
            0
        } else if let Some(i) = current {
            if back {
                (i + ids.len() - 1) % ids.len()
            } else {
                (i + 1) % ids.len()
            }
        } else if back {
            ids.len() - 1
        } else {
            0
        };
        self.objects(vec![ids[i]], None);
        self.focus_selection();
    }
    pub fn jump_cell(&mut self, p: Point, extend: bool) {
        let p = pt(p.x.clamp(0, COLS - 1), p.y.clamp(0, ROWS - 1));
        self.cell(p, extend);
        self.view.jump = Some(self.sheet().cell_rect(p));
    }
    pub fn page(&mut self, horizontal: bool, reverse: bool, extend: bool) {
        let sign = if reverse { -1 } else { 1 };
        let delta = self.view.map.map_or(pt(20, 25), |m| {
            pt(
                (m.zone.width() / m.step()).floor().max(1.) as i32,
                (m.zone.height() / m.step()).floor().max(1.) as i32,
            )
        });
        let p = if horizontal {
            pt(delta.x * sign, 0)
        } else {
            pt(0, delta.y * sign)
        };
        self.jump_cell(self.cursor.shifted(p), extend);
    }
    pub fn advance(&mut self, tab: bool, back: bool) {
        let Some(r) = self.selection.range() else {
            return;
        };
        let sign = if back { -1 } else { 1 };
        let at = self.active;
        if r == self.sheet().cell_rect(at) || self.header.is_some() {
            self.navigate(if tab { pt(sign, 0) } else { pt(0, sign) }, false, false);
            return;
        }
        let next = next_in_range(self.sheet(), r, at, tab, back);
        self.active = next;
        self.pivot = next;
        self.cursor = next;
        self.view.jump = Some(self.sheet().cell_rect(next));
    }
    pub fn cycle_focus(&mut self, ctx: &Context, back: bool) {
        let zones = [
            (Focus::Canvas, true),
            (Focus::Left, self.prefs.left),
            (Focus::Right, self.needs_inspector()),
        ];
        let mut i = zones
            .iter()
            .position(|(z, _)| *z == self.focus)
            .unwrap_or(0);
        loop {
            i = (i + if back { 2 } else { 1 }) % zones.len();
            if zones[i].1 {
                break;
            }
        }
        ctx.memory_mut(|m| m.stop_text_input());
        self.focus = zones[i].0;
        self.focus_next = self.focus != Focus::Canvas;
        if self.focus == Focus::Canvas {
            self.focus_selection();
        }
    }
}

/// Visit only the top-left cell of each merge. Transpose for Enter and
/// reflect both axes for Shift so all four paths use one forward scan.
fn next_in_range(sheet: &Sheet, area: Rect, at: Point, tab: bool, back: bool) -> Point {
    let sign = if back { -1 } else { 1 };
    let orient = |p: Point| {
        let (x, y) = if tab { (p.x, p.y) } else { (p.y, p.x) };
        pt(x * sign, y * sign)
    };
    let span = |r: Rect| {
        let a = orient(r.origin());
        let b = orient(r.last());
        if back { (b, a) } else { (a, b) }
    };
    let (first, last) = span(area);
    let start = orient(at);
    let mut x = start.x + 1;
    let mut y = start.y;
    let mut wrapped = false;
    loop {
        // If an entire line is covered, jump to the first line on which
        // a merge ends or a selectable corner appears. Never scan its area.
        let mut next_line = if x == first.x { last.y + 1 } else { y + 1 };
        while x <= last.x {
            let point = orient(pt(x, y));
            let Some(m) = sheet.merged(point) else {
                return point;
            };
            let origin = orient(m.origin());
            if origin.y == y && (x..=last.x).contains(&origin.x) {
                return m.origin();
            }
            let (_, end) = span(m);
            x = end.x + 1;
            next_line = next_line.min(if back && origin.y > y {
                origin.y
            } else {
                end.y + 1
            });
        }
        x = first.x;
        y = next_line;
        if y > last.y {
            if wrapped {
                return at;
            }
            wrapped = true;
            y = first.y;
        }
    }
}

#[test]
fn sparse_navigation_matches_cell_order_for_adjacent_and_partly_covered_merges() {
    let mut sheet = Sheet::new("表");
    sheet.merges = vec![
        rect(2, 1, 3, 4),
        rect(5, 1, 2, 3),
        rect(1, 5, 3, 2),
        rect(4, 5, 3, 2),
    ];
    for area in [rect(1, 1, 6, 7), rect(2, 1, 5, 4), rect(3, 2, 5, 5)] {
        for tab in [false, true] {
            let mut cells: Vec<_> = area
                .cells()
                .unwrap()
                .filter(|p| sheet.cell_rect(*p).origin() == *p)
                .collect();
            if tab {
                cells.sort_by_key(|p| (p.y, p.x));
            } else {
                cells.sort_by_key(|p| (p.x, p.y));
            }
            for back in [false, true] {
                if back {
                    cells.reverse();
                }
                for (&at, &expected) in cells.iter().zip(cells.iter().cycle().skip(1)) {
                    assert_eq!(next_in_range(&sheet, area, at, tab, back), expected);
                }
            }
        }
    }
    sheet.merges = vec![rect(0, 0, 1, ROWS - 1)];
    let area = rect(0, 0, 1, ROWS);
    let last = area.last();
    assert_eq!(next_in_range(&sheet, area, pt(0, 0), true, false), last);
    assert_eq!(next_in_range(&sheet, area, last, true, true), pt(0, 0));
}
