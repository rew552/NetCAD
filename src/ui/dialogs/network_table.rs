//! New network definitions. One editable row is one definition. The draft
//! never touches the document or the current wiring gesture before registration.
use super::*;

pub(in crate::ui) fn blank() -> Preset {
    Preset {
        id: Id::new_v4(),
        category: Category::Network,
        style: Relation::Network.line_style(Style::default()),
        ..Default::default()
    }
}

fn vlan_id(value: &str) -> Option<u16> {
    let digits = value.trim();
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|n| (1..=4094).contains(n))
}

fn key(p: &Preset) -> (&str, Option<u16>, &str, Style) {
    (
        p.network_name().unwrap_or_default().trim(),
        p.attribute("vlan").and_then(vlan_id),
        p.attribute("subnet").unwrap_or_default().trim(),
        p.preview_style().without_markers(),
    )
}

fn problem(doc: &Document, rows: &[Preset]) -> Option<String> {
    if doc.presets.len() + rows.len() > 4096 {
        return Some("文書に登録できる定義は合計 4096 件までです".into());
    }
    let mut seen: std::collections::HashMap<_, usize> = doc
        .presets
        .iter()
        .filter(|p| p.category == Category::Network && !p.hidden)
        .map(|p| (key(p), 0))
        .collect();
    for (index, row) in rows.iter().enumerate() {
        let n = index + 1;
        let vlan = row.attribute("vlan").unwrap_or_default().trim();
        if vlan.is_empty() && row.name.trim().is_empty() {
            return Some(format!("{n}行目に VLAN ID または用途を入力してください"));
        }
        if !vlan.is_empty() && vlan_id(vlan).is_none() {
            return Some(format!(
                "{n}行目の VLAN ID は 1〜4094 の整数を1つ入力してください"
            ));
        }
        if let Some(previous) = seen.insert(key(row), n) {
            return Some(if previous == 0 {
                format!("{n}行目の定義は登録済みです")
            } else {
                format!("{n}行目が{previous}行目と重複しています")
            });
        }
    }
    None
}

fn input(ui: &mut Ui, id: eg::Id, value: &mut String, width: f32, hint: &str) -> eg::Response {
    let (response, changed) = forms::live_field(ui, id, value, width, hint);
    if let Some(text) = changed {
        *value = text;
    }
    response
}

