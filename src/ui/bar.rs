use super::*;
use actions::shape_name;
use properties::forms::AfterEdit;
use widgets::*;

impl App {
    fn file_menu(&mut self, ui: &mut Ui) {
        let r = ui.add_sized(
            [66., 30.],
            eg::Button::new("ファイル").frame_when_inactive(false),
        );
        eg::Popup::menu(&r).show(|ui| {
            ui.set_width(224.);
            let mac = cfg!(target_os = "macos");
            for (mark, label, shortcut, action) in [
                (
                    Mark::New,
                    "新規",
                    if mac { "⌘N" } else { "Ctrl+N" },
                    AfterEdit::Request(Next::Blank),
                ),
                (
                    Mark::Open,
                    "開く",
                    if mac { "⌘O" } else { "Ctrl+O" },
                    AfterEdit::Open,
                ),
                (
                    Mark::Save,
                    "保存",
                    if mac { "⌘S" } else { "Ctrl+S" },
                    AfterEdit::Save(false),
                ),
                (
                    Mark::Save,
                    "名前を付けて保存…",
                    if mac { "⇧⌘S" } else { "F12" },
                    AfterEdit::Save(true),
                ),
            ] {
                if icon_menu(ui, mark, label, shortcut) {
                    action.queue(ui);
                }
            }
            ui.separator();
            ui.add_enabled_ui(self.job.is_none(), |ui| {
                for (icon, label, ext) in [
                    (Mark::Export, "Excel に出力…", "xlsx"),
                    (Mark::Image, "PNG を出力…", "png"),
                    (Mark::Image, "SVG を出力…", "svg"),
                ] {
                    if icon_menu(ui, icon, label, "") {
                        AfterEdit::Export(ext).queue(ui);
                    }
                }
            });
        });
    }

