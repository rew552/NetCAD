use super::*;

const LAN: Tool = Tool::Draw(Kind::Segment);

fn network_button(
    ui: &mut Ui,
    width: f32,
    mark: Mark,
    name: &str,
    hint: &str,
    active: bool,
) -> bool {
    let (r, res) = ui.allocate_exact_size(vec2(width, 29.), eg::Sense::click());
    let p = ui.painter();
    let c = if active { ACCENT } else { INK };
    let bg = control_fill(&res, active).unwrap_or(Color::WHITE);
    p.rect(
        r,
        5.,
        bg,
        (1., if active { ACCENT } else { LINE }),
        StrokeKind::Inside,
    );
    let font = if width < 87. { 11.5 } else { 13. };
    let text = p.layout_no_wrap(
        name.into(),
        if active {
            bold(font)
        } else {
            FontId::proportional(font)
        },
        c,
    );
    let gap = if width < 87. { 17. } else { 21. };
    let left = r.center() - vec2((text.size().x + gap) * 0.5, 0.);
    glyph(p, mark, left + vec2(7., 0.), gap - 4., c);
    p.galley(left + vec2(gap, -text.size().y / 2.), text, c);
    focus_ring(p, &res);
    res.widget_info(|| {
        eg::WidgetInfo::selected(
            eg::WidgetType::SelectableLabel,
            ui.is_enabled(),
            active,
            name,
        )
    });
    res.on_hover_cursor(eg::CursorIcon::PointingHand)
        .on_hover_text(hint)
        .clicked()
}

fn field_label(ui: &mut Ui, label: &str) {
    ui.spacing_mut().item_spacing.x = 3.;
    ui.add_sized(
        [53., 26.],
        eg::Label::new(subtle(label)).halign(eg::Align::Min),
    );
}

impl App {
    pub(in crate::ui) fn reveal_network_controls(&mut self, ctx: &Context) {
        self.prefs.left = true;
        self.change_parts(Parts::All);
        ctx.data_mut(|d| d.insert_temp(eg::Id::new("logical-palette-open"), true));
    }

