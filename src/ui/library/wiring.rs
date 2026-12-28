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
    choice_button(ui, width, mark, name, active)
        .on_hover_text(if active { "Esc で終了" } else { hint })
        .clicked()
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
        let preset = self.wire_definition().filter(|p| p.category == cat);
        let assigned = preset.is_some();
        let text = preset.map_or_else(
            || "指定なし".to_string(),
            |p| preset_caption(self.edit().doc(), p),
        );
        let style = if self.tool == LAN && !physical {
            Style::lan_line(preset)
        } else if let Some(p) = preset {
            p.preview_style()
        } else {
            (if physical {
                Relation::Physical
            } else {
                Relation::Network
            })
            .line_style(Style::default())
        };
        ui.label(subtle(if physical { "配線定義" } else { "NW定義" }));
        let color = rgb(style.stroke.as_deref().unwrap_or(render::EDGE));
        ui.add_space(2.);
        let res = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                let w = ui.available_width();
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
                let label = text.clone();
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
                res.on_hover_cursor(eg::CursorIcon::PointingHand)
                    .on_hover_text(if assigned {
                        text
                    } else {
                        "定義を選んでから作図方法を選びます".into()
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
                let items = networks::palette(&doc, cat);
                let query = properties::structure::menu_filter(
                    ui,
                    items.len(),
                    if physical {
                        "速度・規格やメディアを検索"
                    } else {
                        "VLAN・用途を検索"
                    },
                );
                if query.is_empty()
                    && ui.selectable_label(!assigned, "指定なし").clicked()
                    && !properties::forms::composing(ui.ctx())
                {
                    self.lib.style = None;
                    ui.close();
                }
                // Leave room for the search and the NW definition action, even at 900 × 600.
                let rows = ((below - 112.) / 30.).floor().clamp(3., 10.);
                eg::ScrollArea::vertical()
                    .scroll_source(eg::scroll_area::ScrollSource {
                        drag: false,
                        ..Default::default()
                    })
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
                if ui.link("＋ 新規定義…").clicked() && !properties::forms::composing(ui.ctx())
                {
                    properties::forms::AfterEdit::Definitions(Some(cat)).queue(ui);
                    ui.close();
                }
            });
    }
}
