//! The catalog outlives workspaces. Only a validated, atomically persisted
//! replacement becomes visible to the palette and the inspector.
use super::*;
use netcad::parts::{Library as Collection, Part};
use std::collections::HashMap;
use std::sync::Arc;

// The first alias is the same key used by the bundled examples. Resolve it
// only for the shipped catalog. Product packs and saved drawings compare
// definitions by ID and content, including the original category.
fn equipment_order(standard: &[Part]) -> HashMap<Id, (&'static str, usize)> {
    let groups: &[(&str, &[&str])] = &[
        (
            "ネットワーク機器",
            &[
                "switch",
                "switch24",
                "switch48",
                "poe",
                "chassis",
                "router",
                "firewall",
                "lb",
                "logical_switch",
                "logical_l3",
                "logical_router",
                "logical_fw",
                "logical_lb",
            ],
        ),
        ("論理 IF・VRF", &["svi", "vrf", "logical_nic", "vnic"]),
        ("回線・無線", &["ap", "onu", "ssid", "wan"]),
        ("サーバー", &["server", "server_io", "physical_host"]),
        ("端末", &["pc", "phone"]),
        ("サーバー・端末", &["logical_server", "logical_pc"]),
        ("仮想化", &["hypervisor", "bridge", "guest", "vm_adapter"]),
        ("ストレージ機器", &["ip_storage", "array", "fc", "shelf"]),
        (
            "NIC・HBA・増設カード",
            &["nic", "nic4", "hba", "linecard", "uplink"],
        ),
        ("SAS 部品", &["controller", "iomA", "iomB"]),
        ("ラック・電源", &["rack", "patch", "psu", "pdu", "ups"]),
        ("ストレージ接続", &["storage", "logical_fc", "iscsi"]),
        (
            "ボリューム・共有",
            &["volume", "lun", "datastore", "nfs", "smb"],
        ),
        ("DB・バックアップ", &["db", "backuphost", "repository"]),
        (
            "クラウド",
            &["vpc", "subnet", "instance", "gateway", "endpoint"],
        ),
    ];
    let order: HashMap<_, _> = groups
        .iter()
        .flat_map(|&(title, keys)| keys.iter().map(move |&key| (key, title)))
        .enumerate()
        .map(|(index, (key, title))| (key, (title, index)))
        .collect();
    standard
        .iter()
        .filter_map(|p| Some((p.id(), *order.get(p.aliases.first()?.as_str())?)))
        .collect()
}

pub(super) struct Catalog {
    pub all: Arc<Collection>,
    pub generic_count: usize,
    pub products: Vec<parts::ProductLibrary>,
    icons: Vec<parts::ProductLibrary>,
    icon_index: Vec<(ProductFilter, usize)>,
    pub standard: usize,
    equipment: HashMap<Id, (&'static str, usize)>,
    revision: Option<String>,
}
impl Default for Catalog {
    fn default() -> Self {
        let parts::Bundled {
            all,
            generic_count,
            products,
            icons,
        } = parts::Bundled::load().expect("validated bundled libraries");
        // Built-in parts keep their indices across library imports. Both
        // selectors use this order and never include user drawings here.
        let icon_index = all
            .parts
            .iter()
            .enumerate()
            .filter_map(|(i, part)| {
                let shape = part.drawing.shapes.first()?;
                if shape.kind != Kind::Icon || shape.icon.is_empty() {
                    return None;
                }
                let source = if i < generic_count {
                    ProductFilter::Standard
                } else {
                    ProductFilter::Product(
                        icons
                            .iter()
                            .find(|pack| pack.members.contains(&part.id()))?
                            .name,
                    )
                };
                Some((source, i))
            })
            .collect();
        Self {
            icon_index,
            generic_count,
            products,
            icons,
            standard: all.parts.len(),
            equipment: equipment_order(&all.parts[..generic_count]),
            all: Arc::new(all),
            revision: None,
        }
    }
}
impl Catalog {
    pub fn terminal_component(&self, s: &Shape) -> bool {
        use ComponentKind::*;
        matches!(
            s.component,
            Some(Share | Lun | Mount | PortGroup | Interface | StorageInterface)
        )
    }
    pub fn offers_ports(&self, s: &Shape) -> bool {
        s.kind == Kind::Device
            && s.logical_role.is_none()
            && (!s.ports.is_empty() || !self.terminal_component(s))
    }

    pub fn icon_sources(&self) -> Vec<(ProductFilter, usize)> {
        let mut groups = vec![(
            ProductFilter::Standard,
            self.icon_index
                .iter()
                .take_while(|(source, _)| *source == ProductFilter::Standard)
                .count(),
        )];
        groups.extend(
            self.icons
                .iter()
                .map(|pack| (ProductFilter::Product(pack.name), pack.members.len())),
        );
        groups
    }

