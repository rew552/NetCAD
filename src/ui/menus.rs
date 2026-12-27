use super::*;
use widgets::*;
pub(super) const BORDERS: &[(Border, &str)] = &[
    (Border::All, "格子"),
    (Border::Outline, "外枠"),
    (Border::Inside, "内側"),
    (Border::Top, "上罫線"),
    (Border::Bottom, "下罫線"),
    (Border::Left, "左罫線"),
    (Border::Right, "右罫線"),
    (Border::ClearOutline, "外枠を解除"),
    (Border::None, "罫線なし"),
];
pub(super) const ARRANGE: &[(Layout, &str)] = &[
    (Layout::Left, "左揃え"),
    (Layout::CenterX, "左右中央揃え"),
    (Layout::Right, "右揃え"),
    (Layout::Top, "上揃え"),
    (Layout::CenterY, "上下中央揃え"),
    (Layout::Bottom, "下揃え"),
    (Layout::DistributeX, "左右に均等配置"),
    (Layout::DistributeY, "上下に均等配置"),
    (Layout::MirrorX, "左右対称"),
    (Layout::MirrorY, "上下対称"),
    (Layout::Front, "最前面へ"),
    (Layout::Forward, "前面へ"),
    (Layout::Backward, "背面へ"),
    (Layout::Back, "最背面へ"),
];
pub(super) fn color_menu(button: &eg::Response) -> eg::Popup<'_> {
    eg::Popup::menu(button).close_behavior(eg::PopupCloseBehavior::CloseOnClickOutside)
}

// Keep the picker in the same popup. Opening a second menu closes the palette.
// A draft only survives consecutive passes of this popup, never a dismissal.
fn color_draft(ui: &Ui) -> Option<Color> {
    let id = ui.id().with("custom-color");
    let pass = ui.ctx().cumulative_pass_nr();
    ui.data(|d| d.get_temp::<(u64, Color)>(id))
        .filter(|&(last, _)| last + 1 == pass)
        .map(|(_, color)| color)
}
fn keep_color(ui: &Ui, color: Color) {
    let id = ui.id().with("custom-color");
    let pass = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|d| d.insert_temp(id, (pass, color)));
}

