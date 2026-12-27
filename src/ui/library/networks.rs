//! One source for the drawing palette, its drop-downs and the inspector.
//! Saved definitions belong to the document. A combination used in a drawing
//! is only a view of those objects, never an extra preset written on a click.
use super::*;

const KEYS: [&str; 3] = ["network", "vlan", "subnet"];

#[derive(Clone)]
pub(in crate::ui) struct Network<'a> {
    pub preset: Option<&'a Preset>,
    pub values: WireSettings,
    objects: Vec<Id>,
    has_wires: bool,
}

impl<'a> Network<'a> {
    pub fn saved(&self) -> bool {
        self.preset.is_some() && self.values == WireSettings::default()
    }

    fn definition_style(&self) -> Style {
        Style {
            stroke: self.style().stroke,
            width: self.values.style.width.or_else(|| self.preset?.style.width),
            dashed: self
                .values
                .style
                .dashed
                .or_else(|| self.preset?.style.dashed),
            ..Style::default()
        }
    }

    pub fn usage(self) -> Usage {
        let mut draft = Preset {
            id: Id::new_v4(),
            category: Category::Network,
            name: self.get("network").to_owned(),
            style: self.definition_style(),
            ..Default::default()
        };
        for k in ["vlan", "subnet"] {
            let value = self.get(k);
            if !value.is_empty() {
                draft.attrs.insert(k.into(), value.into());
            }
        }
        Usage {
            original: draft.clone(),
            draft,
            ids: self.objects,
            has_wires: self.has_wires,
            pattern_chosen: false,
            register: false,
        }
    }
    pub fn id(&self) -> Option<Id> {
        self.preset.map(|p| p.id)
    }
    pub fn get(&self, key: &str) -> &str {
        palette::network_value(self.preset, &self.values.fields, key)
            .unwrap_or("")
            .trim()
    }
    pub fn style(&self) -> Style {
        self.values.preview(self.preset, false)
    }
    fn key(&self) -> ([String; 3], String) {
        (
            KEYS.map(|k| self.get(k).to_owned()),
            self.style().stroke.unwrap_or_default().to_ascii_uppercase(),
        )
    }
    fn label(&self, doc: &Document, key: &str) -> String {
        let mut parts = doc.network_labels(self.id(), &self.values.fields);
        if key == "vlan" && parts.len() > 1 {
            parts.reverse();
        }
        parts.join("  ")
    }
    pub fn matches(&self, doc: &Document, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }
        if let Some(p) = self.preset
            && self.values.fields.is_empty()
        {
            return preset_match(doc, p, query);
        }
        let label = self.label(doc, "network");
        let search = format!(
            "{} {label} {} {}",
            category_name(Category::Network),
            label.replace(' ', ""),
            self.get("subnet")
        )
        .to_lowercase();
        query
            .to_lowercase()
            .split_whitespace()
            .all(|q| search.contains(q))
    }
}

