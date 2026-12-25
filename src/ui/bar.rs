use super::*;
use actions::shape_name;
use properties::forms::AfterEdit;
use widgets::*;
fn more(ui: &mut Ui, accent: bool, content: impl FnOnce(&mut Ui)) -> (eg::Response, bool) {
    let (r, res) = ui.allocate_exact_size(vec2(24., 30.), eg::Sense::click());
    let menu = eg::Popup::menu(&res).show(content);
    let p = ui.painter();
    if accent {
        p.rect_filled(
            r,
            eg::CornerRadius {
                nw: 0,
                sw: 0,
                ne: 5,
                se: 5,
            },
            if res.is_pointer_button_down_on() {
                Color::from_rgb(4, 73, 80)
            } else if res.hovered() || menu.is_some() {
                Color::from_rgb(4, 91, 95)
            } else {
                ACCENT
            },
        );
        p.vline(
            r.left(),
            r.shrink(6.).y_range(),
            (1., Color::from_white_alpha(130)),
        );
    } else if let Some(fill) = control_fill(&res, menu.is_some()) {
        p.rect_filled(r, 5., fill);
    }
    p.text(
        r.center(),
        eg::Align2::CENTER_CENTER,
        "▼",
        eg::FontId::proportional(9.),
        if accent { Color::WHITE } else { MUTED },
    );
    focus_ring(p, &res);
    (
        res.on_hover_cursor(eg::CursorIcon::PointingHand),
        menu.is_some(),
    )
}
impl App {
    pub fn header_bar(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        let wide = width >= 1170.;
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = if wide { 6. } else { 3. };
            ui.add_space(10.);
            let (r, _) = ui.allocate_exact_size(Vec2::splat(27.), eg::Sense::hover());
            brand(ui.painter(), r);
            if wide {
                ui.label(eg::RichText::new("NetCAD").font(bold(17.)).color(INK));
            }
            divider(ui);
            let title = self.ws.name();
            let space = if wide {
                (width - 1155.).clamp(56., 246.)
            } else {
                (width - 897.).clamp(43., 145.)
            };
            let mut job = eg::text::LayoutJob::simple_singleline(
                title.clone(),
                eg::FontId::proportional(13.),
                INK,
            );
            job.wrap.max_width = (space - if self.ws.read_only() { 50. } else { 0. }).max(42.);
            job.wrap.max_rows = 1;
            let text = ui.painter().layout_job(job);
            let (r, res) =
                ui.allocate_exact_size(vec2(text.size().x.max(45.), 30.), eg::Sense::hover());
            ui.painter()
                .galley(r.left_center() - vec2(0., text.size().y * 0.5), text, INK);
            res.on_hover_text(title);
            if self.ws.read_only() {
                ui.label(eg::RichText::new("読取専用").size(11.).color(AMBER));
            }
            if self.ws.dirty() {
                let (r, res) = ui.allocate_exact_size(vec2(9., 14.), eg::Sense::hover());
                ui.painter().circle_filled(r.center(), 3.5, AMBER);
                res.on_hover_text("未保存の変更があります");
            }
            ui.menu_button("…", |ui| {
                if menu(ui, "操作ガイド", "F1") {
                    self.modal(Dialog::Help);
                }
                if menu(ui, "SVG アイコンを追加…", "") {
                    self.import_asset();
                }
                ui.separator();
                if menu(ui, "終了", "Ctrl+W / ⌘Q") {
                    AfterEdit::Request(Next::Quit).queue(ui);
                }
            })
            .response
            .on_hover_text("操作ガイド・SVG 追加・終了");
            ui.add_space(if wide { 10. } else { 3. });
            for (mode, label, w) in [
                (Mode::Rough, "ラフ", 52.),
                (Mode::Physical, "物理構成図", 86.),
                (Mode::Logical, "論理構成図", 86.),
                (Mode::Table, "表", 39.),
            ] {
                if mode_tab(
                    ui,
                    label,
                    self.prefs.mode == mode,
                    if wide { w } else { w - 8. },
                ) {
                    AfterEdit::Mode(mode).queue(ui);
                }
            }
            divider(ui);
            let definitions = self.prefs.left && self.lib.panel == Panel::Definitions;
            let mine =
                self.prefs.left && self.lib.panel == Panel::Parts && self.lib.parts == Parts::Mine;
            let open_defs = if wide {
                button(
                    ui,
                    Mark::Edit,
                    "定義を登録・編集",
                    "VLAN・系統、速度・媒体、共通書式を登録・編集",
                    definitions,
                )
                .clicked()
            } else {
                toggle(ui, "定義を登録", definitions, 75.)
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
                toggle(ui, "マイ部品", mine, 63.)
            };
            if (open_defs || open_mine)
                && !properties::forms::composing(ui.ctx())
                && self.commit_text()
            {
                self.prefs.left = true;
                if definitions && open_defs || mine && open_mine {
                    self.change_parts(Parts::All);
                    self.close_left_view(ui.ctx());
                } else if open_defs {
                    self.manage_presets();
                } else {
                    self.use_tool(Tool::Select);
                    self.change_parts(Parts::Mine);
                }
            }
            ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                ui.add_space(10.);
                more(ui, true, |ui| {
                    ui.set_min_width(160.);
                    for (label, ext) in [("PNG を出力…", "png"), ("SVG を出力…", "svg")] {
                        if menu(ui, label, ext) {
                            AfterEdit::Export(ext).queue(ui);
                        }
                    }
                })
                .0
                .on_hover_text("画像として出力");
                let (area, res) = ui.allocate_exact_size(vec2(107., 30.), eg::Sense::click());
                ui.painter().rect_filled(
                    area,
                    eg::CornerRadius {
                        nw: 5,
                        sw: 5,
                        ne: 0,
                        se: 0,
                    },
                    if res.is_pointer_button_down_on() {
                        Color::from_rgb(4, 73, 80)
                    } else if res.hovered() {
                        Color::from_rgb(4, 91, 95)
                    } else {
                        ACCENT
                    },
                );
                glyph(
                    ui.painter(),
                    Mark::Export,
                    area.left_center() + vec2(16., 0.),
                    16.,
                    Color::WHITE,
                );
                ui.painter().text(
                    area.left_center() + vec2(30., 0.),
                    eg::Align2::LEFT_CENTER,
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
                    .on_hover_text("全シートを編集可能な XLSX に出力")
                    .clicked()
                {
                    AfterEdit::Export("xlsx").queue(ui);
                }
                ui.add_space(8.);
                more(ui, false, |ui| {
                    if menu(ui, "名前を付けて保存…", "F12 / Ctrl+Shift+S") {
                        AfterEdit::Save(true).queue(ui);
                    }
                })
                .0
                .on_hover_text("名前を付けて保存");
                if button(
                    ui,
                    Mark::Save,
                    if width >= 1020. { "保存" } else { "" },
                    "保存  ⌘S / Ctrl+S",
                    false,
                )
                .clicked()
                {
                    AfterEdit::Save(false).queue(ui);
                }
                ui.add_space(5.);
                // Suspending a live IME selection would leave its phonetic
                // preedit in the draft and discard the eventual Commit.
                let composing = self.view.inline.as_ref().is_some_and(|e| e.composing)
                    || properties::forms::composing(ui.ctx());
                let (arrow, open) = more(ui, false, |ui| {
                    ui.set_min_width(170.);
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
                });
                let hold = !composing
                    && (open
                        || arrow.is_pointer_button_down_on()
                        || matches!(self.dialog, Some(Dialog::Examples(_))));
                ui.ctx()
                    .data_mut(|data| data.insert_temp(eg::Id::new("hold-editor"), hold));
                arrow.on_hover_text("作例・復旧データ");
                if button(
                    ui,
                    Mark::Open,
                    if width >= 1020. { "開く" } else { "" },
                    "開く  ⌘O / Ctrl+O",
                    false,
                )
                .clicked()
                {
                    AfterEdit::Open.queue(ui);
                }
                ui.add_space(4.);
                let new = if width < 990. {
                    toggle(ui, "新規", false, 40.)
                } else {
                    button(ui, Mark::New, "新規", "新規作成  ⌘N / Ctrl+N", false).clicked()
                };
                if new {
                    AfterEdit::Request(Next::Blank).queue(ui);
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
            for (tool, mark, name) in [
                (Tool::Select, Mark::Pointer, "選択"),
                (Tool::Pan, Mark::Pan, "移動"),
                (Tool::Draw(Kind::Device), Mark::Device, "機器"),
                if self.prefs.mode == Mode::Rough {
                    (Tool::Link(PathMode::Orthogonal), Mark::Arrow, "矢印")
                } else {
                    (Tool::Link(PathMode::Orthogonal), Mark::Connect, "接続")
                },
                (Tool::Link(PathMode::Straight), Mark::Direct, "直線"),
                (Tool::Draw(Kind::Text), Mark::Text, "文字"),
            ] {
                let use_label = width > 1110.
                    && matches!(
                        tool,
                        Tool::Select | Tool::Draw(_) | Tool::Link(PathMode::Orthogonal)
                    );
                if button(
                    ui,
                    mark,
                    if use_label { name } else { "" },
                    name,
                    self.tool == tool,
                )
                .clicked()
                {
                    self.use_tool(tool);
                }
            }
            if button(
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
            if width > 980. {
                self.paint_button(ui, 0);
                self.paint_button(ui, 1);
                self.paint_button(ui, 2);
            }
            if let Some(range) = self.selection.range() {
                divider(ui);
                let r = button(ui, Mark::Grid, "", "罫線", false);
                eg::Popup::menu(&r).show(|ui| self.border_menu(ui));
                if button(
                    ui,
                    Mark::Merge,
                    if width > 1210. { "結合" } else { "" },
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
            ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                ui.add_space(9.);
                if button(ui, Mark::Right, "", "プロパティ  Ctrl+1", self.prefs.right).clicked()
                {
                    AfterEdit::ToggleInspector.queue(ui);
                }
                let searching = self.prefs.left && self.lib.panel == Panel::Objects;
                if button(
                    ui,
                    Mark::Search,
                    if width > 1150. {
                        "シート内を検索"
                    } else {
                        ""
                    },
                    "シート内を検索  ⌘F / Ctrl+F",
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
                    Tool::Select if !self.selection.ids().is_empty() =>
                        "Ctrl+ドラッグでコピー   Shift で縦横に固定   F2 で編集",
                    Tool::Select => {
                        "文字入力で編集   ドラッグで範囲選択   Alt+ドラッグで図形を選択"
                    }
                    Tool::Draw(Kind::Legend) => "クリックで凡例を配置   ドラッグで範囲を指定   Esc で中止",
                    Tool::Part(_) => "クリックで配置   内部部品は配置後に右側の「＋ 追加」から追加できます   Esc で中止",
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
