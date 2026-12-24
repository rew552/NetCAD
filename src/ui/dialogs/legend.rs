use super::*;
impl App {
    pub(super) fn legend_editor(
        &self,
        ui: &mut Ui,
        entries: &mut Vec<Entry>,
        horizontal: &mut bool,
    ) -> bool {
        let doc = self.edit().doc();
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(horizontal, false, "縦に並べる");
            ui.selectable_value(horizontal, true, "横に並べる");
            divider(ui);
            if ui.button("使用中の項目を追加").clicked() {
                doc.append_legend(entries, self.sheet(), &[]);
            }
            ui.menu_button("定義から追加", |ui| {
                eg::ScrollArea::vertical().max_height(255.).show(ui, |ui| {
                    for p in doc.presets.iter().filter(|p| !p.hidden) {
                        if menu(ui, &doc.preset_title(p), "") {
                            entries.push(Entry {
                                preset: Some(p.id),
                                ..Default::default()
                            });
                        }
                    }
                });
            });
            if ui.button("＋  独立項目").clicked() {
                entries.push(Entry {
                    description: "説明".into(),
                    style: render::stroke(render::EDGE, 2),
                    ..Default::default()
                });
            }
        });
        if entries.is_empty() {
            ui.label(subtle("表示する項目を追加してください。"));
        }
        let mut reorder = None;
        let mut remove = None;
        let n = entries.len();
        for (i, entry) in entries.iter_mut().enumerate() {
            ui.separator();
            ui.push_id(i, |ui| {
                let mut base = entry.clone();
                base.description.clear();
                let (info, _) = doc.entry_info(&base);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(46., 15.), eg::Sense::hover());
                    let map = canvas::Map::new(r, Vec2::ZERO, 1.);
                    for part in render::legend_sample(doc, entry, render::frame(0., 1.5, 46., 12.))
                    {
                        canvas::paint::primitive(ui.painter(), map, &part, None);
                    }
                    ui.label(emphasis(if info.is_empty() {
                        "独立項目"
                    } else {
                        &info
                    }));
                    ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                        if ui.small_button("削除").clicked() {
                            remove = Some(i);
                        }
                        if ui
                            .add_enabled(i + 1 < n, eg::Button::new("↓").small())
                            .clicked()
                        {
                            reorder = Some((i, i + 1));
                        }
                        if ui
                            .add_enabled(i > 0, eg::Button::new("↑").small())
                            .clicked()
                        {
                            reorder = Some((i, i - 1));
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.add(
                        eg::TextEdit::singleline(&mut entry.description)
                            .desired_width(329.)
                            .hint_text("説明を追加"),
                    );
                    ui.checkbox(&mut entry.hide_details, "属性を省略");
                });
                if entry.preset.is_none() {
                    eg::CollapsingHeader::new("見本の書式").show(ui, |ui| {
                        let patch = forms::line_fields(ui, &entry.style, true);
                        entry.style.patch(&patch);
                    });
                }
            });
        }
        if let Some((i, j)) = reorder {
            entries.swap(i, j);
        }
        if let Some(i) = remove {
            entries.remove(i);
        }
        !entries.is_empty()
    }
}
