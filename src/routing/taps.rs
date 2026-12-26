//! A tap is an explicit reference to a position along a link. An incidental
//! crossing never implies connectivity. Reroute parents before their branches.
use super::*;

const SCALE: u32 = 1_000_000_000;

fn length(a: Point, b: Point) -> f64 {
    (f64::from(b.x) - f64::from(a.x)).hypot(f64::from(b.y) - f64::from(a.y))
}

impl Link {
    /// Project a snapped point onto the nearest segment. Storing position as
    /// a fraction of the whole path survives a change in the number of bends.
    pub fn tap_at(&self, at: Point) -> Option<Endpoint> {
        self.tap_near(f64::from(at.x), f64::from(at.y))
    }

    /// Grid coordinates before snapping. Project onto a diagonal first so
    /// zoom cannot pull the join away from the chosen point.
    pub fn tap_near(&self, x: f64, y: f64) -> Option<Endpoint> {
        self.project_tap(x, y, None)
    }

    /// During a grid transform the original run is known, even where two
    /// segments of this same wire cross. A collapsed run maps to its vertex.
    pub(crate) fn project_tap(&self, x: f64, y: f64, run: Option<usize>) -> Option<Endpoint> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let mut total = 0.;
        let mut best = f64::INFINITY;
        let mut along = 0.;
        for (i, (a, b)) in segments(&self.route.points).enumerate() {
            let len = length(a, b);
            if run.is_some_and(|index| i != index) {
                total += len;
                continue;
            }
            if len == 0. {
                if run == Some(i) {
                    along = total;
                }
                continue;
            }
            let (dx, dy) = (
                f64::from(b.x) - f64::from(a.x),
                f64::from(b.y) - f64::from(a.y),
            );
            let (x, y) = (x - f64::from(a.x), y - f64::from(a.y));
            let t = ((x * dx + y * dy) / (len * len)).clamp(0., 1.);
            let distance = (x - t * dx).hypot(y - t * dy);
            if distance < best {
                best = distance;
                let distance_along = if axis_aligned(a, b) {
                    (t * len).round()
                } else {
                    t * len
                };
                along = total + distance_along;
            }
            total += len;
        }
        (total > 0.).then(|| Endpoint::Tap {
            link: self.id,
            position: (along / total * f64::from(SCALE)).round() as u32,
        })
    }

    pub fn tap_xy(&self, position: u32) -> Result<(f64, f64)> {
        self.tap_location(position).map(|(_, xy)| xy)
    }

    pub(crate) fn tap_location(&self, position: u32) -> Result<(usize, (f64, f64))> {
        let p = &self.route.points;
        ensure!(
            position <= SCALE && p.len() >= 2,
            "配線上の接続位置が不正です"
        );
        let total = segments(p).map(|(a, b)| length(a, b)).sum::<f64>();
        let mut remaining = total * f64::from(position) / f64::from(SCALE);
        for (i, (a, b)) in segments(p).enumerate() {
            let len = length(a, b);
            if len > 0. && remaining <= len {
                let t = remaining / len;
                let x = f64::from(a.x) * (1. - t) + f64::from(b.x) * t;
                let y = f64::from(a.y) * (1. - t) + f64::from(b.y) * t;
                // Orthogonal branches stay on the grid. Diagonals may need
                // a short join from the grid to the exact point on the line.
                let xy = if axis_aligned(a, b) {
                    (x.round(), y.round())
                } else {
                    // The stored fraction is rounded to the nearest 1/SCALE.
                    // Restore exact grid boundaries within that error only,
                    // so an insertion at the tap shifts it on both axes.
                    let error = total / (2. * f64::from(SCALE) * len);
                    let stable = |v: f64, span: u32| {
                        let tolerance = error * f64::from(span) + 4. * f64::EPSILON * v.abs();
                        if (v - v.round()).abs() <= tolerance {
                            v.round()
                        } else {
                            v
                        }
                    };
                    (stable(x, a.x.abs_diff(b.x)), stable(y, a.y.abs_diff(b.y)))
                };
                return Ok((i, xy));
            }
            remaining -= len;
        }
        let b = p[p.len() - 1];
        Ok((p.len() - 2, (f64::from(b.x), f64::from(b.y))))
    }
}

