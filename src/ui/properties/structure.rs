use super::*;

pub(in crate::ui) fn display_name(doc: &Document, s: &Shape) -> String {
    if s.logical_role == Some(LogicalRole::Interface) && s.show_details {
        let label = s.central_label(s.preset.and_then(|id| doc.preset(id).ok()));
        if !label.is_empty() {
            return label.replace('\n', "  ");
        }
    }
    if s.kind == Kind::Segment && (s.name.is_empty() || s.show_details) {
        let label = s.segment_label(s.preset.and_then(|id| doc.preset(id).ok()));
        if !label.is_empty() {
            return label;
        }
    }
    if s.name.is_empty() {
        shape_name(s).into()
    } else {
        s.name.clone()
    }
}

pub(in crate::ui) fn path_name(doc: &Document, sheet: &Sheet, shape: &Shape) -> String {
    let mut names = vec![];
    let mut node = Some(shape);
    while let Some(s) = node {
        names.push(display_name(doc, s));
        node = s.parent.and_then(|id| sheet.shape(id).ok());
    }
    names.reverse();
    names.join(" / ")
}

pub(super) fn choice_menu(
    ui: &mut Ui,
    title: impl Into<eg::RichText>,
    content: impl FnOnce(&mut Ui),
) -> eg::Response {
    use eg::containers::menu::{MenuButton, MenuConfig};
    MenuButton::new(title.into())
        .config(MenuConfig::default().close_behavior(eg::PopupCloseBehavior::CloseOnClickOutside))
        .ui(ui, content)
        .0
}

// A long port list or a large sheet should not require scrolling through
// every candidate. Keep the filter local to a single opening of the menu.
pub(in crate::ui) fn menu_filter(ui: &mut Ui, count: usize, hint: &str) -> String {
    if count <= 8 {
        return String::new();
    }
    let id = ui.make_persistent_id(("menu-filter", hint));
    let frame = ui.ctx().cumulative_frame_nr();
    let mut query = ui
        .data(|data| data.get_temp::<(u64, String)>(id))
        .filter(|(last, _)| frame.saturating_sub(*last) <= 1)
        .map(|(_, text)| text)
        .unwrap_or_default();
    ui.add(
        eg::TextEdit::singleline(&mut query)
            .hint_text(hint)
            .desired_width(225.),
    );
    let filter = query.trim().to_lowercase();
    ui.data_mut(|data| data.insert_temp(id, (frame, query)));
    filter
}

pub(super) fn choose_target<'a>(
    ui: &mut Ui,
    doc: &Document,
    sheet: &'a Sheet,
    except: Option<Id>,
) -> Option<&'a Shape> {
    let filter = menu_filter(ui, sheet.shapes.len(), "機器名・所属・IP で検索");
    let mut result = None;
    eg::ScrollArea::vertical()
        .id_salt(&filter)
        .max_height(300.)
        .show(ui, |ui| {
            let mut any = false;
            for shape in &sheet.shapes {
                if Some(shape.id) != except
                    && shape.kind.connectable()
                    && let Some(name) = matching_item(doc, sheet, shape, &filter)
                {
                    any = true;
                    if menu(ui, &name, "") {
                        result = Some(shape);
                    }
                }
            }
            if !any {
                ui.label(subtle(if filter.is_empty() {
                    "接続先を図面に配置してください"
                } else {
                    "一致する接続先がありません"
                }));
            }
        });
    result
}

fn matching_item(doc: &Document, sheet: &Sheet, shape: &Shape, query: &str) -> Option<String> {
    let name = item_name(doc, sheet, shape);
    if query.is_empty() {
        return Some(name);
    }
    let ip = shape.attrs.get("ip").map(String::as_str).unwrap_or("");
    let text = format!("{name} {ip}").to_lowercase();
    query
        .split_whitespace()
        .all(|q| text.contains(q))
        .then_some(name)
}

fn item_name(doc: &Document, sheet: &Sheet, shape: &Shape) -> String {
    format!(
        "{}    ·    {}",
        path_name(doc, sheet, shape),
        cell_name(shape.bounds.origin())
    )
}

