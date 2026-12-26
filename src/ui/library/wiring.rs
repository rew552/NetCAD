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
        let sheet = &doc.sheets[self.index()];
        networks::fields(
            ui,
            &doc,
            sheet,
            &mut self.lib.style,
            &mut self.lib.wire.fields,
            &mut self.lib.wire.color,
            true,
        );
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
