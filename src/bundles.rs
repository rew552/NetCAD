//! LAG and team marks follow the final routes. They never participate in routing.
use crate::*;
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub(crate) struct Mark {
    pub area: Rect,
    pub leader: Option<Point>,
}

impl From<Rect> for Mark {
    fn from(area: Rect) -> Self {
        Self { area, leader: None }
    }
}

pub(crate) fn label_height(name: &str, size: u8) -> f32 {
    let lines = name.split('\n').count() as f32;
    f32::from(size) * (1.45 + 1.22 * (lines - 1.))
}

impl Sheet {
    pub(crate) fn bundle_layout(&self, presets: &[Preset]) -> HashMap<Id, Vec<Mark>> {
        let mut result = HashMap::new();
        if !self.shapes.iter().any(|s| s.kind.is_bundle()) {
            return result;
        }
        let mut taken = Vec::new();
        for s in &self.shapes {
            if s.container {
                let mut title = s.center_box();
                title.h = s.heading_rows();
                taken.push(title);
                taken.extend(s.port_layout().iter().map(|p| p.bounds));
            } else if s.kind == Kind::Region {
                taken.push(Rect { h: 1, ..s.bounds });
            } else if !s.kind.is_bundle() || s.manual_bundle {
                taken.push(s.bounds);
            }
        }
        let links: HashMap<_, _> = self.links.iter().map(|l| (l.id, l)).collect();
        for s in self.shapes.iter().filter(|s| s.kind.is_bundle()) {
            let members: Vec<_> = s
                .members
                .iter()
                .filter_map(|id| links.get(id).copied())
                .collect();
            let preset = s.preset.and_then(|id| presets.iter().find(|p| p.id == id));
            let size = s.font_size(preset, 13);
            let name = s.central_label(preset);
            let w = geometry::columns(&name, size).clamp(2, COLS);
            let h =
                (((label_height(&name, size) + 4.) / geometry::PITCH).ceil() as i32).clamp(1, ROWS);
            let marks = if s.manual_bundle || members.len() < 2 {
                vec![s.bounds.into()]
            } else if let Some(r) = self.enclosure(&members, w, h, &taken) {
                taken.push(r);
                vec![r.into()]
            } else {
                members
                    .iter()
                    .map(|l| {
                        let mark = self.badge(l, w, h, &taken);
                        taken.push(mark.area);
                        mark
                    })
                    .collect()
            };
            result.insert(s.id, marks);
        }
        result
    }

    // Use a real mark for operations that need one origin (movement, coordinates,
    // find, paste). The space between distant marks does not belong to the group.
    pub(crate) fn refresh_bundle_anchors(&mut self, presets: &[Preset]) {
        let layout = self.bundle_layout(presets);
        for s in &mut self.shapes {
            if let Some(first) = layout.get(&s.id).and_then(|v| v.first()) {
                s.bounds = first.area;
            }
        }
    }

    fn obstructed(&self, r: Rect, taken: &[Rect], skip: &[&Link]) -> bool {
        !r.valid()
            || taken.iter().any(|b| b.intersects(r))
            || self
                .links
                .iter()
                .any(|l| !skip.iter().any(|m| m.id == l.id) && routing::hits(&l.route.points, r))
            || self
                .breakouts
                .iter()
                .flat_map(Breakout::ends)
                .any(|b| routing::hits(&b.route.points, r))
    }

