use super::*;

pub(in crate::ui) fn path_name(sheet: &Sheet, shape: &Shape) -> String {
    let mut names = vec![];
    let mut node = Some(shape);
    while let Some(s) = node {
        names.push(if s.name.is_empty() {
            kind_name(s.kind)
        } else {
            &s.name
        });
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
pub(super) fn menu_filter(ui: &mut Ui, count: usize, hint: &str) -> String {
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
                    && let Some(name) = matching_item(sheet, shape, &filter)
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

fn matching_item(sheet: &Sheet, shape: &Shape, query: &str) -> Option<String> {
    let name = item_name(sheet, shape);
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

fn item_name(sheet: &Sheet, shape: &Shape) -> String {
    format!(
        "{}    ·    {}",
        path_name(sheet, shape),
        cell_name(shape.bounds.origin())
    )
}

impl App {
    fn select_and_focus(&mut self, id: Id) {
        self.objects(vec![id], None);
        self.focus_selection();
    }

    pub(super) fn ancestry(&mut self, ui: &mut Ui, sheet: &Sheet, s: &Shape) {
        if let Some(p) = s.parent.and_then(|id| sheet.shape(id).ok()) {
            ui.horizontal_wrapped(|ui| {
                ui.label(subtle("所属"));
                if ui
                    .link(path_name(sheet, p))
                    .on_hover_text("所属先を選択")
                    .clicked()
                {
                    self.select_and_focus(p.id);
                }
                if ui
                    .small_button("外す")
                    .on_hover_text("位置を保って独立した部品にします")
                    .clicked()
                {
                    self.exec(Command::SetParent {
                        id: s.id,
                        parent: None,
                    });
                }
            });
        }
    }

    pub(super) fn structure_fields(&mut self, ui: &mut Ui, s: &Shape, sheet: &Sheet) {
        let all = self.catalog.all.clone();
        let definition = s.part.and_then(|id| all.get(id));
        let children: Vec<_> = sheet.children(s.id).collect();
        ui.add_space(3.);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(emphasis(&format!("内部部品  {}", children.len())));
            ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                choice_menu(
                    ui,
                    eg::RichText::new("＋ 追加").color(ACCENT).strong(),
                    |ui| {
                        ui.set_min_width(195.);
                        ui.label(subtle(&format!("追加先　{}", s.name)));
                        if let Some(part) = definition {
                            for id in &part.additions {
                                if let Some(candidate) = all.get(*id) {
                                    let source = if self.catalog.custom(*id) {
                                        self.catalog.source(candidate)
                                    } else {
                                        String::new()
                                    };
                                    if ui
                                        .add(
                                            eg::Button::new(candidate.name()).shortcut_text(source),
                                        )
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
                        }
                        ui.separator();
                        if menu(ui, "部品集から選ぶ…", "") {
                            self.modal(Dialog::Library(LibraryAction::Insert {
                                parent: s.id,
                                chosen: None,
                                query: String::new(),
                            }));
                        }
                        ui.menu_button("図面の部品を取り付ける", |ui| {
                            let mut any = false;
                            let filter =
                                menu_filter(ui, sheet.shapes.len(), "機器名・所属・IP で検索");
                            let mut ancestors = vec![s.id];
                            let mut parent = s.parent;
                            while let Some(id) = parent {
                                ancestors.push(id);
                                parent = sheet.shape(id).ok().and_then(|a| a.parent);
                            }
                            eg::ScrollArea::vertical().max_height(290.).show(ui, |ui| {
                                for child in &sheet.shapes {
                                    if !ancestors.contains(&child.id)
                                        && child.parent != Some(s.id)
                                        && child.kind == Kind::Device
                                        && !child.locked
                                        && let Some(name) = matching_item(sheet, child, &filter)
                                    {
                                        any = true;
                                        if menu(ui, &name, "") {
                                            self.exec(Command::SetParent {
                                                id: child.id,
                                                parent: Some(s.id),
                                            });
                                        }
                                    }
                                }
                            });
                            if !any {
                                ui.label(subtle("取り付けられる機器がありません"));
                            }
                        });
                    },
                )
                .on_hover_text(format!("「{}」に部品を追加", s.name));
            });
        });
        if !children.is_empty() {
            eg::ScrollArea::vertical()
                .id_salt("children")
                .max_height(128.)
                .show(ui, |ui| {
                    for child in children {
                        ui.horizontal(|ui| {
                            let text = if child.name.is_empty() {
                                kind_name(child.kind)
                            } else {
                                &child.name
                            };
                            let button = eg::Button::new(eg::RichText::new(text).color(ACCENT))
                                .frame_when_inactive(false)
                                .right_text(subtle(&cell_name(child.bounds.origin())))
                                .truncate();
                            if ui
                                .add_sized([ui.available_width(), 25.], button)
                                .on_hover_text(item_name(sheet, child))
                                .clicked()
                            {
                                self.select_and_focus(child.id);
                            }
                        });
                    }
                });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(emphasis("接続・利用先"));
            ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                choice_menu(
                    ui,
                    eg::RichText::new("＋ 接続").color(ACCENT).strong(),
                    |ui| {
                        ui.label(subtle(&format!("接続元　{}", s.name)));
                        for relation in [Relation::Network, Relation::Storage, Relation::Physical] {
                            ui.menu_button(relation.title(), |ui| {
                                if let Some(other) = choose_target(ui, sheet, Some(s.id)) {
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
        });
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
            rows.push((link.id, badge, color, links::endpoint_label(sheet, end)));
        }
        for cable in &sheet.breakouts {
            if matches(&cable.input.end) {
                let first = links::endpoint_label(sheet, &cable.outputs[0].end);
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
                    links::endpoint_label(sheet, &cable.input.end),
                ));
            }
        }
        if rows.is_empty() {
            if port.is_some() {
                ui.label(subtle("未接続"));
            }
            return;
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
                            self.select_and_focus(id);
                        }
                    });
                }
            });
    }
}
