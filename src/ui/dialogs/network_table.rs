//! One row per definition. Only the final batch may change the document.
mod grid;
mod physical;
use super::*;
pub(super) use grid::{editor, heading};
use library::{
    networks::{self, vlan_id},
    physical_name,
};

pub(in crate::ui) fn blank(category: Category) -> Preset {
    Preset {
        id: Id::new_v4(),
        category,
        style: if category == Category::Physical {
            Style::default()
        } else {
            Relation::Network.line_style(Style::default())
        },
        ..Default::default()
    }
}

fn empty(p: &Preset) -> bool {
    p.name.trim().is_empty()
        && p.attrs.values().all(|v| v.trim().is_empty())
        && (p.category != Category::Physical || physical_name(p).is_empty())
}

fn clean(mut p: Preset) -> Preset {
    p.name = p.name.trim().to_string();
    p.attrs.retain(|_, v| {
        *v = v.trim().to_string();
        !v.is_empty()
    });
    if p.category == Category::Network {
        if let Some(vlan) = p.attrs.get_mut("vlan")
            && let Some(n) = vlan_id(vlan)
        {
            *vlan = n.to_string();
            if p.name.is_empty() {
                p.name = format!("VLAN {n}");
            }
        }
    } else if p.name.is_empty() {
        p.name = physical_name(&p);
    }
    p
}

fn problem(row: &Preset) -> Option<&'static str> {
    if row.category == Category::Physical {
        if empty(row) {
            return Some("速度・規格、メディア、書式のいずれかを指定してください");
        }
        if clean(row.clone()).name.encode_utf16().count() > 256 {
            return Some("名前を256文字以内で入力してください");
        }
    } else {
        let vlan = row.attribute("vlan").unwrap_or("").trim();
        if vlan.is_empty() && row.name.trim().is_empty() {
            return Some("VLAN ID または用途を入力してください");
        }
        if !vlan.is_empty() && vlan_id(vlan).is_none() {
            return Some("VLAN ID は 1〜4094 の整数を1つ入力してください");
        }
    }
    None
}

fn key(p: &Preset) -> (String, [String; 3], Style) {
    let mut style = p.preview_style().without_markers();
    style.dashed.get_or_insert(false);
    let name = if p.category == Category::Physical {
        p.name.trim()
    } else {
        ""
    };
    (name.into(), networks::drawing_fields(p), style)
}

#[derive(Default)]
struct Usage {
    count: usize,
    sheets: Vec<String>,
}

impl Usage {
    fn caption(&self) -> String {
        format!("{}件 / {}シート", self.count, self.sheets.len())
    }
}

pub(in crate::ui) struct Saved {
    usage: Usage,
    initial: Preset,
    remove: bool,
    pub draft: Preset,
}

impl Saved {
    fn new(p: &Preset, usage: Usage) -> Self {
        let mut draft = p.clone();
        // A generated title is a hint, never a second editable value.
        if p.category == Category::Network {
            draft.name = p.network_name().unwrap_or_default().to_owned();
            draft.attrs.remove("network");
        } else if p.name == physical_name(p)
            || p.name
                == properties::PHYS_KEYS
                    .iter()
                    .filter_map(|(key, _)| p.attribute(key))
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
        {
            draft.name.clear();
        }
        Self {
            usage,
            initial: draft.clone(),
            remove: false,
            draft,
        }
    }
    fn changed(&self) -> bool {
        self.remove || self.draft != self.initial
    }
    fn update(&self, original: &Preset) -> Preset {
        // Patch only edited fields: notes, alternate titles, ignored values
        // and individually overridden attributes are not part of this table.
        let mut result = original.clone();
        let ready = clean(self.draft.clone());
        let mut retitle = self.draft.name != self.initial.name
            || (result.category == Category::Physical
                && self.initial.name.is_empty()
                && self.initial.style != self.draft.style
                && self.draft.attrs.is_empty());
        for &(key, _) in properties::definition_keys(result.category) {
            if key == "network" || self.draft.attrs.get(key) == self.initial.attrs.get(key) {
                continue;
            }
            if let Some(v) = ready.attrs.get(key) {
                result.attrs.insert(key.into(), v.clone());
            } else {
                result.attrs.remove(key);
            }
            retitle |= self.initial.name.is_empty()
                || key == "vlan" && !original.attrs.contains_key("network");
        }
        if retitle {
            result.name = ready.name;
            if result.category == Category::Network {
                result.attrs.remove("network");
            }
        }
        result.style = ready.style;
        result
    }
}

