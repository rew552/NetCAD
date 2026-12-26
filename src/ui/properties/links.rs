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
                Endpoint::Free { at } => format!("未接続  {}", actions::grid_address(*at)),
                Endpoint::Tap { link, .. } => {
                    let name = sheet
                        .link(*link)
                        .ok()
                        .map(|l| l.name.trim())
                        .filter(|n| !n.is_empty())
                        .unwrap_or("配線");
                    let at = sheet
                        .resolve(e)
                        .map(|(p, _)| format!("  {}", actions::grid_address(p)))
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
            .map(|p| format!("{name} / {}", p.name))
            .unwrap_or_default(),
        // A line has no upper or lower face. Its storage anchor is also
        // used for connections approaching it from the opposite direction.
        Endpoint::Anchor { .. } if owner.is_lan_line() => name,
        Endpoint::Anchor { side, .. } => format!("{name} / {}面", side_name(*side)),
        Endpoint::Free { .. } | Endpoint::Tap { .. } => unreachable!(),
    };
    (parent, text)
}
fn endpoint_menu(
    ui: &mut Ui,
    doc: &Document,
    sheet: &Sheet,
    endpoint: &mut Endpoint,
    other: &Endpoint,
) {
    ui.set_min_width(205.);
    let owner = endpoint
        .owner()
        .and_then(|id| sheet.shape(id).ok())
        .filter(|s| !s.ports.is_empty());
    let mut pick_device = owner.is_none();
    if owner.is_some() {
        // Keep the chosen tab only while this endpoint menu remains open.
        let tab = ui.make_persistent_id("endpoint-tab");
        let frame = ui.ctx().cumulative_frame_nr();
        pick_device = ui
            .data(|m| m.get_temp::<(u64, bool)>(tab))
            .is_some_and(|(last, value)| frame.saturating_sub(last) <= 1 && value);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut pick_device, false, "この機器のポート");
            ui.selectable_value(&mut pick_device, true, "別の機器");
        });
        ui.data_mut(|m| m.insert_temp(tab, (frame, pick_device)));
        ui.separator();
    }
    if !pick_device && let Some(owner) = owner {
        let used = ports::used_ports(sheet, owner.id);
        ui.label(subtle(&owner.name));
        let filter = structure::menu_filter(ui, owner.ports.len(), "ポート名・配置面・空きで検索");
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
                    let label = format!("{}面  {}", side_name(port.side), port.name);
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
    } else if let Some(target) = structure::choose_target(ui, doc, sheet, endpoint.owner())
        && let Ok((p, _)) = sheet.resolve(other)
    {
        *endpoint = target.anchor_towards(p);
    }
    if endpoint.target_id().is_some() {
        ui.separator();
        if menu(ui, "接続を外す", "")
            && let Ok((at, _)) = sheet.resolve(endpoint)
        {
            *endpoint = Endpoint::Free { at };
        }
    }
}

fn wire_summary(ui: &mut Ui, doc: &Document, sheet: &Sheet, edit: &mut Link, attrs: &Attributes) {
    let has = |k| attrs.get(k).is_some_and(|v| !v.trim().is_empty());
    let (vlan, subnet) = (has("vlan"), has("subnet"));
    if edit.relation == Relation::Network
        && edit.trunk.is_empty()
        && !has("speed")
        && !has("medium")
    {
        if !vlan && !subnet {
            return;
        }
        let shared = palette::NetworkLabels::new(sheet).shared(doc, edit);
        let auto = if shared {
            "自動（省略）"
        } else if vlan {
            "自動（VLAN ID）"
        } else {
            "自動（IPセグメント）"
        };
        let mut options = vec![(false, None, auto)];
        if vlan && (subnet || shared) {
            options.push((false, Some(NetworkLabel::Vlan), "VLAN ID"));
        }
        if subnet && (vlan || shared) {
            options.push((false, Some(NetworkLabel::Subnet), "IPセグメント"));
        }
        if vlan && subnet {
            options.push((false, Some(NetworkLabel::Both), "VLAN ID と IPセグメント"));
        }
        options.push((true, None, "表示しない"));
        let selected = options
            .iter()
            .position(|(hidden, choice, _)| {
                *hidden == edit.hide_summary && (*hidden || *choice == edit.network_label)
            })
            .unwrap_or(0);
        ui.horizontal(|ui| {
            ui.label(subtle("線の表示"));
            let compact = ui.available_width() < 164.;
            let label = match options[selected] {
                (false, None, _) if compact && !shared && vlan => "自動（VLAN）",
                (false, None, _) if compact && !shared => "自動（IP）",
                (_, Some(NetworkLabel::Both), _) if compact => "VLAN と IP",
                (_, _, label) => label,
            };
            eg::ComboBox::from_id_salt("wire-summary")
                .width(ui.available_width() - 4.)
                .truncate()
                .selected_text(label)
                .show_ui(ui, |ui| {
                    for (i,(hidden,choice,title)) in options.into_iter().enumerate() {
                        if ui.selectable_label(i == selected, title).clicked() {
                            edit.hide_summary = hidden;
                            edit.network_label = choice;
                        }
                    }
                }).response.on_hover_text("自動では接続先の LAN と同じ情報を省き、直結線は VLAN ID を優先します。凡例と端点の IP は変わりません。");
        });
        return;
    }
    let mut visible = !edit.hide_summary;
    let description = match edit.relation {
        Relation::Physical if edit.trunk.is_empty() && !vlan => "速度・媒体を表示",
        Relation::Storage => "方式と利用先を表示",
        Relation::Network if !has("speed") && !has("medium") => "トランクの VLAN を表示",
        _ => "速度・媒体・VLAN を表示",
    };
    if ui.checkbox(&mut visible, description).changed() {
        edit.hide_summary = !visible;
    }
}