    fn options_menu(&mut self, ui: &mut Ui) {
        // Looking at examples must not commit a draft in the original window.
        let composing = self.view.inline.as_ref().is_some_and(|e| e.composing)
            || properties::forms::composing(ui.ctx());
        let response = ui
            .add_sized(
                [82., 30.],
                eg::Button::new("オプション").frame_when_inactive(false),
            )
            .on_hover_text("定義の管理・マイ部品・作例など");
        let popup = eg::Popup::menu(&response).show(|ui| {
            ui.set_width(218.);
            if icon_menu(ui, Mark::Edit, "定義の管理", "") && !composing && self.commit_text()
            {
                let close = self.prefs.left && self.lib.panel == Panel::Definitions;
                self.prefs.left = true;
                if close {
                    self.close_left_view(ui.ctx());
                } else {
                    self.manage_presets();
                }
            }
            if icon_menu(ui, Mark::Library, "マイ部品", "") && !composing {
                self.open_parts(ui.ctx(), Parts::Mine);
            }
            ui.separator();
            if icon_menu(ui, Mark::Templates, "作例を見る", "") {
                if composing {
                    self.warn("日本語の変換を確定または取り消してください");
                } else {
                    self.show_examples();
                }
            }
            if icon_menu(ui, Mark::Help, "操作ガイド", "F1") {
                self.modal(Dialog::Help);
            }
            ui.separator();
            let restore = ui.add_enabled_ui(!self.local.available.is_empty(), |ui| {
                icon_menu(ui, Mark::Restore, "自動復旧データ…", "")
            });
            if restore.inner {
                AfterEdit::Recovery.queue(ui);
            }
            restore
                .response
                .on_disabled_hover_text("復旧できる図面はありません");
            if icon_menu(
                ui,
                Mark::Quit,
                "終了",
                if cfg!(target_os = "macos") {
                    "⌘Q"
                } else {
                    "Ctrl+W"
                },
            ) {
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

    fn open_parts(&mut self, ctx: &Context, view: Parts) {
        if properties::forms::composing(ctx) || !self.commit_text() {
            return;
        }
        let same = self.prefs.left
            && self.lib.panel == Panel::Parts
            && (self.lib.parts == view
                || view == Parts::Templates && matches!(self.lib.parts, Parts::Product(_)));
        self.prefs.left = true;
        if same {
            self.close_left_view(ctx);
        } else {
            self.use_tool(Tool::Select);
            self.change_parts(view);
        }
    }

    fn document_title(&self, ui: &mut Ui) {
        // Tabs and actions occupy fixed slots. Only the filename yields space.
        let title = self.ws.name();
        let mut job = eg::text::LayoutJob::simple_singleline(
            title.clone(),
            eg::FontId::proportional(13.),
            INK,
        );
        job.wrap.max_width = (ui.available_width() - 26.).clamp(1., 360.);
        job.wrap.max_rows = 1;
        let text = ui.painter().layout_job(job);
        let (r, res) =
            ui.allocate_exact_size(vec2(ui.available_width().max(1.), 34.), eg::Sense::hover());
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        let pos = r.center() - text.size() * 0.5;
        let offset = if self.ws.read_only() { 7. } else { 0. };
        let dirty = self.ws.dirty();
        if dirty {
            p.circle_filled(pos2(pos.x - 8., r.center().y - offset), 3.5, AMBER);
        }
        p.galley(pos - vec2(0., offset), text, INK);
        if self.ws.read_only() {
            p.text(
                r.center() + vec2(0., 8.),
                eg::Align2::CENTER_CENTER,
                "読取専用",
                eg::FontId::proportional(11.),
                AMBER,
            );
        }
        res.on_hover_text(if dirty {
            format!("{title}　未保存の変更があります")
        } else {
            title
        });
    }

    pub fn header_bar(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        let compact = width < 1055.;
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            ui.add_space(9.);
            let (r, _) = ui.allocate_exact_size(Vec2::splat(27.), eg::Sense::hover());
            brand(ui.painter(), r);
            if !compact {
                ui.label(eg::RichText::new("NetCAD").font(bold(17.)).color(INK));
            }
            ui.add_space(6.);
            self.file_menu(ui);
            divider(ui);
            for (mode, label, w) in [
                (Mode::Table, "ホーム", 64.),
                (Mode::Rough, "汎用", 56.),
                (Mode::Physical, "物理構成図", 94.),
                (Mode::Logical, "論理構成図", 94.),
            ] {
                if mode_tab(
                    ui,
                    label,
                    self.prefs.mode == mode,
                    if compact { w - 8. } else { w },
                ) {
                    AfterEdit::Mode(mode).queue(ui);
                }
            }
            ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                ui.add_space(9.);
                self.legend_button(ui);
                ui.add_space(6.);
                let templates = self.prefs.left
                    && self.lib.panel == Panel::Parts
                    && matches!(self.lib.parts, Parts::Templates | Parts::Product(_));
                let r =
                    Self::header_action(ui, Mark::Templates, "構成テンプレート", 145., templates);
                if r.on_hover_text("汎用構成と vSphere・Hyper-V・ONTAP などの部品集")
                    .clicked()
                {
                    self.open_parts(ui.ctx(), Parts::Templates);
                }
                ui.add_space(5.);
                self.options_menu(ui);
                divider(ui);
                self.document_title(ui);
            });
        });
    }

    fn header_action(
        ui: &mut Ui,
        mark: Mark,
        label: &str,
        width: f32,
        solid: bool,
    ) -> eg::Response {
        let (area, res) = ui.allocate_exact_size(vec2(width, 30.), eg::Sense::click());
        let fill = if !solid {
            if res.hovered() {
                ACTIVE
            } else {
                Color::from_rgb(239, 250, 249)
            }
        } else if res.is_pointer_button_down_on() {
            Color::from_rgb(4, 73, 80)
        } else if res.hovered() {
            Color::from_rgb(4, 91, 95)
        } else {
            ACCENT
        };
        let ink = if solid { Color::WHITE } else { ACCENT };
        let outline = if solid {
            fill
        } else if res.hovered() {
            ACCENT
        } else {
            Color::from_rgb(136, 199, 196)
        };
        ui.painter()
            .rect(area, 5., fill, (1., outline), eg::StrokeKind::Inside);
        glyph(
            ui.painter(),
            mark,
            area.left_center() + vec2(17., 0.),
            17.,
            ink,
        );
        ui.painter().text(
            area.center() + vec2(10., 0.),
            eg::Align2::CENTER_CENTER,
            label,
            bold(13.),
            ink,
        );
        res.widget_info(|| eg::WidgetInfo::labeled(eg::WidgetType::Button, ui.is_enabled(), label));
        focus_ring(ui.painter(), &res);
        res.on_hover_cursor(eg::CursorIcon::PointingHand)
    }

