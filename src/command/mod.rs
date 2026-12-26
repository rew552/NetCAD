//! Atomic editing for the desktop, CLI and MCP server.
mod cells;
mod copy;

mod network;
mod space;
pub use copy::increment;
mod objects;
mod structure;
use crate::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    AddPreset {
        preset: Preset,
    },
    UpdatePreset {
        preset: Preset,
        #[serde(default)]
        confirm: bool,
    },
    DeletePreset {
        id: Id,
    },
    ApplyPreset {
        ids: Vec<Id>,
        preset: Id,
    },
    AddBreakout {
        cable: Breakout,
    },
    UpdateBreakout {
        cable: Breakout,
        #[serde(default)]
        confirm: bool,
    },

    PlacePart {
        part: Box<parts::Part>,
        /// If omitted, append below the previous child.
        at: Option<Point>,
        parent: Option<Id>,
    },
    PlacePartConnected {
        part: Box<parts::Part>,
        parent: Id,
        source: Id,
        target: Id,
    },
    SetParent {
        id: Id,
        parent: Option<Id>,
    },
    AddPorts {
        shape: Id,
        side: Side,
        prefix: String,
        start: String,
        count: u16,
    },
    SetPorts {
        shape: Id,
        ports: Vec<Port>,
        #[serde(default)]
        confirm: bool,
    },
    Resize {
        id: Id,
        bounds: Rect,
    },
    AddLink {
        link: Link,
    },
    UpdateLink {
        link: Link,
    },
    SetPath {
        id: Id,
        mode: PathMode,
        #[serde(default)]
        via: Vec<Point>,
    },

    Fill {
        range: Rect,
        axis: Axis,
    },
    SetRangeText {
        range: Rect,
        text: String,
    },
    PasteFormats {
        from: Rect,
        cells: Vec<Cell>,
        to: Point,
    },
    FormatCells {
        range: Rect,
        style: Style,
    },
    Borders {
        range: Rect,
        mode: Border,
    },
    ClearCells {
        range: Rect,
        #[serde(default)]
        formats: bool,
    },
    Merge {
        range: Rect,
        #[serde(default)]
        confirm: bool,
    },
    Unmerge {
        range: Rect,
    },
    PasteTsv {
        at: Point,
        text: String,
    },
    Paste {
        data: Box<Fragment>,
        to: Point,
    },
    Copy {
        selection: Selection,
        to: Point,
    },
    Cut {
        source: Id,
        selection: Selection,
        to: Point,
        #[serde(default)]
        confirm: bool,
    },
    Repeat {
        selection: Selection,
        axis: Axis,
        count: u32,
        #[serde(default)]
        gap: i32,
        #[serde(default)]
        number: bool,
    },
    Replace {
        selection: Selection,
        from: String,
        to: String,
    },
    Space {
        axis: Axis,
        at: i32,
        count: i32,
        #[serde(default)]
        confirm: bool,
    },
    GroupObjects {
        ids: Vec<Id>,
    },
    Ungroup {
        ids: Vec<Id>,
    },
    Arrange {
        ids: Vec<Id>,
        action: Layout,
    },
    FormatObjects {
        ids: Vec<Id>,
        style: Style,
    },

    AddSheet {
        name: String,
    },
    SelectSheet {
        id: Id,
    },
    DuplicateSheet {
        id: Id,
    },
    RenameSheet {
        id: Id,
        name: String,
    },
    DeleteSheet {
        id: Id,
        #[serde(default)]
        confirm: bool,
    },
    ReorderSheet {
        id: Id,
        index: usize,
    },
    SetCell {
        at: Point,
        text: String,
    },
    AddShape {
        shape: Shape,
    },
    UpdateShape {
        shape: Shape,
    },
    Move {
        ids: Vec<Id>,
        delta: Point,
    },
    SetLocked {
        ids: Vec<Id>,
        value: bool,
    },
    Delete {
        ids: Vec<Id>,
        #[serde(default)]
        confirm: bool,
    },
    AddAsset {
        asset: Asset,
    },
}

