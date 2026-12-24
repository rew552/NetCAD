//! Built-ins are snapshots inside each new document. Editing one never changes another file.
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

pub fn defaults() -> Vec<Preset> {
    let mut out = vec![];
    let mut push =
        |category: Category, name: &str, stroke: &str, attrs: &[(&str, &str)], dashed: bool| {
            out.push(Preset {
                id: Id::new_v4(),
                category,
                name: name.to_string(),
                attrs: attrs
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
                style: Style {
                    stroke: Some(stroke.into()),
                    width: Some(2),
                    dashed: Some(dashed),
                    ..Default::default()
                },
                hidden: false,
            });
        };
    for (name, color) in [
        ("標準", "#64748B"),
        ("業務系", "#2563EB"),
        ("管理系", "#16803D"),
        ("ストレージ系", "#9333EA"),
        ("バックアップ系", "#D97706"),
        ("マイグレーション系", "#0891B2"),
        ("外部接続系", "#DC2626"),
    ] {
        push(Category::Network, name, color, &[], false);
    }
    for (name, color) in [
        ("1GbE", "#475569"),
        ("10GbE", "#1771AB"),
        ("25GbE", "#07856E"),
        ("40GbE", "#C1650A"),
        ("100GbE", "#7F4CAD"),
        ("200GbE", "#AA215C"),
        ("400GbE", "#AF502E"),
        ("800GbE", "#33722C"),
        ("FC", "#075985"),
        ("IB", "#6B7280"),
    ] {
        push(Category::Physical, name, color, &[("speed", name)], false);
    }
    for (name, speed, medium, standard, color) in [
        ("SAS A", "12 Gbit/s", "SAS", "SAS-3", "#087985"),
        ("SAS B", "12 Gbit/s", "SAS", "SAS-3", "#8153A5"),
        ("1G BASE-T", "1GbE", "銅線", "1000BASE-T", "#475569"),
        ("1G SX", "1GbE", "MMF", "1000BASE-SX", "#A94209"),
        ("1G LX", "1GbE", "SMF", "1000BASE-LX", "#A04879"),
        ("10G DAC", "10GbE", "DAC", "", "#087479"),
        ("10G SR", "10GbE", "MMF", "10GBASE-SR", "#007875"),
        ("10G LR", "10GbE", "SMF", "10GBASE-LR", "#3367BF"),
        ("25G DAC", "25GbE", "DAC", "", "#7052A3"),
        ("100G AOC", "100GbE", "AOC", "", "#184F7B"),
    ] {
        push(
            Category::Physical,
            name,
            color,
            &[("speed", speed), ("medium", medium), ("standard", standard)],
            false,
        );
    }
    for (name, color, dashed) in [
        ("システム境界", "#64748B", true),
        ("新規構築範囲", "#087E68", true),
        ("既存環境", "#6B7280", false),
        ("強調", "#BE4625", false),
        ("標準文字", "#273755", false),
    ] {
        push(Category::Format, name, color, &[], dashed);
    }
    out
}

