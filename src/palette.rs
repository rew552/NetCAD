//! Wiring definitions and legend entries belong to the document.
use crate::*;
use std::collections::{HashMap, HashSet};
pub const BREAKOUT_PRESETS: [(&str, usize, &str); 7] = [
    ("40G", 4, "10G"),
    ("100G", 4, "25G"),
    ("100G", 2, "50G"),
    ("200G", 4, "50G"),
    ("400G", 4, "100G"),
    ("400G", 8, "50G"),
    ("800G", 8, "100G"),
];

/// Blank drawings start without definitions. Suggestions in the editor do not
/// become document data until the user registers them.
pub fn defaults() -> Vec<Preset> {
    Vec::new()
}

/// An explicit empty value suppresses the definition's default.
pub fn network_value<'a>(
    preset: Option<&'a Preset>,
    local: &'a Attributes,
    key: &str,
) -> Option<&'a str> {
    local
        .get(key)
        .map(String::as_str)
        .or_else(|| preset?.attribute(key))
}

/// Suppress the inherited standard while a wire overrides the speed or
/// medium. A nonempty local standard may be intentional, even in a template.
pub fn sync_physical_standard(preset: Option<&Preset>, fields: &mut Attributes) {
    let Some(base) = preset.filter(|p| p.category == Category::Physical) else {
        return;
    };
    if base.attribute("standard").is_none_or(str::is_empty)
        || fields.get("standard").is_some_and(|s| !s.is_empty())
    {
        return;
    }
    if ["speed", "medium"].iter().any(|key| {
        fields
            .get(*key)
            .is_some_and(|value| value != base.attribute(key).unwrap_or(""))
    }) {
        fields.insert("standard".into(), String::new());
    } else {
        fields.remove("standard");
    }
}

impl Link {
    pub fn physical_settings_changed(&self, old: &Link) -> bool {
        self.relation == Relation::Physical
            && old.relation == Relation::Physical
            && self.preset == old.preset
            && self.attrs.get("standard") == old.attrs.get("standard")
            && ["speed", "medium"]
                .iter()
                .any(|key| self.attrs.get(*key) != old.attrs.get(*key))
    }

    /// Switching layers does not delete the previous values. Only the
    /// active layer supplies defaults to a drawn line and its legend.
    pub fn diagram_preset(&self, doc: &Document) -> Option<Id> {
        let id = self.preset?;
        match doc.preset(id).ok()?.category {
            Category::Network if self.relation != Relation::Network || self.is_trunk() => None,
            Category::Physical if self.relation != Relation::Physical => None,
            _ => Some(id),
        }
    }

    pub(crate) fn diagram_field(&self, key: &str) -> bool {
        match key {
            "network" | "vlan" | "subnet" => self.relation == Relation::Network && !self.is_trunk(),
            "speed" | "medium" | "standard" | "output_speed" => self.relation == Relation::Physical,
            "protocol" | "path" | "lun" => self.relation == Relation::Storage,
            _ => true,
        }
    }
}

impl Sheet {
    /// The active layer determines which definition can be assigned.
    pub fn definition_target(&self, id: Id) -> Option<(Category, Option<Id>, &Attributes)> {
        if let Ok(l) = self.link(id) {
            return match l.relation {
                Relation::Physical => Some((Category::Physical, l.preset, &l.attrs)),
                Relation::Network if !l.is_trunk() => Some((Category::Network, l.preset, &l.attrs)),
                _ => None,
            };
        }
        if let Ok(b) = self.cable(id) {
            return Some((Category::Physical, b.preset, &b.attrs));
        }
        self.shape(id)
            .ok()
            .filter(|s| s.kind == Kind::Segment)
            .map(|s| (Category::Network, s.preset, &s.attrs))
    }

    /// Count a wire once even if the same ID also appears in its trunk list.
    pub fn definition_references(&self) -> impl Iterator<Item = Id> + '_ {
        self.shapes
            .iter()
            .flat_map(|s| {
                s.preset
                    .into_iter()
                    .chain(s.entries.iter().filter_map(|e| e.preset))
            })
            .chain(self.links.iter().flat_map(|l| {
                l.preset
                    .into_iter()
                    .chain(l.trunk.iter().copied().filter(|id| Some(*id) != l.preset))
            }))
            .chain(self.breakouts.iter().filter_map(|b| b.preset))
    }
}

/// Hiding a label on the canvas doesn't remove its mapping from the legend.
struct NetworkSource<'a> {
    preset: Option<Id>,
    attrs: &'a Attributes,
    visible: bool,
}

