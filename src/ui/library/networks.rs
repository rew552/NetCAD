//! One source for the drawing palette, its drop-downs and the inspector.
//! Saved definitions belong to the document. A combination used in a drawing
//! is only a view of those objects, never an extra preset written on a click.
use super::*;

const KEYS: [&str; 3] = ["network", "vlan", "subnet"];

pub(in crate::ui) fn vlan_id(value: &str) -> Option<u16> {
    let digits = geometry::halfwidth_digits(value.trim());
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|n| (1..=4094).contains(n))
}

fn field_value(key: &str, value: &str) -> String {
    if key == "vlan"
        && let Some(id) = vlan_id(value)
    {
        return id.to_string();
    }
    value.trim().to_owned()
}

#[derive(Clone, Copy, Default)]
pub(in crate::ui) struct Mixed {
    pub width: bool,
    pub dashed: bool,
}
impl Mixed {
    pub fn any(self) -> bool {
        self.width || self.dashed
    }
}

#[derive(Clone, Default)]
pub(in crate::ui) struct Network<'a> {
    pub preset: Option<&'a Preset>,
    pub values: WireSettings,
    objects: Vec<Id>,
    has_wires: bool,
    mixed: Mixed,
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
            mixed: self.mixed,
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
            KEYS.map(|k| field_value(k, self.get(k))),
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
        if self.values.physical {
            let text = format!(
                "{} {}",
                category_name(Category::Physical),
                PHYSICAL_KEYS.map(|key| self.get(key)).join(" ")
            )
            .to_lowercase();
            return query
                .to_lowercase()
                .split_whitespace()
                .all(|q| text.contains(q));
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
    collect_networks(doc, sheet, true)
}

// The drawing palette de-duplicates lookalikes for quick selection. Editing
// needs both scopes: an unrelated local line must stay independently editable
// even when its values happen to match a saved definition.
pub(in crate::ui) fn sheet_uses(doc: &Document, sheet: &Sheet, category: Category) -> Vec<Usage> {
    if category == Category::Physical {
        return physical_uses(doc, sheet);
    }
    collect_networks(doc, sheet, false)
        .into_iter()
        .map(Network::usage)
        .collect()
}

fn collect_networks<'a>(doc: &'a Document, sheet: &Sheet, include_saved: bool) -> Vec<Network<'a>> {
    let mut choices: Vec<Network<'_>> = Vec::new();
    let mut seen = std::collections::HashMap::new();
    // Keep distinct explicitly saved IDs selectable, even when they currently
    // look identical. Repeated drawing objects do not get their own row.
    for preset in doc
        .presets
        .iter()
        .filter(|p| include_saved && p.category == Category::Network && !p.hidden)
    {
        let item = Network {
            preset: Some(preset),
            values: WireSettings::default(),
            objects: Vec::new(),
            has_wires: false,
            mixed: Mixed::default(),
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
        let source = id.and_then(|id| doc.preset(id).ok());
        let preset = source.filter(|p| p.category == Category::Network);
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
        // Format-only definitions supply appearance, never a VLAN or purpose.
        let format = source.filter(|p| p.category == Category::Format);
        values.style.stroke = style
            .stroke
            .clone()
            .or_else(|| format?.style.stroke.clone())
            .filter(|c| c != "none");
        values.style.dashed = style.dashed;
        if wire {
            values.style.width = style.width;
        }
        // Compare each line's resolved values before aggregating. Once a
        // field differs within the group, a later line must not revive it
        // from the first preset.
        if let Some(p) = preset.or(format) {
            values.style.width = values.style.width.or(p.style.width);
            values.style.dashed = values.style.dashed.or(p.style.dashed);
        }
        let mut item = Network {
            preset,
            values,
            objects: Vec::new(),
            has_wires: wire,
            mixed: Mixed::default(),
        };
        if KEYS.iter().all(|k| item.get(k).is_empty()) {
            continue;
        }
        let key = item.key();
        if !include_saved
            && let Some(p) = preset
            && item.values.fields.is_empty()
        {
            let local = item.style();
            let base = p.preview_style();
            if local.stroke == base.stroke
                && local.dashed == base.dashed
                && (!wire || local.width == base.width)
            {
                continue;
            }
        }
        let Some(&index) = seen.get(&key) else {
            seen.insert(key, choices.len());
            item.objects.push(object);
            choices.push(item);
            continue;
        };
        let choice = &mut choices[index];
        if include_saved && choice.saved() {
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
            choice.mixed.width |= common.width.unwrap_or(2) != item.values.style.width.unwrap_or(2);
            common.width = None;
        }
        if common.dashed != item.values.style.dashed {
            choice.mixed.dashed |=
                common.dashed.unwrap_or(false) != item.values.style.dashed.unwrap_or(false);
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

pub(super) fn palette<'a>(doc: &'a Document, sheet: &Sheet, cat: Category) -> Vec<Network<'a>> {
    if cat == Category::Physical {
        return physical_choices(doc, sheet);
    }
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
        !n.get("vlan").is_empty() || !n.get("subnet").is_empty() || !numbered.contains(&family(n))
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

const PHYSICAL_KEYS: [&str; 3] = ["speed", "medium", "standard"];

pub(in crate::ui) fn drawing_fields(p: &Preset) -> [String; 3] {
    let keys = if p.category == Category::Physical {
        PHYSICAL_KEYS
    } else {
        KEYS
    };
    keys.map(|k| field_value(k, p.attribute(k).unwrap_or("")))
}

// Use only the visible wire values. A display name, a note or an endpoint
// marker never makes another speed/VLAN choice.
pub(in crate::ui) fn drawing_key(p: &Preset) -> ([String; 3], Style) {
    let sample = p.preview_style();
    (
        drawing_fields(p),
        Style {
            stroke: sample.stroke.map(|s| s.to_ascii_uppercase()),
            width: sample.width,
            dashed: Some(sample.dashed.unwrap_or(false)),
            ..Default::default()
        },
    )
}

fn physical_choices<'a>(doc: &'a Document, sheet: &Sheet) -> Vec<Network<'a>> {
    let mut picked = std::collections::HashSet::new();
    let mut choices = vec![];
    for p in doc
        .presets
        .iter()
        .filter(|p| p.category == Category::Physical && !p.hidden)
    {
        picked.insert(drawing_key(p));
        choices.push(Network {
            preset: Some(p),
            ..Default::default()
        });
    }
    for usage in physical_uses(doc, sheet) {
        let p = usage.draft;
        if picked.insert(drawing_key(&p)) {
            choices.push(Network {
                values: WireSettings {
                    physical: true,
                    fields: p.attrs,
                    style: p.style,
                },
                ..Default::default()
            });
        }
    }
    choices
}

