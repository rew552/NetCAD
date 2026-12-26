use crate::*;
use std::collections::HashSet;
impl Document {
    /// A wire has at most two sources of defaults. Compare their local
    /// network values as well as the definition ID before inheriting them.
    pub(super) fn inherit_network(&self, sheet: &Sheet, link: &mut Link) {
        let keys = ["network", "vlan", "subnet"];
        // Choosing a wire color or pattern does not specify a logical network.
        let mut allowed = Style::default();
        if link.relation == Relation::Network {
            allowed.stroke.clone_from(&link.style.stroke);
            allowed.dashed = link.style.dashed;
        }
        if link.is_trunk()
            || link.preset.is_some()
            || link.style != allowed
            || keys.iter().any(|key| link.attrs.contains_key(*key))
        {
            return;
        }
        let source = |end: &Endpoint| {
            let (id, attrs, shared, style) = if let Some(id) = end.tap_link() {
                let other = sheet.link(id).ok()?;
                if other.relation != Relation::Network
                    || link.relation != Relation::Network
                    || other.is_trunk()
                {
                    return None;
                }
                (other.preset, &other.attrs, true, &other.style)
            } else {
                let shape = sheet.shape(end.owner()?).ok()?;
                (
                    shape.preset,
                    &shape.attrs,
                    shape.kind == Kind::Segment,
                    &shape.style,
                )
            };
            let preset = id
                .and_then(|id| self.preset(id).ok())
                .filter(|p| p.category == Category::Network);
            let stroke = style
                .stroke
                .as_deref()
                .filter(|s| shared && link.relation == Relation::Network && *s != "none");
            // An unstyled end may still contradict the other end.
            (preset.is_some()
                || keys.iter().any(|key| attrs.contains_key(*key))
                || stroke.is_some())
            .then_some((preset, attrs, shared, stroke))
        };
        let ends = [&link.start, &link.end].map(source);
        // An ad-hoc LAN can supply VLAN/subnet values without first being
        // registered as a preset. An ordinary device is not such a source.
        let Some(&(preset, attrs, _, _)) = ends
            .iter()
            .flatten()
            .filter(|(p, _, shared, _)| {
                p.is_some() || *shared && link.relation == Relation::Network
            })
            .max_by_key(|(p, _, _, _)| p.is_some())
        else {
            return;
        };
        let value = |p, a, key| palette::network_value(p, a, key).unwrap_or("").trim();
        for (other, local, _, _) in ends.into_iter().flatten() {
            if other.is_some_and(|p| Some(p.id) != preset.map(|p| p.id))
                || keys
                    .iter()
                    .any(|key| value(other, local, key) != value(preset, attrs, key))
            {
                return;
            }
        }
        // Inherit only an unambiguous local stroke. LAN thickness and
        // endpoint-specific formatting do not belong to the branch.
        let mut colors = ends
            .into_iter()
            .flatten()
            .filter_map(|(_, _, _, color)| color);
        if link.style.stroke.is_none()
            && let Some(color) = colors.next()
            && colors.all(|c| c == color)
        {
            link.style.stroke = Some(color.into());
        }
        link.preset = preset.map(|p| p.id);
        for key in keys {
            if let Some(v) = attrs.get(key)
                && preset.map_or(!v.trim().is_empty(), |p| {
                    p.attribute(key) != Some(v.as_str())
                })
            {
                link.attrs.insert(key.into(), v.clone());
            }
        }
    }
}

