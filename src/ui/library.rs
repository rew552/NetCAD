mod gallery;
mod objects;
use super::*;
use actions::kind_name;
use canvas::paint;
use eg::{Align2, FontId, Stroke, StrokeKind};
use properties::forms::text_input;
use widgets::*;

impl Tool {
    /// Keep only the tool type and the stable component UUID in view settings.
    fn library_key(self) -> Option<String> {
        Some(match self {
            Tool::Draw(k) => format!("shape/{k:?}"),
            Tool::AutoShape(auto) => format!("preset/{}", auto.office()),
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
    let edge = Stroke::new(1.4_f32, color);
    let scale = (r.width() / 26.).clamp(0.5, 1.);
    let fill = Color::from_rgb(230, 242, 246);
    match tool {
        Tool::AutoShape(auto) => paint::preset(p, r.shrink(0.6), auto, fill, edge, false),
        Tool::Draw(Kind::Device) => glyph(p, Mark::Device, c, 28., color),
        Tool::Draw(Kind::Legend) => glyph(p, Mark::Legend, c, 24., color),
        Tool::Draw(Kind::Text) => glyph(p, Mark::Text, c, 23. * scale, color),
        Tool::Draw(Kind::Line) => {
            p.line_segment(
                [
                    r.left_bottom() + vec2(3., -4.),
                    r.right_top() + vec2(-3., 4.),
                ],
                edge,
            );
        }
        Tool::Draw(Kind::Arrow) => {
            p.arrow(c - vec2(11., -8.) * scale, vec2(22., -16.) * scale, edge)
        }
        Tool::Draw(Kind::Region) => dashed_box(
            p,
            eg::Rect::from_center_size(c, vec2(26., 19.) * scale),
            edge,
        ),
        Tool::Draw(Kind::Ellipse) => {
            p.add(eg::epaint::EllipseShape {
                center: c,
                radius: vec2(13., 9.) * scale,
                fill,
                stroke: edge,
            });
        }
        Tool::Draw(Kind::Segment) => glyph(p, Mark::Segment, c, 24., color),
        Tool::Draw(k) => {
            p.rect(
                eg::Rect::from_center_size(c, vec2(26., 18.) * scale),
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
    let section = eg::CollapsingHeader::new(emphasis(label))
        .default_open(open)
        .id_salt(label)
        .show_unindented(ui, content);
    // Reveal the newly opened choices below the fold. Stop following the
    // header once expansion ends so a user can scroll long lists freely.
    if !open
        && (section.header_response.clicked() || !section.fully_open())
        && let Some(body) = section.body_response
        && eg::collapsing_header::CollapsingState::load(ui.ctx(), section.header_response.id)
            .is_some_and(|s| s.is_open())
    {
        ui.scroll_to_rect(
            section.header_response.rect.union(body.rect),
            Some(eg::Align::TOP),
        );
    }
}
fn search_box(ui: &mut Ui, query: &mut String, placeholder: &str) -> eg::Response {
    let w = ui.available_width();
    let frame = eg::Frame::new()
        .fill(Color::WHITE)
        .stroke((1., LINE))
        .corner_radius(6.)
        .inner_margin(eg::Margin::symmetric(7, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_width(w - 16.);
                let (area, _) = ui.allocate_exact_size(Vec2::splat(16.), eg::Sense::hover());
                glyph(ui.painter(), Mark::Search, area.center(), 15., MUTED);
                // TextEdit changes the query mid-frame. Use the same layout on both
                // sides of the edit so the first keystroke cannot widen the panel.
                let show_clear = !query.is_empty();
                let available = ui.available_width()
                    - if show_clear {
                        20. + ui.spacing().item_spacing.x
                    } else {
                        0.
                    };
                let hint = match placeholder {
                    "図形・機器・配線を検索" if available < 108. => "検索",
                    "図形・機器・配線を検索" if available < 134. => "図形・機器・配線",
                    "定義名・値で検索" if available < 110. => "定義を検索",
                    _ => placeholder,
                };
                let id = ui.make_persistent_id(("search", placeholder));
                let margin = eg::Margin::symmetric(1, 2);
                let mut text = text_input(ui, id, |ui| {
                    ui.add(
                        eg::TextEdit::singleline(query)
                            .id(id)
                            .desired_width((available - margin.sum().x).floor().max(50.))
                            .margin(margin)
                            .frame(false)
                            .hint_text(hint),
                    )
                })
                .on_hover_text(placeholder);
                if show_clear
                    && ui
                        .add_sized([20., 20.], eg::Button::new("×").frame(false).small())
                        .on_hover_text("検索をクリア")
                        .clicked()
                {
                    query.clear();
                    text.mark_changed();
                    text.request_focus();
                }
                text
            })
            .inner
        });
    if frame.inner.has_focus() {
        ui.painter()
            .rect_stroke(frame.response.rect, 6., (1.5, ACCENT), StrokeKind::Inside);
    }
    frame.inner
}
fn is_standard_name(name: &str) -> bool {
    static NAMES: std::sync::LazyLock<std::collections::HashSet<String>> =
        std::sync::LazyLock::new(|| {
            netcad::palette::defaults()
                .into_iter()
                .map(|p| p.name)
                .collect()
        });
    NAMES.contains(name)
}

fn purpose_only(p: &Preset) -> bool {
    p.category == Category::Network
        && ["vlan", "subnet"]
            .iter()
            .all(|key| p.attribute(key).is_none_or(|v| v.trim().is_empty()))
}

fn preset_match(doc: &Document, p: &Preset, q: &str) -> bool {
    if q.is_empty() {
        return true;
    }
    let attrs = p.attrs.values().cloned().collect::<Vec<_>>().join(" ");
    let text = format!(
        "{} {} {attrs} {}",
        doc.preset_title(p),
        category_name(p.category),
        preset_detail(p).replace(' ', "")
    )
    .to_lowercase();
    q.to_lowercase()
        .split_whitespace()
        .all(|term| text.contains(term))
}
pub(super) fn category_name(cat: Category) -> &'static str {
    match cat {
        Category::Physical => "リンク速度・媒体",
        Category::Network => "VLAN・セグメント",
        Category::Format => "共通書式",
    }
}

pub(super) fn preset_detail(preset: &Preset) -> String {
    let attr = |key| preset.attrs.get(key).map_or("", String::as_str);
    match preset.category {
        Category::Network => preset.vlan_detail(),
        Category::Physical => {
            let speed = attr("speed");
            let medium = attr("medium");
            // "10G DAC" already names both values. "Storage DAC" still needs its speed.
            let named_speed = preset
                .name
                .split_whitespace()
                .any(|word| word == speed || Some(word) == speed.strip_suffix("bE"));
            let speed = if named_speed { "" } else { speed };
            let medium = if preset.name.contains(medium) {
                ""
            } else {
                medium
            };
            format!("{speed} {medium}").trim().to_owned()
        }
        _ => String::new(),
    }
}

fn network_preset_name(preset: Option<&Preset>, attrs: &mut Attributes) -> String {
    // An individual wire name is not the reusable system name.
    attrs
        .remove("network")
        .or_else(|| preset?.network_name().map(str::to_owned))
        .filter(|name| !name.trim().is_empty())
        .or_else(|| {
            attrs
                .get("vlan")
                .filter(|v| !v.trim().is_empty())
                .map(|v| format!("VLAN {v}"))
        })
        .unwrap_or_default()
}

fn preset_labels(doc: &Document, p: &Preset) -> (String, String) {
    let (name, detail) = doc.preset_title_parts(p);
    if detail.is_empty() {
        (name, preset_detail(p))
    } else {
        (name, detail)
    }
}

pub(super) fn preset_caption(doc: &Document, p: &Preset) -> String {
    let (name, detail) = preset_labels(doc, p);
    if detail.is_empty() {
        name
    } else {
        format!("{name}  {detail}")
    }
}

fn palette_open(ui: &Ui, id: eg::Id) -> bool {
    ui.data(|d| d.get_temp::<bool>(id).unwrap_or(true))
}

fn palette_header(ui: &mut Ui, label: &str) -> bool {
    palette_toggle(ui, label, ui.id().with(("expanded", label)))
}
fn palette_toggle(ui: &mut Ui, label: &str, id: eg::Id) -> bool {
    let mut open = palette_open(ui, id);
    let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), 29.), eg::Sense::click());
    if res.clicked() {
        open ^= true;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    let p = ui.painter();
    if res.hovered() {
        p.rect_filled(r, 4., HOVER);
    }
    focus_ring(p, &res);
    let c = r.left_center() + vec2(9., 0.);
    let v = if open { vec2(4., 0.) } else { vec2(0., -4.) };
    p.add(eg::Shape::line(
        vec![
            c - v - v.rot90() * 0.5,
            c + v.rot90() * 0.5,
            c + v - v.rot90() * 0.5,
        ],
        Stroke::new(1.6_f32, MUTED),
    ));
    p.text(
        r.left_center() + vec2(21., 0.),
        Align2::LEFT_CENTER,
        label,
        bold(13.),
        INK,
    );
    res.on_hover_cursor(eg::CursorIcon::PointingHand);
    open
}

const COMMON: [Kind; 7] = [
    Kind::Rectangle,
    Kind::RoundRect,
    Kind::Ellipse,
    Kind::Line,
    Kind::Arrow,
    Kind::Text,
    Kind::Region,
];
const SPECIAL: [(Tool, &str); 6] = [
    (Tool::Draw(Kind::Device), "機器"),
    (Tool::Draw(Kind::Segment), "LAN（横線）"),
    (Tool::Link(PathMode::Orthogonal), "接続線"),
    (Tool::Link(PathMode::Straight), "直線接続"),
    (Tool::Cable, "分岐"),
    (Tool::Draw(Kind::Legend), "凡例"),
];

impl App {
    pub(super) fn change_parts(&mut self, parts: Parts) {
        self.lib.parts = parts;
        self.lib.query.clear();
        self.lib.panel = Panel::Parts;
    }
    pub(super) fn manage_presets(&mut self) {
        self.use_tool(Tool::Select);
        self.change_parts(Parts::All);
        self.lib.panel = Panel::Definitions;
        self.lib.definitions.clear();
    }
    pub fn library(&mut self, ui: &mut Ui) {
        // Reserve a constant gutter: animated scroll bars must not move
        // the sheet by a fraction of a pixel while editing a label.
        ui.set_width(ui.available_width().floor() - 1.);
        ui.spacing_mut().scroll.floating_allocated_width = 0.;
        let panel = self.lib.panel;
        if panel != Panel::Parts {
            ui.horizontal(|ui| {
                ui.label(emphasis(if panel == Panel::Objects {
                    "コンポーネント一覧"
                } else {
                    "定義を登録・編集"
                }));
                ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                    if ui.button("×").on_hover_text("作図に戻る  Esc").clicked() {
                        self.close_left_view(ui.ctx());
                    }
                });
            });
            if panel == Panel::Objects {
                self.object_list(ui);
                return;
            }
        }
        let search = if panel == Panel::Definitions {
            search_box(ui, &mut self.lib.definitions, "定義名・値で検索")
        } else {
            let w = ui.available_width();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                let response = ui
                    .allocate_ui_with_layout(
                        vec2(w - 34., 34.),
                        eg::Layout::top_down(eg::Align::Min),
                        |ui| search_box(ui, &mut self.lib.query, "図形・機器・配線を検索"),
                    )
                    .inner;
                ui.menu_button(eg::RichText::new("★").color(ACCENT), |ui| {
                    for (kind, label) in [(Parts::Favorites, "お気に入り"), (Parts::Recent, "最近")]
                    {
                        if menu(ui, label, "") {
                            self.change_parts(kind);
                        }
                    }
                })
                .response
                .on_hover_text("お気に入り・最近使った部品");
                response
            })
            .inner
        };
        if self.focus_next && self.focus == Focus::Left {
            search.request_focus();
            self.focus_next = false;
        }
        if search.has_focus() {
            self.focus = Focus::Left;
        }
        if search.changed() && panel == Panel::Parts {
            self.lib.parts = Parts::All;
        }
        let normal = panel == Panel::Parts && self.lib.query.trim().is_empty();
        if normal && self.lib.parts != Parts::All {
            let title = match self.lib.parts {
                Parts::All | Parts::Templates | Parts::Product(_) => "",
                Parts::Recent => "最近",
                Parts::Favorites => "お気に入り",
                Parts::Mine => "マイ部品",
            };
            ui.horizontal(|ui| {
                if ui.link("戻る").on_hover_text("作図に戻る  Esc").clicked() {
                    self.close_left_view(ui.ctx());
                }
                if !title.is_empty() {
                    ui.label(emphasis(title));
                } else {
                    ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                        if ui
                            .link("作例を見る")
                            .on_hover_text("選んだ作例を別のウィンドウで開く")
                            .clicked()
                        {
                            if properties::forms::composing(ui.ctx())
                                || self.view.inline.as_ref().is_some_and(|e| e.composing)
                            {
                                self.warn("日本語の変換を確定または取り消してください");
                            } else {
                                self.show_examples();
                            }
                        }
                    });
                }
            });
            if matches!(self.lib.parts, Parts::Templates | Parts::Product(_)) {
                self.template_tabs(ui);
            }
        } else if normal && self.prefs.mode != Mode::Table {
            ui.push_id(("parts", self.prefs.mode as u8), |ui| self.palettes(ui));
            return;
        }
        eg::ScrollArea::vertical()
            .scroll_source(eg::scroll_area::ScrollSource {
                drag: false,
                ..Default::default()
            })
            .id_salt((
                "library",
                panel as u8,
                self.prefs.mode as u8,
                self.lib.parts,
                normal,
            ))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.;
                if panel == Panel::Definitions {
                    self.presets(ui);
                } else {
                    // Collapsing headers are persisted independently of the scroll offset.
                    // Returning to a view restores only that diagram's expanded sections.
                    ui.push_id(("parts", self.prefs.mode as u8), |ui| self.parts(ui));
                }
            });
    }

    fn template_tabs(&mut self, ui: &mut Ui) {
        let mut tabs = vec![(Parts::Templates, "汎用", "汎用の構成テンプレート")];
        for pack in &self.catalog.products {
            let label = pack
                .name
                .split_once(' ')
                .map_or(pack.name, |(_, label)| label);
            tabs.push((Parts::Product(pack.name), label, pack.name));
        }
        let w = (ui.available_width() - 4.) / 2.;
        ui.spacing_mut().item_spacing.y = 4.;
        for row in tabs.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                for &(part, label, hint) in row {
                    let selected = self.lib.parts == part;
                    let r = ui
                        .add_sized(
                            [w, 30.],
                            eg::Button::new(
                                eg::RichText::new(label).size(13.).color(if selected {
                                    ACCENT
                                } else {
                                    INK
                                }),
                            )
                            .selected(selected)
                            .truncate(),
                        )
                        .on_hover_text(hint);
                    if r.clicked() && !selected {
                        self.change_parts(part);
                    }
                }
            });
        }
    }

    fn palettes(&mut self, ui: &mut Ui) {
        let mode = self.prefs.mode;
        ui.spacing_mut().item_spacing.y = 2.;
        let equipment = match mode {
            Mode::Rough => "アイコンを置く",
            _ => "機器を置く",
        };
        let wiring = if mode == Mode::Logical {
            "論理線を引く"
        } else {
            "配線を引く"
        };
        let is_wired = matches!(mode, Mode::Physical | Mode::Logical);
        ui.add_space(3.);
        self.basic_shapes(ui);
        if is_wired {
            ui.separator();
            if palette_toggle(ui, wiring, ui.id().with(("expanded", wiring))) {
                if mode == Mode::Physical
                    && ui
                        .link("ブレークアウト配線…")
                        .on_hover_text("1 本の高速回線を複数の端点へ分岐")
                        .clicked()
                {
                    self.modal(Dialog::Cable(self.lib.cable.clone()));
                }
                let cat = if mode == Mode::Logical {
                    Category::Network
                } else {
                    Category::Physical
                };
                if cat == Category::Network {
                    self.network_controls(ui);
                }
                let room = ui.available_height() - 43.;
                let height = if palette_open(ui, ui.id().with(("expanded", equipment))) {
                    (room * 0.34).min(if cat == Category::Physical {
                        150.
                    } else {
                        180.
                    })
                } else {
                    room
                };
                // Keep two complete rows visible, including the subnet under
                // each VLAN. Do not inherit a partial scroll from another sheet.
                let min_rows = if cat == Category::Network && room >= 138. {
                    3.
                } else {
                    2.
                };
                eg::ScrollArea::vertical()
                    .scroll_source(eg::scroll_area::ScrollSource {
                        drag: false,
                        ..Default::default()
                    })
                    .id_salt(("wiring", wiring, self.sheet().id))
                    .auto_shrink([false, true])
                    .max_height(((height + 2.) / 30.).round().max(min_rows) * 30. - 2.)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width() - 6.);
                        self.preset_choices(ui, cat, "", false);
                    });
            }
        }
        ui.separator();
        self.equipment(ui, equipment);
    }

    fn tiles(&mut self, ui: &mut Ui, label: &str, tools: &[(Tool, &str)]) {
        if tools.is_empty() {
            return;
        }
        section(ui, label, true, |ui| {
            let n = if ui.available_width() >= 252. { 4 } else { 3 };
            let w = (ui.available_width() - 4. * (n - 1) as f32) / n as f32;
            ui.spacing_mut().item_spacing = vec2(4., 4.);
            for row in tools.chunks(n) {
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
                        let color = if active { ACCENT } else { INK };
                        let mut job = eg::text::LayoutJob::simple_singleline(
                            short.into(),
                            FontId::proportional(size),
                            color,
                        );
                        job.wrap.max_width = (w - 4.).max(1.);
                        job.wrap.max_rows = 1;
                        let text = p.layout_job(job);
                        p.galley(
                            area.center_bottom() - vec2(0., 13.) - text.size() * 0.5,
                            text,
                            color,
                        );
                        self.favorite_tool(p, &response, area, tool);
                        if response.clicked() {
                            if tool == Tool::Draw(Kind::Legend) {
                                self.legend_dialog(None, false);
                            } else if tool == Tool::Cable {
                                self.modal(Dialog::Cable(self.lib.cable.clone()));
                            } else {
                                self.select_drawing_tool(tool);
                            }
                        }
                        if self.view.primary.drag_started(&response)
                            && !matches!(tool, Tool::Draw(Kind::Legend))
                        {
                            self.select_drawing_tool(tool);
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
        let mode = self.prefs.mode;
        let common = COMMON.map(|k| (Tool::Draw(k), kind_name(k)));
        let special = SPECIAL;
        let all = self.catalog.all.clone();
        let query = self.lib.query.trim().to_owned();
        if !query.is_empty() {
            let mut hits = self.catalog.search(&all, &query);
            let mut count = 0;
            for cat in [Category::Network, Category::Physical] {
                count += self.preset_choices(ui, cat, &query, true);
            }
            let needle = query.to_lowercase();
            hits.sort_by_key(|(p, _)| {
                let name = p.name().to_lowercase();
                // “ToR” in a template title should outrank “storage” in a tag.
                let tier = if name.starts_with(&needle) {
                    0
                } else if name.contains(&needle)
                    || p.aliases.iter().any(|a| a.eq_ignore_ascii_case(&needle))
                {
                    1
                } else {
                    2
                };
                (
                    tier,
                    tier != 0 && !p.uses.iter().any(|&u| Mode::from(u) == mode),
                )
            });
            let mut last = None;
            for (part, pack) in hits {
                let category = pack.unwrap_or(&part.category);
                if last != Some(category) {
                    last = Some(category);
                    ui.add_space(4.);
                    ui.label(emphasis(category));
                }
                self.part_row(ui, part);
                count += 1;
            }
            let tools: Vec<_> = special
                .iter()
                .chain(&common)
                .filter(|(t, n)| {
                    n.to_lowercase().contains(&needle)
                        || *t == Tool::Draw(Kind::Segment) && "セグメント".contains(&needle)
                })
                .copied()
                .chain(
                    AutoShape::ALL
                        .iter()
                        .copied()
                        .filter(|auto| {
                            auto.name().to_lowercase().contains(&needle)
                                || auto.group().contains(&needle)
                                || auto.office().to_ascii_lowercase().contains(&needle)
                        })
                        .map(|auto| (Tool::AutoShape(auto), auto.name())),
                )
                .collect();
            self.tiles(ui, "作図ツール", &tools);
            self.assets(ui, &query);
            if count == 0
                && tools.is_empty()
                && !self
                    .edit()
                    .doc()
                    .assets
                    .iter()
                    .any(|a| a.name.to_lowercase().contains(&query.to_lowercase()))
            {
                ui.label(subtle("一致する候補がありません"));
            }
            return;
        }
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
                    if let Some(id) = key.strip_prefix("preset/") {
                        return AutoShape::ALL
                            .iter()
                            .copied()
                            .find(|auto| auto.office() == id)
                            .map(|auto| (Tool::AutoShape(auto), auto.name()));
                    }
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
        if let Parts::Product(name) = self.lib.parts {
            let Some(pack) = self.catalog.products.iter().find(|p| p.name == name) else {
                return;
            };
            let members: Vec<_> = pack.members.iter().filter_map(|&id| all.get(id)).collect();
            let mut views = [
                (Mode::Logical, "論理構成図"),
                (Mode::Physical, "物理構成図"),
                (Mode::Rough, "ラフ"),
            ];
            views.sort_by_key(|(usage, _)| *usage != mode);
            for (usage, label) in views {
                let mut examples = members
                    .iter()
                    .copied()
                    .filter(|p| p.is_template() && p.uses.iter().any(|&u| Mode::from(u) == usage))
                    .peekable();
                if examples.peek().is_some() {
                    ui.label(emphasis(label));
                    for p in examples {
                        self.part_row(ui, p);
                    }
                }
            }
            let mut parts: Vec<_> = members.into_iter().filter(|p| !p.is_template()).collect();
            parts.sort_by_key(|p| !p.uses.iter().any(|&u| Mode::from(u) == mode));
            if !parts.is_empty() {
                ui.separator();
                ui.label(emphasis("単体部品"));
                for p in parts {
                    self.part_row(ui, p);
                }
            }
            return;
        }
        if self.lib.parts == Parts::Mine {
            if ui.button("部品を取り込む…").clicked() {
                self.import_parts();
            }
            if ui
                .button("SVG アイコンを追加…")
                .on_hover_text("この文書だけで使う画像を追加します")
                .clicked()
            {
                self.import_asset();
            }
            ui.separator();
            if all.parts.len() == self.catalog.standard {
                ui.label(subtle("機器を右クリックして「マイ部品に保存」を選べます。"));
            } else {
                if ui.link("マイ部品を管理…").clicked() {
                    self.manage_parts();
                }
                for p in &all.parts[self.catalog.standard..] {
                    self.part_row(ui, p);
                }
            }
            if !self.edit().doc().assets.is_empty() {
                ui.label(emphasis("この文書のアイコン"));
                self.assets(ui, "");
            }
            return;
        }
        let generic = &all.parts[..self.catalog.generic_count];
        if self.lib.parts == Parts::Templates {
            let mut views = [
                (Mode::Rough, "ラフ"),
                (Mode::Physical, "物理構成図"),
                (Mode::Logical, "論理構成図"),
            ];
            views.sort_by_key(|(usage, _)| *usage != mode);
            for (usage, title) in views {
                section(ui, title, usage == mode || mode == Mode::Table, |ui| {
                    for p in generic.iter().filter(|p| {
                        p.is_template() && p.uses.iter().any(|&u| Mode::from(u) == usage)
                    }) {
                        self.part_row(ui, p);
                    }
                });
            }
            return;
        }
        if mode == Mode::Table {
            ui.add_space(8.);
            ui.label(subtle("セルを選び、右側で文字や罫線を編集できます。"));
        }
    }

    fn equipment(&mut self, ui: &mut Ui, label: &str) {
        let all = self.catalog.all.clone();
        let mode = self.prefs.mode;
        // Source order within a category is the library's display order.
        // A part appears once, and only for the diagram it was authored for.
        let mut groups: Vec<(&str, Vec<&parts::Part>)> = vec![];
        for part in all.parts[..self.catalog.generic_count]
            .iter()
            .filter(|p| !p.is_template() && p.uses.iter().any(|&u| Mode::from(u) == mode))
        {
            if let Some(group) = groups.iter_mut().find(|(name, _)| *name == part.category) {
                group.1.push(part);
            } else {
                groups.push((&part.category, vec![part]));
            }
        }
        let id = ui.id().with(("expanded", label));
        let mut jump = None;
        let open = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.;
                let compact = ui.available_width() < 194. && mode == Mode::Logical;
                let w = if compact { 44. } else { 68. };
                let open = ui
                    .allocate_ui_with_layout(
                        vec2(ui.available_width() - w - 2., 29.),
                        eg::Layout::top_down(eg::Align::Min),
                        |ui| palette_toggle(ui, label, id),
                    )
                    .inner;
                if open {
                    let response = ui.add_sized(
                        [w, 29.],
                        eg::Link::new(
                            eg::RichText::new(if compact { "種類" } else { "種類で探す" })
                                .size(12.5),
                        ),
                    );
                    eg::Popup::menu(&response).show(|ui| {
                        for (name, _) in &groups {
                            if menu(ui, name, "") {
                                jump = Some(*name);
                            }
                        }
                    });
                }
                open
            })
            .inner;
        if !open {
            return;
        }
        eg::ScrollArea::vertical()
            .scroll_source(eg::scroll_area::ScrollSource {
                drag: false,
                ..Default::default()
            })
            .id_salt("equipment")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width() - 6.);
                for (i, (name, items)) in groups.into_iter().enumerate() {
                    if i > 0 {
                        ui.add_space(5.);
                    }
                    if jump == Some(name) {
                        ui.scroll_to_cursor_animation(
                            Some(eg::Align::Min),
                            eg::style::ScrollAnimation::none(),
                        );
                    }
                    let header = ui.label(subtle(name));
                    ui.painter().hline(
                        header.rect.right() + 7. ..=ui.max_rect().right() - 3.,
                        header.rect.center().y,
                        (1., LINE),
                    );
                    for p in items {
                        self.part_row(ui, p);
                    }
                }
                self.assets(ui, "");
            });
    }

    fn assets(&mut self, ui: &mut Ui, query: &str) {
        let doc = self.edit().snapshot();
        for asset in doc
            .assets
            .iter()
            .filter(|a| a.name.to_lowercase().contains(&query.to_lowercase()))
        {
            if ui
                .selectable_label(self.tool == Tool::Asset(asset.id), &asset.name)
                .clicked()
            {
                self.use_tool(Tool::Asset(asset.id));
            }
        }
    }

    fn presets(&mut self, ui: &mut Ui) {
        if ui.button("＋  新しく登録").clicked() {
            self.new_preset(false);
        }
        ui.label(subtle(
            "名前を選んで編集します。登録した定義は、この文書の全シートで使えます。",
        ));
        let doc = self.edit().snapshot();
        let mut categories = [Category::Network, Category::Physical, Category::Format];
        if self.prefs.mode == Mode::Physical {
            categories.swap(0, 1);
        }
        let query = self.lib.definitions.to_lowercase();
        for cat in categories {
            section(ui, category_name(cat), true, |ui| {
                for p in doc
                    .presets
                    .iter()
                    .filter(|p| p.category == cat && !p.hidden && preset_match(&doc, p, &query))
                {
                    self.preset_row(ui, Some(p), None);
                }
            });
        }
        if doc.presets.iter().any(|p| p.hidden) {
            section(ui, "非表示", false, |ui| {
                for p in doc.presets.iter().filter(|p| p.hidden) {
                    ui.horizontal(|ui| {
                        ui.label(doc.preset_title(p));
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
    fn network_controls(&mut self, ui: &mut Ui) {
        let doc = self.edit().snapshot();
        let preset = self
            .lib
            .style
            .and_then(|id| doc.preset(id).ok())
            .filter(|p| !p.hidden && p.category == Category::Network);
        let default = preset.and_then(|p| p.attribute("vlan")).unwrap_or("");
        let mut value = palette::network_value(preset, &self.lib.wire_fields, "vlan")
            .unwrap_or("")
            .to_owned();
        ui.horizontal(|ui| {
            // Keep the stock six-character names visible even in the
            // narrow palette. The field still accepts all four VLAN digits.
            let small = ui.available_width() < 207.;
            ui.spacing_mut().item_spacing.x = if small { 3. } else { 5. };
            if small {
                ui.label(subtle("VLAN").size(11.5));
            } else {
                ui.label(subtle("VLAN ID"));
            }
            let field = ui.make_persistent_id(("drawing-vlan", preset.map(|p| p.id)));
            let width = if small { 44. } else { 56. };
            let response = text_input(ui, field, |ui| {
                ui.add(
                    eg::TextEdit::singleline(&mut value)
                        .id(field)
                        .desired_width(width - 8.)
                        .margin(eg::Margin::symmetric(4, 5))
                        .hint_text("任意"),
                )
            });
            if response.changed() && self.ensure_network_tool() {
                // A local subnet belongs to the VLAN that was picked. Do
                // not carry that address block over to a different number.
                self.lib.wire_fields.remove("subnet");
                if value != default && preset.is_some_and(|p| p.attrs.contains_key("subnet")) {
                    self.lib.wire_fields.insert("subnet".into(), String::new());
                }
                if value == default {
                    self.lib.wire_fields.remove("vlan");
                } else {
                    self.lib.wire_fields.insert("vlan".into(), value);
                }
            }
            response
                .on_hover_text("空欄にすると VLAN なしで引けます。すでに引いた線は変わりません。");
            let purpose = palette::network_value(preset, &self.lib.wire_fields, "network")
                .filter(|s| !s.trim().is_empty());
            let name = purpose.unwrap_or("用途");
            let mut picked = None;
            ui.spacing_mut().button_padding.x = 3.;
            ui.spacing_mut().icon_spacing = 2.;
            ui.spacing_mut().icon_width = 11.;
            eg::ComboBox::from_id_salt("wire-purpose")
                .width(ui.available_width() - 1.)
                .height(260.)
                .truncate()
                .selected_text(
                    eg::RichText::new(name)
                        .size(12.)
                        .color(if purpose.is_some() { ACCENT } else { INK }),
                )
                .show_ui(ui, |ui| {
                    ui.set_width(180.);
                    ui.spacing_mut().item_spacing.y = 2.;
                    if ui.selectable_label(purpose.is_none(), "用途なし").clicked() {
                        picked = Some(None);
                    }
                    for p in doc
                        .presets
                        .iter()
                        .filter(|p| !p.hidden && purpose_only(p) && p.network_name().is_some())
                    {
                        let active = self.lib.style == Some(p.id) && purpose == p.network_name();
                        let sample = ui.make_persistent_id(("wire-sample", p.id));
                        let label = doc.preset_title_parts(p).0;
                        let row = eg::Button::selectable(active, &label)
                            .truncate()
                            .right_text(eg::Atom::custom(sample, vec2(24., 12.)))
                            .atom_ui(ui);
                        if let Some(r) = row.rect(sample) {
                            let style = p.preview_style();
                            let color = rgb(style.stroke.as_deref().unwrap_or(render::EDGE));
                            line(
                                ui.painter(),
                                r.left_center(),
                                r.right_center(),
                                Stroke::new(style.width.unwrap_or(2) as f32, color),
                                style.dashed.unwrap_or(false),
                            );
                        }
                        if row.response.on_hover_text(&label).clicked() {
                            picked = Some(Some(p.id));
                        }
                    }
                })
                .response
                .on_hover_text(
                    purpose.map_or_else(|| "用途を選択（任意）".into(), |s| format!("用途　{s}")),
                );
            if let Some(id) = picked
                && self.ensure_network_tool()
            {
                if id != self.lib.style {
                    self.view.wire = None;
                }
                // A purpose changes the line style, not the network address.
                self.lib.wire_fields = ["vlan", "subnet"]
                    .into_iter()
                    .filter_map(|key| {
                        palette::network_value(preset, &self.lib.wire_fields, key)
                            .filter(|v| !v.trim().is_empty())
                            .map(|v| (key.to_owned(), v.to_owned()))
                    })
                    .collect();
                self.lib.style = id;
            }
        });
    }

    fn ensure_network_tool(&mut self) -> bool {
        if !matches!(self.tool, Tool::Draw(Kind::Segment) | Tool::Link(_))
            || self
                .wire_definition()
                .is_some_and(|p| p.category != Category::Network)
        {
            self.start_connection(None);
        }
        self.view.inline.is_none()
    }

    fn preset_choices(&mut self, ui: &mut Ui, cat: Category, query: &str, all: bool) -> usize {
        let doc = self.edit().snapshot();
        // Include combinations already used on this sheet without creating
        // new definitions or copying unrelated notes, ports and names.
        let mut variants =
            std::collections::HashMap::<Option<Id>, std::collections::BTreeSet<Attributes>>::new();
        if cat == Category::Network {
            let shared = palette::NetworkLabels::new(self.sheet());
            let networks = self
                .sheet()
                .links
                .iter()
                .filter(|l| l.relation == Relation::Network)
                .map(|l| (l.preset, shared.branch_network(&doc, l)))
                .chain(
                    self.sheet()
                        .shapes
                        .iter()
                        .filter(|s| s.kind == Kind::Segment)
                        .map(|s| (s.preset, &s.attrs)),
                );
            for (preset, attrs) in networks {
                let id = preset.filter(|id| {
                    doc.preset(*id)
                        .is_ok_and(|p| p.category == Category::Network)
                });
                let fields: Attributes = attrs
                    .iter()
                    .filter(|(k, v)| {
                        matches!(k.as_str(), "network" | "vlan" | "subnet")
                            && (id.is_some() || !v.trim().is_empty())
                    })
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                let origin = id.and_then(|id| doc.preset(id).ok());
                if !fields.is_empty()
                    && ["network", "vlan", "subnet"].iter().any(|key| {
                        palette::network_value(origin, &fields, key)
                            .is_some_and(|v| !v.trim().is_empty())
                    })
                {
                    variants.entry(id).or_default().insert(fields);
                }
            }
        }
        let mut items = vec![];
        for fields in variants.remove(&None).unwrap_or_default() {
            let label = doc.network_labels(None, &fields).join(" ").to_lowercase();
            let subnet = fields.get("subnet").map_or("", String::as_str);
            let search = format!(
                "{} {label} {} {subnet}",
                category_name(cat),
                label.replace(' ', "")
            )
            .to_lowercase();
            if query
                .to_lowercase()
                .split_whitespace()
                .all(|q| search.contains(q))
            {
                items.push((None, fields));
            }
        }
        for p in doc
            .presets
            .iter()
            .filter(|p| p.category == cat && !p.hidden)
        {
            // Built-in purposes live in the picker. Only saved definitions
            // and combinations used on the sheet deserve a persistent row.
            if (all || !purpose_only(p) || !is_standard_name(&p.name))
                && preset_match(&doc, p, query)
            {
                items.push((Some(p), Attributes::new()));
            }
            if let Some(fields) = variants.remove(&Some(p.id)) {
                let key = |a: &Attributes| {
                    (
                        doc.network_labels(Some(p.id), a),
                        a.get("subnet").cloned().unwrap_or_default(),
                    )
                };
                let mut seen = std::collections::HashSet::from([key(&p.attrs)]);
                for local in fields {
                    let mut instance = p.clone();
                    instance.attrs.extend(local.clone());
                    if seen.insert(key(&instance.attrs)) && preset_match(&doc, &instance, query) {
                        items.push((Some(p), local));
                    }
                }
            }
        }
        if items.is_empty() {
            return 0;
        }
        let suggested = ["業務系", "管理系", "ストレージ系", "外部接続系"];
        // Only the drawing palette folds the bare row into its numbered
        // variants. Keep a different style, title or subnet separately.
        fn family(p: &Preset) -> (&str, &Style) {
            (p.name.trim(), &p.style)
        }
        let mut numbered = std::collections::HashMap::new();
        if cat == Category::Network {
            for (i, (p, fields)) in items.iter().enumerate() {
                if let Some(name) = palette::network_value(*p, fields, "network")
                    && !name.trim().is_empty()
                    && palette::network_value(*p, fields, "vlan")
                        .is_some_and(|v| !v.trim().is_empty())
                {
                    numbered
                        .entry(p.map(family))
                        .or_insert_with(std::collections::HashMap::new)
                        .entry(name.trim().to_owned())
                        .or_insert(i);
                }
            }
        }
        let group = |p: Option<&Preset>, fields: &Attributes| {
            let name = palette::network_value(p, fields, "network")?;
            numbered.get(&p.map(family))?.get(name.trim()).copied()
        };
        items.retain(|(p, fields)| {
            group(*p, fields).is_none()
                || ["vlan", "subnet"].iter().any(|k| {
                    palette::network_value(*p, fields, k).is_some_and(|s| !s.trim().is_empty())
                })
        });
        items.sort_by_key(|(p, fields)| {
            if p.is_some_and(|p| self.lib.registered == Some(p.id)) {
                return (0, 0, false);
            }
            if let Some(i) = group(*p, fields) {
                let tagged = palette::network_value(*p, fields, "vlan")
                    .is_some_and(|v| !v.trim().is_empty());
                return (1, i, tagged);
            }
            if let Some(p) = p
                && is_standard_name(&p.name)
            {
                (
                    2 + suggested.iter().position(|n| *n == p.name).unwrap_or(4),
                    0,
                    false,
                )
            } else {
                (1, usize::MAX, false)
            }
        });
        if all {
            ui.add_space(4.);
            ui.label(emphasis(if cat == Category::Physical {
                "配線を引く"
            } else {
                "論理線を引く"
            }));
            if cat == Category::Network
                && (self.tool == Tool::Draw(Kind::Segment)
                    || matches!(self.tool, Tool::Link(_))
                        && (self.manual_network()
                            || self
                                .active_wiring()
                                .is_some_and(|p| p.category == Category::Network)
                            || self.prefs.mode == Mode::Logical && self.lib.style.is_none()))
            {
                self.network_controls(ui);
            }
        }
        // Bare speeds fit side by side. A medium, custom label, or VLAN
        // always gets the full width, so its meaning is not truncated.
        let tile = |p: Option<&Preset>| {
            !all && cat == Category::Physical
                && p.is_some_and(|p| {
                    is_standard_name(&p.name)
                        && p.attrs.get("speed") == Some(&p.name)
                        && preset_labels(&doc, p).1.is_empty()
                })
        };
        let mut choices = items.iter().peekable();
        while let Some((p, fields)) = choices.next() {
            if tile(*p)
                && let Some((q, other)) = choices.next_if(|(q, _)| tile(*q))
            {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.;
                    let width = (ui.available_width() - 4.) / 2.;
                    for (item, attrs) in [(*p, fields), (*q, other)] {
                        ui.allocate_ui_with_layout(
                            vec2(width, 28.),
                            eg::Layout::top_down(eg::Align::Min),
                            |ui| {
                                self.preset_row(ui, item, Some(attrs));
                            },
                        );
                    }
                });
            } else {
                self.preset_row(ui, *p, Some(fields));
            }
        }
        items.len()
    }
    pub fn wiring_title(&self) -> Option<String> {
        if !matches!(self.tool, Tool::Link(_)) {
            return None;
        }
        let doc = self.edit().doc();
        if !self.lib.wire_fields.is_empty() {
            let attrs = doc.attributes(self.lib.style, &self.lib.wire_fields);
            let label = doc.network_labels(self.lib.style, &attrs).join("  ");
            return Some(format!(
                "論理線  {}",
                if label.is_empty() {
                    attrs
                        .get("subnet")
                        .map(String::as_str)
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or("VLAN 未指定")
                } else {
                    &label
                }
            ));
        }
        let preset = self.active_wiring()?;
        let kind = if preset.category == Category::Physical {
            "物理配線"
        } else {
            "論理線"
        };
        Some(format!("{kind}  {}", preset_caption(doc, preset)))
    }
    fn preset_row(&mut self, ui: &mut Ui, preset: Option<&Preset>, values: Option<&Attributes>) {
        let id = preset.map(|p| p.id);
        let manage = values.is_none();
        let empty = Attributes::new();
        let fields = values.unwrap_or(&empty);
        let active = !manage && self.lib.style == id && self.lib.wire_fields == *fields;
        let mut subnet = palette::network_value(preset, fields, "subnet")
            .unwrap_or("")
            .trim();
        let doc = self.edit().doc();
        let (name, detail) = if let Some(preset) = preset
            && fields.is_empty()
        {
            preset_labels(doc, preset)
        } else {
            let attrs = doc.attributes(id, fields);
            let mut parts = doc.network_labels(id, &attrs);
            // An IP-only LAN already has a useful name. Keep it on one
            // row and don't invent an unset purpose or VLAN.
            if parts.is_empty() {
                (std::mem::take(&mut subnet).to_owned(), String::new())
            } else if parts.len() == 1 {
                (parts.remove(0), String::new())
            } else {
                let detail = parts.pop().unwrap();
                (parts.join("  "), detail)
            }
        };
        let height = if subnet.is_empty() { 28. } else { 42. };
        let (r, res) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), eg::Sense::click());
        // Reveal a newly drawn combination once, without fighting scrolling.
        if active && self.lib.query.is_empty() {
            let key = ui.id().with("active-wire");
            let current = eg::Id::new((id, fields, ui.clip_rect().height().round() as i32));
            let changed = ui.data_mut(|d| {
                let previous = d.get_temp::<eg::Id>(key);
                d.insert_temp(key, current);
                previous != Some(current)
            });
            if changed && !ui.clip_rect().contains_rect(r) {
                res.scroll_to_me_animation(None, eg::style::ScrollAnimation::none());
            }
        }
        let p = ui.painter_at(r);
        if let Some(fill) = control_fill(&res, active) {
            p.rect_filled(r, 4., fill);
        }
        focus_ring(&p, &res);
        let compact = r.width() < 135.;
        let sample = if compact {
            if r.width() < 90. { 14. } else { 20. }
        } else {
            26.
        };
        let gap = if compact { 6. } else { 10. };
        let a = r.left_top() + vec2(6., 14.);
        let style = if !manage
            && self.tool == Tool::Draw(Kind::Segment)
            && preset.is_none_or(|p| p.category == Category::Network)
        {
            Style::lan_line(preset)
        } else {
            preset.map_or_else(
                || Relation::Network.line_style(Style::default()),
                Preset::preview_style,
            )
        };
        let color = rgb(style.stroke.as_deref().unwrap_or(render::EDGE));
        line(
            &p,
            a,
            a + vec2(sample, 0.),
            Stroke::new(style.width.unwrap_or(2) as f32, color),
            style.dashed.unwrap_or(false),
        );
        let mut job = eg::text::LayoutJob::simple_singleline(
            name.clone(),
            FontId::proportional(13.),
            if active { ACCENT } else { INK },
        );
        let right = r.right() - 6.;
        let info = p.layout_no_wrap(detail.clone(), FontId::proportional(11.), MUTED);
        let tag = if detail.is_empty() {
            0.
        } else {
            info.size().x + 5.
        };
        let offset = sample + gap;
        job.wrap.max_width = (right - a.x - offset - tag).max(16.);
        job.wrap.max_rows = 1;
        let title = p.layout_job(job);
        let end = a.x + offset + title.size().x;
        p.galley(a + vec2(offset, -title.size().y * 0.5), title, INK);
        if !subnet.is_empty() {
            let mut job = eg::text::LayoutJob::simple_singleline(
                subnet.to_owned(),
                FontId::proportional(11.),
                MUTED,
            );
            job.wrap.max_width = (right - a.x - offset).max(16.);
            job.wrap.max_rows = 1;
            p.galley(a + vec2(offset, 10.), p.layout_job(job), MUTED);
        }
        if active {
            p.rect_stroke(r.shrink(0.5), 4., (1., ACCENT), StrokeKind::Inside);
        }
        if !detail.is_empty() {
            let x = right - info.size().x;
            if x >= end + 3. {
                p.galley(pos2(x, a.y - info.size().y * 0.5), info, MUTED);
            }
        }
        if !manage && preset.is_none_or(|p| p.category == Category::Network) {
            res.context_menu(|ui| {
                if menu(
                    ui,
                    if preset.is_some() {
                        "この定義でLANを横線で描く"
                    } else {
                        "この設定でLANを横線で描く"
                    },
                    "",
                ) {
                    self.use_tool(Tool::Draw(Kind::Segment));
                    if self.tool == Tool::Draw(Kind::Segment) && self.view.inline.is_none() {
                        self.lib.style = id;
                        self.lib.wire_fields.clone_from(fields);
                    }
                }
            });
        }
        let segment = self.tool == Tool::Draw(Kind::Segment)
            && preset.is_none_or(|p| p.category == Category::Network);
        let help = if manage {
            "定義を編集"
        } else if segment {
            "このネットワークの LAN を横線で描きます"
        } else {
            "始点と終点を順に選んで連続配線。Esc で終了"
        };
        if res
            .on_hover_text(format!("{}　{} {}\n{help}", name, detail, subnet))
            .clicked()
        {
            if let Some(preset) = preset
                && manage
            {
                self.modal(Dialog::Preset(Box::new(preset.clone()), false));
            } else {
                if segment {
                    self.lib.style = id;
                } else {
                    self.start_connection(id);
                }
                if self.view.inline.is_none() && self.lib.style == id {
                    self.lib.wire_fields.clone_from(fields);
                }
            }
        }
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
            style: Style {
                dashed: Some(false),
                ..render::stroke("#1771AB", 2)
            },
            ..Default::default()
        };
        if selection {
            p.style = self.current_style();
            if let Some(id) = self.single() {
                let sheet = self.sheet();
                let doc = self.edit().doc();
                if let Ok(x) = sheet.shape(id) {
                    p.attrs = doc.attributes(x.preset, &x.attrs);
                    p.name = x.name.clone();
                    p.category = if x.kind == Kind::Segment {
                        if p.name.is_empty() {
                            let definition = x.preset.and_then(|id| doc.preset(id).ok());
                            p.name = network_preset_name(definition, &mut p.attrs);
                        }
                        Category::Network
                    } else {
                        Category::Format
                    };
                } else if let Ok(x) = sheet.link(id) {
                    p.attrs = doc.attributes(x.preset, &x.attrs);
                    p.category = match x.relation {
                        Relation::Physical => Category::Physical,
                        Relation::Network => Category::Network,
                        _ => Category::Format,
                    };
                    p.name = if p.category == Category::Network {
                        let definition = x.preset.and_then(|id| doc.preset(id).ok());
                        network_preset_name(definition, &mut p.attrs)
                    } else {
                        x.name.clone()
                    };
                }
            }
            let keys = properties::definition_keys(p.category);
            p.attrs.retain(|k, _| keys.iter().any(|(key, _)| key == k));
        }
        self.modal(Dialog::Preset(Box::new(p), true));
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
        // The current palette already identifies its diagram. Keep the
        // qualifier in cross-diagram search results and mixed collections.
        let mut name = part.name();
        if self.lib.parts == Parts::All && self.lib.query.trim().is_empty() && !custom {
            name = match self.prefs.mode {
                Mode::Physical => name.strip_suffix("（物理）"),
                Mode::Logical => name.strip_suffix("（論理）"),
                _ => None,
            }
            .unwrap_or(name);
        }
        let mut job = eg::text::LayoutJob::simple_singleline(
            name.into(),
            FontId::proportional(13.),
            if active { ACCENT } else { INK },
        );
        job.wrap.max_width = (ui.available_width() - 59.).max(24.);
        job.wrap.max_rows = 2;
        job.wrap.break_anywhere = false;
        let text = ui.painter().layout_job(job);
        let title_height = (text.size().y + 8.).max(32.);
        let show_source = custom;
        let source_height = if show_source { 16. } else { 0. };

        let (rect, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), title_height + source_height),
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
        if let Some(fill) = control_fill(&response, active).or_else(|| control_fill(&mark, false)) {
            p.rect_filled(rect, 5., fill);
        }
        focus_ring(p, &response);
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
            part_symbol(p, &shape.icon, icon, color);
        } else {
            swatch(
                p,
                shape
                    .auto_shape
                    .map(Tool::AutoShape)
                    .unwrap_or(Tool::Draw(shape.kind)),
                icon,
                color,
            );
        }
        let x = main.left() + 35.;
        p.galley(
            pos2(x, main.top() + (title_height - text.size().y) / 2.),
            text,
            INK,
        );
        if show_source {
            p.text(
                pos2(x, main.bottom() - 10.),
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
        if self.view.primary.drag_started(&response) {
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
