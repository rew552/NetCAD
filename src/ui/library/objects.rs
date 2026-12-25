mod rows;
use super::*;
use rows::{Content, Row};

impl App {
    pub(super) fn object_list(&mut self, ui: &mut Ui) {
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
        let width = ui.available_width();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            let tab = (width - 4.) / 3.;
            for (label, filter) in [
                ("すべて", ObjectFilter::All),
                ("機器", ObjectFilter::Devices),
                ("配線", ObjectFilter::Links),
            ] {
                if toggle(ui, label, self.lib.filter == filter, tab) {
                    self.lib.filter = filter;
                    self.lib.revealed = None;
                }
            }
        });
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
        let current = self.target();
        let searching = !self.lib.find.trim().is_empty();
        let reveal = self.lib.revealed != current && !searching;
        self.lib.revealed = if searching { None } else { current };
        if reveal && let Some(mut s) = self.single().and_then(|id| sheet.shape(id).ok()) {
            loop {
                if !s.ports.is_empty() || sheet.children(s.id).next().is_some() {
                    self.lib.expanded.insert(s.id);
                }
                let Some(parent) = s.parent.and_then(|id| sheet.shape(id).ok()) else {
                    break;
                };
                s = parent;
            }
        }
        let rows = rows::outline(&doc, sheet, &self.lib);
        let count = rows
            .iter()
            .filter(|r| if searching { r.matched } else { r.depth == 0 })
            .count();
        ui.horizontal(|ui| {
            ui.label(subtle(&format!("{count} 件")));
            ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                if ui
                    .link(if self.lib.replacing {
                        "置換を閉じる"
                    } else {
                        "置換…"
                    })
                    .on_hover_text("選択範囲を置換  Ctrl+H")
                    .clicked()
                {
                    self.lib.replacing ^= true;
                }
            });
        });
        if rows.is_empty() {
            ui.label(subtle(if searching {
                "一致する項目がありません"
            } else {
                "このシートに対象はありません"
            }));
            return;
        }
        let mut area = eg::ScrollArea::vertical()
            .scroll_source(eg::scroll_area::ScrollSource {
                drag: false,
                ..Default::default()
            })
            .id_salt(("objects", sheet.id, self.lib.filter, searching))
            .auto_shrink([false, false]);
        if response.changed() {
            area = area.vertical_scroll_offset(0.);
        }
        area.show_viewport(ui, |ui, viewport| {
            // Cables need two endpoints, ports fit on one line. Only paint visible rows.
            let origin = ui.max_rect().min;
            let mut y = 0.;
            for (i, row) in rows.iter().enumerate() {
                let h = match row.content {
                    Content::Component { .. } => 43.,
                    Content::Port { .. } => 27.,
                    Content::Cable { .. } => 65.,
                };
                let rect = eg::Rect::from_min_size(
                    origin + vec2(0., y),
                    vec2(ui.available_width() - 6., h),
                );
                let active = Some(row.target) == current;
                if reveal && active && !ui.clip_rect().contains_rect(rect) {
                    ui.scroll_to_rect_animation(rect, None, eg::style::ScrollAnimation::none());
                }
                if y + h >= viewport.top() && y <= viewport.bottom() {
                    ui.push_id(i, |ui| {
                        self.object_row(ui, rect, row, active);
                    });
                }
                y += h + 2.;
            }
            ui.set_height(y);
        });
    }

    fn object_row(&mut self, ui: &mut Ui, r: eg::Rect, row: &Row, active: bool) {
        let p = ui.painter_at(r);
        let left = r.left() + (row.depth.min(5) * 12) as f32;
        let expand = if let Content::Component { open, .. } = row.content {
            open
        } else {
            None
        };
        let mut body = r;
        let name_x = match row.content {
            Content::Component { .. } => left + 23.,
            _ => left + 5.,
        };
        if expand.is_some() {
            body.min.x = name_x;
        }
        let response = ui
            .interact(body, ui.id().with("select"), eg::Sense::click())
            .on_hover_cursor(eg::CursorIcon::PointingHand);
        if let Some(fill) = control_fill(&response, active) {
            p.rect_filled(r, 4., fill);
        }
        focus_ring(&p, &response);
        if row.depth > 0 {
            p.vline(left - 5., r.y_range(), (1., LINE));
            p.hline(left - 5. ..=left + 1., r.center().y, (1., LINE));
        }
        if let Some(open) = expand
            && let Target::Object(id) = row.target
        {
            let mut expander = r;
            expander.max.x = name_x;
            expander.min.x = left;
            let toggle = ui
                .interact(expander, ui.id().with("expand"), eg::Sense::click())
                .on_hover_cursor(eg::CursorIcon::PointingHand);
            let centre = pos2(left + 11., r.top() + 13.);
            let button = eg::Rect::from_center_size(centre, vec2(16., 16.));
            p.rect(
                button,
                3.,
                if toggle.hovered() { ACTIVE } else { PAPER },
                (1., LINE),
                StrokeKind::Inside,
            );
            p.text(
                centre,
                Align2::CENTER_CENTER,
                if open { "−" } else { "＋" },
                FontId::proportional(13.),
                ACCENT,
            );
            focus_ring(&p, &toggle);
            if toggle
                .on_hover_text(if open {
                    "内訳を閉じる"
                } else {
                    "内部部品・ポートを表示"
                })
                .clicked()
            {
                if open {
                    self.lib.expanded.remove(&id);
                } else {
                    self.lib.expanded.insert(id);
                }
            }
        }
        let right = r.right() - 4.;
        let text = |x: f32, y: f32, end: f32, label: &str, color, font| {
            let mut job = eg::text::LayoutJob::simple_singleline(
                label.replace(['\r', '\n'], " "),
                font,
                color,
            );
            job.wrap.max_width = (end - x).max(1.);
            job.wrap.max_rows = 1;
            let galley = p.layout_job(job);
            let w = galley.size().x;
            p.galley(pos2(x, r.top() + y - galley.size().y / 2.), galley, color);
            x + w
        };
        let ink = if active {
            ACCENT
        } else if row.matched {
            INK
        } else {
            MUTED
        };
        let font = if active {
            bold(13.)
        } else {
            FontId::proportional(13.)
        };
        let small = FontId::proportional;
        if let Content::Port { peer } = &row.content {
            let x = text(
                name_x,
                13.5,
                name_x + (right - name_x) * 0.42,
                &row.title,
                ink,
                font,
            );
            let marker = pos2(x + 11., r.center().y);
            if peer.is_some() {
                p.circle_filled(marker, 3., ACCENT);
            } else {
                p.circle_stroke(marker, 3., (1., MUTED));
            }
            text(
                x + 19.,
                13.5,
                right,
                peer.as_deref().unwrap_or("空き"),
                MUTED,
                small(12.),
            );
        } else {
            let at = p.text(
                pos2(right, r.top() + 12.),
                Align2::RIGHT_CENTER,
                actions::grid_address(row.at),
                small(11.),
                MUTED,
            );
            match &row.content {
                Content::Component { subtitle, .. } => {
                    text(name_x, 12., at.left() - 4., &row.title, ink, font);
                    text(name_x, 31., right, subtitle, MUTED, small(11.5));
                }
                Content::Cable { badge, ends } => {
                    let x = if badge.is_empty() {
                        name_x
                    } else {
                        text(name_x, 12., right, badge, ACCENT, small(11.5)) + 6.
                    };
                    text(x, 12., at.left() - 4., &row.title, ink, font);
                    let x = name_x + 11.;
                    p.vline(x, r.top() + 32. ..=r.top() + 51., (1.5, ACCENT));
                    for (y, end) in [32., 51.].into_iter().zip(ends) {
                        p.circle(pos2(x, r.top() + y), 3., Color::WHITE, (1.5, ACCENT));
                        text(x + 12., y, right, end, INK, small(12.));
                    }
                }
                Content::Port { .. } => unreachable!(),
            }
        }
        if response.on_hover_text(&row.details).clicked() {
            let (id, port) = match row.target {
                Target::Object(id) => (Some(id), None),
                Target::Port(id, port) => (Some(id), Some(port)),
                Target::Cell(_) => (None, None),
            };
            properties::forms::AfterEdit::SearchResult {
                id,
                port,
                at: row.at,
            }
            .queue(ui);
        }
    }
}