pub(super) fn editor(ui: &mut Ui, doc: &Document, rows: &mut Vec<Preset>, first: bool) -> bool {
    let gap = 8.;
    ui.spacing_mut().item_spacing.x = gap;
    let many = rows.len() > 1;
    let row_index = 23.;
    let fields = ui.available_width() - 6. * gap - 52. - 221. - 28. - 12. - row_index;
    let vlan = (fields * 0.20).round();
    let purpose = (fields * 0.35).round();
    let subnet = fields - vlan - purpose;
    ui.horizontal(|ui| {
        ui.allocate_space(vec2(row_index, 21.));
        for (label, width) in [
            ("VLAN ID", vlan),
            ("用途", purpose),
            ("サブネット", subnet),
            ("線の色", 52.),
            ("線種", 221.),
        ] {
            ui.add_sized(
                [width, 21.],
                eg::Label::new(subtle(label)).halign(eg::Align::Min),
            );
        }
    });

    let focus_key = ui.id().with("added-network");
    let added = ui.data_mut(|d| d.remove_temp::<Id>(focus_key));
    let mut remove = None;
    eg::ScrollArea::vertical()
        .max_height((ui.ctx().content_rect().height() - 295.).max(125.))
        .auto_shrink([false, true])
        .id_salt("network-rows")
        .show(ui, |ui| {
            for (index, row) in rows.iter_mut().enumerate() {
                ui.push_id(row.id, |ui| {
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), 32.),
                        eg::Layout::left_to_right(eg::Align::Center),
                        |ui| {
                            ui.add_sized(
                                [row_index, 26.],
                                eg::Label::new(subtle(&(index + 1).to_string())),
                            );
                            let base = eg::Id::new(("network-row", row.id));
                            let number = row.attrs.entry("vlan".into()).or_default();
                            let v = input(ui, base.with("vlan"), number, vlan, "100");
                            if first && index == 0 || added == Some(row.id) {
                                v.request_focus();
                                v.scroll_to_me(None);
                            }
                            if let std::borrow::Cow::Owned(s) = geometry::halfwidth_digits(number) {
                                *number = s;
                            }
                            input(ui, base.with("purpose"), &mut row.name, purpose, "管理");
                            input(
                                ui,
                                base.with("subnet"),
                                row.attrs.entry("subnet".into()).or_default(),
                                subnet,
                                "192.168.1.0/24",
                            );
                            let sample = row.preview_style();
                            ui.allocate_ui_with_layout(
                                vec2(52., 27.),
                                eg::Layout::left_to_right(eg::Align::Center),
                                |ui| {
                                    if let Some(color) = forms::color_button(
                                        ui,
                                        sample.stroke.as_deref().unwrap_or(render::EDGE),
                                        false,
                                    ) {
                                        row.style.stroke = Some(color);
                                    }
                                },
                            );
                            ui.allocate_ui_with_layout(
                                vec2(221., 27.),
                                eg::Layout::left_to_right(eg::Align::Center),
                                |ui| {
                                    line_pattern(ui, &sample, &mut row.style, true);
                                },
                            );
                            if many
                                && ui
                                    .add_sized([28., 27.], eg::Button::new("×").frame(false))
                                    .on_hover_text("この行を削除")
                                    .clicked()
                            {
                                remove = Some(index);
                            }
                        },
                    );
                });
            }
        });
    if let Some(i) = remove {
        rows.remove(i);
    }
    ui.add_space(4.);
    ui.horizontal(|ui| {
        if ui.button("＋ 行を追加").clicked() {
            let row = blank();
            ui.data_mut(|d| d.insert_temp(focus_key, row.id));
            rows.push(row);
        }
        let issue = problem(doc, rows);
        if let Some(error) = &issue {
            if !many && rows[0].name.is_empty() && rows[0].attrs.values().all(String::is_empty) {
                ui.label(subtle("1行に1件、VLAN ID または用途を入力してください"));
            } else if rows
                .last()
                .is_some_and(|r| r.name.is_empty() && r.attrs.values().all(String::is_empty))
            {
                ui.label(subtle(error));
            } else {
                ui.colored_label(DANGER, error);
            }
        }
        issue.is_none() && !forms::composing(ui.ctx())
    })
    .inner
}

impl App {
    pub(super) fn register_networks(&mut self, rows: Vec<Preset>) {
        let mut ready = rows.clone();
        for row in &mut ready {
            row.name = row.name.trim().to_string();
            row.attrs.retain(|_, v| {
                *v = v.trim().to_string();
                !v.is_empty()
            });
            if let Some(vlan) = row.attrs.get_mut("vlan")
                && let Some(n) = vlan_id(vlan)
            {
                *vlan = n.to_string();
                if row.name.is_empty() {
                    row.name = format!("VLAN {n}");
                }
            }
        }
        // Only a single new network from this table changes the drawing
        // tool. Duplicating a preset or saving a selection must not do so.
        let next = match ready.as_slice() {
            [row] if self.drawing_network() => Some(row.id),
            _ => None,
        };
        if !self.register_definitions(ready) {
            self.modal(Dialog::Networks(rows));
        } else if let Some(id) = next {
            self.lib.style = Some(id);
            self.lib.wire = WireSettings::default();
        }
    }

    pub(super) fn register_definitions(&mut self, rows: Vec<Preset>) -> bool {
        let Some(first) = rows.first() else {
            return false;
        };
        let id = first.id;
        let description = if rows.len() == 1 {
            format!("「{}」", first.name)
        } else {
            format!("ネットワーク{}件", rows.len())
        };
        if !self.batch(
            rows.into_iter()
                .map(|preset| Command::AddPreset { preset })
                .collect(),
        ) {
            return false;
        }
        self.reveal_registration(id);
        self.notify(format!("{description}をこの文書に登録しました"));
        true
    }

    pub(super) fn reveal_registration(&mut self, id: Id) {
        if self.lib.panel == Panel::Definitions {
            self.lib.definitions.clear();
        }
        self.lib.registered = Some(id);
    }
}