// Moving a segment changes the total length of a wire because its two
// return legs grow or shrink. Keep the tap aligned with its branch where
// a parallel segment can still accept it. Otherwise keep the path fraction.
fn projected_position(old: &[Point], new: &[Point], position: u32) -> Option<u32> {
    if position == 0 || position == SCALE {
        return None;
    }
    let mut remaining = segments(old).map(|(a, b)| length(a, b)).sum::<f64>() * f64::from(position)
        / f64::from(SCALE);
    let (index, (a, b)) = segments(old).enumerate().find(|&(_, (a, b))| {
        let d = length(a, b);
        if remaining <= d && d > 0. {
            true
        } else {
            remaining -= d;
            false
        }
    })?;
    if !axis_aligned(a, b) {
        return None;
    }
    let vertical = a.x == b.x;
    let along = |p: Point| if vertical { p.y } else { p.x };
    let across = |p: Point| if vertical { p.x } else { p.y };
    let direction = (along(b) - along(a)).signum();
    let at = along(a) + direction * remaining.round() as i32;
    let mut total = 0.;
    let mut closest = None;
    // A parallel run can move farther than another run of the same wire.
    // Prefer its original position in the sequence while the turns match.
    let heading = |(a, b): (Point, Point)| ((b.x - a.x).signum(), (b.y - a.y).signum());
    let same_turns =
        old.len() == new.len() && segments(old).map(heading).eq(segments(new).map(heading));
    for (i, (p, q)) in segments(new).enumerate() {
        let (low, high) = span(along(p), along(q));
        if across(p) == across(q)
            && (along(q) - along(p)).signum() == direction
            && (low..=high).contains(&at)
        {
            let rank = (same_turns && i != index, across(p).abs_diff(across(a)));
            if closest.is_none_or(|(best, _)| rank < best) {
                closest = Some((rank, total + f64::from(along(p).abs_diff(at))));
            }
        }
        total += length(p, q);
    }
    let (_, offset) = closest?;
    Some((offset / total * f64::from(SCALE)).round() as u32)
}

impl Sheet {
    pub(crate) fn has_taps(&self) -> bool {
        self.links
            .iter()
            .any(|l| l.start.tap_link().is_some() || l.end.tap_link().is_some())
            || self
                .breakouts
                .iter()
                .any(|b| b.ends().any(|leg| leg.end.tap_link().is_some()))
    }
    pub(crate) fn taps_mut(&mut self) -> impl Iterator<Item = (Id, &mut u32)> {
        self.links
            .iter_mut()
            .flat_map(|l| [&mut l.start, &mut l.end])
            .chain(
                self.breakouts
                    .iter_mut()
                    .flat_map(|b| b.ends_mut().map(|leg| &mut leg.end)),
            )
            .filter_map(|e| match e {
                Endpoint::Tap { link, position } => Some((*link, position)),
                _ => None,
            })
    }

    fn tap_positions(&mut self, id: Id) -> impl Iterator<Item = &mut u32> {
        self.taps_mut()
            .filter_map(move |(link, position)| (link == id).then_some(position))
    }

    pub(crate) fn reverse_taps(&mut self, id: Id) {
        for position in self.tap_positions(id) {
            *position = SCALE - *position;
        }
    }

    pub(super) fn follow_segment(&mut self, id: Id, old: &[Point], new: &[Point]) {
        // A closed path keeps both endpoints even when a single edge moves.
        // Only a full reversal has already had its tap positions reversed.
        if old.len() < 2 || new.len() < 2 || old.iter().rev().eq(new) {
            return;
        }
        let delta = new[0].delta(old[0]);
        if old.len() == new.len() && old.iter().zip(new).all(|(a, b)| b.delta(*a) == delta) {
            return;
        }
        for position in self.tap_positions(id) {
            if let Some(next) = projected_position(old, new, *position) {
                *position = next;
            }
        }
    }

    /// Iterative even for deeply nested diagrams loaded from a file.
    pub(crate) fn link_order(&self) -> Result<Vec<usize>> {
        if self
            .links
            .iter()
            .all(|l| l.start.tap_link().is_none() && l.end.tap_link().is_none())
        {
            return Ok((0..self.links.len()).collect());
        }
        let indices: HashMap<_, _> = self
            .links
            .iter()
            .enumerate()
            .map(|(i, l)| (l.id, i))
            .collect();
        let mut waiting = vec![0u8; self.links.len()];
        let mut children = vec![vec![]; self.links.len()];
        let mut order = Vec::with_capacity(self.links.len());
        for (i, l) in self.links.iter().enumerate() {
            for id in [&l.start, &l.end]
                .into_iter()
                .filter_map(Endpoint::tap_link)
            {
                let parent = indices
                    .get(&id)
                    .ok_or_else(|| Error::invalid("接続先の配線がありません"))?;
                children[*parent].push(i);
                waiting[i] += 1;
            }
            if waiting[i] == 0 {
                order.push(i);
            }
        }
        let mut n = 0;
        while n < order.len() {
            for &child in &children[order[n]] {
                waiting[child] -= 1;
                if waiting[child] == 0 {
                    order.push(child);
                }
            }
            n += 1;
        }
        ensure!(
            order.len() == self.links.len(),
            "配線を自身やその分岐先に接続することはできません"
        );
        Ok(order)
    }
}