#[derive(Clone)]
struct State {
    doc: Arc<Document>,
    active: Id,
    size: usize,
}
impl State {
    fn current(&self) -> usize {
        self.doc
            .sheet_index(self.active)
            .expect("active sheet exists")
    }
    fn run(&mut self, c: &Command) -> Result<()> {
        use Command::*;
        if let SelectSheet { id } = c {
            self.doc.sheet_index(*id)?;
            self.active = *id;
            return Ok(());
        }
        let i = self.current();
        let doc = Arc::make_mut(&mut self.doc);
        let layout = matches!(
            c,
            AddShape { .. }
                | UpdateShape { .. }
                | SetParent { .. }
                | PlacePart { .. }
                | PlacePartConnected { .. }
                | Delete { .. }
                | Move { .. }
                | Resize { .. }
                | AddPorts { .. }
                | SetPorts { .. }
                | Copy { .. }
                | Cut { .. }
                | Paste { .. }
                | Space { .. }
                | Arrange { .. }
                | Repeat { .. }
                | Replace { .. }
                | ApplyPreset { .. }
                | FormatObjects { .. }
        );
        let rewire = matches!(c, SetPath { .. } | UpdateLink { .. }) && doc.sheets[i].has_taps();
        let previous = (layout || rewire).then(|| {
            routing::Before::new(
                &doc.sheets[i],
                rewire
                    || matches!(
                        c,
                        Move { .. }
                            | PlacePart { .. }
                            | PlacePartConnected { .. }
                            | UpdateShape { .. }
                            | Resize { .. }
                            | SetParent { .. }
                            | Arrange { .. }
                            | Space { .. }
                            | Paste { .. }
                            | Copy { .. }
                            | Cut { .. }
                            | Repeat { .. }
                    ),
            )
        });
        let mut auto_link = None;
        match c {
            AddPreset { preset } => {
                let mut p = preset.clone();
                if p.id.is_nil() {
                    p.id = Id::new_v4();
                }
                doc.presets.push(p);
            }
            UpdatePreset { preset, confirm } => {
                let previous = doc.preset(preset.id)?;
                let mut preset = preset.clone();
                preset.sync_vlan_title(previous);
                if *previous == preset {
                    return Ok(());
                }
                let refs = doc.references(preset.id);
                if !confirm && !refs.is_empty() {
                    return Err(Error::confirm(format!(
                        "「{}」を更新します。\n変更後　{}\n参照シート　{}\nこの定義を使う要素と凡例に反映します。個別に設定した値は維持します。",
                        doc.preset_title(previous),
                        preset.summary(),
                        refs.join("、")
                    )));
                }
                let old = doc
                    .presets
                    .iter_mut()
                    .find(|p| p.id == preset.id)
                    .ok_or_else(|| Error::invalid("定義が見つかりません"))?;
                *old = preset;
                for k in 0..doc.sheets.len() {
                    let previous = routing::Before::new(&doc.sheets[k], false);
                    doc.fit_sheet(k, &previous, None)?;
                }
            }
            DeletePreset { id } => {
                doc.preset(*id)?;
                if doc.references(*id).is_empty() {
                    doc.presets.retain(|p| p.id != *id);
                } else {
                    doc.presets.iter_mut().find(|p| p.id == *id).unwrap().hidden = true;
                }
            }
            ApplyPreset { ids, preset } => doc.apply_preset(i, ids, *preset)?,
            AddBreakout { cable } => doc.sheets[i].breakout(cable.clone(), true, false)?,
            UpdateBreakout { cable, confirm } => {
                doc.sheets[i].breakout(cable.clone(), false, *confirm)?
            }

            AddPorts {
                shape,
                side,
                prefix,
                start,
                count,
            } => doc.sheets[i].add_ports(*shape, *side, prefix, start, *count)?,
            PlacePart { part, at, parent } => {
                doc.insert_part(i, part, *at, *parent, None)?;
            }
            PlacePartConnected {
                part,
                parent,
                source,
                target,
            } => {
                auto_link =
                    doc.insert_part(i, part, None, Some(*parent), Some((*source, *target)))?;
            }
            SetParent { id, parent } => doc.sheets[i].set_parent(*id, *parent)?,
            SetPorts {
                shape,
                ports,
                confirm,
            } => doc.sheets[i].set_ports(*shape, ports.clone(), *confirm)?,
            Resize { id, bounds } => {
                doc.sheets[i].require_ids(&[*id], true)?;
                ensure!(bounds.valid(), "大きさまたは位置が不正です");
                let mut shape = doc.sheets[i].shape(*id)?.clone();
                shape.resize(
                    *bounds,
                    shape
                        .preset
                        .and_then(|id| doc.presets.iter().find(|p| p.id == id)),
                );
                doc.sheets[i].replace_shape(shape)?;
            }
            AddLink { link } => {
                let mut link = link.clone();
                doc.inherit_network(&doc.sheets[i], &mut link);
                doc.sheets[i].upsert_link(link, true)?;
            }
            UpdateLink { link } => doc.sheets[i].upsert_link(link.clone(), false)?,
            SetPath { id, mode, via } => {
                let mut link = doc.sheets[i].link(*id)?.clone();
                ensure!(
                    via.is_empty() || *mode == PathMode::Orthogonal,
                    "直線には経由点を指定できません"
                );
                link.mode = *mode;
                link.route = Route {
                    via: via.clone(),
                    ..Default::default()
                };
                doc.sheets[i].upsert_link(link, false)?;
                doc.sheets[i]
                    .links
                    .iter_mut()
                    .find(|l| l.id == *id)
                    .unwrap()
                    .route
                    .points
                    .clear();
            }

            Fill { range, axis } => doc.sheets[i].fill(*range, *axis)?,
            SetRangeText { range, text } => doc.sheets[i].set_range_text(*range, text)?,
            PasteFormats { from, cells, to } => doc.sheets[i].paste_formats(*from, cells, *to)?,
            FormatCells { range, style } => {
                style.validate()?;
                doc.sheets[i].edit_cells(*range, |c| c.style.patch(style))?;
            }
            Borders { range, mode } => doc.sheets[i].borders(*range, *mode)?,
            ClearCells { range, formats } => doc.sheets[i].clear_cells(*range, *formats)?,
            Merge { range, confirm } => doc.sheets[i].merge(*range, *confirm)?,
            Unmerge { range } => {
                ensure!(range.valid(), "範囲が不正です");
                doc.sheets[i].merges.retain(|m| !m.intersects(*range));
            }
            PasteTsv { at, text } => doc.sheets[i].paste_tsv(*at, text)?,
            Paste { data, to } => {
                doc.validate_fragment(data)?;
                doc.sheets[i].paste(data, *to, 0)?;
            }
            Copy { selection, to } => {
                let data = doc.sheets[i].copy(selection)?;
                doc.sheets[i].paste(&data, *to, 0)?;
            }
            Cut {
                source,
                selection,
                to,
                confirm,
            } => doc.cut(i, *source, selection, *to, *confirm)?,
            Repeat {
                selection,
                axis,
                count,
                gap,
                number,
            } => doc.sheets[i].repeat(selection, *axis, *count, *gap, *number)?,
            Replace {
                selection,
                from,
                to,
            } => doc.sheets[i].replace(selection, from, to)?,
            Space {
                axis,
                at,
                count,
                confirm,
            } => doc.sheets[i].space(*axis, *at, *count, *confirm)?,
            GroupObjects { ids } => doc.sheets[i].group_objects(ids)?,
            Ungroup { ids } => doc.sheets[i].ungroup(ids)?,
            Arrange { ids, action } => doc.sheets[i].arrange(ids, *action)?,
            FormatObjects { ids, style } => {
                let s = &mut doc.sheets[i];
                s.require_ids(ids, true)?;
                style.validate()?;
                for shape in s.shapes.iter_mut().filter(|s| ids.contains(&s.id)) {
                    shape.style.patch(style);
                }
                for link in s.links.iter_mut().filter(|s| ids.contains(&s.id)) {
                    link.style.patch(style);
                }
                for b in s.breakouts.iter_mut().filter(|s| ids.contains(&s.id)) {
                    b.style.patch(style);
                    b.output_style.patch(style);
                }
            }

            SelectSheet { .. } => unreachable!(),
            AddSheet { name } => {
                let sheet = Sheet::new(name);
                self.active = sheet.id;
                doc.sheets.push(sheet);
            }
            DuplicateSheet { id } => {
                let k = doc.sheet_index(*id)?;
                let mut sheet = doc.sheets[k].clone();
                sheet.id = Id::new_v4();
                sheet.name = doc.available_name(&sheet.name);
                sheet.remap_ids()?;
                self.active = sheet.id;
                doc.sheets.insert(k + 1, sheet);
            }
            RenameSheet { id, name } => {
                let k = doc.sheet_index(*id)?;
                doc.sheets[k].name = name.clone();
            }
            DeleteSheet { id, confirm } => {
                let k = doc.sheet_index(*id)?;
                if !confirm && !doc.sheets[k].empty() {
                    return Err(Error::confirm(format!(
                        "シート「{}」内の内容も削除します",
                        doc.sheets[k].name
                    )));
                }
                doc.sheets.remove(k);
                if doc.sheets.is_empty() {
                    doc.sheets.push(Sheet::new("Sheet1"));
                }
                if self.active == *id {
                    self.active = doc.sheets[k.min(doc.sheets.len() - 1)].id;
                }
            }
            ReorderSheet { id, index } => {
                let k = doc.sheet_index(*id)?;
                ensure!(*index < doc.sheets.len(), "シート位置が範囲外です");
                let sheet = doc.sheets.remove(k);
                doc.sheets.insert(*index, sheet);
            }
            AddAsset { asset } => {
                crate::assets::validate_svg(&asset.svg)?;
                doc.assets.push(asset.clone());
            }
            SetCell { at, text } => {
                let sheet = &mut doc.sheets[i];
                let at = sheet.cell_rect(*at).origin();
                let mut cell = sheet.cell(at).cloned().unwrap_or(Cell {
                    at,
                    ..Default::default()
                });
                cell.text.clone_from(text);
                sheet.put(cell);
            }
            AddShape { shape } => {
                let s = &mut doc.sheets[i];
                let mut shape = shape.clone();
                if shape.id.is_nil() {
                    shape.id = Id::new_v4();
                }
                if shape.kind == Kind::Region {
                    s.order.insert(0, shape.id)
                } else {
                    s.order.push(shape.id)
                }
                s.shapes.push(shape);
                if let Some(bundle) = s.shapes.last().filter(|s| s.kind == Kind::Trunk) {
                    s.require_common_run(bundle, &doc.presets)?;
                }
            }
            UpdateShape { shape } => {
                let s = &mut doc.sheets[i];
                let prev = s.shape(shape.id)?;
                ensure!(
                    !prev.locked
                        && prev.kind == shape.kind
                        && !shape.locked
                        && prev.parent == shape.parent,
                    "図形がロック中か種類が一致しません"
                );
                ensure!(
                    prev.ports == shape.ports && prev.depths == shape.depths,
                    "ポートの編集操作を使用してください"
                );
                ensure!(shape.bounds.valid(), "大きさまたは位置が不正です");
                // Removing a middle lane may separate the rest. Treat it
                // like a move, with a separate badge for each remaining wire.
                let check = shape.kind == Kind::Trunk
                    && shape.members.iter().any(|id| !prev.members.contains(id));
                s.replace_shape(shape.clone())?;
                if check {
                    s.require_common_run(shape, &doc.presets)?;
                }
            }
            Move { ids, delta } => doc.sheets[i].translate(ids, *delta)?,
            SetLocked { ids, value } => {
                let s = &mut doc.sheets[i];
                s.require_ids(ids, false)?;
                for x in &mut s.shapes {
                    if ids.contains(&x.id) {
                        x.locked = *value
                    }
                }
                for x in &mut s.links {
                    if ids.contains(&x.id) {
                        x.locked = *value
                    }
                }
                for x in &mut s.breakouts {
                    if ids.contains(&x.id) {
                        x.locked = *value
                    }
                }
            }
            Delete { ids, confirm } => doc.sheets[i].delete_objects(ids, *confirm, 0)?,
        }
        if let Some(previous) = &previous
            && layout
        {
            doc.fit_sheet(i, previous, auto_link)?;
        } else if matches!(
            c,
            AddLink { .. }
                | UpdateLink { .. }
                | SetPath { .. }
                | AddBreakout { .. }
                | UpdateBreakout { .. }
        ) {
            doc.sheets[i].refresh(previous.as_ref(), &doc.presets, None)?;
        }
        Ok(())
    }
}

