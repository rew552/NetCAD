use super::*;
fn endpoint_label(sheet: &Sheet, e: &Endpoint) -> String {
    match e {
        Endpoint::Free { at } => format!("自由端  ({}, {})", at.x, at.y),
        Endpoint::Port { shape, port } => sheet
            .shape(*shape)
            .and_then(|s| Ok(format!("{}  /  {}", s.name, s.port(*port)?.name)))
            .unwrap_or_default(),
        Endpoint::Anchor { shape, side, .. } => sheet
            .shape(*shape)
            .map(|s| format!("{}  /  {}面", s.name, side_name(*side)))
            .unwrap_or_default(),
    }
}
impl App {
    pub(super) fn link_fields(&mut self, ui: &mut Ui, l: &Link, doc: &Document) {
        let mut edit = l.clone();
        if l.route.unresolved {
            ui.colored_label(AMBER, "暫定経路です。経由点と障害物を確認してください。");
        }
        ui.horizontal(|ui| {
            for (mode, label) in [(PathMode::Orthogonal, "直交"), (PathMode::Straight, "直線")]
            {
                if toggle(ui, label, mode == l.mode, 67.) && mode != l.mode {
                    self.exec(Command::SetPath {
                        id: l.id,
                        mode,
                        via: vec![],
                    });
                }
            }
        });
        for (label, endpoint) in [("始点", &mut edit.start), ("終点", &mut edit.end)] {
            ui.horizontal_wrapped(|ui| {
                ui.label(subtle(label));
                ui.label(endpoint_label(self.sheet(), endpoint));
                if endpoint.owner().is_some()
                    && ui.small_button("外す").clicked()
                    && let Ok((at, _)) = self.sheet().resolve(endpoint)
                {
                    *endpoint = Endpoint::Free { at };
                }
            });
        }
        if ui.button("自動配線に戻す").clicked() {
            self.exec(Command::SetPath {
                id: l.id,
                mode: PathMode::Orthogonal,
                via: vec![],
            });
        }
        if ui
            .button(format!("トランク設定…  ({})", l.trunk.len()))
            .clicked()
        {
            self.modal(Dialog::Trunk(l.id, l.trunk.clone()));
        }
        self.definition(ui, l.preset, &mut edit.style);
        let preset = l.preset.and_then(|id| doc.preset(id).ok());
        group(
            ui,
            "ネットワーク",
            self.prefs.mode == Mode::Logical,
            |ui| {
                forms::attributes(ui, &mut edit.attrs, preset, NET_KEYS);
            },
        );
        group(
            ui,
            "物理リンク",
            self.prefs.mode == Mode::Physical,
            |ui| {
                forms::attributes(ui, &mut edit.attrs, preset, PHYS_KEYS);
            },
        );
        forms::attributes(ui, &mut edit.attrs, None, &[("notes", "備考")]);
        ui.checkbox(&mut edit.show_details, "属性を図中にも表示");
        if edit != *l {
            self.exec(Command::UpdateLink { link: edit });
        }
    }
    pub(super) fn members(&mut self, ui: &mut Ui, s: &mut Shape) {
        let mut remove = false;
        group(ui, "所属リンク", true, |ui| {
            let sheet = self.sheet();
            for l in &sheet.links {
                ui.push_id(l.id, |ui| {
                    let mut on = s.members.contains(&l.id);
                    let text = if l.name.is_empty() {
                        format!(
                            "{} → {}",
                            endpoint_label(sheet, &l.start),
                            endpoint_label(sheet, &l.end)
                        )
                    } else {
                        l.name.clone()
                    };
                    if ui.checkbox(&mut on, text).changed() {
                        if on {
                            s.members.push(l.id)
                        } else if s.members.len() == 2 {
                            remove = true
                        } else {
                            s.members.retain(|id| *id != l.id)
                        }
                    }
                });
            }
            if ui.button("囲みを解除").clicked() {
                remove = true;
            }
        });
        if remove {
            self.exec(Command::Delete {
                ids: vec![s.id],
                confirm: false,
            });
        }
    }
    pub(super) fn cable_fields(&mut self, ui: &mut Ui, b: &Breakout) {
        let mut edit = b.clone();
        ui.label(subtle("分岐点と分岐数"));
        numeric_pair(ui, "X", "Y", &mut edit.junction.x, &mut edit.junction.y, 0);
        let mut count = edit.outputs.len();
        ui.horizontal(|ui| {
            ui.label("1 →");
            if ui
                .add(eg::DragValue::new(&mut count).range(2..=64))
                .changed()
                && let Err(e) = edit.set_count(count)
            {
                self.warn(e);
            }
            forms::side_select(ui, "fan", &mut edit.direction);
        });
        forms::attributes(
            ui,
            &mut edit.attrs,
            None,
            &[
                ("speed", "分岐元"),
                ("output_speed", "分岐先"),
                ("medium", "方式"),
                ("notes", "備考"),
            ],
        );
        self.definition(ui, b.preset, &mut edit.style);
        group(ui, "分岐先の書式", false, |ui| {
            let patch = forms::line_fields(ui, &edit.output_style, false);
            edit.output_style.patch(&patch);
            if ui.button("個別書式を解除").clicked() {
                edit.output_style = Style::default();
            }
        });
        group(ui, "接続先", false, |ui| {
            for (index, leg) in edit.ends_mut().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(if index == 0 {
                        "入力".to_owned()
                    } else {
                        format!("出力 {index}")
                    });
                    ui.label(endpoint_label(self.sheet(), &leg.end));
                    if leg.end.owner().is_some()
                        && ui.small_button("外す").clicked()
                        && let Ok((at, _)) = self.sheet().resolve(&leg.end)
                    {
                        leg.end = Endpoint::Free { at };
                    }
                });
            }
        });
        if edit != *b {
            self.exec(Command::UpdateBreakout {
                cable: edit,
                confirm: false,
            });
        }
    }
}
