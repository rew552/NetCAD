mod gallery;
pub(super) mod home;
pub(super) mod networks;
mod objects;
mod wiring;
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

fn swatch(p: &eg::Painter, mode: Mode, tool: Tool, r: eg::Rect, color: Color) {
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
        Tool::Draw(Kind::Trunk) => {
            for x in [-5., 5.] {
                p.line_segment([c + vec2(x, -11.) * scale, c + vec2(x, 11.) * scale], edge);
            }
            dashed_box(
                p,
                eg::Rect::from_center_size(c, vec2(24., 12.) * scale),
                edge,
            );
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
        Tool::Link(path) => glyph(
            p,
            if path == PathMode::Straight {
                Mark::Direct
            } else if mode == Mode::Rough {
                Mark::ArrowConnector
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
fn section(ui: &mut Ui, label: &str, open: bool, reveal: bool, content: impl FnOnce(&mut Ui)) {
    // CollapsingHeader extends even a narrow panel to fit unwrapped text.
    // Reserve the disclosure triangle before measuring the heading.
    let width = ui.available_width() - ui.spacing().indent - ui.spacing().button_padding.x;
    let title = eg::WidgetText::from(emphasis(label)).into_galley(
        ui,
        Some(eg::TextWrapMode::Wrap),
        width.max(24.),
        eg::TextStyle::Button,
    );
    let section = eg::CollapsingHeader::new(title)
        .default_open(open)
        .open(reveal.then_some(true))
        .id_salt(label)
        .show_unindented(ui, content);
    // Reveal the newly opened choices below the fold. Stop following the
    // header once expansion ends so a user can scroll long lists freely.
    if reveal {
        section
            .header_response
            .scroll_to_me_animation(Some(eg::Align::TOP), eg::style::ScrollAnimation::none());
    } else if !open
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
pub(super) fn search_box(ui: &mut Ui, query: &mut String, placeholder: &str) -> eg::Response {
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
pub(super) fn preset_match(doc: &Document, p: &Preset, q: &str) -> bool {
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

pub(super) fn physical_name(p: &Preset) -> String {
    let mut parts = ["speed", "standard", "medium"]
        .iter()
        .filter_map(|key| p.attribute(key))
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if parts.is_empty() {
        if let Some(color) = &p.style.stroke {
            parts.push(color.clone());
        }
        if let Some(dashed) = p.style.dashed {
            parts.push(if dashed { "破線" } else { "実線" }.into());
        }
        if let Some(w) = p.style.width {
            parts.push(format!("{w} px"));
        }
    }
    parts.join(" / ")
}

pub(super) fn preset_detail(preset: &Preset) -> String {
    let attr = |key| preset.attrs.get(key).map_or("", String::as_str);
    match preset.category {
        Category::Network => preset.vlan_detail(),
        Category::Physical if preset.name == physical_name(preset) => String::new(),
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

fn connection_label(mode: Mode) -> &'static str {
    if mode == Mode::Rough {
        "矢印でつなぐ"
    } else {
        "線を引く"
    }
}

fn special_tools(mode: Mode) -> [(Tool, &'static str); 6] {
    [
        (Tool::Draw(Kind::Trunk), "トランク枠"),
        (Tool::Draw(Kind::Segment), "LANを描く"),
        (Tool::Link(PathMode::Orthogonal), connection_label(mode)),
        (Tool::Link(PathMode::Straight), "直線接続"),
        (Tool::Cable, "分岐配線"),
        (Tool::Draw(Kind::Legend), "凡例"),
    ]
}

impl App {
    pub(super) fn change_parts(&mut self, parts: Parts) {
        self.lib.parts = parts;
        self.lib.query.clear();
        self.lib.panel = Panel::Parts;
    }
    pub(super) fn selected_category(&self) -> Option<Category> {
        let ids = self.selection.ids();
        let cat = self.sheet().definition_target(*ids.first()?)?.0;
        ids.iter()
            .all(|id| {
                self.sheet()
                    .definition_target(*id)
                    .is_some_and(|(c, ..)| c == cat)
            })
            .then_some(cat)
    }
    pub(super) fn drawing_network(&self) -> bool {
        match self.tool {
            Tool::Draw(Kind::Segment) => true,
            Tool::Link(_) => self.active_wiring().map_or_else(
                || {
                    self.prefs.mode == Mode::Logical
                        || self
                            .view
                            .wire
                            .as_ref()
                            .is_some_and(|end| self.lan_endpoint(end))
                },
                |p| p.category == Category::Network,
            ),
            _ => false,
        }
    }

    pub(super) fn definition_category(&self) -> Category {
        let category = if self.drawing_network() {
            Some(Category::Network)
        } else if matches!(self.tool, Tool::Link(_) | Tool::Cable) {
            Some(Category::Physical)
        } else {
            self.selected_category()
        };
        category.unwrap_or(if self.prefs.mode == Mode::Physical {
            Category::Physical
        } else {
            Category::Network
        })
    }
    pub fn library(&mut self, ui: &mut Ui) {
        // Reserve a constant gutter: animated scroll bars must not move
        // the sheet by a fraction of a pixel while editing a label.
        ui.set_width(ui.available_width().floor() - 1.);
        ui.spacing_mut().scroll.floating_allocated_width = 0.;
        if self.lib.panel == Panel::Objects {
            ui.horizontal(|ui| {
                ui.label(emphasis("コンポーネント一覧"));
                ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                    if ui.button("×").on_hover_text("作図に戻る  Esc").clicked() {
                        self.close_left_view(ui.ctx());
                    }
                });
            });
            self.object_list(ui);
            return;
        }
        let search = {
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
                let favorites = self.lib.parts == Parts::Favorites;
                if ui
                    .add_sized(
                        [30., 30.],
                        eg::Button::new(eg::RichText::new("★").color(ACCENT)).selected(favorites),
                    )
                    .on_hover_text(if favorites {
                        "作図に戻る"
                    } else {
                        "お気に入り"
                    })
                    .clicked()
                {
                    self.change_parts(if favorites {
                        Parts::All
                    } else {
                        Parts::Favorites
                    });
                }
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
        if search.changed() {
            self.lib.parts = Parts::All;
        }
        let normal = self.lib.query.trim().is_empty();
        if normal && self.lib.parts != Parts::All {
            ui.horizontal(|ui| {
                if ui.link("戻る").on_hover_text("作図に戻る  Esc").clicked() {
                    self.close_left_view(ui.ctx());
                }
                ui.label(emphasis(if self.lib.parts == Parts::Favorites {
                    "お気に入り"
                } else {
                    "マイ部品"
                }));
            });
        } else if normal {
            ui.push_id(("parts", self.prefs.mode as u8), |ui| self.palettes(ui));
            return;
        }
        eg::ScrollArea::vertical()
            .scroll_source(eg::scroll_area::ScrollSource {
                drag: false,
                ..Default::default()
            })
            .id_salt(("library", self.prefs.mode as u8, self.lib.parts, normal))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.;
                ui.push_id(("parts", self.prefs.mode as u8), |ui| self.parts(ui));
            });
    }

    fn palettes(&mut self, ui: &mut Ui) {
        let mode = self.prefs.mode;
        ui.spacing_mut().item_spacing.y = 2.;
        let equipment = match mode {
            Mode::Rough => "アイコンを置く",
            _ => "機器を置く",
        };
        ui.add_space(3.);
        self.basic_shapes(ui);
        if mode == Mode::Table {
            self.home_tools(ui);
            return;
        }
        if mode == Mode::Rough {
            self.connection_tools(ui);
        } else {
            ui.separator();
            let (cat, wiring) = if mode == Mode::Logical {
                (Category::Network, "論理配線")
            } else {
                (Category::Physical, "物理配線")
            };
            if palette_header(ui, wiring) {
                self.wiring_picker(ui, cat);
                self.connection_tools(ui);
            }
        }
        ui.separator();
        self.equipment(ui, equipment);
    }

    fn tiles(&mut self, ui: &mut Ui, label: &str, tools: &[(Tool, &str)]) {
        if tools.is_empty() {
            return;
        }
        section(ui, label, true, false, |ui| self.tool_grid(ui, tools));
    }
    fn tool_grid(&mut self, ui: &mut Ui, tools: &[(Tool, &str)]) {
        // Reserve space for the full connector label, including in favorites.
        let n = if self.prefs.mode == Mode::Rough
            && tools
                .iter()
                .any(|(t, _)| *t == Tool::Link(PathMode::Orthogonal))
        {
            ((ui.available_width() + 4.) / 80.).floor().clamp(1., 4.) as usize
        } else if ui.available_width() >= 252. {
            4
        } else {
            3
        };
        let w = (ui.available_width() - 4. * (n - 1) as f32) / n as f32;
        ui.spacing_mut().item_spacing = vec2(4., 4.);
        for row in tools.chunks(n) {
            ui.horizontal(|ui| {
                for &(tool, name) in row {
                    let (area, response) =
                        ui.allocate_exact_size(vec2(w, 58.), eg::Sense::click_and_drag());
                    // Search and favorites expose the same connector as
                    // the tab palette, even when another preset is active.
                    let connector = tool == Tool::Link(PathMode::Orthogonal);
                    let active = self.tool == tool && (!connector || self.tab_wire_active());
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
                        self.prefs.mode,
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
                    let drag = tool != Tool::Draw(Kind::Legend)
                        && self.view.primary.drag_started(&response);
                    if tool == Tool::Draw(Kind::Legend) && response.clicked() {
                        self.legend_dialog(None, false);
                    } else if tool == Tool::Cable && response.clicked() {
                        self.modal(Dialog::Cable(self.lib.cable.clone()));
                    } else if response.clicked() || drag {
                        if connector {
                            self.select_tab_tool(tool);
                        } else {
                            self.select_drawing_tool(tool);
                        }
                        if drag {
                            self.view.drop = Some(tool);
                        }
                    }
                    response.on_hover_text(format!(
                        "{name}  クリックして配置\n右クリックでお気に入りを変更"
                    ));
                }
            });
        }
    }
    fn favorites(&mut self, ui: &mut Ui) {
        let common = COMMON.map(|k| (Tool::Draw(k), kind_name(k)));
        let special = special_tools(self.prefs.mode);
        let all = self.catalog.all.clone();
        let keys = &self.prefs.favorites;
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
            ui.label(subtle("部品は★、図形は右クリックで登録"));
        }
        for p in parts {
            self.part_row(ui, p, false);
        }
        self.tool_grid(ui, &items);
    }

    fn parts(&mut self, ui: &mut Ui) {
        let mode = self.prefs.mode;
        let common = COMMON.map(|k| (Tool::Draw(k), kind_name(k)));
        let special = special_tools(mode);
        let all = self.catalog.all.clone();
        let query = self.lib.query.trim().to_owned();
        if !query.is_empty() {
            let mut hits = self.catalog.search(&all, &query);
            let mut count = 0;
            for cat in [Category::Network, Category::Physical] {
                let doc = self.edit().snapshot();
                let items = networks::palette(&doc, cat);
                count += self.preset_choices(ui, cat, &query, items, true);
            }
            let needle = parts::search_key(&query);
            let named_product = self.catalog.products.iter().any(|pack| {
                pack.name
                    .split_whitespace()
                    .any(|word| word.eq_ignore_ascii_case(&needle))
            });
            hits.sort_by_cached_key(|(p, _)| {
                let name = parts::search_key(p.name());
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
                // Keep physical/logical parts and templates reachable when a
                // product or a short substring matches an entire icon pack.
                let other_icon = (mode != Mode::Rough || named_product)
                    && p.uses == [parts::DiagramUse::Rough]
                    && !p.is_template()
                    && name != needle;
                (
                    other_icon,
                    tier,
                    tier != 0 && !p.uses.iter().any(|&u| Mode::from(u) == mode),
                )
            });
            let mut last = None;
            for (part, pack) in hits {
                let category = pack.unwrap_or_else(|| self.catalog.heading(part));
                if last != Some(category) {
                    last = Some(category);
                    ui.add_space(4.);
                    ui.label(emphasis(category));
                }
                self.part_row(ui, part, false);
                count += 1;
            }
            let tools: Vec<_> = special
                .iter()
                .chain(&common)
                .filter(|(t, n)| {
                    n.to_lowercase().contains(&needle)
                        || *t == Tool::Link(PathMode::Orthogonal) && "線を引く".contains(&needle)
                        || *t == Tool::Cable && "ブレークアウト配線".contains(&needle)
                        || *t == Tool::Draw(Kind::Rectangle) && "四角形".contains(&needle)
                        || *t == Tool::Draw(Kind::Segment) && "セグメント".contains(&needle)
                        || *t == Tool::Draw(Kind::Trunk) && "trunk".contains(&needle)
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
        if self.lib.parts == Parts::Favorites {
            self.favorites(ui);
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
                    self.part_row(ui, p, false);
                }
            }
            if !self.edit().doc().assets.is_empty() {
                ui.label(emphasis("この文書のアイコン"));
                self.assets(ui, "");
            }
        }
    }

    fn home_tools(&mut self, ui: &mut Ui) {
        if !self.prefs.favorites.is_empty() {
            ui.separator();
            if palette_header(ui, "お気に入り") {
                eg::ScrollArea::vertical()
                    .id_salt("home-favorites")
                    .scroll_source(eg::scroll_area::ScrollSource {
                        drag: false,
                        ..Default::default()
                    })
                    .max_height(ui.available_height() * 0.22)
                    .show(ui, |ui| self.favorites(ui));
            }
        }
        ui.separator();
        self.home_browser(ui);
    }

    fn equipment(&mut self, ui: &mut Ui, label: &str) {
        let all = self.catalog.all.clone();
        let mode = self.prefs.mode;
        let pack = if mode == Mode::Rough {
            self.lib.icon_pack
        } else {
            None
        };
        let groups = if let Some(name) = pack {
            self.catalog.vendor_groups(&all, name)
        } else {
            self.catalog.equipment_groups(&all, mode)
        };
        let id = ui.id().with(("expanded", label));
        let mut jump = None;
        let open = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.;
                let compact = ui.available_width() < 194.;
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
                        eg::ScrollArea::vertical().max_height(320.).show(ui, |ui| {
                            for (name, _) in &groups {
                                if menu(ui, name, "") {
                                    jump = Some(*name);
                                }
                            }
                        });
                    });
                }
                open
            })
            .inner;
        if !open {
            return;
        }
        if mode == Mode::Rough {
            let current = pack.map_or(ProductFilter::Standard, ProductFilter::Product);
            if let Some(next) = home::picker(
                ui,
                &self.catalog.icon_sources(),
                current,
                &mut self.lib.product_query,
                true,
            ) && next != current
            {
                self.lib.icon_pack = match next {
                    ProductFilter::Product(name) => Some(name),
                    _ => None,
                };
                self.use_tool(Tool::Select);
            }
        }
        eg::ScrollArea::vertical()
            .scroll_source(eg::scroll_area::ScrollSource {
                drag: false,
                ..Default::default()
            })
            .id_salt(("equipment", pack))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width() - 6.);
                for (i, (name, items)) in groups.into_iter().enumerate() {
                    if i > 0 {
                        ui.add_space(5.);
                    }
                    if mode == Mode::Rough {
                        // Keep the first endpoints and network equipment in
                        // view. A category jump also opens a folded section.
                        section(
                            ui,
                            name,
                            i == 0 || (matches!(pack, None | Some("Cisco")) && i == 1),
                            jump == Some(name),
                            |ui| {
                                for p in items {
                                    self.part_row(ui, p, false);
                                }
                            },
                        );
                        continue;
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
                        self.part_row(ui, p, false);
                    }
                }
                if pack.is_none() {
                    self.assets(ui, "");
                }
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

    fn preset_choices(
        &mut self,
        ui: &mut Ui,
        cat: Category,
        query: &str,
        mut items: Vec<&Preset>,
        search: bool,
    ) -> usize {
        let doc = self.edit().doc();
        items.retain(|p| preset_match(doc, p, query));
        if items.is_empty() {
            return 0;
        }
        if search {
            ui.add_space(4.);
            ui.label(emphasis(if cat == Category::Physical {
                "物理配線"
            } else {
                "論理配線"
            }));
        }
        for p in &items {
            if self.preset_row(ui, p) && !search {
                ui.close();
            }
        }
        items.len()
    }
    pub fn wiring_title(&self) -> Option<String> {
        let p = self.active_wiring()?;
        let kind = if self.drawing_network() {
            "論理配線"
        } else {
            "物理配線"
        };
        Some(format!("{kind}  {}", preset_caption(self.edit().doc(), p)))
    }

    fn preset_row(&mut self, ui: &mut Ui, preset: &Preset) -> bool {
        let id = preset.id;
        let cat = preset.category;
        let active = self.lib.style == Some(id);
        let subnet = preset.attribute("subnet").unwrap_or("").trim();
        let height = if subnet.is_empty() { 28. } else { 42. };
        let (r, res) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), eg::Sense::click());
        // Reveal a new definition once in document order without selecting it.
        let added = self.lib.style.is_none() && self.lib.registered == Some(id);
        if (active || added) && self.lib.query.is_empty() {
            if added {
                self.lib.registered = None;
            }
            let key = ui.id().with("active-wire");
            let current = eg::Id::new((id, ui.clip_rect().height().round() as i32));
            let changed = ui.data_mut(|d| {
                let previous = d.get_temp::<eg::Id>(key);
                d.insert_temp(key, current);
                previous != Some(current)
            });
            if changed && !ui.clip_rect().contains_rect(r) {
                res.scroll_to_me_animation(None, eg::style::ScrollAnimation::none());
            }
        }
        // Qualifying duplicate VLAN names can require scanning the document.
        // Only resolve and lay out the rows visible in this scroll area.
        if !ui.is_rect_visible(r) {
            return false;
        }
        let doc = self.edit().doc();
        let (name, detail) = preset_labels(doc, preset);
        let p = ui.painter_at(r);
        if let Some(fill) = control_fill(&res, active) {
            p.rect_filled(r, 4., fill);
        }
        focus_ring(&p, &res);
        let sample = 26.;
        let gap = 10.;
        let a = r.left_top() + vec2(6., 14.);
        let lan = self.tool == Tool::Draw(Kind::Segment) && cat == Category::Network;
        let style = if lan {
            Style::lan_line(Some(preset))
        } else {
            preset.preview_style()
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
        {
            let in_picker = self.lib.query.trim().is_empty();
            let actions = |ui: &mut Ui| {
                if self.selected_category() == Some(cat) && menu(ui, "選択に適用", "F4 で繰り返し")
                {
                    properties::forms::AfterEdit::Preset(id).queue(ui);
                }
                if menu(ui, "定義を編集…", "") {
                    self.edit_definition(cat, id);
                }
                if cat == Category::Network && menu(ui, "この定義でLANを横線で描く", "")
                {
                    self.use_tool(Tool::Draw(Kind::Segment));
                    self.lib.style = Some(id);
                }
            };
            if in_picker {
                // A second memory-backed popup would close its parent immediately.
                let key = res.id.with("wire-context");
                let frame = ui.ctx().cumulative_frame_nr();
                let mut open = res.secondary_clicked()
                    || ui.data(|d| {
                        d.get_temp::<u64>(key)
                            .is_some_and(|last| frame.saturating_sub(last) <= 1)
                    });
                if open {
                    eg::Popup::menu(&res)
                        .open_bool(&mut open)
                        .align(eg::RectAlign::RIGHT_START)
                        .show(actions);
                    if open {
                        ui.data_mut(|d| d.insert_temp(key, frame));
                    } else {
                        ui.data_mut(|d| d.remove::<u64>(key));
                    }
                }
            } else {
                res.context_menu(actions);
            }
        }
        res.widget_info(|| {
            eg::WidgetInfo::selected(
                eg::WidgetType::SelectableLabel,
                ui.is_enabled(),
                active,
                format!("配線 {name} {detail} {subnet}"),
            )
        });
        let help = "作図用の定義を選択します。配置済みの線は変わりません";
        if res
            .on_hover_cursor(eg::CursorIcon::PointingHand)
            .on_hover_text(format!("{name}　{detail} {subnet}\n{help}"))
            .clicked()
            && !properties::forms::composing(ui.ctx())
        {
            let mode = if cat == Category::Physical {
                Mode::Physical
            } else {
                Mode::Logical
            };
            if self.prefs.mode != mode {
                self.switch_mode(ui.ctx(), mode);
            }
            if self.prefs.mode == mode {
                self.lib.query.clear();
                self.lib.registered = None;
                self.lib.style = Some(id);
            }
            return true;
        }
        false
    }

    pub fn new_definition(&mut self, ctx: &Context, category: Category) {
        if properties::forms::composing(ctx) || !self.commit_text() {
            return;
        }
        if let Some(p) = self.wire_definition().filter(|p| p.category == category) {
            self.edit_definition(category, p.id);
        } else {
            self.show_definitions(
                dialogs::network_table::blank(category),
                matches!(
                    self.tool,
                    Tool::Link(_) | Tool::Draw(Kind::Segment) | Tool::Cable
                ),
            );
        }
    }
    pub fn show_definitions(&mut self, row: Preset, pick: bool) {
        self.modal(Dialog::Networks(dialogs::network_table::Wizard::new(
            self.edit().doc(),
            row,
            pick,
        )));
    }
    pub fn edit_definition(&mut self, category: Category, id: Id) {
        self.modal(Dialog::Networks(dialogs::network_table::Wizard::edit(
            self.edit().doc(),
            category,
            id,
        )));
    }
}

