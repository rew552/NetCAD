use super::*;
use actions::{ICONS, kind_name};
use canvas::{Map, paint};
use eg::{Align2, FontId, Stroke, StrokeKind};
use widgets::*;

impl Tool {
    /// Only stock tools have stable, application-wide keys.
    fn library_key(self) -> Option<String> {
        Some(match self {
            Tool::Draw(k) => format!("shape/{k:?}"),
            Tool::Icon(k) => format!("icon/{k}"),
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
        Tool::Icon(key) => {
            let map = Map::new(r, Vec2::ZERO, 1.);
            for part in render::symbol(
                key,
                render::frame(0., 0., r.width(), r.height()),
                &hex(color),
            ) {
                paint::primitive(p, map, &part, None);
            }
        }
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
                "部品を検索"
            },
        );
        if !is_style {
            if search.changed() {
                self.lib.parts = Parts::All;
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                for (kind, name) in [
                    (Parts::All, "すべて"),
                    (Parts::Recent, "最近"),
                    (Parts::Favorites, "お気に入り"),
                ] {
                    if ui
                        .selectable_label(
                            self.lib.parts == kind,
                            eg::RichText::new(name).size(11.5),
                        )
                        .clicked()
                    {
                        self.lib.parts = kind;
                        self.lib.query.clear();
                    }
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
            .filter(|(tool, name)| {
                name.to_lowercase().contains(&query)
                    || label.to_lowercase().contains(&query)
                    || matches!(tool,Tool::Icon(k) if k.contains(&query))
            })
            .collect();
        if matches.is_empty() {
            return;
        }
        section(ui, label, true, |ui| {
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
        });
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
        let icons: Vec<_> = ICONS.iter().map(|&(k, n)| (Tool::Icon(k), n)).collect();
        if self.lib.parts != Parts::All {
            let (keys, title, empty) = if self.lib.parts == Parts::Favorites {
                (
                    &self.prefs.favorites,
                    "お気に入り",
                    "部品を右クリックしてお気に入りに追加できます。",
                )
            } else {
                (
                    &self.prefs.recent,
                    "最近使った部品",
                    "配置した部品がここに表示されます。",
                )
            };
            let catalog = special.iter().chain(&common).chain(&icons);
            let items: Vec<_> = keys
                .iter()
                .filter_map(|key| {
                    catalog
                        .clone()
                        .find(|(tool, _)| tool.library_key().as_ref() == Some(key))
                        .copied()
                })
                .collect();
            if items.is_empty() {
                ui.label(subtle(empty));
            } else {
                self.tiles(ui, title, &items);
            }
            return;
        }
        if network {
            self.tiles(ui, "機器と配線", &special);
            if self.lib.query.is_empty() {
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
        }
        self.tiles(ui, "基本図形", &common);
        self.tiles(ui, "ネットワーク", &icons[..5]);
        if !network {
            self.tiles(ui, "機器と配線", &special);
        }
        self.tiles(ui, "サーバーと端末", &icons[5..10]);
        self.tiles(ui, "設備", &icons[10..]);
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
        if self.lib.focus_search {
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
            let mut info = detail(s.preset, &s.attrs);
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
                        s.name,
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
            add("リンク", Some(l.id), None, l.route.points[0], &l.name, info);
        }
        for b in &sheet.breakouts {
            add(
                "分岐",
                Some(b.id),
                None,
                b.junction,
                &b.name,
                detail(b.preset, &b.attrs),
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
