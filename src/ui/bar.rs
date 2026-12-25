use super::*;
use actions::shape_name;
use properties::forms::AfterEdit;
use widgets::*;

fn image_exports(ui: &mut Ui) {
    for (label, ext) in [("PNG を出力…", "png"), ("SVG を出力…", "svg")] {
        if menu(ui, label, "") {
            AfterEdit::Export(ext).queue(ui);
        }
    }
}

impl App {
    fn document_menu(&mut self, ui: &mut Ui, compact: bool) {
        // Opening the example preview must not commit or discard an edit.
        // Suspending an active IME would lose its eventual Commit event.
        let composing = self.view.inline.as_ref().is_some_and(|e| e.composing)
            || properties::forms::composing(ui.ctx());
        let response = if compact {
            ui.add_sized([66., 30.], eg::Button::new("文書操作"))
        } else {
            button(
                ui,
                Mark::Menu,
                "文書操作",
                "別名保存・作例・復旧・終了",
                false,
            )
        };
        let popup = eg::Popup::menu(&response).show(|ui| {
            ui.set_min_width(200.);
            if menu(ui, "名前を付けて保存…", "F12") {
                AfterEdit::Save(true).queue(ui);
            }
            if menu(ui, "作例を見る", "") {
                if composing {
                    self.warn("日本語の変換を確定または取り消してください");
                } else {
                    self.show_examples();
                }
            }
            if ui
                .add_enabled(
                    !self.local.available.is_empty(),
                    eg::Button::new("自動復旧データ…"),
                )
                .on_disabled_hover_text("復旧できる図面はありません")
                .clicked()
            {
                ui.close();
                AfterEdit::Recovery.queue(ui);
            }
            if compact {
                ui.separator();
                image_exports(ui);
            }
            ui.separator();
            if menu(ui, "終了", "Ctrl+W / ⌘Q") {
                AfterEdit::Request(Next::Quit).queue(ui);
            }
        });
        let hold = !composing
            && (popup.is_some()
                || response.is_pointer_button_down_on()
                || matches!(self.dialog, Some(Dialog::Examples(_))));
        ui.ctx()
            .data_mut(|data| data.insert_temp(eg::Id::new("hold-editor"), hold));
    }