pub struct NetworkLabels<'a>(HashMap<Id, NetworkSource<'a>>);
impl<'a> NetworkLabels<'a> {
    pub fn new(sheet: &'a Sheet) -> Self {
        let lans = sheet
            .shapes
            .iter()
            .filter(|s| s.kind == Kind::Segment)
            .map(|s| {
                (
                    s.id,
                    NetworkSource {
                        preset: s.preset,
                        attrs: &s.attrs,
                        visible: s.show_details,
                    },
                )
            });
        let wires = sheet
            .links
            .iter()
            .filter(|l| l.relation == Relation::Network && !l.is_trunk() && !l.hide_summary)
            .map(|l| {
                (
                    l.id,
                    NetworkSource {
                        preset: l.preset,
                        attrs: &l.attrs,
                        visible: true,
                    },
                )
            });
        Self(lans.chain(wires).collect())
    }
    /// A LAN may gain its CIDR or purpose after the drops were drawn.
    /// Use the more complete label for display only. Never reinterpret
    /// explicitly cleared fields, distinct definitions or a LAN-to-LAN link.
    pub fn branch_network<'b>(&'b self, doc: &Document, link: &'b Link) -> &'b Attributes {
        let local = &link.attrs;
        if link.relation != Relation::Network || link.is_trunk() {
            return local;
        }
        let mut ends = [&link.start, &link.end]
            .into_iter()
            .filter_map(|e| self.0.get(&e.target_id()?));
        let Some(lan) = ends.next() else {
            return local;
        };
        if ends.next().is_some()
            || lan.preset != link.preset
            || link.start.tap_link().is_some()
            || link.end.tap_link().is_some()
        {
            return local;
        }
        let p = lan.preset.and_then(|id| doc.preset(id).ok());
        let mut matches_id = false;
        for k in ["network", "vlan", "subnet"] {
            if let Some(value) = network_value(p, local, k) {
                if Some(value.trim()) != network_value(p, lan.attrs, k).map(str::trim) {
                    return local;
                }
                matches_id |= k != "network" && !value.trim().is_empty();
            }
        }
        if matches_id { lan.attrs } else { local }
    }
    pub fn shared(&self, doc: &Document, link: &Link) -> bool {
        if link.relation != Relation::Network {
            return false;
        }
        let preset = |id: Option<Id>| id.and_then(|id| doc.preset(id).ok());
        let own = preset(link.preset);
        let fields = self.branch_network(doc, link);
        [&link.start, &link.end]
            .into_iter()
            .filter_map(|e| self.0.get(&e.target_id()?))
            .filter(|source| source.visible)
            .any(|source| {
                let other = preset(source.preset);
                if let (Some(a), Some(b)) = (own, other)
                    && a.category == Category::Network
                    && b.category == Category::Network
                    && a.id != b.id
                {
                    return false;
                }
                ["network", "vlan", "subnet"].iter().all(|k| {
                    network_value(own, fields, k).unwrap_or("").trim()
                        == network_value(other, source.attrs, k).unwrap_or("").trim()
                })
            })
    }
}

pub(crate) fn network_parts(p: Option<&Preset>, attrs: &Attributes) -> Vec<String> {
    let name = network_value(p, attrs, "network");
    let mut out = vec![];
    if let Some(name) = name.map(str::trim).filter(|v| !v.is_empty()) {
        out.push(name.to_owned());
    }
    if let Some(vlan) = network_value(p, attrs, "vlan")
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        let tag = format!("VLAN {vlan}");
        if !out.contains(&tag) {
            out.push(tag);
        }
    }
    out
}
impl Preset {
    /// Keep inherited values when replacing a reference. A local value,
    /// including an explicit blank, always wins over the old default.
    pub fn inherit_attributes(&self, local: &mut Attributes) {
        for (key, value) in &self.attrs {
            local.entry(key.clone()).or_insert_with(|| value.clone());
        }
        if let Some(name) = self.network_name() {
            local
                .entry("network".into())
                .or_insert_with(|| name.to_owned());
        }
    }

    pub fn attribute(&self, key: &str) -> Option<&str> {
        if key == "network" {
            self.network_name()
        } else {
            self.attrs.get(key).map(String::as_str)
        }
    }

    fn vlan(&self) -> &str {
        self.attrs.get("vlan").map_or("", |v| v.trim())
    }