pub(in crate::ui) fn rough_flow(mode: Mode, link: &Link) -> bool {
    mode == Mode::Rough
        && link.relation == Relation::Network
        && link.trunk.is_empty()
        && link.preset.is_none()
        && link.attrs.keys().all(|k| k == "role")
}

// Keep the shortcut in sync across the context menu and inspector.
// Other media can still be configured in the network section.
pub(in crate::ui) fn trunk_shortcut(link: &Link, attributes: &Attributes) -> bool {
    !link.trunk.is_empty()
        || link.relation == Relation::Network
        || attributes.contains_key("vlan")
        || (link.relation == Relation::Physical
            && (attributes
                .get("speed")
                .is_some_and(|v| v.to_ascii_lowercase().ends_with("gbe"))
                || attributes
                    .get("standard")
                    .is_some_and(|v| v.to_ascii_uppercase().contains("BASE-"))
                || PHYS_KEYS
                    .iter()
                    .all(|(k, _)| attributes.get(*k).is_none_or(|v| v.trim().is_empty()))))
}

impl App {
    pub(super) fn link_fields(&mut self, ui: &mut Ui, l: &Link, doc: &Document) {
        let mut edit = l.clone();
        let flow = rough_flow(self.prefs.mode, l);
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
            let mut suggested = false;
            for (which, end) in [("接続元", &mut edit.start), ("接続先", &mut edit.end)] {
                let Endpoint::Free { at } = *end else {
                    continue;
                };
                let mut targets = self.sheet().shapes.iter().filter_map(|s| s.edge_target(at));
                // Keep existing free ends intact until the user explicitly
                // chooses a unique target. Overlaps use the normal menu.
                if let Some(target) = targets.next()
                    && targets.next().is_none()
                {
                    suggested = true;
                    ui.colored_label(AMBER, format!("{which}が未接続です。"));
                    let name = endpoint_label(doc, self.sheet(), &target);
                    if ui.button(format!("{name}に接続")).clicked() {
                        *end = target;
                    }
                }
            }
            if !suggested {
                ui.colored_label(AMBER, "暫定経路です。経由点と障害物を確認してください。");
            }
        }
        for (label, endpoint, other) in [
            ("接続元", &mut edit.start, &l.end),
            ("接続先", &mut edit.end, &l.start),
        ] {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                ui.label(subtle(label));
                let w = (ui.available_width() - 46.).max(60.);
                ui.allocate_ui_with_layout(
                    vec2(w, 24.),
                    eg::Layout::top_down(eg::Align::Min),
                    |ui| {
                        ui.set_width(w);
                        ui.spacing_mut().item_spacing.y = 2.;
                        let (parent, name) = endpoint_parts(doc, self.sheet(), endpoint);
                        if let Some(parent) = parent {
                            ui.label(subtle(&parent));
                        }
                        if let Some(id) = endpoint.target_id() {
                            if ui.link(name).on_hover_text("図で選択").clicked() {
                                AfterEdit::inspect(ui, id, endpoint.port_id(), true);
                            }
                        } else {
                            ui.label(name);
                        }
                    },
                );
                ui.spacing_mut().button_padding = vec2(6., 2.);
                ui.spacing_mut().interact_size.y = 23.;
                structure::choice_menu(ui, "変更", |ui| {
                    endpoint_menu(ui, doc, self.sheet(), endpoint, other);
                })
                .on_hover_text(format!("{label}のポートや機器を変更、または接続を外す"));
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
            forms::attributes(ui, &mut edit.attrs, preset, keys);
            self.wire_presets(ui, doc, &mut edit, preset);
        });
        ui.horizontal(|ui| {
            ui.label(subtle("経路"));
            ui.spacing_mut().item_spacing.x = 3.;
            for (mode, mark, label) in [
                (PathMode::Orthogonal, Mark::Connect, "カギ線"),
                (PathMode::Straight, Mark::Direct, "直線"),
            ] {
                if button(ui, mark, label, "", mode == l.mode).clicked() && mode != l.mode {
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
        let attributes = doc.attributes(edit.preset, &edit.attrs);
        wire_summary(ui, doc, self.sheet(), &mut edit, &attributes);
        if edit.relation == Relation::Network {
            group(ui, "論理IF・IPアドレス", false, |ui| {
                for (side, end, [interface, ip]) in [
                    ("接続元", &l.start, Link::START_FIELDS),
                    ("接続先", &l.end, Link::END_FIELDS),
                ] {
                    ui.push_id(side, |ui| {
                        let name = endpoint_label(doc, self.sheet(), end);
                        ui.add(eg::Label::new(emphasis(&format!("{side}　{name}"))).truncate())
                            .on_hover_text(name);
                        forms::attributes(
                            ui,
                            &mut edit.attrs,
                            None,
                            &[(interface, "IF 名"), (ip, "IP")],
                        );
                    });
                }
            });
        }
        let show_trunk = trunk_shortcut(&edit, &attributes);
        if show_trunk {
            self.trunk_button(ui, l);
        }
        ui.add_space(2.);
        ui.label(subtle("配線名"));
        if let Some(name) = forms::field(ui, "", &edit.name, edit.name.contains('\n')) {
            edit.name = name;
        }
        if edit.relation != Relation::Network {
            group(ui, "ネットワーク", false, |ui| {
                forms::attributes(ui, &mut edit.attrs, preset, NET_KEYS);
                if !show_trunk {
                    self.trunk_button(ui, l);
                }
            });
        }
        if edit.relation != Relation::Physical {
            group(ui, "物理配線", false, |ui| {
                forms::attributes(ui, &mut edit.attrs, preset, PHYS_KEYS);
            });
        }
        group(ui, "線の詳細", false, |ui| {
            if !flow && !l.arrow {
                ui.checkbox(&mut edit.arrow, "終点に矢印");
            }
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
        group(
            ui,
            "備考と凡例の説明",
            l.show_details || l.attrs.contains_key("notes"),
            |ui| {
                forms::attributes(
                    ui,
                    &mut edit.attrs,
                    None,
                    &[("notes", "備考"), ("role", "凡例の説明")],
                );
                ui.checkbox(&mut edit.show_details, "備考などの詳細も表示");
            },
        );
        if edit != *l {
            self.exec(Command::UpdateLink { link: edit });
        }
    }
    fn wire_presets(
        &mut self,
        ui: &mut Ui,
        doc: &Document,
        wire: &mut Link,
        preset: Option<&Preset>,
    ) {
        let primary = match wire.relation {
            Relation::Network => Category::Network,
            Relation::Physical => Category::Physical,
            Relation::Storage => Category::Format,
        };
        // The fields already show the effective values. Keep the template
        // name in the menu, distinct from an individual wire's overrides.
        let title = preset.map_or_else(
            || "定義を適用…".to_owned(),
            |p| {
                let name = doc.preset_title(p);
                if p.title_overridden(&wire.attrs)
                    || ["network", "speed"]
                        .iter()
                        .any(|key| palette::network_value(Some(p), &wire.attrs, key) == Some(&name))
                {
                    "定義を変更…".to_owned()
                } else {
                    name
                }
            },
        );
        eg::ComboBox::from_id_salt("wire-preset")
            .width(ui.available_width() - 4.)
            .height(290.)
            .close_behavior(eg::PopupCloseBehavior::CloseOnClickOutside)
            .truncate()
            .selected_text(title)
            .show_ui(ui, |ui| {
                ui.set_min_width(188.);
                if let Some(preset) = preset
                    && let keys = definition_keys(preset.category)
                    && keys.iter().any(|(key, _)| wire.attrs.contains_key(*key))
                {
                    if ui.button("定義の値に戻す").clicked() {
                        for &(key, _) in keys {
                            wire.attrs.remove(key);
                        }
                        ui.close();
                    }
                    ui.separator();
                }
                let mut list = |ui: &mut Ui, category: Category| {
                    for p in doc
                        .presets
                        .iter()
                        .filter(|p| p.category == category && !p.hidden)
                    {
                        let selected = wire.preset == Some(p.id);
                        if ui.selectable_label(selected, doc.preset_title(p)).clicked() {
                            ui.close();
                            if !selected {
                                self.repeat(Repeatable::Preset(p.id));
                            }
                        }
                    }
                };
                list(ui, primary);
                for category in [Category::Network, Category::Physical, Category::Format] {
                    if category != primary
                        && doc
                            .presets
                            .iter()
                            .any(|p| p.category == category && !p.hidden)
                    {
                        eg::CollapsingHeader::new(super::super::library::category_name(category))
                            .show_unindented(ui, |ui| list(ui, category));
                    }
                }
            })
            .response
            .on_hover_text(preset.map_or_else(
                || "選択した配線に定義を適用".to_owned(),
                |p| format!("適用中の定義　{}", doc.preset_title(p)),
            ));
    }
    fn trunk_button(&mut self, ui: &mut Ui, l: &Link) {
        ui.horizontal(|ui| {
            if ui.button("トランクを設定…").clicked() {
                self.modal(Dialog::Trunk(l.id, l.trunk.clone()));
            }
            if !l.trunk.is_empty() {
                ui.label(subtle(&format!("{} 件", l.trunk.len())));
            }
        });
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