impl Document {
    fn fit_sheet(
        &mut self,
        i: usize,
        previous: &routing::Before,
        auto_link: Option<Id>,
    ) -> Result<()> {
        self.fit_legends(i);
        let sheet = &mut self.sheets[i];
        let mut expanded = Vec::new();
        for s in &mut sheet.shapes {
            let old = s.bounds;
            ensure!(
                s.bounds.valid()
                    && s.depths.iter().all(|n| (0..=COLS).contains(n))
                    && s.ports.len() <= MAX_PORTS,
                "機器サイズ、座標、ポート数が範囲外です"
            );
            s.fit(
                s.preset
                    .and_then(|id| self.presets.iter().find(|p| p.id == id)),
            );
            ensure!(s.bounds.valid(), "図形がシートの範囲を超えます");
            if let Some(owner) = s.parent
                && s.logical_role.is_some()
                && old != s.bounds
            {
                expanded.push((s.id, owner, old));
            }
        }
        for (id, owner, old) in expanded {
            let new = sheet.shape(id)?.bounds;
            sheet.shift_neighbours(
                owner,
                Rect {
                    w: old.w,
                    h: old.h,
                    ..new
                },
                new,
            )?;
            sheet.make_room(owner)?;
        }
        sheet.fit_containers(previous)?;
        sheet.clamp_anchors();
        sheet.refresh(Some(previous), &self.presets, auto_link)?;
        Ok(())
    }
    pub fn available_name(&self, stem: &str) -> String {
        let stem: String = stem.chars().take(120).collect();
        (2..)
            .map(|n| format!("{stem} ({n})"))
            .find(|s| {
                !self
                    .sheets
                    .iter()
                    .any(|sheet| sheet.name.to_lowercase() == s.to_lowercase())
            })
            .unwrap()
    }
}
impl Sheet {
    pub(crate) fn put(&mut self, cell: Cell) {
        let remove = cell.text.is_empty() && cell.style == Style::default();
        match self
            .cells
            .binary_search_by_key(&(cell.at.y, cell.at.x), |c| (c.at.y, c.at.x))
        {
            Ok(i) if remove => {
                self.cells.remove(i);
            }
            Ok(i) => self.cells[i] = cell,
            Err(i) if !remove => self.cells.insert(i, cell),
            _ => {}
        }
    }
}