fn physical_uses(doc: &Document, sheet: &Sheet) -> Vec<Usage> {
    let mut groups: Vec<Usage> = Vec::new();
    let mut seen = std::collections::HashMap::new();
    let wires = sheet
        .links
        .iter()
        .filter(|l| l.relation == Relation::Physical)
        .map(|l| {
            let pid = l.diagram_preset(doc);
            // Trunk accents and end markers do not define a cable type.
            let style = Relation::Physical.line_style(doc.style(pid, &l.style));
            (l.id, pid, &l.attrs, style)
        })
        .chain(
            sheet
                .breakouts
                .iter()
                .map(|b| (b.id, b.preset, &b.attrs, b.display_styles(doc).0)),
        );
    for (id, pid, local, effective) in wires {
        let base = pid
            .and_then(|id| doc.preset(id).ok())
            .filter(|p| p.category == Category::Physical);
        if base.is_some_and(|p| p.hidden) {
            continue;
        }
        let values = PHYSICAL_KEYS.map(|k| {
            local
                .get(k)
                .map(String::as_str)
                .or_else(|| base?.attribute(k))
                .unwrap_or("")
                .trim()
                .to_owned()
        });
        if values.iter().all(String::is_empty) {
            continue;
        }
        if let Some(p) = base {
            let standard = p.preview_style();
            if PHYSICAL_KEYS
                .iter()
                .zip(&values)
                .all(|(k, v)| p.attribute(k).unwrap_or("").trim() == v)
                && effective.stroke == standard.stroke
                && effective.width == standard.width
                && effective.dashed.unwrap_or(false) == standard.dashed.unwrap_or(false)
            {
                continue;
            }
        }
        let style = Style {
            stroke: effective.stroke.map(|s| s.to_ascii_uppercase()),
            width: effective.width,
            dashed: Some(effective.dashed.unwrap_or(false)),
            ..Default::default()
        };
        let index = *seen
            .entry((values.clone(), style.clone()))
            .or_insert_with(|| {
                let draft = Preset {
                    id: Id::new_v4(),
                    category: Category::Physical,
                    attrs: PHYSICAL_KEYS
                        .into_iter()
                        .zip(values)
                        .filter(|(_, v)| !v.is_empty())
                        .map(|(k, v)| (k.into(), v))
                        .collect(),
                    style,
                    ..Default::default()
                };
                groups.push(Usage {
                    original: draft.clone(),
                    draft,
                    ids: Vec::new(),
                    has_wires: true,
                    mixed: Mixed::default(),
                    pattern_chosen: false,
                    register: false,
                });
                groups.len() - 1
            });
        groups[index].ids.push(id);
    }
    groups
}

fn override_value(attrs: &mut Attributes, preset: Option<&Preset>, key: &str, value: String) {
    if value == preset.and_then(|p| p.attribute(key)).unwrap_or("") {
        attrs.remove(key);
    } else {
        attrs.insert(key.into(), value);
    }
}

