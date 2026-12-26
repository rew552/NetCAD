//! All design coordinates are whole cells. Text is estimated conservatively in logical pixels.
use crate::*;
use unicode_width::UnicodeWidthStr;

pub const PITCH: f32 = 24.;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PortBox {
    pub id: Id,
    pub bounds: Rect,
    pub point: Point,
    pub side: Side,
    pub angle: i16,
}

pub fn text_width(s: &str, size: u8) -> f32 {
    s.lines()
        .map(|line| {
            // Preserve Unicode cluster widths while reserving space for broad
            // glyphs in predominantly uppercase network and interface names.
            let extra: f32 = line
                .bytes()
                .map(|b| match b {
                    b'M' | b'W' | b'@' | b'%' => 0.50,
                    b'w' | b'm' => 0.38,
                    b' ' => -0.12,
                    b'I' | b'i' | b'l' => 0.,
                    b'A'..=b'Z' => 0.22,
                    b'0'..=b'9' | b'a'..=b'z' => 0.08,
                    _ => 0.,
                })
                .sum();
            (line.width_cjk() as f32 * 0.58 + extra) * size as f32
        })
        .fold(0., f32::max)
}
pub fn columns(s: &str, size: u8) -> i32 {
    ((text_width(s, size) + 18.) / PITCH).ceil() as i32
}
/// Convert decimal digits only. In particular, preserve interface prefixes,
/// leading zeroes, separators, Japanese names and all other user text.
pub fn halfwidth_digits(value: &str) -> std::borrow::Cow<'_, str> {
    if !value.contains(|c| matches!(c, '０'..='９')) {
        return value.into();
    }
    value
        .chars()
        .map(|c| match c {
            '０'..='９' => char::from(b'0' + (c as u32 - '０' as u32) as u8),
            _ => c,
        })
        .collect::<String>()
        .into()
}