    fn enclosure(
        &self,
        members: &[&Link],
        width: i32,
        height: i32,
        taken: &[Rect],
    ) -> Option<Rect> {
        // At most seven different lanes fit inside an eight-cell enclosure.
        if members.len() > 7 || width > 8 || height > 8 {
            return None;
        }
        for (a, b) in runs(members[0]) {
            let vertical = a.x == b.x;
            if !vertical && a.y != b.y {
                continue;
            }
            let axes = |p: Point| if vertical { (p.x, p.y) } else { (p.y, p.x) };
            let (origin, from) = axes(a);
            let (_, to) = axes(b);
            let len = if vertical { height.max(2) } else { width };
            let lo = from.min(to) + 1;
            let hi = from.max(to) - len - 1;
            if lo > hi {
                continue;
            }
            let mut starts = samples(lo, hi).to_vec();
            let mut paths = Vec::new();
            for link in &members[1..] {
                let mut rails = Vec::new();
                for pair in link.route.points.windows(2) {
                    let (at, c) = axes(pair[0]);
                    let (end, d) = axes(pair[1]);
                    let first = lo.max(c.min(d) + 1);
                    let last = hi.min(c.max(d) - len - 1);
                    if at == end && (origin - at).abs() <= 6 && first <= last {
                        rails.push((at, first, last));
                        starts.extend(samples(first, last));
                    }
                }
                if rails.is_empty() {
                    break;
                }
                paths.push(rails);
            }
            if paths.len() + 1 != members.len() {
                continue;
            }
            'position: for start in starts {
                let mut lanes = vec![origin];
                for path in &paths {
                    let Some(&(at, ..)) = path
                        .iter()
                        .filter(|&&(at, c, d)| c <= start && start <= d && !lanes.contains(&at))
                        .min_by_key(|&&(at, ..)| (at - origin).abs())
                    else {
                        continue 'position;
                    };
                    lanes.push(at);
                }
                lanes.sort_unstable();
                if lanes.windows(2).any(|w| w[1] - w[0] > 2) {
                    continue;
                }
                let span = lanes.last()? - lanes[0] + 2;
                if span > 8 {
                    continue;
                }
                let area = if vertical {
                    rect(
                        lanes[0] - 1 - (width - span).max(0) / 2,
                        start,
                        span.max(width),
                        len,
                    )
                } else {
                    rect(
                        start,
                        lanes[0] - 1 - (height - span).max(0) / 2,
                        len,
                        span.max(height),
                    )
                };
                if !self.obstructed(area, taken, members) {
                    return Some(area);
                }
            }
        }
        None
    }

    fn badge(&self, member: &Link, w: i32, h: i32, taken: &[Rect]) -> Mark {
        // Keep vertical runs centred under the text on a whole-cell grid.
        let w = (w + w % 2).min(COLS);
        let mut fallback = None;
        for (a, b) in runs(member) {
            let points = [50, 33, 67, 20, 80]
                .map(|k| pt(a.x + (b.x - a.x) * k / 100, a.y + (b.y - a.y) * k / 100));
            for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1)] {
                for p in points {
                    let r = rect(
                        (p.x - w / 2 + dx * (w / 2 + 1)).clamp(0, COLS - w),
                        (p.y - h / 2 + (h / 2 + 2) * dy).clamp(0, ROWS - h),
                        w,
                        h,
                    );
                    let mark = Mark {
                        area: r,
                        leader: (!r.covers(p)).then_some(p),
                    };
                    if !self.obstructed(r, taken, &[member]) {
                        return mark;
                    }
                    if fallback.is_none() && !taken.iter().any(|t| t.intersects(r)) {
                        fallback = Some(mark);
                    }
                }
            }
        }
        fallback.unwrap_or_else(|| {
            let p = member.route.points.first().copied().unwrap_or_default();
            rect(p.x.clamp(0, COLS - w), p.y.clamp(0, ROWS - h), w, h).into()
        })
    }
}

fn runs(l: &Link) -> Vec<(Point, Point)> {
    let mut parts: Vec<_> = l.route.points.windows(2).map(|w| (w[0], w[1])).collect();
    parts.sort_by_key(|(a, b)| std::cmp::Reverse(a.x.abs_diff(b.x) + a.y.abs_diff(b.y)));
    parts
}

// No iteration over a potentially million-row span.
fn samples(lo: i32, hi: i32) -> [i32; 5] {
    let mid = (lo + hi) / 2;
    [mid, (lo + mid) / 2, (mid + hi) / 2, lo, hi]
}