impl Sheet {
    pub(super) fn set_ports(&mut self, id: Id, mut ports: Vec<Port>, confirm: bool) -> Result<()> {
        let device = self.shape(id)?;
        ensure!(
            device.kind == Kind::Device && !device.locked && ports.len() <= MAX_PORTS,
            "機器のロックまたはポート数を確認してください"
        );
        for p in &mut ports {
            if let std::borrow::Cow::Owned(name) = geometry::halfwidth_digits(&p.name)
                && !device
                    .ports
                    .iter()
                    .any(|old| old.id == p.id && old.name == p.name)
            {
                p.name = name;
            }
            if p.id.is_nil() {
                p.id = Id::new_v4();
            }
        }
        let removed: HashSet<_> = device
            .ports
            .iter()
            .filter(|p| !ports.iter().any(|n| n.id == p.id))
            .map(|p| p.id)
            .collect();
        self.protect_cables(|e| e.port_id().is_some_and(|p| removed.contains(&p)))?;
        let mut impact = 0;
        let mut detach = |e: &mut Endpoint, at: Point| {
            if e.port_id().is_some_and(|p| removed.contains(&p)) {
                *e = Endpoint::Free { at };
                impact += 1;
            }
        };
        for l in &mut self.links {
            detach(&mut l.start, l.route.points[0]);
            detach(&mut l.end, *l.route.points.last().unwrap());
        }
        for cable in &mut self.breakouts {
            for leg in cable.ends_mut() {
                detach(&mut leg.end, leg.route.points[0]);
            }
        }
        if impact > 0 && !confirm {
            let names = self
                .shape(id)?
                .ports
                .iter()
                .filter(|p| removed.contains(&p.id))
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join("、");
            return Err(Error::confirm(format!(
                "{names} を削除すると {impact} 個の端点が未接続になります"
            )));
        }
        let s = self.shapes.iter_mut().find(|s| s.id == id).unwrap();
        s.ports = ports;
        Ok(())
    }
    pub(super) fn add_ports(
        &mut self,
        id: Id,
        side: Side,
        prefix: &str,
        start: &str,
        count: u16,
    ) -> Result<()> {
        let mut ports = self.shape(id)?.ports.clone();
        let row = ports
            .iter()
            .map(|p| p.row)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or_else(|| Error::invalid("ポート設定行が上限に達しました"))?;
        for name in geometry::port_series(prefix, start, count)? {
            ports.push(Port {
                id: Id::new_v4(),
                name,
                side,
                row,
                ..Default::default()
            });
        }
        self.set_ports(id, ports, false)
    }
    pub(super) fn upsert_link(&mut self, mut link: Link, add: bool) -> Result<()> {
        let mut definitions = HashSet::new();
        link.trunk.retain(|id| definitions.insert(*id));
        self.resolve(&link.start)?;
        self.resolve(&link.end)?;
        if add {
            if link.id.is_nil() {
                link.id = Id::new_v4();
            }
            link.route.points.clear();
            let pos = self
                .order
                .iter()
                .take_while(|id| {
                    self.shape(**id).is_ok_and(|s| s.kind == Kind::Region)
                        || self.link(**id).is_ok()
                })
                .count();
            self.order.insert(pos, link.id);
            self.links.push(link);
        } else {
            let old = self
                .links
                .iter_mut()
                .find(|l| l.id == link.id)
                .ok_or_else(|| Error::invalid("リンクが見つかりません"))?;
            ensure!(!old.locked && !link.locked, "リンクがロックされています");
            let reverse_via = old.route.via.iter().rev().eq(&link.route.via);
            // A closed wire can have identical ends and just one waypoint.
            // Accept an exact reversal as a signal, never as a new route.
            let reversed_loop = reverse_via
                && (old.route.via != link.route.via
                    || old.route.points != link.route.points
                        && old.route.points.iter().rev().eq(&link.route.points));
            let reversed = old.start == link.end
                && old.end == link.start
                && (old.start != old.end || reversed_loop);
            if reversed {
                // Labels describe the connected interfaces. Respect explicit
                // replacements supplied in the same UpdateLink operation.
                for (a, b) in Link::START_FIELDS.into_iter().zip(Link::END_FIELDS) {
                    if link.attrs.get(a) == old.attrs.get(a)
                        && link.attrs.get(b) == old.attrs.get(b)
                    {
                        let first = link.attrs.remove(a);
                        if let Some(value) = link.attrs.remove(b) {
                            link.attrs.insert(a.into(), value);
                        }
                        if let Some(value) = first {
                            link.attrs.insert(b.into(), value);
                        }
                    }
                }
            }
            if reversed && old.mode == link.mode && reverse_via {
                // Swapping the ends is not a request for a different elbow.
                // Only the editor's previously resolved route is trusted.
                link.route.clone_from(&old.route);
                link.route.via.reverse();
                link.route.points.reverse();
            } else if old.mode != link.mode
                || old.route.via != link.route.via
                || old.start != link.start
                || old.end != link.end
            {
                link.route.points.clear();
            } else {
                link.route.clone_from(&old.route);
            }
            let id = link.id;
            *old = link;
            if reversed {
                self.reverse_taps(id);
            }
        }
        Ok(())
    }
}

impl Shape {
    pub fn bundle(kind: Kind, name: impl Into<String>, members: Vec<Id>, at: Point) -> Self {
        let mut s = Shape::automatic_bundle(kind, name, members);
        s.manual_bundle = true;
        s.bounds = rect(at.x, at.y, 5, 2);
        s
    }