    fn legend_button(&self, ui: &mut Ui) {
        let res = Self::header_action(ui, Mark::Legend, "凡例を挿入", 112., true);
        if res.on_hover_ui(|ui| self.legend_hint(ui)).clicked() {
            AfterEdit::Legend.queue(ui);
        }
    }

    fn drawing_button(&mut self, ui: &mut Ui, tool: Tool, mark: Mark, name: &str, hint: &str) {
        let active = if matches!(tool, Tool::Link(_)) {
            self.tab_wire_active()
        } else {
            self.tool == tool
        };
        if button(ui, mark, name, hint, active).clicked() && !properties::forms::composing(ui.ctx())
        {
            self.select_tab_tool(tool);
            if self.prefs.mode == Mode::Logical
                && matches!(tool, Tool::Link(_) | Tool::Draw(Kind::Segment))
                && self.view.inline.is_none()
                && (self.tool == tool || self.tab_wire_active())
            {
                self.reveal_network_controls(ui.ctx());
            }
        }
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
            self.drawing_button(ui, Tool::Select, Mark::Pointer, "選択", "選択・移動  Esc");
            self.drawing_button(ui, Tool::Pan, Mark::Pan, "", "ドラッグで表示位置を移動");
            self.drawing_button(ui, Tool::Draw(Kind::Text), Mark::Text, "文字", "文字を配置");
            divider(ui);
            // Reserve one slot for the current tab. Formatting and routing
            // keep their positions even when device actions appear.
            let slot = if wide { 300. } else { 226. };
            ui.allocate_ui_with_layout(
                vec2(slot, 30.),
                eg::Layout::left_to_right(eg::Align::Center),
                |ui| {
                    ui.set_min_width(slot);
                    self.tab_tools(ui, mode, wide);
                },
            );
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
                for (next, label) in [
                    (PathMode::Orthogonal, "カギ線"),
                    (PathMode::Straight, "直線"),
                ] {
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
            });
        });
    }
    fn tab_tools(&mut self, ui: &mut Ui, mode: Mode, wide: bool) {
        match mode {
            Mode::Table => {
                for (mark, label, hint, action) in [
                    (
                        Mark::Paste,
                        "貼り付け",
                        "貼り付け   ⌘V / Ctrl+V",
                        AfterEdit::Paste,
                    ),
                    (
                        Mark::Cut,
                        "切り取り",
                        "切り取り   ⌘X / Ctrl+X",
                        AfterEdit::Copy(true),
                    ),
                    (
                        Mark::Copy,
                        "コピー",
                        "コピー   ⌘C / Ctrl+C",
                        AfterEdit::Copy(false),
                    ),
                ] {
                    if button(
                        ui,
                        mark,
                        if wide || matches!(mark, Mark::Paste) {
                            label
                        } else {
                            ""
                        },
                        hint,
                        false,
                    )
                    .clicked()
                    {
                        action.queue(ui);
                    }
                }
            }
            Mode::Rough => {
                self.drawing_button(
                    ui,
                    Tool::Link(PathMode::Orthogonal),
                    Mark::Arrow,
                    "矢印",
                    "図形を矢印でつなぐ",
                );
                self.drawing_button(
                    ui,
                    Tool::Draw(Kind::Region),
                    Mark::Region,
                    "領域",
                    "構成のまとまりを囲む",
                );
                self.drawing_button(
                    ui,
                    Tool::Draw(Kind::Rectangle),
                    Mark::Rectangle,
                    "四角形",
                    "四角形を描く",
                );
            }
            Mode::Physical | Mode::Logical => {
                self.drawing_button(
                    ui,
                    Tool::Draw(Kind::Device),
                    Mark::Device,
                    if wide { "汎用機器" } else { "" },
                    "ポートを追加できる汎用機器を置く",
                );
                self.drawing_button(
                    ui,
                    Tool::Link(PathMode::Orthogonal),
                    Mark::Connect,
                    "線を引く",
                    "機器やポートを順にクリックして配線",
                );
                if mode == Mode::Logical {
                    self.drawing_button(
                        ui,
                        Tool::Draw(Kind::Segment),
                        Mark::Segment,
                        "LANを描く",
                        "複数の機器で共有する LAN を横線で描く。縦にもドラッグできます",
                    );
                } else if let Some(id) = self.single()
                    && self
                        .sheet()
                        .shape(id)
                        .is_ok_and(|s| s.kind == Kind::Device && !s.locked)
                    && self.port.is_none()
                    && self.tool == Tool::Select
                    && button(
                        ui,
                        Mark::Ports,
                        if wide {
                            "ポートを追加"
                        } else {
                            "ポート追加"
                        },
                        "選択した機器にポートを追加",
                        false,
                    )
                    .clicked()
                {
                    AfterEdit::AddPorts(id).queue(ui);
                }
            }
        }
    }
    fn format_bar(&mut self, ui: &mut Ui) {
        // Reserve the right-aligned inspector and search buttons.
        let space = ui.available_width() - 207.;
        let range = self.selection.range();
        if space < 134. {
            return;
        }
        divider(ui);
        if self.stroke_only() {
            if button(
                ui,
                Mark::Stroke,
                if space < 156. { "" } else { "線の書式" },
                "線の色・太さや始点・終点を編集  Ctrl+1",
                false,
            )
            .clicked()
            {
                self.open_inspector();
                self.show_format = true;
            }
            ui.menu_button("配置", |ui| self.arrange_menu(ui));
            return;
        }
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
            if space < 224. && key != eg::Key::B {
                continue;
            }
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
        if let Some(range) = range {
            if space >= 180. {
                divider(ui);
            }
            let r = button(ui, Mark::Grid, "", "罫線", false);
            eg::Popup::menu(&r).show(|ui| self.border_menu(ui));
            let merged = self.sheet().merges.contains(&range);
            ui.add_enabled_ui(range.w > 1 || range.h > 1, |ui| {
                if button(
                    ui,
                    Mark::Merge,
                    if space < 390. {
                        ""
                    } else if merged {
                        "結合解除"
                    } else {
                        "結合"
                    },
                    if merged {
                        "結合を解除"
                    } else {
                        "セルを結合"
                    },
                    merged,
                )
                .clicked()
                {
                    self.merge();
                }
            });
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
            if self.job.is_some() {
                ui.spinner();
                ui.label(subtle("出力中…"));
                divider(ui);
            }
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
                    Tool::Select if self.single().is_some_and(|id| s.link(id).is_ok()) =>
                        "矢印キー・ドラッグで線を移動   端点で接続を変更   Ctrl+ドラッグでコピー",
                    Tool::Select if self.single().is_some_and(|id| s.cable(id).is_ok()) =>
                        "Ctrl+ドラッグで線をコピー   端点をドラッグして接続",
                    Tool::Select if self.single().is_some_and(|id| s.shape(id).is_ok_and(Shape::is_lan_line)) =>
                        "両端で長さを調整   線をドラッグして移動   「線を引く」でこの LAN につなぐ",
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
                    Tool::Draw(Kind::Segment) => "ドラッグで LAN の長さを指定   縦方向も可   配置後に「線を引く」でつなぐ",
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