pub(super) fn colors(ui: &mut Ui, base: &str, transparent: bool) -> Option<String> {
    if let Some(mut color) = color_draft(ui) {
        ui.spacing_mut().slider_width = 220.;
        eg::color_picker::color_picker_color32(ui, &mut color, eg::color_picker::Alpha::Opaque);
        let (apply, back) = ui
            .horizontal(|ui| {
                ui.label(hex(color));
                (primary(ui, "適用").clicked(), ui.button("戻る").clicked())
            })
            .inner;
        if !back && !apply {
            keep_color(ui, color);
        }
        return apply.then(|| hex(color));
    }
    let mut choice = None;
    ui.spacing_mut().item_spacing = vec2(4., 4.);
    for row in [
        [
            "#162D47", "#52677D", "#94A3B8", "#CBD5E1", "#E2E8F0", "#F1F5F9", "#FFFFFF",
        ],
        [
            "#2563EB", "#087D86", "#16803D", "#B46A0F", "#CC3737", "#A52464", "#7741BD",
        ],
        [
            "#B7D2FF", "#9DE4E2", "#BBE5CE", "#FDE4AE", "#FFCBC4", "#F7CFE3", "#D6C7FB",
        ],
        [
            "#EAF1FF", "#E2F5F6", "#EAF7EF", "#FFF6DF", "#FFF0EC", "#FFF0F7", "#F4F0FF",
        ],
    ] {
        ui.horizontal(|ui| {
            for v in row {
                let (r, response) = ui.allocate_exact_size(Vec2::splat(22.), eg::Sense::click());
                let stroke = if v == base || response.hovered() {
                    (1.5, INK)
                } else {
                    (1., LINE)
                };
                ui.painter()
                    .rect(r, 4., rgb(v), stroke, eg::StrokeKind::Inside);
                if response.on_hover_text(v).clicked() {
                    choice = Some(v.into());
                }
            }
        });
    }
    let color = if base == "none" {
        Color::WHITE
    } else {
        rgb(base)
    };
    let open = ui
        .horizontal(|ui| {
            if transparent && ui.button("なし").clicked() {
                choice = Some("none".into());
            }
            let swatch = ui.add(
                eg::Button::new("")
                    .min_size(vec2(28., 22.))
                    .fill(color)
                    .stroke((1., LINE)),
            );
            let other = ui.link("その他の色");
            swatch.clicked() || other.clicked()
        })
        .inner;
    if open {
        keep_color(ui, color);
    }
    choice
}
impl App {
    fn can_format_text(&self, id: Id) -> bool {
        self.sheet()
            .shape(id)
            .is_ok_and(|s| !s.is_lan_line() && !matches!(s.kind, Kind::Line | Kind::Arrow))
    }
    pub(super) fn font_enabled(&self) -> bool {
        self.tool == Tool::Select
            && !self.no_selection()
            && self.port.is_none()
            && self
                .selection
                .ids()
                .iter()
                .all(|&id| self.can_format_text(id))
    }
    pub fn stroke_only(&self) -> bool {
        let ids = self.selection.ids();
        !ids.is_empty() && ids.iter().all(|&id| !self.can_format_text(id))
    }
    pub(super) fn fill_target(&self, id: Id) -> Option<&Shape> {
        self.sheet().shape(id).ok().filter(|shape| {
            !shape.is_lan_line() && !matches!(shape.kind, Kind::Line | Kind::Arrow | Kind::Trunk)
        })
    }
    pub fn paint_buttons(&mut self, ui: &mut Ui) {
        let style = self.current_style();
        let text = style.color.as_deref().unwrap_or(render::INK);
        ui.add_enabled_ui(self.font_enabled(), |ui| {
            self.paint_button(ui, Mark::Text, "文字色", text, false);
        });
        self.fill_button(ui);
    }
    fn fill_button(&mut self, ui: &mut Ui) {
        // A group can start with a connector. Sample the first shape that can actually be filled.
        let fill = if self.selection.range().is_some() {
            self.current_style().fill
        } else if let Some(shape) = self
            .selection
            .ids()
            .iter()
            .find_map(|&id| self.fill_target(id))
        {
            shape.display_style(self.edit().doc()).fill
        } else {
            return;
        };
        self.paint_button(
            ui,
            Mark::Fill,
            "塗りつぶし",
            fill.as_deref().unwrap_or("none"),
            true,
        );
    }
    fn paint_button(&mut self, ui: &mut Ui, mark: Mark, name: &str, base: &str, fill: bool) {
        use eg::containers::menu::{MenuConfig, SubMenuButton, is_in_menu};
        let mut palette = |ui: &mut Ui| {
            if let Some(selected) = colors(ui, base, fill) {
                let mut patch = Style::default();
                if fill {
                    patch.fill = Some(selected);
                } else {
                    patch.color = Some(selected);
                }
                self.format(patch);
                ui.close();
            }
        };
        if is_in_menu(ui) {
            SubMenuButton::new(name)
                .config(
                    MenuConfig::default()
                        .close_behavior(eg::PopupCloseBehavior::CloseOnClickOutside),
                )
                .ui(ui, palette);
            return;
        }
        let r = button(ui, mark, "", name, false);
        let sample = r.rect.shrink(6.);
        let y = r.rect.bottom() - 3.;
        if base == "none" {
            ui.painter().hline(sample.x_range(), y, (2.5, LINE));
            ui.painter().line_segment(
                [
                    pos2(sample.center().x - 3., y + 1.),
                    pos2(sample.center().x + 3., y - 2.),
                ],
                (1., DANGER),
            );
        } else {
            ui.painter().hline(sample.x_range(), y, (2.5, rgb(base)));
        }
        color_menu(&r).show(|ui| {
            ui.label(emphasis(name));
            palette(ui);
        });
    }
    pub(super) fn border_popup(&mut self, button: &eg::Response) {
        color_menu(button).show(|ui| self.border_menu(ui));
    }
    fn border_menu(&mut self, ui: &mut Ui) {
        ui.set_width(212.);
        let style = self.current_style();
        let color = style
            .stroke
            .as_deref()
            .filter(|c| *c != "none")
            .unwrap_or(render::BORDER);
        let custom = color_draft(ui).is_some();
        if !custom {
            self.border_modes(ui, color);
        }
        if let Some(stroke) = colors(ui, color, false) {
            self.format(Style {
                stroke: Some(stroke),
                ..Default::default()
            });
        }
        if custom {
            return;
        }
        self.border_widths(ui, &style);
    }
    fn border_modes(&mut self, ui: &mut Ui, color: &str) {
        for &(mode, label) in BORDERS {
            if matches!(mode, Border::Top | Border::ClearOutline) {
                ui.separator();
            }
            if icon_menu(
                ui,
                Mark::Border(mode),
                label,
                match mode {
                    Border::Outline => "Ctrl+Shift+&",
                    Border::ClearOutline => "Ctrl+Shift+_",
                    _ => "",
                },
            ) {
                self.repeat(Repeatable::Border(mode));
            }
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(subtle("罫線の色"));
            if ui
                .selectable_label(color == render::BORDER, "自動")
                .clicked()
            {
                self.format(Style {
                    stroke: Some(render::BORDER.into()),
                    ..Default::default()
                });
            }
        });
    }
    fn border_widths(&mut self, ui: &mut Ui, style: &Style) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            for (title, width, dashed) in
                [("細線", 1, false), ("太線", 2, false), ("破線", 1, true)]
            {
                let on = style.dashed.unwrap_or(false) == dashed
                    && (dashed || style.width.unwrap_or(1).min(2) == width);
                if ui
                    .add_sized([67., 26.], eg::Button::selectable(on, title))
                    .clicked()
                {
                    self.format(Style {
                        width: Some(width),
                        dashed: Some(dashed),
                        ..Default::default()
                    });
                }
            }
        });
    }
    pub fn arrange_menu(&mut self, ui: &mut Ui) {
        let count = self
            .sheet()
            .alignment_targets(self.selection.ids())
            .map_or(0, |items| items.len());
        for &(op, name) in ARRANGE {
            match op {
                Layout::Front if count > 0 => {
                    ui.separator();
                }
                Layout::Front | Layout::Forward | Layout::Backward | Layout::Back => {}
                Layout::DistributeX | Layout::DistributeY if count < 3 => continue,
                _ if count < 2 => continue,
                _ => {}
            }
            if menu(ui, name, "") {
                self.repeat(Repeatable::Arrange(op));
            }
        }
    }
    pub fn legend_dialog(&mut self, id: Option<Id>, selected: bool) {
        let mut entries = vec![];
        let mut horizontal = false;
        if let Some(id) = id
            && let Ok(s) = self.sheet().shape(id)
        {
            entries = s.entries.clone();
            horizontal = s.vertical;
        }
        if id.is_none() || selected {
            let filter = if selected { self.selection.ids() } else { &[] };
            self.edit()
                .doc()
                .append_legend(&mut entries, self.sheet(), filter);
        }
        let current = entries.len();
        if id.is_some() || selected {
            self.edit()
                .doc()
                .append_legend(&mut entries, self.sheet(), &[]);
        }
        let mut draft = LegendDraft::new(id, entries, horizontal);
        for row in &mut draft.rows[current..] {
            row.included = false;
        }
        self.modal(Dialog::Legend(draft));
    }
    pub(super) fn can_frame_links(&self, ids: &[Id]) -> bool {
        ids.len() >= 2
            && ids.iter().all(|id| {
                self.sheet().link(*id).is_ok_and(|l| {
                    l.relation == Relation::Network
                        && !properties::links::rough_flow(self.prefs.mode, l)
                })
            })
    }

    // Only use the selected paths to suggest an initial rectangle. There is
    // no maximum gap or membership test, and no IDs are copied into the frame.
    fn frame_span(&self, vertical: bool) -> Option<(i32, Rect)> {
        let axes = |p: Point| if vertical { (p.x, p.y) } else { (p.y, p.x) };
        let (across, along) = if vertical { (COLS, ROWS) } else { (ROWS, COLS) };
        let (mut left, mut right, mut top, mut bottom) = (across, 0, 0, along);
        for &id in self.selection.ids() {
            let route = &self.sheet().link(id).ok()?.route;
            let (lane, start, end) = route
                .points
                .windows(2)
                .filter_map(|pair| {
                    let (x, a) = axes(pair[0]);
                    let (y, b) = axes(pair[1]);
                    (x == y && a != b).then_some((x, a.min(b), a.max(b)))
                })
                .max_by_key(|(_, start, end)| end - start)?;
            left = left.min(lane);
            right = right.max(lane);
            top = top.max(start);
            bottom = bottom.min(end);
        }
        if bottom <= top || left == right {
            return None;
        }
        let h = (bottom - top).min(2);
        let y = (top + bottom - h) / 2;
        let x = (left - 1).max(0);
        let w = (right + 1).min(across) - x;
        Some((
            bottom - top,
            if vertical {
                rect(x, y, w, h)
            } else {
                rect(y, x, h, w)
            },
        ))
    }
    pub(super) fn add_trunk_frame(&mut self) {
        let tool = Tool::Draw(Kind::Trunk);
        if let Some((_, area)) = [true, false]
            .into_iter()
            .filter_map(|axis| self.frame_span(axis))
            .max_by_key(|p| p.0)
        {
            self.place(tool, area.origin(), Some(area.end()));
        } else {
            self.select_drawing_tool(tool);
            self.notify("トランク枠を描く範囲をドラッグしてください");
        }
    }

    pub fn bundle(&mut self, kind: Kind) {
        let members = self
            .selection
            .ids()
            .iter()
            .copied()
            .filter(|id| self.sheet().link(*id).is_ok())
            .collect();
        let name = (1..)
            .map(|n| format!("{} {n}", actions::kind_name(kind)))
            .find(|name| !self.sheet().shapes.iter().any(|s| s.name == *name))
            .unwrap();
        self.modal(Dialog::Bundle(kind, members, name));
    }
    pub fn context_menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(185.);
        // Cell commands include both row and column actions. Preserve the
        // button targets and reduce only the gaps on shorter screens.
        if ui.ctx().content_rect().height() < 680. {
            ui.spacing_mut().item_spacing.y = 2.;
        }
        let ids = self.selection.ids().to_vec();
        let is_cells = self.selection.range().is_some();
        if self.target().is_some() && menu(ui, "文字を編集", "F2") {
            self.begin_text(None);
        }
        let mac = cfg!(target_os = "macos");
        if menu(ui, "切り取り", if mac { "⌘X" } else { "Ctrl+X" }) {
            self.copy(ui.ctx(), true);
        }
        if menu(ui, "コピー", if mac { "⌘C" } else { "Ctrl+C" }) {
            self.copy(ui.ctx(), false);
        }
        if menu(ui, "貼り付け", if mac { "⌘V" } else { "Ctrl+V" }) {
            self.request_clipboard(ui.ctx(), false);
        }
        if is_cells
            && menu(
                ui,
                "文字のみ貼り付け",
                if mac { "Shift+⌘V" } else { "Ctrl+Shift+V" },
            )
        {
            self.request_clipboard(ui.ctx(), true);
        }
        let shortcut = if mac { "Option+⌘V" } else { "Ctrl+Alt+V" };
        if menu(ui, "形式を選択して貼り付け…", shortcut) {
            self.choose_paste(ui.ctx(), None);
        }
        ui.separator();
        if is_cells {
            if menu(ui, "下方向へコピー", "Ctrl+D") {
                self.repeat(Repeatable::Fill(Axis::Row));
            }
            if menu(ui, "右方向へコピー", "Ctrl+R") {
                self.repeat(Repeatable::Fill(Axis::Column));
            }
            if menu(ui, "ジャンプ…", "Ctrl+G") {
                self.modal(Dialog::Goto(String::new()));
            }
            let axis = self.header.unwrap_or(Axis::Row);
            let row = axis == Axis::Row;
            if menu(
                ui,
                if row {
                    "行を挿入…"
                } else {
                    "列を挿入…"
                },
                "Ctrl++",
            ) {
                self.space(axis, 1);
            }
            if menu(
                ui,
                if row {
                    "行を削除…"
                } else {
                    "列を削除…"
                },
                "Ctrl+−",
            ) {
                self.space(axis, -1);
            }
            if self.header.is_none() {
                if menu(ui, "列を挿入…", "") {
                    self.space(Axis::Column, 1);
                }
                if menu(ui, "列を削除…", "") {
                    self.space(Axis::Column, -1);
                }
            }
            if menu(ui, "結合 / 解除", "") {
                self.merge();
            }
            use eg::containers::menu::{MenuConfig, SubMenuButton};
            SubMenuButton::new("罫線")
                .config(
                    MenuConfig::default()
                        .close_behavior(eg::PopupCloseBehavior::CloseOnClickOutside),
                )
                .ui(ui, |ui| self.border_menu(ui));
        } else {
            if let Some(id) = self.single() {
                let kind = self.sheet().shape(id).ok().map(|s| s.kind);
                if self
                    .sheet()
                    .shape(id)
                    .is_ok_and(|s| self.catalog.offers_ports(s))
                    && menu(ui, "ポートを追加…", "")
                {
                    self.modal(Dialog::Ports(id, vec![PortRow::default()]));
                }
                if kind == Some(Kind::Legend) && menu(ui, "凡例を編集…", "") {
                    self.legend_dialog(Some(id), false);
                }
                if let Ok(link) = self.sheet().link(id).cloned() {
                    let attrs = self.edit().doc().attributes(link.preset, &link.attrs);
                    if !properties::links::rough_flow(self.prefs.mode, &link)
                        && properties::links::trunk_shortcut(&link, &attrs)
                        && menu(ui, "トランクを設定…", "")
                    {
                        self.modal(Dialog::Trunk(id, link.trunk.clone(), link.show_trunk_vlans));
                    }
                    if link.relation != Relation::Storage && menu(ui, "ストレージ利用に変更", "")
                    {
                        properties::forms::AfterEdit::Relation(id, Relation::Storage).queue(ui);
                    }
                    for (mode, name) in [
                        (PathMode::Orthogonal, "自動配線に戻す"),
                        (PathMode::Straight, "直線に変更"),
                    ] {
                        if menu(ui, name, "") {
                            self.exec(Command::SetPath {
                                id,
                                mode,
                                via: vec![],
                            });
                        }
                    }
                }
            }
            if self.can_frame_links(&ids) {
                if menu(ui, "トランク枠を追加", "") {
                    self.add_trunk_frame();
                }
            } else if ids.len() >= 2
                && ids.iter().all(|id| {
                    self.sheet()
                        .link(*id)
                        .is_ok_and(|l| l.relation == Relation::Physical)
                })
            {
                if menu(ui, "LAG を作成…", "") {
                    self.bundle(Kind::Lag);
                }
                if menu(ui, "チーミングを作成…", "") {
                    self.bundle(Kind::Team);
                }
            }
            ui.menu_button("凡例に追加", |ui| {
                if menu(ui, "新しい凡例…", "") {
                    self.legend_dialog(None, true);
                }
                let doc = self.edit().snapshot();
                for legend in doc.sheets[self.index()]
                    .shapes
                    .iter()
                    .filter(|x| x.kind == Kind::Legend)
                {
                    if menu(ui, &legend.name, &cell_name(legend.bounds.origin())) {
                        self.legend_dialog(Some(legend.id), true);
                    }
                }
            });
            if ids
                .iter()
                .any(|id| self.sheet().shape(*id).is_ok_and(|s| !s.kind.is_bundle()))
                && menu(ui, "マイ部品に保存", "")
            {
                self.register_selection();
            }
            ui.menu_button("配置・重なり順", |ui| self.arrange_menu(ui));
            if ids.len() > 1 {
                if menu(ui, "グループ化", "Ctrl+G") {
                    self.exec(Command::GroupObjects { ids: ids.clone() });
                }
                if menu(ui, "グループ解除", "Ctrl+Shift+G") {
                    self.exec(Command::Ungroup { ids: ids.clone() });
                }
            }
        }
        if self.stroke_only() {
            if menu(ui, "線の書式…", "Ctrl+1") {
                self.open_inspector();
                self.show_format = true;
            }
        } else if self.font_enabled() {
            ui.menu_button("文字の書式", |ui| {
                for (k, v) in [
                    (eg::Key::B, "太字"),
                    (eg::Key::I, "斜体"),
                    (eg::Key::U, "下線"),
                ] {
                    if menu(ui, v, "") {
                        self.font_toggle(k);
                    }
                }
                self.paint_buttons(ui);
            });
        } else if self.tool == Tool::Select && self.port.is_none() {
            self.fill_button(ui);
        }
        if menu(
            ui,
            "プロパティ",
            if self.stroke_only() { "" } else { "Ctrl+1" },
        ) {
            self.open_inspector();
        }
        ui.separator();
        if menu(
            ui,
            if is_cells {
                "文字を消去"
            } else {
                "削除"
            },
            "Delete",
        ) {
            self.remove();
        }
        if let Some(range) = self.selection.range()
            && menu(ui, "文字と書式を消去", "")
        {
            self.exec(Command::ClearCells {
                range,
                formats: true,
            });
        }
    }
}
