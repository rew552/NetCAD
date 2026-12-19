//! Bounded deterministic Manhattan routes. Only affected paths are replaced.
use crate::*;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, HashSet},
    time::{Duration, Instant},
};

type Line = (Point, Point);
fn span(a: i32, b: i32) -> (i32, i32) {
    (a.min(b), a.max(b))
}
fn intersects((a, b): Line, r: Rect) -> bool {
    let (x1, x2) = span(a.x, b.x);
    let (y1, y2) = span(a.y, b.y);
    x1 <= r.right() && r.x <= x2 && y1 <= r.bottom() && r.y <= y2
}
pub fn hits(points: &[Point], r: Rect) -> bool {
    points.windows(2).any(|p| intersects((p[0], p[1]), r))
}
fn overlap((a, b): Line, (c, d): Line) -> i32 {
    let common = |a, b, c, d| {
        let (p, q) = span(a, b);
        let (r, s) = span(c, d);
        (q.min(s) - p.max(r)).max(0)
    };
    if a.x == b.x && c.x == d.x && a.x == c.x {
        common(a.y, b.y, c.y, d.y)
    } else if a.y == b.y && c.y == d.y && a.y == c.y {
        common(a.x, b.x, c.x, d.x)
    } else {
        0
    }
}
fn compact(path: impl IntoIterator<Item = Point>) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::new();
    for p in path {
        if out.last() == Some(&p) {
            continue;
        }
        if out.len() >= 2 {
            let a = out[out.len() - 2];
            let b = out[out.len() - 1];
            if (a.x == b.x && b.x == p.x && (a.y.min(p.y)..=a.y.max(p.y)).contains(&b.y))
                || (a.y == b.y && b.y == p.y && (a.x.min(p.x)..=a.x.max(p.x)).contains(&b.x))
            {
                out.pop();
            }
        }
        out.push(p);
    }
    out
}
fn dist(a: Point, b: Point) -> i32 {
    (a.x - b.x).abs() + (a.y - b.y).abs()
}
fn segments(points: &[Point]) -> impl Iterator<Item = Line> + '_ {
    points.windows(2).map(|w| (w[0], w[1]))
}
fn obstacle(s: &Shape) -> bool {
    !matches!(
        s.kind,
        Kind::Region | Kind::Segment | Kind::Team | Kind::Lag | Kind::Line | Kind::Arrow
    )
}

struct Map {
    blocks: Vec<Rect>,
    lines: Vec<(Id, Line)>,
}
impl Map {
    fn record(&mut self, id: Id, r: &Route) {
        self.lines.extend(segments(&r.points).map(|seg| (id, seg)));
    }
    fn new(sheet: &Sheet) -> Self {
        let mut map = Self {
            blocks: sheet
                .shapes
                .iter()
                .filter(|s| obstacle(s))
                .map(|s| s.bounds)
                .collect(),
            lines: vec![],
        };
        for l in &sheet.links {
            map.record(l.id, &l.route);
        }
        for b in &sheet.breakouts {
            for leg in b.ends() {
                map.record(leg.id, &leg.route);
            }
        }
        map
    }

