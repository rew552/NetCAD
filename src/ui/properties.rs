use super::*;
use actions::{shape_name, side_name};
use forms::AfterEdit;
use widgets::*;
pub(super) mod forms;
pub(super) mod links;
mod ports;
pub(super) mod structure;

pub(super) const NET_KEYS: &[(&str, &str)] = &[
    ("network", "用途"),
    ("vlan", "VLAN ID"),
    ("subnet", "サブネット"),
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
const DEVICE_KEYS: &[(&str, &str)] = &[("role", "役割"), ("model", "型番"), ("notes", "備考")];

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
                    if s.parent.is_some() {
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
            None => format!("{} 個を選択", selection.ids().len()),
        };
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 30.),
            eg::Layout::right_to_left(eg::Align::Center),
            |ui| {
                if button(ui, Mark::Fit, "", "選択位置へ移動", false).clicked() {
                    self.focus_selection();
                }
                if !selection.ids().is_empty()
                    && ui
                        .small_button(if has_lock {
                            "ロック解除"
                        } else {
                            "ロック"
                        })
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
        if let Some(wire) = link {
            ui.add_enabled_ui(!has_lock, |ui| {
                ui.horizontal(|ui| {
                    ui.label(subtle("種類"));
                    eg::ComboBox::from_id_salt(("relation", wire.id))
                        .selected_text(
                            eg::RichText::new(wire.relation.title())
                                .font(bold(13.))
                                .color(ACCENT),
                        )
                        .width(ui.available_width() - 4.)
                        .truncate()
                        .show_ui(ui, |ui| {
                            for &relation in Relation::ALL {
                                if ui
                                    .selectable_label(wire.relation == relation, relation.title())
                                    .clicked()
                                    && wire.relation != relation
                                {
                                    let mut edit = wire.clone();
                                    edit.relation = relation;
                                    self.exec(Command::UpdateLink { link: edit });
                                }
                            }
                        })
                        .response
                        .on_hover_text("選択中の配線だけ、種類を変更します");
                });
            });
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
                        if self.focus_next && self.focus == Focus::Right {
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
                                ui.scroll_to_cursor(Some(eg::Align::Min));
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
                        let style = self.current_style();
                        let show = std::mem::take(&mut self.show_format);
                        if show {
                            ui.scroll_to_cursor(Some(eg::Align::Min));
                        }
                        ui.separator();
                        eg::CollapsingHeader::new(emphasis("文字"))
                            .id_salt(("font", self.prefs.mode == Mode::Table))
                            .default_open(cells && self.prefs.mode == Mode::Table)
                            .open(show.then_some(true))
                            .show_unindented(ui, |ui| {
                                let patch = forms::font_fields(ui, &style, cells);
                                if patch != Style::default() {
                                    self.format(patch);
                                }
                            });
                        let stroke_only = link.is_some()
                            || id.is_some_and(|id| sheet.shape(id).is_ok_and(Shape::is_lan_line));
                        group(
                            ui,
                            if stroke_only {
                                "線種・太さ"
                            } else {
                                "塗りと線"
                            },
                            !stroke_only
                                && !cells
                                && !id.is_some_and(|id| {
                                    sheet.shape(id).is_ok_and(|s| s.kind == Kind::Device)
                                }),
                            |ui| {
                                let patch = forms::line_fields(ui, &style, !stroke_only);
                                if patch != Style::default() {
                                    self.format(patch);
                                }
                            },
                        );
                        if let Some(range) = selection.range() {
                            self.cell_fields(ui, range);
                        } else {
                            group(ui, "定義と凡例", false, |ui| {
                                if ui.button("選択内容から定義を作成…").clicked() {
                                    self.new_preset(true);
                                }
                                if ui.button("凡例の候補にする…").clicked() {
                                    self.legend_dialog(None, true);
                                }
                            });
                        }
                        group(ui, "複製・展開", false, |ui| {
                            ui.horizontal(|ui| {
                                if ui.button("右へ").clicked() {
                                    self.repeat(Repeatable::Repeat(Axis::Column, 1, 0, false));
                                }
                                if ui.button("下へ").clicked() {
                                    self.repeat(Repeatable::Repeat(Axis::Row, 1, 0, false));
                                }
                                if ui.button("詳細…").clicked() {
                                    self.modal(Dialog::Repeat(Axis::Row, 1, 1, false));
                                }
                            });
                        });
                        ui.add_space(16.);
                    })
                });
            });
    }
    fn cell_fields(&mut self, ui: &mut Ui, range: Rect) {
        group(
            ui,
            "セルと表",
            self.prefs.mode == Mode::Table || range.w > 1 || range.h > 1,
            |ui| {
                ui.horizontal(|ui| {
                    let merged = self.sheet().merges.contains(&range);
                    if ui
                        .add_enabled(
                            range.w > 1 || range.h > 1,
                            eg::Button::new(if merged {
                                "結合を解除"
                            } else {
                                "セルを結合"
                            }),
                        )
                        .clicked()
                    {
                        self.merge();
                    }
                    ui.menu_button("罫線", |ui| self.border_menu(ui));
                });
                if ui.button("文字と書式を消去").clicked() {
                    self.exec(Command::ClearCells {
                        range,
                        formats: true,
                    });
                }
            },
        );
        group(ui, "行と列", self.header.is_some(), |ui| {
            for (axis, label) in [(Axis::Row, "行"), (Axis::Column, "列")] {
                ui.horizontal(|ui| {
                    if ui.button(format!("{label}を挿入")).clicked() {
                        self.space(axis, 1);
                    }
                    if ui.button(format!("{label}を削除")).clicked() {
                        self.space(axis, -1);
                    }
                });
            }
        });
    }
    fn shape_fields(&mut self, ui: &mut Ui, s: &Shape, doc: &Document) {
        let mut edit = s.clone();
        if s.kind == Kind::Device {
            if !s.ports.is_empty() {
                self.ports(ui, s);
            }
            if s.container {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.;
                    ui.spacing_mut().button_padding.x = 4.;
                    ui.label(subtle("内部の配置"));
                    ui.selectable_value(&mut edit.heading_bottom, true, "見出しの上");
                    ui.selectable_value(&mut edit.heading_bottom, false, "見出しの下");
                });
            }
            self.structure_fields(ui, s, &doc.sheets[self.index()]);
        }
        group(
            ui,
            "位置とサイズ",
            !matches!(s.kind, Kind::Device | Kind::Segment) && !s.kind.is_bundle(),
            |ui| {
                let mut r = s.bounds;
                ui.label(subtle("セル単位"));
                numeric_pair(ui, "X", "Y", &mut r.x, &mut r.y, 0);
                numeric_pair(ui, "幅", "高さ", &mut r.w, &mut r.h, 1);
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
            Kind::Device => {
                group(ui, "機器の詳細", false, |ui| {
                    let preset = s.preset.and_then(|id| doc.preset(id).ok());
                    forms::attributes(ui, &mut edit.attrs, preset, DEVICE_KEYS);
                    forms::attributes(ui, &mut edit.attrs, preset, NET_KEYS);
                    forms::attributes(
                        ui,
                        &mut edit.attrs,
                        preset,
                        &[
                            ("ip", "IP"),
                            ("protocol", "方式"),
                            ("path", "パス"),
                            ("lun", "LUN"),
                            ("policy", "公開ポリシー"),
                        ],
                    );
                    ui.checkbox(&mut edit.show_details, "図中にも表示");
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
                    forms::attributes(
                        ui,
                        &mut edit.attrs,
                        s.preset.and_then(|id| doc.preset(id).ok()),
                        NET_KEYS,
                    );
                    ui.checkbox(&mut edit.show_details, "VLAN・IPセグメントを表示");
                });
            }
            Kind::Line | Kind::Arrow => {
                if ui.button("始点と終点を入れ替え").clicked() {
                    let (a, b) = edit.line_points();
                    edit.set_line(b, a);
                }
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
        if matches!(s.kind, Kind::Device | Kind::Icon) {
            group(ui, "アイコン", s.kind == Kind::Icon, |ui| {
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
            });
        }
        if s.kind == Kind::Device {
            group(ui, "書式の定義", s.preset.is_some(), |ui| {
                self.definition(ui, s.preset, &mut edit.style)
            });
        } else {
            self.definition(ui, s.preset, &mut edit.style);
        }
        if edit != *s {
            self.exec(Command::UpdateShape { shape: edit });
        }
        ui.menu_button("配置と重なり順", |ui| self.arrange_menu(ui));
    }
    fn definition(&mut self, ui: &mut Ui, preset: Option<Id>, style: &mut Style) {
        let doc = self.edit().snapshot();
        let reference = preset.and_then(|id| doc.preset(id).ok());
        ui.add_space(3.);
        ui.label(subtle("適用中の定義"));
        let title = reference.map_or_else(|| "指定なし".to_owned(), |p| doc.preset_title(p));
        eg::ComboBox::from_id_salt("applied")
            .width(ui.available_width() - 4.)
            .truncate()
            .selected_text(&title)
            .show_ui(ui, |ui| {
                for p in doc.presets.iter().filter(|p| !p.hidden) {
                    if ui
                        .selectable_label(preset == Some(p.id), doc.preset_title(p))
                        .clicked()
                    {
                        self.repeat(Repeatable::Preset(p.id));
                    }
                }
            })
            .response
            .on_hover_text(title);
        if let Some(p) = reference {
            ui.horizontal_wrapped(|ui| {
                if ui.link("定義を編集…").clicked() {
                    self.modal(Dialog::Preset(Box::new(p.clone()), false));
                }
                if *style != Style::default() && ui.link("上書きを解除").clicked() {
                    *style = Style::default();
                }
            });
        }
    }
    fn multi_fields(&mut self, ui: &mut Ui, ids: &[Id]) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("グループ化").clicked() {
                self.exec(Command::GroupObjects { ids: ids.to_vec() });
            }
            if ui.button("解除").clicked() {
                self.exec(Command::Ungroup { ids: ids.to_vec() });
            }
        });
        if ids.iter().all(|id| self.sheet().link(*id).is_ok()) {
            if ui.button("LAG を作成…").clicked() {
                self.bundle(Kind::Lag);
            }
            if ui.button("チーミングを作成…").clicked() {
                self.bundle(Kind::Team);
            }
        }
        ui.menu_button("整列と重なり順", |ui| self.arrange_menu(ui));
    }
}