pub(in crate::ui) struct Table {
    pub category: Category,
    pub active: Id,
    id: Id,
    pick: bool,
    focus: Option<Id>,
    pub query: String,
    pub additions: Vec<Preset>,
    pub saved: Vec<Saved>,
}

impl Table {
    fn new(
        doc: &Document,
        mut row: Preset,
        pick: bool,
        usage: &mut std::collections::HashMap<Id, Usage>,
    ) -> Self {
        let category = row.category;
        if category == Category::Network {
            row.name = row.network_name().unwrap_or_default().into();
            row.attrs.remove("network");
        }
        let saved = doc
            .presets
            .iter()
            .filter(|p| !p.hidden && p.category == category)
            .map(|p| Saved::new(p, usage.remove(&p.id).unwrap_or_default()))
            .collect();
        Self {
            category,
            id: Id::new_v4(),
            active: row.id,
            additions: vec![row],
            pick,
            focus: None,
            query: String::new(),
            saved,
        }
    }

    fn changes(&self) -> usize {
        self.edits() + self.additions().count()
    }
    fn edits(&self) -> usize {
        self.saved.iter().filter(|p| p.changed()).count()
    }

    fn additions(&self) -> impl Iterator<Item = &Preset> {
        self.additions.iter().filter(|p| !empty(p))
    }

    fn validate(&self, doc: &Document) -> std::result::Result<(), String> {
        let mut seen = std::collections::HashSet::new();
        let existing: std::collections::HashMap<_, _> =
            doc.presets.iter().map(|p| (p.id, p)).collect();
        for item in self.saved.iter().filter(|s| !s.changed()) {
            if let Some(p) = existing.get(&item.draft.id) {
                seen.insert(key(p));
            }
        }
        for item in self.saved.iter().filter(|s| s.changed() && !s.remove) {
            if let Some(error) = problem(&item.draft) {
                return Err(format!("登録済み「{}」　{error}", describe(&item.initial)));
            }
            let original = doc.preset(item.draft.id).map_err(|e| e.to_string())?;
            if !seen.insert(key(&item.update(original))) {
                return Err(format!("「{}」の変更後の設定は登録済みです", original.name));
            }
        }
        for (index, row) in self.additions.iter().enumerate() {
            if empty(row) {
                continue;
            }
            let n = index + 1;
            if let Some(error) = problem(row) {
                return Err(format!("新規 {n}　{error}"));
            }
            if !seen.insert(key(&clean(row.clone()))) {
                return Err(format!("新規 {n}　同じ設定がすでにあります"));
            }
        }
        Ok(())
    }

    fn review_changes(&self, doc: &Document, force: bool) -> Vec<[String; 3]> {
        let mut needs_review = force || !self.query.is_empty() && self.edits() > 0;
        let mut lines = vec![];
        for row in self.saved.iter().filter(|r| r.changed()) {
            let Ok(original) = doc.preset(row.draft.id) else {
                continue;
            };
            let refs = &row.usage.sheets;
            needs_review |= row.remove
                || !refs.is_empty()
                || original
                    .attribute("standard")
                    .is_some_and(|v| !v.is_empty())
                    && original.attribute("standard") != row.draft.attribute("standard");
            let (before, after) = if row.remove {
                (describe(original), "削除".into())
            } else {
                describe_change(original, &row.update(original))
            };
            let scope = if refs.is_empty() {
                "登録済み".into()
            } else {
                format!("{}\n参照シート　{}", row.usage.caption(), refs.join("、"))
            };
            lines.push([scope, before, after]);
        }
        if !needs_review {
            return vec![];
        }
        for row in self.additions() {
            lines.push(["新規登録".into(), "—".into(), describe(&clean(row.clone()))]);
        }
        lines
    }
}