impl App {
    fn part_row(&mut self, ui: &mut Ui, part: &parts::Part, home: bool) {
        let id = part.id();
        let tool = Tool::Part(id);
        let key = tool.library_key().unwrap();
        let active = self.tool == tool;
        let saved = self.prefs.favorites.contains(&key);
        let custom = self.catalog.custom(id);
        // The current palette already identifies its diagram. Keep the
        // qualifier in cross-diagram search results and mixed collections.
        let shape = &part.drawing.shapes[0];
        let compact = (home || shape.kind == Kind::Icon) && ui.available_width() < 185.;
        let mut name = part.name();
        if self.lib.parts == Parts::All && self.lib.query.trim().is_empty() && !custom {
            name = match self.prefs.mode {
                Mode::Rough if self.lib.icon_pack == Some("Cisco") => {
                    match part.category.as_str() {
                        "Catalyst" if compact && shape.icon == "cisco:stackwise" => {
                            Some("StackWise")
                        }
                        "ISR" | "ASR" => Some("ルーター"),
                        "MDS" => Some("FC スイッチ"),
                        "Secure Firewall" => Some("ファイアウォール"),
                        _ => name
                            .strip_prefix(&part.category)
                            .and_then(|s| s.strip_prefix(' ')),
                    }
                }
                Mode::Physical => name.strip_suffix("（物理）"),
                Mode::Logical => name.strip_suffix("（論理）"),
                _ => None,
            }
            .unwrap_or(name);
        }
        let remembered = home && self.lib.home.current().selected == Some(id);
        let diagram = (home && part.is_template() && self.lib.home.diagram.is_none())
            .then(|| home::diagram_name(part.uses.first().copied()));
        let leading = if compact { 29. } else { 35. };
        let star_width = if compact { 20. } else { 24. };
        let badge_width = if diagram.is_some() { 26. } else { 0. };
        let available = (ui.available_width() - leading - star_width).max(24.);
        let mut job = eg::text::LayoutJob::simple_singleline(
            name.into(),
            FontId::proportional(if compact { 12. } else { 13. }),
            if active { ACCENT } else { INK },
        );
        job.wrap.max_width = (available - badge_width).max(24.);
        job.wrap.max_rows = 2;
        job.wrap.break_anywhere = false;
        let text = ui.painter().layout_job(job);
        let source = if custom {
            self.catalog.source(part)
        } else if home {
            self.home_caption(part, false)
        } else {
            String::new()
        };
        let detail = (!source.is_empty()).then(|| {
            let mut job =
                eg::text::LayoutJob::simple_singleline(source, FontId::proportional(10.5), ACCENT);
            job.wrap.max_width = available;
            job.wrap.max_rows = 1;
            ui.painter().layout_job(job)
        });
        let inline = home
            && diagram.is_none()
            && detail.as_ref().is_some_and(|s| {
                !s.text().contains('・') && text.size().x + s.size().x + 8. <= available
            });
        let row_height = if ui.ctx().content_rect().height() < 690. {
            28.
        } else {
            32.
        };
        let title_height = (text.size().y + 8.).max(row_height);
        let source_height = if detail.is_some() && !inline { 16. } else { 0. };

        let (rect, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), title_height + source_height),
            eg::Sense::hover(),
        );
        let (main, star) = rect.split_left_right_at_x(rect.right() - star_width);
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
        if remembered && !active {
            p.rect_filled(
                eg::Rect::from_min_size(rect.min + vec2(0., 4.), vec2(2., rect.height() - 8.)),
                1.,
                ACCENT,
            );
        }
        focus_ring(p, &response);
        let color = if active && shape.kind != Kind::Icon {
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
        let icon = eg::Rect::from_center_size(
            main.left_center() + vec2(if compact { 13. } else { 16. }, 0.),
            Vec2::splat(if compact && home { 20. } else { 24. }),
        );
        if !shape.icon.is_empty() {
            part_symbol(p, &shape.icon, icon, color);
        } else if let Some(role) = shape.logical_role {
            let stroke = Stroke::new(1.25_f32, color);
            let cell = icon.shrink2(vec2(0.5, 3.));
            match role {
                LogicalRole::Vrf => {
                    dashed_box(p, cell, stroke);
                    for dx in [-5., 5.] {
                        let slot =
                            eg::Rect::from_center_size(cell.center() + vec2(dx, 1.), vec2(7., 6.));
                        p.rect_stroke(slot, 1., stroke, StrokeKind::Inside);
                    }
                }
                LogicalRole::Interface => {
                    p.rect_stroke(cell, 2., stroke, StrokeKind::Inside);
                    p.text(cell.center(), Align2::CENTER_CENTER, "IF", bold(11.), color);
                }
            }
        } else {
            swatch(
                p,
                self.prefs.mode,
                shape
                    .auto_shape
                    .map(Tool::AutoShape)
                    .unwrap_or(Tool::Draw(shape.kind)),
                icon,
                color,
            );
        }
        let x = main.left() + leading;
        p.galley(
            pos2(x, main.top() + (title_height - text.size().y) / 2.),
            text,
            INK,
        );
        if let Some(label) = detail {
            let at = if inline {
                main.right_center() - vec2(label.size().x, label.size().y * 0.5)
            } else {
                pos2(x, main.bottom() - 10. - label.size().y * 0.5)
            };
            p.galley(at, label, ACCENT);
        }
        if let Some(kind) = diagram {
            p.text(
                main.right_center(),
                Align2::RIGHT_CENTER,
                kind,
                FontId::proportional(11.),
                MUTED,
            );
        }
        if !home && !hover && !saved && !part.is_template() && !shape.ports.is_empty() {
            p.text(
                star.center(),
                Align2::CENTER_CENTER,
                format!("{}P", shape.ports.len()),
                FontId::proportional(10.5),
                MUTED,
            );
        }
        if hover || saved || shape.kind == Kind::Icon {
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
        let drag = self.view.primary.drag_started(&response);
        if response.clicked() || drag {
            self.use_tool(tool);
            if home {
                self.lib.home.current_mut().selected = Some(id);
            }
            if drag {
                self.view.drop = Some(tool);
            }
        }
        response.on_hover_ui(|ui| {
            ui.set_width(268.);
            ui.label(emphasis(part.name()));
            let caption = if home {
                self.home_caption(part, true)
            } else {
                format!(
                    "{}    ·    {}",
                    self.catalog.heading(part),
                    self.catalog.source(part)
                )
            };
            ui.label(subtle(&caption));
            catalog::preview(ui, part, 154.);
            let d = &part.drawing;
            ui.label(subtle(&format!(
                "{} 図形    {} 接続",
                d.shapes.len(),
                d.links.len()
            )));
            let ports: usize = d.shapes.iter().map(|s| s.ports.len()).sum();
            let r = part.bounds();
            ui.label(subtle(&format!(
                "{} × {} セル    {} ポート    追加候補 {}",
                r.w,
                r.h,
                ports,
                part.additions.len()
            )));
            ui.label(subtle("クリックまたはドラッグで配置"));
        });
    }
}
