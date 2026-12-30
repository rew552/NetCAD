//! Portable, declarative component libraries. A definition owns every resource
//! needed to draw it. References to other parts only drive the suggestions UI.
use crate::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

pub const VERSION: u32 = 2;

/// A Japanese IME can commit a Latin abbreviation in full-width characters.
/// Fold only for lookup, keeping display names and saved definitions intact.
pub fn search_key(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '！'..='～' => char::from(b'!' + (c as u32 - '！' as u32) as u8),
            _ => c,
        })
        .flat_map(char::to_lowercase)
        .collect()
}

/// Hints for finding a part or example. They never constrain an existing drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DiagramUse {
    Rough,
    Physical,
    Logical,
}

/// These are ordinary, self-contained .ncadlib files. Only the palette uses
/// the display name and member list. Drawing commands never check the vendor.
pub const PRODUCT_LIBRARIES: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/libraries.rs"));
pub const ICON_LIBRARIES: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/icons.rs"));

pub struct ProductLibrary {
    pub name: &'static str,
    pub members: Vec<Id>,
}

pub struct Bundled {
    pub all: Library,
    pub generic_count: usize,
    pub products: Vec<ProductLibrary>,
    pub icons: Vec<ProductLibrary>,
}

impl Bundled {
    pub fn load() -> Result<Self> {
        let mut all = Library::standard()?;
        let generic_count = all.parts.len();
        let mut products = Vec::new();
        for &(name, bytes) in PRODUCT_LIBRARIES {
            let lib = Library::decode(bytes)?;
            // A dependency (e.g. a VM) can also be in the generic palette.
            // For shipped files we require exactly one definition per ID.
            ensure!(
                lib.parts
                    .iter()
                    .all(|p| all.get(p.id()).is_none_or(|q| p == q)),
                "同梱部品集「{name}」の共通部品が一致しません"
            );
            products.push(ProductLibrary {
                name,
                members: lib.parts.iter().map(Part::id).collect(),
            });
            all = all.merged(&lib)?;
        }
        // Icon packs contain only standalone drawings. Keep them out of
        // equipment and template filters, and never shadow a stock part.
        let mut ids: HashSet<_> = all.parts.iter().map(Part::id).collect();
        let mut icons = Vec::new();
        for &(name, bytes) in ICON_LIBRARIES {
            let lib = Library::decode(bytes)?;
            ensure!(
                !lib.parts.is_empty()
                    && lib.parts.iter().all(|p| {
                        p.uses == [DiagramUse::Rough]
                            && !p.is_template()
                            && p.drawing.shapes.len() == 1
                            && p.drawing.shapes[0].kind == Kind::Icon
                            && p.drawing.links.is_empty()
                            && p.dependencies().next().is_none()
                            && ids.insert(p.id())
                    }),
                "アイコン集「{name}」の定義または識別子を確認してください"
            );
            icons.push(ProductLibrary {
                name,
                members: lib.parts.iter().map(Part::id).collect(),
            });
            all.parts.extend(lib.parts);
        }
        Ok(Self {
            all,
            generic_count,
            products,
            icons,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Connection {
    /// The action belongs to a part that can be added inside an assembly.
    pub action: String,
    /// Shape in the definition, before the insertion re-keys all objects.
    pub source: Id,
    pub targets: Vec<Id>,
    /// Local component types whose direct connections grant access to the
    /// children of a shared assembly. Never infer participation from a name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shared_via: Vec<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<Style>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub role: String,
    pub relation: Relation,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub category: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection: Option<Connection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uses: Vec<DiagramUse>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub template: bool,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub additions: Vec<Id>,
    pub drawing: Sheet,
    #[serde(default)]
    pub presets: Vec<Preset>,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    pub version: u32,
    pub parts: Vec<Part>,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            version: VERSION,
            parts: vec![],
        }
    }
}

fn resources(s: &Sheet) -> (HashSet<Id>, HashSet<Id>) {
    let mut presets = HashSet::new();
    let mut assets = HashSet::new();
    for shape in &s.shapes {
        presets.extend(shape.preset);
        presets.extend(shape.entries.iter().filter_map(|e| e.preset));
        assets.extend(shape.asset);
    }
    for link in &s.links {
        presets.extend(link.preset);
        presets.extend(link.trunk.iter().copied());
    }
    presets.extend(s.breakouts.iter().filter_map(|b| b.preset));
    (presets, assets)
}

impl Connection {
    /// Only new links inherit the indicated style. Retargeting preserves edits.
    pub fn link(&self, start: Endpoint, end: Endpoint) -> Link {
        let mut l = Link::new(start, end);
        l.relation = self.relation;
        l.style = self.style.clone().unwrap_or_default();
        if !self.role.is_empty() {
            l.attrs.insert("role".into(), self.role.clone());
        }
        l
    }

    /// Search this assembly and explicitly connected shared containers only.
    /// A guest connection alone cannot make the remote switch a member.
    pub fn candidates<'a>(&self, sheet: &'a Sheet, parent: Id) -> Vec<&'a Shape> {
        let local = sheet.with_contents(&[parent]);
        let targets: HashSet<_> = self.targets.iter().copied().collect();
        let mut shared = HashSet::new();
        if !self.shared_via.is_empty() {
            let via: HashSet<_> = sheet
                .shapes
                .iter()
                .filter(|s| {
                    local.contains(&s.id) && s.part.is_some_and(|k| self.shared_via.contains(&k))
                })
                .map(|s| s.id)
                .collect();
            for l in sheet.links.iter().filter(|l| l.relation == self.relation) {
                if let (Some(a), Some(b)) = (l.start.owner(), l.end.owner()) {
                    for (member, owner) in [(a, b), (b, a)] {
                        if via.contains(&member) && !local.contains(&owner) {
                            shared.insert(owner);
                        }
                    }
                }
            }
        }
        sheet
            .shapes
            .iter()
            .filter(|s| {
                s.id != parent
                    && s.kind == Kind::Device
                    && s.part.is_some_and(|k| targets.contains(&k))
                    && (local.contains(&s.id) || s.parent.is_some_and(|p| shared.contains(&p)))
            })
            .collect()
    }
}

