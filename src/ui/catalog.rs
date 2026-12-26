//! The catalog outlives workspaces. Only a validated, atomically persisted
//! replacement becomes visible to the palette and the inspector.
use super::*;
use netcad::parts::{Library as Collection, Part};
use std::sync::Arc;

pub(super) struct Catalog {
    pub all: Arc<Collection>,
    pub generic_count: usize,
    pub products: Vec<parts::ProductLibrary>,
    pub standard: usize,
    revision: Option<String>,
}
impl Default for Catalog {
    fn default() -> Self {
        let parts::Bundled {
            all,
            generic_count,
            products,
        } = parts::Bundled::load().expect("validated bundled libraries");
        Self {
            generic_count,
            products,
            standard: all.parts.len(),
            all: Arc::new(all),
            revision: None,
        }
    }
}
impl Catalog {
    pub fn icons(&self) -> impl Iterator<Item = (&str, &str)> {
        self.all.parts[..self.standard].iter().filter_map(|part| {
            let s = part.drawing.shapes.first()?;
            (s.kind == Kind::Icon && !s.icon.is_empty()).then_some((s.icon.as_str(), part.name()))
        })
    }
    pub fn custom(&self, id: Id) -> bool {
        self.all.parts[self.standard..].iter().any(|p| p.id() == id)
    }
    pub fn generic(&self) -> &[Part] {
        &self.all.parts[..self.generic_count]
    }
    pub fn product(&self, id: Id) -> Option<&'static str> {
        if self.generic().iter().any(|p| p.id() == id) {
            return None;
        }
        self.products
            .iter()
            .find(|pack| pack.members.contains(&id))
            .map(|pack| pack.name)
    }
    // Searching by product name includes its shared parts, such as a VM.
    // Show the product's own order first, then other matches (including custom
    // definitions). A part shared by several libraries only appears once.
    pub fn search<'a>(
        &self,
        all: &'a Collection,
        query: &str,
    ) -> Vec<(&'a Part, Option<&'static str>)> {
        let mut hits = Vec::new();
        let mut included = std::collections::HashSet::new();
        for pack in &self.products {
            let mut named = false;
            let rest: Vec<_> = query
                .split_whitespace()
                .filter(|word| {
                    let found = pack
                        .name
                        .split_whitespace()
                        .any(|n| n.eq_ignore_ascii_case(word));
                    named |= found;
                    !found
                })
                .collect();
            if !named {
                continue;
            }
            let filter = rest.join(" ");
            for id in &pack.members {
                if let Some(p) = all.get(*id)
                    && p.matches(&filter)
                    && included.insert(*id)
                {
                    hits.push((p, Some(pack.name)));
                }
            }
        }
        hits.extend(
            all.parts
                .iter()
                .filter(|p| !included.contains(&p.id()) && p.matches(query))
                .map(|p| (p, self.product(p.id()))),
        );
        hits
    }
    pub fn source(&self, p: &Part) -> String {
        if self.custom(p.id()) {
            format!(
                "マイ部品 · {}",
                p.id().simple().to_string().get(..6).unwrap()
            )
        } else {
            self.product(p.id()).unwrap_or("汎用").into()
        }
    }
    pub fn load(&mut self, local: &Local) -> Result<()> {
        let Some(path) = local.parts_path() else {
            return Ok(());
        };
        if path.try_exists()? {
            let bytes = storage::bounded_read(&path, MAX_DOCUMENT)?;
            let lib = Collection::decode(&bytes)?;
            self.all = Arc::new(self.all.merged(&lib)?);
            self.revision = Some(storage::hash(&bytes));
        }
        Ok(())
    }
    pub fn save(&mut self, local: &Local, next: Collection) -> Result<()> {
        next.validate()?;
        ensure!(
            next.parts.get(..self.standard) == Some(&self.all.parts[..self.standard]),
            "標準部品は変更できません"
        );
        let custom: Vec<_> = next.parts[self.standard..].iter().map(Part::id).collect();
        let lib = next.subset(&custom)?;
        let path = local.parts_path().ok_or_else(|| {
            Error::invalid("部品の保存先がありません。設定フォルダーを確認してください")
        })?;
        let lease = storage::Lease::acquire(&path)?;
        self.revision = Some(lease.save_library(&lib, self.revision.as_deref())?);
        self.all = Arc::new(next);
        Ok(())
    }
}

