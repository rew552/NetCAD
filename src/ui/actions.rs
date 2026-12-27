use super::*;
pub(super) fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::AutoShape => "基本図形",
        Kind::Rectangle => "矩形",
        Kind::RoundRect => "角丸矩形",
        Kind::Ellipse => "楕円",
        Kind::Arrow => "矢印",
        Kind::Line => "線",
        Kind::Text => "テキスト",
        Kind::Region => "領域",
        Kind::Device => "機器",
        Kind::Icon => "アイコン",
        Kind::Segment => "LAN",
        Kind::Lag => "LAG",
        Kind::Trunk => "トランク枠",
        Kind::Team => "チーミング",
        Kind::Legend => "凡例",
    }
}
pub(super) fn shape_name(s: &Shape) -> &'static str {
    match s.logical_role {
        Some(LogicalRole::Interface) => "論理 IF",
        Some(LogicalRole::Vrf) => "VRF",
        None => s
            .auto_shape
            .map_or_else(|| kind_name(s.kind), AutoShape::name),
    }
}
pub(super) fn side_name(side: Side) -> &'static str {
    match side {
        Side::Top => "上",
        Side::Bottom => "下",
        Side::Left => "左",
        Side::Right => "右",
    }
}

/// Intersections are named after the cell whose top-left corner they mark.
/// The outermost grid lines do not have another column or row beyond them.
pub(super) fn grid_address(at: Point) -> String {
    let suffix = match (at.x == COLS, at.y == ROWS) {
        (false, false) => return cell_name(at),
        (true, false) => " 右上",
        (false, true) => " 左下",
        (true, true) => " 右下",
    };
    cell_name(pt(at.x.min(COLS - 1), at.y.min(ROWS - 1))) + suffix
}

// One grid interval has a 1x1 selection box in either direction.
pub(super) fn vertical_lan(at: Point, to: Option<Point>) -> bool {
    to.is_some_and(|p| p.y.abs_diff(at.y) > p.x.abs_diff(at.x))
}

