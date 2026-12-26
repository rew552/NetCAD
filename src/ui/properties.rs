use super::*;
use actions::{shape_name, side_name};
use forms::AfterEdit;
use widgets::*;
pub(super) mod forms;
pub(super) mod links;
mod ports;
pub(super) mod structure;

pub(super) const NET_KEYS: &[(&str, &str)] = &[
    ("vlan", "VLAN ID"),
    ("subnet", "サブネット"),
    ("network", "用途"),
];
pub(super) const PHYS_KEYS: &[(&str, &str)] = &[
    ("speed", "速度"),
    ("medium", "媒体"),
    ("standard", "接続規格"),
];
pub(super) fn definition_keys(category: Category) -> &'static [(&'static str, &'static str)] {
    match category {
        Category::Network => NET_KEYS,
        Category::Physical => PHYS_KEYS,
        Category::Format => &[],
    }
}
fn device_info(
    ui: &mut Ui,
    edit: &mut Shape,
    preset: Option<&Preset>,
    component: Option<ComponentKind>,
) {
    use ComponentKind::*;
    let (title, keys): (_, &[(&str, &str)]) = match component {
        Some(Hardware) => ("部品情報", &[("model", "型番"), ("role", "役割")]),
        Some(Interface) => ("インターフェース情報", &[("ip", "IP"), ("vlan", "VLAN ID")]),
        Some(StorageInterface) => (
            "インターフェース情報",
            &[("ip", "IP"), ("protocol", "通信方式")],
        ),
        Some(PortGroup) => ("ポートグループ情報", &[("vlan", "VLAN ID")]),
        Some(Virtual) => ("仮想ネットワーク情報", &[("role", "役割")]),
        Some(Vm) => ("仮想マシン情報", &[("ip", "IP"), ("role", "役割")]),
        Some(Storage) => ("ストレージ情報", &[("role", "役割")]),
        Some(Share) => ("共有情報", &[("path", "パス"), ("protocol", "共有方式")]),
        Some(Lun) => ("LUN 情報", &[("lun", "LUN ID"), ("path", "パス")]),
        Some(Mount) => (
            "マウント情報",
            &[("path", "接続先"), ("protocol", "通信方式")],
        ),
        None => (
            "機器情報",
            &[("role", "役割"), ("model", "型番"), ("ip", "管理 IP")],
        ),
    };
    group(
        ui,
        title,
        matches!(
            component,
            Some(Interface | StorageInterface | PortGroup | Share | Lun | Mount)
        ),
        |ui| {
            forms::attributes(ui, &mut edit.attrs, preset, keys);
            // A saved address or mount path in a template remains editable.
            // Do not turn every optional value into a blank field on all devices.
            for field in NET_KEYS.iter().copied().chain([
                ("ip", "IP"),
                ("path", "パス"),
                ("model", "型番"),
                ("protocol", "通信方式"),
            ]) {
                if !keys.iter().any(|k| k.0 == field.0)
                    && palette::network_value(preset, &edit.attrs, field.0).is_some()
                {
                    forms::attributes(ui, &mut edit.attrs, preset, &[field]);
                }
            }
            if component == Some(Share)
                && palette::network_value(preset, &edit.attrs, "policy").is_some()
            {
                ui.label(subtle("NFS のアクセス制御（エクスポートポリシー）"));
                forms::attributes(ui, &mut edit.attrs, preset, &[("policy", "")]);
            }
            forms::attributes(ui, &mut edit.attrs, preset, &[("notes", "備考")]);
            ui.checkbox(&mut edit.show_details, "入力した情報を図に表示");
        },
    );
}