fn target_name(doc: &Document, target: &Shape) -> String {
    if target.kind == Kind::Segment {
        return display_name(doc, target);
    }
    let attrs = doc.attributes(target.preset, &target.attrs);
    if let Some(vlan) = attrs.get("vlan").filter(|v| !v.is_empty()) {
        format!("{}  /  VLAN {}", target.name, vlan)
    } else {
        target.name.clone()
    }
}

fn target_choices(ui: &mut Ui, doc: &Document, sheet: &Sheet, candidates: &[&Shape]) -> Option<Id> {
    let mut next = None;
    let filter = menu_filter(ui, candidates.len(), "名前・VLAN・所属で検索");
    eg::ScrollArea::vertical()
        .id_salt(&filter)
        .max_height(225.)
        .show(ui, |ui| {
            for &item in candidates {
                let name = target_name(doc, item);
                let path = item_name(doc, sheet, item);
                let haystack = format!("{name} {path}").to_lowercase();
                if !filter.split_whitespace().all(|s| haystack.contains(s)) {
                    continue;
                }
                ui.push_id(item.id, |ui| {
                    if let Some(parent) = item.parent.and_then(|id| sheet.shape(id).ok()) {
                        ui.label(subtle(&format!(
                            "{}　·　{}",
                            path_name(doc, sheet, parent),
                            cell_name(item.bounds.origin())
                        )));
                    }
                    if ui
                        .add_enabled(!item.locked, eg::Button::new(name))
                        .on_hover_text(&path)
                        .on_disabled_hover_text("ロックされています")
                        .clicked()
                    {
                        next = Some(item.id);
                        ui.close();
                    }
                });
            }
        });
    next
}

impl App {
    fn connection_actions(
        &mut self,
        ui: &mut Ui,
        sheet: &Sheet,
        s: &Shape,
        part: &parts::Part,
        all: &parts::Library,
    ) {
        for addition in part.additions.iter().filter_map(|id| all.get(*id)) {
            let Some(hint) = &addition.connection else {
                continue;
            };
            ui.push_id(addition.id(), |ui| {
                choice_menu(
                    ui,
                    eg::RichText::new(&hint.action)
                        .font(bold(13.))
                        .color(ACCENT),
                    |ui| {
                        ui.set_width(285.);
                        ui.label(emphasis(addition.name()));
                        catalog::preview(ui, addition, 92.);
                        let targets = hint.candidates(sheet, s.id);
                        if !targets.is_empty() {
                            ui.label(subtle("接続先を選択"));
                            if let Some(target) =
                                target_choices(ui, self.edit().doc(), sheet, &targets)
                            {
                                self.place_with_target(
                                    addition.id(),
                                    Point::default(),
                                    Some(s.id),
                                    Some(target),
                                );
                            }
                        }
                        ui.separator();
                        if menu(ui, "未接続で追加", "") {
                            self.place_part(addition.id(), Point::default(), Some(s.id));
                        }
                    },
                );
            });
        }
        let (Some(parent), Some(hint)) = (s.parent, part.connection.as_ref()) else {
            return;
        };
        let Some(source_part) = part.drawing.shape(hint.source).ok().and_then(|s| s.part) else {
            return;
        };
        let targets = hint.candidates(sheet, parent);
        if targets.is_empty() {
            return;
        }
        for nic in sheet.children(s.id).filter(|n| n.part == Some(source_part)) {
            let mut wires = sheet.links.iter().filter(|l| {
                l.relation == hint.relation
                    && (l.start.owner() == Some(nic.id) || l.end.owner() == Some(nic.id))
            });
            let wire = wires.next();
            if wires.next().is_some() {
                continue;
            }
            let forward = wire.is_none_or(|l| l.start.owner() == Some(nic.id));
            let end = wire.map(|l| if forward { &l.end } else { &l.start });
            let existing = end
                .and_then(Endpoint::owner)
                .and_then(|id| sheet.shape(id).ok());
            let name = match (existing, end) {
                (Some(s), _) => target_name(self.edit().doc(), s),
                (_, Some(endpoint)) => {
                    super::links::endpoint_label(self.edit().doc(), sheet, endpoint)
                }
                _ => "未接続".into(),
            };
            ui.label(subtle(&format!("{} の接続先", nic.name)));
            ui.add_enabled_ui(!nic.locked && !wire.is_some_and(|l| l.locked), |ui| {
                let menu = eg::ComboBox::from_id_salt(("adapter", nic.id))
                    .width(ui.available_width() - 4.)
                    .selected_text(name)
                    .show_ui(ui, |ui| {
                        ui.set_width(285.);
                        target_choices(ui, self.edit().doc(), sheet, &targets)
                    });
                if let Some(target) = menu.inner.flatten()
                    && existing.is_none_or(|s| s.id != target)
                    && let Ok(next) = sheet.shape(target)
                {
                    let mut link = wire.cloned().unwrap_or_else(|| {
                        hint.link(
                            nic.anchor_towards(next.bounds.center()),
                            next.anchor_towards(nic.bounds.center()),
                        )
                    });
                    link.relation = hint.relation;
                    let end = next.anchor_towards(nic.bounds.center());
                    if forward {
                        link.end = end;
                    } else {
                        link.start = end;
                    }
                    self.exec(if wire.is_some() {
                        Command::UpdateLink { link }
                    } else {
                        Command::AddLink { link }
                    });
                }
            });
        }
    }
    pub(super) fn ancestry(&mut self, ui: &mut Ui, sheet: &Sheet, s: &Shape) {
        if let Some(p) = s.parent.and_then(|id| sheet.shape(id).ok()) {
            ui.horizontal_wrapped(|ui| {
                ui.label(subtle("所属"));
                if ui
                    .link(path_name(self.edit().doc(), sheet, p))
                    .on_hover_text("所属先を選択")
                    .clicked()
                {
                    AfterEdit::inspect(ui, p.id, None, true);
                }
                if ui
                    .small_button("外す")
                    .on_hover_text("位置を保って独立した部品にします")
                    .clicked()
                {
                    AfterEdit::apply(
                        ui,
                        Command::SetParent {
                            id: s.id,
                            parent: None,
                        },
                    );
                }
            });
        }
    }

