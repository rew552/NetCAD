use super::*;
fn port_row(ui: &mut Ui, spec: &mut PortRow, editing: bool) -> Option<Vec<String>> {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.;
        ui.vertical(|ui| {
            ui.set_width(72.);
            ui.label(subtle("配置面"));
            forms::side_select(ui, "side", &mut spec.side);
        });
        for (label, hint, width, value) in [
            ("ポート名の先頭", "例　GE", 133., &mut spec.prefix),
            ("開始番号", "例　1/0/1", 119., &mut spec.start),
            ("ポート数", "例　8", 84., &mut spec.count),
        ] {
            ui.vertical(|ui| {
                ui.set_width(width);
                let label = ui.label(subtle(label));
                ui.add(
                    eg::TextEdit::singleline(value)
                        .desired_width(width - 12.)
                        .margin(eg::Margin::symmetric(6, 5))
                        .hint_text(hint),
                )
                .labelled_by(label.id);
                if let std::borrow::Cow::Owned(digits) = geometry::halfwidth_digits(value) {
                    *value = digits;
                }
            });
        }
    });
    match spec.names(editing) {
        Ok(names) => Some(names),
        Err(e) => {
            ui.colored_label(DANGER, e.message);
            None
        }
    }
}
fn show_port_names(ui: &mut Ui, names: &[String]) {
    let sample = if names.is_empty() {
        "この列のポートを削除します".into()
    } else if names.len() > 4 {
        format!("{}、{}、…、{}", names[0], names[1], names.last().unwrap())
    } else {
        names.join("、")
    };
    ui.label(eg::RichText::new(sample).color(ACCENT));
}
impl PortRow {
    pub(super) fn add_commands(id: Id, rows: &[Self]) -> Result<Vec<Command>> {
        rows.iter()
            .map(|r| {
                Ok(Command::AddPorts {
                    shape: id,
                    side: r.side,
                    prefix: r.prefix.clone(),
                    start: r.start.clone(),
                    count: r.quantity(false)?,
                })
            })
            .collect()
    }
}