    // An ID-only definition needs a nonempty title even when its ID is cleared.
    // Keep "管理系" (and other explicit names) independent of the number.
    fn vlan_title(&self) -> Option<&str> {
        let name = self.name.trim();
        if self.category != Category::Network || !name.get(..4)?.eq_ignore_ascii_case("VLAN") {
            return None;
        }
        let number = name[4..].trim();
        match number {
            "未指定" => Some(""),
            "" => None,
            n if n == self.vlan() || n.bytes().all(|c| c.is_ascii_digit()) => Some(n),
            _ => None,
        }
    }

    fn title_follows_vlan(&self) -> bool {
        self.vlan_title() == Some(self.vlan())
    }

    /// An ID-only title is not a second name for a locally overridden LAN.
    pub fn title_overridden(&self, local: &Attributes) -> bool {
        self.title_follows_vlan()
            && local
                .get("vlan")
                .is_some_and(|v| Some(v) != self.attrs.get("vlan"))
    }

    /// Use the same title for the edit preview, the confirmation and the saved preset.
    pub fn sync_vlan_title(&mut self, previous: &Self) {
        if self.vlan() != previous.vlan()
            && previous.title_follows_vlan()
            && (self.name == previous.name || self.vlan_title().is_some())
            && self.category == Category::Network
        {
            self.name = if self.vlan().is_empty() {
                "VLAN 未指定".into()
            } else {
                format!("VLAN {}", self.vlan())
            };
        }
    }

    /// A definition can already include its number, such as “VLAN100”.
    pub fn vlan_detail(&self) -> String {
        let number = self.vlan();
        if number.is_empty()
            || self
                .name
                .split_whitespace()
                .collect::<String>()
                .to_ascii_uppercase()
                .ends_with(&format!("VLAN{number}"))
        {
            String::new()
        } else {
            format!("VLAN {number}")
        }
    }

    pub fn network_preview(&self) -> String {
        network_parts(Some(self), &self.attrs).join("  ")
    }
    /// For named networks the title is also the default system name. A
    /// definition named for its VLAN alone must not leave a stale VLAN label
    /// on a link when the number is overridden.
    pub fn network_name(&self) -> Option<&str> {
        if self.category != Category::Network {
            return None;
        }
        if let Some(name) = self.attrs.get("network") {
            return Some(name);
        }
        let name = self.name.trim();
        if self.title_follows_vlan() {
            return None;
        }
        if let Some(vlan) = self.attrs.get("vlan").filter(|n| !n.is_empty()) {
            for tag in [
                format!("VLAN {}", vlan.trim()),
                format!("VLAN{}", vlan.trim()),
            ] {
                if let Some(base) = name
                    .strip_suffix(&tag)
                    .filter(|n| n.ends_with(char::is_whitespace))
                {
                    return Some(base.trim_end());
                }
            }
        }
        Some(name)
    }
    /// Appearance of a new line drawn from this definition in the palette.
    pub fn preview_style(&self) -> Style {
        match self.category {
            Category::Network => Relation::Network.line_style(self.style.clone()),
            Category::Physical => Relation::Physical.line_style(self.style.clone()),
            Category::Format => self.style.clone(),
        }
    }

    // New combined titles are already descriptive. Keep old aliases separate.
    pub(crate) fn names_physical_pair(&self) -> bool {
        let (Some(speed), Some(medium)) = (self.attribute("speed"), self.attribute("medium"))
        else {
            return false;
        };
        self.category == Category::Physical
            && !speed.is_empty()
            && !medium.is_empty()
            && self.name == format!("{speed} / {medium}")
    }

    pub fn summary(&self) -> String {
        let style = self.preview_style();
        let mut fields = vec![self.name.clone()];
        let combined = self.names_physical_pair();
        for k in ["vlan", "network", "subnet", "speed", "medium", "standard"] {
            if combined && matches!(k, "speed" | "medium") {
                continue;
            }
            if let Some(value) = self.attrs.get(k).filter(|v| !v.is_empty()) {
                let label = if k == "vlan" {
                    format!("VLAN {value}")
                } else {
                    value.clone()
                };
                if !fields.contains(&label) {
                    fields.push(label);
                }
            }
        }
        fields.push(
            if style.dashed == Some(true) {
                "破線"
            } else {
                "実線"
            }
            .into(),
        );
        if let Some(width) = style.width {
            fields.push(format!("{width} px"));
        }
        if let Some(color) = &style.stroke {
            fields.push(color.clone());
        }
        fields.join("　")
    }

    pub fn tag_color(&self) -> &str {
        self.style
            .stroke
            .as_deref()
            .filter(|s| *s != "none")
            .unwrap_or(render::EDGE)
    }