pub(super) fn bounds(tool: Tool, at: Point, to: Option<Point>) -> Rect {
    if let Some(end) = to
        && end != at
    {
        if tool == Tool::Draw(Kind::Segment) {
            return if vertical_lan(at, to) {
                rect(at.x, at.y.min(end.y), 1, (end.y - at.y).abs())
            } else {
                rect(at.x.min(end.x), at.y, (end.x - at.x).abs(), 1)
            };
        }
        return rect(
            at.x.min(end.x),
            at.y.min(end.y),
            (at.x - end.x).abs().max(1),
            (at.y - end.y).abs().max(1),
        );
    }
    // A fixed-width drop should leave the centre of each long edge on the
    // grid. The explicit drag above always wins, including odd widths.
    let (w, h) = match tool {
        Tool::Draw(Kind::Device) => (6, 2),
        Tool::Draw(Kind::Region) => (12, 8),
        Tool::Draw(Kind::Trunk) => (6, 2),
        Tool::Draw(Kind::Segment) => (18, 1),
        Tool::Draw(Kind::Legend) => (1, 1),
        Tool::Draw(Kind::Text) => (4, 1),
        Tool::Asset(_) => (4, 4),
        Tool::AutoShape(shape) => match shape {
            AutoShape::LeftBrace
            | AutoShape::RightBrace
            | AutoShape::LeftBracket
            | AutoShape::RightBracket => (2, 5),
            AutoShape::UpArrow | AutoShape::DownArrow | AutoShape::UpDownArrow => (4, 5),
            _ if matches!(
                shape.group(),
                "数式記号" | "ボタンと目印" | "記号とイラスト"
            ) =>
            {
                (4, 4)
            }
            _ if shape.group() == "吹き出し" => (8, 4),
            _ if shape.office().starts_with("star") => (4, 4),
            _ => (6, 3),
        },
        _ => (6, 3),
    };
    rect(at.x, at.y, w, h)
}
impl App {
    pub fn planned_legend(&self, at: Point, to: Option<Point>) -> Shape {
        let r = bounds(Tool::Draw(Kind::Legend), at, to);
        let mut shape = Shape::new(Kind::Legend, "凡例", r);
        shape.entries = self.lib.legend.clone();
        shape.vertical = self.lib.horizontal;
        let min = self.edit().doc().legend_size(&shape);
        shape.bounds.w = shape.bounds.w.max(min.x);
        shape.bounds.h = shape.bounds.h.max(min.y);
        shape
    }
    pub fn place(&mut self, tool: Tool, at: Point, to: Option<Point>) {
        if let Tool::Part(id) = tool {
            self.place_part(id, at, None);
            return;
        }
        let r = bounds(tool, at, to);
        let drawing = match tool {
            Tool::Draw(kind) => kind,
            Tool::AutoShape(_) => Kind::AutoShape,
            Tool::Asset(_) => Kind::Icon,
            Tool::Cable => {
                let config = &self.lib.cable;
                match Breakout::new(at, config.side, config.count, &config.from, &config.to) {
                    Ok(mut cable) => {
                        let id = cable.id;
                        if !config.medium.is_empty() {
                            cable.attrs.insert("medium".into(), config.medium.clone());
                        }
                        if self.exec(Command::AddBreakout { cable }) {
                            self.objects(vec![id], None);
                            self.use_tool(Tool::Select);
                        }
                    }
                    Err(e) => self.warn(e),
                }
                return;
            }
            _ => return,
        };
        let label = match drawing {
            Kind::Device | Kind::Region | Kind::Legend => kind_name(drawing),
            Kind::Trunk => "トランク",
            _ => "",
        };
        let mut shape = Shape::new(drawing, label, r);
        match tool {
            Tool::Asset(id) => shape.asset = Some(id),
            Tool::AutoShape(preset) => shape.auto_shape = Some(preset),
            Tool::Draw(Kind::Segment) => {
                shape.thin = true;
                shape.vertical = vertical_lan(at, to);
                shape.show_details = true;
                let preset = self
                    .wire_definition()
                    .filter(|p| p.category == Category::Network);
                if preset.is_some() || self.manual_network() {
                    shape.preset = preset.map(|p| p.id);
                    shape.attrs.clone_from(&self.lib.wire.fields);
                    shape.style.stroke.clone_from(&self.lib.wire.style.stroke);
                    shape.style.dashed = self.lib.wire.style.dashed;
                }
            }
            Tool::Draw(Kind::Line | Kind::Arrow) => {
                if let Some(b) = to.filter(|b| *b != at) {
                    shape.set_line(at, b);
                } else {
                    shape.line_direction = Some(LineDirection::UpRight);
                }
            }
            Tool::Draw(Kind::Legend) => {
                shape = self.planned_legend(at, to);
            }
            _ => {}
        }
        let id = shape.id;
        if self.exec(Command::AddShape { shape }) {
            self.objects(vec![id], None);
            self.use_tool(Tool::Select);
            if drawing == Kind::Text {
                self.begin_text(None);
            }
        }
    }
    pub fn begin_text(&mut self, start: Option<String>) {
        let Some(target) = self.target() else { return };
        let Some(label) = self.label(target) else {
            return;
        };
        self.view.inline = Some(Inline {
            target,
            text: start.unwrap_or(label),
            initial: true,
            composing: false,
        });
    }
    pub fn commit_text(&mut self) -> bool {
        if self.view.inline.as_ref().is_some_and(|e| e.composing) {
            self.warn("日本語の変換を確定または取り消してください");
            return false;
        }
        let Some(mut input) = self.view.inline.take() else {
            return true;
        };
        if self.set_label(input.target, input.text.clone()) {
            true
        } else {
            input.initial = true;
            self.view.inline = Some(input);
            false
        }
    }
    // Search can start a wire of another type without changing the tab.
    // Only the active tab's tools may edit the next wire's properties.
    pub fn tab_wire_active(&self) -> bool {
        matches!(self.tool, Tool::Link(_))
            && match self.active_wiring().map(|p| p.category) {
                Some(Category::Network) => self.prefs.mode == Mode::Logical,
                Some(Category::Physical) => self.prefs.mode == Mode::Physical,
                _ if self.manual_wire() => {
                    self.lib.wire.physical && self.prefs.mode == Mode::Physical
                        || !self.lib.wire.physical && self.prefs.mode == Mode::Logical
                }
                _ => true,
            }
    }
    pub fn select_tab_tool(&mut self, tool: Tool) {
        if matches!(self.prefs.mode, Mode::Logical | Mode::Physical)
            && (matches!(tool, Tool::Link(_)) && self.tab_wire_active()
                || tool == Tool::Draw(Kind::Segment) && self.tool == tool)
        {
            self.use_tool(Tool::Select);
            return;
        }
        if matches!((tool, self.tool), (Tool::Link(_), Tool::Link(_))) {
            if !self.tab_wire_active() {
                self.start_connection(None);
            }
        } else if !(tool == Tool::Draw(Kind::Segment) && self.tool == tool) {
            self.select_drawing_tool(tool);
        }
        if self.view.inline.is_none()
            && self.tool == tool
            && matches!(self.prefs.mode, Mode::Physical | Mode::Logical)
        {
            self.lib.wire_options = self.lib.style.is_none() || self.lib.wire_options;
        }
    }