impl Preset {
    pub fn summary(&self) -> String {
        let mut fields = vec![self.name.clone()];
        for k in ["vlan", "network", "subnet", "speed", "medium", "standard"] {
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
            if self.style.dashed == Some(true) {
                "破線"
            } else {
                "実線"
            }
            .into(),
        );
        if let Some(width) = self.style.width {
            fields.push(format!("{width} px"));
        }
        if let Some(color) = &self.style.stroke {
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

impl Document {
    // The first short label stays put when adding a preset. A second definition
    // with the same meaning on paper needs its own key, including in the legend.
    fn tag_label(&self, preset: &Preset) -> String {
        let label = preset.short_tag();
        let Some(index) = self.presets.iter().position(|p| p.id == preset.id) else {
            return label;
        };
        let numbered = label.trim_start().starts_with('#')
            || label.contains(['\n', '\r', '\t'])
            || label.chars().count() > 12
            || self.presets[..index].iter().any(|other| {
                other.category == Category::Network
                    && other.tag_color().eq_ignore_ascii_case(preset.tag_color())
                    && other.short_tag().trim() == label.trim()
            });
        if numbered {
            format!("#{}", index + 1)
        } else {
            label
        }
    }
    pub fn preset_title(&self, preset: &Preset) -> String {
        if preset.category == Category::Network {
            let tag = self.tag_label(preset);
            if tag.starts_with('#') {
                return format!("{} {tag}", preset.name);
            }
        }
        preset.name.clone()
    }
    pub(crate) fn trunk_labels(&self, sheet: &Sheet) -> HashMap<Id, String> {
        if sheet.links.iter().all(|l| l.trunk.is_empty()) {
            return HashMap::new();
        }
        let mut used = HashSet::new();
        for l in &sheet.links {
            used.extend(l.preset);
            used.extend(l.trunk.iter().copied());
        }
        for shape in &sheet.shapes {
            used.extend(shape.preset);
            used.extend(shape.entries.iter().filter_map(|e| e.preset));
        }
        let mut colors: HashMap<_, Vec<_>> = HashMap::new();
        for p in &self.presets {
            if p.category == Category::Network && used.contains(&p.id) {
                colors
                    .entry(p.tag_color().to_ascii_uppercase())
                    .or_default()
                    .push(p);
            }
        }
        colors
            .into_values()
            .filter(|group| group.len() > 1)
            .flatten()
            .map(|p| (p.id, self.tag_label(p)))
            .collect()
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
    pub fn references(&self, id: Id) -> Vec<String> {
        self.sheets
            .iter()
            .filter(|s| {
                s.shapes
                    .iter()
                    .any(|x| x.preset == Some(id) || x.entries.iter().any(|e| e.preset == Some(id)))
                    || s.links
                        .iter()
                        .any(|x| x.preset == Some(id) || x.trunk.contains(&id))
                    || s.breakouts.iter().any(|x| x.preset == Some(id))
            })
            .map(|s| s.name.clone())
            .collect()
    }
    pub fn entry_info(&self, e: &Entry) -> (String, Style) {
        let preset = e.preset.and_then(|id| self.preset(id).ok());
        let attrs = self.attributes(e.preset, &e.attrs);
        let mut parts = vec![];
        if let Some(p) = preset {
            parts.push(self.preset_title(p));
        }
        if !e.hide_details {
            for k in [
                "network",
                "vlan",
                "subnet",
                "speed",
                "output_speed",
                "medium",
                "standard",
            ] {
                if let Some(v) = attrs.get(k).filter(|s| !s.is_empty() && !parts.contains(s)) {
                    parts.push(match k {
                        "vlan" => format!("VLAN {v}"),
                        "output_speed" => format!("→ {v}"),
                        _ => v.clone(),
                    });
                }
            }
        }
        if !e.description.is_empty() {
            parts.push(e.description.clone());
        }
        (parts.join("  "), self.style(e.preset, &e.style))
    }
    pub fn legend_candidates(&self, sheet: &Sheet, selection: &[Id]) -> Vec<Entry> {
        let mut entries = vec![];
        self.append_legend(&mut entries, sheet, selection);
        entries
    }
    pub fn append_legend(&self, entries: &mut Vec<Entry>, sheet: &Sheet, selection: &[Id]) {
        let key = |e: &Entry| {
            (
                e.preset,
                self.style(e.preset, &e.style),
                self.attributes(e.preset, &e.attrs),
                e.sample.clone(),
                e.preset.is_none().then(|| e.description.clone()),
            )
        };
        let mut keys: HashSet<_> = entries.iter().map(key).collect();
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
            if keys.insert(key(&entry)) {
                entries.push(entry);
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
            .filter(|s| include(s.id) && s.kind != Kind::Legend)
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
                    (s.kind == Kind::Region).then_some(LegendSample::Region {}),
                );
            }
        }
        for l in sheet.links.iter().filter(|l| include(l.id)) {
            let a = attrs(&l.attrs);
            if l.preset.is_some() || !a.is_empty() || l.trunk.is_empty() {
                let label = if l.relation != Relation::Physical {
                    l.relation.title().to_string()
                } else if l.preset.is_none() && a.is_empty() {
                    "接続".into()
                } else {
                    String::new()
                };
                let style = if l.relation == Relation::Physical {
                    l.style.clone()
                } else {
                    l.display_style(self)
                };
                add(l.preset, style, a, label, None);
            }
            for id in &l.trunk {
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
    pub fn legend_size(&self, legend: &Shape) -> Point {
        let preset = legend.preset.and_then(|id| self.preset(id).ok());
        let size = legend.font_size(preset, 13);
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
        let title_width = geometry::columns(&legend.name, legend.font_size(preset, 14)) + 1;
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
    pub(crate) fn apply_preset(&mut self, i: usize, ids: &[Id], preset: Id) -> Result<()> {
        let p = self.preset(preset)?;
        ensure!(!p.hidden, "非表示の定義は再表示してから適用してください");
        let category = p.category;
        let sheet = &mut self.sheets[i];
        sheet.require_ids(ids, true)?;
        for s in &mut sheet.shapes {
            if ids.contains(&s.id) {
                s.preset = Some(preset);
                s.style = Style::default();
            }
        }
        for l in &mut sheet.links {
            if !ids.contains(&l.id) {
                continue;
            }
            if let Some(prev) = l
                .preset
                .and_then(|id| self.presets.iter().find(|p| p.id == id))
                && prev.category != category
            {
                for (k, v) in &prev.attrs {
                    l.attrs.entry(k.clone()).or_insert_with(|| v.clone());
                }
                if prev.category == Category::Network {
                    l.attrs
                        .entry("network".into())
                        .or_insert_with(|| prev.name.clone());
                }
            }
            let keys = match category {
                Category::Network => &["network", "vlan", "subnet"][..],
                Category::Physical => &["speed", "medium", "standard"][..],
                Category::Format => &[],
            };
            l.attrs.retain(|key, _| !keys.contains(&key.as_str()));
            l.preset = Some(preset);
            l.style = Style::default();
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