pub(super) enum LibraryAction {
    Register {
        part: Box<Part>,
        aliases: String,
        query: String,
        update: bool,
    },
    Import(Collection),
    Export {
        ids: Vec<Id>,
        query: String,
    },
    Remove(Id),
    Insert {
        parent: Id,
        chosen: Option<Id>,
        query: String,
        show_all: bool,
    },
}
impl LibraryAction {
    pub fn title(&self) -> (&'static str, &'static str) {
        match self {
            Self::Register { update: true, .. } => ("マイ部品を編集", "更新"),
            Self::Register { .. } => ("マイ部品に保存", "保存"),
            Self::Import(_) => ("部品を取り込む", "取り込む"),
            Self::Export { .. } => ("マイ部品を管理", "選択した部品をファイルに保存…"),
            Self::Remove(_) => ("マイ部品から削除", "削除"),
            Self::Insert { .. } => ("部品を探す", "追加"),
        }
    }
}

pub(super) fn preview(ui: &mut Ui, part: &Part, max_height: f32) {
    let doc = part.document();
    let scene = render::render(&part.drawing, &doc);
    let b = scene.bounds;
    let width = ui.available_width().min(570.);
    let zoom = ((width - 20.) / b.w.max(1.))
        .min((max_height - 18.) / b.h.max(1.))
        .clamp(0.001, 1.);
    let (area, _) = ui.allocate_exact_size(
        vec2(width, (b.h * zoom + 18.).clamp(62., max_height)),
        eg::Sense::hover(),
    );
    let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
    painter.rect(area, 5., PAPER, (1., LINE), eg::StrokeKind::Inside);
    let zone = eg::Rect::from_center_size(area.center(), vec2(b.w, b.h) * zoom);
    let map = canvas::Map::new(zone, vec2(b.x, b.y), zoom);
    let mut images = canvas::paint::Images::default();
    for primitive in scene.items.iter().flat_map(|item| &item.parts) {
        canvas::paint::primitive(&painter, map, primitive, Some((&mut images, &doc)));
    }
}

fn part_search(ui: &mut Ui, query: &mut String) -> eg::Response {
    ui.add(
        eg::TextEdit::singleline(query)
            .hint_text("名前・分類・略称で検索")
            .desired_width(f32::INFINITY),
    )
}

fn choices(
    ui: &mut Ui,
    catalog: &Catalog,
    query: &str,
    selected: &mut Vec<Id>,
    one: bool,
    custom_only: bool,
) {
    eg::ScrollArea::vertical()
        .id_salt(("parts-choices", query))
        .max_height(165.)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let mut visible: Vec<_> = catalog
                .search(&catalog.all, query)
                .into_iter()
                .map(|(p, _)| p)
                .filter(|p| !custom_only || catalog.custom(p.id()))
                .collect();
            if visible.is_empty() {
                ui.label(subtle("一致する部品がありません"));
            }
            if one && !query.trim().is_empty() {
                // A NIC is a better result for "NIC" than a whole server
                // whose aliases mention its NICs. Keep catalog order on ties.
                let term = query.trim().to_lowercase();
                visible.sort_by_cached_key(|part| {
                    let name = part.name().to_lowercase();
                    (
                        name != term,
                        !name.contains(&term),
                        part.drawing.shapes.len() > 1,
                    )
                });
            } else if !one && !selected.is_empty() {
                visible.sort_by_key(|p| !selected.contains(&p.id()));
            }
            for p in visible {
                let source = catalog.source(p);
                let label = format!("{}    ·    {}    ·    {}", p.name(), p.category, source);
                let active = selected.contains(&p.id());
                let response = ui
                    .push_id(p.id(), |ui| {
                        if one {
                            let detail = if source.contains(&p.category) {
                                source
                            } else {
                                format!("{}  ·  {source}", p.category)
                            };
                            ui.add_sized(
                                [ui.available_width() - 6., 28.],
                                eg::Button::selectable(active, p.name())
                                    .truncate()
                                    .right_text(subtle(&detail)),
                            )
                            .on_hover_text(&label)
                        } else {
                            ui.checkbox(&mut active.clone(), label)
                        }
                    })
                    .inner;
                if response.clicked() {
                    if one {
                        selected.clear();
                    }
                    if active && !one {
                        selected.retain(|&id| id != p.id());
                    } else {
                        selected.push(p.id());
                    }
                }
            }
        });
}

