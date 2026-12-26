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
pub(super) fn colors(ui: &mut Ui, base: &str, transparent: bool) -> Option<String> {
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
    ui.horizontal(|ui| {
        if transparent && ui.button("なし").clicked() {
            choice = Some("none".into());
        }
        let mut current = rgb(base);
        if ui.color_edit_button_srgba(&mut current).changed() {
            choice = Some(hex(current));
        }
        ui.label(subtle("その他の色"));
    });
    choice
}
impl App {
    pub fn stroke_only(&self) -> bool {
        let ids = self.selection.ids();
        !ids.is_empty()
            && ids.iter().all(|id| {
                self.sheet()
                    .shape(*id)
                    .ok()
                    .is_none_or(|s| s.is_lan_line() || matches!(s.kind, Kind::Line | Kind::Arrow))
            })
    }
    pub fn paint_buttons(&mut self, ui: &mut Ui) {
        self.paint_button(ui, 0);
        if !self.stroke_only() {
            self.paint_button(ui, 1);
        }
        if self.selection.range().is_none() {
            self.paint_button(ui, 2);
        }
    }
    fn paint_button(&mut self, ui: &mut Ui, n: u8) {
        let style = self.current_style();
        let (mark, name, base) = match n {
            0 => (
                Mark::Text,
                "文字色",
                style.color.as_deref().unwrap_or(render::INK),
            ),
            1 => (
                Mark::Fill,
                "塗りつぶし",
                style.fill.as_deref().unwrap_or("#FFFFFF"),
            ),
            _ => (
                Mark::Stroke,
                "線の色",
                style.stroke.as_deref().unwrap_or(render::EDGE),
            ),
        };
        let r = button(ui, mark, "", name, false);
        ui.painter().hline(
            r.rect.shrink(6.).x_range(),
            r.rect.bottom() - 3.,
            (2.5, rgb(base)),
        );
        eg::Popup::menu(&r).show(|ui| {
            ui.label(emphasis(name));
            if let Some(selected) = colors(ui, base, n != 0) {
                let mut patch = Style::default();
                match n {
                    0 => patch.color = Some(selected),
                    1 => patch.fill = Some(selected),
                    _ => patch.stroke = Some(selected),
                }
                self.format(patch);
                ui.close();
            }
        });
    }
    pub fn border_menu(&mut self, ui: &mut Ui) {
        ui.set_width(212.);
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
        let style = self.current_style();
        let color = style
            .stroke
            .as_deref()
            .filter(|c| *c != "none")
            .unwrap_or(render::BORDER);
        if let Some(stroke) = properties::forms::color_field(ui, "罫線の色", color, false) {
            self.format(Style {
                stroke: Some(stroke),
                ..Default::default()
            });
        }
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
    pub(super) fn can_bundle_trunk(&self, ids: &[Id]) -> bool {
        let sheet = self.sheet();
        ids.len() >= 2
            && ids.iter().all(|id| {
                sheet.link(*id).is_ok_and(|l| {
                    l.relation == Relation::Network
                        && !l.is_trunk()
                        && !properties::links::rough_flow(self.prefs.mode, l)
                }) && sheet.trunk_for(*id).is_none()
            })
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
        if kind == Kind::Trunk {
            let shape = Shape::automatic_bundle(kind, name, members);
            let id = shape.id;
            if self.exec(Command::AddShape { shape }) {
                self.objects(vec![id], None);
            }
        } else {
            self.modal(Dialog::Bundle(kind, members, name));
        }
    }
    pub fn context_menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(185.);
        let ids = self.selection.ids().to_vec();
        let is_cells = ids.is_empty();
        if self.target().is_some() && menu(ui, "文字を編集", "F2") {
            self.begin_text(None);
        }
        if menu(ui, "切り取り", "Ctrl+X") {
            self.copy(ui.ctx(), true);
        }
        if menu(ui, "コピー", "Ctrl+C") {
            self.copy(ui.ctx(), false);
        }
        if menu(ui, "貼り付け", "Ctrl+V") {
            self.request_clipboard(ui.ctx(), false);
        }
        if is_cells && menu(ui, "文字のみ貼り付け", "Ctrl+Shift+V") {
            self.request_clipboard(ui.ctx(), true);
        }
        if menu(ui, "形式を選択して貼り付け…", "Ctrl+Alt+V") {
            self.modal(Dialog::Paste(PasteKind::All));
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
            ui.menu_button("罫線", |ui| self.border_menu(ui));
        } else {
            if let Some(id) = self.single() {
                let kind = self.sheet().shape(id).ok().map(|s| s.kind);
                if self
                    .sheet()
                    .shape(id)
                    .is_ok_and(|s| s.kind == Kind::Device && s.logical_role.is_none())
                    && menu(ui, "ポートを追加…", "")
                {
                    self.modal(Dialog::Ports(id, vec![PortRow::default()]));
                }
                if kind == Some(Kind::Legend) && menu(ui, "凡例を編集…", "") {
                    self.legend_dialog(Some(id), false);
                }
                if kind == Some(Kind::Trunk) && menu(ui, "トランクを解除", "") {
                    self.exec(Command::Delete {
                        ids: vec![id],
                        confirm: false,
                    });
                }
                if let Ok(link) = self.sheet().link(id).cloned() {
                    let grouped = self.sheet().trunk_for(id).is_some();
                    let attrs = self.edit().doc().attributes(link.preset, &link.attrs);
                    if !grouped
                        && !properties::links::rough_flow(self.prefs.mode, &link)
                        && properties::links::trunk_shortcut(&link, &attrs)
                        && menu(ui, "トランクを設定…", "")
                    {
                        self.modal(Dialog::Trunk(id, link.trunk.clone(), link.show_trunk_vlans));
                    }
                    if !grouped
                        && link.relation != Relation::Storage
                        && menu(ui, "ストレージ利用に変更", "")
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
            if self.can_bundle_trunk(&ids) {
                if menu(ui, "トランクにまとめる", "") {
                    self.bundle(Kind::Trunk);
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
            let locked = ids.iter().any(|id| self.sheet().locked(*id));
            if menu(
                ui,
                if locked {
                    "ロックを解除"
                } else {
                    "ロック"
                },
                "",
            ) {
                self.exec(Command::SetLocked {
                    ids,
                    value: !locked,
                });
            }
        }
        if self.stroke_only() {
            if menu(ui, "線の書式…", "Ctrl+1") {
                self.open_inspector();
                self.show_format = true;
            }
        } else {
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
                ui.horizontal(|ui| self.paint_buttons(ui));
            });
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
    }
}