fn edit_vlan(attrs: &mut Attributes, preset: Option<&Preset>, value: &str) {
    let current = palette::network_value(preset, attrs, "vlan").unwrap_or("");
    let number = field_value("vlan", value);
    if number == field_value("vlan", current) {
        return;
    }
    // Switching back to the definition restores its subnet. A different
    // number must not inherit a subnet from the previous VLAN.
    let original = preset.and_then(|p| p.attribute("vlan")).unwrap_or("");
    if number == field_value("vlan", original) {
        attrs.remove("vlan");
        attrs.remove("subnet");
    } else {
        attrs.insert(
            "vlan".into(),
            geometry::halfwidth_digits(value).into_owned(),
        );
        override_value(attrs, preset, "subnet", String::new());
    }
}

/// This is a draft for a set of matching, unsaved uses on this sheet.
/// Only an explicit registration creates a new persistent definition.
#[derive(Clone)]
pub(in crate::ui) struct Usage {
    pub original: Preset,
    pub draft: Preset,
    pub ids: Vec<Id>,
    pub has_wires: bool,
    pub mixed: Mixed,
    // A mixed group can show the same fallback before and after a click.
    // Only an explicit choice should replace the individual patterns.
    pub pattern_chosen: bool,
    pub register: bool,
}

impl Usage {
    pub fn changed(&self) -> bool {
        self.register || self.pattern_chosen || self.draft != self.original
    }

    pub fn commands(
        &self,
        doc: &Document,
        sheet: &Sheet,
        revised: &std::collections::HashMap<Id, &Preset>,
    ) -> Vec<Command> {
        let mut changes = Vec::new();
        let physical = self.draft.category == Category::Physical;
        let keys = if physical { PHYSICAL_KEYS } else { KEYS };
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
                // Preserve inactive values, including a purpose inherited
                // from the definition's title, for a later layer switch.
                if let Some(p) = old {
                    if p.category == self.draft.category || p.category == Category::Format {
                        let mut inherited = p.style.clone();
                        // A common width belongs to the new definition. Only
                        // differing widths and explicit overrides stay local.
                        if inherited.width == self.draft.style.width {
                            inherited.width = None;
                        }
                        *style = inherited.with(style);
                    }
                    p.inherit_attributes(attrs);
                }
                attrs.retain(|k, _| !keys.contains(&k.as_str()));
                style.stroke = None;
                if set_dash || style.dashed == self.draft.style.dashed {
                    style.dashed = None;
                }
                *id = Some(self.draft.id);
            } else {
                // Restoring the old default still needs an override if that
                // default is also changing in this batch.
                let base = id.and_then(|key| revised.get(&key).copied()).or(old);
                for key in keys {
                    let value = self.draft.attribute(key).unwrap_or("");
                    if value != self.original.attribute(key).unwrap_or("") {
                        override_value(attrs, base, key, value.into());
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
            } else if physical && let Ok(b) = sheet.cable(id) {
                let mut cable = b.clone();
                edit(&mut cable.preset, &mut cable.attrs, &mut cable.style);
                if set_width {
                    cable.style.width = if self.register {
                        None
                    } else {
                        self.draft.style.width
                    };
                }
                // This row describes the input. Only pin output properties
                // that the new common style would otherwise change.
                let (_, output) = b.display_styles(doc);
                let new = &self.draft.style;
                if (self.register || new.stroke != self.original.style.stroke)
                    && output.stroke != new.stroke
                {
                    cable.output_style.stroke = output.stroke;
                }
                if (self.register || set_width) && output.width != new.width {
                    cable.output_style.width = output.width;
                }
                if (self.register || set_dash)
                    && output.dashed.unwrap_or(false) != new.dashed.unwrap_or(false)
                {
                    cable.output_style.dashed = Some(output.dashed.unwrap_or(false));
                }
                if cable != *b {
                    changes.push(Command::UpdateBreakout {
                        cable,
                        confirm: false,
                    });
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
                let change = properties::forms::picker(
                    ui,
                    label,
                    base,
                    field,
                    &format!("{label}からネットワークを選ぶ"),
                    |value, base| {
                        value == base
                            || key == "vlan" && field_value(key, value) == field_value(key, base)
                    },
                    |ui| {
                        let current = Network {
                            objects: Vec::new(),
                            has_wires: false,
                            mixed: Mixed::default(),
                            preset,
                            values: WireSettings {
                                physical: false,
                                fields: attrs.clone(),
                                style: style.clone(),
                            },
                        };
                        selected = pick(ui, doc, sheet, key, &current);
                    },
                );
                // The sidebar previews each keystroke. Compare the final
                // number with the settings at the start of this edit, not
                // with a partial number that already cleared the subnet.
                if let Some(field) = field.filter(|_| key == "vlan") {
                    let start = field.with("initial-network");
                    if !ui.memory(|m| m.had_focus_last_frame(field)) {
                        ui.data_mut(|d| d.remove::<Attributes>(start));
                    }
                    if change.is_some() {
                        *attrs = ui.data_mut(|d| {
                            d.get_temp_mut_or_insert_with(start, || attrs.clone())
                                .clone()
                        });
                    }
                }
                change
            })
            .inner;
        if let Some(value) = edit {
            if key == "vlan" {
                edit_vlan(attrs, preset, &value);
            } else {
                override_value(attrs, preset, key, value);
            }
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
                previous.inherit_attributes(attrs);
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
