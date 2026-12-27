use super::*;

impl App {
    pub(super) fn favorite_tool(
        &mut self,
        p: &eg::Painter,
        response: &eg::Response,
        area: eg::Rect,
        tool: Tool,
    ) {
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
    }

    fn shape_button(
        &mut self,
        ui: &mut Ui,
        tool: Tool,
        name: &str,
        size: Vec2,
        quick: bool,
    ) -> eg::Response {
        let (r, res) = ui.allocate_exact_size(size, eg::Sense::click_and_drag());
        let p = ui.painter();
        let active = self.tool == tool;
        if let Some(fill) = control_fill(&res, active) {
            p.rect_filled(r, 4., fill);
        }
        if quick || active {
            p.rect_stroke(
                r,
                4.,
                (1., if active { ACCENT } else { LINE }),
                StrokeKind::Inside,
            );
        }
        focus_ring(p, &res);
        swatch(
            p,
            self.prefs.mode,
            tool,
            eg::Rect::from_center_size(r.center(), Vec2::splat((size.x - 8.).min(size.y - 9.))),
            if active { ACCENT } else { INK },
        );
        self.favorite_tool(p, &res, r, tool);
        let drag = self.view.primary.drag_started(&res);
        if res.clicked() || drag {
            self.use_tool(tool);
            if drag {
                self.view.drop = Some(tool);
            }
        }
        res.on_hover_cursor(eg::CursorIcon::PointingHand)
            .on_hover_text(name)
    }

    pub(super) fn basic_shapes(&mut self, ui: &mut Ui) {
        let open = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                let open = ui
                    .allocate_ui_with_layout(
                        vec2(ui.available_width() - 88., 29.),
                        eg::Layout::top_down(eg::Align::Min),
                        |ui| palette_header(ui, "基本図形"),
                    )
                    .inner;
                let response = ui.add_sized(
                    [85., 29.],
                    eg::Link::new(eg::RichText::new("すべての図形").size(12.5)),
                );
                eg::Popup::from_toggle_button_response(&response)
                    .id(eg::Id::new("shape-gallery"))
                    .align(eg::RectAlign::RIGHT_START)
                    .gap(8.)
                    .width(378.)
                    .close_behavior(eg::PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| self.gallery(ui));
                open
            })
            .inner;
        if open {
            let w = (ui.available_width() - 12.) / 7.;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.;
                for kind in COMMON {
                    let hint = match kind {
                        Kind::Rectangle => "四角形（矩形）",
                        Kind::Arrow => "注釈用の矢印（図形には接続しません）",
                        Kind::Line => "注釈用の直線（図形には接続しません）",
                        _ => kind_name(kind),
                    };
                    self.shape_button(ui, Tool::Draw(kind), hint, vec2(w, 30.), true);
                }
            });
            ui.add_space(3.);
        }
    }

    fn gallery(&mut self, ui: &mut Ui) {
        ui.set_width(378.);
        let max_height = (ui.ctx().content_rect().height() - 300.).clamp(220., 590.);
        let mut preview = None;
        let mut picked = false;
        eg::ScrollArea::vertical()
            .id_salt("gallery")
            .scroll_source(eg::scroll_area::ScrollSource {
                drag: false,
                ..Default::default()
            })
            .max_height(max_height)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(3., 3.);
                for &group in AutoShape::GROUPS {
                    let common: &[Kind] = match group {
                        "四角形" => &[Kind::Rectangle, Kind::RoundRect],
                        "基本図形" => &[Kind::Ellipse, Kind::Text, Kind::Region, Kind::Trunk],
                        "注釈用の線" => &[Kind::Line, Kind::Arrow],
                        _ => &[],
                    };
                    let items: Vec<_> = common
                        .iter()
                        .map(|&k| (Tool::Draw(k), kind_name(k)))
                        .chain(
                            AutoShape::ALL
                                .iter()
                                .copied()
                                .filter(|a| a.group() == group)
                                .map(|a| (Tool::AutoShape(a), a.name())),
                        )
                        .collect();
                    ui.add_space(4.);
                    ui.label(emphasis(group));
                    for row in items.chunks(10) {
                        ui.horizontal(|ui| {
                            for &(tool, name) in row {
                                let res =
                                    self.shape_button(ui, tool, name, Vec2::splat(34.), false);
                                if res.hovered() || res.has_focus() {
                                    preview = Some(name);
                                }
                                picked |= res.clicked() || self.view.drop == Some(tool);
                            }
                        });
                    }
                }
            });
        ui.separator();
        ui.label(subtle(preview.unwrap_or(
            "クリックで選択・ドラッグで配置・右クリックでお気に入り",
        )));
        if picked {
            ui.close();
        }
    }
}