impl Part {
    pub fn id(&self) -> Id {
        self.drawing.id
    }
    pub fn name(&self) -> &str {
        &self.drawing.name
    }

    /// An addition must have one owner. A whole template, a loose symbol
    /// or a top-level set of objects is placed from the palette instead.
    pub fn attachment_root(&self) -> Option<&Shape> {
        if self.is_template()
            || !self.drawing.cells.is_empty()
            || !self.drawing.merges.is_empty()
            || !self.drawing.breakouts.is_empty()
        {
            return None;
        }
        let mut roots = self.drawing.shapes.iter().filter(|s| s.parent.is_none());
        let root = roots.next()?;
        (root.kind == Kind::Device && roots.next().is_none()).then_some(root)
    }

    pub fn is_template(&self) -> bool {
        self.template
    }

    pub fn capture(
        doc: &Document,
        sheet: Id,
        ids: &[Id],
        name: &str,
        category: &str,
    ) -> Result<Self> {
        let source = &doc.sheets[doc.sheet_index(sheet)?];
        source.require_ids(ids)?;
        // A library entry only owns connections between captured shapes.
        // LAG and team marks require complete internal connections.
        // A trunk frame, like a text annotation, is explicitly selected.
        let selected: HashSet<_> = ids.iter().copied().collect();
        let shapes = source
            .shapes
            .iter()
            .filter(|s| !s.kind.is_bundle() && selected.contains(&s.id))
            .map(|s| s.id)
            .collect::<Vec<_>>();
        ensure!(!shapes.is_empty(), "部品にする機器や図形を選択してください");
        let mut drawing = source.copy(&Selection::objects(shapes))?.content;
        drawing.name = name.trim().to_owned();
        // A single assembly owns its suggestions. When a topology contains
        // several machines, preserve the candidate list for each of them.
        let mut roots = drawing.shapes.iter_mut().filter(|s| s.parent.is_none());
        if let Some(first) = roots.next()
            && roots.next().is_none()
        {
            first.part = None;
        }
        let (presets, assets) = resources(&drawing);
        let part = Self {
            category: category.trim().to_owned(),
            uses: vec![],
            template: false,
            connection: None,
            aliases: vec![],
            additions: vec![],
            drawing,
            presets: doc
                .presets
                .iter()
                .filter(|p| presets.contains(&p.id))
                .cloned()
                .collect(),
            assets: doc
                .assets
                .iter()
                .filter(|a| assets.contains(&a.id))
                .cloned()
                .collect(),
        };
        part.validate()?;
        Ok(part)
    }

    pub fn document(&self) -> Document {
        Document {
            schema_version: SCHEMA_VERSION,
            sheets: vec![self.drawing.clone()],
            presets: self.presets.clone(),
            assets: self.assets.clone(),
        }
    }

    pub fn bounds(&self) -> Rect {
        self.drawing
            .drawing_bounds(|_| true)
            .unwrap_or(rect(0, 0, 1, 1))
    }

