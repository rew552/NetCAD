use super::*;
use netcad::geometry::PITCH;

impl App {
    pub(in crate::ui) fn legend_hint(&self, ui: &mut Ui) {
        let doc = self.edit().doc();
        let mut entries = doc.legend_candidates(self.sheet(), &[]);
        let count = entries.len();
        if entries.is_empty() {
            ui.label(emphasis("凡例を挿入"));
            ui.label("配線や LAN を描くと、ここに凡例の見本が表示されます。");
            ui.label(subtle("クリックして定義から選ぶこともできます。"));
            return;
        }
        // Render the very same entries as the dialog without starting an
        // edit or putting a new shape on the sheet.
        entries.truncate(6);
        let base = Shape::new(Kind::Legend, "凡例", rect(0, 0, 1, 1));
        let shape = doc.with_legend_items(&base, entries, false);
        let size = vec2(shape.bounds.w as f32, shape.bounds.h as f32) * PITCH;
        let zoom = (380. / size.x).min(225. / size.y).min(1.);
        ui.set_width((size.x * zoom + 12.).max(230.));
        ui.label(emphasis(&format!("このシートの凡例　{count} 件")));
        let (r, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), size.y * zoom + 12.),
            eg::Sense::hover(),
        );
        ui.painter().rect_filled(r, 4., Color::WHITE);
        paint_legend(ui, doc, &shape, r, size, zoom);
        if count > shape.entries.len() {
            ui.label(subtle(&format!("ほか {} 件", count - shape.entries.len())));
        }
        ui.label(subtle("クリックして項目と並び方を選べます。"));
    }

    pub(super) fn legend_editor(&self, ui: &mut Ui, draft: &mut LegendDraft) -> bool {
        let doc = self.edit().doc();
        let room = (ui.ctx().content_rect().height() - 333.).clamp(176., 412.);
        let h = room.min((draft.rows.len() as f32 * 48. + 76.).max(194.));
        if ui.available_width() >= 680. {
            ui.spacing_mut().item_spacing.x = 16.;
            ui.columns(2, |cols| {
                for col in cols.iter_mut() {
                    col.spacing_mut().item_spacing.x = 6.;
                }
                legend_list(&mut cols[0], doc, draft, h);
                self.legend_preview(&mut cols[1], draft, h);
            });
        } else {
            legend_list(ui, doc, draft, h.min(214.));
            ui.separator();
            self.legend_preview(ui, draft, 178.);
        }
        draft.rows.iter().any(|r| r.included)
            && draft
                .rows
                .iter()
                .filter(|r| r.included)
                .all(|r| !doc.entry_info(&r.entry).0.trim().is_empty())
    }

    fn legend_preview(&self, ui: &mut Ui, draft: &mut LegendDraft, h: f32) {
        let entries = draft.entries();
        ui.horizontal(|ui| {
            ui.label(emphasis(&format!("プレビュー　{} 件", entries.len())));
            ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                ui.selectable_value(&mut draft.horizontal, true, "横並び");
                ui.selectable_value(&mut draft.horizontal, false, "縦並び");
            });
        });
        ui.add_space(6.);
        let doc = self.edit().doc();
        eg::Frame::new()
            .fill(Color::from_rgb(242, 246, 250))
            .corner_radius(6.)
            .inner_margin(12)
            .show(ui, |ui| {
                let width = ui.available_width();
                let height = h - 24.;
                if entries.is_empty() {
                    ui.allocate_ui_with_layout(
                        vec2(width, height),
                        eg::Layout::centered_and_justified(eg::Direction::TopDown),
                        |ui| {
                            ui.label(subtle("表示する項目を選んでください"));
                        },
                    );
                    return;
                }
                let base = draft
                    .id
                    .and_then(|id| self.sheet().shape(id).ok().cloned())
                    .unwrap_or_else(|| Shape::new(Kind::Legend, "凡例", rect(0, 0, 1, 1)));
                let mut shape = doc.with_legend_items(&base, entries, draft.horizontal);
                shape.bounds.x = 0;
                shape.bounds.y = 0;
                let size = vec2(shape.bounds.w as f32, shape.bounds.h as f32) * PITCH;
                let zoom = ((width - 12.) / size.x)
                    .min((height - 12.) / size.y)
                    .clamp(0.78, 1.);
                eg::ScrollArea::both()
                    .id_salt("legend-preview")
                    .auto_shrink([false, false])
                    .max_height(height)
                    .show(ui, |ui| {
                        let (r, _) = ui.allocate_exact_size(
                            (size * zoom + Vec2::splat(4.)).max(vec2(width - 8., height - 8.)),
                            eg::Sense::hover(),
                        );
                        paint_legend(ui, doc, &shape, r, size, zoom);
                    });
            });
        ui.add_space(5.);
        ui.label(subtle(if draft.id.is_some() {
            "チェックを外した項目は凡例から外れます。"
        } else {
            "次に図面をクリックして配置します。"
        }));
    }
}

