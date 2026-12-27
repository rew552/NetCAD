use super::*;
use std::sync::Arc;
use std::time::Instant;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Tool {
    #[default]
    Select,
    Draw(Kind),
    AutoShape(AutoShape),
    Part(Id),
    Asset(Id),
    Link(PathMode),
    Cable,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Panel {
    #[default]
    Parts,
    Objects,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum Parts {
    #[default]
    All,
    Favorites,
    Mine,
}
#[derive(Clone, Debug)]
pub(super) enum Next {
    Blank,
    Open(PathBuf),
    #[cfg(any(test, feature = "ui-test"))]
    Sample,
    Recover(PathBuf),
    Quit,
}
#[derive(Clone)]
pub(super) struct CableConfig {
    pub count: usize,
    pub from: String,
    pub to: String,
    pub side: Side,
    pub medium: String,
}
impl Default for CableConfig {
    fn default() -> Self {
        Self {
            count: 4,
            from: "100G".into(),
            to: "25G".into(),
            side: Side::Bottom,
            medium: String::new(),
        }
    }
}
#[derive(Clone, Hash)]
pub(super) struct PortRow {
    pub side: Side,
    pub prefix: String,
    pub start: String,
    pub count: String,
}
impl Default for PortRow {
    fn default() -> Self {
        Self {
            side: Side::Bottom,
            prefix: "GE".into(),
            start: "1".into(),
            count: "4".into(),
        }
    }
}
pub(super) struct ExamplePreview {
    pub key: &'static str,
    pub scene: render::Scene,
}
pub(super) struct LegendRow {
    pub entry: Entry,
    pub included: bool,
    pub editing: bool,
}
pub(super) struct LegendDraft {
    pub id: Option<Id>,
    pub horizontal: bool,
    pub rows: Vec<LegendRow>,
}
impl LegendDraft {
    pub fn entries(&self) -> Vec<Entry> {
        self.rows
            .iter()
            .filter(|row| row.included)
            .map(|row| row.entry.clone())
            .collect()
    }
    pub fn new(id: Option<Id>, entries: Vec<Entry>, horizontal: bool) -> Self {
        let rows = entries
            .into_iter()
            .map(|entry| LegendRow {
                entry,
                included: true,
                editing: false,
            })
            .collect();
        Self {
            id,
            horizontal,
            rows,
        }
    }
}
pub(super) enum Dialog {
    Examples(Box<ExamplePreview>),
    Library(LibraryAction),
    Confirm { message: String, ops: Vec<Command> },
    Standard(Box<Link>),
    Unsaved(Next),
    Recovery,
    Rename(Id, String),
    Ports(Id, Vec<PortRow>),
    EditRow(Id, u32, PortRow, bool),
    Networks(Box<dialogs::network_table::Wizard>),
    Legend(LegendDraft),
    Trunk(Id, Vec<Id>, bool),
    Bundle(Kind, Vec<Id>, String),
    Cable(CableConfig),
    Paste(PasteKind, Option<PasteInput>),
    Excel(Vec<Id>),
    Goto(String),
    Space(Axis, i32, i32),
    Help,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Target {
    Cell(Point),
    Object(Id),
    Port(Id, Id),
}
pub(super) struct Inline {
    pub target: Target,
    pub text: String,
    pub initial: bool,
    pub composing: bool,
}
pub(super) struct PasteInput {
    pub text: String,
    pub size: Result<(i32, i32)>,
}
#[derive(Clone)]
pub(super) struct Clip {
    pub generation: u64,
    pub source: Id,
    pub sel: Selection,
    pub data: Fragment,
    pub text: String,
    pub cut: bool,
    pub doc: Arc<Document>,
}
pub(super) struct Notice {
    pub message: String,
    pub error: bool,
    pub time: Instant,
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum ObjectFilter {
    #[default]
    All,
    Devices,
    Links,
}

/// Only network fields and line stroke, width and dash pattern can
/// carry across consecutive wires. Endpoints and markers stay local.
#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub(super) struct WireSettings {
    pub physical: bool,
    pub fields: Attributes,
    pub style: Style,
}

impl WireSettings {
    /// Keep the drawing values when a wire no longer refers to a definition.
    pub fn resolved(&self, preset: Option<&Preset>) -> Self {
        let mut fields = self.fields.clone();
        if let Some(p) = preset {
            p.inherit_attributes(&mut fields);
        }
        let sample = self.preview(preset, false);
        Self {
            physical: preset.map_or(self.physical, |p| p.category == Category::Physical),
            fields,
            style: Style {
                stroke: sample.stroke,
                width: sample.width,
                dashed: sample.dashed,
                ..Default::default()
            },
        }
    }

    pub fn preview(&self, preset: Option<&Preset>, lan: bool) -> Style {
        if lan {
            // A shared LAN has its own minimum width, independent of its drops.
            let mut base = Style::lan_line(preset);
            if self.style.stroke.is_some() {
                base.stroke.clone_from(&self.style.stroke);
            }
            base.dashed = self.style.dashed.or(base.dashed);
            base
        } else {
            preset
                .map_or_else(
                    || {
                        if self.physical {
                            Relation::Physical
                        } else {
                            Relation::Network
                        }
                        .line_style(Style::default())
                    },
                    Preset::preview_style,
                )
                .with(&self.style)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum TemplateGroup {
    Diagram(parts::DiagramUse),
    Product(&'static str),
}
impl Default for TemplateGroup {
    fn default() -> Self {
        Self::Diagram(parts::DiagramUse::Rough)
    }
}

#[derive(Default)]
pub(super) struct Library {
    pub templates: TemplateGroup,
    pub filter: ObjectFilter,
    pub expanded: std::collections::HashSet<Id>,
    pub revealed: Option<Target>,
    pub panel: Panel,
    pub parts: Parts,
    pub query: String,
    pub find: String,
    pub replace: String,
    pub replacing: bool,
    pub focus_search: bool,
    pub registered: Option<Id>,
    pub style: Option<Id>,
    pub wire: WireSettings,
    pub reused_standard: Option<[String; 3]>,
    pub wire_options: bool,
    pub cable: CableConfig,
    pub legend: Vec<Entry>,
    pub horizontal: bool,
}
pub(super) struct PartPreview {
    pub id: Id,
    pub doc: Document,
    pub scene: render::Scene,
    pub images: canvas::paint::Images,
}

// egui hit-tests an entire pass at one pointer position. Finish a click
// and its following keys before another press can change their target.
#[derive(Default)]
pub(super) struct PointerPasses {
    hover: Option<eg::Event>,
    pending: Vec<eg::Event>,
}

impl eg::Plugin for PointerPasses {
    fn debug_name(&self) -> &'static str {
        "PointerPasses"
    }
    fn input_hook(&mut self, input: &mut eg::RawInput) {
        use eg::Event::{PointerButton, PointerGone, PointerMoved};
        let events = &mut input.events;
        if !self.pending.is_empty() {
            self.pending.append(events);
            *events = std::mem::take(&mut self.pending);
        }
        if let Some(hover) = self.hover.take() {
            events.insert(0, hover);
        }
        let mut released = false;
        for (i, event) in events.iter().enumerate() {
            if let PointerButton {
                button: eg::PointerButton::Primary,
                pressed,
                ..
            } = event
            {
                if released && *pressed {
                    self.pending = events.split_off(i);
                    break;
                }
                released = !*pressed;
            }
        }
        if let Some((
            i,
            PointerButton {
                button: eg::PointerButton::Primary,
                pressed: false,
                ..
            },
        )) = events
            .iter()
            .enumerate()
            .rfind(|(_, e)| matches!(e, PointerButton { .. }))
        {
            self.hover = events
                .extract_if(i + 1.., |e| matches!(e, PointerMoved(_) | PointerGone))
                .last();
        }
    }
    fn on_end_pass(&mut self, ctx: &Context) {
        if !self.pending.is_empty() {
            ctx.request_discard("process the next pointer gesture");
        }
        if (self.hover.is_some() || !self.pending.is_empty()) && !ctx.will_discard() {
            ctx.request_repaint();
        }
    }
}

// Press and release can both arrive before egui reports drag_started.
// Capture the actual button positions, including the originating popup layer.
struct PrimaryPress {
    pos: Pos2,
    layer: eg::LayerId,
    alt: bool,
}

#[derive(Default)]
pub(super) struct PrimaryDrag {
    start: Option<PrimaryPress>,
    pub end: Option<(Pos2, eg::Modifiers)>,
}

impl PrimaryDrag {
    pub fn update(&mut self, ctx: &Context, selection_area: Option<eg::Rect>) {
        if self.end.take().is_some() {
            self.start = None;
        }
        let pressed = ctx.input(|input| {
            let mut start = None;
            for event in &input.events {
                if self.end.is_none() && keys::escape(event) {
                    // Cancel only an unfinished gesture.
                    *self = Self::default();
                    start = None;
                    continue;
                }
                if let eg::Event::PointerButton {
                    button: eg::PointerButton::Primary,
                    pos,
                    pressed,
                    modifiers,
                } = event
                {
                    if *pressed {
                        self.start = None;
                        // Option/Alt can start an object marquee on the canvas.
                        start = (!modifiers.alt
                            || selection_area.is_some_and(|r| r.contains(*pos)))
                        .then_some((*pos, modifiers.alt));
                    } else {
                        self.end = Some((*pos, *modifiers));
                    }
                }
            }
            start
        });
        if let Some((pos, alt)) = pressed {
            self.start = ctx
                .layer_id_at(pos)
                .map(|layer| PrimaryPress { pos, layer, alt });
        }
    }
    pub fn release_from(&self, r: &eg::Response) -> Option<(Pos2, Pos2)> {
        let (end, _) = self.end?;
        let start = self.start.as_ref()?;
        (r.layer_id == start.layer && r.enabled() && r.interact_rect.contains(start.pos))
            .then_some((start.pos, end))
    }
    pub fn drag_started(&self, r: &eg::Response) -> bool {
        r.drag_started_by(eg::PointerButton::Primary)
            || (self.release_from(r).is_some() && !r.ctx.input(|i| i.pointer.any_click()))
    }
}

// Only committed navigation belongs to an inactive sheet. A new document
// replaces View, even if it happens to have the very same sheet IDs.
pub(super) struct SheetPosition {
    offset: Vec2,
    selection: Selection,
    pivot: Point,
    cursor: Point,
    active: Point,
    header: Option<Axis>,
    port: Option<Id>,
}

#[derive(Default)]
pub(super) struct View {
    pub positions: std::collections::HashMap<Id, SheetPosition>,
    pub offset: Vec2,
    pub inspect_cells: bool,
    pub inspector_open: bool,
    pub map: Option<canvas::Map>,
    pub fit: bool,
    pub fitted: Option<(u64, Vec2, f32)>,
    pub hide_drawings: bool,
    pub object_select: bool,
    pub jump: Option<Rect>,
    pub visited_route: Option<Id>,
    pub drag: Option<canvas::Gesture>,
    pub wire: Option<Endpoint>,
    pub primary: PrimaryDrag,
    pub wire_scene: Option<Arc<render::Scene>>,
    pub inline: Option<Inline>,
    pub scene: Option<(u64, Arc<render::Scene>)>,
    pub images: canvas::paint::Images,
    pub preview: Option<PartPreview>,
    pub hover: Option<Point>,
    pub drop: Option<Tool>,
}
#[derive(Clone)]
pub(super) enum Repeatable {
    Format(Style),
    Border(Border),
    Fill(Axis),
    Arrange(Layout),
    Move(Point),
    Repeat(Axis, u32, i32, bool),
    Preset(Id),
}
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Focus {
    #[default]
    Canvas,
    Left,
    Right,
}
pub(super) struct App {
    pub ws: Workspace,
    pub local: Local,
    pub prefs: Settings,
    pub view: View,
    pub tool: Tool,
    pub lib: Library,
    pub catalog: Catalog,
    pub selection: Selection,
    pub pivot: Point,
    pub cursor: Point,
    pub active: Point,
    pub end_mode: bool,
    pub extending: bool,
    pub focus: Focus,
    pub focus_next: bool,
    pub show_format: bool,
    pub keyboard_menu: bool,
    pub header: Option<Axis>,
    pub port: Option<Id>,
    pub clip: Option<Clip>,
    pub clipboard: clipboard::Clipboard,
    pub dialog: Option<Dialog>,
    pub notice: Option<Notice>,
    pub last: Option<(Repeatable, bool)>,
    pub job: Option<std::sync::mpsc::Receiver<Result<String>>>,
    pub quitting: bool,
    pub request_paste: bool,
    pub last_title: String,
    pub first_focus: bool,
}
impl Default for App {
    fn default() -> Self {
        Self {
            ws: Workspace::default(),
            local: Local::default(),
            prefs: Settings::default(),
            view: View::default(),
            tool: Tool::Select,
            lib: Library::default(),
            catalog: Catalog::default(),
            selection: Selection::cells(rect(0, 0, 1, 1)),
            pivot: pt(0, 0),
            cursor: pt(0, 0),
            active: pt(0, 0),
            end_mode: false,
            extending: false,
            focus: Focus::Canvas,
            focus_next: false,
            show_format: false,
            keyboard_menu: false,
            header: None,
            port: None,
            clip: None,
            clipboard: clipboard::Clipboard::default(),
            dialog: None,
            notice: None,
            last: None,
            job: None,
            quitting: false,
            request_paste: false,
            last_title: String::new(),
            first_focus: false,
        }
    }
}

impl App {
    pub fn open_inspector(&mut self) {
        self.prefs.right = true;
        self.view.inspector_open = true;
        self.view.fitted = None;
        self.view.inspect_cells =
            self.prefs.mode != Mode::Table && self.selection.range().is_some();
    }
    pub fn toggle_inspector(&mut self) {
        if !self.view.inspector_open {
            self.open_inspector();
        } else if self.view.inspect_cells {
            self.view.inspect_cells = false;
        } else {
            self.prefs.right = false;
        }
    }
    pub fn needs_inspector(&self) -> bool {
        // A completed wire is selected for undo or editing. Keep the canvas
        // width stable for the next wire until Esc or explicit inspection.
        let auto = self.view.inspector_open || !matches!(self.tool, Tool::Link(_));
        self.prefs.right
            && (self.prefs.mode == Mode::Table
                || self.view.inspect_cells
                || (auto && !self.selection.ids().is_empty()))
    }
    pub fn edit(&self) -> &Editor {
        &self.ws.editor
    }
    pub fn sheet(&self) -> &Sheet {
        self.edit().sheet()
    }
    pub fn index(&self) -> usize {
        self.edit().doc().sheet_index(self.sheet().id).unwrap()
    }
    pub fn scene(&mut self) -> Arc<render::Scene> {
        let serial = self.edit().serial();
        if let Some((n, scene)) = &self.view.scene
            && *n == serial
        {
            return scene.clone();
        }
        let mut scene = render::render(self.sheet(), self.edit().doc());
        if self.view.hide_drawings {
            scene.items.clear();
        }
        let scene = Arc::new(scene);
        self.view.scene = Some((serial, scene.clone()));
        scene
    }
    pub fn notify(&mut self, message: impl Into<String>) {
        self.notice = Some(Notice {
            message: message.into(),
            error: false,
            time: Instant::now(),
        });
    }
    pub fn warn(&mut self, message: impl ToString) {
        self.notice = Some(Notice {
            message: message.to_string(),
            error: true,
            time: Instant::now(),
        });
    }
    pub fn modal(&mut self, dialog: Dialog) {
        self.dialog = Some(dialog);
        self.first_focus = true;
    }
    pub fn remember(&mut self, action: Repeatable) {
        self.last = Some((action, self.selection.range().is_some()));
    }

    pub fn exec(&mut self, command: Command) -> bool {
        self.batch(vec![command])
    }
    pub fn batch(&mut self, ops: Vec<Command>) -> bool {
        if self.view.inline.is_some() && !self.commit_text() {
            return false;
        }
        let sheet = self.sheet().id;
        match self.ws.editor.apply(&ops) {
            Ok(()) => {
                self.notice = None;
                if ops
                    .iter()
                    .any(|op| !matches!(op, Command::SelectSheet { .. }))
                {
                    self.last = None;
                }
                self.reconcile(sheet);
                true
            }
            Err(e) if e.code == "confirmation_required" => {
                self.modal(Dialog::Confirm {
                    message: e.message,
                    ops,
                });
                false
            }
            Err(e) => {
                self.warn(e);
                false
            }
        }
    }
    pub fn confirm_pending(&mut self) {
        if let Some(Dialog::Confirm { mut ops, .. }) = self.dialog.take() {
            for op in &mut ops {
                confirm(op);
            }
            let is_cut = ops.iter().any(|op| matches!(op, Command::Cut { .. }));
            if is_cut && !self.cut_is_current() {
                return;
            }
            let addition = match ops.as_slice() {
                [
                    Command::PlacePart {
                        parent: Some(owner),
                        ..
                    }
                    | Command::PlacePartConnected { parent: owner, .. },
                ] => Some((*owner, self.sheet().shapes.len())),
                _ => None,
            };
            let before = self.sheet().order.len();
            if self.batch(ops) {
                if is_cut {
                    self.select_pasted_objects(before);
                    self.clip = None;
                }
                if let Some((owner, first)) = addition {
                    self.select_placed_part(first, Some(owner));
                    self.focus_selection();
                }
            }
        }
    }
    fn reconcile(&mut self, before: Id) {
        if self.sheet().id != before {
            let sheet = self.sheet().id;
            self.view.positions.insert(
                before,
                SheetPosition {
                    offset: self.view.offset,
                    selection: self.selection.clone(),
                    pivot: self.pivot,
                    cursor: self.cursor,
                    active: self.active,
                    header: self.header,
                    port: self.port,
                },
            );
            let doc = self.ws.editor.doc();
            self.view
                .positions
                .retain(|id, _| doc.sheet_index(*id).is_ok());
            self.cancel();
            self.view.map = None;
            self.view.hover = None;
            self.view.jump = None;
            self.view.visited_route = None;
            self.view.fit = false;
            self.view.fitted = None;
            if let Some(pos) = self.view.positions.remove(&sheet) {
                self.view.offset = pos.offset;
                self.selection = pos.selection;
                self.pivot = pos.pivot;
                self.cursor = pos.cursor;
                self.active = pos.active;
                self.header = pos.header;
                self.port = pos.port;
                if self.view.hide_drawings && !self.selection.ids().is_empty() {
                    self.cell(self.cursor, false);
                }
            } else {
                self.cell(pt(0, 0), false);
                self.view.offset = Vec2::ZERO;
            }
            self.lib.find.clear();
            self.lib.expanded.clear();
            self.lib.revealed = None;
            self.lib.query.clear();
            self.lib.replacing = false;
            self.lib.focus_search = false;
            if self.lib.panel != Panel::Objects {
                self.lib.panel = Panel::Parts;
            }
            self.request_paste = false;
            self.show_format = false;
            self.view.inspect_cells = false;
        }
        if let Selection::Objects { ids } = &mut self.selection {
            let s = self.ws.editor.sheet();
            ids.retain(|id| s.order.contains(id));
            if ids.len() != 1
                || self
                    .port
                    .is_some_and(|p| s.shape(ids[0]).and_then(|s| s.port(p)).is_err())
            {
                self.port = None;
            }
            if ids.is_empty() && !self.view.object_select {
                self.cell(self.cursor, false);
            }
        } else if let Some(r) = self.selection.range()
            && let Some(m) = self.sheet().merged(r.origin())
            && m.encloses(r)
        {
            self.selection = Selection::cells(m);
        }
        if self.lib.style.is_some() && self.wire_definition().is_none() {
            self.cancel();
        }
    }
    pub fn history(&mut self, redo: bool) {
        if !self.commit_text() {
            return;
        }
        // Preserve the active selection or wiring tool, not a half-finished drag.
        if self.view.object_select || self.active_wiring().is_some() || self.manual_wire() {
            self.reset_pointer();
        } else {
            self.cancel();
        }
        let before = self.sheet().id;
        let changed = if redo {
            self.ws.editor.redo()
        } else {
            self.ws.editor.undo()
        };
        if changed {
            self.reconcile(before);
            self.notice = None;
        }
    }
    pub(super) fn reset_pointer(&mut self) {
        let _ = self.ws.editor.preview_wire(None);
        self.view.wire_scene = None;
        self.view.drag = None;
        self.view.wire = None;
        self.view.primary.start = None;
    }
    pub fn cancel(&mut self) {
        self.reset_pointer();
        self.view.object_select = false;
        if self.no_selection() {
            self.cell(self.active, false);
        }
        self.view.inline = None;
        self.lib.set_wire(None, WireSettings::default());
        self.lib.wire_options = false;
        self.extending = false;
        self.end_mode = false;
        self.view.drop = None;
        self.view.preview = None;
        self.tool = Tool::Select;
    }
    pub fn toggle_drawings(&mut self) {
        if !self.commit_text() {
            return;
        }
        self.cancel();
        if !self.selection.ids().is_empty() {
            self.cell(self.active, false);
        }
        self.view.hide_drawings = !self.view.hide_drawings;
        self.view.scene = None;
    }
    pub fn switch_mode(&mut self, ctx: &Context, mode: Mode) {
        if self.prefs.mode == mode || properties::forms::composing(ctx) || !self.commit_text() {
            return;
        }
        self.cancel();
        self.prefs.mode = mode;
        self.view.inspect_cells = false;
        self.lib = Library {
            templates: self.lib.templates,
            ..Default::default()
        };
        self.focus = Focus::Canvas;
        self.focus_next = false;
        ctx.memory_mut(|m| m.stop_text_input());
    }
    pub fn use_tool(&mut self, t: Tool) {
        if !self.commit_text() {
            return;
        }
        self.cancel();
        if self.view.hide_drawings && t != Tool::Select {
            self.toggle_drawings();
        }
        self.tool = t;
    }
    pub fn selection_tool(&mut self, objects: bool) {
        if !self.commit_text() {
            return;
        }
        self.cancel();
        self.view.object_select = objects;
        if objects && self.selection.range().is_some() {
            self.objects(Vec::new(), None);
        } else if !objects && self.selection.range().is_none() {
            self.cell(self.active, false);
        }
    }
    // An empty object marquee must never fall through to a cell command.
    pub fn no_selection(&self) -> bool {
        matches!(&self.selection, Selection::Objects { ids } if ids.is_empty())
    }
    pub fn marquee_requested(&self) -> bool {
        self.tool == Tool::Select
            && (self.view.object_select
                || self
                    .view
                    .primary
                    .start
                    .as_ref()
                    .is_some_and(|press| press.alt))
    }
    pub fn cell(&mut self, at: Point, extend: bool) {
        if !at.cell() {
            return;
        }
        self.view.object_select = false;
        self.cursor = at;
        self.header = None;
        self.port = None;
        if !extend {
            self.pivot = at;
        }
        self.active = self.sheet().cell_rect(self.pivot).origin();
        self.selection = Selection::cells(
            self.sheet()
                .cell_rect(self.pivot)
                .union(self.sheet().cell_rect(at)),
        );
    }
    pub fn objects(&mut self, ids: Vec<Id>, port: Option<Id>) {
        self.extending = false;
        if ids.is_empty()
            && !self.view.object_select
            && !matches!(self.view.drag, Some(canvas::Gesture::Marquee(_)))
        {
            self.cell(self.cursor, false);
            return;
        }
        if self.view.hide_drawings && !ids.is_empty() {
            self.view.hide_drawings = false;
            self.view.scene = None;
        }
        self.port = if ids.len() == 1 { port } else { None };
        self.view.inspect_cells = false;
        self.header = None;
        self.selection = Selection::objects(ids);
    }
    pub fn select_object(&mut self, id: Id, port: Option<Id>, add: bool) {
        let members = self.sheet().expand_groups(&[id]);
        if add {
            let selected = self.selection.ids();
            let mut ids = selected.to_vec();
            if selected.contains(&id) {
                ids.retain(|i| !members.contains(i));
            } else {
                // A marquee may already contain part of this group.
                ids.extend(members.into_iter().filter(|i| !selected.contains(i)));
            }
            self.objects(ids, None)
        } else {
            self.objects(members, port)
        }
    }
    pub fn single(&self) -> Option<Id> {
        if let [id] = self.selection.ids() {
            Some(*id)
        } else {
            None
        }
    }
    pub fn target(&self) -> Option<Target> {
        if let Some(r) = self.selection.range() {
            Some(Target::Cell(if r.contains(self.active) {
                self.active
            } else {
                r.origin()
            }))
        } else {
            let id = self.single()?;
            Some(
                self.port
                    .map_or(Target::Object(id), |p| Target::Port(id, p)),
            )
        }
    }
    pub fn label(&self, t: Target) -> Option<String> {
        let sheet = self.sheet();
        Some(match t {
            Target::Cell(at) => sheet.cell(at).map(|c| c.text.clone()).unwrap_or_default(),
            Target::Object(id) => sheet
                .shape(id)
                .map(|x| x.name.clone())
                .or_else(|_| sheet.link(id).map(|x| x.name.clone()))
                .or_else(|_| sheet.cable(id).map(|x| x.name.clone()))
                .ok()?,
            Target::Port(id, p) => sheet.shape(id).ok()?.port(p).ok()?.name.clone(),
        })
    }
    #[cfg(any(test, feature = "ui-test"))]
    pub fn set_text(&mut self, text: String) -> bool {
        self.target().is_some_and(|t| self.set_label(t, text))
    }
    pub fn set_label(&mut self, t: Target, text: String) -> bool {
        let sheet = self.sheet();
        let op = match t {
            Target::Cell(at) => Command::SetCell { at, text },
            Target::Object(id) => {
                if let Ok(s) = sheet.shape(id) {
                    let mut shape = s.clone();
                    shape.name = text;
                    Command::UpdateShape { shape }
                } else if let Ok(l) = sheet.link(id) {
                    let mut link = l.clone();
                    link.name = text;
                    Command::UpdateLink { link }
                } else if let Ok(b) = sheet.cable(id) {
                    let mut cable = b.clone();
                    cable.name = text;
                    Command::UpdateBreakout {
                        cable,
                        confirm: false,
                    }
                } else {
                    return false;
                }
            }
            Target::Port(id, p) => {
                let Ok(s) = sheet.shape(id) else { return false };
                let mut ports = s.ports.clone();
                let Some(port) = ports.iter_mut().find(|x| x.id == p) else {
                    return false;
                };
                port.name = text;
                Command::SetPorts {
                    shape: id,
                    ports,
                    confirm: false,
                }
            }
        };
        self.exec(op)
    }
}
pub(super) fn confirm(op: &mut Command) {
    use Command::*;
    match op {
        SetPorts { confirm, .. }
        | UpdateBreakout { confirm, .. }
        | UpdatePreset { confirm, .. }
        | Delete { confirm, .. }
        | DeleteSheet { confirm, .. }
        | Space { confirm, .. }
        | Merge { confirm, .. }
        | Cut { confirm, .. } => *confirm = true,
        _ => {}
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PasteKind {
    All,
    Text,
    Formats,
}
