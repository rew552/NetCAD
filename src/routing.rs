//! Bounded deterministic Manhattan routes. Only affected paths are replaced.
use crate::*;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, HashSet},
    time::{Duration, Instant},
};

mod taps;

type Line = (Point, Point);
type Connection = (Point, Option<Side>);

impl Route {
    pub(crate) fn follows_via(&self) -> bool {
        let mut rest = self.points.as_slice();
        for (i, p) in self.via.iter().enumerate() {
            let Some(index) = rest.iter().position(|q| q == p) else {
                return false;
            };
            if i > 0
                && axis_aligned(rest[0], *p)
                && segments(&rest[..=index])
                    .map(|(a, b)| i64::from(dist(a, b)))
                    .sum::<i64>()
                    != i64::from(dist(rest[0], *p))
            {
                return false;
            }
            // Adjacent waypoints can coincide after a row/column deletion.
            rest = &rest[index..];
        }
        true
    }

    pub(crate) fn leaves_outward(&self, start: Option<Side>, end: Option<Side>) -> bool {
        let leaves = |a: Point, b: Point, side: Side| {
            let d = b.delta(a);
            pt(d.x.signum(), d.y.signum()) == side.normal()
        };
        let p = &self.points;
        let n = p.len();
        n >= 2
            && start.is_none_or(|s| leaves(p[0], p[1], s))
            && end.is_none_or(|s| leaves(p[n - 1], p[n - 2], s))
    }
}

/// Capture only the geometry needed to distinguish translated routes from
/// unaffected routes. Changing a label never requires copying the paths.
#[derive(Default)]
pub(crate) struct Before {
    bounds: HashSet<Block>,
    pub(crate) insets: HashMap<Id, Point>,
    paths: Option<HashMap<Id, Vec<Point>>>,
}
impl Before {
    pub(crate) fn new(sheet: &Sheet, shift_paths: bool) -> Self {
        Self {
            bounds: sheet.shapes.iter().flat_map(obstacles).collect(),
            insets: sheet
                .shapes
                .iter()
                .filter(|s| s.container)
                .map(|s| (s.id, s.content_area().origin().delta(s.bounds.origin())))
                .collect(),
            // Adding an obstacle or growing a port band can reroute an otherwise
            // untouched wire. Its taps still need the original segment.
            paths: (shift_paths || sheet.has_taps()).then(|| {
                sheet
                    .links
                    .iter()
                    .map(|l| (l.id, l.route.points.clone()))
                    .chain(
                        sheet
                            .breakouts
                            .iter()
                            .flat_map(|b| b.ends().map(|l| (l.id, l.route.points.clone()))),
                    )
                    .collect()
            }),
        }
    }
}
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
    simplify(path, false)
}
pub(crate) fn simplify(path: impl IntoIterator<Item = Point>, remove_folds: bool) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::new();
    for p in path {
        if out.last() == Some(&p) {
            continue;
        }
        if out.len() >= 2 {
            let a = out[out.len() - 2];
            let b = out[out.len() - 1];
            if (a.x == b.x
                && b.x == p.x
                && (remove_folds || (a.y.min(p.y)..=a.y.max(p.y)).contains(&b.y)))
                || (a.y == b.y
                    && b.y == p.y
                    && (remove_folds || (a.x.min(p.x)..=a.x.max(p.x)).contains(&b.x)))
            {
                out.pop();
                if a == p {
                    continue;
                }
            }
        }
        out.push(p);
    }
    out
}
fn dist(a: Point, b: Point) -> i32 {
    (a.x - b.x).abs() + (a.y - b.y).abs()
}
fn axis_aligned(a: Point, b: Point) -> bool {
    a.x == b.x || a.y == b.y
}
fn segments(points: &[Point]) -> impl Iterator<Item = Line> + '_ {
    points.windows(2).map(|w| (w[0], w[1]))
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Block {
    id: Id,
    bounds: Rect,
}

fn obstacles(s: &Shape) -> impl Iterator<Item = Block> {
    // A chassis leaves its interior open, but the occupied part of each
    // port row blocks routes independently of the title and child cards.
    let mut faces: [Option<Rect>; 4] = [None; 4];
    if s.container && !s.ports.is_empty() {
        for p in s.port_layout() {
            let band = &mut faces[p.side as usize];
            *band = Some(band.map_or(p.bounds, |area| area.union(p.bounds)));
        }
    }
    main_obstacle(s).into_iter().chain(
        faces
            .into_iter()
            .flatten()
            .map(|bounds| Block { id: s.id, bounds }),
    )
}