fn paint_legend(ui: &Ui, doc: &Document, shape: &Shape, r: eg::Rect, size: Vec2, zoom: f32) {
    let map = canvas::Map::new(
        eg::Rect::from_center_size(r.center(), size * zoom),
        Vec2::ZERO,
        zoom,
    );
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
    for part in render::legend_item(doc, shape).parts {
        canvas::paint::primitive(&painter, map, &part, None);
    }
}

fn legend_list(ui: &mut Ui, doc: &Document, draft: &mut LegendDraft, h: f32) {
    ui.horizontal(|ui| {
        ui.label(emphasis("表示する項目"));
        ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
            for (title, value) in [("すべて解除", false), ("すべて選択", true)] {
                if ui.link(title).clicked() {
                    for r in &mut draft.rows {
                        r.included = value;
                    }
                }
            }
        });
    });
    ui.add_space(6.);
    let mut reorder = None;
    let n = draft.rows.len();
    eg::ScrollArea::vertical()
        .id_salt("legend-rows")
        .scroll_source(eg::scroll_area::ScrollSource {
            drag: false,
            ..Default::default()
        })
        .auto_shrink([false, false])
        .max_height(h)
        .show(ui, |ui| {
            if draft.rows.is_empty() {
                ui.label("このシートにはまだ配線や領域がありません。");
                ui.label(subtle("登録した定義から選ぶか、見本を自分で作れます。"));
            }
            for (i, row) in draft.rows.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        let entry = &row.entry;
                        let (info, _) = doc.entry_info(entry);
                        ui.checkbox(&mut row.included, "");
                        let (r, res) = ui.allocate_exact_size(vec2(38., 18.), eg::Sense::click());
                        let map = canvas::Map::new(r, Vec2::ZERO, 1.);
                        for part in
                            render::legend_sample(doc, entry, render::frame(0., 3., 38., 12.))
                        {
                            canvas::paint::primitive(ui.painter(), map, &part, None);
                        }
                        let label = if info.is_empty() {
                            "説明を入力"
                        } else {
                            info.as_str()
                        };
                        let text =
                            eg::RichText::new(label).color(if row.included { INK } else { MUTED });
                        let name = ui
                            .allocate_ui_with_layout(
                                vec2((ui.available_width() - 66.).max(64.), 29.),
                                eg::Layout::left_to_right(eg::Align::Center),
                                |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.add(
                                        eg::Label::new(text).truncate().sense(eg::Sense::click()),
                                    )
                                },
                            )
                            .inner;
                        if name.clicked() || res.clicked() {
                            row.included ^= true;
                        }
                        name.on_hover_cursor(eg::CursorIcon::PointingHand)
                            .on_hover_text(label);
                        if ui
                            .selectable_label(row.editing, "編集")
                            .on_hover_text("説明・見本・順番を変更")
                            .clicked()
                        {
                            row.editing ^= true;
                        }
                    });
                    if row.editing {
                        ui.indent("edit", |ui| {
                            let e = &mut row.entry;
                            ui.add(
                                eg::TextEdit::singleline(&mut e.description)
                                    .desired_width(ui.available_width() - 16.)
                                    .hint_text("説明を入力"),
                            );
                            ui.horizontal(|ui| {
                                if e.preset.is_some() || !e.attrs.is_empty() {
                                    let mut details = !e.hide_details;
                                    if ui.checkbox(&mut details, "VLAN・速度などを表示").changed()
                                    {
                                        e.hide_details = !details;
                                    }
                                }
                                for (label, enabled, j) in [
                                    ("上へ", i > 0, i.saturating_sub(1)),
                                    ("下へ", i + 1 < n, i + 1),
                                ] {
                                    if ui
                                        .add_enabled(enabled, eg::Button::new(label).small())
                                        .clicked()
                                    {
                                        reorder = Some((i, j));
                                    }
                                }
                            });
                            if e.preset.is_none() {
                                eg::CollapsingHeader::new("見本の書式").show_unindented(ui, |ui| {
                                    let patch = forms::line_fields(ui, &e.style, true);
                                    e.style.patch(&patch);
                                });
                            }
                        });
                    }
                    ui.separator();
                });
            }
        });
    if let Some((i, j)) = reorder {
        draft.rows.swap(i, j);
    }
    ui.horizontal(|ui| {
        ui.menu_button("定義から追加", |ui| {
            eg::ScrollArea::vertical().max_height(246.).show(ui, |ui| {
                for p in doc.presets.iter().filter(|p| !p.hidden) {
                    if menu(ui, &doc.preset_title(p), "") {
                        if let Some(row) = draft
                            .rows
                            .iter_mut()
                            .find(|r| r.entry.preset == Some(p.id) && r.entry.attrs.is_empty())
                        {
                            row.included = true;
                        } else {
                            draft.rows.push(LegendRow {
                                included: true,
                                editing: false,
                                entry: Entry {
                                    preset: Some(p.id),
                                    ..Default::default()
                                },
                            });
                        }
                    }
                }
            });
        });
        if ui.button("見本を自分で作る").clicked() {
            draft.rows.insert(
                0,
                LegendRow {
                    included: true,
                    editing: true,
                    entry: Entry {
                        style: render::stroke(render::EDGE, 2),
                        ..Default::default()
                    },
                },
            );
        }
    });
}