pub(in crate::ui) fn choices<'a>(doc: &'a Document, sheet: &Sheet) -> Vec<Network<'a>> {
    let mut choices: Vec<Network<'_>> = Vec::new();
    let mut seen = std::collections::HashMap::new();
    // Keep distinct explicitly saved IDs selectable, even when they currently
    // look identical. Repeated drawing objects do not get their own row.
    for preset in doc
        .presets
        .iter()
        .filter(|p| p.category == Category::Network && !p.hidden)
    {
        let item = Network {
            preset: Some(preset),
            values: WireSettings::default(),
            objects: Vec::new(),
            has_wires: false,
        };
        seen.insert(item.key(), choices.len());
        choices.push(item);
    }
    let shared = palette::NetworkLabels::new(sheet);
    let objects = sheet
        .links
        .iter()
        .filter(|l| l.relation == Relation::Network && !l.is_trunk())
        .map(|l| {
            (
                l.id,
                l.diagram_preset(doc),
                shared.branch_network(doc, l),
                &l.style,
                true,
            )
        })
        .chain(
            sheet
                .shapes
                .iter()
                .filter(|s| s.kind == Kind::Segment)
                .map(|s| (s.id, s.preset, &s.attrs, &s.style, false)),
        );
    for (object, id, attrs, style, wire) in objects {
        let preset = id
            .and_then(|id| doc.preset(id).ok())
            .filter(|p| p.category == Category::Network);
        if preset.is_some_and(|p| p.hidden) {
            continue;
        }
        let mut values = WireSettings::default();
        for k in KEYS {
            if let Some(v) = attrs.get(k)
                && v.trim() != preset.and_then(|p| p.attribute(k)).unwrap_or("").trim()
            {
                values.fields.insert(k.to_owned(), v.clone());
            }
        }
        values.style.stroke = style.stroke.clone().filter(|c| c != "none");
        values.style.dashed = style.dashed;
        if wire {
            values.style.width = style.width;
        }
        // Compare each line's resolved values before aggregating. Once a
        // field differs within the group, a later line must not revive it
        // from the first preset.
        if let Some(p) = preset {
            values.style.width = values.style.width.or(p.style.width);
            values.style.dashed = values.style.dashed.or(p.style.dashed);
        }
        let mut item = Network {
            preset,
            values,
            objects: Vec::new(),
            has_wires: wire,
        };
        if KEYS.iter().all(|k| item.get(k).is_empty()) {
            continue;
        }
        let key = item.key();
        let Some(&index) = seen.get(&key) else {
            seen.insert(key, choices.len());
            item.objects.push(object);
            choices.push(item);
            continue;
        };
        let choice = &mut choices[index];
        if choice.saved() {
            continue;
        }
        // The same VLAN can be derived from several definitions. A shared
        // choice must not inherit the first wire's definition in that case.
        if choice.id() != item.id() {
            choice.values.style.stroke = choice.style().stroke;
            choice.preset = None;
            choice.values.fields = KEYS
                .into_iter()
                .zip(key.0)
                .filter(|(_, v)| !v.is_empty())
                .map(|(k, v)| (k.into(), v))
                .collect();
        }
        let common = &mut choice.values.style;
        // Wires are collected first. A LAN bar's independent width must
        // not erase the common wire width when reopening the editor.
        if wire && common.width != item.values.style.width {
            common.width = None;
        }
        if common.dashed != item.values.style.dashed {
            common.dashed = None;
        }
        choice.objects.push(object);
        choice.has_wires |= wire;
    }
    // A group with a single shared definition keeps inheriting its defaults
    // when the palette is used to draw the next wire.
    for choice in &mut choices {
        if let Some(p) = choice.preset {
            let style = &mut choice.values.style;
            if style.width == p.style.width {
                style.width = None;
            }
            if style.dashed == p.style.dashed {
                style.dashed = None;
            }
        }
    }
    choices
}

pub(super) fn palette<'a>(doc: &'a Document, sheet: &Sheet, query: &str) -> Vec<Network<'a>> {
    let mut items = choices(doc, sheet);
    // Avoid an extra unnumbered quick action beside the VLANs using that
    // purpose. The purpose itself is always available in the drop-down.
    let family = |n: &Network<'_>| (n.get("network").to_owned(), n.style().stroke);
    let numbered = items
        .iter()
        .filter(|n| !n.get("network").is_empty() && !n.get("vlan").is_empty())
        .map(family)
        .collect::<std::collections::HashSet<_>>();
    items.retain(|n| {
        n.matches(doc, query)
            && (!n.get("vlan").is_empty()
                || !n.get("subnet").is_empty()
                || !numbered.contains(&family(n)))
    });
    items.sort_by_cached_key(|n| {
        (
            n.preset.is_some(),
            n.get("network").to_owned(),
            n.get("vlan").parse::<u16>().unwrap_or(0),
        )
    });
    items
}

enum Pick<'a> {
    Clear,
    Apply(Network<'a>),
}