fn review(ui: &mut Ui, lib: &Collection) {
    let assets: usize = lib.parts.iter().map(|p| p.assets.len()).sum();
    let presets: usize = lib.parts.iter().map(|p| p.presets.len()).sum();
    ui.label(emphasis(&format!(
        "{} 部品  ·  {} 素材  ·  {} 定義",
        lib.parts.len(),
        assets,
        presets
    )));
    ui.label(subtle(
        "追加候補も含まれます。IP アドレス、パス、備考、SVG は下の部品名を開いて確認できます。",
    ));
    for p in &lib.parts {
        eg::CollapsingHeader::new(format!("{}    ·    {}", p.name(), p.category))
            .id_salt(p.id())
            .show(ui, |ui| {
                preview(ui, p, 140.);
                let names: Vec<_> = p
                    .additions
                    .iter()
                    .filter_map(|id| lib.get(*id))
                    .map(Part::name)
                    .collect();
                if !names.is_empty() {
                    ui.label(format!("追加候補　{}", names.join("、")));
                }
                for a in &p.assets {
                    ui.label(format!("SVG　{}", a.name));
                }
                let d = &p.drawing;
                let attrs = d
                    .shapes
                    .iter()
                    .map(|x| (&x.name, &x.attrs))
                    .chain(d.links.iter().map(|x| (&x.name, &x.attrs)))
                    .chain(d.breakouts.iter().map(|x| (&x.name, &x.attrs)))
                    .chain(p.presets.iter().map(|x| (&x.name, &x.attrs)));
                for (name, values) in attrs {
                    ui.label(name);
                    for (k, v) in values {
                        ui.label(subtle(&format!("{k}　{v}")));
                    }
                }
                ui.collapsing("すべての値を確認", |ui| {
                    if let Ok(text) = serde_json::to_string_pretty(p) {
                        eg::ScrollArea::vertical().max_height(200.).show(ui, |ui| {
                            ui.monospace(text);
                        });
                    }
                });
            });
    }
}