    pub fn validate(&self) -> Result<()> {
        validation::text(&self.category, 80)?;
        ensure!(
            self.uses.len() <= 3
                && self
                    .uses
                    .iter()
                    .enumerate()
                    .all(|(i, u)| !self.uses[..i].contains(u)),
            "部品の用途が重複しています"
        );
        ensure!(
            !self.category.trim().is_empty() && !self.category.contains(['\r', '\n']),
            "部品の分類を入力してください"
        );
        ensure!(
            self.aliases.len() <= 64 && validation::unique(&self.additions),
            "別名の数または追加候補の重複を確認してください"
        );
        for name in &self.aliases {
            validation::text(name, 128)?;
        }
        let d = &self.drawing;
        ensure!(
            !d.shapes.is_empty() && d.cells.is_empty() && d.merges.is_empty(),
            "図形を選択してください。セルは部品に含められません"
        );
        self.document().validate()?;
        if let Some(hint) = &self.connection {
            validation::text(&hint.action, 48)?;
            validation::text(&hint.role, 128)?;
            if let Some(style) = &hint.style {
                style.validate()?;
            }
            ensure!(
                !hint.action.trim().is_empty() && !hint.action.contains(['\r', '\n']),
                "追加操作の名前を入力してください"
            );
            ensure!(
                d.shape(hint.source)?.kind == Kind::Device,
                "追加部品の接続元を確認してください"
            );
            ensure!(
                !hint.targets.is_empty()
                    && validation::unique(&hint.targets)
                    && validation::unique(&hint.shared_via),
                "接続先候補を確認してください"
            );
        }
        let (presets, assets) = resources(d);
        ensure!(
            presets.len() == self.presets.len() && assets.len() == self.assets.len(),
            "使われていない定義または素材が含まれています"
        );
        Ok(())
    }

    fn dependencies(&self) -> impl Iterator<Item = Id> + '_ {
        self.additions
            .iter()
            .copied()
            .chain(self.drawing.shapes.iter().filter_map(|s| s.part))
            .chain(
                self.connection
                    .iter()
                    .flat_map(|hint| hint.targets.iter().chain(&hint.shared_via).copied()),
            )
    }

    pub fn matches(&self, query: &str) -> bool {
        // An icon's persistent key (e.g. vmware:subnet for a port group)
        // is searchable explicitly, but its suffix need not describe its role.
        let (aliases, identifier) = match (self.aliases.as_slice(), self.drawing.shapes.as_slice())
        {
            ([qualified, key, rest @ ..], [shape])
                if key.contains(':')
                    && shape.kind == Kind::Icon
                    && shape.icon == *key
                    && qualified.strip_prefix("icon-") == Some(key) =>
            {
                (rest, Some(qualified))
            }
            (all, _) => (all, None),
        };
        let words = std::iter::once(self.name())
            .chain([self.category.as_str()])
            .chain(aliases.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(" ");
        let words = search_key(&words);
        search_key(query).split_whitespace().all(|q| {
            words.contains(q)
                || identifier.is_some_and(|id| {
                    (q == "icon" || q.starts_with("icon-") || q.contains(':'))
                        && search_key(id).contains(q)
                })
        })
    }

    /// Always embed a full copy. Reuse identical resources, never change a
    /// local preset or SVG if the imported ID is already used for other data.
    pub(crate) fn prepare(&self, doc: &mut Document) -> Result<Fragment> {
        self.validate()?;
        let mut drawing = self.drawing.clone();
        // Reserve intact identities first. An equivalent but unrelated LAN from
        // another drawing must not consume an exact match needed later.
        let mut presets: HashMap<_, _> = self
            .presets
            .iter()
            .filter(|p| doc.presets.contains(p))
            .map(|p| (p.id, p.id))
            .collect();
        let mut assigned: HashSet<_> = presets.keys().copied().collect();
        for p in &self.presets {
            if presets.contains_key(&p.id) {
                continue;
            }
            let mut copy = p.clone();
            let id = if let Some(existing) = doc.presets.iter().find(|e| {
                copy.id = e.id;
                !assigned.contains(&e.id) && **e == copy
            }) {
                existing.id
            } else {
                copy.id = Id::new_v4();
                let id = copy.id;
                doc.presets.push(copy);
                id
            };
            assigned.insert(id);
            presets.insert(p.id, id);
        }
        let mut assets = HashMap::new();
        for a in &self.assets {
            let id = if let Some(existing) = doc
                .assets
                .iter()
                .find(|e| e.svg == a.svg && e.name == a.name)
            {
                existing.id
            } else {
                let id = Id::new_v4();
                doc.assets.push(Asset { id, ..a.clone() });
                id
            };
            assets.insert(a.id, id);
        }
        let remap = |id: Id| presets[&id];
        for s in &mut drawing.shapes {
            // Explicit suggestions on a new custom definition apply to all
            // of its roots. Otherwise keep each machine's own part identity.
            if s.parent.is_none() && (s.part.is_none() || !self.additions.is_empty()) {
                s.part = Some(self.id());
            }
            s.asset = s.asset.map(|id| assets[&id]);
            s.preset = s.preset.map(remap);
            for e in &mut s.entries {
                e.preset = e.preset.map(remap);
            }
        }
        for l in &mut drawing.links {
            l.preset = l.preset.map(remap);
            for id in &mut l.trunk {
                *id = remap(*id);
            }
        }
        for b in &mut drawing.breakouts {
            b.preset = b.preset.map(remap);
        }
        Ok(Fragment {
            area: self.bounds(),
            content: drawing,
            with_cells: false,
        })
    }
}