pub fn port_series(prefix: &str, start: &str, count: u16) -> Result<Vec<String>> {
    ensure!(
        (1..=MAX_PORTS).contains(&(count as usize)),
        "ポート数は1〜{MAX_PORTS}です"
    );
    ensure!(
        !prefix.contains(['\n', '\r']) && !start.contains(['\n', '\r']),
        "ポート名に改行は使えません"
    );
    crate::validation::text(prefix, 128)?;
    crate::validation::text(start, 128)?;
    let prefix = halfwidth_digits(prefix);
    let start = halfwidth_digits(start);
    let head = start.trim_end_matches(|c: char| c.is_ascii_digit());
    let tail = &start[head.len()..];
    if count == 1 && tail.is_empty() {
        return Ok(vec![format!("{prefix}{start}")]);
    }
    let n = tail
        .parse::<u64>()
        .map_err(|_| Error::invalid("連番の開始番号は数字で終えてください"))?;
    ensure!(
        n.checked_add(u64::from(count - 1)).is_some(),
        "連番が上限を超えています"
    );
    Ok((0..count)
        .map(|i| {
            format!(
                "{prefix}{head}{:0width$}",
                n + u64::from(i),
                width = tail.len()
            )
        })
        .collect())
}
impl Shape {
    pub fn font_size(&self, preset: Option<&Preset>, fallback: u8) -> u8 {
        self.style
            .size
            .or_else(|| preset.and_then(|p| p.style.size))
            .unwrap_or(fallback)
    }
    /// The network label is derived at display time, including for connection
    /// menus where a segment with no custom title still needs a name.
    pub fn segment_label(&self, preset: Option<&Preset>) -> String {
        let mut parts = palette::network_parts(preset, &self.attrs);
        if parts.is_empty() && self.name.is_empty() {
            if let Some(subnet) = palette::network_value(preset, &self.attrs, "subnet")
                .filter(|s| !s.trim().is_empty())
            {
                return subnet.to_owned();
            }
            if self.attrs.contains_key("vlan") || self.attrs.contains_key("network") {
                return "VLAN 未指定".into();
            }
            if let Some(p) = preset.filter(|p| p.category == Category::Network) {
                return p.name.clone();
            }
        }
        if !self.name.is_empty() && !parts.contains(&self.name) && parts.join("  ") != self.name {
            parts.insert(0, self.name.clone());
        }
        parts.join("  ")
    }
    pub fn central_label(&self, preset: Option<&Preset>) -> String {
        let mut label = self.name.clone();
        if self.show_details {
            // System names belong in the inventory and legend. On the
            // drawing keep only explicit titles and address information.
            for key in [
                "role", "model", "vlan", "subnet", "ip", "protocol", "path", "policy", "lun",
                "notes",
            ] {
                if let Some(s) = self
                    .attrs
                    .get(key)
                    .or_else(|| preset.and_then(|p| p.attrs.get(key)))
                    .filter(|s| !s.is_empty())
                {
                    if self.kind == Kind::Segment
                        && (self.name == *s || key == "vlan" && self.name == format!("VLAN {s}"))
                    {
                        continue;
                    }
                    if self.logical_role == Some(LogicalRole::Interface)
                        && key == "vlan"
                        && !label.is_empty()
                    {
                        label.push(' ');
                        label.push_str(s);
                        continue;
                    }
                    if !label.is_empty() {
                        if self.kind == Kind::Segment {
                            label.push_str("  ");
                        } else {
                            label.push('\n');
                        }
                    }
                    if key == "vlan" {
                        label.push_str("VLAN ");
                    } else if key == "lun" && s.bytes().all(|c| c.is_ascii_digit()) {
                        label.push_str("LUN ID ");
                    }
                    label.push_str(s);
                }
            }
        }
        label
    }
    pub fn center_box(&self) -> Rect {
        let [t, b, l, r] = self.depths;
        let q = self.bounds;
        rect(q.x + l, q.y + t, q.w - l - r, q.h - t - b)
    }
    pub fn port_layout(&self) -> Vec<PortBox> {
        let mut slots = [0; 4];
        let center = self.center_box();
        self.ports
            .iter()
            .map(|p| {
                let face = p.side as usize;
                let i = slots[face];
                slots[face] += 2;
                let depth = self.depths[face];
                let r = self.bounds;
                let bounds = match p.side {
                    Side::Top => rect(r.x + i, r.y, 2, depth),
                    Side::Bottom => rect(r.x + i, r.bottom() - depth, 2, depth),
                    Side::Left => rect(r.x, center.y + i, depth, 2),
                    Side::Right => rect(r.right() - depth, center.y + i, depth, 2),
                };
                PortBox {
                    id: p.id,
                    bounds,
                    point: p.side.point(bounds, 1),
                    side: p.side,
                    angle: if p.side.horizontal() { -90 } else { 0 },
                }
            })
            .collect()
    }
    pub fn required_depths(&self, preset: Option<&Preset>) -> [i32; 4] {
        let mut d = [0; 4];
        for p in &self.ports {
            let i = p.side as usize;
            d[i] = d[i].max(columns(&p.label(), self.font_size(preset, 13)).max(3));
        }
        d
    }
    pub fn min_size(&self, preset: Option<&Preset>) -> Point {
        let label = self.central_label(preset);
        let size = self.font_size(preset, 14);
        let label_width = columns(&label, size);
        let label_height =
            ((label.lines().count().max(1) as f32 * size as f32 * 1.4 + 10.) / PITCH).ceil() as i32;
        match self.kind {
            Kind::Device => {
                let mut n = [0; 4];
                for p in &self.ports {
                    n[p.side as usize] += 1;
                }
                let [t, b, l, r] = self.depths;
                let icon = if (!self.icon.is_empty() || self.asset.is_some()) && !self.hide_icon {
                    2
                } else {
                    0
                };
                // A title and two ports fit in four cells. Keep room for
                // side ports, an icon or the heading of an enclosure.
                let base = if !self.container && icon == 0 && n[2] == 0 && n[3] == 0 {
                    4
                } else {
                    6
                };
                let center_width = base.max(label_width + icon);
                pt(
                    (n[0].max(n[1]) * 2).max(l + r + center_width),
                    t + b
                        + (n[2].max(n[3]) * 2)
                            .max(2.max(label_height))
                            .max(self.heading_rows()),
                )
            }
            Kind::Text => pt(label_width.max(1), label_height.max(1)),
            Kind::Segment if !self.thin && self.show_details && !label.is_empty() => {
                let across = ((label.lines().count().max(1) as f32 * size as f32 * 1.4 + 4.)
                    / PITCH)
                    .ceil() as i32;
                if self.vertical {
                    pt(across, label_width)
                } else {
                    pt(label_width, across)
                }
            }
            _ => pt(1, 1),
        }
    }
    pub(crate) fn resize(&mut self, bounds: Rect, preset: Option<&Preset>) {
        if self.kind == Kind::Device && (bounds.w < self.bounds.w || bounds.h < self.bounds.h) {
            let required = self.required_depths(preset);
            let current = self.min_size(preset);
            // Reduce only a dimension that no longer fits. Keep the leading
            // band when possible: side ports are positioned below the top band.
            for (mut deficit, sides) in [
                (current.y - bounds.h, [Side::Bottom, Side::Top]),
                (current.x - bounds.w, [Side::Right, Side::Left]),
            ] {
                for side in sides {
                    let i = side as usize;
                    let amount = deficit.max(0).min((self.depths[i] - required[i]).max(0));
                    self.depths[i] -= amount;
                    deficit -= amount;
                }
            }
        }
        // The command's normal fit pass enforces the minimum outer dimensions.
        self.bounds = bounds;
    }
    pub fn fit(&mut self, preset: Option<&Preset>) {
        self.title_rows = self.preset_rows(preset);
        if self.kind == Kind::Device {
            let required = self.required_depths(preset);
            for (d, req) in self.depths.iter_mut().zip(required) {
                *d = if req == 0 { req } else { req.max(*d) };
            }
        }
        let min = self.min_size(preset);
        self.bounds.w = self.bounds.w.max(min.x);
        self.bounds.h = self.bounds.h.max(min.y);
    }
    /// For a named target (no pointer position), face the other end.
    /// Picking the nearest infinite edge would use a side even for a
    /// device directly above or below this one.
    pub fn anchor_towards(&self, p: Point) -> Endpoint {
        let r = self.bounds;
        if self.kind == Kind::Segment || r.covers(p) {
            return self.anchor_at(p);
        }
        let dx = p.x.abs_diff(p.x.clamp(r.x, r.right()));
        let dy = p.y.abs_diff(p.y.clamp(r.y, r.bottom()));
        let side = if dx > dy {
            if p.x < r.x { Side::Left } else { Side::Right }
        } else if p.y < r.y {
            Side::Top
        } else {
            Side::Bottom
        };
        Endpoint::Anchor {
            shape: self.id,
            side,
            offset: side.length(r) / 2,
        }
    }
    /// Resolve an exact grid intersection on the outline without projecting
    /// an unrelated free endpoint onto the closest device.
    pub fn edge_target(&self, p: Point) -> Option<Endpoint> {
        let r = self.bounds;
        if !self.kind.connectable()
            || !r.covers(p)
            || (p.x != r.x && p.x != r.right() && p.y != r.y && p.y != r.bottom())
        {
            return None;
        }
        if !self.ports.is_empty()
            && let Some(slot) = self.port_layout().into_iter().find(|slot| slot.point == p)
        {
            return Some(Endpoint::Port {
                shape: self.id,
                port: slot.id,
            });
        }
        let target = self.anchor_at(p);
        // A thin segment accepts connections only on its actual line.
        if let Endpoint::Anchor { side, offset, .. } = target
            && side.point(r, offset) == p
        {
            return Some(target);
        }
        None
    }
    pub fn anchor_at(&self, p: Point) -> Endpoint {
        let r = self.bounds;
        let mut side = *Side::ALL
            .iter()
            .min_by_key(|s| match s {
                Side::Top => p.y.abs_diff(r.y),
                Side::Left => p.x.abs_diff(r.x),
                Side::Bottom => p.y.abs_diff(r.bottom()),
                Side::Right => p.x.abs_diff(r.right()),
            })
            .unwrap();
        if self.kind == Kind::Segment {
            side = if self.vertical {
                if self.thin || p.x <= r.center().x {
                    Side::Left
                } else {
                    Side::Right
                }
            } else if self.thin || p.y <= r.center().y {
                Side::Top
            } else {
                Side::Bottom
            };
        }
        let offset = if side.horizontal() {
            p.x - r.x
        } else {
            p.y - r.y
        }
        .clamp(0, side.length(r));
        Endpoint::Anchor {
            shape: self.id,
            side,
            offset,
        }
    }
    pub fn anchor(&self, side: Side, offset: i32) -> Result<Point> {
        ensure!(
            self.kind.connectable() && (0..=side.length(self.bounds)).contains(&offset),
            "接続位置が図形の辺を超えています"
        );
        if self.kind == Kind::Segment {
            ensure!(
                self.vertical != side.horizontal(),
                "セグメントは長辺に接続してください"
            );
            if self.thin {
                ensure!(
                    matches!(side, Side::Top | Side::Left),
                    "線状セグメントの接続位置が不正です"
                );
            }
        }
        Ok(side.point(self.bounds, offset))
    }
}
impl Sheet {
    /// The cell extent of a sheet selection, including standalone wire runs.
    pub fn used_area(&self) -> Option<Rect> {
        self.used_cells()
            .into_iter()
            .chain(self.drawing_bounds(|_| true))
            .reduce(Rect::union)
    }