    fn short_tag(&self) -> String {
        self.attrs
            .get("vlan")
            .filter(|v| !v.trim().is_empty())
            .map_or_else(|| self.name.clone(), |v| format!("VLAN {v}"))
    }
}

/// A vertical list of networks can align its addresses without changing
/// saved entries or making the user maintain a second table.
pub(crate) struct NetworkTable {
    pub rows: Vec<[String; 4]>,
    pub widths: [i32; 4],
    pub stride: f32,
}
impl NetworkTable {
    pub fn size(&self) -> Point {
        pt(
            self.widths.iter().sum::<i32>() + 4, // line sample and margins
            ((self.rows.len() as f32 * self.stride + 12.) / geometry::PITCH).ceil() as i32,
        )
    }
}

impl Document {
    // The same key is printed on links, in the chooser and in the legend.
    // Color is not an identifier, especially on a monochrome printout.
    pub(crate) fn network_key(&self, preset: &Preset) -> Option<String> {
        if preset.category != Category::Network || !self.presets.iter().any(|p| p.id == preset.id) {
            return None;
        }
        let label = preset.short_tag();
        let others = self
            .presets
            .iter()
            .filter(|p| p.id != preset.id && p.category == Category::Network);
        let numbered = label.trim_start().starts_with('#')
            || label.contains(['\n', '\r', '\t'])
            || label.chars().count() > 12
            || others
                .clone()
                .any(|other| other.short_tag().trim() == label.trim());
        if !numbered {
            return None;
        }
        // Start with four decimal digits of the persistent UUID. Extend only
        // colliding suffixes. Neither palette order nor physical styles count.
        let id = preset.id.as_u128();
        let digits = format!("{id:039}");
        let mut width = 4;
        for other in others {
            let n = other.id.as_u128();
            if n % 10_000 == id % 10_000 {
                let shared = digits
                    .bytes()
                    .rev()
                    .zip(format!("{n:039}").bytes().rev())
                    .take_while(|(a, b)| a == b)
                    .count();
                width = width.max(shared + 1);
            }
        }
        Some(format!("#{}", &digits[digits.len() - width..]))
    }
    /// The palette draws the qualifier separately so that a long system name
    /// cannot push the distinguishing VLAN out of view.
    pub fn preset_title_parts(&self, preset: &Preset) -> (String, String) {
        let mut name = preset.name.clone();
        let mut detail = String::new();
        if preset.category == Category::Network {
            if self.presets.iter().any(|p| {
                p.id != preset.id
                    && p.category == Category::Network
                    && p.name.trim() == preset.name.trim()
                    && p.vlan() != preset.vlan()
            }) {
                detail = if preset.vlan().is_empty() {
                    "VLAN 未指定".into()
                } else {
                    preset.vlan_detail()
                };
            }
            if let Some(key) = self.network_key(preset) {
                let target = if detail.is_empty() {
                    &mut name
                } else {
                    &mut detail
                };
                target.push(' ');
                target.push_str(&key);
            }
        }
        (name, detail)
    }
    pub fn preset_title(&self, preset: &Preset) -> String {
        let (name, detail) = self.preset_title_parts(preset);
        if detail.is_empty() {
            name
        } else {
            format!("{name}  {detail}")
        }
    }
    pub fn style(&self, preset: Option<Id>, overrides: &Style) -> Style {
        preset
            .and_then(|id| self.preset(id).ok())
            .map(|p| p.style.clone())
            .unwrap_or_default()
            .with(overrides)
    }
    pub fn attributes(&self, preset: Option<Id>, local: &Attributes) -> Attributes {
        let mut a = preset
            .and_then(|id| self.preset(id).ok())
            .map(|p| p.attrs.clone())
            .unwrap_or_default();
        a.extend(local.clone());
        a
    }
    /// Shared by the wire caption and the legend. A name and a VLAN can
    /// both be present, and either can be overridden on just this wire.
    pub fn network_labels(&self, preset: Option<Id>, attrs: &Attributes) -> Vec<String> {
        let p = preset
            .and_then(|id| self.preset(id).ok())
            .filter(|p| p.category == Category::Network);
        let mut out = network_parts(p, attrs);
        if let Some(key) = p.and_then(|p| self.network_key(p))
            && let Some(last) = out.last_mut()
        {
            last.push(' ');
            last.push_str(&key);
        }
        out
    }

    pub fn references(&self, id: Id) -> Vec<String> {
        self.sheets
            .iter()
            .filter(|s| s.definition_references().any(|reference| reference == id))
            .map(|s| s.name.clone())
            .collect()
    }
    pub(crate) fn entry_style(&self, e: &Entry) -> Style {
        let base = self.style(e.preset, &e.style);
        match e.sample {
            Some(LegendSample::Link { relation, trunk }) => relation.wire_style(base, trunk),
            _ => base,
        }
    }

