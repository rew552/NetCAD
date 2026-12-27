//! One row per definition. Only the final batch may change the document.
mod grid;
use super::*;
pub(super) use grid::{editor, heading};
use library::{
    networks::{self, Mixed, Usage},
    physical_name,
};

pub(in crate::ui) fn blank(category: Category) -> Preset {
    Preset {
        id: Id::new_v4(),
        category,
        style: if category == Category::Physical {
            Style {
                dashed: Some(false),
                ..render::stroke("#1771AB", 2)
            }
        } else {
            Relation::Network.line_style(Style::default())
        },
        ..Default::default()
    }
}

fn vlan_id(value: &str) -> Option<u16> {
    let digits = value.trim();
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|n| (1..=4094).contains(n))
}

fn empty(p: &Preset) -> bool {
    p.name.trim().is_empty() && p.attrs.values().all(|v| v.trim().is_empty())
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

fn problem(row: &Preset, local: bool) -> Option<&'static str> {
    if row.category == Category::Physical {
        if empty(row) {
            return Some("速度・媒体・接続規格のいずれかを入力してください");
        }
        if clean(row.clone()).name.encode_utf16().count() > 256 {
            return Some("名前を256文字以内で入力してください");
        }
    } else {
        let vlan = row.attribute("vlan").unwrap_or("").trim();
        if vlan.is_empty()
            && row.name.trim().is_empty()
            && !(local
                && row
                    .attribute("subnet")
                    .is_some_and(|v| !v.trim().is_empty()))
        {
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
    let fields = if p.category == Category::Physical {
        ["speed", "medium", "standard"]
    } else {
        ["network", "vlan", "subnet"]
    };
    let name = if p.category == Category::Physical {
        p.name.trim()
    } else {
        ""
    };
    (
        name.into(),
        fields.map(|k| {
            let value = p.attribute(k).unwrap_or("").trim();
            if k == "vlan"
                && let Some(id) = vlan_id(value)
            {
                return id.to_string();
            }
            value.into()
        }),
        style,
    )
}

pub(in crate::ui) struct Saved {
    initial: Preset,
    remove: bool,
    pub draft: Preset,
}

impl Saved {
    fn new(p: &Preset) -> Self {
        let mut draft = p.clone();
        // A generated title is a hint, never a second editable value.
        if p.category == Category::Network {
            draft.name = p.network_name().unwrap_or_default().to_owned();
            draft.attrs.remove("network");
        } else if p.name == physical_name(p) {
            draft.name.clear();
        }
        Self {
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
        let mut retitle = self.draft.name != self.initial.name;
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
    // An unfinished wire is either the first new row or an existing row with
    // the same values. Remember which one across tab and row changes.
    drawing_seed: Option<Preset>,
    pub query: String,
    pub additions: Vec<Preset>,
    pub used: Vec<Usage>,
    pub saved: Vec<Saved>,
    skip_seed: bool,
}

impl Table {
    fn load(doc: &Document, sheet: &Sheet, category: Category) -> Self {
        let mut saved = doc
            .presets
            .iter()
            .filter(|p| !p.hidden && p.category == category)
            .collect::<Vec<_>>();
        if category == Category::Physical {
            saved.sort_by_key(|p| library::is_standard_name(&p.name));
        }
        Self {
            category,
            id: Id::new_v4(),
            active: Id::nil(),
            additions: Vec::new(),
            pick: false,
            focus: None,
            drawing_seed: None,
            query: String::new(),
            used: networks::sheet_uses(doc, sheet, category),
            saved: saved.into_iter().map(Saved::new).collect(),
            skip_seed: false,
        }
    }

    fn new(doc: &Document, sheet: &Sheet, mut row: Preset, pick: bool) -> Self {
        let mut table = Self::load(doc, sheet, row.category);
        if row.category == Category::Network {
            row.name = row.network_name().unwrap_or_default().into();
            row.attrs.remove("network");
        }
        table.active = row.id;
        table.pick = pick;
        if pick && table.saved.iter().any(|s| s.draft.id == row.id) {
            row = blank(table.category);
        } else if pick && !empty(&row) {
            let key = networks::drawing_key(&row);
            let existing = table
                .used
                .iter()
                .map(|u| &u.draft)
                .chain(table.saved.iter().map(|s| &s.draft))
                .find(|p| networks::drawing_key(p) == key);
            if let Some(p) = existing {
                table.active = p.id;
                table.drawing_seed = Some(p.clone());
                row = blank(table.category);
            } else {
                table.drawing_seed = Some(row.clone());
            }
        }
        table.additions.push(row);
        table
    }

    fn changes(&self) -> usize {
        self.edits() + self.additions().count()
    }
    fn edits(&self) -> usize {
        self.saved.iter().filter(|p| p.changed()).count()
            + self.used.iter().filter(|u| u.changed()).count()
    }

    // A wire in progress seeds the registration form. Editing an existing
    // row alone must not also create a definition for that unfinished wire.
    fn pending(&self) -> Option<&Preset> {
        self.drawing_seed.as_ref().filter(|p| {
            self.additions.first() == Some(p) && (self.skip_seed || self.edits() > 0 || !self.pick)
        })
    }
    fn additions(&self) -> impl Iterator<Item = &Preset> {
        let pending = self.pending();
        self.additions
            .iter()
            .filter(move |p| !empty(p) && pending != Some(*p))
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
            if let Some(error) = problem(&item.draft, false) {
                return Err(format!("登録済み「{}」　{error}", describe(&item.initial)));
            }
            let original = doc.preset(item.draft.id).map_err(|e| e.to_string())?;
            if !seen.insert(key(&item.update(original))) {
                return Err(format!("「{}」の変更後の設定は登録済みです", original.name));
            }
        }
        for item in self.used.iter().filter(|s| s.changed()) {
            if let Some(error) = problem(&item.draft, !item.register) {
                return Err(format!("使用中「{}」　{error}", describe(&item.original)));
            }
            if item.register && !seen.insert(key(&clean(item.draft.clone()))) {
                return Err("この設定は登録済みです".into());
            }
        }
        let pending = self.pending();
        for (index, row) in self.additions.iter().enumerate() {
            if empty(row) || pending == Some(row) {
                continue;
            }
            let n = index + 1;
            if let Some(error) = problem(row, false) {
                return Err(format!("新規 {n}　{error}"));
            }
            if !seen.insert(key(&clean(row.clone()))) {
                return Err(format!("新規 {n}　同じ設定がすでにあります"));
            }
        }
        Ok(())
    }

    fn review_changes(&self, doc: &Document, sheet: &Sheet, force: bool) -> Vec<[String; 3]> {
        let mut needs_review = force || !self.query.is_empty() && self.edits() > 0;
        let mut lines = vec![];
        for row in self.used.iter().filter(|r| r.changed()) {
            needs_review = true;
            let (before, after) = describe_change(
                &row.original,
                &clean(row.draft.clone()),
                row.pattern_chosen && row.mixed.any(),
            );
            let (before, after) = if row.register {
                (format!("使用中　{before}"), format!("登録済み　{after}"))
            } else {
                (before, after)
            };
            lines.push([
                format!("{}（{}件）", sheet.name, row.ids.len()),
                before,
                after,
            ]);
        }
        for row in self.saved.iter().filter(|r| r.changed()) {
            let Ok(original) = doc.preset(row.draft.id) else {
                continue;
            };
            let refs = doc.references(row.draft.id);
            needs_review |= row.remove || !refs.is_empty();
            let (before, after) = if row.remove {
                (describe(original), "削除".into())
            } else {
                describe_change(original, &row.update(original), false)
            };
            let scope = if refs.is_empty() {
                "登録済み".into()
            } else {
                format!("参照シート　{}", refs.join("、"))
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
        let values = physical_name(p);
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

fn describe_change(before: &Preset, after: &Preset, mixed: bool) -> (String, String) {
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
    let caption = |p: &Preset, style: &Style, old: bool| {
        let mut parts = vec![describe(p)];
        if a.stroke != b.stroke {
            parts.push(style.stroke.clone().unwrap_or_default());
        }
        if mixed && old {
            parts.push("線種・線幅が混在".into());
        } else if mixed || pattern(&a) != pattern(&b) {
            parts.push(pattern(style));
        }
        parts.join("　")
    };
    (caption(before, &a, true), caption(after, &b, false))
}

// Both pages are drafts. A switch changes only the visible page, never the
// document, the ribbon tab, the current selection or the wire being drawn.
pub(in crate::ui) struct Wizard {
    pub current: Table,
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
    pub(in crate::ui) fn new(doc: &Document, sheet: &Sheet, row: Preset, pick: bool) -> Box<Self> {
        let other = if row.category == Category::Physical {
            Category::Network
        } else {
            Category::Physical
        };
        Box::new(Self {
            switch_tab: false,
            current: Table::new(doc, sheet, row, pick),
            other: Table::new(doc, sheet, blank(other), pick),
            review: Vec::new(),
            submit: "登録".into(),
            return_to: None,
        })
    }

    pub(in crate::ui) fn edit(
        doc: &Document,
        sheet: &Sheet,
        category: Category,
        id: Id,
    ) -> Box<Self> {
        let mut wizard = Self::new(doc, sheet, blank(category), false);
        let table = &mut wizard.current;
        table.active = table
            .used
            .iter()
            .find(|r| r.ids.contains(&id))
            .map_or(id, |r| r.draft.id);
        wizard
    }

    fn pages(&self) -> [&Table; 2] {
        if self.current.category == Category::Physical {
            [&self.current, &self.other]
        } else {
            [&self.other, &self.current]
        }
    }

    fn sync_seed(&mut self) {
        // Never silently register the untouched wire on a different page.
        self.other.skip_seed = true;
        self.current.skip_seed = self.other.changes() > 0;
    }

    fn validate(&self, doc: &Document) -> std::result::Result<(), String> {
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
                .filter(|s| s.remove && doc.references(s.draft.id).is_empty())
                .count();
            total += page.additions().count() + page.used.iter().filter(|u| u.register).count();
        }
        if total > 4096 {
            return Err("文書に登録できる定義は合計4096件までです".into());
        }
        Ok(())
    }

    fn review_changes(&self, doc: &Document, sheet: &Sheet) -> Vec<[String; 3]> {
        let both = self.pages().iter().all(|p| p.changes() > 0);
        let mut lines = vec![];
        for page in self.pages() {
            let mut items =
                page.review_changes(doc, sheet, both || self.other.category == page.category);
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
        let sheet = self.sheet();
        wizard.sync_seed();
        if let Err(message) = wizard.validate(&doc) {
            self.warn(message);
            self.modal(Dialog::Networks(wizard));
            return;
        }
        if wizard.review.is_empty() {
            wizard.review = wizard.review_changes(&doc, sheet);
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
        let revised = commands
            .iter()
            .filter_map(|cmd| match cmd {
                Command::UpdatePreset { preset, .. } => Some((preset.id, preset)),
                _ => None,
            })
            .collect();
        let mut local = vec![];
        for item in pages.iter().flat_map(|p| &p.used).filter(|r| r.changed()) {
            let mut usage = item.clone();
            usage.draft = clean(usage.draft);
            local.extend(usage.commands(&doc, sheet, &revised));
        }
        commands.extend(local);
        let registered = pages
            .iter()
            .filter(|p| p.category == self.definition_category())
            .find_map(|p| {
                p.additions()
                    .next()
                    .map(|r| r.id)
                    .or_else(|| p.used.iter().find(|r| r.register).map(|r| r.draft.id))
            });
        let mut next = None;
        for page in pages {
            if page.pick
                && page.category == self.definition_category()
                && matches!(self.tool, Tool::Link(_) | Tool::Draw(Kind::Segment))
            {
                if let Some(seed) = &page.drawing_seed
                    && page
                        .used
                        .iter()
                        .any(|r| r.register && r.draft.id == seed.id)
                {
                    next = Some(seed.id);
                } else if page.additions().count() == 1 {
                    next = page.additions().next().map(|r| r.id);
                }
            }
            commands.extend(
                page.additions()
                    .cloned()
                    .map(clean)
                    .map(|preset| Command::AddPreset { preset }),
            );
        }
        let changes = pages.iter().map(|page| page.changes()).sum::<usize>();
        if !commands.is_empty() && !self.batch(commands) {
            if self.dialog.is_none() {
                wizard.review.clear();
                self.modal(Dialog::Networks(wizard));
            }
            return;
        }
        if registered.is_some() {
            self.lib.registered = registered;
        }
        if let Some(id) = next
            && matches!(self.tool, Tool::Link(_) | Tool::Draw(Kind::Segment))
        {
            self.lib.style = Some(id);
            self.lib.wire = WireSettings::default();
        }
        if let Some(parent) = wizard.return_to {
            self.modal(*parent);
        }
        if changes > 0 {
            self.notify(format!("配線の設定を{changes}件保存しました"));
        }
    }
}
