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
    pub(super) fn trunk_dialog(&self, ui: &mut Ui, id: Id, ids: &mut Vec<Id>) -> bool {
        let Ok(link) = self.sheet().link(id) else {
            return false;
        };
        let doc = self.edit().doc();
        ui.label("この 1 本が通す VLAN・ネットワークを選びます。");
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
                            let mut name = doc.preset_title(p);
                            let detail = library::preset_detail(p);
                            if !detail.is_empty() {
                                name.push_str("  ");
                                name.push_str(&detail);
                            }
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
        let previous = p.category;
        ui.horizontal(|ui| {
            for (cat, label) in [
                (Category::Network, "VLAN・セグメント"),
                (Category::Physical, "速度・媒体"),
                (Category::Format, "共通書式"),
            ] {
                ui.add_enabled_ui(new, |ui| ui.selectable_value(&mut p.category, cat, label));
            }
        });
        if p.category != previous {
            p.attrs.clear();
        }
        let network = p.category == Category::Network;
        let name = if network { "系統名" } else { "定義名" };
        field(ui, name, &mut p.name, first);
        let keys = properties::definition_keys(p.category);
        for &(k, title) in keys {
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
        if network {
            ui.label(subtle("VLAN ID は空欄で登録して、配線時に指定できます。"));
            eg::CollapsingHeader::new("図面で別の表示名を使う")
                .default_open(p.attrs.contains_key("network"))
                .show_unindented(ui, |ui| {
                    let mut other = p.attrs.get("network").cloned().unwrap_or_default();
                    if field(ui, "表示名", &mut other, false).changed() {
                        if other.is_empty() {
                            p.attrs.remove("network");
                        } else {
                            p.attrs.insert("network".into(), other);
                        }
                    }
                });
        }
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
        let patch = forms::line_fields(ui, &sample, true);
        p.style.patch(&patch);
        eg::CollapsingHeader::new("文字の詳細").show(ui, |ui| {
            let patch = forms::font_fields(ui, &p.style, false);
            p.style.patch(&patch);
        });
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
        !p.name.trim().is_empty()
    }
}