pub struct Editor {
    state: State,
    undo: VecDeque<State>,
    redo: Vec<State>,
    saved: Arc<Document>,
    serial: u64,
    // Only the current gesture. Never part of the document, history or a save.
    wire: Option<Box<(Command, State)>>,
}

impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}
impl Editor {
    pub fn new() -> Self {
        Self::from_document(Document::default()).expect("empty document is valid")
    }
    pub fn from_document(doc: Document) -> Result<Self> {
        doc.validate()?;
        let size = storage::encoded_size(&doc)?;
        let active = doc.sheets[0].id;
        let saved = Arc::new(doc);
        Ok(Self {
            state: State {
                doc: saved.clone(),
                active,
                size,
            },
            undo: VecDeque::new(),
            redo: vec![],
            saved,
            serial: 0,
            wire: None,
        })
    }
    pub fn doc(&self) -> &Document {
        &self.state.doc
    }
    pub fn snapshot(&self) -> Arc<Document> {
        self.state.doc.clone()
    }
    pub fn serial(&self) -> u64 {
        self.serial
    }
    pub fn sheet(&self) -> &Sheet {
        &self.doc().sheets[self.state.current()]
    }
    pub fn dirty(&self) -> bool {
        !Arc::ptr_eq(&self.saved, &self.state.doc) && self.saved != self.state.doc
    }
    pub fn mark_saved(&mut self) {
        self.saved = self.state.doc.clone()
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    /// Simulate the very same edit that will run on release, including
    /// port normals, manual bends, shared paths and dependent branches.
    pub fn preview_wire(&mut self, command: Option<Command>) -> Result<()> {
        let Some(op) = command else {
            self.wire = None;
            return Ok(());
        };
        if self.wire.as_ref().is_some_and(|w| w.0 == op) {
            return Ok(());
        }
        self.wire = None;
        let slide = matches!(&op, Command::Move { ids, .. } if ids.len() == 1 &&
            (self.sheet().link(ids[0]).is_ok()||self.sheet().shape(ids[0]).is_ok_and(|s|s.kind==Kind::Trunk)));
        ensure!(
            slide
                || matches!(
                    op,
                    Command::AddLink { .. }
                        | Command::UpdateLink { .. }
                        | Command::SetPath { .. }
                        | Command::UpdateBreakout { .. }
                ),
            "配線の操作を指定してください"
        );
        let mut next = self.state.clone();
        next.run(&op)?;
        self.wire = Some(Box::new((op, next)));
        Ok(())
    }

    pub fn wire_preview(&self) -> Option<(&Command, &Document)> {
        self.wire.as_ref().map(|w| (&w.0, w.1.doc.as_ref()))
    }

    pub fn apply(&mut self, commands: &[Command]) -> Result<()> {
        ensure!(commands.len() <= 4096, "一括操作の上限を超えています");
        let prepared = self
            .wire
            .take()
            .filter(|w| matches!(commands, [c] if c == &w.0));
        let reuse = prepared.is_some();
        let mut next = prepared.map_or_else(|| self.state.clone(), |w| w.1);
        for c in commands {
            if !reuse {
                next.run(c)?;
            }
            // Reject bad intermediate states before an ensuing command can use them.
            if !matches!(c, Command::SelectSheet { .. }) {
                next.doc.validate()?;
                next.size = storage::encoded_size(next.doc.as_ref())?;
            }
        }
        if self.state.doc != next.doc {
            self.redo.clear();
            self.undo.push_back(self.state.clone());
            let items = next
                .doc
                .sheets
                .iter()
                .map(|s| {
                    s.cells.len()
                        + s.order.len()
                        + s.shapes.iter().map(|x| x.ports.len()).sum::<usize>()
                })
                .sum::<usize>();
            let limit = (250_000 / (items + 1)).clamp(2, 100);
            let mut bytes = self.undo.iter().map(|state| state.size).sum::<usize>();
            while self.undo.len() > limit || bytes > 4 * MAX_DOCUMENT {
                if let Some(old) = self.undo.pop_front() {
                    bytes -= old.size;
                }
            }
        }
        if self.state.doc != next.doc || self.state.active != next.active {
            self.serial = self.serial.wrapping_add(1);
        }
        self.state = next;
        Ok(())
    }
    pub fn undo(&mut self) -> bool {
        self.wire = None;
        if let Some(prev) = self.undo.pop_back() {
            self.redo.push(std::mem::replace(&mut self.state, prev));
            self.serial = self.serial.wrapping_add(1);
            true
        } else {
            false
        }
    }
    pub fn redo(&mut self) -> bool {
        self.wire = None;
        if let Some(next) = self.redo.pop() {
            self.undo
                .push_back(std::mem::replace(&mut self.state, next));
            self.serial = self.serial.wrapping_add(1);
            true
        } else {
            false
        }
    }
}
