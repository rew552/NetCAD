use crate::*;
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
    fn endpoint(&self, e: &mut Endpoint) {
        if let Endpoint::Free { at } = e {
            *at = self.point(*at)
        }
    }
    fn route(&self, route: &mut Route) {
        for p in route.via.iter_mut().chain(&mut route.points) {
            *p = self.point(*p);
        }
        route.points.dedup();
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
        self.cells.extend(preserved);
        self.sort_cells();
        for s in &mut self.shapes {
            let stretch = s.kind == Kind::Region
                || (s.kind == Kind::Segment && s.vertical == (axis == Axis::Row));
            let mut next = shift.interval(s.bounds, stretch);
            next.w = next.w.max(1);
            next.h = next.h.max(1);
            ensure!(
                !s.locked || next == s.bounds,
                "ロックされた図形の位置が変わります"
            );
            s.bounds = next;
        }
        for l in &mut self.links {
            ensure!(
                !l.locked
                    || l.route
                        .points
                        .iter()
                        .chain(&l.route.via)
                        .all(|&p| shift.point(p) == p),
                "ロックされた配線の位置が変わります"
            );
            shift.endpoint(&mut l.start);
            shift.endpoint(&mut l.end);
            shift.route(&mut l.route);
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
                shift.endpoint(&mut leg.end);
                shift.route(&mut leg.route);
            }
        }
        Ok(())
    }
}