    pub fn automatic_bundle(kind: Kind, name: impl Into<String>, members: Vec<Id>) -> Self {
        let mut s = Shape::new(kind, name, rect(0, 0, 1, 1));
        s.members = members;
        s
    }
}
impl Breakout {
    pub fn new(
        junction: Point,
        direction: Side,
        count: usize,
        from: &str,
        to: &str,
    ) -> Result<Self> {
        ensure!(junction.inside(), "分岐点が範囲外です");
        let n = direction.normal();
        let source = pt(
            (junction.x - n.x * 5).clamp(0, COLS),
            (junction.y - n.y * 5).clamp(0, ROWS),
        );
        let mut b = Self {
            id: Id::new_v4(),
            input: Branch {
                id: Id::new_v4(),
                end: Endpoint::Free { at: source },
                ..Default::default()
            },
            junction,
            direction,
            attrs: Attributes::from([
                ("speed".into(), from.into()),
                ("output_speed".into(), to.into()),
            ]),
            ..Default::default()
        };
        b.set_count(count)?;
        Ok(b)
    }
    pub fn set_count(&mut self, count: usize) -> Result<()> {
        ensure!(
            self.junction.inside() && (2..=64).contains(&count),
            "分岐点の位置か分岐数が不正です（2〜64）"
        );
        self.outputs.truncate(count);
        let n = self.direction.normal();
        while self.outputs.len() < count {
            let offset = self.outputs.len() as i32 * 2 - (count as i32 - 1);
            let mut at = self.junction.shifted(pt(
                5 * n.x + offset * n.y.abs(),
                5 * n.y + offset * n.x.abs(),
            ));
            at.x = at.x.clamp(0, COLS);
            at.y = at.y.clamp(0, ROWS);
            // Existing outputs keep their coordinates even when the fan grows.
            let step = pt(2 * n.y.abs(), 2 * n.x.abs());
            for _ in 0..64 {
                if !self.outputs.iter().any(|l| l.end == Endpoint::Free { at }) {
                    break;
                }
                let next = at.shifted(step);
                if !next.inside() {
                    break;
                }
                at = next;
            }
            self.outputs.push(Branch {
                id: Id::new_v4(),
                end: Endpoint::Free { at },
                ..Default::default()
            });
        }
        Ok(())
    }
}
impl Sheet {
    pub(super) fn breakout(&mut self, mut b: Breakout, add: bool, confirm: bool) -> Result<()> {
        ensure!(
            b.junction.inside() && (2..=64).contains(&b.outputs.len()),
            "分岐点と分岐数を確認してください"
        );
        for e in b.ends() {
            self.resolve(&e.end)?;
        }
        if add {
            if b.id.is_nil() {
                b.id = Id::new_v4();
            }
            for leg in b.ends_mut() {
                if leg.id.is_nil() {
                    leg.id = Id::new_v4();
                }
                leg.route.points.clear();
            }
            let k = self
                .order
                .iter()
                .take_while(|id| self.shape(**id).is_ok_and(|s| s.kind == Kind::Region))
                .count();
            self.order.insert(k, b.id);
            self.breakouts.push(b);
        } else {
            let old = self
                .breakouts
                .iter_mut()
                .find(|c| c.id == b.id)
                .ok_or_else(|| Error::invalid("対象ケーブルが見つかりません"))?;
            ensure!(
                !old.locked && !b.locked,
                "ケーブルのロックを解除してください"
            );
            let lost = old
                .outputs
                .iter()
                .skip(b.outputs.len())
                .filter(|l| l.end.target_id().is_some())
                .count();
            if lost > 0 && !confirm {
                return Err(Error::confirm(format!(
                    "接続済みの分岐を {lost} 本削除します"
                )));
            }
            let junction = b.junction;
            let direction = b.direction;
            for (k, leg) in b.ends_mut().enumerate() {
                if let Some(prev) = old.ends().nth(k) {
                    ensure!(prev.id == leg.id, "既存の分岐 ID は変更できません");
                    if prev.end == leg.end
                        && prev.route.via == leg.route.via
                        && old.direction == direction
                        && old.junction == junction
                    {
                        leg.route.clone_from(&prev.route);
                        continue;
                    }
                } else if leg.id.is_nil() {
                    leg.id = Id::new_v4();
                }
                leg.route.points.clear();
            }
            *old = b;
        }
        Ok(())
    }
}