    pub fn entry_info(&self, e: &Entry) -> (String, Style) {
        let preset = e.preset.and_then(|id| self.preset(id).ok());
        let attrs = self.attributes(e.preset, &e.attrs);
        let combined = preset.is_some_and(Preset::names_physical_pair);
        let overridden = combined && ["speed", "medium"].iter().any(|k| e.attrs.contains_key(*k));
        let mut parts = vec![];
        if let Some(p) = preset {
            if p.category != Category::Network && !overridden
                || e.hide_details
                    && !e.attrs.contains_key("network")
                    && !e.attrs.contains_key("vlan")
            {
                parts.push(self.preset_title(p));
            } else if e.hide_details {
                parts.push(
                    network_value(Some(p), &attrs, "network")
                        .filter(|v| !v.trim().is_empty())
                        .unwrap_or("用途なし")
                        .to_owned(),
                );
            }
        }
        if !e.hide_details {
            parts.extend(self.network_labels(e.preset, &attrs));
            if parts.is_empty()
                && !overridden
                && let Some(p) = preset
            {
                parts.push(
                    if e.attrs.contains_key("vlan") || e.attrs.contains_key("network") {
                        "VLAN 未指定".into()
                    } else {
                        self.preset_title(p)
                    },
                );
            }
            for k in ["subnet", "speed", "output_speed", "medium", "standard"] {
                if combined && !overridden && matches!(k, "speed" | "medium") {
                    continue;
                }
                if let Some(v) = attrs.get(k).filter(|s| !s.is_empty() && !parts.contains(s)) {
                    parts.push(match k {
                        "output_speed" => format!("→ {v}"),
                        _ => v.clone(),
                    });
                }
            }
        }
        if !e.description.is_empty() && !parts.contains(&e.description) {
            parts.push(e.description.clone());
        }
        (parts.join("  "), self.entry_style(e))
    }
    pub fn legend_candidates(&self, sheet: &Sheet, selection: &[Id]) -> Vec<Entry> {
        let mut entries = vec![];
        self.append_legend(&mut entries, sheet, selection);
        entries
    }
    pub fn append_legend(&self, entries: &mut Vec<Entry>, sheet: &Sheet, selection: &[Id]) {
        // A LAN or a trunk supplies a network swatch, not a new kind of
        // wire. Prefer the logical sample if both kinds use this definition.
        let logical: HashSet<_> = sheet
            .links
            .iter()
            .filter(|l| l.relation == Relation::Network)
            .filter_map(|l| l.diagram_preset(self))
            .collect();
        let key = |e: &Entry| {
            let style = self.style(e.preset, &e.style).without_markers();
            let sample = e.sample.clone().or_else(|| {
                let id = e.preset?;
                style.fill.is_none().then_some(LegendSample::Link {
                    trunk: false,
                    relation: if logical.contains(&id) {
                        Relation::Network
                    } else {
                        Relation::Physical
                    },
                })
            });
            // Compare the rendered style after resolving a LAN or trunk
            // to the matching wire sample, including implicit defaults.
            let style = match sample {
                Some(LegendSample::Link { relation, trunk }) => relation.wire_style(style, trunk),
                _ => style,
            };
            // Storage entries keep their role separately from the editable
            // description, even when there is no active definition.
            let by_description = e.preset.is_none()
                && !matches!(
                    sample,
                    Some(LegendSample::Link {
                        relation: Relation::Storage,
                        ..
                    })
                );
            (
                e.preset,
                style,
                self.attributes(e.preset, &e.attrs),
                sample,
                by_description.then(|| e.description.clone()),
            )
        };
        let existing = entries.len();
        let mut rows: HashMap<_, _> = entries
            .iter()
            .enumerate()
            .map(|(i, e)| (key(e), i))
            .collect();
        let include = |id: Id| selection.is_empty() || selection.contains(&id);
        let mut add = |id: Option<Id>,
                       local: Style,
                       attrs: Attributes,
                       label: String,
                       sample: Option<LegendSample>| {
            let entry = Entry {
                preset: id,
                sample,
                style: local,
                attrs,
                description: label,
                hide_details: false,
            };
            let index = *rows.entry(key(&entry)).or_insert(entries.len());
            if index == entries.len() {
                entries.push(entry);
            } else if matches!(entry.sample, Some(LegendSample::Link { .. })) {
                // A LAN or trunk can appear first. Keep the wire's relation
                // and defaults when the shared preset is restyled later.
                let row = &mut entries[index];
                if row.sample.is_none() {
                    if index >= existing {
                        *row = entry;
                    } else {
                        row.sample = entry.sample;
                        if row.description.is_empty() {
                            row.description = entry.description;
                        }
                    }
                } else if index >= existing && row.description.is_empty() {
                    row.description = entry.description;
                }
            }
        };
        let attrs = |a: &Attributes| {
            a.iter()
                .filter(|(k, _)| {
                    matches!(
                        k.as_str(),
                        "network"
                            | "vlan"
                            | "subnet"
                            | "speed"
                            | "output_speed"
                            | "medium"
                            | "standard"
                    )
                })
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect::<Attributes>()
        };
        for s in sheet
            .shapes
            .iter()
            .filter(|s| include(s.id) && !matches!(s.kind, Kind::Legend | Kind::Trunk))
        {
            if s.preset.is_some() || matches!(s.kind, Kind::Region | Kind::Segment) {
                add(
                    s.preset,
                    s.style.clone(),
                    attrs(&s.attrs),
                    if s.preset.is_none() {
                        s.name.clone()
                    } else {
                        String::new()
                    },
                    match s.kind {
                        Kind::Region => Some(LegendSample::Region {}),
                        Kind::Segment
                            if s.preset.is_none()
                                && ["network", "vlan", "subnet"]
                                    .iter()
                                    .any(|k| s.attrs.contains_key(*k)) =>
                        {
                            Some(LegendSample::Link {
                                relation: Relation::Network,
                                trunk: false,
                            })
                        }
                        _ => None,
                    },
                );
            }
        }
        let networks = NetworkLabels::new(sheet);
        for l in sheet.links.iter().filter(|l| include(l.id)) {
            let mut a = attrs(&l.attrs);
            let network = networks.branch_network(self, l);
            for key in ["network", "vlan", "subnet"] {
                if !a.contains_key(key)
                    && let Some(value) = network.get(key)
                {
                    a.insert(key.into(), value.clone());
                }
            }
            a.retain(|k, _| l.diagram_field(k));
            let preset = l.diagram_preset(self);
            if preset.is_some() || !a.is_empty() || l.allowed_networks().is_empty() {
                let label = if l.is_trunk() {
                    "トランク".into()
                } else if let Some(role) = l.attrs.get("role").filter(|v| !v.trim().is_empty()) {
                    if l.relation == Relation::Storage {
                        a.insert("role".into(), role.clone());
                    }
                    role.clone()
                } else if l.relation == Relation::Storage
                    || (l.relation == Relation::Network && preset.is_none() && a.is_empty())
                {
                    l.relation.title().to_string()
                } else if preset.is_none() && a.is_empty() {
                    "接続".into()
                } else {
                    String::new()
                };
                let sample = Some(LegendSample::Link {
                    relation: l.relation,
                    trunk: l.is_trunk(),
                });
                add(preset, l.style.clone(), a, label, sample);
            }
            for id in l.allowed_networks() {
                add(
                    Some(*id),
                    Style::default(),
                    Attributes::new(),
                    String::new(),
                    None,
                );
            }
        }
        for b in sheet.breakouts.iter().filter(|b| include(b.id)) {
            let mut a = attrs(&b.attrs);
            if let Some(v) = a.get_mut("output_speed") {
                *v = format!("{} × {v}", b.outputs.len());
            }
            add(
                b.preset,
                b.style.clone(),
                a,
                "ブレークアウト".into(),
                Some(LegendSample::Breakout {
                    output: Box::new(b.output_style.clone()),
                }),
            );
        }
    }
    pub(crate) fn legend_title_rows(&self, legend: &Shape) -> i32 {
        let size = legend.font_size(legend.preset.and_then(|id| self.preset(id).ok()), 14);
        ((legend.name.lines().count().max(1) as f32 * f32::from(size) * 1.4 + 3.) / geometry::PITCH)
            .ceil() as i32
    }
    pub(crate) fn legend_item_size(desc: &str, size: u8) -> Point {
        let stride = (i32::from(size) * 2 + 23) / 24;
        pt(
            geometry::columns(desc, size).saturating_add(4),
            stride.saturating_mul(desc.lines().count().max(1) as i32),
        )
    }
    pub(crate) fn network_table(&self, legend: &Shape, size: u8) -> Option<NetworkTable> {
        if legend.vertical || legend.entries.is_empty() {
            return None;
        }
        let mut rows = vec![[
            "用途".into(),
            "VLAN ID".into(),
            "IPセグメント".into(),
            "説明".into(),
        ]];
        let mut has_subnet = false;
        let mut has_notes = false;
        for e in &legend.entries {
            let p = e.preset.and_then(|id| self.preset(id).ok());
            if e.hide_details
                || p.is_some_and(|p| p.category != Category::Network)
                || !matches!(
                    e.sample,
                    None | Some(LegendSample::Link {
                        relation: Relation::Network,
                        trunk: false
                    })
                )
            {
                return None;
            }
            let value = |k| network_value(p, &e.attrs, k).unwrap_or("").trim();
            if ["speed", "medium", "output_speed", "standard"]
                .iter()
                .any(|k| !value(k).is_empty())
            {
                return None;
            }
            let mut row = [
                value("network").to_owned(),
                value("vlan").to_owned(),
                value("subnet").to_owned(),
                e.description.clone(),
            ];
            if row[..3].iter().all(String::is_empty) || row.iter().any(|s| s.contains(['\n', '\r']))
            {
                return None;
            }
            if let Some(key) = p.and_then(|p| self.network_key(p)) {
                let col = usize::from(!row[1].is_empty());
                row[col] = format!("{} {key}", row[col]);
            }
            has_subnet |= !row[2].is_empty();
            has_notes |= !row[3].is_empty();
            for field in &mut row[..3] {
                if field.is_empty() {
                    *field = "—".into();
                }
            }
            rows.push(row);
        }
        if !has_subnet {
            return None;
        }
        let widths = std::array::from_fn(|i| {
            if i == 3 && !has_notes {
                return 0;
            }
            rows.iter()
                .map(|row| geometry::columns(&row[i], size))
                .max()
                .unwrap_or(0)
        });
        Some(NetworkTable {
            rows,
            widths,
            stride: (f32::from(size) * 2.15).ceil(),
        })
    }
    pub fn with_legend_items(
        &self,
        original: &Shape,
        entries: Vec<Entry>,
        horizontal: bool,
    ) -> Shape {
        let old = self.legend_size(original);
        let mut legend = original.clone();
        legend.entries = entries;
        legend.vertical = horizontal;
        let next = self.legend_size(&legend);
        // Auto-fit each dimension, but preserve an intentionally larger frame.
        let b = &mut legend.bounds;
        b.w = if b.w <= old.x {
            next.x
        } else {
            b.w.max(next.x)
        };
        b.h = if b.h <= old.y {
            next.y
        } else {
            b.h.max(next.y)
        };
        legend
    }
    pub fn legend_size(&self, legend: &Shape) -> Point {
        let preset = legend.preset.and_then(|id| self.preset(id).ok());
        let size = legend.font_size(preset, 13);
        let title_width = geometry::columns(&legend.name, legend.font_size(preset, 14)) + 1;
        if let Some(table) = self.network_table(legend, size) {
            let dims = table.size();
            return pt(
                dims.x.max(title_width),
                dims.y + self.legend_title_rows(legend),
            );
        }
        let mut w: i32 = 0;
        let mut h: i32 = 0;
        for e in &legend.entries {
            let dims = Self::legend_item_size(&self.entry_info(e).0, size);
            if legend.vertical {
                w = w.saturating_add(dims.x);
                h = h.max(dims.y);
            } else {
                w = w.max(dims.x);
                h = h.saturating_add(dims.y);
            }
        }
        pt(
            w.max(title_width).max(4),
            h.saturating_add(self.legend_title_rows(legend))
                .saturating_add(1),
        )
    }
    pub(crate) fn fit_legends(&mut self, index: usize) {
        let sizes: Vec<_> = self.sheets[index]
            .shapes
            .iter()
            .enumerate()
            .filter(|(_, s)| s.kind == Kind::Legend)
            .map(|(i, s)| (i, self.legend_size(s)))
            .collect();
        for (i, size) in sizes {
            let b = &mut self.sheets[index].shapes[i].bounds;
            b.w = b.w.max(size.x);
            b.h = b.h.max(size.y);
        }
    }
    pub(crate) fn assign_definition(
        &mut self,
        i: usize,
        ids: &[Id],
        preset: Option<Id>,
        confirm: bool,
    ) -> Result<()> {
        let sheet = &self.sheets[i];
        sheet.require_ids(ids)?;
        let Some((category, ..)) = sheet.definition_target(ids[0]) else {
            return Err(Error::invalid(
                "物理配線または論理配線・LAN を選択してください",
            ));
        };
        if let Some(id) = preset {
            let p = self.preset(id)?;
            ensure!(
                !p.hidden && p.category == category,
                "配線の種類に合う定義を選択してください"
            );
        }
        // The confirmation covers the entire selection. Gather overrides
        // before changing any wire and ignore references that stay unchanged.
        let mut standards = Vec::new();
        for &id in ids {
            let target = sheet.definition_target(id);
            ensure!(
                target.is_some_and(|(cat, ..)| cat == category),
                "同じ種類の配線を選択してください"
            );
            if !confirm
                && preset.is_some()
                && let Some((Category::Physical, old, attrs)) = target
                && old != preset
                && let Some(s) = attrs.get("standard").filter(|s| !s.trim().is_empty())
            {
                standards.push(s.trim());
            }
        }
        if !standards.is_empty() {
            let count = standards.len();
            standards.sort_unstable();
            standards.dedup();
            let shown = standards.len().min(5);
            let mut list = standards[..shown].join("、");
            if standards.len() > shown {
                list.push_str(&format!("　ほか {} 種類", standards.len() - shown));
            }
            return Err(Error::confirm(format!(
                "選択した配線の速度・媒体・規格を選んだ定義の値に置き換えます。\n個別規格を置き換える配線　{count} 件\n{list}"
            )));
        }
        let keys: &[&str] = match category {
            Category::Physical => &["speed", "medium", "standard"],
            Category::Network => &["network", "vlan", "subnet"],
            Category::Format => unreachable!(),
        };
        let selected: HashSet<_> = ids.iter().copied().collect();
        let replace = |current: &mut Option<Id>, attrs: &mut Attributes, style: &mut Style| {
            if *current == preset {
                return;
            }
            let old = current.and_then(|id| self.presets.iter().find(|p| p.id == id));
            if preset.is_none() {
                // Leave an inactive layer's reference and legacy local fields alone.
                if old.is_some_and(|p| p.category == category) {
                    *current = None;
                }
                return;
            }
            if let Some(previous) = old.filter(|p| p.category != category) {
                previous.inherit_attributes(attrs);
                if previous.category == Category::Format {
                    *style = previous.style.clone().with(style);
                }
            }
            attrs.retain(|key, _| !keys.contains(&key.as_str()));
            *current = preset;
        };
        let sheet = &mut self.sheets[i];
        for l in sheet.links.iter_mut().filter(|l| selected.contains(&l.id)) {
            replace(&mut l.preset, &mut l.attrs, &mut l.style);
        }
        for b in sheet
            .breakouts
            .iter_mut()
            .filter(|b| selected.contains(&b.id))
        {
            replace(&mut b.preset, &mut b.attrs, &mut b.style);
        }
        for s in sheet.shapes.iter_mut().filter(|s| selected.contains(&s.id)) {
            replace(&mut s.preset, &mut s.attrs, &mut s.style);
        }
        Ok(())
    }