impl Library {
    pub fn standard() -> Result<Self> {
        Self::decode(include_bytes!("../resources/standard.ncadlib"))
    }
    pub fn get(&self, id: Id) -> Option<&Part> {
        self.parts.iter().find(|p| p.id() == id)
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.version == VERSION,
            "この部品集の形式（{}）には対応していません",
            self.version
        );
        let ids: HashSet<_> = self.parts.iter().map(Part::id).collect();
        ensure!(
            self.parts.len() == ids.len(),
            "部品の識別子が重複しています"
        );
        for part in &self.parts {
            part.validate()
                .map_err(|e| Error::new(e.code, format!("{}　{}", part.name(), e)))?;
            ensure!(
                part.dependencies().all(|id| ids.contains(&id)),
                "「{}」の内部部品または追加候補が見つかりません",
                part.name()
            );
        }
        storage::encoded_size(self)?;
        Ok(())
    }
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= MAX_DOCUMENT, "部品集が32 MiBを超えています");
        let lib: Self = serde_json::from_slice(bytes)?;
        lib.validate()?;
        Ok(lib)
    }
    pub fn read(path: &Path) -> Result<Self> {
        Self::decode(&storage::bounded_read(path, MAX_DOCUMENT)?)
    }
    pub fn encode(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let mut bytes = serde_json::to_vec_pretty(self)?;
        bytes.push(b'\n');
        Ok(bytes)
    }

    /// Include the transitive closure even if suggestions form a cycle.
    pub fn subset(&self, roots: &[Id]) -> Result<Self> {
        let by_id: HashMap<_, _> = self.parts.iter().map(|p| (p.id(), p)).collect();
        let mut included = HashSet::new();
        let mut todo = roots.to_vec();
        while let Some(id) = todo.pop() {
            if included.insert(id) {
                let p = by_id
                    .get(&id)
                    .ok_or_else(|| Error::invalid("書き出す部品が見つかりません"))?;
                todo.extend(p.dependencies());
            }
        }
        let lib = Self {
            version: VERSION,
            parts: self
                .parts
                .iter()
                .filter(|p| included.contains(&p.id()))
                .cloned()
                .collect(),
        };
        lib.validate()?;
        Ok(lib)
    }

    /// Re-key conflicting revisions together with their dependants. Stable IDs
    /// keep a second import of the same file idempotent, even after a stock update.
    pub fn merged(&self, incoming: &Self) -> Result<Self> {
        incoming.validate()?;
        let existing: HashMap<_, _> = self.parts.iter().map(|p| (p.id(), p)).collect();
        let mut dependants: HashMap<Id, Vec<Id>> = HashMap::new();
        let mut todo = vec![];
        for p in &incoming.parts {
            if existing.get(&p.id()).is_some_and(|q| **q != *p) {
                todo.push(p.id());
            }
            for target in p.dependencies() {
                dependants.entry(target).or_default().push(p.id());
            }
        }
        let mut remap = HashMap::new();
        if !todo.is_empty() {
            let revision = storage::hash(&serde_json::to_vec(incoming)?);
            while let Some(id) = todo.pop() {
                if remap.contains_key(&id) {
                    continue;
                }
                let digest = storage::hash(format!("{revision}/{id}").as_bytes());
                let key = Id::parse_str(&digest[..32]).expect("SHA-256 hexadecimal prefix");
                remap.insert(id, key);
                todo.extend(dependants.get(&id).into_iter().flatten().copied());
            }
        }
        let map = |id: Id| remap.get(&id).copied().unwrap_or(id);
        let mut result = self.clone();
        for mut p in incoming.parts.iter().cloned() {
            p.drawing.id = map(p.id());
            for id in &mut p.additions {
                *id = map(*id);
            }
            if let Some(hint) = &mut p.connection {
                for id in hint.targets.iter_mut().chain(&mut hint.shared_via) {
                    *id = map(*id);
                }
            }
            for s in &mut p.drawing.shapes {
                s.part = s.part.map(map);
            }
            if let Some(previous) = existing.get(&p.id()) {
                ensure!(
                    **previous == p,
                    "同じ識別子の部品があります。既存の部品は変更していません"
                );
            } else {
                result.parts.push(p);
            }
        }
        result.validate()?;
        Ok(result)
    }
}