fn main_obstacle(s: &Shape) -> Option<Block> {
    if matches!(
        s.kind,
        Kind::Region
            | Kind::Segment
            | Kind::Team
            | Kind::Lag
            | Kind::Trunk
            | Kind::Line
            | Kind::Arrow
    ) {
        return None;
    }
    // Route through empty space inside equipment, but never across a title.
    // The lower grid line remains available for the first row of inner ports.
    let bounds = if s.container {
        let center = s.heading_box();
        // A left-aligned switch can leave clear lanes to its internal ports.
        // Without the document's preset, reserve the full heading when its
        // effective size or alignment could be inherited.
        let width = if s.style.align == Some(Align::Left) && s.preset.is_none() {
            let icon = !s.hide_icon && (!s.icon.is_empty() || s.asset.is_some());
            (geometry::columns(&s.central_label(None), s.font_size(None, 14)) + 2 * i32::from(icon))
                .min(center.w)
        } else {
            center.w
        };
        rect(
            center.x,
            center.y + i32::from(s.heading_bottom && center.h > 1),
            width,
            (center.h - 1).max(1),
        )
    } else {
        s.bounds
    };
    Some(Block { id: s.id, bounds })
}

struct Map {
    blocks: Vec<Rect>,
    lines: Vec<(Id, Line)>,
}
impl Map {
    fn shared_length(&self, id: Id, segment: Line) -> i32 {
        self.lines
            .iter()
            .filter(|(other, _)| *other != id)
            .map(|(_, line)| overlap(segment, *line))
            .max()
            .unwrap_or(0)
    }