fn describe(p: &Preset) -> String {
    if p.category == Category::Network {
        format!(
            "{}  {}",
            p.network_preview(),
            p.attribute("subnet").unwrap_or("")
        )
        .trim()
        .to_owned()
    } else {
        let values = if p.name.is_empty()
            || ["speed", "standard", "medium"]
                .iter()
                .any(|k| p.attrs.contains_key(*k))
        {
            physical_name(p)
        } else {
            String::new()
        };
        if p.name.is_empty() || p.name == values || values.is_empty() {
            if p.name.is_empty() {
                values
            } else {
                p.name.clone()
            }
        } else {
            format!("{}（{values}）", p.name)
        }
    }
}

fn describe_change(before: &Preset, after: &Preset) -> (String, String) {
    let a = before.preview_style();
    let b = after.preview_style();
    let pattern = |style: &Style| {
        format!(
            "{} {} px",
            if style.dashed == Some(true) {
                "破線"
            } else {
                "実線"
            },
            style.width.unwrap_or(2)
        )
    };
    let caption = |p: &Preset, style: &Style| {
        let mut parts = vec![describe(p)];
        if before.style.stroke != after.style.stroke {
            let color = style.stroke.as_deref().unwrap_or_default();
            if p.category == Category::Physical {
                let mode = if p.style.stroke.is_some() {
                    "手動"
                } else {
                    "自動"
                };
                parts.push(format!("{mode} {color}"));
            } else {
                parts.push(color.to_owned());
            }
        }
        if pattern(&a) != pattern(&b) {
            parts.push(pattern(style));
        }
        parts.join("　")
    };
    (caption(before, &a), caption(after, &b))
}

// Both pages are drafts. A switch changes only the visible page, never the
// document, the ribbon tab, the current selection or the wire being drawn.
pub(in crate::ui) struct Wizard {
    pub current: Table,
    pub(in crate::ui) assign: Option<(Category, Vec<Id>)>,
    switch_tab: bool,
    other: Table,
    pub review: Vec<[String; 3]>,
    pub submit: String,
    pub(super) return_to: Option<Box<Dialog>>,
}

fn name(category: Category) -> &'static str {
    if category == Category::Physical {
        "物理配線"
    } else {
        "論理配線"
    }
}

impl Wizard {
    pub(in crate::ui) fn new(doc: &Document, row: Preset, pick: bool) -> Box<Self> {
        let other = if row.category == Category::Physical {
            Category::Network
        } else {
            Category::Physical
        };
        // Count once per dialog. The document cannot change while it is open.
        let mut usage = std::collections::HashMap::<Id, Usage>::new();
        for sheet in &doc.sheets {
            let mut seen = std::collections::HashSet::new();
            for id in sheet.definition_references() {
                let entry = usage.entry(id).or_default();
                entry.count += 1;
                if seen.insert(id) {
                    entry.sheets.push(sheet.name.clone());
                }
            }
        }
        Box::new(Self {
            assign: None,
            switch_tab: false,
            current: Table::new(doc, row, pick, &mut usage),
            other: Table::new(doc, blank(other), false, &mut usage),
            review: Vec::new(),
            submit: "登録".into(),
            return_to: None,
        })
    }

    pub(in crate::ui) fn edit(doc: &Document, category: Category, id: Id) -> Box<Self> {
        let mut wizard = Self::new(doc, blank(category), false);
        wizard.current.active = id;
        wizard
    }

