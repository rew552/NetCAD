use super::*;
fn port_row(ui: &mut Ui, spec: &mut PortRow, editing: bool) -> bool {
    ui.horizontal(|ui| {
        forms::side_select(ui, "side", &mut spec.side);
        ui.add(
            eg::TextEdit::singleline(&mut spec.prefix)
                .hint_text("接頭辞")
                .desired_width(92.),
        );
        ui.add(
            eg::TextEdit::singleline(&mut spec.start)
                .hint_text("開始番号")
                .desired_width(96.),
        );
        ui.add(
            eg::DragValue::new(&mut spec.count)
                .suffix(" 個")
                .range(u16::from(!editing)..=MAX_PORTS as u16),
        );
    });
    if editing && spec.count == 0 {
        return true;
    }
    match geometry::port_series(&spec.prefix, &spec.start, spec.count) {
        Ok(names) => {
            let sample = if names.len() > 4 {
                format!("{}、{}、…、{}", names[0], names[1], names.last().unwrap())
            } else {
                names.join("、")
            };
            ui.label(subtle(&sample));
            true
        }
        Err(e) => {
            ui.colored_label(DANGER, e.message);
            false
        }
    }
}
impl App {
    pub(super) fn ports_dialog(&self, ui: &mut Ui, id: Id, rows: &mut Vec<PortRow>) -> bool {
        let Ok(s) = self.sheet().shape(id) else {
            return false;
        };
        ui.label(format!("{}　現在 {} ポート", s.name, s.ports.len()));
        ui.label(subtle("配置面、接頭辞、開始番号、個数の順に入力します。"));
        let mut remove = None;
        let mut valid = true;
        let many = rows.len() > 1;
        for (i, row) in rows.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(395.);
                        valid &= port_row(ui, row, false);
                    });
                    if many && ui.small_button("削除").clicked() {
                        remove = Some(i);
                    }
                });
            });
            ui.separator();
        }
        if let Some(i) = remove {
            rows.remove(i);
        }
        if ui.button("＋  設定行を追加").clicked() {
            rows.push(PortRow {
                side: rows.last().unwrap().side,
                prefix: "TE".into(),
                ..Default::default()
            });
        }
        let total = s.ports.len() + rows.iter().map(|r| r.count as usize).sum::<usize>();
        if total > MAX_PORTS {
            ui.colored_label(DANGER, format!("1台あたりの上限は {MAX_PORTS} 個です"));
            return false;
        }
        if valid {
            let mut demo = s.clone();
            for r in rows {
                if let Ok(names) = geometry::port_series(&r.prefix, &r.start, r.count) {
                    demo.ports.extend(names.into_iter().map(|name| Port {
                        name,
                        side: r.side,
                        ..Default::default()
                    }))
                }
            }
            demo.fit(demo.preset.and_then(|id| self.edit().doc().preset(id).ok()));
            ui.label(format!(
                "合計 {total} ポート　変更後の外形 {} × {} セル",
                demo.bounds.w, demo.bounds.h
            ));
        }
        valid
    }
    pub(super) fn row_dialog(
        &self,
        ui: &mut Ui,
        id: Id,
        row: u32,
        spec: &mut PortRow,
        renumber: &mut bool,
    ) -> bool {
        let Ok(s) = self.sheet().shape(id) else {
            return false;
        };
        ui.label(subtle("配置面、接頭辞、開始番号、個数"));
        let valid = port_row(ui, spec, true);
        ui.checkbox(renumber, "既存ポートも再採番する");
        if *renumber {
            ui.colored_label(AMBER, "個別に変更した名称も置き換わります。");
        } else {
            ui.label(subtle("接頭辞と開始番号の変更は、追加分だけに適用します。"));
        }
        let removed = s
            .ports
            .iter()
            .filter(|p| p.row == row)
            .skip(spec.count as usize)
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>();
        if !removed.is_empty() {
            ui.colored_label(AMBER, format!("削除するポート　{}", removed.join("、")));
        }
        valid
    }
    pub(super) fn cable_dialog(&self, ui: &mut Ui, c: &mut CableConfig) {
        ui.label(emphasis("プリセット"));
        ui.horizontal_wrapped(|ui| {
            for (from, n, to) in palette::BREAKOUT_PRESETS {
                if ui
                    .selectable_label(
                        c.from == from && c.to == to && c.count == n,
                        format!("{from} → {n}×{to}"),
                    )
                    .clicked()
                {
                    c.from = from.into();
                    c.to = to.into();
                    c.count = n;
                }
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("分岐数");
            ui.add(eg::DragValue::new(&mut c.count).range(2..=64));
            ui.label("方向");
            forms::side_select(ui, "direction", &mut c.side);
        });
        field(ui, "分岐元速度", &mut c.from, false);
        field(ui, "分岐先速度", &mut c.to, false);
        field(ui, "接続方式", &mut c.medium, false);
        ui.label(subtle("配置後、分岐点や各端点をドラッグして接続できます。"));
    }
    pub(super) fn trunk_dialog(
        &self,
        ui: &mut Ui,
        id: Id,
        ids: &mut Vec<Id>,
        action: &mut Answer,
    ) -> bool {
        let Ok(link) = self.sheet().link(id) else {
            return false;
        };
        let doc = self.edit().doc();
        if link.trunk.is_empty()
            && !doc
                .presets
                .iter()
                .any(|p| p.category == Category::Network && !p.hidden)
        {
            ui.label("トランクで通すネットワークを先に登録してください。");
            if ui.button("定義の管理を開く").clicked() {
                *action = Answer::ManageNetworks;
            }
            return false;
        }
        if link.relation == Relation::Network
            && let Some(vlan) = doc
                .attributes(link.preset, &link.attrs)
                .get("vlan")
                .filter(|v| !v.trim().is_empty())
        {
            ui.label(format!(
                "この線の VLAN {vlan} に加えて、通すネットワークを選びます。"
            ));
        } else {
            ui.label("この配線で通すネットワークを選びます。");
        }
        let mut next = link.clone();
        next.trunk = ids.clone();
        if link.hide_summary {
            ui.label(subtle("図では要約を非表示にしています。"));
            next.hide_summary = false;
        }
        let caption = |l: &Link| {
            let name = render::link_label(doc, l);
            if name.is_empty() {
                "（表示なし）".into()
            } else {
                name
            }
        };
        let mut current = link.clone();
        current.hide_summary = false;
        for (key, summary) in [("現在", caption(&current)), ("変更後", caption(&next))] {
            ui.horizontal_top(|ui| {
                ui.add_sized([60., 22.], eg::Label::new(subtle(key)));
                ui.add(
                    eg::Label::new(if key == "変更後" {
                        emphasis(&summary)
                    } else {
                        eg::RichText::new(summary)
                    })
                    .wrap(),
                );
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(emphasis(&format!("選択中  {} 件", ids.len())));
            if ui
                .add_enabled(!ids.is_empty(), eg::Button::new("選択をすべて解除"))
                .clicked()
            {
                ids.clear();
            }
        });
        eg::ScrollArea::vertical()
            .id_salt("trunk-presets")
            .max_height((ui.ctx().content_rect().height() - 380.).clamp(155., 350.))
            .show(ui, |ui| {
                for p in &doc.presets {
                    if p.category != Category::Network || (p.hidden && !link.trunk.contains(&p.id))
                    {
                        continue;
                    }
                    ui.push_id(p.id, |ui| {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(28., 10.), eg::Sense::hover());
                            ui.painter().rect_filled(r, 2., rgb(p.tag_color()));
                            let mut active = ids.contains(&p.id);
                            let mut name = library::preset_caption(doc, p);
                            if p.hidden {
                                name.push_str("  （非表示）");
                            }
                            if ui.checkbox(&mut active, name).changed() {
                                if active {
                                    ids.push(p.id);
                                } else {
                                    ids.retain(|id| *id != p.id);
                                }
                            }
                        });
                    });
                }
            });
        if link.locked {
            ui.colored_label(AMBER, "配線のロックを解除してください。");
        }
        !link.locked && *ids != link.trunk
    }
    pub(super) fn preset_dialog(
        &self,
        ui: &mut Ui,
        p: &mut Preset,
        new: bool,
        first: bool,
        action: &mut Answer,
    ) -> bool {
        if new {
            let previous = p.category;
            ui.horizontal(|ui| {
                for (cat, label) in [
                    (Category::Network, "論理配線"),
                    (Category::Physical, "速度・媒体"),
                    (Category::Format, "共通書式"),
                ] {
                    ui.selectable_value(&mut p.category, cat, label);
                }
            });
            if p.category != previous {
                p.attrs.clear();
            }
        }
        let network = p.category == Category::Network;
        let valid = definition_fields(ui, p, first);
        ui.separator();
        let sample = p.preview_style();
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(74., 20.), eg::Sense::hover());
            line(
                ui.painter(),
                r.left_center() + vec2(3., 0.),
                r.right_center() - vec2(3., 0.),
                eg::Stroke::new(
                    sample.width.unwrap_or(2) as f32,
                    rgb(sample.stroke.as_deref().unwrap_or(render::EDGE)),
                ),
                sample.dashed.unwrap_or(false),
            );
            ui.label(subtle(if p.category == Category::Format {
                "共通書式の見本"
            } else {
                "線の見本"
            }));
            if network {
                let label = p.network_preview();
                ui.add(eg::Label::new(emphasis(&label)).truncate())
                    .on_hover_text(label);
            }
        });
        let format = p.category == Category::Format;
        p.style.patch(&forms::line_fields(ui, &sample, format));
        if format {
            eg::CollapsingHeader::new("文字の詳細").show(ui, |ui| {
                let patch = forms::font_fields(ui, &p.style, false);
                p.style.patch(&patch);
            });
        }
        if !new {
            ui.separator();
            let refs = self.edit().doc().references(p.id);
            if !refs.is_empty() {
                ui.label(subtle(&format!("参照シート　{}", refs.join("、"))));
            }
            ui.horizontal(|ui| {
                if ui.button("別名で登録").clicked() {
                    *action = Answer::Duplicate;
                }
                if ui
                    .button(if refs.is_empty() {
                        "削除"
                    } else {
                        "一覧から非表示"
                    })
                    .clicked()
                {
                    *action = Answer::Remove;
                }
            });
        }
        valid
    }

    pub(super) fn sheet_network_dialog(
        &self,
        ui: &mut Ui,
        usage: &mut library::networks::Usage,
        first: bool,
    ) -> bool {
        let locked = usage.ids.iter().any(|id| self.sheet().locked(*id));
        ui.label(emphasis(&format!(
            "このシートの {} 件を変更します",
            usage.ids.len()
        )));
        let draft = &mut usage.draft;
        let valid = definition_fields(ui, draft, first);
        ui.horizontal(|ui| {
            ui.add_sized([100., 27.], eg::Label::new("線の色").halign(eg::Align::Min));
            let color = draft.style.stroke.as_deref().unwrap_or(render::EDGE);
            if let Some(color) = forms::color_button(ui, color, false) {
                draft.style.stroke = Some(color);
            }
        });
        ui.separator();
        ui.checkbox(
            &mut usage.register,
            "この文書に登録して、他のシートでも使う",
        );
        if locked {
            ui.colored_label(AMBER, "変更するには対象のロックを解除してください。");
        }
        !locked
            && (valid
                || !usage.register
                    && draft
                        .attrs
                        .get("subnet")
                        .is_some_and(|s| !s.trim().is_empty()))
    }
}