    fn record(&mut self, id: Id, r: &Route) {
        self.lines.extend(segments(&r.points).map(|seg| (id, seg)));
    }
    fn new(sheet: &Sheet, blocks: &[Block]) -> Self {
        let mut map = Self {
            blocks: blocks.iter().map(|s| s.bounds).collect(),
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

    // For a fan facing a row of receivers, split the outer pairs first.
    // Only use the compact path when the whole corridor is unobstructed.
    fn fan(&self, b: &Breakout, at: Point, side: Option<Side>, outputs: &[Point]) -> Option<Route> {
        let j = b.junction;
        let n = b.direction.normal();
        let axis = |p: Point| (p.x - j.x) * n.x + (p.y - j.y) * n.y;
        let across = |p: Point| if n.x != 0 { p.y - j.y } else { p.x - j.x };
        let depth = axis(at);
        if depth < 2 || side.is_some_and(|s| s != b.direction.opposite()) {
            return None;
        }
        let offset = across(at);
        let rank = outputs
            .iter()
            .copied()
            .filter(|p| {
                axis(*p) > 0
                    && across(*p).signum() == offset.signum()
                    && across(*p).abs() > offset.abs()
            })
            .count() as i32;
        let level = (rank + 1).min(depth - 1);
        let joint = j.shifted(pt(level * n.x, level * n.y));
        let bend = if n.x != 0 {
            pt(joint.x, at.y)
        } else {
            pt(at.x, joint.y)
        };
        let tip = if side.is_some() { at.delta(n) } else { at };
        if self.blocks.iter().any(|r| hits(&[tip, bend, joint, j], *r)) {
            return None;
        }
        Some(Route {
            points: compact([at, bend, joint, j]),
            ..Default::default()
        })
    }

    // An adapter can sit just below a title. A detour along the host's
    // outline can look like part of its frame instead of a separate link.
    fn alternate_anchors(
        &self,
        sheet: &Sheet,
        link: &Link,
        initial: &Route,
    ) -> Option<(Endpoint, Endpoint, Route)> {
        let from = sheet.shape(link.start.owner()?).ok()?;
        let to = sheet.shape(link.end.owner()?).ok()?;
        let frame = sheet
            .drawing_parents()
            .ok()?
            .get(&link.id)
            .and_then(|id| sheet.shape(*id).ok())
            .map(|s| s.bounds);
        let conflicts = |route: &Route| {
            let outside = frame.is_some_and(|r| {
                route
                    .points
                    .iter()
                    .any(|p| p.x <= r.x || p.x >= r.right() || p.y <= r.y || p.y >= r.bottom())
            });
            let shared: i32 = segments(&route.points)
                .map(|seg| self.shared_length(link.id, seg))
                .sum();
            (outside, shared)
        };
        let prior = conflicts(initial);
        if !initial.unresolved && prior == (false, 0) {
            return None;
        }
        // Also try the two one-turn paths between perpendicular faces.
        let a = from.bounds.center();
        let b = to.bounds.center();
        let x = if a.x < b.x { Side::Right } else { Side::Left };
        let y = if a.y < b.y { Side::Bottom } else { Side::Top };
        let centered = Side::ALL
            .iter()
            .map(|&side| (side, side))
            .chain([(x, y.opposite()), (y, x.opposite())])
            .flat_map(|(first, last)| {
                // On odd spans choose the nearer centre. Even spans share
                // one centre, so try its neighbour on the incoming side too.
                let high = if last.horizontal() {
                    a.x > b.x
                } else {
                    a.y > b.y
                };
                let length = last.length(to.bounds);
                let mid = (length + i32::from(high)) / 2;
                let adjacent = (length >= 4 && length % 2 == 0).then_some((
                    first,
                    last,
                    mid + if high { 1 } else { -1 },
                ));
                std::iter::once((first, last, mid)).chain(adjacent)
            });
        // Project both edges of the new component onto the facing side of a
        // wide switch. More adapters can then avoid a crowded central lane.
        let projected = Side::ALL.iter().filter_map(|&first| {
            let edge = first.point(from.bounds, 0);
            let (last, offset) = if first.horizontal() {
                (x.opposite(), edge.y - to.bounds.y)
            } else {
                (y.opposite(), edge.x - to.bounds.x)
            };
            (1..last.length(to.bounds))
                .contains(&offset)
                .then_some((first, last, offset))
        });
        centered
            .chain(projected)
            .filter_map(|(first, last, offset)| {
                let start = Endpoint::Anchor {
                    shape: from.id,
                    side: first,
                    offset: first.length(from.bounds) / 2,
                };
                let end = Endpoint::Anchor {
                    shape: to.id,
                    side: last,
                    offset,
                };
                let a = sheet.resolve(&start).ok()?;
                let b = sheet.resolve(&end).ok()?;
                let route = self.route(link.id, a, b, link.mode, &link.route).ok()?;
                if route.unresolved || !route.leaves_outward(a.1, b.1) {
                    return None;
                }
                let cost = conflicts(&route);
                let length: i32 = segments(&route.points).map(|(a, b)| dist(a, b)).sum();
                let rank = (cost, route.points.len(), length);
                (initial.unresolved || cost < prior).then_some((rank, (start, end, route)))
            })
            .min_by_key(|(rank, _)| *rank)
            .map(|(_, best)| best)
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
        // On a one-cell gap the two outward leads are the same segment.
        // Only an obstacle spanning both ends can block its interior.
        if prior.via.is_empty() && start == b.0 && finish == a.0 && a.0 != b.0 {
            return Ok(Route {
                points: vec![a.0, b.0],
                unresolved: self.blocks.iter().any(|r| r.covers(a.0) && r.covers(b.0)),
                ..Default::default()
            });
        }
        let mut result = vec![a.0];
        if start != a.0 {
            result.push(start);
        }
        let deadline = Instant::now() + Duration::from_millis(24);
        let mut from = start;
        for (i, &to) in prior.via.iter().chain(std::iter::once(&finish)).enumerate() {
            // A dragged segment is stored as two consecutive aligned waypoints.
            // Sharing a line is preferable to undoing the user's adjustment.
            if i > 0 && i < prior.via.len() && axis_aligned(from, to) {
                fail |= self.blocks.iter().any(|r| intersects((from, to), *r));
                if from != to {
                    result.push(to);
                }
                from = to;
                continue;
            }
            let leads = if prior.via.is_empty() {
                (a.0, b.0)
            } else {
                (from, to)
            };
            let (points, ok) = self.between(id, (from, to), leads, prior, deadline);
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
        (a, b): Line,
        leads: Line,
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
            // compact removes straight runs. A remaining collinear triple
            // doubles back and would count the same old segment as reused twice.
            // A container has no solid wall to stop a path from turning
            // back along the one-cell lead outside the search interval.
            if overlap((leads.0, a), (a, path[1])) > 0
                || overlap((b, leads.1), (b, path[path.len() - 2])) > 0
                || path.windows(3).any(|w| axis_aligned(w[0], w[2]))
                || path.iter().any(|p| !p.inside())
                || self.blocks.iter().any(|r| hits(&path, *r))
            {
                return;
            }
            let len: i32 = segments(&path).map(|(p, q)| dist(p, q)).sum();
            let mut shared = 0;
            let mut reused = 0;
            for seg in segments(&path) {
                shared += self.shared_length(id, seg);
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
        match self.search(a, b, leads, deadline) {
            Some(v) => (v, true),
            None => (fallback(), false),
        }
    }
    fn search(&self, a: Point, b: Point, leads: Line, deadline: Instant) -> Option<Vec<Point>> {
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
                if (p == a && q == leads.0)
                    || (q == b && p == leads.1)
                    || !q.inside()
                    || self.blocks.iter().any(|r| r.covers(q))
                {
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
    /// For a new wire between two chosen components, prefer a free column
    /// between their facing edges. Existing wire anchors are handled separately.
    pub fn part_link(&self, hint: &parts::Connection, from: &Shape, to: &Shape) -> Link {
        let (a, b) = (from.bounds, to.bounds);
        let left = a.x.max(b.x + 1);
        let right = a.right().min(b.right() - 1);
        if left <= right && (a.bottom() < b.y || b.bottom() < a.y) {
            let (side, y1, y2) = if a.bottom() < b.y {
                (Side::Bottom, a.bottom(), b.y)
            } else {
                (Side::Top, a.y, b.bottom())
            };
            let clear = |&x: &i32| {
                let lane = (pt(x, y1), pt(x, y2));
                let blocked = self
                    .shapes
                    .iter()
                    .filter(|s| s.id != from.id && s.id != to.id)
                    .flat_map(obstacles)
                    .any(|s| intersects(lane, s.bounds));
                let paths = self.links.iter().map(|l| &l.route).chain(
                    self.breakouts
                        .iter()
                        .flat_map(Breakout::ends)
                        .map(|l| &l.route),
                );
                !blocked
                    && !paths
                        .flat_map(|r| segments(&r.points))
                        .any(|s| overlap(lane, s) > 0)
            };
            let center = a.center().x;
            // Bound the search even for wide user-defined components.
            let columns = [center.clamp(left, right), (left + right) / 2, left, right];
            // With no free column, retain the centre projection so the
            // router can turn around an intervening card on either side.
            if let Some(x) = columns
                .into_iter()
                .find(clear)
                .or_else(|| (left..=right).contains(&center).then_some(center))
            {
                return hint.link(
                    Endpoint::Anchor {
                        shape: from.id,
                        side,
                        offset: x - a.x,
                    },
                    Endpoint::Anchor {
                        shape: to.id,
                        side: side.opposite(),
                        offset: x - b.x,
                    },
                );
            }
        }
        hint.link(
            from.anchor_towards(b.center()),
            to.anchor_towards(a.center()),
        )
    }

    pub(crate) fn refresh(
        &mut self,
        before: Option<&Before>,
        presets: &[Preset],
        auto_link: Option<Id>,
    ) -> Result<()> {
        if self.links.is_empty() && self.breakouts.is_empty() {
            return Ok(());
        }
        let blocks: Vec<_> = self.shapes.iter().flat_map(obstacles).collect();
        let changed: Vec<_> = blocks
            .iter()
            .copied()
            .filter(|s| before.is_some_and(|old| !old.bounds.contains(s)))
            .collect();
        let mut vacated = vec![];
        if let Some(old) = before
            && (self.links.iter().any(|l| l.route.unresolved)
                || self
                    .breakouts
                    .iter()
                    .any(|b| b.ends().any(|leg| leg.route.unresolved)))
        {
            let current = blocks.iter().copied().collect();
            vacated.extend(old.bounds.difference(&current).map(|s| s.bounds));
        }
        let mut map = Map::new(self, &blocks);
        let needs = |id: Id,
                     r: &Route,
                     a: Connection,
                     b: Connection,
                     mode: PathMode,
                     owners: (Option<Id>, Option<Id>)| {
            if r.points.len() < 2 || r.points.first() != Some(&a.0) || r.points.last() != Some(&b.0)
            {
                return true;
            }
            if mode == PathMode::Straight {
                return false;
            }
            let moved = before.and_then(|p| p.paths.as_ref()).is_some_and(|paths| {
                paths
                    .get(&id)
                    .is_none_or(|old| *old != r.points && !old.iter().rev().eq(&r.points))
            });
            if r.unresolved {
                return moved
                    || vacated.iter().any(|r0| hits(&r.points, *r0))
                    || changed.iter().any(|s| {
                        owners.0 == Some(s.id)
                            || owners.1 == Some(s.id)
                            || hits(&r.points, s.bounds)
                    });
            }
            if !r.leaves_outward(a.1, b.1) || !r.follows_via() {
                return true;
            }
            let check = if moved { &blocks } else { &changed };
            check.iter().any(|s| {
                // The first and last outward segments necessarily touch the
                // respective owners. Other segments still have to clear them.
                let first = usize::from(owners.0 == Some(s.id));
                let last = r.points.len() - usize::from(owners.1 == Some(s.id));
                let path = &r.points[first..last];
                match path {
                    [p] => s.bounds.covers(*p),
                    _ => hits(path, s.bounds),
                }
            })
        };
        for i in self.link_order()? {
            let l = &self.links[i];
            let a = self.resolve(&l.start)?;
            let b = self.resolve(&l.end)?;
            if l.locked && !l.route.points.is_empty() {
                ensure!(
                    l.route.points.first() == Some(&a.0) && l.route.points.last() == Some(&b.0),
                    "接続中の配線のロックを解除してください"
                );
                continue;
            }
            if needs(
                l.id,
                &l.route,
                a,
                b,
                l.mode,
                (l.start.owner(), l.end.owner()),
            ) {
                let id = l.id;
                let mut route = map.route(id, a, b, l.mode, &l.route)?;
                // Only the new connection made by PlacePartConnected is free
                // to change sides. Never move a user's existing anchors.
                if Some(id) == auto_link
                    && (route.unresolved || route.points.len() > 3)
                    && let Some((start, end, alternate)) = map.alternate_anchors(self, l, &route)
                {
                    self.links[i].start = start;
                    self.links[i].end = end;
                    route = alternate;
                }
                map.lines.retain(|(other, _)| *other != id);
                map.record(id, &route);
                if let Some(old) = before.and_then(|prior| prior.paths.as_ref()?.get(&id)) {
                    // A grid edit has already transformed the cached route and
                    // its taps. A rewire instead cleared the cached points.
                    let prior = std::mem::take(&mut self.links[i].route.points);
                    let from = if prior.len() >= 2 { &prior } else { old };
                    self.follow_segment(id, from, &route.points);
                }
                self.links[i].route = route;
            }
        }
        let mut branches = HashMap::new();
        for b in &self.breakouts {
            let targets = b
                .outputs
                .iter()
                .map(|leg| self.resolve(&leg.end))
                .collect::<Result<Vec<_>>>()?;
            let outputs = targets.iter().map(|a| a.0).collect::<Vec<_>>();
            for (leg, a) in b
                .ends()
                .zip(std::iter::once(self.resolve(&b.input.end)?).chain(targets))
            {
                let input = leg.id == b.input.id;
                let joint = (
                    b.junction,
                    Some(if input {
                        b.direction.opposite()
                    } else {
                        b.direction
                    }),
                );
                if b.locked && !leg.route.points.is_empty() {
                    ensure!(
                        leg.route.points.first() == Some(&a.0)
                            && leg.route.points.last() == Some(&joint.0),
                        "接続中の分岐配線のロックを解除してください"
                    );
                    continue;
                }
                if needs(
                    leg.id,
                    &leg.route,
                    a,
                    joint,
                    PathMode::Orthogonal,
                    (leg.end.owner(), None),
                ) {
                    let fan = if input || !leg.route.via.is_empty() {
                        None
                    } else {
                        map.fan(b, a.0, a.1, &outputs)
                    };
                    let route = if let Some(r) = fan {
                        r
                    } else {
                        map.route(leg.id, a, joint, PathMode::Orthogonal, &leg.route)?
                    };
                    map.lines.retain(|(id, _)| *id != leg.id);
                    map.record(leg.id, &route);
                    branches.insert(leg.id, route);
                }
            }
        }
        for b in &mut self.breakouts {
            for leg in b.ends_mut() {
                if let Some(r) = branches.remove(&leg.id) {
                    leg.route = r;
                }
            }
        }
        self.refresh_bundle_anchors(presets);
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
