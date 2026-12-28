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
            ui.set_width(252.);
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
                    let scope = if ext == "xlsx" { "シートを選択" } else { "現在のシート" };
                    if icon_menu(ui, icon, label, scope) {
                        AfterEdit::Export(ext).queue(ui);
                    }
                }
                ui.separator();
                ui.label(subtle("配線ラベルを隠しても、許可 VLAN は\nExcel の代替テキストと SVG のタイトルに残ります。"));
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
            .on_hover_text("マイ部品・作例・操作ガイドなど");
        let popup = eg::Popup::menu(&response).show(|ui| {
            ui.set_width(218.);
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
        let same = self.prefs.left && self.lib.panel == Panel::Parts && self.lib.parts == view;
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
                if Self::header_action(ui, Mark::Segment, "NW定義", 96., false)
                    .on_hover_text("物理配線と論理配線の定義を追加・編集します")
                    .clicked()
                {
                    AfterEdit::Definitions(None).queue(ui);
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

    pub fn tool_bar(&mut self, ui: &mut Ui) {
        let mac = cfg!(target_os = "macos");
        let width = ui.available_width();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            ui.add_space(9.);
            if button(
                ui,
                Mark::Left,
                "",
                if self.prefs.left {
                    "左パネルを閉じる"
                } else if self.lib.panel == Panel::Parts {
                    "左パネルで作図ツールを表示"
                } else {
                    "左パネルを開く"
                },
                self.prefs.left,
            )
            .clicked()
            {
                self.prefs.left ^= true;
            }
            divider(ui);
            for (redo, mark, hint, enabled) in [
                (
                    false,
                    Mark::Undo,
                    if mac {
                        "元に戻す  ⌘Z"
                    } else {
                        "元に戻す  Ctrl+Z"
                    },
                    self.edit().can_undo(),
                ),
                (
                    true,
                    Mark::Redo,
                    if mac {
                        "やり直す  Shift+⌘Z"
                    } else {
                        "やり直す  Ctrl+Y"
                    },
                    self.edit().can_redo(),
                ),
            ] {
                ui.add_enabled_ui(enabled, |ui| {
                    if button(ui, mark, "", hint, false).clicked() {
                        AfterEdit::History(redo).queue(ui);
                    }
                });
            }
            divider(ui);
            let wide = width >= 1120.;
            for (objects, mark, label, w, hint) in [
                (
                    false,
                    Mark::Cells,
                    "セル選択",
                    86.,
                    "ドラッグでセル範囲を選びます。機器や配線はクリックで選べます",
                ),
                (
                    true,
                    Mark::Marquee,
                    "オブジェクト選択",
                    138.,
                    "空白からドラッグし、機器や配線をまとめて選びます。Esc でセル選択に戻ります",
                ),
            ] {
                let active = self.tool == Tool::Select && self.view.object_select == objects;
                if ui
                    .add_enabled_ui(!objects || !self.view.hide_drawings, |ui| {
                        choice_button(ui, w, mark, label, active)
                            .on_hover_text(hint)
                            .on_disabled_hover_text("図形を再表示すると囲んで選べます")
                            .clicked()
                    })
                    .inner
                    && !properties::forms::composing(ui.ctx())
                {
                    AfterEdit::SelectObjects(objects).queue(ui);
                }
            }
            let text = Tool::Draw(Kind::Text);
            if button(ui, Mark::Text, "文字", "文字を配置", self.tool == text).clicked()
                && !properties::forms::composing(ui.ctx())
            {
                self.use_tool(text);
            }
            divider(ui);
            // Leave room for the inventory and inspector in every tab.
            let trailing = if wide { 204. } else { 110. };
            let room = (ui.available_width() - trailing).min(533.);
            ui.allocate_ui_with_layout(
                vec2(room, 30.),
                eg::Layout::left_to_right(eg::Align::Center),
                |ui| {
                    ui.set_min_width(room);
                    ui.add_enabled_ui(!self.no_selection(), |ui| self.format_bar(ui, room));
                },
            );
            ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                ui.add_space(9.);
                if button(
                    ui,
                    Mark::Right,
                    "",
                    if mac {
                        "プロパティ  ⌘1"
                    } else {
                        "プロパティ  Ctrl+1"
                    },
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
                    if wide {
                        "コンポーネント一覧"
                    } else {
                        "一覧"
                    },
                    if mac {
                        "機器・配線・ポートを検索  ⌘F"
                    } else {
                        "機器・配線・ポートを検索  Ctrl+F"
                    },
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
    fn format_bar(&mut self, ui: &mut Ui, room: f32) {
        let mac = cfg!(target_os = "macos");
        let style = self.current_style();
        let compact = room < 405.;
        let labelled = room >= 510.;
        if compact {
            ui.spacing_mut().item_spacing.x = 1.;
        }
        let font_width = if compact {
            92.
        } else if labelled {
            150.
        } else {
            120.
        };
        let text = self.font_enabled();
        ui.add_enabled_ui(text, |ui| {
            if let Some(font) = properties::forms::font_family(ui, &style, font_width) {
                self.format(Style {
                    font: Some(font),
                    ..Default::default()
                });
            }
            if let Some(size) = properties::forms::font_size(ui, style.size.unwrap_or(14)) {
                self.format(Style {
                    size: Some(size),
                    ..Default::default()
                });
            }
        });

        if let Tool::Link(path) = self.tool {
            divider(ui);
            if let Some(next) = ui.horizontal(|ui| connector_shape(ui, path, false)).inner {
                self.select_drawing_tool(Tool::Link(next));
            }
            return;
        }
        ui.add_enabled_ui(self.tool == Tool::Select && self.port.is_none(), |ui| {
            if self.stroke_only() {
                if button(
                    ui,
                    Mark::Stroke,
                    "線の書式",
                    if mac {
                        "線の色・太さや始点・終点を編集  ⌘1"
                    } else {
                        "線の色・太さや始点・終点を編集  Ctrl+1"
                    },
                    false,
                )
                .clicked()
                {
                    self.open_inspector();
                    self.show_format = true;
                }
            } else {
                ui.add_enabled_ui(text, |ui| {
                    for (label, key, enabled, hint) in [
                        (
                            eg::RichText::new("B").strong(),
                            eg::Key::B,
                            style.bold,
                            if mac {
                                "太字  ⌘B"
                            } else {
                                "太字  Ctrl+B"
                            },
                        ),
                        (
                            eg::RichText::new("I").italics(),
                            eg::Key::I,
                            style.italic,
                            if mac {
                                "斜体  ⌘I"
                            } else {
                                "斜体  Ctrl+I"
                            },
                        ),
                        (
                            eg::RichText::new("U").underline(),
                            eg::Key::U,
                            style.underline,
                            if mac {
                                "下線  ⌘U"
                            } else {
                                "下線  Ctrl+U"
                            },
                        ),
                    ] {
                        if ui
                            .add_sized(
                                [if compact { 25. } else { 27. }, 28.],
                                eg::Button::new(label)
                                    .selected(enabled.unwrap_or(false))
                                    .frame_when_inactive(enabled.unwrap_or(false)),
                            )
                            .on_hover_text(hint)
                            .clicked()
                        {
                            AfterEdit::FontToggle(key).queue(ui);
                        }
                    }
                });
                self.paint_buttons(ui);
            }
            if let Some(range) = self.selection.range() {
                if !compact {
                    divider(ui);
                }
                let r = button(
                    ui,
                    Mark::Grid,
                    if labelled { "罫線" } else { "" },
                    "罫線",
                    false,
                );
                self.border_popup(&r);
                let merged = self.sheet().merges.contains(&range);
                ui.add_enabled_ui(range.w > 1 || range.h > 1, |ui| {
                    if button(
                        ui,
                        Mark::Merge,
                        if !labelled {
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
            // Reserve the display and zoom controls even with many sheet tabs.
            let width = (ui.available_width() - 480.).max(120.);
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
                // Keep the unchecked state distinguishable from a disabled control.
                let idle = &mut ui.visuals_mut().widgets.inactive;
                idle.bg_fill = Color::WHITE;
                idle.bg_stroke = eg::Stroke::new(1_f32, MUTED);
                ui.checkbox(&mut self.prefs.grid, "グリッド")
                    .on_hover_text("編集画面の方眼を表示します。出力には影響しません");
                ui.add_space(8.);
                let mut visible = !self.sheet().hide_link_labels;
                if ui
                    .checkbox(&mut visible, "配線ラベル")
                    .on_hover_text("このシートの線上に速度・媒体、VLAN ID・IPセグメントを表示します。\nExcel・画像にも反映します。凡例、線名、端点の IP は残ります。")
                    .changed()
                {
                    AfterEdit::apply(ui, Command::SetLinkLabels { visible });
                }
            });
        });
    }
    pub fn status(&mut self, ui: &mut Ui) {
        let mac = cfg!(target_os = "macos");
        let s = self.sheet();
        let mut toggle = false;
        let (unresolved, route_label) = self.route_status();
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
        } else if self.no_selection() {
            "未選択".into()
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
        } else if let Some(label) = route_label {
            label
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
            let (copy_key, alt) = if mac { ("⌘", "Option") } else { ("Ctrl", "Alt") };
            let dynamic;
            let hint: &str = if let Some(title) = wiring {
                let next = if matches!(self.view.drag, Some(canvas::Gesture::Handle(..))) {
                    "離して既存線を調整"
                } else if matches!(self.view.drag, Some(canvas::Gesture::Wire(..))) {
                    "終点で離す"
                } else if self.view.wire.is_some() {
                    "終点をクリック"
                } else {
                    "始点と終点を順にクリック、またはドラッグ"
                };
                dynamic = format!("Esc で終了   {title}   {next}");
                &dynamic
            } else if self.view.inline.is_some() {
                dynamic = format!("Enter で確定   {alt}+Enter で改行   Esc でキャンセル");
                &dynamic
            } else if self.extending {
                "選択範囲を拡張中   矢印またはクリックで拡張   F8 で終了"
            } else if self.view.wire.is_some() {
                "終点をクリック   Esc で中止"
            } else {
                match self.tool {
                    Tool::Draw(Kind::Trunk) => "ドラッグでトランク枠を描く   Esc で中止",
                    Tool::Select if matches!(self.view.drag, Some(canvas::Gesture::Marquee(_))) =>
                        "離して選択   Esc で中止",
                    Tool::Select if self.view.object_select && !self.no_selection() =>
                        "Delete / Backspace で削除   Esc でセル選択に戻る",
                    Tool::Select if self.view.object_select =>
                        "空白からドラッグして機器や配線を囲む   Esc でセル選択に戻る",
                    Tool::Select if self.port.is_some() => {
                        dynamic = format!("「線を引く」で配線   {alt}+ドラッグでポートを移動   F2 で名前を編集");
                        &dynamic
                    }
                    Tool::Select if matches!(self.view.drag, Some(canvas::Gesture::Move(_))) => {
                        match ui.input(|i| (i.modifiers.ctrl || i.modifiers.command, i.modifiers.shift)) {
                            (true, true) => "縦横に固定してコピー   Esc で中止",
                            (true, false) => "離してコピー   Shift で縦横に固定   Esc で中止",
                            (false, true) => {
                                dynamic = format!("縦横に固定して移動   {copy_key} でコピー   Esc で中止");
                                &dynamic
                            },
                            (false, false) => {
                                dynamic = format!("離して移動   {copy_key} でコピー   Shift で縦横に固定");
                                &dynamic
                            },
                        }
                    }
                    Tool::Select if self.single().is_some_and(|id|s.shape(id).is_ok_and(|v|v.kind==Kind::Trunk)) =>
                        "枠をドラッグして移動   ハンドルでサイズ変更   F2 で枠名を編集",
                    Tool::Select if self.can_frame_links(self.selection.ids()) =>
                        "右クリックで「トランク枠を追加」   枠と線は別々に編集できます",
                    Tool::Select if self.single().is_some_and(|id| s.link(id).is_ok()) => {
                        dynamic = format!("矢印キー・ドラッグで線を移動   端点で接続を変更   {copy_key}+ドラッグでコピー");
                        &dynamic
                    },
                    Tool::Select if self.single().is_some_and(|id| s.cable(id).is_ok()) => {
                        dynamic = format!("{copy_key}+ドラッグで線をコピー   端点をドラッグして接続");
                        &dynamic
                    },
                    Tool::Select if self.single().is_some_and(|id| s.shape(id).is_ok_and(Shape::is_lan_line)) =>
                        "両端で長さを調整   線をドラッグして移動   「線を引く」でこの LAN につなぐ",
                    Tool::Select if self.single().is_some_and(|id| s.shape(id).is_ok_and(|v| v.kind.connectable())) =>
                        "四角いハンドルでサイズ変更   本体をドラッグで移動   F2 で名前を編集",
                    Tool::Select if !self.selection.ids().is_empty() => {
                        dynamic = format!("{copy_key}+ドラッグでコピー   Shift で縦横に固定   F2 で編集");
                        &dynamic
                    },
                    Tool::Select if self.view.hide_drawings => "図形を非表示中   ドラッグでセルを選択",
                    Tool::Select if self.prefs.mode != Mode::Table && s.order.is_empty()
                        && self.lib.panel == Panel::Parts && self.lib.parts == Parts::All
                        && self.lib.query.trim().is_empty() => {
                        if !self.prefs.left {
                            "左上のパネルボタンで作図ツールを表示"
                        } else if self.prefs.mode == Mode::Rough {
                            "左からアイコンを配置   「矢印でつなぐ」で接続"
                        } else {
                            "左から機器を配置   「線を引く」で配線"
                        }
                    }
                    Tool::Select if mac =>
                        "ドラッグでセルを選択   Option＋ドラッグで図形・配線を囲む",
                    Tool::Select => "ドラッグでセルを選択   Alt＋ドラッグで図形・配線を囲む",
                    Tool::Draw(Kind::Legend) => "クリックで凡例を配置   ドラッグで範囲を指定   Esc で中止",
                    Tool::Draw(Kind::Segment) => "ドラッグで LAN の長さを指定   縦方向も可   配置後に「線を引く」でつなぐ",
                    Tool::Part(_) => "クリックで配置   内部部品は配置後に右の「部品を追加」で選べます   Esc で中止",
                    Tool::Link(_) if self.prefs.mode==Mode::Rough => "始点から終点へドラッグ、または順にクリック   矢印はアイコンの移動に追従します",
                    Tool::Link(_) => "接続元から接続先へドラッグ、または順にクリック   Esc で中止",
                    _ => "クリックで配置、ドラッグで大きさを指定   Esc で中止",
                }
            };
            let space=(ui.available_width()-if unresolved > 0 { 285. } else { 225. }).max(70.);
            let mut job=eg::text::LayoutJob::simple_singleline(hint.into(),eg::FontId::proportional(12.),MUTED);
            job.wrap.max_width=space;
            job.wrap.max_rows=1;
            let text=ui.painter().layout_job(job);
            let (area,res)=ui.allocate_exact_size(text.size(),eg::Sense::hover());
            ui.painter().galley(area.min,text,MUTED);
            res.on_hover_text(hint);
            ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                ui.add_space(10.);
                let key = if mac { "⌘6" } else { "Ctrl+6" };
                let label = if self.view.hide_drawings {
                    eg::RichText::new(format!("図形を再表示   {key}")).size(12.).color(ACCENT)
                } else {
                    subtle(&format!("図形 {}   配線 {}", s.shapes.len(), s.links.len() + s.breakouts.len()))
                };
                toggle = ui.add(eg::Button::new(label).frame_when_inactive(false))
                    .on_hover_text(format!("図形と配線の表示を切り替え   {key}（保存・出力には影響しません）"))
                    .clicked();
                if unresolved > 0 && ui.add(eg::Button::new(
                        eg::RichText::new(format!("暫定経路 {unresolved}"))
                            .size(12.)
                            .color(AMBER),
                    ).frame_when_inactive(false))
                    .on_hover_text("次の暫定経路を表示します。分岐配線は入力・出力の枝ごとに1件です")
                    .clicked() {
                    AfterEdit::NextUnresolved.queue(ui);
                }
            });
        });
        if toggle {
            AfterEdit::ToggleDrawings.queue(ui);
        }
    }
}