    fn route(
        &self,
        id: Id,
        a: (Point, Option<Side>),
        b: (Point, Option<Side>),
        mode: PathMode,
        prior: &Route,
    ) -> Result<Route> {
        ensure!(
            a.0.inside()
                && b.0.inside()
                && prior.via.len() <= 256
                && prior.via.iter().all(|p| p.inside()),
            "端点か経由点の範囲を確認してください"
        );
        if mode == PathMode::Straight {
            return Ok(Route {
                points: vec![a.0, b.0],
                ..Default::default()
            });
        }
        let mut fail = false;
        let mut tip = |(p, side): (Point, Option<Side>)| {
            if let Some(side) = side {
                let next = p.shifted(side.normal());
                if next.inside() {
                    return next;
                }
                fail = true;
            }
            p
        };
        let start = tip(a);
        let finish = tip(b);
        let mut result = vec![a.0];
        if start != a.0 {
            result.push(start);
        }
        let deadline = Instant::now() + Duration::from_millis(24);
        let mut from = start;
        for &to in prior.via.iter().chain(std::iter::once(&finish)) {
            let (points, ok) = self.between(id, from, to, prior, deadline);
            fail |= !ok;
            result.extend(points.into_iter().skip(1));
            from = to;
        }
        if finish != b.0 {
            result.push(b.0);
        }
        // Keep all explicit waypoints as independently draggable handles.
        if prior.via.is_empty() {
            result = compact(result);
        }
        if result.len() == 1 {
            result.push(b.0);
        }
        Ok(Route {
            points: result,
            via: prior.via.clone(),
            unresolved: fail,
        })
    }
    fn between(
        &self,
        id: Id,
        a: Point,
        b: Point,
        prior: &Route,
        deadline: Instant,
    ) -> (Vec<Point>, bool) {
        let fallback = || compact([a, pt(b.x, a.y), b]);
        if self.blocks.iter().any(|r| r.covers(a) || r.covers(b)) {
            return (fallback(), false);
        }
        if a == b {
            return (vec![a], true);
        }
        if Instant::now() >= deadline {
            return (fallback(), false);
        }
        let mut xs = vec![(a.x + b.x) / 2, a.x - 1, a.x + 1, b.x - 1, b.x + 1];
        let mut ys = vec![(a.y + b.y) / 2, a.y - 1, a.y + 1, b.y - 1, b.y + 1];
        for r in self
            .blocks
            .iter()
            .filter(|r| intersects((a, b), **r))
            .take(40)
        {
            xs.extend([r.x - 1, r.right() + 1]);
            ys.extend([r.y - 1, r.bottom() + 1]);
        }
        let mut best = None;
        let mut score = (i32::MAX, i32::MAX, usize::MAX, i32::MAX);
        let mut consider = |path: Vec<Point>| {
            if path.iter().any(|p| !p.inside()) || self.blocks.iter().any(|r| hits(&path, *r)) {
                return;
            }
            let len: i32 = segments(&path).map(|(p, q)| dist(p, q)).sum();
            let mut shared = 0;
            let mut reused = 0;
            for seg in segments(&path) {
                shared += self
                    .lines
                    .iter()
                    .filter(|(other, _)| *other != id)
                    .map(|(_, l)| overlap(seg, *l))
                    .max()
                    .unwrap_or(0);
                reused += segments(&prior.points)
                    .map(|l| overlap(seg, l))
                    .max()
                    .unwrap_or(0);
            }
            let cost = (-reused, shared, path.len(), len);
            if cost < score {
                score = cost;
                best = Some(path);
            }
        };
        consider(fallback());
        consider(compact([a, pt(a.x, b.y), b]));
        for x in xs {
            consider(compact([a, pt(x, a.y), pt(x, b.y), b]));
        }
        for y in ys {
            consider(compact([a, pt(a.x, y), pt(b.x, y), b]));
        }
        if let Some(path) = best {
            return (path, true);
        }
        // Complex paths which need more than two bends.
        match self.search(a, b, deadline) {
            Some(v) => (v, true),
            None => (fallback(), false),
        }
    }
    fn search(&self, a: Point, b: Point, deadline: Instant) -> Option<Vec<Point>> {
        let mut frontier = BinaryHeap::new();
        let mut prev = HashMap::new();
        let mut costs = HashMap::new();
        let start = (a, 4usize);
        frontier.push(Reverse((dist(a, b), 0, start)));
        costs.insert(start, 0);
        for k in 0..8192 {
            if k % 32 == 0 && Instant::now() >= deadline {
                return None;
            }
            let Reverse((_, cost, state @ (p, last))) = frontier.pop()?;
            if p == b {
                let mut path = vec![p];
                let mut cur = state;
                while cur != start {
                    cur = *prev.get(&cur)?;
                    path.push(cur.0);
                }
                return Some(compact(path.into_iter().rev()));
            }
            if cost > costs[&state] {
                continue;
            }
            for side in Side::ALL {
                let q = p.shifted(side.normal());
                let way = *side as usize;
                if !q.inside() || self.blocks.iter().any(|r| r.covers(q)) {
                    continue;
                }
                let new_cost = cost + 1 + if last != 4 && last != way { 4 } else { 0 };
                let next = (q, way);
                if costs.get(&next).is_some_and(|old| *old <= new_cost) {
                    continue;
                }
                costs.insert(next, new_cost);
                prev.insert(next, state);
                frontier.push(Reverse((new_cost + dist(q, b), new_cost, next)));
            }
        }
        None
    }
}