    // The toolbar and palette change how a network is drawn, not its VLAN.
    pub fn select_drawing_tool(&mut self, tool: Tool) {
        if matches!((self.tool, tool), (Tool::Link(_), Tool::Link(_))) {
            if self.commit_text() {
                self.tool = tool;
            }
            return;
        }
        let logical = |t| matches!(t, Tool::Link(_) | Tool::Draw(Kind::Segment));
        if self.prefs.mode == Mode::Logical
            && logical(self.tool)
            && logical(tool)
            && self
                .wire_definition()
                .is_none_or(|p| p.category == Category::Network)
        {
            let id = self.lib.style;
            let settings = self.lib.wire.clone();
            let options = self.lib.wire_options;
            self.use_tool(tool);
            if self.tool == tool && self.view.inline.is_none() {
                self.lib.style = id;
                self.lib.wire = settings;
                self.lib.wire_options = options;
            }
        } else {
            self.use_tool(tool);
        }
    }

    pub fn start_connection(&mut self, id: impl Into<Option<Id>>) {
        let mode = match self.tool {
            Tool::Link(mode) => mode,
            _ => PathMode::Orthogonal,
        };
        self.use_tool(Tool::Link(mode));
        if self.view.inline.is_none() && matches!(self.tool, Tool::Link(_)) {
            self.lib.style = id.into();
        }
    }
    // Sheet-only combinations have no definition ID, even when a definition
    // elsewhere happens to have the same name.
    pub fn manual_network(&self) -> bool {
        self.manual_wire() && !self.lib.wire.physical
    }
    pub fn manual_wire(&self) -> bool {
        self.lib.style.is_none()
            && (!self.lib.wire.fields.is_empty()
                || self.lib.wire.style.stroke.is_some()
                || self.lib.wire.style.width.is_some()
                || self.lib.wire.style.dashed.is_some())
    }
    pub fn wire_definition(&self) -> Option<&Preset> {
        self.lib
            .style
            .and_then(|id| self.edit().doc().preset(id).ok())
            .filter(|p| !p.hidden && p.category != Category::Format)
    }
    pub fn active_wiring(&self) -> Option<&Preset> {
        match self.tool {
            Tool::Link(_) => self.wire_definition(),
            _ => None,
        }
    }
    pub fn connect(&mut self, a: Endpoint, b: Endpoint, mode: PathMode) {
        let link = self.proposed_link(a, b, mode);
        self.add_connection(link);
    }
    pub(super) fn lan_endpoint(&self, end: &Endpoint) -> bool {
        end.owner().is_some_and(|id| {
            self.sheet()
                .shape(id)
                .is_ok_and(|s| s.kind == Kind::Segment)
        })
    }
    pub fn proposed_link(&self, a: Endpoint, b: Endpoint, mode: PathMode) -> Link {
        let preset = self.active_wiring();
        let segment = self.lan_endpoint(&a) || self.lan_endpoint(&b);
        let relation = match preset.map(|p| p.category) {
            Some(Category::Network) => Relation::Network,
            Some(Category::Physical) => Relation::Physical,
            _ if self.manual_wire() && self.lib.wire.physical => Relation::Physical,
            _ if segment || self.manual_network() => Relation::Network,
            _ if matches!(self.prefs.mode, Mode::Logical | Mode::Rough) => Relation::Network,
            _ => Relation::Physical,
        };
        self.make_link(a, b, mode, relation, preset.map(|p| p.id))
    }
    pub fn connect_as(&mut self, a: Endpoint, b: Endpoint, mode: PathMode, relation: Relation) {
        self.add_connection(self.make_link(a, b, mode, relation, None));
    }
    fn make_link(
        &self,
        a: Endpoint,
        b: Endpoint,
        mode: PathMode,
        relation: Relation,
        preset: Option<Id>,
    ) -> Link {
        let mut link = Link::new(a, b);
        if let Some((Command::AddLink { link: next }, _)) = self.edit().wire_preview() {
            link.id = next.id;
        }
        link.relation = relation;
        link.mode = mode;
        link.preset = preset;
        if preset == self.lib.style
            && (preset.is_some()
                || (relation == Relation::Network && !self.lib.wire.physical)
                || (relation == Relation::Physical && self.lib.wire.physical))
        {
            link.attrs.clone_from(&self.lib.wire.fields);
            link.style.clone_from(&self.lib.wire.style);
        }
        if self.prefs.mode == Mode::Rough && relation == Relation::Network && preset.is_none() {
            link.arrow = true;
            link.style.dashed = Some(false);
        }
        link
    }
    fn add_connection(&mut self, link: Link) {
        let (id, preset) = (link.id, link.preset);
        if self.exec(Command::AddLink { link }) {
            self.objects(vec![id], None);
            if preset.is_none() && !self.manual_wire() {
                self.use_tool(Tool::Select);
            }
            if self.sheet().link(id).is_ok_and(|l| l.route.unresolved) {
                self.warn("回避できない区間があります。折れ点をドラッグして調整できます");
            }
        }
    }
    pub fn move_selection(&mut self, delta: Point) {
        if delta == Point::default() || self.no_selection() {
            return;
        }
        let ids = self.selection.ids().to_vec();
        let serial = self.edit().serial();
        if self.exec(Command::Move { ids, delta }) {
            if serial == self.edit().serial()
                && let Some(id) = self.single()
                && let Ok(link) = self.sheet().link(id)
            {
                self.notify(if link.mode == PathMode::Straight {
                    "接続位置を保って移動できません。線の途中をドラッグすると曲げられます"
                } else {
                    "この方向には移動できません。端点をドラッグすると接続位置を変えられます"
                });
                return;
            }
            self.remember(Repeatable::Move(delta));
        }
    }
    pub fn remove(&mut self) {
        if self.no_selection() {
            return;
        }
        let op = if let Some(range) = self.selection.range() {
            Command::ClearCells {
                range,
                formats: false,
            }
        } else if let (Some(shape), Some(port)) = (self.single(), self.port) {
            let Ok(s) = self.sheet().shape(shape) else {
                return;
            };
            Command::SetPorts {
                shape,
                ports: s.ports.iter().filter(|p| p.id != port).cloned().collect(),
                confirm: false,
            }
        } else {
            Command::Delete {
                ids: self.selection.ids().to_vec(),
                confirm: false,
            }
        };
        self.exec(op);
    }
    pub fn format(&mut self, style: Style) {
        let op = if let Some(range) = self.selection.range() {
            Command::FormatCells {
                range,
                style: style.clone(),
            }
        } else {
            let mut ids = self.selection.ids().to_vec();
            if style.fill.is_some() {
                ids.retain(|&id| self.fill_target(id).is_some());
                if ids.is_empty() || self.port.is_some() {
                    return;
                }
            }
            Command::FormatObjects {
                ids,
                style: style.clone(),
            }
        };
        if self.exec(op) {
            self.remember(Repeatable::Format(style));
        }
    }
    pub fn current_style(&self) -> Style {
        let s = self.sheet();
        let d = self.edit().doc();
        if let Some(Target::Cell(at)) = self.target() {
            return s.cell(at).map(|c| c.style.clone()).unwrap_or_default();
        }
        if let Some(&id) = self.selection.ids().first() {
            if let Ok(x) = s.shape(id) {
                return x.display_style(d);
            }
            if let Ok(x) = s.link(id) {
                return x.display_style(d);
            }
            if let Ok(x) = s.cable(id) {
                return d.style(x.preset, &x.style);
            }
        }
        Style::default()
    }
    pub fn repeat(&mut self, action: Repeatable) {
        let ids = self.selection.ids().to_vec();
        let op = match &action {
            Repeatable::Format(s) => return self.format(s.clone()),
            Repeatable::Move(d) => return self.move_selection(*d),
            Repeatable::Arrange(a) => Command::Arrange { ids, action: *a },
            Repeatable::Preset(id) => Command::ApplyPreset { ids, preset: *id },
            Repeatable::Fill(axis) => {
                let Some(range) = self.selection.range() else {
                    return;
                };
                Command::Fill { range, axis: *axis }
            }
            Repeatable::Border(mode) => {
                let Some(range) = self.selection.range() else {
                    self.warn("セル範囲を選択してください");
                    return;
                };
                Command::Borders { range, mode: *mode }
            }
            Repeatable::Repeat(axis, count, gap, number) => Command::Repeat {
                selection: self.selection.clone(),
                axis: *axis,
                count: *count,
                gap: *gap,
                number: *number,
            },
        };
        if self.exec(op) {
            self.remember(action);
        }
    }
    pub fn merge(&mut self) {
        if let Some(range) = self.selection.range() {
            let op = if self.sheet().merges.contains(&range) {
                Command::Unmerge { range }
            } else {
                Command::Merge {
                    range,
                    confirm: false,
                }
            };
            self.exec(op);
        }
    }
    pub fn header(&mut self, axis: Axis, start: i32, end: i32) {
        self.view.object_select = false;
        let a = start.min(end);
        let n = start.abs_diff(end) as i32 + 1;
        let last = self.sheet().used_area().unwrap_or_default().end();
        let range = if axis == Axis::Row {
            rect(0, a, last.x.max(1), n)
        } else {
            rect(a, 0, n, last.y.max(1))
        };
        self.header = Some(axis);
        self.port = None;
        self.cursor = range.origin();
        self.active = self.cursor;
        self.pivot = self.cursor;
        self.selection = Selection::cells(range);
    }
    pub fn space(&mut self, axis: Axis, sign: i32) {
        let range = self
            .selection
            .range()
            .unwrap_or_else(|| self.sheet().cell_rect(self.cursor));
        let (at, count) = if axis == Axis::Column {
            (range.x, range.w)
        } else {
            (range.y, range.h)
        };
        self.modal(Dialog::Space(axis, at, sign * count));
    }
    pub fn sheet_step(&mut self, d: i32) {
        let i =
            (self.index() as i32 + d).clamp(0, self.edit().doc().sheets.len() as i32 - 1) as usize;
        let id = self.edit().doc().sheets[i].id;
        self.exec(Command::SelectSheet { id });
    }
    pub fn add_sheet(&mut self) {
        for n in 1.. {
            let name = format!("Sheet{n}");
            if !self
                .edit()
                .doc()
                .sheets
                .iter()
                .any(|s| s.name.eq_ignore_ascii_case(&name))
            {
                self.exec(Command::AddSheet { name });
                return;
            }
        }
    }
}