fn group(ui: &mut Ui, label: &str, open: bool, content: impl FnOnce(&mut Ui)) {
    ui.add_space(3.);
    ui.separator();
    eg::CollapsingHeader::new(emphasis(label))
        .default_open(open)
        .show_unindented(ui, content);
}
fn numeric_pair(ui: &mut Ui, a: &str, b: &str, x: &mut i32, y: &mut i32, min: i32) {
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 6.) / 2.;
        ui.add_sized(
            [w, 27.],
            eg::DragValue::new(x)
                .prefix(format!("{a}   "))
                .range(min..=COLS)
                .speed(0.08),
        );
        ui.add_sized(
            [w, 27.],
            eg::DragValue::new(y)
                .prefix(format!("{b}   "))
                .range(min..=ROWS)
                .speed(0.08),
        );
    });
}
impl App {
    pub fn properties(&mut self, ui: &mut Ui) {
        ui.set_min_width(ui.available_width());
        let doc = self.edit().snapshot();
        let sheet = &doc.sheets[self.index()];
        let id = self.single();
        let target = self.target();
        let selection = self.selection.clone();
        let has_lock = selection.ids().iter().any(|id| sheet.locked(*id));
        let link = id.and_then(|id| sheet.link(id).ok());
        let title = match target {
            Some(Target::Cell(at)) => {
                let range = selection.range().unwrap();
                if range.w == 1 && range.h == 1 {
                    format!("セル   {}", cell_name(at))
                } else {
                    format!(
                        "{} : {}",
                        cell_name(range.origin()),
                        cell_name(range.last())
                    )
                }
            }
            Some(Target::Object(id)) => sheet
                .shape(id)
                .map(|s| {
                    if s.parent.is_some() && s.logical_role.is_none() {
                        "内部部品を編集".into()
                    } else {
                        format!("{}を編集", shape_name(s))
                    }
                })
                .unwrap_or_else(|_| {
                    if link.is_some() {
                        "配線を編集".into()
                    } else {
                        "ブレークアウト".into()
                    }
                }),
            Some(Target::Port(..)) => "ポートを編集".into(),
            None if !selection.ids().is_empty()
                && selection.ids().iter().all(|id| sheet.link(*id).is_ok()) =>
            {
                format!("配線 {} 本を選択", selection.ids().len())
            }
            None => format!("{} 個を選択", selection.ids().len()),
        };
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 30.),
            eg::Layout::right_to_left(eg::Align::Center),
            |ui| {
                if button(ui, Mark::Fit, "", "選択位置へ移動", false).clicked() {
                    self.focus_selection();
                }
                let lock = if has_lock {
                    "ロック解除"
                } else {
                    "ロック"
                };
                if !selection.ids().is_empty()
                    && button(
                        ui,
                        Mark::Lock(has_lock),
                        if ui.available_width() >= 190. {
                            lock
                        } else {
                            ""
                        },
                        lock,
                        has_lock,
                    )
                    .clicked()
                {
                    AfterEdit::apply(
                        ui,
                        Command::SetLocked {
                            ids: selection.ids().to_vec(),
                            value: !has_lock,
                        },
                    );
                }
                ui.with_layout(eg::Layout::left_to_right(eg::Align::Center), |ui| {
                    ui.add(eg::Label::new(eg::RichText::new(&title).font(bold(15.))).truncate())
                        .on_hover_text(&title);
                });
            },
        );
        ui.separator();
        if let Some(wire) = link
            && !links::rough_flow(self.prefs.mode, wire)
        {
            ui.add_enabled_ui(!has_lock, |ui| links::wire_type(ui, wire));
        }
        let tag = (
            sheet.id,
            id,
            self.port,
            self.selection.range().map(Rect::origin),
        );
        eg::ScrollArea::vertical()
            .id_salt(("properties", tag))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_enabled_ui(!has_lock, |ui| {
                    ui.push_id(tag, |ui| {
                        if self.focus_next && self.focus == Focus::Right && link.is_none() {
                            self.focus_next = false;
                            let id = ui.make_persistent_id((
                                "draft",
                                if self.port.is_some() { "名称" } else { "" },
                            ));
                            ui.memory_mut(|m| m.request_focus(id));
                        }
                        if let (Some(id), Some(pid)) = (id, self.port)
                            && let Ok(s) = sheet.shape(id)
                        {
                            if std::mem::take(&mut self.show_format) {
                                ui.scroll_to_cursor_animation(
                                    Some(eg::Align::Min),
                                    eg::style::ScrollAnimation::none(),
                                );
                            }
                            self.port_fields(ui, s, pid);
                            return;
                        }
                        let cells = selection.range().is_some();
                        if let Some(object) = id.and_then(|key| sheet.shape(key).ok()) {
                            self.ancestry(ui, sheet, object);
                        }
                        if link.is_none()
                            && let Some(t) = target
                            && let Some(text) = self.label(t)
                        {
                            let definition = id
                                .and_then(|id| sheet.shape(id).ok())
                                .and_then(|s| s.part)
                                .and_then(|id| self.catalog.all.get(id));
                            let title = if cells {
                                "セルの内容".to_owned()
                            } else if let Some(part) = definition {
                                format!("名前   ·   {}", part.name())
                            } else {
                                "名前".to_owned()
                            };
                            ui.add(eg::Label::new(subtle(&title)).truncate())
                                .on_hover_text(title);
                            if let Some(next) =
                                forms::field(ui, "", &text, cells || text.contains('\n'))
                                && !self.set_label(t, next)
                            {
                                return;
                            }
                        }
                        // A blur may just have renamed (and resized) the object.
                        // Use that version for any other edits from this click.
                        let doc = self.edit().snapshot();
                        let sheet = &doc.sheets[self.index()];
                        if let Some(id) = id {
                            if let Ok(s) = sheet.shape(id) {
                                self.shape_fields(ui, s, &doc);
                            } else if let Ok(l) = sheet.link(id) {
                                self.link_fields(ui, l, &doc);
                            } else if let Ok(b) = sheet.cable(id) {
                                self.cable_fields(ui, b);
                            }
                        } else if !cells {
                            self.multi_fields(ui, selection.ids());
                        }
                        self.appearance(ui, cells, self.stroke_only());
                        if let Some(range) = selection.range() {
                            self.cell_fields(ui, range);
                        }
                        ui.add_space(16.);
                    })
                });
            });
    }
    fn appearance(&mut self, ui: &mut Ui, cells: bool, stroke_only: bool) {
        let style = self.current_style();
        let show = std::mem::take(&mut self.show_format);
        if show {
            ui.scroll_to_cursor_animation(Some(eg::Align::Min), eg::style::ScrollAnimation::none());
        }
        let table = cells && self.prefs.mode == Mode::Table;
        ui.separator();
        let frame = self.frame_selected();
        let title = if frame {
            "文字・枠線"
        } else if cells {
            "文字"
        } else if stroke_only {
            "線の書式"
        } else {
            "文字・塗り・線"
        };
        eg::CollapsingHeader::new(emphasis(title))
            .id_salt(("font", cells, table, stroke_only))
            .default_open(table || stroke_only)
            .open(show.then_some(true))
            .show_unindented(ui, |ui| {
                if !stroke_only {
                    let patch = ui
                        .add_enabled_ui(self.font_enabled(), |ui| {
                            forms::font_fields(ui, &style, cells)
                        })
                        .inner;
                    if patch != Style::default() {
                        self.format(patch);
                    }
                    if !cells {
                        ui.separator();
                    }
                }
                if !cells {
                    let trunk = self
                        .single()
                        .is_some_and(|id| self.sheet().link(id).is_ok_and(Link::is_trunk));
                    let mut patch = forms::line_options(ui, &style, !stroke_only && !frame, trunk);
                    if stroke_only
                        && self.selection.ids().iter().all(|id| {
                            self.sheet().link(*id).is_ok()
                                || self
                                    .sheet()
                                    .shape(*id)
                                    .is_ok_and(|s| matches!(s.kind, Kind::Line | Kind::Arrow))
                        })
                    {
                        let id = self.selection.ids()[0];
                        let arrow = self.sheet().link(id).is_ok_and(|l| l.arrow)
                            || self.sheet().shape(id).is_ok_and(|s| s.kind == Kind::Arrow);
                        let [start, end] = style.markers(arrow);
                        patch.start_marker = forms::marker_fields(ui, "始点", start, true);
                        patch.end_marker = forms::marker_fields(ui, "終点", end, false);
                    }
                    if patch != Style::default() {
                        self.format(patch);
                    }
                }
            });
    }
    fn cell_fields(&mut self, ui: &mut Ui, range: Rect) {
        group(
            ui,
            "セル",
            self.prefs.mode == Mode::Table || range.w > 1 || range.h > 1,
            |ui| {
                let style = self.current_style();
                if let Some(fill) =
                    forms::color_field(ui, "背景色", style.fill.as_deref().unwrap_or("none"), true)
                {
                    self.format(Style {
                        fill: Some(fill),
                        ..Default::default()
                    });
                }
                ui.horizontal(|ui| {
                    let merged = self.sheet().merges.contains(&range);
                    ui.spacing_mut().item_spacing.x = 4.;
                    ui.add_enabled_ui(range.w > 1 || range.h > 1, |ui| {
                        let action = if merged {
                            "結合を解除"
                        } else {
                            "セルを結合"
                        };
                        if button(ui, Mark::Merge, action, action, merged).clicked() {
                            self.merge();
                        }
                    });
                    let r = button(ui, Mark::Grid, "罫線", "選択範囲の罫線を設定", false);
                    self.border_popup(&r);
                });
                if ui.button("文字と書式を消去").clicked() {
                    self.exec(Command::ClearCells {
                        range,
                        formats: true,
                    });
                }
            },
        );
    }
    fn shape_fields(&mut self, ui: &mut Ui, s: &Shape, doc: &Document) {
        let mut edit = s.clone();
        if s.kind == Kind::Device {
            let sheet = &doc.sheets[self.index()];
            // Keep the primary actions in the same place for a server,
            // a switch with many ports, and an empty chassis.
            match s.logical_role {
                Some(LogicalRole::Interface) => {
                    let preset = s.preset.and_then(|id| doc.preset(id).ok());
                    forms::attributes(
                        ui,
                        &mut edit.attrs,
                        preset,
                        &[("vlan", "VLAN ID"), ("ip", "IP")],
                    );
                    self.vrf_membership(ui, sheet, s);
                    ui.checkbox(&mut edit.show_details, "図に VLAN と IP を表示");
                }
                Some(LogicalRole::Vrf) => self.vrf_actions(ui, s),
                None => self.device_actions(ui, s, sheet),
            }
            if !s.ports.is_empty() {
                self.ports(ui, s);
            }
            if s.container && s.logical_role.is_none() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.;
                    ui.spacing_mut().button_padding.x = 4.;
                    ui.label(subtle("内部の配置"));
                    ui.selectable_value(&mut edit.heading_bottom, true, "見出しの上");
                    ui.selectable_value(&mut edit.heading_bottom, false, "見出しの下");
                });
            }
            self.device_contents(ui, s, sheet);
        }
        group(
            ui,
            "位置・サイズ・重なり",
            !matches!(s.kind, Kind::Device | Kind::Segment) && !s.kind.is_bundle(),
            |ui| {
                let mut r = s.bounds;
                ui.label(subtle("セル単位"));
                numeric_pair(ui, "X", "Y", &mut r.x, &mut r.y, 0);
                numeric_pair(ui, "幅", "高さ", &mut r.w, &mut r.h, 1);
                ui.menu_button("配置と重なり順", |ui| self.arrange_menu(ui));
                if r != s.bounds {
                    AfterEdit::apply(
                        ui,
                        Command::Resize {
                            id: s.id,
                            bounds: r,
                        },
                    );
                }
            },
        );
        match s.kind {
            Kind::Device if s.logical_role.is_none() => {
                let preset = s.preset.and_then(|id| doc.preset(id).ok());
                let component = s.component.or_else(|| {
                    let part = self.catalog.all.get(s.part?)?;
                    part.attachment_root()?.component
                });
                device_info(ui, &mut edit, preset, component);
                group(ui, "アイコン", false, |ui| {
                    self.icon_fields(ui, s, &mut edit, doc)
                });
            }
            Kind::Segment => {
                ui.horizontal(|ui| {
                    let mut band = !edit.thin;
                    if ui.checkbox(&mut band, "帯で表示").changed() {
                        edit.thin = !band;
                    }
                    if ui.checkbox(&mut edit.vertical, "縦向き").changed() {
                        std::mem::swap(&mut edit.bounds.w, &mut edit.bounds.h);
                    }
                });
                group(ui, "ネットワーク", true, |ui| {
                    library::networks::fields(
                        ui,
                        doc,
                        self.sheet(),
                        &mut edit.preset,
                        &mut edit.attrs,
                        &mut edit.style,
                        false,
                    );
                    let preset = edit.preset.and_then(|id| doc.preset(id).ok());
                    forms::attributes(ui, &mut edit.attrs, preset, &[("subnet", "サブネット")]);
                    ui.checkbox(&mut edit.show_details, "VLAN・IPセグメントを表示");
                });
            }
            Kind::Line | Kind::Arrow => {
                if ui.button("始点と終点を入れ替え").clicked() {
                    let (a, b) = edit.line_points();
                    edit.set_line(b, a);
                }
            }
            Kind::Trunk if s.attrs.contains_key("notes") => {
                forms::attributes(ui, &mut edit.attrs, None, &[("notes", "備考")]);
            }
            Kind::Lag | Kind::Team => self.members(ui, &mut edit),
            Kind::Legend => {
                if ui.button("項目と並び順を編集…").clicked() {
                    self.legend_dialog(Some(s.id), false);
                }
                if ui.checkbox(&mut edit.vertical, "横に並べる").changed() {
                    edit = doc.with_legend_items(s, s.entries.clone(), edit.vertical);
                }
            }
            _ => {}
        }
        if s.kind == Kind::Icon {
            group(ui, "アイコン", true, |ui| {
                self.icon_fields(ui, s, &mut edit, doc)
            });
        }
        if edit != *s {
            self.exec(Command::UpdateShape { shape: edit });
        }
    }
    fn icon_fields(&self, ui: &mut Ui, s: &Shape, edit: &mut Shape, doc: &Document) {
        let current = s
            .asset
            .and_then(|id| {
                doc.assets
                    .iter()
                    .find(|a| a.id == id)
                    .map(|a| a.name.as_str())
            })
            .or_else(|| {
                self.catalog
                    .icons()
                    .find(|(k, _)| *k == s.icon)
                    .map(|(_, n)| n)
            })
            .unwrap_or("なし");
        eg::ComboBox::from_id_salt("icon")
            .width(ui.available_width() - 4.)
            .selected_text(current)
            .show_ui(ui, |ui| {
                if s.kind == Kind::Device
                    && ui
                        .selectable_label(s.icon.is_empty() && s.asset.is_none(), "なし")
                        .clicked()
                {
                    edit.icon.clear();
                    edit.asset = None;
                }
                for (key, name) in self.catalog.icons() {
                    let id = ui.make_persistent_id(("symbol", key));
                    let row = eg::Button::selectable(
                        s.icon == key && s.asset.is_none(),
                        (eg::Atom::custom(id, Vec2::splat(22.)), name),
                    )
                    .atom_ui(ui);
                    if let Some(r) = row.rect(id) {
                        let color = s
                            .style
                            .stroke
                            .as_deref()
                            .filter(|c| *c != "none")
                            .map(rgb)
                            .unwrap_or(INK);
                        part_symbol(ui.painter(), key, r, color);
                    }
                    if row.response.clicked() {
                        edit.icon = key.into();
                        edit.asset = None;
                        edit.hide_icon = false;
                    }
                }
                for a in &doc.assets {
                    if ui
                        .selectable_label(s.asset == Some(a.id), &a.name)
                        .clicked()
                    {
                        edit.asset = Some(a.id);
                        edit.icon.clear();
                        edit.hide_icon = false;
                    }
                }
            });
        if s.kind == Kind::Device {
            ui.checkbox(&mut edit.hide_icon, "アイコンを隠す");
        }
    }
    fn multi_fields(&mut self, ui: &mut Ui, ids: &[Id]) {
        let is_grouped = self
            .sheet()
            .groups
            .iter()
            .any(|g| g.members.iter().any(|id| ids.contains(id)));
        if is_grouped && ui.button("グループ解除").clicked() {
            self.exec(Command::Ungroup { ids: ids.to_vec() });
        }
        if self.can_frame_links(ids) {
            if primary(ui, "トランク枠を追加")
                .on_hover_text("選択した線の途中を囲みます。枠と線は別々に移動できます")
                .clicked()
            {
                self.add_trunk_frame();
            }
        } else if ids.iter().all(|id| {
            self.sheet()
                .link(*id)
                .is_ok_and(|l| l.relation == Relation::Physical)
        }) {
            ui.horizontal_wrapped(|ui| {
                if ui.button("LAG を作成…").clicked() {
                    self.bundle(Kind::Lag);
                }
                if ui.button("チーミングを作成…").clicked() {
                    self.bundle(Kind::Team);
                }
            });
        }
        // For wires the domain action takes precedence. Keep the generic
        // group command together with other arrangement operations.
        let wires = ids.iter().all(|id| self.sheet().link(*id).is_ok());
        if !wires && !is_grouped && ui.button("グループ化").clicked() {
            self.exec(Command::GroupObjects { ids: ids.to_vec() });
        }
        ui.menu_button("整列と重なり順", |ui| {
            if wires && !is_grouped {
                if menu(ui, "グループ化", "Ctrl+G") {
                    self.exec(Command::GroupObjects { ids: ids.to_vec() });
                }
                ui.separator();
            }
            self.arrange_menu(ui);
        });
    }
}