#[derive(Clone)]
struct PlacementPreview {
    count: usize,
    bounds: Rect,
    blocked: Vec<String>,
    overlaps: Vec<String>,
}
impl App {
    // A detached Shape::fit cannot see the space taken by installed cards or
    // whether a port row will close the last lane for an existing connection.
    fn placement_impact(&self, id: Id, operations: &[Command]) -> Result<PlacementPreview> {
        let before = self.sheet();
        let mut edit = Editor::from_document(self.edit().doc().clone())?;
        edit.apply(&[Command::SelectSheet { id: before.id }])?;
        edit.apply(operations)?;
        let after = edit.sheet();
        let device = after.shape(id)?;
        // Making room may move a sibling into another row. Consider every
        // changed device, and exclude existing overlaps and nested pairs.
        let old: std::collections::HashMap<_, _> =
            before.shapes.iter().map(|s| (s.id, s.bounds)).collect();
        let devices = after.shapes.iter().filter(|s| s.kind == Kind::Device);
        let mut collisions = std::collections::HashSet::new();
        for a in devices
            .clone()
            .filter(|s| old.get(&s.id) != Some(&s.bounds))
        {
            for b in devices
                .clone()
                .filter(|s| s.parent == a.parent && s.id != a.id)
            {
                let Some(&previous) = old.get(&b.id) else {
                    continue;
                };
                if a.bounds.intersects(b.bounds)
                    && !old.get(&a.id).is_some_and(|r| r.intersects(previous))
                {
                    collisions.extend([a.id, b.id]);
                }
            }
        }
        let overlaps = devices
            .filter(|s| s.id != id && collisions.contains(&s.id))
            .map(|s| {
                if s.name.trim().is_empty() {
                    cell_name(s.bounds.origin())
                } else {
                    s.name.clone()
                }
            })
            .collect();
        // Both edits keep the original wires in order and may append more.
        let mut blocked = Vec::new();
        for (i, wire) in after.links.iter().enumerate() {
            if wire.route.unresolved && !before.links.get(i).is_some_and(|old| old.route.unresolved)
            {
                let label = |e| properties::links::endpoint_label(edit.doc(), after, e);
                blocked.push(format!("{} － {}", label(&wire.start), label(&wire.end)));
            }
        }
        for (i, cable) in after.breakouts.iter().enumerate() {
            let old = before.breakouts.get(i);
            if cable.ends().enumerate().any(|(n, leg)| {
                leg.route.unresolved
                    && !old
                        .and_then(|c| c.ends().nth(n))
                        .is_some_and(|l| l.route.unresolved)
            }) {
                blocked.push(if cable.name.is_empty() {
                    format!("ブレークアウト {}", cell_name(cable.junction))
                } else {
                    cable.name.clone()
                });
            }
        }
        Ok(PlacementPreview {
            count: device.ports.len(),
            bounds: device.bounds,
            blocked,
            overlaps,
        })
    }
    pub(in crate::ui) fn addition_warning(
        &self,
        owner: Id,
        command: &Command,
    ) -> Result<Option<String>> {
        let p = self.placement_impact(owner, std::slice::from_ref(command))?;
        let mut warnings = Vec::new();
        if !p.overlaps.is_empty() {
            warnings.push(format!("重なる機器・部品　{}", p.overlaps.join("、")));
        }
        if !p.blocked.is_empty() {
            warnings.push(format!(
                "配線 {} 本の通り道が塞がります。\n{}",
                p.blocked.len(),
                p.blocked.join("\n")
            ));
        }
        Ok((!warnings.is_empty())
            .then(|| format!("{}\n\nこのまま部品を追加しますか？", warnings.join("\n"))))
    }
    fn port_preview(
        &self,
        ui: &mut Ui,
        id: Id,
        input: impl std::hash::Hash,
        commands: impl FnOnce() -> Result<Vec<Command>>,
    ) -> bool {
        let before = self.sheet();
        let slot = ui.make_persistent_id("port-preview");
        let key = slot.with((before.id, self.edit().serial(), id, input));
        let cached = ui
            .data(|d| d.get_temp::<(eg::Id, Result<PlacementPreview>)>(slot))
            .filter(|(k, _)| *k == key);
        let preview = if let Some((_, result)) = cached {
            result
        } else {
            let result = commands().and_then(|ops| self.placement_impact(id, &ops));
            ui.data_mut(|d| d.insert_temp(slot, (key, result.clone())));
            result
        };
        match preview {
            Ok(p) => {
                ui.label(format!(
                    "合計 {} ポート　外形 {} × {} セル",
                    p.count, p.bounds.w, p.bounds.h
                ));
                if !p.blocked.is_empty() {
                    ui.colored_label(
                        AMBER,
                        format!(
                            "配線 {} 本の通り道が塞がります。配置面を変えるか、機器の間を広げてください。",
                            p.blocked.len()
                        ),
                    ).on_hover_text(p.blocked.join("\n"));
                }
                if !p.overlaps.is_empty() {
                    let names = p.overlaps.join("、");
                    ui.add(
                        eg::Label::new(
                            eg::RichText::new(format!("重なる機器・部品　{names}")).color(AMBER),
                        )
                        .truncate(),
                    )
                    .on_hover_text(names);
                }
                true
            }
            Err(e) => {
                ui.colored_label(DANGER, e.message);
                false
            }
        }
    }
    pub(super) fn ports_dialog(&self, ui: &mut Ui, id: Id, rows: &mut Vec<PortRow>) -> bool {
        let Ok(s) = self.sheet().shape(id) else {
            return false;
        };
        ui.label(format!("{}　現在 {} ポート", s.name, s.ports.len()));
        ui.label(subtle(
            "番号だけにする場合は「ポート名の先頭」を空欄にします。",
        ));
        let mut remove = None;
        let mut total = s.ports.len();
        let mut valid = true;
        let many = rows.len() > 1;
        for (i, row) in rows.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(462.);
                        if let Some(names) = port_row(ui, row, false) {
                            show_port_names(ui, &names);
                            total += names.len();
                        } else {
                            valid = false;
                        }
                    });
                    if many {
                        ui.vertical(|ui| {
                            ui.add_space(23.);
                            if ui
                                .button("削除")
                                .on_hover_text("この設定行を削除")
                                .clicked()
                            {
                                remove = Some(i);
                            }
                        });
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
            return false;
        }
        if !valid || remove.is_some() {
            return false;
        }
        if total > MAX_PORTS {
            ui.colored_label(DANGER, format!("1台あたりの上限は {MAX_PORTS} 個です"));
            return false;
        }
        self.port_preview(ui, id, rows.as_slice(), || PortRow::add_commands(id, rows))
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
        let Some(mut names) = port_row(ui, spec, true) else {
            return false;
        };
        if !*renumber {
            for (name, port) in names
                .iter_mut()
                .zip(s.ports.iter().filter(|p| p.row == row))
            {
                name.clone_from(&port.name);
            }
        }
        show_port_names(ui, &names);
        ui.checkbox(renumber, "既存ポートも再採番する");
        if *renumber {
            ui.colored_label(AMBER, "個別に変更した名称も置き換わります。");
        } else {
            ui.label(subtle("名前と開始番号の変更は、追加分だけに適用します。"));
        }
        let removed = s
            .ports
            .iter()
            .filter(|p| p.row == row)
            .skip(names.len())
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>();
        if !removed.is_empty() {
            ui.colored_label(AMBER, format!("削除するポート　{}", removed.join("、")));
        }
        self.port_preview(ui, id, (row, &*spec, *renumber), || {
            Ok(vec![Command::SetPorts {
                shape: id,
                ports: spec.update(s, row, *renumber)?,
                // Simulate the confirmed outcome. The real command still requires
                // the normal confirmation before it can detach an endpoint.
                confirm: true,
            }])
        })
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
        show: &mut bool,
        action: &mut Answer,
    ) -> bool {
        let sheet = self.sheet();
        let doc = self.edit().doc();
        let Ok(link) = sheet.link(id) else {
            return false;
        };
        let saved = &link.trunk;
        if link.relation == Relation::Network
            && let Some(v) = doc
                .attributes(link.preset, &link.attrs)
                .get("vlan")
                .filter(|n| !n.trim().is_empty())
        {
            ui.label(subtle(&format!(
                "元の VLAN {v} は、選択した場合だけ許可リストに含めます。"
            )));
        }
        let mut choices = doc
            .presets
            .iter()
            .filter(|p| p.category == Category::Network && (saved.contains(&p.id) || !p.hidden))
            .collect::<Vec<_>>();
        choices.sort_by_key(|p| {
            p.attrs
                .get("vlan")
                .and_then(|s| s.trim().parse::<u16>().ok())
                .unwrap_or(u16::MAX)
        });
        ui.horizontal(|ui| {
            ui.label(emphasis("許可 VLAN"));
            let added = ids.iter().filter(|id| !saved.contains(id)).count();
            let removed = saved.iter().filter(|id| !ids.contains(id)).count();
            if added + removed == 0 {
                ui.label(subtle(&format!("{} 件", ids.len())));
            } else {
                ui.label(subtle(&format!(
                    "{} 件（+{added} / −{removed}）",
                    ids.len()
                )));
            }
            if !ids.is_empty() && ui.button("選択をすべて解除").clicked() {
                ids.clear();
            }
        });
        if choices.is_empty() {
            ui.label("許可 VLAN は未指定のままでも作図できます。");
            if ui.button("VLAN・配線の管理を開く").clicked() {
                *action = Answer::ManageNetworks;
            }
        } else {
            let query =
                properties::structure::menu_filter(ui, choices.len(), "VLAN ID・用途で検索");
            let height = (ui.ctx().content_rect().height() - 336.)
                .clamp(145., 340.)
                .min(choices.len() as f32 * 32.);
            eg::ScrollArea::vertical()
                .id_salt(("trunk-presets", &query))
                .auto_shrink([false, false])
                .max_height(height)
                .show(ui, |ui| {
                    let mut found = false;
                    for p in choices {
                        let mut name = library::preset_caption(doc, p);
                        if p.hidden {
                            name.push_str("  （非表示）");
                        }
                        if !name.to_lowercase().contains(&query) {
                            continue;
                        }
                        found = true;
                        ui.push_id(p.id, |ui| {
                            ui.horizontal(|ui| {
                                let mut active = ids.contains(&p.id);
                                let (r, _) =
                                    ui.allocate_exact_size(vec2(25., 10.), eg::Sense::hover());
                                line(
                                    ui.painter(),
                                    r.left_center(),
                                    r.right_center(),
                                    eg::Stroke::new(2_f32, rgb(p.tag_color())),
                                    p.preview_style().dashed.unwrap_or(false),
                                );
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
                    if !found {
                        ui.label(subtle("一致するネットワークがありません"));
                    }
                });
        }
        ui.separator();
        let mut next = link.clone();
        next.trunk.clone_from(ids);
        next.set_trunk(true);
        let summary = render::trunk_members(doc, &next);
        if summary.is_empty() {
            *show = false;
            ui.label(subtle(
                "許可 VLAN は未指定です。図には「トランク」と表示します。",
            ));
        } else {
            ui.add(eg::Label::new(emphasis(&summary)).truncate())
                .on_hover_text(&summary);
            ui.checkbox(show, "図に許可 VLAN を表示");
        }
        !link.is_trunk() || ids != saved || *show != link.show_trunk_vlans
    }

    pub(super) fn preset_dialog(
        &self,
        ui: &mut Ui,
        p: &mut Preset,
        new: bool,
        first: bool,
        action: &mut Answer,
    ) -> bool {
        let network = p.category == Category::Network;
        let valid = definition_fields(ui, p, first);
        definition_style(ui, p, true, p.category == Category::Network);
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
            ui.label(subtle("線の見本"));
            if network {
                let label = p.network_preview();
                ui.add(eg::Label::new(emphasis(&label)).truncate())
                    .on_hover_text(label);
            }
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
        valid
    }

    pub(super) fn sheet_network_dialog(
        &self,
        ui: &mut Ui,
        usage: &mut library::networks::Usage,
        first: bool,
    ) -> bool {
        ui.label(emphasis(&format!(
            "このシートの {} 件を変更します",
            usage.ids.len()
        )));
        let draft = &mut usage.draft;
        let valid = definition_fields(ui, draft, first);
        if definition_style(ui, draft, false, usage.has_wires) {
            usage.pattern_chosen = true;
            if usage.has_wires {
                draft.style.width.get_or_insert(2);
            }
        }
        ui.separator();
        ui.checkbox(
            &mut usage.register,
            "この文書に登録して、他のシートでも使う",
        );
        valid
            || !usage.register
                && draft
                    .attrs
                    .get("subnet")
                    .is_some_and(|s| !s.trim().is_empty())
    }
}

fn definition_style(ui: &mut Ui, preset: &mut Preset, show_width: bool, allow_thick: bool) -> bool {
    let sample = preset.preview_style();
    ui.horizontal(|ui| {
        ui.add_sized([100., 27.], eg::Label::new("線の色"));
        if let Some(color) =
            forms::color_button(ui, sample.stroke.as_deref().unwrap_or(render::EDGE), false)
        {
            preset.style.stroke = Some(color);
        }
        if show_width {
            ui.add_space(8.);
            ui.label("線幅");
            let mut value = sample.width.unwrap_or(2);
            if ui
                .add(eg::DragValue::new(&mut value).range(1..=16).suffix(" px"))
                .changed()
            {
                preset.style.width = Some(value);
            }
        }
    });
    ui.horizontal(|ui| {
        ui.add_sized([100., 27.], eg::Label::new("線種"));
        line_pattern(ui, &sample, &mut preset.style, allow_thick)
    })
    .inner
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