fn pick<'a>(
    ui: &mut Ui,
    doc: &'a Document,
    sheet: &Sheet,
    key: &str,
    current: &Network<'_>,
) -> Option<Pick<'a>> {
    let purpose = key == "network";
    let mut options = choices(doc, sheet);
    options.retain(|n| !n.get(key).is_empty());
    if !purpose {
        options.sort_by_key(|n| n.get(key).parse::<u16>().unwrap_or(u16::MAX));
    }
    ui.set_width(239.);
    ui.spacing_mut().item_spacing.y = 2.;
    let empty = current.get(key).is_empty();
    if ui
        .selectable_label(
            empty,
            if purpose {
                "用途なし"
            } else {
                "VLAN なし"
            },
        )
        .clicked()
    {
        ui.close();
        return (!empty).then_some(Pick::Clear);
    }
    if options.is_empty() {
        ui.label(subtle("入力して作図すると、ここから選べます。"));
        return None;
    }
    let active = current.key();
    eg::ScrollArea::vertical()
        .max_height(224.)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for n in options {
                let label = n.label(doc, key);
                let subnet = n.get("subnet");
                let selected =
                    n.key() == active && (n.id() == current.id() || current.id().is_none());
                if properties::forms::wire_choice(ui, &label, subnet, &n.style(), selected)
                    .on_hover_text(format!("{label}  {subnet}"))
                    .clicked()
                {
                    ui.close();
                    return Some(Pick::Apply(n));
                }
            }
            None
        })
        .inner
}

fn override_value(attrs: &mut Attributes, preset: Option<&Preset>, key: &str, value: String) {
    if value == preset.and_then(|p| p.attribute(key)).unwrap_or("") {
        attrs.remove(key);
    } else {
        attrs.insert(key.into(), value);
    }
}

/// This is a draft for a set of matching, unsaved uses on this sheet.
/// Only an explicit registration creates a new persistent definition.
pub(in crate::ui) struct Usage {
    original: Preset,
    pub draft: Preset,
    pub ids: Vec<Id>,
    pub has_wires: bool,
    // A mixed group can show the same fallback before and after a click.
    // Only an explicit choice should replace the individual patterns.
    pub pattern_chosen: bool,
    pub register: bool,
}

impl Usage {
    pub fn commands(&self, doc: &Document, sheet: &Sheet) -> Vec<Command> {
        let mut changes = Vec::new();
        if self.register {
            changes.push(Command::AddPreset {
                preset: self.draft.clone(),
            });
        }
        let set_dash = self.pattern_chosen || self.draft.style.dashed != self.original.style.dashed;
        let set_width = self.pattern_chosen || self.draft.style.width != self.original.style.width;
        let edit = |id: &mut Option<Id>, attrs: &mut Attributes, style: &mut Style| {
            let old = id.and_then(|pid| doc.preset(pid).ok());
            if self.register {
                // Keep the inactive physical attributes for a later switch
                // back, but never apply that layer's style to a logical wire.
                if let Some(p) = old {
                    if p.category != Category::Physical {
                        let mut inherited = p.style.clone();
                        // A common width belongs to the new definition. Only
                        // differing widths and explicit overrides stay local.
                        if inherited.width == self.draft.style.width {
                            inherited.width = None;
                        }
                        *style = inherited.with(style);
                    }
                    for (k, v) in &p.attrs {
                        attrs.entry(k.clone()).or_insert_with(|| v.clone());
                    }
                }
                attrs.retain(|k, _| !KEYS.contains(&k.as_str()));
                style.stroke = None;
                if set_dash || style.dashed == self.draft.style.dashed {
                    style.dashed = None;
                }
                *id = Some(self.draft.id);
            } else {
                for key in KEYS {
                    let value = self.draft.attribute(key).unwrap_or("");
                    if value != self.original.attribute(key).unwrap_or("") {
                        override_value(attrs, old, key, value.into());
                    }
                }
                if set_dash {
                    style.dashed = self.draft.style.dashed;
                }
                if self.draft.style.stroke != self.original.style.stroke {
                    style.stroke.clone_from(&self.draft.style.stroke);
                }
            }
        };
        for &id in &self.ids {
            if let Ok(l) = sheet.link(id) {
                let mut link = l.clone();
                edit(&mut link.preset, &mut link.attrs, &mut link.style);
                // LAN bars keep their own width. An explicit width change
                // applies to wires only, even in a combined selection.
                if set_width {
                    link.style.width = if self.register {
                        None
                    } else {
                        self.draft.style.width
                    };
                }
                if link != *l {
                    changes.push(Command::UpdateLink { link });
                }
            } else if let Ok(s) = sheet.shape(id) {
                let mut shape = s.clone();
                edit(&mut shape.preset, &mut shape.attrs, &mut shape.style);
                if self.register && s.style.width.is_none() {
                    // The new definition stores the wire width. A LAN bar
                    // or box must keep its own previously rendered width.
                    let old = s.display_style(doc).width.unwrap_or(1);
                    let inherited = if s.is_lan_line() {
                        Style::lan_line(Some(&self.draft)).width
                    } else {
                        self.draft.style.width
                    };
                    shape.style.width = (inherited.unwrap_or(1) != old).then_some(old);
                }
                if shape != *s {
                    changes.push(Command::UpdateShape { shape });
                }
            }
        }
        changes
    }
}