    pub(super) fn network_tools(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            let w = ui.available_width() - 4.;
            let line = self.tab_wire_active();
            let lan = self.tool == LAN;
            if network_button(
                ui,
                w * 0.47,
                Mark::Connect,
                "線を引く",
                "始点と終点をクリック、またはドラッグ",
                line,
            ) && !line
            {
                self.select_tab_tool(Tool::Link(PathMode::Orthogonal));
            }
            if network_button(
                ui,
                w * 0.53,
                Mark::Segment,
                "LANを描く",
                "複数の機器をつなぐ共通のLANを横線で描く",
                lan,
            ) && !lan
            {
                self.select_tab_tool(LAN);
            }
        });
        if self.tool == LAN || self.tab_wire_active() {
            self.network_controls(ui);
        }
    }

    pub(super) fn network_controls(&mut self, ui: &mut Ui) {
        let doc = self.edit().snapshot();
        let preset = self
            .lib
            .style
            .and_then(|id| doc.preset(id).ok())
            .filter(|p| !p.hidden && p.category == Category::Network);
        let mut picked = None;
        for (key, label) in [("network", "用途"), ("vlan", "VLAN ID")] {
            ui.horizontal(|ui| {
                field_label(ui, label);
                let base = palette::network_value(preset, &self.lib.wire.fields, key).unwrap_or("");
                let field = ui.make_persistent_id(("next-wire", key, self.lib.style));
                let width = ui.available_width() - if key == "network" { 28. } else { 0. };
                if let Some(value) = properties::forms::live_input(ui, field, base, width) {
                    let default = preset.and_then(|p| p.attribute(key)).unwrap_or("");
                    if key == "vlan" {
                        // A subnet belongs to the selected number only.
                        self.lib.wire.fields.remove("subnet");
                        if value != default
                            && preset.is_some_and(|p| p.attrs.contains_key("subnet"))
                        {
                            self.lib.wire.fields.insert("subnet".into(), String::new());
                        }
                    }
                    if value == default {
                        self.lib.wire.fields.remove(key);
                    } else {
                        self.lib.wire.fields.insert(key.into(), value);
                    }
                }
                if key == "network" {
                    let (r, menu) = ui.allocate_exact_size(vec2(25., 26.), eg::Sense::click());
                    if let Some(bg) = control_fill(&menu, false) {
                        ui.painter().rect_filled(r, 4., bg);
                    }
                    glyph(ui.painter(), Mark::Down, r.center(), 15., INK);
                    focus_ring(ui.painter(), &menu);
                    let hint = "登録した用途から選ぶ";
                    menu.widget_info(|| {
                        eg::WidgetInfo::labeled(eg::WidgetType::Button, ui.is_enabled(), hint)
                    });
                    eg::Popup::menu(&menu).show(|ui| {
                        let name = palette::network_value(preset, &self.lib.wire.fields, "network")
                            .filter(|s| !s.trim().is_empty());
                        picked = purpose_menu(ui, &doc, preset, name);
                    });
                    menu.on_hover_cursor(eg::CursorIcon::PointingHand)
                        .on_hover_text(hint);
                }
            });
        }
        if let Some(id) = picked {
            // Choosing a purpose leaves the address and explicit color intact.
            self.lib.wire.fields = ["vlan", "subnet"]
                .into_iter()
                .filter_map(|key| {
                    palette::network_value(preset, &self.lib.wire.fields, key)
                        .filter(|v| !v.trim().is_empty())
                        .map(|v| (key.to_owned(), v.to_owned()))
                })
                .collect();
            self.lib.style = id;
        }
        ui.horizontal(|ui| {
            field_label(ui, "線の色");
            let style = if self.tool == LAN {
                Style::lan_line(self.wire_definition())
            } else {
                self.wire_definition().map_or_else(
                    || Relation::Network.line_style(Style::default()),
                    Preset::preview_style,
                )
            };
            let base = self
                .lib
                .wire
                .color
                .as_deref()
                .or(style.stroke.as_deref())
                .unwrap_or(render::EDGE);
            let (r, res) =
                ui.allocate_exact_size(vec2(ui.available_width(), 26.), eg::Sense::click());
            let p = ui.painter();
            p.rect_stroke(
                r,
                5.,
                (1., if res.hovered() { ACCENT } else { LINE }),
                StrokeKind::Inside,
            );
            let automatic = self.lib.wire.color.is_none();
            let end = r.right_center() - vec2(if automatic { 60. } else { 28. }, 0.);
            line(
                p,
                r.left_center() + vec2(8., 0.),
                end,
                Stroke::new(style.width.unwrap_or(2).min(5) as f32, rgb(base)),
                style.dashed.unwrap_or(false),
            );
            if automatic {
                p.text(
                    r.right_center() - vec2(39., 0.),
                    Align2::CENTER_CENTER,
                    "自動",
                    FontId::proportional(12.),
                    MUTED,
                );
            }
            glyph(p, Mark::Down, r.right_center() - vec2(12., 0.), 15., INK);
            focus_ring(p, &res);
            res.widget_info(|| {
                eg::WidgetInfo::labeled(eg::WidgetType::Button, ui.is_enabled(), "線の色")
            });
            let base = base.to_owned();
            eg::Popup::menu(&res).show(|ui| {
                if ui
                    .selectable_label(automatic, "自動")
                    .on_hover_text("用途や接続先の色を使います")
                    .clicked()
                {
                    self.lib.wire.color = None;
                    ui.close();
                }
                if let Some(c) = menus::colors(ui, &base, false) {
                    self.lib.wire.color = Some(c);
                    ui.close();
                }
            });
            res.on_hover_cursor(eg::CursorIcon::PointingHand)
                .on_hover_text("これから描く線の色を選ぶ");
        });
    }
}

fn purpose_menu(
    ui: &mut Ui,
    doc: &Document,
    preset: Option<&Preset>,
    name: Option<&str>,
) -> Option<Option<Id>> {
    ui.set_width(180.);
    ui.spacing_mut().item_spacing.y = 2.;
    if ui.selectable_label(name.is_none(), "用途なし").clicked() {
        ui.close();
        return Some(None);
    }
    // Keep the clear action in reach even with a long list of saved purposes.
    eg::ScrollArea::vertical()
        .max_height(224.)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for p in doc
                .presets
                .iter()
                .filter(|p| !p.hidden && purpose_only(p) && p.network_name().is_some())
            {
                let active = preset.is_some_and(|s| s.id == p.id) && name == p.network_name();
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
                    ui.close();
                    return Some(Some(p.id));
                }
            }
            None
        })
        .inner
}