    fn find_part(&mut self, parent: Id) {
        self.modal(Dialog::Library(LibraryAction::Insert {
            parent,
            chosen: None,
            query: String::new(),
            show_all: false,
        }));
    }

    pub(super) fn attach_from_sheet(&self, ui: &mut Ui, s: &Shape, sheet: &Sheet) {
        let mut ancestors = vec![s.id];
        let mut parent = s.parent;
        while let Some(id) = parent {
            ancestors.push(id);
            parent = sheet.shape(id).ok().and_then(|a| a.parent);
        }
        let mut candidates: Vec<_> = sheet
            .shapes
            .iter()
            .filter(|child| {
                child.kind == Kind::Device
                    && !child.locked
                    && child.parent != Some(s.id)
                    && !ancestors.contains(&child.id)
            })
            .collect();
        if candidates.is_empty() {
            return;
        }
        choice_menu(ui, "図面の部品を取り付ける", |ui| {
            if let Some(part) = s.part.and_then(|id| self.catalog.all.get(id)) {
                candidates.sort_by_key(|child| {
                    !child.part.is_some_and(|id| part.additions.contains(&id))
                });
            }
            let filter = menu_filter(ui, candidates.len(), "機器名・所属・IP で検索");
            eg::ScrollArea::vertical()
                .id_salt(&filter)
                .max_height(290.)
                .show(ui, |ui| {
                    let mut any = false;
                    for child in candidates {
                        if let Some(name) = matching_item(self.edit().doc(), sheet, child, &filter)
                        {
                            any = true;
                            if menu(ui, &name, "") {
                                AfterEdit::apply(
                                    ui,
                                    Command::SetParent {
                                        id: child.id,
                                        parent: Some(s.id),
                                    },
                                );
                            }
                        }
                    }
                    if !any {
                        ui.label(subtle("一致する部品がありません"));
                    }
                });
        })
        .on_hover_text("配置済みの機器を、この機器の中に移します");
    }

