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
            Mode::Physical => (
                Mark::Connect,
                "機器やポートを接続。速度を指定するには下の一覧から選択",
            ),
            Mode::Logical => (Mark::Connect, "始点と終点をクリック、またはドラッグ"),
            Mode::Table => return,
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            let w = ui.available_width();
            let width = match mode {
                Mode::Rough => w,
                Mode::Physical if w >= 204. => w - 126.,
                _ => (w - 4.) * 0.47,
            };
            if network_button(ui, width, mark, label, hint, self.tab_wire_active())
                && !properties::forms::composing(ui.ctx())
            {
                self.select_tab_tool(Tool::Link(PathMode::Orthogonal));
            }
            if mode == Mode::Physical {
                let title = if w >= 204. {
                    "ブレークアウト配線…"
                } else {
                    "分岐配線…"
                };
                if ui
                    .add_sized(
                        [ui.available_width(), 29.],
                        eg::Link::new(eg::RichText::new(title).size(12.)),
                    )
                    .on_hover_text("ブレークアウト配線。1 本の高速回線を複数の端点に分岐します")
                    .clicked()
                {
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

    pub(super) fn network_controls(&mut self, ui: &mut Ui) {
        let doc = self.edit().snapshot();
        let sheet = &doc.sheets[self.index()];
        networks::fields(
            ui,
            &doc,
            sheet,
            &mut self.lib.style,
            &mut self.lib.wire.fields,
            &mut self.lib.wire.style,
            true,
        );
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
