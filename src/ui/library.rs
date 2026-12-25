mod gallery;
use super::*;
use actions::kind_name;
use canvas::{Map, paint};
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
                let available = ui.available_width() - if query.is_empty() { 0. } else { 26. };
                let hint = match placeholder {
                    "図形・機器・配線を検索" if available < 108. => "検索",
                    "図形・機器・配線を検索" if available < 134. => "図形・機器・配線",
                    "定義名・値で検索" if available < 110. => "定義を検索",
                    _ => placeholder,
                };
                let id = ui.make_persistent_id(("search", placeholder));
                let text = text_input(ui, id, |ui| {
                    ui.add(
                        eg::TextEdit::singleline(query)
                            .id(id)
                            .desired_width(available.max(50.))
                            .margin(eg::Margin::symmetric(1, 2))
                            .frame(false)
                            .hint_text(hint),
                    )
                })
                .on_hover_text(placeholder);
                if !query.is_empty() && ui.add(eg::Button::new("×").frame(false).small()).clicked()
                {
                    query.clear();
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

fn palette_open(ui: &Ui, label: &str) -> bool {
    let id = ui.id().with(("expanded", label));
    ui.data(|d| d.get_temp::<bool>(id).unwrap_or(true))
}

fn palette_header(ui: &mut Ui, label: &str) -> bool {
    let id = ui.id().with(("expanded", label));
    let mut open = palette_open(ui, label);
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
    (Tool::Draw(Kind::Segment), "共通 LAN（セグメント）"),
    (Tool::Link(PathMode::Orthogonal), "接続"),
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
        ui.set_width(ui.available_width().floor());
        ui.spacing_mut().scroll.floating_allocated_width = 0.;
        let panel = self.lib.panel;
        if panel != Panel::Parts {
            ui.horizontal(|ui| {
                ui.label(emphasis(if panel == Panel::Objects {
                    "シート内を検索"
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
                ui.menu_button("…", |ui| {
                    for (kind, label) in [
                        (Parts::Recent, "最近"),
                        (Parts::Favorites, "お気に入り"),
                        (Parts::Templates, "構成テンプレート"),
                        (Parts::Products, "製品別"),
                    ] {
                        if menu(ui, label, "") {
                            self.change_parts(kind);
                        }
                    }
                    ui.separator();
                    if menu(ui, "SVG アイコンを追加…", "") {
                        self.import_asset();
                    }
                })
                .response
                .on_hover_text("最近・お気に入り・テンプレート・SVG 追加");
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
        if normal
            && self.prefs.mode != Mode::Table
            && matches!(
                self.lib.parts,
                Parts::All | Parts::Templates | Parts::Products
            )
        {
            self.template_tabs(ui);
        }
        if normal && self.lib.parts != Parts::All {
            let title = match self.lib.parts {
                Parts::All => "",
                Parts::Recent => "最近",
                Parts::Favorites => "お気に入り",
                Parts::Mine => "マイ部品",
                Parts::Templates => "構成テンプレート",
                Parts::Products => "製品別",
            };
            ui.horizontal(|ui| {
                if ui.link("戻る").clicked() {
                    self.change_parts(Parts::All);
                }
                if !matches!(self.lib.parts, Parts::Templates | Parts::Products) {
                    ui.label(emphasis(title));
                }
            });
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
                self.lib.parts as u8,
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
        let w = ui.available_width();
        let products = (w * 0.35).max(51.);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            for (part, label, width) in [
                (Parts::Templates, "構成テンプレート", w - products - 4.),
                (Parts::Products, "製品別", products),
            ] {
                let active = self.lib.parts == part;
                let (r, res) = ui.allocate_exact_size(vec2(width, 32.), eg::Sense::click());
                let p = ui.painter();
                let fill = control_fill(&res, active).unwrap_or(PAPER);
                p.rect(
                    r,
                    5.,
                    fill,
                    (1., if active { ACCENT } else { LINE }),
                    StrokeKind::Inside,
                );
                let color = if active { ACCENT } else { INK };
                let icon = width > 128. || part == Parts::Products && width > 71.;
                if icon {
                    glyph(
                        p,
                        if part == Parts::Products {
                            Mark::Library
                        } else {
                            Mark::Grid
                        },
                        r.left_center() + vec2(14., 0.),
                        15.,
                        color,
                    );
                }
                let size = if width < 110. { 12. } else { 13. };
                p.text(
                    r.center() + vec2(if icon { 10. } else { 0. }, 0.),
                    Align2::CENTER_CENTER,
                    label,
                    bold(size),
                    color,
                );
                focus_ring(p, &res);
                let help = if part == Parts::Templates {
                    "図の種類に合った汎用構成から始めます"
                } else {
                    "vSphere・Hyper-V・ONTAP などの構成と内部部品"
                };
                if res
                    .on_hover_cursor(eg::CursorIcon::PointingHand)
                    .on_hover_text(help)
                    .clicked()
                {
                    self.change_parts(if active { Parts::All } else { part });
                }
            }
        });
    }

    fn palettes(&mut self, ui: &mut Ui) {
        let mode = self.prefs.mode;
        ui.spacing_mut().item_spacing.y = 2.;
        let equipment = match mode {
            Mode::Rough => "アイコンを置く",
            Mode::Logical => "機器・LAN を置く",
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
            if palette_header(ui, wiring) {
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
                    self.wiring_vlan(ui);
                }
                let room = ui.available_height() - 43.;
                let height = if palette_open(ui, equipment) {
                    (room * 0.45).min(262.)
                } else {
                    room
                };
                eg::ScrollArea::vertical()
                    .scroll_source(eg::scroll_area::ScrollSource {
                        drag: false,
                        ..Default::default()
                    })
                    .id_salt("wiring")
                    .auto_shrink([false, true])
                    .max_height(((height + 2.) / 30.).round().max(2.) * 30. - 2.)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width() - 6.);
                        self.preset_choices(ui, cat, "", false);
                    });
            }
        }
        ui.separator();
        if palette_header(ui, equipment) {
            eg::ScrollArea::vertical()
                .scroll_source(eg::scroll_area::ScrollSource {
                    drag: false,
                    ..Default::default()
                })
                .id_salt("equipment")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(ui.available_width() - 6.);
                    self.equipment(ui)
                });
        }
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
                                self.use_tool(tool);
                            }
                        }
                        if self.view.primary.drag_started(&response)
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
                .filter(|(_, n)| n.to_lowercase().contains(&needle))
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
        if self.lib.parts == Parts::Products {
            let mut open = false;
            let mut templates = vec![];
            for index in 0..self.catalog.products.len() {
                let pack = &self.catalog.products[index];
                let members = pack.members.clone();
                let name = pack.name;
                // Show the first complete example from each library before
                // its other variants. Opening a library reveals all its parts.
                templates.extend(
                    members
                        .iter()
                        .filter_map(|id| all.get(*id))
                        .filter(|p| {
                            p.is_template() && p.uses.iter().any(|&u| Mode::from(u) == mode)
                        })
                        .enumerate(),
                );
                let group = eg::CollapsingHeader::new(emphasis(name))
                    .id_salt(("product", name))
                    .show_unindented(ui, |ui| {
                        let mut items: Vec<_> =
                            members.iter().filter_map(|id| all.get(*id)).collect();
                        items.sort_by_key(|p| {
                            (
                                !p.uses.iter().any(|&u| Mode::from(u) == mode),
                                !p.is_template(),
                            )
                        });
                        for p in items {
                            self.part_row(ui, p);
                        }
                    });
                open |= group.body_response.is_some();
            }
            if !open && !templates.is_empty() {
                ui.separator();
                ui.label(emphasis(match mode {
                    Mode::Logical => "論理構成図のテンプレート",
                    Mode::Physical => "物理構成図のテンプレート",
                    _ => "構成テンプレート",
                }));
                templates.sort_by_key(|(rank, _)| *rank);
                for (_, part) in templates {
                    self.part_row(ui, part);
                }
            }
            return;
        }
        if self.lib.parts == Parts::Mine {
            if ui.button("部品を取り込む…").clicked() {
                self.import_parts();
            }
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

    fn equipment(&mut self, ui: &mut Ui) {
        let all = self.catalog.all.clone();
        let generic = &all.parts[..self.catalog.generic_count];
        let mode = self.prefs.mode;
        let matches = |p: &&parts::Part| p.uses.iter().any(|&u| Mode::from(u) == mode);
        let featured: &[&str] = match mode {
            Mode::Rough => &[
                "icon-users",
                "icon-pc",
                "icon-cloud",
                "icon-lb",
                "icon-server",
                "icon-database",
                "icon-switch",
                "icon-firewall",
                "icon-storage",
            ],
            Mode::Logical => &[
                "logical_switch",
                "logical_l3",
                "bridge",
                "guest",
                "hypervisor",
            ],
            _ => &["switch", "server", "storage", "shelf"],
        };
        let key =
            |p: &parts::Part, name: &str| p.aliases.first().is_some_and(|alias| alias == name);
        for name in featured {
            if let Some(part) = generic.iter().find(|p| key(p, name)) {
                self.part_row(ui, part);
            }
        }
        if mode == Mode::Logical {
            let active = self.tool == Tool::Draw(Kind::Segment);
            if ui.selectable_label(active,"共通 LAN（セグメント）").on_hover_text("例　サーバー 2 台とルーター 1 台を同じ帯へ接続。ポート間の物理配線は不要です。").clicked(){self.use_tool(Tool::Draw(Kind::Segment));}
        }
        for p in generic
            .iter()
            .filter(matches)
            .filter(|p| !p.is_template() && !featured.iter().any(|k| key(p, k)))
        {
            self.part_row(ui, p);
        }
        self.assets(ui, "");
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
                    self.preset_row(ui, Some(p), None, false);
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
    fn wiring_vlan(&mut self, ui: &mut Ui) {
        let preset = self
            .active_wiring()
            .filter(|p| p.category == Category::Network);
        if preset.is_none() && !(matches!(self.tool, Tool::Link(_)) && self.manual_network()) {
            return;
        }
        let id = preset.map(|p| p.id);
        let default = preset
            .and_then(|p| p.attrs.get("vlan"))
            .cloned()
            .unwrap_or_default();
        let mut value = self.lib.wire_fields.get("vlan").unwrap_or(&default).clone();
        let name = palette::network_value(preset, &self.lib.wire_fields, "network")
            .filter(|v| !v.trim().is_empty())
            .unwrap_or(if default.is_empty() && id.is_some() {
                "標準"
            } else {
                "系統なし"
            })
            .to_owned();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            let space = (ui.available_width() - 116.).max(42.);
            ui.add_sized(
                [space, 28.],
                eg::Label::new(eg::RichText::new(&name).color(ACCENT).size(13.)).truncate(),
            )
            .on_hover_text(&name);
            ui.label(subtle("VLAN ID"));
            let field = ui.make_persistent_id(("drawing-vlan", id));
            let response = text_input(ui, field, |ui| {
                ui.add(
                    eg::TextEdit::singleline(&mut value)
                        .id(field)
                        .desired_width((ui.available_width() - 14.).max(40.))
                        .margin(eg::Margin::symmetric(6, 5))
                        .hint_text("任意"),
                )
            });
            if response.changed() {
                if value == default
                    && (id.is_some() || self.lib.wire_fields.contains_key("network"))
                {
                    self.lib.wire_fields.remove("vlan");
                } else {
                    self.lib.wire_fields.insert("vlan".into(), value);
                }
            }
            response.on_hover_text(
                "これから引く線に適用します。登録済みの定義と作図済みの線は変わりません。",
            );
        });
    }

    fn preset_choices(&mut self, ui: &mut Ui, cat: Category, query: &str, all: bool) -> usize {
        let doc = self.edit().snapshot();
        // Include combinations already used on this sheet without creating
        // new definitions or copying unrelated notes, ports and names.
        let mut variants =
            std::collections::HashMap::<Option<Id>, std::collections::BTreeSet<Attributes>>::new();
        if cat == Category::Network {
            for link in self
                .sheet()
                .links
                .iter()
                .filter(|l| l.relation == Relation::Network)
            {
                let id = link.preset.filter(|id| {
                    doc.preset(*id)
                        .is_ok_and(|p| p.category == Category::Network)
                });
                let fields: Attributes = link
                    .attrs
                    .iter()
                    .filter(|(k, v)| {
                        matches!(k.as_str(), "network" | "vlan")
                            && (id.is_some() || !v.trim().is_empty())
                    })
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                if !fields.is_empty() {
                    variants.entry(id).or_default().insert(fields);
                }
            }
            if !self.lib.wire_fields.is_empty() {
                variants
                    .entry(self.lib.style)
                    .or_default()
                    .insert(self.lib.wire_fields.clone());
            }
        }
        let mut items = vec![];
        for fields in variants.remove(&None).unwrap_or_default() {
            let label = doc.network_labels(None, &fields).join(" ").to_lowercase();
            let search =
                format!("{} {label} {}", category_name(cat), label.replace(' ', "")).to_lowercase();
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
            if preset_match(&doc, p, query) {
                items.push((Some(p), Attributes::new()));
            }
            if let Some(fields) = variants.remove(&Some(p.id)) {
                let mut seen =
                    std::collections::HashSet::from([doc.network_labels(Some(p.id), &p.attrs)]);
                for local in fields {
                    let mut instance = p.clone();
                    instance.attrs.extend(local.clone());
                    if seen.insert(doc.network_labels(Some(p.id), &instance.attrs))
                        && preset_match(&doc, &instance, query)
                    {
                        items.push((Some(p), local));
                    }
                }
            }
        }
        if items.is_empty() {
            return 0;
        }
        let suggested = if cat == Category::Physical {
            ["10GbE", "10G DAC", "25GbE", "100GbE"]
        } else {
            ["業務系", "管理系", "ストレージ系", "外部接続系"]
        };
        // Group by the actual system, including manually entered wires with
        // no definition ID. Keep an unnumbered choice beside its VLANs.
        let mut numbered = std::collections::HashMap::new();
        if cat == Category::Network {
            for (i, (p, fields)) in items.iter().enumerate() {
                if let Some(name) = palette::network_value(*p, fields, "network")
                    && !name.trim().is_empty()
                    && palette::network_value(*p, fields, "vlan")
                        .is_some_and(|v| !v.trim().is_empty())
                {
                    numbered.entry(name.trim().to_owned()).or_insert(i);
                }
            }
        }
        let group = |p: Option<&Preset>, fields: &Attributes| {
            palette::network_value(p, fields, "network")
                .and_then(|name| numbered.get(name.trim()).copied())
        };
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
            if cat == Category::Network {
                self.wiring_vlan(ui);
            }
        }
        for (p, fields) in &items {
            self.preset_row(ui, *p, Some(fields), group(*p, fields).is_some());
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
                    "VLAN 未指定"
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
    fn preset_row(
        &mut self,
        ui: &mut Ui,
        preset: Option<&Preset>,
        values: Option<&Attributes>,
        has_variants: bool,
    ) {
        let id = preset.map(|p| p.id);
        let manage = values.is_none();
        let empty = Attributes::new();
        let fields = values.unwrap_or(&empty);
        let active = !manage && self.lib.style == id && self.lib.wire_fields == *fields;
        let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), 28.), eg::Sense::click());
        // Changing the VLAN can insert a new checked row below the fold.
        // Reveal it once; don't fight a user scrolling back to other choices.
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
        let a = r.left_center() + vec2(6., 0.);
        let style = preset.map_or_else(
            || Relation::Network.line_style(Style::default()),
            Preset::preview_style,
        );
        let color = rgb(style.stroke.as_deref().unwrap_or(render::EDGE));
        line(
            &p,
            a,
            a + vec2(26., 0.),
            Stroke::new(style.width.unwrap_or(2) as f32, color),
            style.dashed.unwrap_or(false),
        );
        let doc = self.edit().doc();
        let (name, detail) = if let Some(preset) = preset
            && fields.is_empty()
        {
            let (name, mut detail) = preset_labels(doc, preset);
            if has_variants
                && preset.attrs.get("vlan").is_none_or(|v| v.is_empty())
                && detail.is_empty()
            {
                detail = "VLAN 未指定".into();
            }
            (name, detail)
        } else {
            let attrs = doc.attributes(id, fields);
            let mut parts = doc.network_labels(id, &attrs);
            let detail = if parts.len() > 1 {
                parts.pop().unwrap()
            } else if attrs.get("vlan").is_some_and(|v| v.is_empty())
                || has_variants && !attrs.contains_key("vlan")
            {
                "VLAN 未指定".into()
            } else {
                String::new()
            };
            let name = if parts.is_empty() {
                "系統なし".into()
            } else {
                parts.join("  ")
            };
            (name, detail)
        };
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
        job.wrap.max_width = (right - a.x - 36. - tag).max(16.);
        job.wrap.max_rows = 1;
        let title = p.layout_job(job);
        let end = a.x + 36. + title.size().x;
        p.galley(a + vec2(36., -title.size().y * 0.5), title, INK);
        if active {
            let c = r.left_center() + vec2(19., 0.);
            p.circle_filled(c, 8., ACTIVE);
            p.line_segment([c - vec2(5., 0.), c + vec2(-1., 4.)], (2., ACCENT));
            p.line_segment([c + vec2(-1., 4.), c + vec2(6., -4.)], (2., ACCENT));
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
                        "この定義で共通 LAN を置く"
                    } else {
                        "この設定で共通 LAN を置く"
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
        let help = if manage {
            "定義を編集"
        } else {
            "始点と終点を順に選んで連続配線。Esc で終了"
        };
        if res
            .on_hover_text(format!(
                "{}　{} {}\n{help}",
                name,
                detail,
                preset
                    .and_then(|p| p.attrs.get("subnet"))
                    .map_or("", String::as_str)
            ))
            .clicked()
        {
            if let Some(preset) = preset
                && manage
            {
                self.modal(Dialog::Preset(Box::new(preset.clone()), false));
            } else {
                self.start_connection(id);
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
            let id = ui.make_persistent_id("replace");
            text_input(ui, id, |ui| {
                ui.add(
                    eg::TextEdit::singleline(&mut self.lib.replace)
                        .id(id)
                        .desired_width(f32::INFINITY)
                        .hint_text("置換後の文字列"),
                )
            });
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
                && !p.title_overridden(attrs)
            {
                values.insert(0, doc.preset_title(p));
            }
            values.join("  ")
        };
        for s in &sheet.shapes {
            let path = properties::structure::path_name(&doc, sheet, s);
            let mut info = detail(s.preset, &s.attrs);
            if let Some(parent) = s.parent.and_then(|id| sheet.shape(id).ok()) {
                info = format!(
                    "{}  {info}",
                    properties::structure::path_name(&doc, sheet, parent)
                );
            }
            for entry in &s.entries {
                info.push_str("  ");
                info.push_str(&doc.entry_info(entry).0);
            }
            add(
                actions::shape_name(s),
                Some(s.id),
                None,
                s.bounds.origin(),
                if s.kind == Kind::Segment {
                    &path
                } else {
                    &s.name
                },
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
            let mut info = format!(
                "{}  {}",
                render::link_label(&doc, l),
                detail(l.preset, &l.attrs)
            );
            for id in &l.trunk {
                info.push_str("  ");
                info.push_str(&detail(Some(*id), &Attributes::new()));
            }
            let ends = format!(
                "{} → {}",
                properties::links::endpoint_label(&doc, sheet, &l.start),
                properties::links::endpoint_label(&doc, sheet, &l.end)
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
                        .map(|leg| properties::links::endpoint_label(&doc, sheet, &leg.end))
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
            .scroll_source(eg::scroll_area::ScrollSource {
                drag: false,
                ..Default::default()
            })
            .id_salt("objects")
            .auto_shrink([false, false])
            .show_rows(ui, 43., rows.len(), |ui, range| {
                for i in range {
                    let (kind, id, port, at, name, info) = &rows[i];
                    let active = id.is_some() && self.single() == *id && self.port == *port;
                    let (r, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 43.), eg::Sense::click());
                    let p = ui.painter_at(r);
                    if let Some(fill) = control_fill(&response, active) {
                        p.rect_filled(r, 4., fill);
                    }
                    focus_ring(&p, &response);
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
                        properties::forms::AfterEdit::SearchResult {
                            id: *id,
                            port: *port,
                            at: *at,
                        }
                        .queue(ui);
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
        let name = part.name();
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
        let show_source = custom || (self.lib.parts == Parts::Products && part.is_template());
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
            let map = Map::new(icon, Vec2::ZERO, 1.);
            for item in render::symbol(&shape.icon, render::frame(0., 0., 24., 24.), &hex(color)) {
                paint::primitive(p, map, &item, None);
            }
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