    pub(crate) fn apply_preset(&mut self, i: usize, ids: &[Id], preset: Id) -> Result<()> {
        let p = self.preset(preset)?;
        ensure!(!p.hidden, "非表示の定義は再表示してから適用してください");
        let category = p.category;
        let sheet = &mut self.sheets[i];
        sheet.require_ids(ids)?;
        // A new network replaces the local network values. A change of
        // format alone keeps the effective values of the previous definition.
        let replace = |old: Option<Id>, attrs: &mut Attributes| {
            if let Some(prev) = old.and_then(|id| self.presets.iter().find(|p| p.id == id))
                && prev.category != category
            {
                prev.inherit_attributes(attrs);
            }
            let keys = match category {
                Category::Network => &["network", "vlan", "subnet"][..],
                Category::Physical => &["speed", "medium", "standard"][..],
                Category::Format => &[],
            };
            attrs.retain(|key, _| !keys.contains(&key.as_str()));
        };
        for s in &mut sheet.shapes {
            if ids.contains(&s.id) {
                if s.kind == Kind::Segment {
                    replace(s.preset, &mut s.attrs);
                }
                s.preset = Some(preset);
                s.style = s.style.markers_only();
            }
        }
        for l in &mut sheet.links {
            if !ids.contains(&l.id) {
                continue;
            }
            replace(l.preset, &mut l.attrs);
            l.preset = Some(preset);
            l.style = l.style.markers_only();
        }
        for b in &mut sheet.breakouts {
            if ids.contains(&b.id) {
                b.preset = Some(preset);
                b.style = Style::default();
                b.output_style = Style::default();
            }
        }
        Ok(())
    }
}
