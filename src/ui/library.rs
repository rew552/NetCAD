use super::*;
use actions::kind_name;
use canvas::{Map, paint};
use eg::{Align2, FontId, Stroke, StrokeKind};
use widgets::*;

impl Tool {
    /// Keep only the tool type and the stable component UUID in view settings.
    fn library_key(self) -> Option<String> {
        Some(match self {
            Tool::Draw(k) => format!("shape/{k:?}"),
            Tool::Part(id) => format!("part/{id}"),
            Tool::Link(mode) => format!("link/{mode:?}"),
            Tool::Cable => "breakout".into(),
            _ => return None,
        })
    }
}

impl Settings {
    pub fn used(&mut self, tool: Tool) {
        if let Some(key) = tool.library_key() {
            self.recent.retain(|item| *item != key);
            self.recent.insert(0, key);
            self.recent.truncate(9);
        }
    }
}

fn swatch(p: &eg::Painter, tool: Tool, r: eg::Rect, color: Color) {
    let c = r.center();
    let edge = Stroke::new(1.35_f32, color);
    let fill = Color::from_rgb(230, 242, 246);
    match tool {
        Tool::Draw(Kind::Device) => glyph(p, Mark::Device, c, 28., color),
        Tool::Draw(Kind::Legend) => glyph(p, Mark::Legend, c, 24., color),
        Tool::Draw(Kind::Text) => glyph(p, Mark::Text, c, 23., color),
        Tool::Draw(Kind::Line) => {
            p.line_segment(
                [
                    r.left_bottom() + vec2(3., -4.),
                    r.right_top() + vec2(-3., 4.),
                ],
                edge,
            );
        }
        Tool::Draw(Kind::Arrow) => p.arrow(c - vec2(11., -8.), vec2(22., -16.), edge),
        Tool::Draw(Kind::Region) => {
            dashed_box(p, eg::Rect::from_center_size(c, vec2(26., 19.)), edge)
        }
        Tool::Draw(Kind::Ellipse) => {
            p.add(eg::epaint::EllipseShape {
                center: c,
                radius: vec2(13., 9.),
                fill,
                stroke: edge,
            });
        }
        Tool::Draw(Kind::Segment) => {
            p.rect(
                eg::Rect::from_center_size(c, vec2(29., 8.)),
                1.,
                ACTIVE,
                (1.3, ACCENT),
                StrokeKind::Middle,
            );
            for x in [-8., 0., 8.] {
                p.line_segment([c + vec2(x, 4.), c + vec2(x, 10.)], edge);
            }
        }
        Tool::Draw(k) => {
            p.rect(
                eg::Rect::from_center_size(c, vec2(26., 18.)),
                if k == Kind::RoundRect { 5. } else { 0. },
                fill,
                edge,
                StrokeKind::Middle,
            );
        }
        Tool::Cable => {
            p.line_segment([c - vec2(14., 0.), c + vec2(4., 0.)], (2., color));
            for dy in [-10., -5., 0., 5., 10.] {
                p.line_segment([c + vec2(1., 0.), c + vec2(3., dy)], edge);
                p.line_segment([c + vec2(3., dy), c + vec2(13., dy)], (1.5, ACCENT));
            }
        }
        Tool::Link(mode) => glyph(
            p,
            if mode == PathMode::Straight {
                Mark::Direct
            } else {
                Mark::Connect
            },
            c,
            25.,
            color,
        ),
        _ => {}
    }
}
fn section(ui: &mut Ui, label: &str, open: bool, content: impl FnOnce(&mut Ui)) {
    eg::CollapsingHeader::new(emphasis(label))
        .default_open(open)
        .id_salt(label)
        .show_unindented(ui, content);
}
fn search_box(ui: &mut Ui, query: &mut String, placeholder: &str) -> eg::Response {
    let w = ui.available_width();
    eg::Frame::new()
        .fill(PAPER)
        .stroke((1., LINE))
        .corner_radius(6.)
        .inner_margin(eg::Margin::symmetric(7, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_width(w - 16.);
                let (area, _) = ui.allocate_exact_size(Vec2::splat(16.), eg::Sense::hover());
                glyph(ui.painter(), Mark::Search, area.center(), 15., MUTED);
                let text = ui.add(
                    eg::TextEdit::singleline(query)
                        .desired_width((w - 63.).max(50.))
                        .frame(false)
                        .hint_text(placeholder),
                );
                if !query.is_empty() && ui.add(eg::Button::new("×").frame(false).small()).clicked()
                {
                    query.clear();
                }
                text
            })
            .inner
        })
        .inner
}
impl App {
    pub fn library(&mut self, ui: &mut Ui) {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            let w = (ui.available_width() - 5.) / 3.;
            for (tab, label) in [
                (Panel::Parts, "部品"),
                (Panel::Styles, "書式"),
                (Panel::Objects, "一覧"),
            ] {
                if toggle(ui, label, tab == self.lib.panel, w) {
                    self.lib.panel = tab;
                }
            }
        });
        if self.lib.panel == Panel::Objects {
            self.object_list(ui);
            return;
        }
        let is_style = self.lib.panel == Panel::Styles;
        let search = search_box(
            ui,
            &mut self.lib.query,
            if is_style {
                "定義を検索"
            } else {
                "部品名・略称で検索"
            },
        );
        if self.focus_next && self.focus == Focus::Left {
            search.request_focus();
            self.focus_next = false;
        }
        if search.has_focus() {
            self.focus = Focus::Left;
        }
        if !is_style {
            if search.changed() {
                self.lib.parts = Parts::All;
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                ui.spacing_mut().button_padding.x = 4.;
                let compact = ui.available_width() < 204.;
                if compact {
                    ui.spacing_mut().button_padding.x = 2.5;
                }
                for (kind, name, help) in [
                    (
                        Parts::All,
                        if self.lib.query.is_empty() {
                            "汎用"
                        } else {
                            "全体"
                        },
                        "汎用部品と作図ツール。検索はすべての部品集が対象",
                    ),
                    (
                        Parts::Templates,
                        "構成",
                        "機器や配線をまとめて置ける汎用テンプレート",
                    ),
                    (
                        Parts::Products,
                        "製品別",
                        "製品別の部品集と構成テンプレート",
                    ),
                    (
                        Parts::Mine,
                        if compact { "自作" } else { "マイ部品" },
                        "自作・取り込んだ部品",
                    ),
                    (Parts::Recent, "最近", "最近使った部品"),
                    (
                        Parts::Favorites,
                        if ui.available_width() >= 258. {
                            "お気に入り"
                        } else {
                            "★"
                        },
                        "お気に入り",
                    ),
                ] {
                    if ui
                        .selectable_label(
                            self.lib.parts == kind,
                            eg::RichText::new(name).size(11.5),
                        )
                        .on_hover_text(help)
                        .clicked()
                    {
                        self.lib.parts = kind;
                        self.lib.query.clear();
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.menu_button("部品集", |ui| self.parts_menu(ui))
                    .response
                    .on_hover_text("部品の登録、インポート、エクスポート");
                if !self.selection.ids().is_empty() {
                    if ui
                        .small_button("＋ 登録")
                        .on_hover_text("選択した機器と内部の構成を部品として登録")
                        .clicked()
                    {
                        self.register_selection();
                    }
                } else if self.sheet().empty() {
                    if ui
                        .link("作例を開く")
                        .on_hover_text(
                            "冗長ネットワーク・ラック・仮想基盤・ストレージなど 9 シート",
                        )
                        .clicked()
                    {
                        self.request(Next::Infrastructure);
                    }
                } else if ui
                    .link("取り込む…")
                    .on_hover_text("部品集をインポート")
                    .clicked()
                {
                    self.import_parts();
                }
            });
        }
        ui.add_space(2.);
        eg::ScrollArea::vertical()
            .id_salt((
                "library",
                self.lib.panel as u8,
                self.prefs.mode as u8,
                self.lib.parts as u8,
                !self.lib.query.is_empty(),
            ))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if is_style {
                    self.presets(ui)
                } else {
                    self.parts(ui)
                }
            });
    }
    fn tiles(&mut self, ui: &mut Ui, label: &str, tools: &[(Tool, &str)]) {
        let query = self.lib.query.to_lowercase();
        let matches: Vec<_> = tools
            .iter()
            .copied()
            .filter(|(_, name)| {
                name.to_lowercase().contains(&query) || label.to_lowercase().contains(&query)
            })
            .collect();
        if matches.is_empty() {
            return;
        }
        section(
            ui,
            label,
            label != "基本図形" || !query.is_empty(),
            |ui| {
                let n = if ui.available_width() >= 252. { 4 } else { 3 };
                let w = (ui.available_width() - 4. * (n - 1) as f32) / n as f32;
                ui.spacing_mut().item_spacing = vec2(4., 4.);
                for row in matches.chunks(n) {
                    ui.horizontal(|ui| {
                        for &(tool, name) in row {
                            let (area, response) =
                                ui.allocate_exact_size(vec2(w, 58.), eg::Sense::click_and_drag());
                            let active = self.tool == tool;
                            let p = ui.painter();
                            let bg = if active {
                                ACTIVE
                            } else if response.hovered() {
                                Color::from_rgb(237, 244, 248)
                            } else {
                                Color::WHITE
                            };
                            p.rect(
                                area,
                                6.,
                                bg,
                                if active {
                                    Stroke::new(1.0_f32, ACCENT)
                                } else {
                                    Stroke::NONE
                                },
                                StrokeKind::Inside,
                            );
                            swatch(
                                p,
                                tool,
                                eg::Rect::from_center_size(
                                    area.center_top() + vec2(0., 19.),
                                    Vec2::splat(31.),
                                ),
                                if active {
                                    ACCENT
                                } else {
                                    Color::from_rgb(45, 82, 110)
                                },
                            );
                            let short = match name {
                                "ストレージ" => "ストレージ",
                                "チーミング" => "Team",
                                "仮想マシン" => "仮想機器",
                                _ => name,
                            };
                            let size = (w / (short.chars().count() as f32 + 0.25)).clamp(10., 11.7);
                            p.text(
                                area.center_bottom() - vec2(0., 13.),
                                Align2::CENTER_CENTER,
                                short,
                                FontId::proportional(size),
                                if active { ACCENT } else { INK },
                            );
                            if let Some(key) = tool.library_key() {
                                let saved = self.prefs.favorites.contains(&key);
                                if saved {
                                    p.circle_filled(area.right_top() + vec2(-7., 7.), 2.7, AMBER);
                                }
                                response.context_menu(|ui| {
                                    if menu(
                                        ui,
                                        if saved {
                                            "お気に入りから外す"
                                        } else {
                                            "お気に入りに追加"
                                        },
                                        "",
                                    ) {
                                        if saved {
                                            self.prefs.favorites.retain(|k| *k != key);
                                        } else {
                                            self.prefs.favorites.push(key);
                                        }
                                    }
                                });
                            }
                            if response.clicked() {
                                if tool == Tool::Draw(Kind::Legend) {
                                    self.legend_dialog(None, false);
                                } else if tool == Tool::Cable {
                                    self.modal(Dialog::Cable(self.lib.cable.clone()));
                                } else {
                                    self.use_tool(tool);
                                }
                            }
                            if response.drag_started_by(eg::PointerButton::Primary)
                                && !matches!(tool, Tool::Draw(Kind::Legend))
                            {
                                self.use_tool(tool);
                                self.view.drop = Some(tool);
                            }
                            response.on_hover_text(format!(
                                "{name}  クリックして配置\n右クリックでお気に入りを変更"
                            ));
                        }
                    });
                }
            },
        );
    }
    fn parts(&mut self, ui: &mut Ui) {
        if self.prefs.mode == Mode::Table
            && self.lib.query.is_empty()
            && self.lib.parts == Parts::All
        {
            section(ui, "表の編集", true, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("結合 / 解除").clicked() {
                        self.merge();
                    }
                    ui.menu_button("罫線", |ui| self.border_menu(ui));
                    if ui.button("下へ展開").clicked() {
                        self.repeat(Repeatable::Repeat(Axis::Row, 1, 0, false));
                    }
                    if ui.button("右へ展開").clicked() {
                        self.repeat(Repeatable::Repeat(Axis::Column, 1, 0, false));
                    }
                    if ui.button("行を挿入").clicked() {
                        self.space(Axis::Row, 1);
                    }
                    if ui.button("列を挿入").clicked() {
                        self.space(Axis::Column, 1);
                    }
                });
            });
        }
        let network = matches!(self.prefs.mode, Mode::Logical | Mode::Physical);
        let special = [
            (Tool::Draw(Kind::Device), "機器"),
            (Tool::Draw(Kind::Segment), "セグメント"),
            (Tool::Link(PathMode::Orthogonal), "接続"),
            (Tool::Link(PathMode::Straight), "直線接続"),
            (Tool::Cable, "分岐"),
            (Tool::Draw(Kind::Legend), "凡例"),
        ];
        let common = [
            Kind::Rectangle,
            Kind::RoundRect,
            Kind::Ellipse,
            Kind::Line,
            Kind::Arrow,
            Kind::Text,
            Kind::Region,
        ]
        .map(|k| (Tool::Draw(k), kind_name(k)));
        let all = self.catalog.all.clone();
        let query = self.lib.query.trim().to_owned();
        if matches!(self.lib.parts, Parts::Favorites | Parts::Recent) {
            let favorites = self.lib.parts == Parts::Favorites;
            let keys = if favorites {
                &self.prefs.favorites
            } else {
                &self.prefs.recent
            };
            let items: Vec<_> = keys
                .iter()
                .filter_map(|key| {
                    special
                        .iter()
                        .chain(&common)
                        .find(|(t, _)| t.library_key().as_ref() == Some(key))
                        .copied()
                })
                .collect();
            let parts: Vec<_> = keys
                .iter()
                .filter_map(|key| {
                    key.strip_prefix("part/")
                        .and_then(|s| Id::parse_str(s).ok())
                })
                .filter_map(|id| all.get(id))
                .collect();
            if items.is_empty() && parts.is_empty() {
                ui.label(subtle(if favorites {
                    "部品の星をクリックするとここに表示されます。"
                } else {
                    "配置した部品がここに表示されます。"
                }));
            }
            for p in parts {
                self.part_row(ui, p);
            }
            self.tiles(ui, "作図ツール", &items);
            return;
        }
        if self.lib.parts == Parts::Products && query.is_empty() {
            ui.label(subtle("製品別の部品集"));
            for i in 0..self.catalog.products.len() {
                let pack = &self.catalog.products[i];
                let name = pack.name;
                let members = pack.members.clone();
                eg::CollapsingHeader::new(emphasis(name))
                    .id_salt(("product", name))
                    .show_unindented(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(subtle(&format!("{} 点", members.len())));
                            if ui.link("部品集を書き出す…").clicked() {
                                self.export_selection(members.clone());
                            }
                        });
                        for &id in &members {
                            if let Some(p) = all.get(id) {
                                self.part_row(ui, p);
                            }
                        }
                    });
            }
            return;
        }
        if self.lib.parts == Parts::Mine {
            let mut any = false;
            for p in all.parts.iter().filter(|p| p.matches(&query)) {
                if !self.catalog.custom(p.id()) {
                    continue;
                }
                self.part_row(ui, p);
                any = true;
            }
            if !any {
                ui.label(subtle(
                    "図面の機器を選び「部品として登録」で再利用できます。",
                ));
                if ui.button("部品集をインポート…").clicked() {
                    self.import_parts();
                }
            }
            return;
        }
        let templates = self.lib.parts == Parts::Templates;
        if templates {
            ui.label(subtle("構成テンプレート"));
        } else {
            self.tiles(ui, "機器と配線", &special);
            if !network && query.is_empty() {
                self.tiles(ui, "基本図形", &common);
            }
        }
        let mut categories: Vec<(&str, Vec<&parts::Part>)> = vec![];
        let matches = if query.is_empty() {
            all.parts[..self.catalog.generic_count]
                .iter()
                .filter(|p| !templates || p.is_template())
                .map(|p| (p, None))
                .collect()
        } else {
            self.catalog.search(&all, &query)
        };
        for (p, group) in matches {
            let name = group.unwrap_or(&p.category);
            if let Some((_, items)) = categories.iter_mut().find(|(cat, _)| *cat == name) {
                items.push(p);
            } else {
                categories.push((name, vec![p]));
            }
        }
        if !query.is_empty() {
            let count: usize = categories.iter().map(|(_, ps)| ps.len()).sum();
            ui.label(subtle(&format!("部品  {count} 件")));
        }
        for (index, (name, items)) in categories.into_iter().enumerate() {
            let open = templates || !query.is_empty() || index == 0;
            let id =
                ui.make_persistent_id(("catalog", name, self.lib.parts as u8, !query.is_empty()));
            eg::CollapsingHeader::new(emphasis(&format!("{name}   {}", items.len())))
                .id_salt(id)
                .default_open(open)
                .show_unindented(ui, |ui| {
                    for p in items {
                        self.part_row(ui, p);
                    }
                });
        }
        if templates {
            return;
        }
        if network || !query.is_empty() {
            self.tiles(ui, "基本図形", &common);
        }
        if network && query.is_empty() {
            self.preset_section(
                ui,
                if self.prefs.mode == Mode::Logical {
                    Category::Network
                } else {
                    Category::Physical
                },
                true,
            );
        }
        ui.separator();
        let doc = self.edit().snapshot();
        for asset in &doc.assets {
            if asset
                .name
                .to_lowercase()
                .contains(&self.lib.query.to_lowercase())
                && ui
                    .selectable_label(self.tool == Tool::Asset(asset.id), &asset.name)
                    .clicked()
            {
                self.use_tool(Tool::Asset(asset.id));
            }
        }
        if ui.button("＋  SVG を追加").clicked() {
            self.import_asset();
        }
    }
    fn presets(&mut self, ui: &mut Ui) {
        if ui.button("＋  定義を作成").clicked() {
            self.new_preset(false);
        }
        if self.lib.style.is_some() && ui.button("描画用の定義を解除").clicked() {
            self.lib.style = None;
        }
        let cats = if self.prefs.mode == Mode::Physical {
            [Category::Physical, Category::Network, Category::Format]
        } else {
            [Category::Network, Category::Physical, Category::Format]
        };
        for category in cats {
            self.preset_section(ui, category, false);
        }
        let doc = self.edit().snapshot();
        if doc.presets.iter().any(|p| p.hidden) {
            section(ui, "非表示", false, |ui| {
                for p in doc.presets.iter().filter(|p| p.hidden) {
                    ui.horizontal(|ui| {
                        ui.label(&p.name);
                        if ui.small_button("再表示").clicked() {
                            let mut preset = p.clone();
                            preset.hidden = false;
                            self.exec(Command::UpdatePreset {
                                preset,
                                confirm: false,
                            });
                        }
                    });
                }
            });
        }
    }
    fn preset_section(&mut self, ui: &mut Ui, cat: Category, short: bool) {
        let doc = self.edit().snapshot();
        let label = match cat {
            Category::Network => "ネットワーク定義",
            Category::Physical => "物理リンク",
            Category::Format => "共通書式",
        };
        let query = self.lib.query.to_lowercase();
        let choices = doc.presets.iter().filter(|p| {
            p.category == cat
                && !p.hidden
                && (p.name.to_lowercase().contains(&query)
                    || p.attrs.values().any(|v| v.to_lowercase().contains(&query)))
        });
        section(ui, label, true, |ui| {
            ui.spacing_mut().item_spacing.y = 3.;
            for preset in choices.take(if short { 7 } else { usize::MAX }) {
                let active = self.lib.style == Some(preset.id);
                ui.push_id(preset.id, |ui| {
                    ui.horizontal(|ui| {
                        let w = ui.available_width() - 37.;
                        let (r, response) =
                            ui.allocate_exact_size(vec2(w, 27.), eg::Sense::click());
                        if active || response.hovered() {
                            ui.painter()
                                .rect_filled(r, 5., if active { ACTIVE } else { PAPER });
                        }
                        let c = rgb(preset.style.stroke.as_deref().unwrap_or(render::EDGE));
                        let a = r.left_center() + vec2(7., 0.);
                        line(
                            ui.painter(),
                            a,
                            a + vec2(30., 0.),
                            Stroke::new(preset.style.width.unwrap_or(2) as f32, c),
                            preset.style.dashed.unwrap_or(false),
                        );
                        ui.painter_at(r).text(
                            a + vec2(39., 0.),
                            Align2::LEFT_CENTER,
                            &preset.name,
                            FontId::proportional(12.5),
                            INK,
                        );
                        if response
                            .on_hover_text(if self.selection.ids().is_empty() {
                                "次に作成する図形・配線へ適用"
                            } else {
                                "選択中の図形・配線へ適用"
                            })
                            .clicked()
                        {
                            if self.selection.ids().is_empty() {
                                self.lib.style = if active { None } else { Some(preset.id) };
                            } else {
                                self.repeat(Repeatable::Preset(preset.id));
                            }
                        }
                        let r = button(ui, Mark::Edit, "", "定義を編集", false);
                        if r.clicked() {
                            self.modal(Dialog::Preset(Box::new(preset.clone()), false));
                        }
                    })
                });
            }
            if short && ui.link("すべての定義を表示").clicked() {
                self.lib.panel = Panel::Styles;
            }
        });
    }
    pub fn new_preset(&mut self, selection: bool) {
        let mut p = Preset {
            id: Id::new_v4(),
            category: if self.prefs.mode == Mode::Physical {
                Category::Physical
            } else {
                Category::Network
            },
            name: String::new(),
            style: render::stroke("#1771AB", 2),
            ..Default::default()
        };
        if selection {
            p.style = self.current_style();
            if let Some(id) = self.single() {
                let s = self.sheet();
                if let Ok(x) = s.shape(id) {
                    p.attrs = self.edit().doc().attributes(x.preset, &x.attrs);
                    p.name = x.name.clone();
                    if x.kind != Kind::Segment {
                        p.category = Category::Format;
                    }
                } else if let Ok(x) = s.link(id) {
                    p.attrs = self.edit().doc().attributes(x.preset, &x.attrs);
                    p.name = x.name.clone();
                    if p.attrs.contains_key("speed") {
                        p.category = Category::Physical;
                    }
                }
            }
        }
        self.modal(Dialog::Preset(Box::new(p), true));
    }
}

