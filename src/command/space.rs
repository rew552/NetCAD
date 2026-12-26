use crate::*;
use std::collections::{BTreeMap, HashMap, HashSet};

fn add_edge(target: &mut Style, source: &Style, mask: u8) {
    let existing = target.borders.unwrap_or(0);
    if existing == 0 {
        target.stroke.clone_from(&source.stroke);
        target.dashed = source.dashed;
        target.width = source.width;
    }
    target.borders = Some(existing | mask);
}
/// Positive count inserts before 'at'. Negative count removes [at, at+abs(count)).
#[derive(Clone, Copy)]
struct Transform {
    axis: Axis,
    at: i32,
    count: i32,
}
impl Transform {
    fn coordinate(&self, p: Point) -> i32 {
        if self.axis == Axis::Column { p.x } else { p.y }
    }
    fn across(&self, p: Point) -> i32 {
        if self.axis == Axis::Column { p.y } else { p.x }
    }
    fn position(&self, along: i32, across: i32) -> Point {
        if self.axis == Axis::Column {
            pt(along, across)
        } else {
            pt(across, along)
        }
    }
    fn deleted(&self, p: Point) -> bool {
        self.count < 0 && (self.at..self.at - self.count).contains(&self.coordinate(p))
    }
    fn shift(&self, n: i32) -> i32 {
        if n < self.at {
            n
        } else {
            (n + self.count).max(self.at)
        }
    }
    fn point(&self, p: Point) -> Point {
        if self.axis == Axis::Column {
            pt(self.shift(p.x), p.y)
        } else {
            pt(p.x, self.shift(p.y))
        }
    }
    fn interval(&self, r: Rect, stretch: bool) -> Rect {
        let p = self.point(r.origin());
        let (start, len) = if self.axis == Axis::Column {
            (r.x, r.w)
        } else {
            (r.y, r.h)
        };
        let mut out = rect(p.x, p.y, r.w, r.h);
        if stretch && (self.count < 0 || self.at < start + len) {
            let new_len = self.shift(start + len) - self.shift(start);
            if self.axis == Axis::Column {
                out.w = new_len;
            } else {
                out.h = new_len;
            }
        }
        out
    }
    fn endpoint(&self, e: &mut Endpoint, segments: &HashMap<Id, i32>) {
        match e {
            Endpoint::Free { at } => *at = self.point(*at),
            Endpoint::Anchor { shape, offset, .. } => {
                // LAN attachments are offsets from a moving origin. A grid
                // edit inside the LAN moves the attachment, not the origin.
                if let Some(&start) = segments.get(shape) {
                    *offset = self.shift(start + *offset) - self.shift(start);
                }
            }
            _ => {}
        }
    }
    fn route(&self, route: &mut Route) {
        for p in route.via.iter_mut().chain(&mut route.points) {
            *p = self.point(*p);
        }
    }
    // Keep the straight run at a stationary endpoint on its original
    // grid line. Only the bends beyond it move with the inserted cells.
    fn automatic_path(&self, points: &mut [Point], start_fixed: bool, end_fixed: bool) {
        let mut lo = 0;
        let mut hi = points.len();
        if start_fixed {
            let axis = self.coordinate(points[0]);
            while lo < hi && self.coordinate(points[lo]) == axis {
                lo += 1;
            }
        } else if end_fixed {
            let axis = self.coordinate(points[hi - 1]);
            while hi > 0 && self.coordinate(points[hi - 1]) == axis {
                hi -= 1;
            }
        }
        for p in &mut points[lo..hi] {
            *p = self.point(*p);
        }
    }
    fn tap(&self, (mut x, mut y): (f64, f64)) -> (f64, f64) {
        // A diagonal may meet the branch between grid points.
        let n = if self.axis == Axis::Column {
            &mut x
        } else {
            &mut y
        };
        if *n >= f64::from(self.at) {
            *n = (*n + f64::from(self.count)).max(f64::from(self.at));
        }
        (x, y)
    }
    fn merged_edges(&self, sheet: &Sheet) -> Result<HashMap<Point, Style>> {
        let mut edges = HashMap::new();
        if sheet.merges.is_empty() {
            return Ok(edges);
        }
        let (leading, trailing, low, high) = match self.axis {
            Axis::Row => (1, 4, 8, 2),
            Axis::Column => (8, 2, 1, 4),
        };
        // Index only sparse border cells. A merged area may span the whole sheet.
        let removed: BTreeMap<_, _> = sheet
            .cells
            .iter()
            .filter(|c| {
                self.deleted(c.at) && c.style.borders.unwrap_or(0) & (leading | trailing) != 0
            })
            .map(|c| ((self.coordinate(c.at), self.across(c.at)), &c.style))
            .collect();
        for &old in &sheet.merges {
            let next = self.interval(old, true);
            if next.w == 0 || next.h == 0 || (old.w, old.h) == (next.w, next.h) {
                continue;
            }
            let lo = self.across(old.origin());
            let hi = self.across(old.last());
            if self.count > 0 {
                for (cross, bit) in [(lo, low), (hi, high)] {
                    let side = |n| {
                        sheet
                            .cell(self.position(n, cross))
                            .map(|c| &c.style)
                            .filter(|s| s.borders.unwrap_or(0) & bit != 0)
                    };
                    let (Some(before), Some(_)) = (side(self.at - 1), side(self.at)) else {
                        continue;
                    };
                    ensure!(
                        self.count as usize + sheet.cells.len() <= MAX_CELLS,
                        "挿入後の罫線がセル数の上限を超えます"
                    );
                    for n in self.at..self.at + self.count {
                        add_edge(
                            edges.entry(self.position(n, cross)).or_default(),
                            before,
                            bit,
                        );
                    }
                    ensure!(
                        edges.len() + sheet.cells.len() <= MAX_CELLS,
                        "挿入後の罫線がセル数の上限を超えます"
                    );
                }
            } else {
                for (from, to, bit) in [
                    (old.origin(), next.origin(), leading),
                    (old.last(), next.last(), trailing),
                ] {
                    if !self.deleted(from) {
                        continue;
                    }
                    let n = self.coordinate(from);
                    for (&(_, cross), style) in removed.range((n, lo)..=(n, hi)) {
                        if style.borders.unwrap_or(0) & bit != 0 {
                            let dest = self.position(self.coordinate(to), cross);
                            add_edge(edges.entry(dest).or_default(), style, bit);
                        }
                    }
                }
            }
        }
        Ok(edges)
    }
}
impl Sheet {
    pub(super) fn space(&mut self, axis: Axis, at: i32, count: i32, confirm: bool) -> Result<()> {
        let limit = if axis == Axis::Column { COLS } else { ROWS };
        ensure!(
            (0..limit).contains(&at) && count != 0 && count.unsigned_abs() <= (limit - at) as u32,
            "行・列の範囲が不正です"
        );
        let shift = Transform { axis, at, count };
        let mut edges = shift.merged_edges(self)?;
        let mut moved = vec![];
        self.merges.retain_mut(|r| {
            let old = *r;
            *r = shift.interval(old, true);
            if r.w == 0 || r.h == 0 {
                return false;
            }
            if shift.deleted(old.origin()) {
                moved.push((old.origin(), r.origin()));
            }
            r.w > 1 || r.h > 1
        });
        let preserved: Vec<_> = moved
            .iter()
            .filter_map(|(src, dst)| {
                self.cell(*src).cloned().map(|mut c| {
                    c.at = *dst;
                    // Move the text and formatting, keeping the surviving corner's
                    // edges. The deleted outer edge is restored below.
                    c.style.borders = None;
                    let survivor = shift.position(at - count, shift.across(*dst));
                    if let Some(other) = self.cell(survivor) {
                        let mut combined = other.style.clone().with(&c.style);
                        if let Some(mask) = other.style.borders {
                            combined.borders = None;
                            add_edge(&mut combined, &other.style, mask);
                        }
                        c.style = combined;
                    }
                    c
                })
            })
            .collect();
        let sources: std::collections::HashSet<_> = moved.iter().map(|(p, _)| *p).collect();
        let destinations: std::collections::HashSet<_> = preserved.iter().map(|c| c.at).collect();
        if !confirm
            && count < 0
            && self.cells.iter().any(|c| {
                if shift.deleted(c.at) {
                    !sources.contains(&c.at)
                } else {
                    destinations.contains(&shift.point(c.at))
                }
            })
        {
            return Err(Error::confirm("削除範囲に文字または書式が含まれます"));
        }
        self.cells.retain_mut(|cell| {
            if shift.deleted(cell.at) {
                return false;
            }
            cell.at = shift.point(cell.at);
            !destinations.contains(&cell.at)
        });
        self.cells.extend(
            preserved
                .into_iter()
                .filter(|c| !c.text.is_empty() || c.style != Style::default()),
        );
        if !edges.is_empty() {
            for cell in &mut self.cells {
                if let Some(style) = edges.remove(&cell.at) {
                    add_edge(&mut cell.style, &style, style.borders.unwrap_or(0));
                }
            }
            self.cells.extend(edges.into_iter().map(|(at, style)| Cell {
                at,
                style,
                ..Default::default()
            }));
        }
        self.sort_cells();
        let mut segments = HashMap::new();
        let mut frames = HashMap::new();
        let mut fixed_ports = HashSet::new();
        for s in &mut self.shapes {
            let along_lan = s.kind == Kind::Segment && s.vertical == (axis == Axis::Row);
            if along_lan && (count < 0 || at < shift.coordinate(s.bounds.end())) {
                segments.insert(s.id, shift.coordinate(s.bounds.origin()));
            }
            let stretch = s.container || s.kind == Kind::Region || along_lan;
            let mut next = shift.interval(s.bounds, stretch);
            next.w = next.w.max(1);
            next.h = next.h.max(1);
            ensure!(
                !s.locked || next == s.bounds,
                "ロックされた図形の位置が変わります"
            );
            if !along_lan {
                frames.insert(s.id, (s.bounds, next));
            }
            // The port pitch and inset from the start of each face are
            // constant even when the opposite face of a chassis moves.
            for port in &s.ports {
                if port.side.point(s.bounds, 0) == port.side.point(next, 0) {
                    fixed_ports.insert(port.id);
                }
            }
            s.bounds = next;
        }
        // A tap stores distance as a fraction of the whole wire. Shift the
        // actual join with its cell and recompute that fraction on the new path.
        let mut taps: HashMap<Id, HashMap<u32, u32>> = HashMap::new();
        for (id, position) in self.taps_mut() {
            taps.entry(id).or_default().insert(*position, *position);
        }
        let fixed = |e: &Endpoint| match e {
            Endpoint::Anchor {
                shape,
                side,
                offset,
            } => frames
                .get(shape)
                .is_some_and(|&(a, b)| side.point(a, *offset) == side.point(b, *offset)),
            Endpoint::Port { port, .. } => fixed_ports.contains(port),
            _ => false,
        };
        for l in &mut self.links {
            // The grid may shift under two stationary ports. Moving the
            // cached path alone would displace it into a neighbouring lane.
            // Refresh still checks for newly moved obstacles.
            let automatic = l.route.via.is_empty();
            let (start_fixed, end_fixed) = (fixed(&l.start), fixed(&l.end));
            if automatic && start_fixed && end_fixed {
                continue;
            }
            ensure!(
                !l.locked
                    || l.route
                        .points
                        .iter()
                        .chain(&l.route.via)
                        .all(|&p| shift.point(p) == p),
                "ロックされた配線の位置が変わります"
            );
            shift.endpoint(&mut l.start, &segments);
            shift.endpoint(&mut l.end, &segments);
            let transform = |route: &mut Route| {
                if automatic && route.points.len() > 2 {
                    shift.automatic_path(&mut route.points, start_fixed, end_fixed);
                } else {
                    shift.route(route);
                }
            };
            // Fractions on a rigid translation are already exact. When a
            // fixed endpoint holds one run in place its displacement is zero.
            let changes_length = |points: &[Point]| {
                let delta = |p| shift.point(p).delta(p);
                let base = if automatic && (start_fixed || end_fixed) {
                    Point::default()
                } else {
                    points.first().copied().map(delta).unwrap_or_default()
                };
                points.iter().any(|&p| delta(p) != base)
            };
            if let Some(positions) = taps.get_mut(&l.id)
                && changes_length(&l.route.points)
            {
                let old = positions
                    .keys()
                    .map(|&pos| {
                        let (run, xy) = l.tap_location(pos)?;
                        Ok((pos, run, shift.tap(xy)))
                    })
                    .collect::<Result<Vec<_>>>()?;
                transform(&mut l.route);
                for (pos, run, (x, y)) in old {
                    if let Some(Endpoint::Tap { position, .. }) = l.project_tap(x, y, Some(run)) {
                        positions.insert(pos, position);
                    }
                }
            } else {
                transform(&mut l.route);
            }
            // Keep the original segment indices until all taps are mapped.
            // Removing a gap can leave several points on one straight run.
            // Preserve folds (their length matters for taps) and user vias.
            if automatic && count < 0 && l.route.points.windows(2).any(|w| w[0] == w[1]) {
                l.route.points =
                    routing::simplify(l.route.points.iter().copied(), !taps.contains_key(&l.id));
            } else {
                l.route.points.dedup();
            }
        }
        for (id, position) in self.taps_mut() {
            *position = taps[&id][position];
        }
        for b in &mut self.breakouts {
            ensure!(
                !b.locked
                    || b.ends().all(|leg| leg
                        .route
                        .points
                        .iter()
                        .chain(&leg.route.via)
                        .all(|&p| shift.point(p) == p)),
                "ロックされたブレークアウトの位置が変わります"
            );
            b.junction = shift.point(b.junction);
            for leg in b.ends_mut() {
                shift.endpoint(&mut leg.end, &segments);
                shift.route(&mut leg.route);
                leg.route.points.dedup();
            }
        }
        Ok(())
    }
}