impl Sheet {
    /// Pass the IDs of just-added or moved obstacles. Endpoint changes are detected separately.
    pub(crate) fn refresh(&mut self, changed: &[Id]) -> Result<()> {
        if self.links.is_empty() && self.breakouts.is_empty() {
            return Ok(());
        }
        let changed: HashSet<_> = changed.iter().copied().collect();
        let blocks: Vec<_> = self
            .shapes
            .iter()
            .filter(|s| changed.contains(&s.id) && obstacle(s))
            .collect();
        let mut map = Map::new(self);
        let needs = |r: &Route, a: Point, b: Point| {
            r.points.first() != Some(&a) || r.points.last() != Some(&b)
        };
        let mut updates = vec![];
        for (i, l) in self.links.iter().enumerate() {
            let a = self.resolve(&l.start)?;
            let b = self.resolve(&l.end)?;
            let blocked = l.mode == PathMode::Orthogonal
                && blocks.iter().any(|s| {
                    Some(s.id) != l.start.owner()
                        && Some(s.id) != l.end.owner()
                        && hits(&l.route.points, s.bounds)
                });
            if needs(&l.route, a.0, b.0) || blocked {
                let route = map.route(l.id, a, b, l.mode, &l.route)?;
                map.lines.retain(|(id, _)| *id != l.id);
                map.record(l.id, &route);
                updates.push((i, route));
            }
        }
        let mut branches = HashMap::new();
        for b in &self.breakouts {
            for leg in b.ends() {
                let a = self.resolve(&leg.end)?;
                if needs(&leg.route, a.0, b.junction)
                    || blocks
                        .iter()
                        .any(|s| Some(s.id) != leg.end.owner() && hits(&leg.route.points, s.bounds))
                {
                    let route = map.route(
                        leg.id,
                        a,
                        (b.junction, None),
                        PathMode::Orthogonal,
                        &leg.route,
                    )?;
                    map.lines.retain(|(id, _)| *id != leg.id);
                    map.record(leg.id, &route);
                    branches.insert(leg.id, route);
                }
            }
        }
        for (i, r) in updates {
            self.links[i].route = r;
        }
        for b in &mut self.breakouts {
            for leg in b.ends_mut() {
                if let Some(r) = branches.remove(&leg.id) {
                    leg.route = r;
                }
            }
        }
        Ok(())
    }
    pub(crate) fn clamp_anchors(&mut self) {
        let clamp = |e: &mut Endpoint| {
            if let Endpoint::Anchor {
                shape,
                side,
                offset,
            } = e
                && let Some(s) = self.shapes.iter().find(|s| s.id == *shape)
            {
                if s.kind == Kind::Segment && (s.vertical == side.horizontal() || s.thin) {
                    *side = if s.vertical { Side::Left } else { Side::Top };
                }
                *offset = (*offset).min(side.length(s.bounds));
            }
        };
        for l in &mut self.links {
            clamp(&mut l.start);
            clamp(&mut l.end);
        }
        for b in &mut self.breakouts {
            for leg in b.ends_mut() {
                clamp(&mut leg.end);
            }
        }
    }
}