impl App {
    fn object_list(&mut self, ui: &mut Ui) {
        let response = search_box(ui, &mut self.lib.find, "シート内を検索");
        if response.has_focus() {
            self.focus = Focus::Left;
        }
        if self.lib.focus_search || self.focus_next && self.focus == Focus::Left {
            self.focus = Focus::Left;
            self.focus_next = false;
            response.request_focus();
            self.lib.focus_search = false;
        }
        ui.checkbox(&mut self.lib.replacing, "選択範囲を置換");
        if self.lib.replacing {
            ui.add(
                eg::TextEdit::singleline(&mut self.lib.replace)
                    .desired_width(f32::INFINITY)
                    .hint_text("置換後の文字列"),
            );
            if ui
                .add_enabled(!self.lib.find.is_empty(), eg::Button::new("選択範囲で置換"))
                .clicked()
            {
                self.exec(Command::Replace {
                    selection: self.selection.clone(),
                    from: self.lib.find.clone(),
                    to: self.lib.replace.clone(),
                });
            }
        }
        let doc = self.edit().snapshot();
        let sheet = &doc.sheets[self.index()];
        let query = self.lib.find.to_lowercase();
        let mut rows = vec![];
        let mut add = |kind: &str,
                       id: Option<Id>,
                       port: Option<Id>,
                       at: Point,
                       name: &str,
                       detail: String| {
            if query.is_empty()
                || [kind, name, &detail]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&query))
            {
                rows.push((kind.to_owned(), id, port, at, name.to_owned(), detail));
            }
        };
        let detail = |preset: Option<Id>, attrs: &Attributes| {
            let mut values = doc
                .attributes(preset, attrs)
                .into_values()
                .collect::<Vec<_>>();
            if let Some(id) = preset
                && let Ok(p) = doc.preset(id)
            {
                values.insert(0, p.name.clone());
            }
            values.join("  ")
        };
        for s in &sheet.shapes {
            let path = properties::structure::path_name(sheet, s);
            let mut info = detail(s.preset, &s.attrs);
            if let Some(parent) = s.parent.and_then(|id| sheet.shape(id).ok()) {
                info = format!(
                    "{}  {info}",
                    properties::structure::path_name(sheet, parent)
                );
            }
            for entry in &s.entries {
                info.push_str("  ");
                info.push_str(&doc.entry_info(entry).0);
            }
            add(
                kind_name(s.kind),
                Some(s.id),
                None,
                s.bounds.origin(),
                &s.name,
                info,
            );
            for (p, slot) in s.ports.iter().zip(s.port_layout()) {
                add(
                    "ポート",
                    Some(s.id),
                    Some(p.id),
                    slot.bounds.origin(),
                    &p.name,
                    format!(
                        "{}  {}  {}",
                        path,
                        actions::side_name(p.side),
                        p.transceiver
                    ),
                );
            }
        }
        for l in &sheet.links {
            let mut info = detail(l.preset, &l.attrs);
            for id in &l.trunk {
                info.push_str("  ");
                info.push_str(&detail(Some(*id), &Attributes::new()));
            }
            let ends = format!(
                "{} → {}",
                properties::links::endpoint_label(sheet, &l.start),
                properties::links::endpoint_label(sheet, &l.end)
            );
            add(
                l.relation.title(),
                Some(l.id),
                None,
                l.route.points[0],
                &l.name,
                format!("{ends}  {info}"),
            );
        }
        for b in &sheet.breakouts {
            add(
                "分岐",
                Some(b.id),
                None,
                b.junction,
                &b.name,
                format!(
                    "{}  {}",
                    b.ends()
                        .map(|leg| properties::links::endpoint_label(sheet, &leg.end))
                        .collect::<Vec<_>>()
                        .join("  /  "),
                    detail(b.preset, &b.attrs)
                ),
            );
        }
        if !query.is_empty() {
            for c in &sheet.cells {
                if !c.text.is_empty() {
                    add("セル", None, None, c.at, &c.text, cell_name(c.at));
                }
            }
        }
        ui.label(subtle(&format!("{} 件", rows.len())));
        eg::ScrollArea::vertical()
            .id_salt("objects")
            .auto_shrink([false, false])
            .show_rows(ui, 43., rows.len(), |ui, range| {
                for i in range {
                    let (kind, id, port, at, name, info) = &rows[i];
                    let active = id.is_some() && self.single() == *id && self.port == *port;
                    let (r, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 43.), eg::Sense::click());
                    let p = ui.painter_at(r);
                    if active || response.hovered() {
                        p.rect_filled(r, 4., if active { ACTIVE } else { PAPER });
                    }
                    p.text(
                        r.left_top() + vec2(5., 11.),
                        Align2::LEFT_CENTER,
                        if name.is_empty() { kind } else { name },
                        FontId::proportional(13.),
                        INK,
                    );
                    p.text(
                        r.left_top() + vec2(5., 31.),
                        Align2::LEFT_CENTER,
                        format!("{kind}  {info}"),
                        FontId::proportional(11.5),
                        MUTED,
                    );
                    if response
                        .on_hover_text(format!("{kind}  {name}\n{info}\n{}", cell_name(*at)))
                        .clicked()
                    {
                        self.use_tool(Tool::Select);
                        if let Some(id) = id {
                            self.objects(vec![*id], *port);
                        } else {
                            self.cell(*at, false);
                        }
                        self.focus_selection();
                    }
                }
            });
    }
}