    pub fn icons(
        &self,
        filter: ProductFilter,
        query: &str,
    ) -> impl Iterator<Item = (ProductFilter, &str, &str)> {
        self.icon_index.iter().filter_map(move |&(source, i)| {
            if filter != ProductFilter::All && source != filter {
                return None;
            }
            let p = &self.all.parts[i];
            (query.is_empty() || p.matches(query)).then_some((
                source,
                p.drawing.shapes[0].icon.as_str(),
                p.name(),
            ))
        })
    }
    pub fn vendor_groups<'a>(
        &self,
        all: &'a Collection,
        pack: &'static str,
    ) -> Vec<(&'a str, Vec<&'a Part>)> {
        self.by_heading(
            self.icon_index
                .iter()
                .filter(|(source, _)| *source == ProductFilter::Product(pack))
                .map(|&(_, i)| &all.parts[i]),
        )
    }

    pub fn custom(&self, id: Id) -> bool {
        self.all.parts[self.standard..].iter().any(|p| p.id() == id)
    }
    pub fn generic(&self) -> &[Part] {
        &self.all.parts[..self.generic_count]
    }
    pub fn heading<'a>(&self, part: &'a Part) -> &'a str {
        self.equipment
            .get(&part.id())
            .map_or(&part.category, |&(name, _)| name)
    }

    pub fn equipment_groups<'a>(
        &self,
        all: &'a Collection,
        mode: Mode,
    ) -> Vec<(&'a str, Vec<&'a Part>)> {
        let mut items: Vec<_> = all.parts[..self.generic_count]
            .iter()
            .filter(|p| !p.is_template() && p.uses.iter().any(|&u| Mode::from(u) == mode))
            .collect();
        // New and uncategorized parts, including the rough icons, retain
        // their original category and source order.
        items.sort_by_key(|p| {
            self.equipment
                .get(&p.id())
                .map_or(usize::MAX, |&(_, rank)| rank)
        });
        self.by_heading(items)
    }

    fn by_heading<'a>(
        &self,
        items: impl IntoIterator<Item = &'a Part>,
    ) -> Vec<(&'a str, Vec<&'a Part>)> {
        let mut groups: Vec<(&str, Vec<&Part>)> = Vec::new();
        for part in items {
            let title = self.heading(part);
            if let Some(group) = groups.iter_mut().find(|(name, _)| *name == title) {
                group.1.push(part);
            } else {
                groups.push((title, vec![part]));
            }
        }
        groups
    }

    // A pack can reference a standard component or share one with another
    // pack. Use its member list for each filter and deduplicate only the union.
    pub fn home_groups<'a>(
        &self,
        all: &'a Collection,
        section: HomeSection,
        diagram: Option<parts::DiagramUse>,
    ) -> Vec<(ProductFilter, Vec<&'a Part>)> {
        use ProductFilter::*;
        let eligible = |p: &&Part| match section {
            HomeSection::Templates => {
                p.is_template() && diagram.is_none_or(|u| p.uses.contains(&u))
            }
            HomeSection::Components => !p.is_template(),
        };
        let mut groups = vec![(All, Vec::new())];
        if section == HomeSection::Templates {
            let items: Vec<_> = all.parts[..self.generic_count]
                .iter()
                .filter(eligible)
                .collect();
            if !items.is_empty() {
                groups.push((Standard, items));
            }
        }
        for pack in &self.products {
            let items: Vec<_> = pack
                .members
                .iter()
                .filter_map(|&id| all.get(id))
                .filter(eligible)
                .collect();
            if !items.is_empty() {
                groups.push((Product(pack.name), items));
            }
        }
        let mut seen = std::collections::HashSet::new();
        groups[0].1 = groups[1..]
            .iter()
            .flat_map(|(_, rows)| rows.iter().copied())
            .filter(|p| seen.insert(p.id()))
            .collect();
        groups
    }

    fn matches(&self, part: &Part, query: &str) -> bool {
        if part.matches(query) {
            return true;
        }
        // A full heading is also searchable. Keep short searches such as
        // "VRF" or "NIC" specific to the part rather than its whole group.
        let Some(&(heading, _)) = self.equipment.get(&part.id()) else {
            return false;
        };
        let query = query.to_lowercase();
        let heading = heading.to_lowercase();
        query.contains(&heading) && part.matches(&query.replace(&heading, " "))
    }
    pub fn product(&self, id: Id) -> Option<&'static str> {
        if self.generic().iter().any(|p| p.id() == id) {
            return None;
        }
        self.products
            .iter()
            .chain(&self.icons)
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
                    && self.matches(p, &filter)
                    && included.insert(*id)
                {
                    hits.push((p, Some(pack.name)));
                }
            }
        }
        hits.extend(
            all.parts
                .iter()
                .filter(|p| !included.contains(&p.id()) && self.matches(p, query))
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
            self.product(p.id()).unwrap_or("標準").into()
        }
    }
    // A saved assembly embeds its stock dependencies. Changing the search
    // terms of an otherwise identical icon must not re-key the assembly and
    // break its favorite. Leave actual edits to the usual conflict handling.
    fn merge_library(&self, lib: &Collection) -> Result<Collection> {
        // Only the original, complete lists from the first vendor packs qualify
        // when a term was retired. Never discard a user's own additional alias.
        const PREVIOUS: &str = include_str!("../../resources/previous-icon-aliases.tsv");
        let mut input = std::borrow::Cow::Borrowed(lib);
        for (i, saved) in lib.parts.iter().enumerate() {
            if saved.uses != [parts::DiagramUse::Rough] || saved.is_template() {
                continue;
            }
            let Some(stock) = self.all.parts[..self.standard]
                .iter()
                .find(|p| p.id() == saved.id())
            else {
                continue;
            };
            if stock == saved
                || (stock.category != saved.category && !stock.aliases.contains(&saved.category))
            {
                continue;
            }
            let expanded = saved.aliases.iter().all(|a| stock.aliases.contains(a));
            if !expanded
                && !(saved.aliases.first() == stock.aliases.first()
                    && PREVIOUS
                        .lines()
                        .any(|row| row.split('\t').eq(saved.aliases.iter().map(String::as_str))))
            {
                continue;
            }
            let mut previous = stock.clone();
            previous.category.clone_from(&saved.category);
            previous.aliases.clone_from(&saved.aliases);
            if previous == *saved {
                input.to_mut().parts[i].clone_from(stock);
            }
        }
        self.all.merged(&input)
    }
    pub fn load(&mut self, local: &Local) -> Result<()> {
        let Some(path) = local.parts_path() else {
            return Ok(());
        };
        if path.try_exists()? {
            let bytes = storage::bounded_read(&path, MAX_DOCUMENT)?;
            let lib = Collection::decode(&bytes)?;
            self.all = Arc::new(self.merge_library(&lib)?);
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
}
impl LibraryAction {
    pub fn title(&self) -> (&'static str, &'static str) {
        match self {
            Self::Register { update: true, .. } => ("マイ部品を編集", "更新"),
            Self::Register { .. } => ("マイ部品に保存", "保存"),
            Self::Import(_) => ("部品を取り込む", "取り込む"),
            Self::Export { .. } => ("マイ部品を管理", "選択した部品をファイルに保存…"),
            Self::Remove(_) => ("マイ部品から削除", "削除"),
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

fn choices(ui: &mut Ui, catalog: &Catalog, query: &str, selected: &mut Vec<Id>, custom_only: bool) {
    eg::ScrollArea::vertical()
        .id_salt(("parts-choices", query))
        .max_height(165.)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let mut visible: Vec<_> = catalog
                .search(&catalog.all, query)
                .into_iter()
                .map(|(p, _)| p)
                .filter(|p| {
                    if custom_only {
                        catalog.custom(p.id())
                    } else {
                        p.attachment_root().is_some()
                    }
                })
                .collect();
            if visible.is_empty() {
                ui.label(subtle("一致する部品がありません"));
            }
            visible.sort_by_key(|p| !selected.contains(&p.id()));
            for p in visible {
                let label = format!(
                    "{}    ·    {}    ·    {}",
                    p.name(),
                    p.category,
                    catalog.source(p)
                );
                let mut active = selected.contains(&p.id());
                if ui
                    .push_id(p.id(), |ui| ui.checkbox(&mut active, label))
                    .inner
                    .changed()
                {
                    if active {
                        selected.push(p.id());
                    } else {
                        selected.retain(|&id| id != p.id());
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
        if let Some(owner) = parent {
            if !self.commit_text() {
                return;
            }
            match self.addition_warning(owner, &command) {
                Ok(Some(message)) => {
                    self.modal(Dialog::Confirm {
                        message,
                        ops: vec![command],
                    });
                    return;
                }
                Ok(None) => {}
                Err(e) => return self.warn(e),
            }
        }
        if self.exec(command) {
            self.select_placed_part(first, parent);
            if fit {
                self.view.fit = true;
            } else if first_assembly || parent.is_some() {
                self.focus_selection();
            }
        }
    }
    pub(super) fn select_placed_part(&mut self, first: usize, parent: Option<Id>) {
        let ids = self.sheet().shapes[first..]
            .iter()
            .filter(|s| s.parent == parent)
            .map(|s| s.id)
            .collect();
        self.objects(ids, None);
        self.use_tool(Tool::Select);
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
                choices(ui, &self.catalog, query, &mut part.additions, false);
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
                choices(ui, &self.catalog, query, ids, true);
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
                next = self.catalog.merge_library(lib)?;
                let n = next.parts.len() - before;
                if n == 0 {
                    if let Some(pack) = self
                        .catalog
                        .products
                        .iter()
                        .chain(&self.catalog.icons)
                        .find(|pack| {
                            pack.members.len() == lib.parts.len()
                                && pack.members.iter().all(|&id| lib.get(id).is_some())
                        })
                    {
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
        };
        self.catalog.save(&self.local, next)?;
        self.view.preview = None;
        if let LibraryAction::Remove(id) = action {
            let key = format!("part/{id}");
            self.prefs.favorites.retain(|s| s != &key);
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