impl App {
    pub fn place_part(&mut self, id: Id, at: Point, parent: Option<Id>) {
        self.place_with_target(id, at, parent, None);
    }
    pub fn place_with_target(&mut self, id: Id, at: Point, parent: Option<Id>, target: Option<Id>) {
        let Some(p) = self.catalog.all.get(id).cloned() else {
            self.warn("部品が見つかりません");
            return;
        };
        // A first, oversized assembly can extend far beyond a blank canvas.
        // Once work has started, never reset the user's zoom on insertion.
        let from_templates = parent.is_none()
            && p.is_template()
            && matches!(self.lib.parts, Parts::Templates | Parts::Product(_));
        let first_assembly = self.sheet().empty() && p.drawing.shapes.len() > 1;
        let fit = self.sheet().empty()
            && self.view.map.is_some_and(|map| {
                let size = map.rect(p.bounds().into()).size();
                size.x > map.zone.width() || size.y > map.zone.height()
            });
        let first = self.sheet().shapes.len();
        let command = if let Some(target) = target {
            let (Some(parent), Some(hint)) = (parent, p.connection.as_ref()) else {
                self.warn("接続元または追加先の部品が見つかりません");
                return;
            };
            Command::PlacePartConnected {
                source: hint.source,
                part: Box::new(p),
                parent,
                target,
            }
        } else {
            Command::PlacePart {
                part: Box::new(p),
                at: parent.is_none().then_some(at),
                parent,
            }
        };
        if self.exec(command) {
            let ids = self.sheet().shapes[first..]
                .iter()
                .filter(|s| s.parent == parent)
                .map(|s| s.id)
                .collect();
            self.objects(ids, None);
            if from_templates {
                self.change_parts(Parts::All);
            }
            self.prefs.used(Tool::Part(id));
            self.use_tool(Tool::Select);
            if fit {
                self.view.fit = true;
            } else if first_assembly || parent.is_some() {
                self.focus_selection();
            }
        }
    }
    pub fn register_selection(&mut self) {
        if !self.commit_text() {
            return;
        }
        let ids = self.selection.ids();
        // Selecting a guest (or one of its NICs) before its host does not
        // change which assembly is being captured.
        let selected = self.sheet().with_contents(ids);
        let source = ids
            .iter()
            .filter_map(|id| self.sheet().shape(*id).ok())
            .find(|s| !s.kind.is_bundle() && s.parent.is_none_or(|id| !selected.contains(&id)));
        let name = source
            .map(|s| s.name.as_str())
            .filter(|name| !name.trim().is_empty() && !name.contains(['\r', '\n']))
            .unwrap_or("新しい部品");
        match Part::capture(
            self.edit().doc(),
            self.sheet().id,
            ids,
            name,
            "ユーザー定義",
        ) {
            Ok(mut part) => {
                if part
                    .drawing
                    .shapes
                    .iter()
                    .filter(|s| s.parent.is_none())
                    .count()
                    == 1
                    && let Some(p) = source
                        .and_then(|s| s.part)
                        .and_then(|id| self.catalog.all.get(id))
                {
                    part.additions = p.additions.clone();
                    part.category = p.category.clone();
                    part.uses = p.uses.clone();
                    part.template = p.template;
                    // Captured shapes have document IDs. Carry over an action
                    // only when its source still has a unique counterpart.
                    part.connection = p.connection.as_ref().and_then(|hint| {
                        let original = p.drawing.shape(hint.source).ok()?;
                        let mut matches = part.drawing.shapes.iter().filter(|s| {
                            if original.parent.is_none() {
                                s.parent.is_none()
                            } else {
                                original.part.is_some() && s.part == original.part
                            }
                        });
                        let source = matches.next()?.id;
                        matches.next().is_none().then(|| parts::Connection {
                            source,
                            ..hint.clone()
                        })
                    });
                }
                for child in &mut part.drawing.shapes {
                    child.part = child.part.filter(|id| self.catalog.all.get(*id).is_some());
                }
                self.edit_part(part, false);
            }
            Err(e) => self.warn(e),
        }
    }
    pub fn edit_part(&mut self, mut part: Part, update: bool) {
        if !update && self.catalog.all.get(part.id()).is_some() {
            part.drawing.id = Id::new_v4();
            part.drawing.name.push_str(" のコピー");
        }
        let aliases = part.aliases.join(" ");
        self.modal(Dialog::Library(LibraryAction::Register {
            part: Box::new(part),
            aliases,
            query: String::new(),
            update,
        }));
    }
    pub fn import_parts(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("NetCAD 部品集", &["ncadlib"])
            .pick_file()
        {
            match Collection::read(&path) {
                Ok(lib) => self.modal(Dialog::Library(LibraryAction::Import(lib))),
                Err(e) => self.warn(e),
            }
        }
    }
    pub fn manage_parts(&mut self) {
        self.modal(Dialog::Library(LibraryAction::Export {
            ids: vec![],
            query: String::new(),
        }));
    }
    pub fn library_dialog(&self, ui: &mut Ui, action: &mut LibraryAction, first: bool) -> bool {
        match action {
            LibraryAction::Register {
                part,
                aliases,
                query,
                ..
            } => {
                preview(ui, part, 115.);
                super::dialogs::field(ui, "部品名", &mut part.drawing.name, first);
                super::dialogs::field(ui, "分類", &mut part.category, false);
                ui.horizontal_wrapped(|ui| {
                    use parts::DiagramUse::*;
                    ui.label(subtle("用途（任意）"));
                    for (usage, label) in [(Rough, "汎用"), (Physical, "物理"), (Logical, "論理")]
                    {
                        let mut enabled = part.uses.contains(&usage);
                        if ui.checkbox(&mut enabled, label).changed() {
                            if enabled {
                                part.uses.push(usage);
                            } else {
                                part.uses.retain(|u| *u != usage);
                            }
                        }
                    }
                    ui.checkbox(&mut part.template, "構成テンプレート");
                });
                super::dialogs::field(ui, "検索用の別名", aliases, false)
                    .on_hover_text("空白で区切って入力");
                ui.add_space(5.);
                ui.label(emphasis(&format!(
                    "「部品を追加」の候補（任意）  {}",
                    part.additions.len()
                )));
                part_search(ui, query);
                choices(ui, &self.catalog, query, &mut part.additions, false, false);
                ui.add_space(7.);
                ui.label(subtle(
                    "選択した構成を保存します。元の図面と配置済みの部品は変わりません。",
                ));
                !part.name().trim().is_empty() && !part.category.trim().is_empty()
            }
            LibraryAction::Import(lib) => {
                review(ui, lib);
                !lib.parts.is_empty()
            }
            LibraryAction::Export { ids, query } => {
                ui.label(emphasis(
                    "渡したい部品を選択してください。追加候補も一緒に保存します。",
                ));
                part_search(ui, query);
                choices(ui, &self.catalog, query, ids, false, true);
                ui.separator();
                match self.catalog.all.subset(ids) {
                    Ok(lib) => {
                        review(ui, &lib);
                        !ids.is_empty()
                    }
                    Err(e) => {
                        ui.colored_label(DANGER, e.to_string());
                        false
                    }
                }
            }
            LibraryAction::Remove(id) => {
                if let Some(p) = self.catalog.all.get(*id) {
                    ui.label(format!("「{}」を削除します。追加候補からも外れます。配置済みの図面は変わりません。",p.name()));
                }
                self.catalog.custom(*id)
            }
            LibraryAction::Insert {
                parent,
                chosen,
                query,
                show_all,
            } => {
                if let Ok(owner) = self.sheet().shape(*parent) {
                    ui.label(emphasis(&format!("追加先　{}", owner.name)));
                }
                let search = part_search(ui, query);
                if first {
                    search.request_focus();
                }
                if search.changed() {
                    *chosen = None;
                    *show_all = false;
                }
                if query.trim().is_empty() && !*show_all {
                    if ui.link("すべての部品を表示").clicked() {
                        *show_all = true;
                    }
                    return false;
                }
                let mut selected: Vec<_> = chosen.iter().copied().collect();
                choices(ui, &self.catalog, query, &mut selected, true, false);
                *chosen = selected.first().copied();
                if let Some(p) = chosen.and_then(|id| self.catalog.all.get(id)) {
                    preview(ui, p, 170.);
                }
                chosen.is_some()
            }
        }
    }
    pub fn apply_library(&mut self, action: &LibraryAction) -> Result<()> {
        let mut next = (*self.catalog.all).clone();
        let message = match action {
            LibraryAction::Register {
                part,
                aliases,
                update,
                ..
            } => {
                let mut p = (**part).clone();
                p.aliases = aliases.split_whitespace().map(str::to_owned).collect();
                p.category = p.category.trim().to_owned();
                p.drawing.name = p.drawing.name.trim().to_owned();
                if *update {
                    ensure!(self.catalog.custom(p.id()), "マイ部品を選択してください");
                    *next.parts.iter_mut().find(|q| q.id() == part.id()).unwrap() = p;
                    "マイ部品を更新しました".to_owned()
                } else {
                    next.parts.push(p);
                    "マイ部品に登録しました".to_owned()
                }
            }
            LibraryAction::Import(lib) => {
                let before = next.parts.len();
                next = next.merged(lib)?;
                let n = next.parts.len() - before;
                if n == 0 {
                    if let Some(pack) = self.catalog.products.iter().find(|pack| {
                        pack.members.len() == lib.parts.len()
                            && pack.members.iter().all(|&id| lib.get(id).is_some())
                    }) {
                        self.prefs.left = true;
                        self.lib.panel = Panel::Parts;
                        self.lib.parts = Parts::All;
                        self.lib.query = pack.name.into();
                    }
                    self.notify("すべて登録済みです");
                    return Ok(());
                }
                format!("{n} 件の部品を取り込みました")
            }
            LibraryAction::Remove(id) => {
                ensure!(self.catalog.custom(*id), "標準部品は削除できません");
                next.parts.retain(|p| p.id() != *id);
                for p in &mut next.parts[self.catalog.standard..] {
                    p.additions.retain(|k| k != id);
                    if let Some(hint) = &mut p.connection {
                        hint.targets.retain(|k| k != id);
                        hint.shared_via.retain(|k| k != id);
                        if hint.targets.is_empty() {
                            p.connection = None;
                        }
                    }
                    for s in &mut p.drawing.shapes {
                        if s.part == Some(*id) {
                            s.part = None;
                        }
                    }
                }
                "マイ部品から削除しました".to_owned()
            }
            LibraryAction::Export { ids, .. } => {
                let lib = next.subset(ids)?;
                if let Some(mut path) = rfd::FileDialog::new()
                    .add_filter("NetCAD 部品集", &["ncadlib"])
                    .set_file_name("部品集.ncadlib")
                    .save_file()
                {
                    if path.extension().is_none() {
                        path.set_extension("ncadlib");
                    }
                    let lease = storage::Lease::acquire(&path)?;
                    ensure!(
                        self.local.parts_path().as_deref() != Some(lease.path()),
                        "マイ部品の保存先とは別の場所を選択してください"
                    );
                    lease.save_library(&lib, storage::revision(lease.path())?.as_deref())?;
                    self.notify(format!("{} 件の部品を書き出しました", lib.parts.len()));
                }
                return Ok(());
            }
            LibraryAction::Insert { parent, chosen, .. } => {
                if let Some(id) = chosen {
                    self.place_part(*id, Point::default(), Some(*parent));
                }
                return Ok(());
            }
        };
        self.catalog.save(&self.local, next)?;
        self.view.preview = None;
        if let LibraryAction::Remove(id) = action {
            let key = format!("part/{id}");
            self.prefs.favorites.retain(|s| s != &key);
            self.prefs.recent.retain(|s| s != &key);
            if self.tool == Tool::Part(*id) {
                self.cancel();
            }
        }
        self.prefs.left = true;
        self.lib.panel = Panel::Parts;
        self.lib.parts = Parts::Mine;
        self.lib.query.clear();
        self.notify(message);
        Ok(())
    }
}