    fn pages(&self) -> [&Table; 2] {
        if self.current.category == Category::Physical {
            [&self.current, &self.other]
        } else {
            [&self.other, &self.current]
        }
    }

    fn validate(&self, doc: &Document) -> std::result::Result<(), String> {
        if let Some((cat, _)) = &self.assign
            && !self
                .pages()
                .iter()
                .any(|p| p.category == *cat && p.additions().count() == 1)
        {
            return Err(format!(
                "選択に適用する{}の定義を1件入力してください",
                name(*cat)
            ));
        }
        let mut total = doc.presets.len();
        for page in [&self.current, &self.other] {
            if page.changes() == 0 {
                continue;
            }
            page.validate(doc).map_err(|err| {
                if page.category == self.current.category {
                    err
                } else {
                    format!("{}　{err}", name(page.category))
                }
            })?;
            total -= page
                .saved
                .iter()
                .filter(|s| s.remove && s.usage.count == 0)
                .count();
            total += page.additions().count();
        }
        if total > 4096 {
            return Err("文書に登録できる定義は合計4096件までです".into());
        }
        Ok(())
    }

    fn review_changes(&self, doc: &Document) -> Vec<[String; 3]> {
        let both = self.pages().iter().all(|p| p.changes() > 0);
        let mut lines = vec![];
        for page in self.pages() {
            let mut items = page.review_changes(doc, both || self.other.category == page.category);
            if both || self.other.category == page.category {
                for [scope, ..] in &mut items {
                    *scope = format!("{}\n{scope}", name(page.category));
                }
            }
            lines.extend(items);
        }
        lines
    }
}

impl App {
    pub(in crate::ui) fn save_table(&mut self, mut wizard: Box<Wizard>) {
        let doc = self.edit().snapshot();
        if let Err(message) = wizard.validate(&doc) {
            self.warn(message);
            self.modal(Dialog::Networks(wizard));
            return;
        }
        if wizard.review.is_empty() {
            wizard.review = wizard.review_changes(&doc);
            if !wizard.review.is_empty() {
                self.modal(Dialog::Networks(wizard));
                return;
            }
        }
        let pages = wizard.pages();
        let mut commands = Vec::new();
        for item in pages.iter().flat_map(|p| &p.saved).filter(|r| r.changed()) {
            if item.remove {
                commands.push(Command::DeletePreset { id: item.draft.id });
            } else if let Ok(p) = doc.preset(item.draft.id) {
                commands.push(Command::UpdatePreset {
                    preset: item.update(p),
                    confirm: !wizard.review.is_empty(),
                });
            }
        }
        let mut next = None;
        for page in pages {
            if page.pick && page.additions().count() == 1 {
                next = page.additions().next().map(|r| r.id);
            }
            commands.extend(
                page.additions()
                    .cloned()
                    .map(clean)
                    .map(|preset| Command::AddPreset { preset }),
            );
        }
        if let Some((category, ids)) = &wizard.assign {
            let preset = pages
                .iter()
                .find(|p| p.category == *category)
                .and_then(|p| p.additions().next())
                .expect("validated assignment");
            commands.push(Command::AssignDefinition {
                ids: ids.clone(),
                preset: Some(preset.id),
                confirm: false,
            });
        }
        let changes = pages.iter().map(|page| page.changes()).sum::<usize>();
        if !commands.is_empty() && !self.batch(commands) {
            if self.dialog.is_none() {
                wizard.review.clear();
                self.modal(Dialog::Networks(wizard));
            }
            return;
        }
        if let Some(p) = pages.iter().flat_map(|page| page.additions()).last() {
            self.lib.registered = Some(p.id);
        }
        if let Some(id) = next {
            self.lib.style = Some(id);
        }
        if let Some(parent) = wizard.return_to {
            self.modal(*parent);
        }
        if changes > 0 {
            self.notify(format!("配線の設定を{changes}件保存しました"));
        }
    }
}
