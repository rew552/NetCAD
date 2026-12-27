mod gallery;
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
    fn selected_category(&self) -> Option<Category> {
        let id = self.single()?;
        let sheet = self.sheet();
        if let Ok(l) = sheet.link(id) {
            return match l.relation {
                Relation::Physical => Some(Category::Physical),
                Relation::Network if !l.is_trunk() => Some(Category::Network),
                Relation::Network => None,
                Relation::Storage => None,
            };
        }
        sheet
            .shape(id)
            .is_ok_and(|s| s.kind == Kind::Segment)
            .then_some(Category::Network)
    }
    // Search can start a logical wire on a physical tab (or vice versa).
    // The live tool takes precedence over both the selection and tab.
    pub(super) fn drawing_network(&self) -> bool {
        match self.tool {
            Tool::Draw(Kind::Segment) => true,
            Tool::Link(_) => self.active_wiring().map_or_else(
                || {
                    self.manual_network()
                        || self.prefs.mode == Mode::Logical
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

    pub(super) fn manage_presets(&mut self) {
        let category = if self.drawing_network() {
            Some(Category::Network)
        } else if matches!(self.tool, Tool::Link(_)) {
            self.active_wiring().map(|p| p.category)
        } else {
            self.selected_category()
        };
        self.lib.category = category.unwrap_or(if self.prefs.mode == Mode::Physical {
            Category::Physical
        } else {
            Category::Network
        });
        self.prefs.left = true;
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
                    "VLAN・配線の管理"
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
            let hint = if self.lib.category == Category::Network {
                "VLAN・用途を検索"
            } else {
                "速度・媒体を検索"
            };
            search_box(ui, &mut self.lib.definitions, hint)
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
        if search.changed() && panel == Panel::Parts {
            self.lib.parts = Parts::All;
        }
        let normal = panel == Panel::Parts && self.lib.query.trim().is_empty();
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
        if panel == Panel::Definitions {
            self.definition_header(ui);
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
                (panel == Panel::Definitions).then_some(self.lib.category),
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
        use parts::DiagramUse::*;
        let w = (ui.available_width() - 8.) / 3.;
        let mut tabs = vec![
            (TemplateGroup::Diagram(Rough), "汎用", "汎用"),
            (
                TemplateGroup::Diagram(Physical),
                if w < 68. { "物理" } else { "物理構成図" },
                "物理構成図",
            ),
            (
                TemplateGroup::Diagram(Logical),
                if w < 68. { "論理" } else { "論理構成図" },
                "論理構成図",
            ),
        ];
        for pack in &self.catalog.products {
            let label = pack
                .name
                .split_once(' ')
                .map_or(pack.name, |(_, label)| label);
            tabs.push((TemplateGroup::Product(pack.name), label, pack.name));
        }
        ui.spacing_mut().item_spacing.y = 4.;
        for row in tabs.chunks(3) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                ui.spacing_mut().button_padding.x = 2.;
                for &(part, label, hint) in row {
                    let selected = self.lib.templates == part;
                    let r = ui
                        .add_sized(
                            [w, 30.],
                            eg::Button::new(
                                eg::RichText::new(label).size(12.).color(if selected {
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
                        self.lib.templates = part;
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
            "論理配線"
        } else {
            "物理配線"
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
            let key = ui.id().with(("expanded", wiring));
            let open = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.;
                    let width = ui.available_width() - 77.;
                    let open = ui
                        .allocate_ui_with_layout(
                            vec2(width, 29.),
                            eg::Layout::top_down(eg::Align::Min),
                            |ui| palette_toggle(ui, wiring, key),
                        )
                        .inner;
                    if ui
                        .add_sized(
                            [74., 29.],
                            eg::Link::new(eg::RichText::new("VLANを追加").size(12.5)),
                        )
                        .on_hover_text("VLAN ID または用途を登録。複数行をまとめて追加できます")
                        .clicked()
                    {
                        properties::forms::AfterEdit::NewNetworks.queue(ui);
                    }
                    open
                })
                .inner;
            if open {
                self.connection_tools(ui);
                let cat = if mode == Mode::Logical {
                    Category::Network
                } else {
                    Category::Physical
                };
                // Keep the quick choices under the pointer when a tool starts.
                self.wiring_choices(ui, cat, equipment, wiring);
                if cat == Category::Network
                    && (self.tab_wire_active() || self.tool == Tool::Draw(Kind::Segment))
                {
                    self.network_controls(ui);
                }
            }
        }
        ui.separator();
        self.equipment(ui, equipment);
    }

    fn wiring_choices(&mut self, ui: &mut Ui, cat: Category, equipment: &str, wiring: &str) {
        let reserve = if cat == Category::Network {
            if ui.ctx().content_rect().height() < 690. {
                93.
            } else {
                122.
            }
        } else {
            0.
        };
        let room = ui.available_height() - 43. - reserve;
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
        let min_rows = if cat == Category::Network { 3. } else { 2. };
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

    fn tiles(&mut self, ui: &mut Ui, label: &str, tools: &[(Tool, &str)]) {
        if tools.is_empty() {
            return;
        }
        section(ui, label, true, |ui| self.tool_grid(ui, tools));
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
            self.part_row(ui, p);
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
                    self.part_row(ui, p);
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
        if !palette_header(ui, "構成テンプレート") {
            return;
        }
        self.template_tabs(ui);
        let all = self.catalog.all.clone();
        eg::ScrollArea::vertical()
            .id_salt(("home-templates", self.lib.templates))
            .scroll_source(eg::scroll_area::ScrollSource {
                drag: false,
                ..Default::default()
            })
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let name = match self.lib.templates {
                    TemplateGroup::Diagram(usage) => {
                        for p in all.parts[..self.catalog.generic_count]
                            .iter()
                            .filter(|p| p.is_template() && p.uses.contains(&usage))
                        {
                            self.part_row(ui, p);
                        }
                        return;
                    }
                    TemplateGroup::Product(name) => name,
                };
                let Some(pack) = self.catalog.products.iter().find(|p| p.name == name) else {
                    return;
                };
                let members: Vec<_> = pack.members.iter().filter_map(|&id| all.get(id)).collect();
                for (usage, title) in [
                    (parts::DiagramUse::Rough, "汎用"),
                    (parts::DiagramUse::Physical, "物理構成図"),
                    (parts::DiagramUse::Logical, "論理構成図"),
                ] {
                    let mut templates = members
                        .iter()
                        .copied()
                        .filter(|p| p.is_template() && p.uses.contains(&usage))
                        .peekable();
                    if templates.peek().is_some() {
                        section(ui, title, true, |ui| {
                            for p in templates {
                                self.part_row(ui, p);
                            }
                        });
                    }
                }
                let parts: Vec<_> = members.into_iter().filter(|p| !p.is_template()).collect();
                if !parts.is_empty() {
                    section(ui, "単体部品", true, |ui| {
                        for p in parts {
                            self.part_row(ui, p);
                        }
                    });
                }
            });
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

    fn definition_header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            let w = (ui.available_width() - 2.) / 2.;
            for (cat, label) in [
                (Category::Network, "用途・VLAN"),
                (Category::Physical, "速度・媒体"),
            ] {
                if toggle(ui, label, self.lib.category == cat, w) {
                    self.lib.category = cat;
                    self.lib.definitions.clear();
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding.x = 5.;
            if ui.button("＋ 新規登録").clicked() {
                if self.lib.category == Category::Network {
                    properties::forms::AfterEdit::NewNetworks.queue(ui);
                } else {
                    self.new_preset(false);
                }
            }
            if self.selected_category() == Some(self.lib.category)
                && ui
                    .link("選択から登録")
                    .on_hover_text("選択した配線や LAN の設定で登録します")
                    .clicked()
            {
                self.new_preset(true);
            }
        });
        ui.separator();
    }
    fn presets(&mut self, ui: &mut Ui) {
        let doc = self.edit().snapshot();
        let cat = self.lib.category;
        let query = self.lib.definitions.trim().to_lowercase();
        let mut any = false;
        if cat == Category::Network {
            for n in networks::choices(&doc, self.sheet())
                .into_iter()
                .filter(|n| !n.saved() && n.matches(&doc, &query))
            {
                if !any {
                    ui.label(subtle("このシートで使用中")).on_hover_text(
                        "使っている間だけ表示します。クリックでまとめて変更、または登録できます。",
                    );
                    any = true;
                }
                if self.preset_row(ui, n.preset, Some(&n.values)) {
                    self.modal(Dialog::SheetNetwork(Box::new(n.usage())));
                }
            }
        }
        let mut registered = false;
        for p in doc
            .presets
            .iter()
            .filter(|p| p.category == cat && !p.hidden && preset_match(&doc, p, &query))
        {
            if !registered {
                if any {
                    ui.separator();
                }
                ui.label(subtle("登録済み"))
                    .on_hover_text("この文書の全シートで使えます");
                registered = true;
            }
            if self.preset_row(ui, Some(p), None) {
                self.modal(Dialog::Preset(Box::new(p.clone()), false));
            }
        }
        if !any && !registered {
            ui.label(subtle(if !query.is_empty() {
                "一致する定義がありません"
            } else if cat == Category::Network {
                "VLAN ID や用途を登録すると、\n全シートで使えます。"
            } else {
                "登録された定義はありません。"
            }));
        }
        let hidden = |p: &&Preset| p.category == cat && p.hidden && preset_match(&doc, p, &query);
        if doc.presets.iter().any(|p| hidden(&p)) {
            section(ui, "非表示", false, |ui| {
                for p in doc.presets.iter().filter(hidden) {
                    ui.horizontal(|ui| {
                        if ui.small_button("再表示").clicked() {
                            let mut preset = p.clone();
                            preset.hidden = false;
                            self.exec(Command::UpdatePreset {
                                preset,
                                confirm: false,
                            });
                        }
                        ui.add(eg::Label::new(doc.preset_title(p)).truncate());
                    });
                }
            });
        }
    }

    fn applicable(&self, cat: Category) -> bool {
        let ids = self.selection.ids();
        let sheet = self.sheet();
        !ids.is_empty()
            && ids.iter().all(|&id| match cat {
                Category::Format => false,
                Category::Physical => {
                    sheet
                        .link(id)
                        .is_ok_and(|l| l.relation == Relation::Physical)
                        || sheet.cable(id).is_ok()
                }
                Category::Network => {
                    sheet
                        .link(id)
                        .is_ok_and(|l| l.relation == Relation::Network && !l.is_trunk())
                        || sheet.shape(id).is_ok_and(|s| s.kind == Kind::Segment)
                }
            })
    }

    fn preset_choices(&mut self, ui: &mut Ui, cat: Category, query: &str, all: bool) -> usize {
        let doc = self.edit().snapshot();
        let mut items: Vec<_> = if cat == Category::Network {
            networks::palette(&doc, self.sheet(), query)
                .into_iter()
                .map(|n| (n.preset, n.values))
                .collect()
        } else {
            doc.presets
                .iter()
                .filter(|p| p.category == cat && !p.hidden && preset_match(&doc, p, query))
                .map(|p| (Some(p), WireSettings::default()))
                .collect()
        };
        if items.is_empty() {
            return 0;
        }
        items.sort_by_key(|(p, _)| {
            if p.is_some_and(|p| Some(p.id) == self.lib.registered) {
                0
            } else if cat == Category::Physical && p.is_some_and(|p| is_standard_name(&p.name)) {
                2
            } else {
                1
            }
        });
        if all {
            ui.add_space(4.);
            ui.label(emphasis(if cat == Category::Physical {
                "物理配線"
            } else {
                "論理配線"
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
        if !self.lib.wire.fields.is_empty() {
            let attrs = doc.attributes(self.lib.style, &self.lib.wire.fields);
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
        if self.manual_network() {
            return Some("論理配線".into());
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
        values: Option<&WireSettings>,
    ) -> bool {
        let id = preset.map(|p| p.id);
        let manage = self.lib.panel == Panel::Definitions;
        let empty = WireSettings::default();
        let settings = values.unwrap_or(&empty);
        let fields = &settings.fields;
        let active = !manage && self.lib.style == id && self.lib.wire == *settings;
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
        if manage && values.is_none() && id.is_some() && self.lib.registered == id {
            let key = ui.id().with("revealed-registration");
            let changed = ui.data_mut(|d| {
                let old = d.get_temp::<Option<Id>>(key);
                d.insert_temp(key, id);
                old != Some(id)
            });
            if changed {
                res.scroll_to_me_animation(None, eg::style::ScrollAnimation::none());
            }
        }
        // Reveal a newly drawn combination once, without fighting scrolling.
        if active && self.lib.query.is_empty() {
            let key = ui.id().with("active-wire");
            let current = eg::Id::new((id, settings, ui.clip_rect().height().round() as i32));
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
        let lan = !manage
            && self.tool == Tool::Draw(Kind::Segment)
            && preset.is_none_or(|p| p.category == Category::Network);
        let style = settings.preview(preset, lan);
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
        let right = if manage {
            glyph(&p, Mark::Edit, r.right_center() - vec2(10., 0.), 13., MUTED);
            r.right() - 22.
        } else {
            r.right() - 6.
        };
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
        if manage
            && values.is_none()
            && let Some(p) = preset
            && self.applicable(p.category)
        {
            res.context_menu(|ui| {
                if menu(ui, "選択に適用", "F4 で繰り返し") {
                    properties::forms::AfterEdit::Preset(p.id).queue(ui);
                }
                if menu(ui, "定義を編集…", "") {
                    self.modal(Dialog::Preset(Box::new(p.clone()), false));
                }
            });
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
                        self.lib.wire.clone_from(settings);
                    }
                }
            });
        }
        let segment = self.tool == Tool::Draw(Kind::Segment)
            && preset.is_none_or(|p| p.category == Category::Network);
        res.widget_info(|| {
            eg::WidgetInfo::labeled(
                eg::WidgetType::Button,
                ui.is_enabled(),
                format!(
                    "{} {name} {detail} {subnet}",
                    if manage { "編集" } else { "配線" }
                ),
            )
        });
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
            if manage {
                return true;
            }
            if segment
                || (self.prefs.mode == Mode::Logical
                    && self.tab_wire_active()
                    && preset.is_none_or(|p| p.category == Category::Network))
            {
                self.lib.style = id;
            } else {
                self.start_connection(id);
            }
            if self.view.inline.is_none() && self.lib.style == id {
                self.lib.wire.clone_from(settings);
            }
        }
        false
    }

    pub fn new_networks(&mut self, ctx: &Context) {
        if properties::forms::composing(ctx) || !self.commit_text() {
            return;
        }
        let mut row = dialogs::network_table::blank();
        if self.drawing_network() {
            let base = self.wire_definition();
            let style = self.lib.wire.preview(base, false);
            row.style = Style {
                stroke: style.stroke,
                width: style.width,
                dashed: style.dashed,
                ..Default::default()
            };
            if !self.lib.wire.fields.is_empty() {
                row.attrs = self
                    .edit()
                    .doc()
                    .attributes(self.lib.style, &self.lib.wire.fields);
                row.name = network_preset_name(base, &mut row.attrs);
                row.name = row.network_name().unwrap_or_default().to_owned();
                row.attrs
                    .retain(|k, v| matches!(k.as_str(), "vlan" | "subnet") && !v.trim().is_empty());
            }
        }
        self.modal(Dialog::Networks(vec![row]));
    }
    pub fn new_preset(&mut self, selection: bool) {
        let mut p = Preset {
            id: Id::new_v4(),
            category: if self.lib.panel == Panel::Definitions {
                self.lib.category
            } else if self.prefs.mode == Mode::Physical {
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
            let Some(category) = self.selected_category() else {
                return;
            };
            p.category = category;
            p.style = self.current_style().without_markers();
            if let Some(id) = self.single() {
                let sheet = self.sheet();
                let doc = self.edit().doc();
                if let Ok(x) = sheet.shape(id) {
                    p.attrs = doc.attributes(x.preset, &x.attrs);
                    p.name = x.name.clone();
                    if p.name.is_empty() {
                        let definition = x.preset.and_then(|id| doc.preset(id).ok());
                        p.name = network_preset_name(definition, &mut p.attrs);
                    }
                } else if let Ok(x) = sheet.link(id) {
                    p.attrs = doc.attributes(x.preset, &x.attrs);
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
        let row_height = if ui.ctx().content_rect().height() < 690. {
            28.
        } else {
            32.
        };
        let title_height = (text.size().y + 8.).max(row_height);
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
