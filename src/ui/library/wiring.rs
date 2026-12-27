use super::*;

const LAN: Tool = Tool::Draw(Kind::Segment);

impl Library {
    pub(in crate::ui) fn set_wire(&mut self, id: Option<Id>, settings: WireSettings) {
        // Unregistered cables have no preset to inherit from. Remember the
        // original values for the active drawing tool only.
        let fields = &settings.fields;
        self.reused_standard = (id.is_none()
            && settings.physical
            && fields.get("standard").is_some_and(|v| !v.is_empty()))
        .then(|| {
            ["speed", "medium", "standard"].map(|k| fields.get(k).cloned().unwrap_or_default())
        });
        self.style = id;
        self.wire = settings;
    }
}

fn network_button(
    ui: &mut Ui,
    width: f32,
    mark: Mark,
    name: &str,
    hint: &str,
    active: bool,
) -> bool {
    choice_button(ui, width, mark, name, active)
        .on_hover_text(if active { "Esc で終了" } else { hint })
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
    pub(super) fn connection_tools(&mut self, ui: &mut Ui) {
        let mode = self.prefs.mode;
        let label = connection_label(mode);
        let (mark, hint) = match mode {
            Mode::Rough => (
                Mark::ArrowConnector,
                "図形を順にクリック。移動しても矢印が追従します",
            ),
            Mode::Physical => (Mark::Connect, "機器やポートを接続。速度は任意です"),
            Mode::Logical => (Mark::Connect, "始点と終点をクリック、またはドラッグ"),
            Mode::Table => return,
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            let w = ui.available_width();
            let width = match mode {
                Mode::Rough => w,
                _ => (w - 4.) * 0.47,
            };
            if network_button(ui, width, mark, label, hint, self.tab_wire_active())
                && !properties::forms::composing(ui.ctx())
            {
                self.select_tab_tool(Tool::Link(PathMode::Orthogonal));
            }
            if mode == Mode::Physical
                && network_button(
                    ui,
                    ui.available_width(),
                    Mark::Branch,
                    "分岐配線",
                    "ブレークアウト配線。1 本の高速回線を複数の端点に分岐します",
                    self.tool == Tool::Cable,
                )
                && !properties::forms::composing(ui.ctx())
            {
                if self.tool == Tool::Cable {
                    self.use_tool(Tool::Select);
                } else {
                    self.modal(Dialog::Cable(self.lib.cable.clone()));
                }
            } else if mode == Mode::Logical
                && network_button(
                    ui,
                    ui.available_width(),
                    Mark::Segment,
                    "LANを描く",
                    "複数の機器をつなぐ共通のLANを横線で描く",
                    self.tool == LAN,
                )
                && !properties::forms::composing(ui.ctx())
            {
                self.select_tab_tool(LAN);
            }
        });
    }

    pub(super) fn wiring_picker(&mut self, ui: &mut Ui, cat: Category) {
        let physical = cat == Category::Physical;
        let active = self.tab_wire_active() || !physical && self.tool == LAN;
        let preset = self.wire_definition().filter(|p| p.category == cat);
        let placeholder = if physical {
            "速度・媒体を選択"
        } else {
            "用途・VLANを選択"
        };
        let assigned = active && (preset.is_some() || self.manual_wire());
        let text = if assigned {
            self.wire_caption(preset, &self.lib.wire, "個別設定")
        } else {
            placeholder.into()
        };
        let style = if assigned {
            self.lib.wire.preview(preset, self.tool == LAN)
        } else if physical {
            Relation::Physical.line_style(Style::default())
        } else {
            Relation::Network.line_style(Style::default())
        };
        let compact = if !assigned {
            Some(
                if physical {
                    "速度・媒体"
                } else {
                    "用途・VLAN"
                }
                .to_owned(),
            )
        } else {
            let key = if physical { "speed" } else { "vlan" };
            palette::network_value(preset, &self.lib.wire.fields, key)
                .filter(|v| !v.is_empty())
                .map(|v| {
                    if physical {
                        v.into()
                    } else {
                        format!("VLAN {v}")
                    }
                })
        };
        let color = rgb(style.stroke.as_deref().unwrap_or(render::EDGE));
        ui.add_space(2.);
        let res = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                let w = ui.available_width() - if active { 33. } else { 0. };
                let (r, res) = ui.allocate_exact_size(vec2(w, 30.), eg::Sense::click());
                let p = ui.painter_at(r);
                p.rect(
                    r,
                    5.,
                    Color::WHITE,
                    (1., if res.hovered() { ACCENT } else { LINE }),
                    StrokeKind::Inside,
                );
                let a = r.left_center() + vec2(8., 0.);
                line(
                    &p,
                    a,
                    a + vec2(23., 0.),
                    Stroke::new(style.width.unwrap_or(2).min(5) as f32, color),
                    style.dashed.unwrap_or(false),
                );
                let fg = if assigned { INK } else { MUTED };
                let font = FontId::proportional(12.5);
                let available = (w - 60.).max(20.);
                let label = if p.layout_no_wrap(text.clone(), font.clone(), fg).size().x > available
                {
                    compact.unwrap_or_else(|| text.clone())
                } else {
                    text.clone()
                };
                let mut job = eg::text::LayoutJob::simple_singleline(label, font, fg);
                job.wrap.max_width = available;
                job.wrap.max_rows = 1;
                let galley = p.layout_job(job);
                p.galley(a + vec2(31., -galley.size().y * 0.5), galley, fg);
                glyph(&p, Mark::Down, r.right_center() - vec2(13., 0.), 15., MUTED);
                focus_ring(&p, &res);
                res.widget_info(|| {
                    eg::WidgetInfo::labeled(eg::WidgetType::ComboBox, ui.is_enabled(), &text)
                });
                if active
                    && icon_toggle(
                        ui,
                        Mark::Edit,
                        "次に描く線の設定",
                        self.lib.wire_options,
                        29.,
                    )
                    && !properties::forms::composing(ui.ctx())
                {
                    self.lib.wire_options ^= true;
                }
                res.on_hover_cursor(eg::CursorIcon::PointingHand)
                    .on_hover_text(if assigned {
                        text
                    } else {
                        "設定を選ぶと、そのまま配線を始められます".into()
                    })
            })
            .inner;
        let below = ui.ctx().content_rect().bottom() - res.rect.bottom();
        eg::Popup::from_toggle_button_response(&res)
            .align_alternatives(&[])
            .gap(3.)
            .close_behavior(eg::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(242.);
                ui.spacing_mut().item_spacing.y = 2.;
                let doc = self.edit().snapshot();
                let items = networks::palette(&doc, self.sheet(), cat);
                let query = properties::structure::menu_filter(
                    ui,
                    items.len(),
                    if physical {
                        "速度・媒体を検索"
                    } else {
                        "VLAN・用途を検索"
                    },
                );
                if query.is_empty()
                    && ui
                        .selectable_label(active && !assigned, "指定なし")
                        .clicked()
                {
                    self.pick_wire(cat, None, &WireSettings::default());
                    ui.close();
                }
                // Leave room for the search and the NW definition action, even at 900 × 600.
                let rows = ((below - 112.) / 30.).floor().clamp(3., 10.);
                eg::ScrollArea::vertical()
                    .id_salt(("wire-choices", cat, &query))
                    .max_height(rows * 30. - 2.)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width() - 6.);
                        let found = self.preset_choices(ui, cat, &query, items, false);
                        if found == 0 && !query.is_empty() {
                            ui.label(subtle("一致する設定がありません"));
                        }
                    });
                ui.separator();
                if ui
                    .link(if physical {
                        "物理NWを定義…"
                    } else {
                        "論理NWを定義…"
                    })
                    .clicked()
                {
                    properties::forms::AfterEdit::Definitions(Some(cat)).queue(ui);
                    ui.close();
                }
            });
        if active && self.lib.wire_options {
            self.wiring_controls(ui, cat);
        }
    }

    // Picking another setting for the same kind of wire preserves its first end.
    // A different kind of connection (e.g. a search result) starts afresh.
    pub(super) fn pick_wire(&mut self, cat: Category, id: Option<Id>, settings: &WireSettings) {
        if !(self.tool == LAN && cat == Category::Network
            || matches!(self.tool, Tool::Link(_)) && self.definition_category() == cat)
        {
            self.start_connection(id);
        }
        if self.view.inline.is_none() && matches!(self.tool, Tool::Link(_) | LAN) {
            self.lib.set_wire(id, settings.clone());
            self.lib.wire_options = !self.lib.query.trim().is_empty();
        }
    }

    pub(super) fn wire_caption(
        &self,
        preset: Option<&Preset>,
        settings: &WireSettings,
        fallback: &str,
    ) -> String {
        let doc = self.edit().doc();
        if let Some(p) = preset
            && settings.fields.is_empty()
        {
            return preset_caption(doc, p);
        }
        let attrs = doc.attributes(preset.map(|p| p.id), &settings.fields);
        let label = if settings.physical || preset.is_some_and(|p| p.category == Category::Physical)
        {
            properties::PHYS_KEYS
                .iter()
                .filter_map(|(key, _)| attrs.get(*key))
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        } else {
            let name = doc.network_labels(preset.map(|p| p.id), &attrs).join("  ");
            if name.is_empty() {
                attrs.get("subnet").cloned().unwrap_or_default()
            } else {
                name
            }
        };
        if label.is_empty() {
            fallback.into()
        } else {
            label
        }
    }

    pub(super) fn wiring_controls(&mut self, ui: &mut Ui, category: Category) {
        let doc = self.edit().snapshot();
        let sheet = &doc.sheets[self.index()];
        if category == Category::Physical {
            let preset = self.lib.style.and_then(|id| doc.preset(id).ok());
            let fields = &mut self.lib.wire.fields;
            for (key, label) in [("speed", "速度"), ("medium", "媒体")] {
                ui.horizontal(|ui| {
                    field_label(ui, label);
                    let base = palette::network_value(preset, fields, key).unwrap_or("");
                    let id = ui.make_persistent_id(("next-wire", key, self.lib.style));
                    if let Some(value) =
                        properties::forms::live_input(ui, id, base, ui.available_width())
                    {
                        let value = geometry::halfwidth_digits(&value).into_owned();
                        let original = |k| preset.and_then(|p| p.attribute(k)).unwrap_or("");
                        if value == original(key) {
                            fields.remove(key);
                        } else {
                            fields.insert(key.into(), value);
                        }
                        if let Some([speed, medium, standard]) = &self.lib.reused_standard {
                            let current = |k: &str| fields.get(k).map_or("", String::as_str);
                            if current("speed") == speed && current("medium") == medium {
                                fields.insert("standard".into(), standard.clone());
                            } else {
                                fields.remove("standard");
                            }
                        } else {
                            palette::sync_physical_standard(preset, fields);
                        }
                    }
                });
            }
        } else {
            networks::fields(
                ui,
                &doc,
                sheet,
                &mut self.lib.style,
                &mut self.lib.wire.fields,
                &mut self.lib.wire.style,
                true,
            );
        }
        if category == Category::Physical && self.lib.style.is_none() {
            self.lib.wire.physical = true;
        }
        let style = self
            .lib
            .wire
            .preview(self.wire_definition(), self.tool == LAN);
        let compact = ui.ctx().content_rect().height() < 690.;
        let wire = self.tool != LAN;
        ui.horizontal(|ui| {
            if compact {
                ui.spacing_mut().item_spacing.x = 4.;
            } else {
                field_label(ui, "線の色");
            }
            let base = style.stroke.as_deref().unwrap_or(render::EDGE);
            // Reserve a full text button for each pattern at the minimum pane width.
            let w = if compact {
                (ui.available_width() - 118.).clamp(39., 68.)
            } else {
                ui.available_width()
            };
            let (r, res) = ui.allocate_exact_size(vec2(w, 27.), eg::Sense::click());
            let p = ui.painter();
            p.rect_stroke(
                r,
                5.,
                (1., if res.hovered() { ACCENT } else { LINE }),
                StrokeKind::Inside,
            );
            let automatic = self.lib.wire.style.stroke.is_none();
            if compact {
                let chip = eg::Rect::from_center_size(
                    r.left_center() + vec2((w - 16.) * 0.5, 0.),
                    vec2(w - 29., 15.),
                );
                p.rect(chip, 3., rgb(base), (1., LINE), StrokeKind::Middle);
            } else {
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
            }
            glyph(p, Mark::Down, r.right_center() - vec2(12., 0.), 15., INK);
            focus_ring(p, &res);
            res.widget_info(|| {
                eg::WidgetInfo::labeled(eg::WidgetType::Button, ui.is_enabled(), "線の色")
            });
            let base = base.to_owned();
            menus::color_menu(&res).show(|ui| {
                if ui
                    .selectable_label(automatic, "自動")
                    .on_hover_text("用途や接続先の色を使います")
                    .clicked()
                {
                    self.lib.wire.style.stroke = None;
                    ui.close();
                }
                if let Some(c) = menus::colors(ui, &base, false) {
                    self.lib.wire.style.stroke = Some(c);
                    ui.close();
                }
            });
            res.on_hover_cursor(eg::CursorIcon::PointingHand)
                .on_hover_text(if automatic {
                    "線の色（自動）"
                } else {
                    "これから描く線の色を選ぶ"
                });
            if compact {
                line_pattern(ui, &style, &mut self.lib.wire.style, wire);
            }
        });
        if !compact {
            ui.horizontal(|ui| {
                field_label(ui, "線種");
                line_pattern(ui, &style, &mut self.lib.wire.style, wire);
            });
        }
    }
}