    /// Measure whole drawings and clipboard selections alike. Cable vertices
    /// are intersections, so a port on the right edge adds no extra cell.
    pub(crate) fn drawing_bounds(&self, include: impl Fn(Id) -> bool) -> Option<Rect> {
        let routes = self
            .links
            .iter()
            .filter(|l| include(l.id))
            .map(|l| &l.route)
            .chain(
                self.breakouts
                    .iter()
                    .filter(|b| include(b.id))
                    .flat_map(Breakout::ends)
                    .map(|l| &l.route),
            );
        let bounds = self
            .shapes
            .iter()
            .filter(|s| include(s.id))
            .map(|s| s.bounds)
            .chain(routes.flat_map(|r| r.points.iter().map(|p| rect(p.x, p.y, 0, 0))))
            .reduce(Rect::union)?;
        // A selection consisting of a single line still occupies a cell,
        // even on the last grid intersection.
        Some(rect(
            bounds.x.min(COLS - 1),
            bounds.y.min(ROWS - 1),
            bounds.w.max(1),
            bounds.h.max(1),
        ))
    }

    pub fn resolve(&self, e: &Endpoint) -> Result<(Point, Option<Side>)> {
        match e {
            Endpoint::Tap { link, position } => {
                let (x, y) = self.link(*link)?.tap_xy(*position)?;
                Ok((pt(x.round() as i32, y.round() as i32), None))
            }
            Endpoint::Free { at } => {
                ensure!(at.inside(), "端点が範囲外です");
                Ok((*at, None))
            }
            Endpoint::Anchor {
                shape,
                side,
                offset,
            } => {
                let s = self.shape(*shape)?;
                Ok((
                    s.anchor(*side, *offset)?,
                    (s.kind != Kind::Segment).then_some(*side),
                ))
            }
            Endpoint::Port { shape, port } => {
                let s = self.shape(*shape)?;
                let p = s
                    .port_layout()
                    .into_iter()
                    .find(|p| p.id == *port)
                    .ok_or_else(|| Error::invalid("接続先ポートが機器にありません"))?;
                Ok((p.point, Some(p.side)))
            }
        }
    }
}