    pub fn header_bar(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        let wide = width >= 1400.;
        let compact = width < 1055.;
        let file_icons = width >= 1150.;
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = if wide { 5. } else { 2. };
            ui.add_space(9.);
            let (r, _) = ui.allocate_exact_size(Vec2::splat(27.), eg::Sense::hover());
            brand(ui.painter(), r);
            if wide {
                ui.label(eg::RichText::new("NetCAD").font(bold(17.)).color(INK));
            }
            self.document_menu(ui, compact);
            let title = self.ws.name();
            let space = width
                - if wide {
                    1348.
                } else if file_icons {
                    1090.
                } else if compact {
                    848.
                } else {
                    994.
                };
            let mut job = eg::text::LayoutJob::simple_singleline(
                title.clone(),
                eg::FontId::proportional(13.),
                INK,
            );
            // Reserve the file controls even for a long title. Read-only
            // status gets its own line instead of widening the name slot.
            let title_width = space.clamp(46., 185.);
            job.wrap.max_width = title_width;
            job.wrap.max_rows = 1;
            let text = ui.painter().layout_job(job);
            let (r, res) = ui.allocate_exact_size(vec2(title_width, 32.), eg::Sense::hover());
            let offset = if self.ws.read_only() { 7. } else { 0. };
            ui.painter().galley(
                r.left_center() - vec2(0., text.size().y * 0.5 + offset),
                text,
                INK,
            );
            res.on_hover_text(title);
            if self.ws.read_only() {
                ui.painter().text(
                    r.left_center() + vec2(0., 8.),
                    eg::Align2::LEFT_CENTER,
                    "読取専用",
                    eg::FontId::proportional(11.),
                    AMBER,
                );
            }
            let (r, res) = ui.allocate_exact_size(vec2(9., 14.), eg::Sense::hover());
            if self.ws.dirty() {
                ui.painter().circle_filled(r.center(), 3.5, AMBER);
                res.on_hover_text("未保存の変更があります");
            }
            divider(ui);
            for (mode, label, w) in [
                (Mode::Rough, "ラフ", 50.),
                (Mode::Physical, "物理構成図", 85.),
                (Mode::Logical, "論理構成図", 85.),
                (Mode::Table, "表", 38.),
            ] {
                if mode_tab(
                    ui,
                    label,
                    self.prefs.mode == mode,
                    if wide { w } else { w - 9. },
                ) {
                    AfterEdit::Mode(mode).queue(ui);
                }
            }
            divider(ui);
            let parts = self.prefs.left && self.lib.panel == Panel::Parts;
            let templates = parts && matches!(self.lib.parts, Parts::Templates | Parts::Product(_));
            let definitions = self.prefs.left && self.lib.panel == Panel::Definitions;
            let mine = parts && self.lib.parts == Parts::Mine;
            let open_templates = if wide {
                button(
                    ui,
                    Mark::Templates,
                    "構成テンプレート",
                    "汎用構成と vSphere・Hyper-V・ONTAP などの部品集",
                    templates,
                )
                .clicked()
            } else if compact {
                toggle(ui, "テンプレート", templates, 87.)
            } else {
                toggle(ui, "構成テンプレート", templates, 114.)
            };
            let open_defs = if wide {
                button(
                    ui,
                    Mark::Edit,
                    "定義を登録・編集",
                    "VLAN・用途、速度・媒体、共通書式を登録・編集",
                    definitions,
                )
                .clicked()
            } else {
                toggle(ui, "定義を登録", definitions, 74.)
            };
            let open_mine = if wide {
                button(
                    ui,
                    Mark::Library,
                    "マイ部品",
                    "自作部品の保存・取り込み・管理",
                    mine,
                )
                .clicked()
            } else {
                toggle(ui, "マイ部品", mine, 62.)
            };
            if (open_defs || open_mine || open_templates)
                && !properties::forms::composing(ui.ctx())
                && self.commit_text()
            {
                self.prefs.left = true;
                if definitions && open_defs || mine && open_mine || templates && open_templates {
                    self.close_left_view(ui.ctx());
                } else if open_defs {
                    self.manage_presets();
                } else {
                    self.use_tool(Tool::Select);
                    self.change_parts(if open_templates {
                        Parts::Templates
                    } else {
                        Parts::Mine
                    });
                }
            }
            ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.;
                ui.add_space(9.);
                let (area, res) = ui.allocate_exact_size(
                    vec2(if compact { 94. } else { 110. }, 30.),
                    eg::Sense::click(),
                );
                ui.painter().rect_filled(
                    area,
                    5.,
                    if res.is_pointer_button_down_on() {
                        Color::from_rgb(4, 73, 80)
                    } else if res.hovered() {
                        Color::from_rgb(4, 91, 95)
                    } else {
                        ACCENT
                    },
                );
                if !compact {
                    glyph(
                        ui.painter(),
                        Mark::Export,
                        area.left_center() + vec2(16., 0.),
                        16.,
                        Color::WHITE,
                    );
                }
                ui.painter().text(
                    area.center() + vec2(if compact { 0. } else { 10. }, 0.),
                    eg::Align2::CENTER_CENTER,
                    if self.job.is_some() {
                        "出力中…"
                    } else {
                        "Excel 出力"
                    },
                    bold(13.),
                    Color::WHITE,
                );
                focus_ring(ui.painter(), &res);
                if res
                    .on_hover_cursor(eg::CursorIcon::PointingHand)
                    .on_hover_text("全シートを編集可能な XLSX に出力")
                    .clicked()
                {
                    AfterEdit::Export("xlsx").queue(ui);
                }
                if !compact {
                    let r = if file_icons {
                        button(ui, Mark::Image, "画像出力", "PNG または SVG で出力", false)
                    } else {
                        ui.add_sized([68., 30.], eg::Button::new("画像出力"))
                    };
                    eg::Popup::menu(&r).show(image_exports);
                }
                divider(ui);
                for (icon, label, hint, action) in [
                    (
                        Mark::Save,
                        "保存",
                        "保存  ⌘S / Ctrl+S",
                        AfterEdit::Save(false),
                    ),
                    (Mark::Open, "開く", "開く  ⌘O / Ctrl+O", AfterEdit::Open),
                    (
                        Mark::New,
                        "新規",
                        "新規作成  ⌘N / Ctrl+N",
                        AfterEdit::Request(Next::Blank),
                    ),
                ] {
                    let clicked = if file_icons {
                        button(ui, icon, label, hint, false).clicked()
                    } else {
                        toggle(ui, label, false, 38.)
                    };
                    if clicked {
                        action.queue(ui);
                    }
                }
            });
        });
    }
    pub fn tool_bar(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            ui.add_space(9.);
            if button(ui, Mark::Left, "", "左パネル", self.prefs.left).clicked() {
                self.prefs.left ^= true;
            }
            divider(ui);
            for (redo, mark, hint, enabled) in [
                (
                    false,
                    Mark::Undo,
                    "元に戻す  Ctrl+Z",
                    self.edit().can_undo(),
                ),
                (true, Mark::Redo, "やり直す  Ctrl+Y", self.edit().can_redo()),
            ] {
                ui.add_enabled_ui(enabled, |ui| {
                    if button(ui, mark, "", hint, false).clicked() {
                        AfterEdit::History(redo).queue(ui);
                    }
                });
            }
            divider(ui);
            let mode = self.prefs.mode;
            let wide = width > 1110.;
            let logical = mode == Mode::Logical;
            for (tool, mark, name, hint) in [
                (Tool::Select, Mark::Pointer, "選択", "選択・移動  Esc"),
                (Tool::Pan, Mark::Pan, "", "ドラッグで表示位置を移動"),
                if mode == Mode::Rough {
                    (
                        Tool::Link(PathMode::Orthogonal),
                        Mark::Arrow,
                        "矢印",
                        "図形を矢印でつなぐ",
                    )
                } else {
                    (
                        Tool::Link(PathMode::Orthogonal),
                        Mark::Connect,
                        "接続線",
                        "機器やポートを順にクリックして接続",
                    )
                },
                (
                    Tool::Draw(Kind::Segment),
                    Mark::Segment,
                    "LAN（横線）",
                    "複数の機器をつなぐ LAN を描く。縦にもドラッグできます",
                ),
                (
                    Tool::Draw(Kind::Device),
                    Mark::Device,
                    "汎用機器",
                    "ポートを後から追加できる汎用機器",
                ),
                (Tool::Draw(Kind::Text), Mark::Text, "文字", "テキストを配置"),
            ] {
                if (tool == Tool::Draw(Kind::Segment) && !logical)
                    || (mode == Mode::Table && !matches!(tool, Tool::Select | Tool::Pan))
                {
                    continue;
                }
                if tool == Tool::Link(PathMode::Orthogonal) {
                    divider(ui);
                }
                let label = if wide
                    || matches!(
                        tool,
                        Tool::Select | Tool::Link(_) | Tool::Draw(Kind::Segment)
                    ) {
                    name
                } else {
                    ""
                };
                let active = self.tool == tool
                    || matches!((tool, self.tool), (Tool::Link(_), Tool::Link(_)));
                if button(ui, mark, label, hint, active).clicked()
                    && !(active && matches!(tool, Tool::Link(_)))
                {
                    self.select_drawing_tool(tool);
                }
            }
            if mode != Mode::Table
                && button(
                    ui,
                    Mark::Legend,
                    if width > 1110. { "凡例" } else { "" },
                    "凡例を作成",
                    false,
                )
                .clicked()
            {
                AfterEdit::Legend.queue(ui);
            }
            // Blank drawing cells have no content to format. A real range,
            // text, a selected object or the table workspace restores the tools.
            let format = mode == Mode::Table
                || self.view.inline.is_some()
                || self.view.inspect_cells
                || self
                    .selection
                    .range()
                    .is_none_or(|r| r.w > 1 || r.h > 1 || self.sheet().cell(r.origin()).is_some());
            if let Tool::Link(path) = self.tool {
                divider(ui);
                if wide {
                    ui.label(subtle("経路"));
                }
                for (next, label) in [(PathMode::Orthogonal, "直交"), (PathMode::Straight, "直線")]
                {
                    if toggle(ui, label, path == next, 52.) {
                        // Change only the next route, keeping the current
                        // start point, speed or VLAN and any selected wire.
                        self.select_drawing_tool(Tool::Link(next));
                    }
                }
            } else if format && self.tool == Tool::Select {
                self.format_bar(ui);
            }
            ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                ui.add_space(9.);
                if button(
                    ui,
                    Mark::Right,
                    "",
                    "プロパティ  Ctrl+1",
                    self.view.inspector_open,
                )
                .clicked()
                {
                    AfterEdit::ToggleInspector.queue(ui);
                }
                let searching = self.prefs.left && self.lib.panel == Panel::Objects;
                if button(
                    ui,
                    Mark::Search,
                    "コンポーネント一覧",
                    "このシートの機器・配線・ポートを一覧表示して検索  ⌘F / Ctrl+F",
                    searching,
                )
                .clicked()
                {
                    if searching {
                        self.close_left_view(ui.ctx());
                    } else {
                        self.search_panel(false);
                    }
                }
                if button(ui, Mark::Help, "", "操作ガイド   F1", false).clicked() {
                    self.modal(Dialog::Help);
                }
            });
        });
    }
    fn format_bar(&mut self, ui: &mut Ui) {
        // Reserve the right-aligned inspector, search and help buttons.
        let space = ui.available_width() - 232.;
        let range = self.selection.range();
        if space < 150. {
            return;
        }
        divider(ui);
        let style = self.current_style();
        let size = style.size.unwrap_or(14);
        eg::ComboBox::from_id_salt("size")
            .width(53.)
            .selected_text(size.to_string())
            .show_ui(ui, |ui| {
                for n in [
                    8, 9, 10, 11, 12, 13, 14, 16, 18, 20, 22, 24, 28, 32, 36, 40, 48, 56, 64,
                ] {
                    if ui.selectable_label(size == n, n.to_string()).clicked() {
                        self.format(Style {
                            size: Some(n),
                            ..Default::default()
                        });
                    }
                }
            });
        for (text, key, enabled, hint) in [
            (
                eg::RichText::new("B").strong(),
                eg::Key::B,
                style.bold,
                "太字  Ctrl+B",
            ),
            (
                eg::RichText::new("I").italics(),
                eg::Key::I,
                style.italic,
                "斜体  Ctrl+I",
            ),
            (
                eg::RichText::new("U").underline(),
                eg::Key::U,
                style.underline,
                "下線  Ctrl+U",
            ),
        ] {
            if ui
                .add_sized(
                    [27., 28.],
                    eg::Button::new(text)
                        .selected(enabled.unwrap_or(false))
                        .frame_when_inactive(false),
                )
                .on_hover_text(hint)
                .clicked()
            {
                self.font_toggle(key);
            }
        }
        if space >= 356. {
            self.paint_buttons(ui);
        }
        let min_width = if range.is_some() { 250. } else { 218. };
        if space < min_width {
            return;
        }
        if let Some(range) = range {
            divider(ui);
            let r = button(ui, Mark::Grid, "", "罫線", false);
            eg::Popup::menu(&r).show(|ui| self.border_menu(ui));
            if button(
                ui,
                Mark::Merge,
                if space >= 390. { "結合" } else { "" },
                "結合 / 結合解除",
                self.sheet().merges.contains(&range),
            )
            .clicked()
            {
                self.merge();
            }
        } else {
            ui.menu_button("配置", |ui| self.arrange_menu(ui));
        }
    }
    pub fn footer(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            ui.add_space(7.);
            if ui
                .button("＋")
                .on_hover_text("シートを追加  Shift+F11")
                .clicked()
            {
                AfterEdit::AddSheet.queue(ui);
            }
            let doc = self.edit().snapshot();
            if doc.sheets.len() > 3 {
                ui.menu_button("シート", |ui| {
                    eg::ScrollArea::vertical().max_height(320.).show(ui, |ui| {
                        for sheet in &doc.sheets {
                            if ui
                                .selectable_label(sheet.id == self.sheet().id, &sheet.name)
                                .clicked()
                            {
                                ui.close();
                                AfterEdit::apply(ui, Command::SelectSheet { id: sheet.id });
                            }
                        }
                    });
                })
                .response
                .on_hover_text("シート一覧   Ctrl+Page Up / Page Down で前後へ");
            }
            let width = (ui.available_width() - 375.).max(120.);
            let tabs = ui.id().with("active-tab");
            let target = (self.sheet().id, width.round() as i32, self.index());
            let reveal = ui.data_mut(|d| {
                let previous = d.get_temp::<(Id, i32, usize)>(tabs);
                d.insert_temp(tabs, target);
                previous != Some(target)
            });
            ui.allocate_ui(vec2(width, 32.), |ui| {
                eg::ScrollArea::horizontal()
                    .id_salt("sheets")
                    .auto_shrink([false, true])
                    .scroll_bar_visibility(eg::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (i, s) in doc.sheets.iter().enumerate() {
                                let active = s.id == self.sheet().id;
                                let label = if s.name.chars().count() > 22 {
                                    format!("{}…", s.name.chars().take(21).collect::<String>())
                                } else {
                                    s.name.clone()
                                };
                                let r = ui
                                    .add(
                                        eg::Button::new(
                                            eg::RichText::new(label)
                                                .font(if active {
                                                    bold(13.)
                                                } else {
                                                    eg::FontId::proportional(13.)
                                                })
                                                .color(if active { ACCENT } else { MUTED }),
                                        )
                                        .min_size(vec2(72., 27.))
                                        .frame_when_inactive(false),
                                    )
                                    .on_hover_text(&s.name);
                                if active {
                                    if reveal {
                                        r.scroll_to_me_animation(
                                            None,
                                            eg::style::ScrollAnimation::none(),
                                        );
                                    }
                                    ui.painter().hline(
                                        r.rect.x_range(),
                                        r.rect.bottom() + 1.,
                                        (2., ACCENT),
                                    );
                                }
                                if r.clicked() {
                                    AfterEdit::apply(ui, Command::SelectSheet { id: s.id });
                                }
                                // The previous click can have landed in a different panel.
                                if active && r.double_clicked() {
                                    AfterEdit::RenameSheet(s.id, s.name.clone()).queue(ui);
                                }
                                r.context_menu(|ui| {
                                    if menu(ui, "名前を変更", "") {
                                        AfterEdit::RenameSheet(s.id, s.name.clone()).queue(ui);
                                    }
                                    if menu(ui, "複製", "") {
                                        AfterEdit::apply(ui, Command::DuplicateSheet { id: s.id });
                                    }
                                    if i > 0 && menu(ui, "左へ移動", "") {
                                        AfterEdit::apply(
                                            ui,
                                            Command::ReorderSheet {
                                                id: s.id,
                                                index: i - 1,
                                            },
                                        );
                                    }
                                    if i + 1 < doc.sheets.len() && menu(ui, "右へ移動", "") {
                                        AfterEdit::apply(
                                            ui,
                                            Command::ReorderSheet {
                                                id: s.id,
                                                index: i + 1,
                                            },
                                        );
                                    }
                                    if menu(ui, "削除", "") {
                                        AfterEdit::apply(
                                            ui,
                                            Command::DeleteSheet {
                                                id: s.id,
                                                confirm: false,
                                            },
                                        );
                                    }
                                });
                            }
                        })
                    });
            });
            ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                ui.add_space(9.);
                if button(ui, Mark::Fit, "", "図面全体を表示", false).clicked() {
                    self.view.fit = true;
                }
                let mut zoom = self.prefs.zoom * 100.;
                if ui
                    .add_sized(
                        [54., 26.],
                        eg::Button::new(format!("{zoom:.0}%")).frame(false),
                    )
                    .on_hover_text("100% に戻す")
                    .clicked()
                {
                    self.set_zoom(1., None);
                }
                if ui.small_button("＋").clicked() {
                    self.set_zoom(self.prefs.zoom + 0.1, None);
                }
                ui.spacing_mut().slider_width = 92.;
                let slider = ui.add(eg::Slider::new(&mut zoom, 25.0..=300.0).show_value(false));
                if slider.changed() && (slider.dragged() || slider.clicked() || slider.has_focus())
                {
                    self.set_zoom(zoom.round() * 0.01, None);
                }
                if ui.small_button("−").clicked() {
                    self.set_zoom(self.prefs.zoom - 0.1, None);
                }
                divider(ui);
                ui.checkbox(&mut self.prefs.grid, "グリッド");
            });
        });
    }
    pub fn status(&mut self, ui: &mut Ui) {
        let s = self.sheet();
        let mut toggle = false;
        let wiring = self.wiring_title().filter(|_| self.view.inline.is_none());
        let current = if wiring.is_some() {
            "連続配線中".into()
        } else if let Tool::Draw(kind) = self.tool {
            actions::kind_name(kind).into()
        } else if self.tool == Tool::Cable {
            "ブレークアウト配線".into()
        } else if matches!(self.tool, Tool::Part(_) | Tool::Asset(_)) {
            "部品を配置".into()
        } else if let Tool::AutoShape(auto) = self.tool {
            auto.name().into()
        } else if let Some(r) = self.selection.range() {
            if r.w == 1 && r.h == 1 {
                cell_name(r.origin())
            } else {
                format!(
                    "{} – {}   {} 行 × {} 列",
                    cell_name(r.origin()),
                    cell_name(r.last()),
                    r.h,
                    r.w
                )
            }
        } else if let Some(id) = self.single() {
            if self.port.is_some() {
                "ポート".into()
            } else {
                s.shape(id).map(shape_name).unwrap_or("配線").into()
            }
        } else {
            format!("{} 個を選択", self.selection.ids().len())
        };
        ui.horizontal_centered(|ui| {
            ui.add_space(10.);
            ui.label(eg::RichText::new(current).color(ACCENT).size(12.));
            divider(ui);
            let wiring_hint;
            let hint = if let Some(title) = wiring {
                let next = if matches!(self.view.drag, Some(canvas::Gesture::Handle(..))) {
                    "離して既存線を調整"
                } else if matches!(self.view.drag, Some(canvas::Gesture::Wire(..))) {
                    "終点で離す"
                } else if self.view.wire.is_some() {
                    "終点をクリック"
                } else {
                    "始点と終点を順にクリック、またはドラッグ"
                };
                wiring_hint = format!("Esc で終了   {title}   {next}");
                wiring_hint.as_str()
            } else if self.view.inline.is_some() {
                "Enter で確定   Alt+Enter で改行   Esc でキャンセル"
            } else if self.extending {
                "選択範囲を拡張中   矢印またはクリックで拡張   F8 で終了"
            } else if self.view.wire.is_some() {
                "終点をクリック   Esc で中止"
            } else {
                match self.tool {
                    Tool::Select if self.port.is_some() => {
                        "ドラッグで配線   Alt+ドラッグでポートを移動   F2 で名前を編集"
                    }
                    Tool::Select if matches!(self.view.drag, Some(canvas::Gesture::Move(_))) => {
                        match ui.input(|i| (i.modifiers.ctrl || i.modifiers.command, i.modifiers.shift)) {
                            (true, true) => "縦横に固定してコピー   Esc で中止",
                            (true, false) => "離してコピー   Shift で縦横に固定   Esc で中止",
                            (false, true) => "縦横に固定して移動   Ctrl でコピー   Esc で中止",
                            (false, false) => "離して移動   Ctrl でコピー   Shift で縦横に固定",
                        }
                    }
                    Tool::Select if self.single().is_some_and(|id| s.link(id).is_ok() || s.cable(id).is_ok()) =>
                        "Ctrl+ドラッグで線をコピー   端点をドラッグして接続",
                    Tool::Select if self.single().is_some_and(|id| s.shape(id).is_ok_and(Shape::is_lan_line)) =>
                        "両端で長さを調整   線をドラッグして移動   「接続線」でこの LAN につなぐ",
                    Tool::Select if self.single().is_some_and(|id| s.shape(id).is_ok_and(|v| v.kind.connectable())) =>
                        "丸い点からドラッグで接続   本体をドラッグで移動   F2 で名前を編集",
                    Tool::Select if !self.selection.ids().is_empty() =>
                        "Ctrl+ドラッグでコピー   Shift で縦横に固定   F2 で編集",
                    Tool::Select if self.prefs.mode != Mode::Table && self.selection.range().is_some_and(|r| r.w == 1 && r.h == 1)
                        && self.prefs.left && self.lib.panel == Panel::Parts =>
                        "左からドラッグして配置   丸い点やポートからドラッグして接続",
                    Tool::Select => {
                        "文字入力で編集   ドラッグで範囲選択   Alt+ドラッグで図形を選択"
                    }
                    Tool::Draw(Kind::Legend) => "クリックで凡例を配置   ドラッグで範囲を指定   Esc で中止",
                    Tool::Draw(Kind::Segment) => "ドラッグで LAN の長さを指定   縦方向も可   配置後に「接続線」でつなぐ",
                    Tool::Part(_) => "クリックで配置   内部部品は配置後に右の「部品を追加」で選べます   Esc で中止",
                    Tool::Pan => "ドラッグで表示位置を移動   Esc で選択に戻る",
                    Tool::Link(_) if self.prefs.mode==Mode::Rough => "始点から終点へドラッグ、または順にクリック   矢印はアイコンの移動に追従します",
                    Tool::Link(_) => "接続元から接続先へドラッグ、または順にクリック   Esc で中止",
                    _ => "クリックで配置、ドラッグで大きさを指定   Esc で中止",
                }
            };
            let space=(ui.available_width()-225.).max(70.);
            let mut job=eg::text::LayoutJob::simple_singleline(hint.into(),eg::FontId::proportional(12.),MUTED);
            job.wrap.max_width=space;
            job.wrap.max_rows=1;
            let text=ui.painter().layout_job(job);
            let (area,res)=ui.allocate_exact_size(text.size(),eg::Sense::hover());
            ui.painter().galley(area.min,text,MUTED);
            res.on_hover_text(hint);
            ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                ui.add_space(10.);
                let label = if self.view.hide_drawings {
                    eg::RichText::new("図形を再表示   Ctrl+6").size(12.).color(ACCENT)
                } else {
                    subtle(&format!("図形 {}   配線 {}", s.shapes.len(), s.links.len() + s.breakouts.len()))
                };
                toggle = ui.add(eg::Button::new(label).frame_when_inactive(false))
                    .on_hover_text("図形と配線の表示を切り替え   Ctrl+6（保存・出力には影響しません）")
                    .clicked();
                let unresolved = s.links.iter().filter(|l| l.route.unresolved).count()
                    + s.breakouts
                        .iter()
                        .filter(|b| b.ends().any(|l| l.route.unresolved))
                        .count();
                if unresolved > 0 {
                    ui.label(
                        eg::RichText::new(format!("暫定経路 {unresolved}"))
                            .size(12.)
                            .color(AMBER),
                    );
                }
            });
        });
        if toggle {
            AfterEdit::ToggleDrawings.queue(ui);
        }
    }
}