fn definition_fields(ui: &mut Ui, p: &mut Preset, first: bool) -> bool {
    let network = p.category == Category::Network;
    let mut purpose = p.network_name().unwrap_or_default().to_owned();
    let old_vlan = p.attrs.get("vlan").cloned();
    let changed = if network {
        field(ui, "用途", &mut purpose, first).changed()
    } else {
        field(ui, "定義名", &mut p.name, first);
        false
    };
    for &(k, title) in properties::definition_keys(p.category) {
        if k == "network" {
            continue;
        }
        let mut value = p.attrs.get(k).cloned().unwrap_or_default();
        if field(ui, title, &mut value, false).changed() {
            if value.is_empty() {
                p.attrs.remove(k);
            } else {
                p.attrs.insert(k.into(), value);
            }
        }
    }
    if !network {
        return !p.name.trim().is_empty();
    }
    let vlan = p
        .attrs
        .get("vlan")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty());
    let missing = purpose.trim().is_empty() && vlan.is_none();
    if changed
        || (old_vlan.as_ref() != p.attrs.get("vlan") && !p.attrs.contains_key("network"))
        || p.name.is_empty()
    {
        p.name = if purpose.trim().is_empty() {
            vlan.map(|v| format!("VLAN {v}")).unwrap_or_default()
        } else {
            purpose.clone()
        };
        p.attrs.remove("network");
    }
    if missing {
        ui.label(subtle("用途または VLAN ID を入力してください。"));
        return false;
    }
    true
}