pub(in crate::ui) fn fields(
    ui: &mut Ui,
    doc: &Document,
    sheet: &Sheet,
    id: &mut Option<Id>,
    attrs: &mut Attributes,
    style: &mut Style,
    live: bool,
) {
    let original = (*id).and_then(|id| doc.preset(id).ok());
    let preset = original.filter(|p| p.category == Category::Network);
    for (key, label) in [("network", "用途"), ("vlan", "VLAN ID")] {
        let mut selected = None;
        let edit = ui
            .push_id(key, |ui| {
                let field = live.then(|| ui.make_persistent_id(("next-wire", key, *id)));
                let base = palette::network_value(preset, attrs, key).unwrap_or("");
                properties::forms::picker(
                    ui,
                    label,
                    base,
                    field,
                    &format!("{label}からネットワークを選ぶ"),
                    |ui| {
                        let current = Network {
                            objects: Vec::new(),
                            has_wires: false,
                            preset,
                            values: WireSettings {
                                fields: attrs.clone(),
                                style: style.clone(),
                            },
                        };
                        selected = pick(ui, doc, sheet, key, &current);
                    },
                )
            })
            .inner;
        if let Some(value) = edit {
            if key == "vlan" {
                // A changed number must never inherit the old subnet.
                if value == preset.and_then(|p| p.attribute(key)).unwrap_or("") {
                    attrs.remove("subnet");
                } else {
                    override_value(attrs, preset, "subnet", String::new());
                }
            }
            override_value(attrs, preset, key, value);
        }
        let Some(pick) = selected else { continue };
        if properties::forms::composing(ui.ctx()) {
            return;
        }
        if let Pick::Apply(item) = pick {
            let next = item.id();
            let mut values = item.values;
            let selected = item.preset;
            if key == "network"
                && ["vlan", "subnet"].into_iter().all(|k| {
                    palette::network_value(selected, &values.fields, k).is_none_or(|s| s.is_empty())
                })
            {
                // A saved purpose alone is also useful for an existing VLAN.
                for k in ["vlan", "subnet"] {
                    if let Some(v) =
                        palette::network_value(preset, attrs, k).filter(|s| !s.is_empty())
                    {
                        values.fields.insert(k.into(), v.into());
                    }
                }
                if live {
                    if values.style.stroke.is_none() {
                        values.style.stroke.clone_from(&style.stroke);
                    }
                    values.style.width = style.width.or(values.style.width);
                    values.style.dashed = style.dashed.or(values.style.dashed);
                }
            }
            if let Some(previous) = original.filter(|p| p.category != Category::Network) {
                for (k, v) in &previous.attrs {
                    attrs.entry(k.clone()).or_insert_with(|| v.clone());
                }
            }
            attrs.retain(|k, _| !KEYS.contains(&k.as_str()));
            attrs.extend(values.fields);
            *id = next;
            if live {
                *style = values.style;
            } else {
                // Changing an existing network leaves the object's own line
                // width, pattern and end decorations intact.
                style.stroke = values.style.stroke;
            }
        } else if key == "vlan" {
            override_value(attrs, preset, "vlan", String::new());
            override_value(attrs, preset, "subnet", String::new());
        } else if !live {
            // Clearing an existing object's purpose is the same as typing
            // an empty value. Keep the other fields and style inherited.
            override_value(attrs, preset, key, String::new());
        } else {
            if let Some(p) = preset {
                for k in ["vlan", "subnet"] {
                    if let Some(v) = p.attribute(k) {
                        attrs.entry(k.into()).or_insert_with(|| v.into());
                    }
                }
                *id = None;
            }
            attrs.remove("network");
        }
        return;
    }
}
