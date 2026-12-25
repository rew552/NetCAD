use super::*;
pub(in crate::ui) fn endpoint_label(doc: &Document, sheet: &Sheet, e: &Endpoint) -> String {
    let (parent, name) = endpoint_parts(doc, sheet, e);
    if let Some(p) = parent {
        format!("{p} / {name}")
    } else {
        name
    }
}

fn endpoint_parts(doc: &Document, sheet: &Sheet, e: &Endpoint) -> (Option<String>, String) {
    let Some(owner) = e.owner().and_then(|id| sheet.shape(id).ok()) else {
        return (
            None,
            match e {
                Endpoint::Free { at } => format!("自由端  ({}, {})", at.x, at.y),
                Endpoint::Tap { link, .. } => {
                    let name = sheet
                        .link(*link)
                        .ok()
                        .map(|l| l.name.trim())
                        .filter(|n| !n.is_empty())
                        .unwrap_or("配線");
                    let at = sheet
                        .resolve(e)
                        .map(|(p, _)| format!(" ({}, {})", p.x, p.y))
                        .unwrap_or_default();
                    format!("{name}の途中{at}")
                }
                _ => String::new(),
            },
        );
    };
    let parent = owner
        .parent
        .and_then(|id| sheet.shape(id).ok())
        .map(|s| structure::path_name(doc, sheet, s));
    let name = structure::display_name(doc, owner);
    let text = match e {
        Endpoint::Port { port, .. } => owner
            .port(*port)
            .map(|p| format!("{name}  /  {}", p.name))
            .unwrap_or_default(),
        Endpoint::Anchor { side, .. } => format!("{name}  /  {}面", side_name(*side)),
        Endpoint::Free { .. } | Endpoint::Tap { .. } => unreachable!(),
    };
    (parent, text)
}
impl App {
    pub(super) fn link_fields(&mut self, ui: &mut Ui, l: &Link, doc: &Document) {
        let mut edit = l.clone();
        let flow = self.prefs.mode == Mode::Rough
            && l.relation == Relation::Network
            && l.trunk.is_empty()
            && l.preset.is_none()
            && l.attrs.keys().all(|k| k == "role");
        if flow || l.arrow {
            ui.horizontal(|ui| {
                ui.checkbox(&mut edit.arrow, "終点に矢印");
                if ui.button("向きを反転").clicked() {
                    std::mem::swap(&mut edit.start, &mut edit.end);
                    edit.route.via.reverse();
                    edit.route.points.reverse();
                }
            });
        }
        if flow {
            ui.label(subtle("線のラベル"));
            if let Some(name) = forms::field(ui, "", &edit.name, edit.name.contains('\n')) {
                edit.name = name;
            }
        }
        for group in doc.sheets[self.index()]
            .shapes
            .iter()
            .filter(|s| s.members.contains(&l.id))
        {
            ui.horizontal(|ui| {
                ui.label(subtle("所属"));
                if ui
                    .link(&group.name)
                    .on_hover_text("所属リンクを編集")
                    .clicked()
                {
                    AfterEdit::inspect(ui, group.id, None, false);
                }
            });
        }
        if l.route.unresolved {
            ui.colored_label(AMBER, "暫定経路です。経由点と障害物を確認してください。");
        }
        for (label, endpoint, other) in [
            ("接続元", &mut edit.start, &l.end),
            ("接続先", &mut edit.end, &l.start),
        ] {
            ui.horizontal_top(|ui| {
                ui.label(subtle(label));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.;
                    let (parent, name) = endpoint_parts(doc, self.sheet(), endpoint);
                    if let Some(parent) = parent {
                        ui.label(subtle(&parent));
                    }
                    if let Some(id) = endpoint.target_id() {
                        if ui.link(name).on_hover_text("接続先を選択").clicked() {
                            AfterEdit::inspect(ui, id, endpoint.port_id(), true);
                        }
                    } else {
                        ui.label(name);
                    }
                });
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().button_padding = vec2(6., 2.);
                ui.spacing_mut().interact_size.y = 24.;
                if ui.available_width() > 223. {
                    ui.add_space(36.);
                }
                if let Some(owner) = endpoint.owner().and_then(|id| self.sheet().shape(id).ok())
                    && !owner.ports.is_empty()
                {
                    structure::choice_menu(ui, "ポート変更", |ui| {
                        let used = ports::used_ports(self.sheet(), owner.id);
                        ui.label(subtle(&owner.name));
                        let filter = structure::menu_filter(
                            ui,
                            owner.ports.len(),
                            "ポート名・配置面・空きで検索",
                        );
                        eg::ScrollArea::vertical()
                            .id_salt(&filter)
                            .max_height(290.)
                            .show(ui, |ui| {
                                let mut any = false;
                                for port in &owner.ports {
                                    let same = Some(port.id) == endpoint.port_id();
                                    let status = if same {
                                        "選択中"
                                    } else if used.contains(&port.id) {
                                        "使用中"
                                    } else {
                                        "空き"
                                    };
                                    let label =
                                        format!("{}面  {}", side_name(port.side), port.name);
                                    if !filter.is_empty() {
                                        let text = format!("{label} {status}").to_lowercase();
                                        if !filter.split_whitespace().all(|q| text.contains(q)) {
                                            continue;
                                        }
                                    }
                                    any = true;
                                    if menu(ui, &label, status) {
                                        *endpoint = Endpoint::Port {
                                            shape: owner.id,
                                            port: port.id,
                                        };
                                    }
                                }
                                if !any {
                                    ui.label(subtle("一致するポートがありません"));
                                }
                            });
                    });
                }
                structure::choice_menu(ui, "接続先変更", |ui| {
                    let sheet = self.sheet();
                    if endpoint.target_id().is_some() {
                        if menu(ui, "接続を外す", "")
                            && let Ok((at, _)) = sheet.resolve(endpoint)
                        {
                            *endpoint = Endpoint::Free { at };
                        }
                        ui.separator();
                    }
                    if let Some(target) = structure::choose_target(ui, doc, sheet, endpoint.owner())
                        && let Ok((p, _)) = sheet.resolve(other)
                    {
                        *endpoint = target.anchor_towards(p);
                    }
                })
                .on_hover_text("機器や共有先を変更。特定のポートは「ポート変更」で選択");
            });
        }
        if flow {
            if ui.button("経路を自動調整").clicked() {
                edit.route.via.clear();
                edit.mode = PathMode::Orthogonal;
            }
            if edit != *l {
                self.exec(Command::UpdateLink { link: edit });
            }
            return;
        }
        let preset = l.preset.and_then(|id| doc.preset(id).ok());
        let (label, keys) = match edit.relation {
            Relation::Physical => ("速度・媒体", PHYS_KEYS),
            Relation::Network => ("ネットワーク", NET_KEYS),
            Relation::Storage => (
                "方式・利用先",
                &[("protocol", "方式"), ("path", "パス"), ("lun", "LUN")][..],
            ),
        };
        group(ui, label, true, |ui| {
            let title = preset.map_or_else(|| "定義を適用…".to_owned(), |p| doc.preset_title(p));
            eg::ComboBox::from_id_salt("wire-preset")
                .width(ui.available_width() - 4.)
                .truncate()
                .selected_text(&title)
                .show_ui(ui, |ui| {
                    for cat in [Category::Physical, Category::Network, Category::Format] {
                        ui.label(subtle(super::super::library::category_name(cat)));
                        for p in doc
                            .presets
                            .iter()
                            .filter(|p| p.category == cat && !p.hidden)
                        {
                            if ui
                                .selectable_label(l.preset == Some(p.id), doc.preset_title(p))
                                .clicked()
                                && l.preset != Some(p.id)
                            {
                                self.repeat(Repeatable::Preset(p.id));
                            }
                        }
                    }
                })
                .response
                .on_hover_text(title);
            forms::attributes(ui, &mut edit.attrs, preset, keys);
            if edit.relation == Relation::Network {
                let attrs = doc.attributes(edit.preset, &edit.attrs);
                let text = doc.network_labels(edit.preset, &attrs).join("  ");
                if !text.is_empty() {
                    ui.label(emphasis(&text));
                }
                ui.label(subtle("変更はこの線だけに反映されます。"));
            }
        });
        ui.horizontal(|ui| {
            ui.label(subtle("経路"));
            for (mode, label) in [(PathMode::Orthogonal, "直交"), (PathMode::Straight, "直線")]
            {
                if toggle(ui, label, mode == l.mode, 67.) && mode != l.mode {
                    AfterEdit::apply(
                        ui,
                        Command::SetPath {
                            id: l.id,
                            mode,
                            via: vec![],
                        },
                    );
                }
            }
        });
        let mut visible = !edit.hide_summary;
        let description = match edit.relation {
            Relation::Physical if l.trunk.is_empty() && !edit.attrs.contains_key("vlan") => {
                "速度・媒体を表示"
            }
            Relation::Storage => "方式と利用先を表示",
            Relation::Network if !edit.attrs.contains_key("speed") => "VLAN・系統を表示",
            _ => "速度・媒体・VLAN を表示",
        };
        if ui.checkbox(&mut visible, description).changed() {
            edit.hide_summary = !visible;
        }
        ui.horizontal(|ui| {
            if ui.button("トランクを設定…").clicked() {
                self.modal(Dialog::Trunk(l.id, l.trunk.clone()));
            }
            if !l.trunk.is_empty() {
                ui.label(subtle(&format!("{} 件", l.trunk.len())));
            }
        });
        if preset.is_some()
            && keys.iter().any(|(k, _)| edit.attrs.contains_key(*k))
            && ui.link("定義の値に戻す").clicked()
        {
            for &(key, _) in keys {
                edit.attrs.remove(key);
            }
        }
        ui.add_space(2.);
        ui.label(subtle("配線名"));
        if let Some(name) = forms::field(ui, "", &edit.name, edit.name.contains('\n')) {
            edit.name = name;
        }
        if edit.relation != Relation::Network {
            group(ui, "ネットワーク", false, |ui| {
                forms::attributes(ui, &mut edit.attrs, preset, NET_KEYS);
            });
        }
        if edit.relation != Relation::Physical {
            group(ui, "物理配線", false, |ui| {
                forms::attributes(ui, &mut edit.attrs, preset, PHYS_KEYS);
            });
        }
        group(ui, "経路と定義", false, |ui| {
            if !flow && !l.arrow {
                ui.checkbox(&mut edit.arrow, "終点に矢印");
            }
            forms::attributes(ui, &mut edit.attrs, None, &[("role", "凡例の説明")]);
            if ui.button("自動配線に戻す").clicked() {
                AfterEdit::apply(
                    ui,
                    Command::SetPath {
                        id: l.id,
                        mode: PathMode::Orthogonal,
                        via: vec![],
                    },
                );
            }
            if edit.style != Style::default() && ui.link("線の書式を定義に戻す").clicked()
            {
                edit.style = Style::default();
            }
        });
        forms::attributes(ui, &mut edit.attrs, None, &[("notes", "備考")]);
        ui.checkbox(&mut edit.show_details, "備考などの詳細も表示");
        if edit != *l {
            self.exec(Command::UpdateLink { link: edit });
        }
    }
    pub(super) fn members(&mut self, ui: &mut Ui, s: &mut Shape) {
        let mut remove = false;
        let count = self
            .scene()
            .items
            .iter()
            .find(|i| i.id == s.id)
            .map_or(0, |i| i.bundle_frames().count());
        group(ui, "所属リンク", true, |ui| {
            if s.manual_bundle {
                ui.horizontal(|ui| {
                    ui.label("位置を固定");
                    if ui.button("自動配置に戻す").clicked() {
                        s.manual_bundle = false;
                    }
                });
            } else {
                ui.label(subtle(if count > 1 {
                    "各リンクに表示"
                } else {
                    "並走部分を囲む"
                }));
            }
            let sheet = self.sheet();
            if ui
                .button(format!("{} を解除", shape_name(s)))
                .on_hover_text("配線を残してグループを解除")
                .clicked()
            {
                remove = true;
            }
            ui.separator();
            let mut links: Vec<_> = sheet.links.iter().collect();
            links.sort_by_key(|l| !s.members.contains(&l.id));
            for l in links {
                ui.push_id(l.id, |ui| {
                    let mut on = s.members.contains(&l.id);
                    let ends = format!(
                        "{}  ―  {}",
                        endpoint_label(self.edit().doc(), sheet, &l.start),
                        endpoint_label(self.edit().doc(), sheet, &l.end)
                    );
                    let text = if l.name.is_empty() {
                        ends
                    } else {
                        format!("{}\n{ends}", l.name)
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
                    ui.label(endpoint_label(self.edit().doc(), self.sheet(), &leg.end));
                    if leg.end.target_id().is_some()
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