    pub(super) fn vrf_actions(&mut self, ui: &mut Ui, s: &Shape) {
        let catalog = self.catalog.all.clone();
        let source = s.part.and_then(|id| catalog.get(id));
        if let Some([id]) = source.map(|p| p.additions.as_slice())
            && let Some(part) = catalog.get(*id)
            && let [interface] = part.drawing.shapes.as_slice()
            && interface.logical_role == Some(LogicalRole::Interface)
        {
            let label = format!("{} を追加", interface.name);
            if ui
                .button(eg::RichText::new(label).strong().color(ACCENT))
                .clicked()
            {
                self.place_part(*id, Point::default(), Some(s.id));
            }
        } else if ui.button("部品を追加").clicked() {
            self.find_part(s.id);
        }
    }

    // An interface can move between VRFs on its own device without
    // re-drawing either the component or the links that terminate on it.
    pub(super) fn vrf_membership(&self, ui: &mut Ui, sheet: &Sheet, s: &Shape) {
        let current = s
            .parent
            .and_then(|id| sheet.shape(id).ok())
            .filter(|p| p.logical_role == Some(LogicalRole::Vrf));
        let owner = match current {
            Some(vrf) => vrf.parent,
            None => s.parent,
        };
        let choices = sheet
            .shapes
            .iter()
            .filter(|p| p.logical_role == Some(LogicalRole::Vrf) && p.parent == owner && !p.locked)
            .collect::<Vec<_>>();
        if choices.is_empty() && current.is_none() {
            return;
        }
        ui.horizontal(|ui| {
            ui.add_sized(
                [56., 24.],
                eg::Label::new(subtle("VRF")).halign(eg::Align::Min),
            );
            let none = if owner.is_some() {
                "なし（機器直下）"
            } else {
                "なし"
            };
            let mut target = s.parent;
            eg::ComboBox::from_id_salt("interface-vrf")
                .selected_text(current.map_or(none, |p| &p.name))
                .width(ui.available_width())
                .truncate()
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut target, owner, none);
                    for vrf in choices {
                        ui.selectable_value(&mut target, Some(vrf.id), &vrf.name)
                            .on_hover_text(cell_name(vrf.bounds.origin()));
                    }
                });
            if target != s.parent {
                AfterEdit::apply(
                    ui,
                    Command::SetParent {
                        id: s.id,
                        parent: target,
                    },
                );
            }
        });
    }

    pub(super) fn device_actions(&mut self, ui: &mut Ui, s: &Shape, sheet: &Sheet) {
        let all = self.catalog.all.clone();
        let definition = s.part.and_then(|id| all.get(id));
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding.x = 6.;
            let add = eg::RichText::new("部品を追加").color(ACCENT).strong();
            if let Some(part) = definition.filter(|p| !p.additions.is_empty()) {
                choice_menu(ui, add, |ui| {
                    ui.set_min_width(195.);
                    ui.label(subtle(&format!("追加先　{}", s.name)));
                    for id in &part.additions {
                        if let Some(candidate) = all.get(*id) {
                            let source = if self.catalog.custom(*id) {
                                self.catalog.source(candidate)
                            } else if let [shape] = candidate.drawing.shapes.as_slice()
                                && shape.ports.len() > 1
                                && !candidate.name().contains("ポート")
                            {
                                format!("{} ポート", shape.ports.len())
                            } else {
                                String::new()
                            };
                            if ui
                                .add(eg::Button::new(candidate.name()).right_text(subtle(&source)))
                                .on_hover_ui(|ui| {
                                    ui.set_width(238.);
                                    catalog::preview(ui, candidate, 150.);
                                })
                                .clicked()
                            {
                                ui.close();
                                self.place_part(*id, Point::default(), Some(s.id));
                            }
                        }
                    }
                    ui.separator();
                    if menu(ui, "ほかの部品を探す…", "") {
                        self.find_part(s.id);
                    }
                })
                .on_hover_text(format!("「{}」に部品を追加", s.name));
            } else if ui.button(add).clicked() {
                self.find_part(s.id);
            }
            if ui.button("ポートを追加").clicked() {
                self.modal(Dialog::Ports(s.id, vec![PortRow::default()]));
            }
            if !sheet
                .shapes
                .iter()
                .any(|other| other.id != s.id && other.kind.connectable())
            {
                return;
            }
            choice_menu(
                ui,
                eg::RichText::new("接続する").color(ACCENT).strong(),
                |ui| {
                    ui.label(subtle(&format!("接続元　{}", s.name)));
                    for relation in [Relation::Network, Relation::Storage, Relation::Physical] {
                        ui.menu_button(relation.title(), |ui| {
                            if let Some(other) =
                                choose_target(ui, self.edit().doc(), sheet, Some(s.id))
                            {
                                self.connect_as(
                                    s.anchor_towards(other.bounds.center()),
                                    other.anchor_towards(s.bounds.center()),
                                    PathMode::Orthogonal,
                                    relation,
                                );
                            }
                        });
                    }
                },
            );
        });
        if let Some(part) = definition {
            self.connection_actions(ui, sheet, s, part, &all);
        }
    }
    pub(super) fn device_contents(&mut self, ui: &mut Ui, s: &Shape, sheet: &Sheet) {
        let children: Vec<_> = sheet.children(s.id).collect();
        if !children.is_empty() {
            ui.label(emphasis(&format!("内部部品  {}", children.len())));
            eg::ScrollArea::vertical()
                .id_salt("children")
                .max_height(128.)
                .show(ui, |ui| {
                    for child in children {
                        ui.horizontal(|ui| {
                            let text = display_name(self.edit().doc(), child);
                            let button = eg::Button::new(eg::RichText::new(text).color(ACCENT))
                                .frame_when_inactive(false)
                                .right_text(subtle(&cell_name(child.bounds.origin())))
                                .truncate();
                            if ui
                                .add_sized([ui.available_width(), 25.], button)
                                .on_hover_text(item_name(self.edit().doc(), sheet, child))
                                .clicked()
                            {
                                AfterEdit::inspect(ui, child.id, None, true);
                            }
                        });
                    }
                });
        }
        self.connection_list(ui, sheet, s.id, None);
    }
    pub(super) fn connection_list(&mut self, ui: &mut Ui, sheet: &Sheet, id: Id, port: Option<Id>) {
        let matches =
            |e: &Endpoint| e.owner() == Some(id) && port.is_none_or(|k| e.port_id() == Some(k));
        let mut rows = vec![];
        for link in &sheet.links {
            let end = if matches(&link.start) {
                &link.end
            } else if matches(&link.end) {
                &link.start
            } else {
                continue;
            };
            let (badge, color) = match link.relation {
                Relation::Physical => ("配線", MUTED),
                Relation::Network => ("論理", BLUE),
                Relation::Storage => ("利用", Color::from_rgb(126, 65, 174)),
            };
            let target = if link.relation != Relation::Physical
                && let Endpoint::Anchor { shape, .. } = end
                && let Ok(s) = sheet.shape(*shape)
            {
                path_name(self.edit().doc(), sheet, s)
            } else {
                links::endpoint_label(self.edit().doc(), sheet, end)
            };
            let name = if link.name.trim().is_empty() {
                target
            } else {
                format!("{}　{target}", link.name)
            };
            rows.push((link.id, badge, color, name));
        }
        for cable in &sheet.breakouts {
            if matches(&cable.input.end) {
                let first = links::endpoint_label(self.edit().doc(), sheet, &cable.outputs[0].end);
                rows.push((
                    cable.id,
                    "分岐",
                    MUTED,
                    format!("{first} ほか {} 本", cable.outputs.len() - 1),
                ));
            } else if cable.outputs.iter().any(|leg| matches(&leg.end)) {
                rows.push((
                    cable.id,
                    "分岐",
                    MUTED,
                    links::endpoint_label(self.edit().doc(), sheet, &cable.input.end),
                ));
            }
        }
        if rows.is_empty() {
            if port.is_some() {
                ui.label(subtle("未接続"));
            }
            return;
        }
        if port.is_none() {
            ui.label(emphasis("接続先"));
        }
        eg::ScrollArea::vertical()
            .id_salt("connections")
            .max_height(132.)
            .show(ui, |ui| {
                for (id, badge, color, name) in rows {
                    ui.horizontal(|ui| {
                        ui.label(eg::RichText::new(badge).size(12.).color(color));
                        ui.style_mut().wrap_mode = Some(eg::TextWrapMode::Wrap);
                        if ui
                            .add(eg::Link::new(name))
                            .on_hover_text("この接続を選択して編集")
                            .clicked()
                        {
                            AfterEdit::inspect(ui, id, None, true);
                        }
                    });
                }
            });
    }
}