impl App {
    fn part_row(&mut self, ui: &mut Ui, part: &parts::Part) {
        let id = part.id();
        let tool = Tool::Part(id);
        let key = tool.library_key().unwrap();
        let active = self.tool == tool;
        let saved = self.prefs.favorites.contains(&key);
        let custom = self.catalog.custom(id);
        let (rect, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), if custom { 44. } else { 32. }),
            eg::Sense::hover(),
        );
        let (main, star) = rect.split_left_right_at_x(rect.right() - 24.);
        let response = ui.interact(
            main,
            ui.id().with(("place", id)),
            eg::Sense::click_and_drag(),
        );
        let mark = ui.interact(star, ui.id().with(("star", id)), eg::Sense::click());
        let p = ui.painter();
        let hover = response.hovered() || mark.hovered();
        if active || hover {
            p.rect_filled(rect, 5., if active { ACTIVE } else { PAPER });
        }
        let shape = &part.drawing.shapes[0];
        let color = if active {
            ACCENT
        } else {
            shape
                .style
                .stroke
                .as_deref()
                .filter(|s| *s != "none")
                .map(rgb)
                .unwrap_or(MUTED)
        };
        let icon = eg::Rect::from_center_size(main.left_center() + vec2(16., 0.), Vec2::splat(24.));
        if !shape.icon.is_empty() {
            let map = Map::new(icon, Vec2::ZERO, 1.);
            for item in render::symbol(&shape.icon, render::frame(0., 0., 24., 24.), &hex(color)) {
                paint::primitive(p, map, &item, None);
            }
        } else {
            swatch(p, Tool::Draw(shape.kind), icon, color);
        }
        let x = main.left() + 35.;
        let name = part.name();
        let mut job = eg::text::LayoutJob::simple_singleline(
            name.into(),
            FontId::proportional(12.5),
            if active { ACCENT } else { INK },
        );
        job.wrap.max_width = (main.right() - x).max(24.);
        job.wrap.max_rows = 1;
        let text = p.layout_job(job);
        p.galley(
            pos2(
                x,
                main.center().y - text.size().y / 2. - if custom { 8. } else { 0. },
            ),
            text,
            INK,
        );
        if custom {
            p.text(
                pos2(x, main.center().y + 10.),
                Align2::LEFT_CENTER,
                self.catalog.source(part),
                FontId::proportional(10.5),
                ACCENT,
            );
        }
        if !hover && !saved && (part.is_template() || !shape.ports.is_empty()) {
            p.text(
                star.center(),
                Align2::CENTER_CENTER,
                if part.is_template() {
                    format!("{}点", part.drawing.shapes.len())
                } else {
                    format!("{}P", shape.ports.len())
                },
                FontId::proportional(10.5),
                MUTED,
            );
        }
        if hover || saved {
            p.text(
                star.center(),
                Align2::CENTER_CENTER,
                if saved { "★" } else { "☆" },
                FontId::proportional(15.),
                if saved { AMBER } else { MUTED },
            );
        }
        let favorite = if saved {
            "お気に入りから外す"
        } else {
            "お気に入りに追加"
        };
        let mut toggle = mark.on_hover_text(favorite).clicked();
        response.context_menu(|ui| {
            toggle |= menu(ui, favorite, "");
            ui.separator();
            if menu(
                ui,
                if custom {
                    "部品を編集…"
                } else {
                    "マイ部品として保存…"
                },
                "",
            ) {
                self.edit_part(part.clone(), custom);
            }
            if menu(ui, "部品集に書き出す…", "") {
                self.export_parts(Some(id));
            }
            if custom && menu(ui, "マイ部品から削除…", "") {
                self.modal(Dialog::Library(LibraryAction::Remove(id)));
            }
        });
        if toggle {
            if saved {
                self.prefs.favorites.retain(|k| *k != key);
            } else {
                self.prefs.favorites.push(key);
            }
        }
        if response.clicked() {
            self.use_tool(tool);
        }
        if response.drag_started_by(eg::PointerButton::Primary) {
            self.use_tool(tool);
            self.view.drop = Some(tool);
        }
        response.on_hover_ui(|ui| {
            ui.set_width(268.);
            ui.label(emphasis(name));
            ui.label(subtle(&format!(
                "{}    ·    {}",
                part.category,
                self.catalog.source(part)
            )));
            catalog::preview(ui, part, 154.);
            let d = &part.drawing;
            let ports: usize = d.shapes.iter().map(|s| s.ports.len()).sum();
            let r = part.bounds();
            ui.label(subtle(&format!(
                "{} × {} セル    {} ポート    追加候補 {}",
                r.w,
                r.h,
                ports,
                part.additions.len()
            )));
            if part.is_template() {
                ui.label(subtle(&format!(
                    "部品 {} 点    接続 {} 本    一括配置後に個別編集",
                    d.shapes.len(),
                    d.links.len()
                )));
            }
            ui.label(subtle("クリックまたはドラッグで配置"));
        });
    }
}
