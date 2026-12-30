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
fn device_info(ui: &mut Ui, edit: &mut Shape, preset: Option<&Preset>) {
    use ComponentKind::*;
    let component = edit.component;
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
        if self.no_selection() {
            ui.label(emphasis("未選択"));
            ui.separator();
            ui.label(if self.view.hide_drawings {
                "図形を非表示にしています。セルをクリックすると編集できます。"
            } else if self.view.object_select {
                "機器や配線をクリックするか、空白からドラッグして囲みます。"
            } else {
                "1つならクリック。複数なら上部の「オブジェクト選択」を選び、空白からドラッグします。"
            });
            return;
        }
        // A transient scrollbar in the compact layout must not widen the
        // inspector when we return to the normal window size.
        ui.spacing_mut().scroll.floating_allocated_width = 0.;
        ui.set_min_width(ui.available_width());
        let doc = self.edit().snapshot();
        let sheet = &doc.sheets[self.index()];
        let id = self.single();
        let target = self.target();
        let selection = self.selection.clone();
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
            links::wire_type(ui, wire);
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
                    ui.add_space(16.);
                })
            });
    }
    fn appearance(&mut self, ui: &mut Ui, cells: bool, stroke_only: bool) {
        let style = self.current_style();
        let show = std::mem::take(&mut self.show_format);
        if show {
            ui.scroll_to_cursor_animation(Some(eg::Align::Min), eg::style::ScrollAnimation::none());
        }
        ui.separator();
        let title = if cells {
            "文字の配置"
        } else if stroke_only {
            "線の書式"
        } else {
            "文字の配置・枠線"
        };
        eg::CollapsingHeader::new(emphasis(title))
            .id_salt(("layout", cells, stroke_only))
            .default_open(cells || stroke_only)
            .open(show.then_some(true))
            .show_unindented(ui, |ui| {
                if !stroke_only {
                    let patch = ui
                        .add_enabled_ui(self.font_enabled(), |ui| {
                            forms::text_layout(ui, &style, cells)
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
                    let mut patch = forms::line_options(ui, &style, false, trunk);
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
                device_info(ui, &mut edit, preset);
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
                    self.definition_picker(ui);
                    self.individual_values(ui, Category::Network, &edit.attrs);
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
    fn icon_fields(&mut self, ui: &mut Ui, s: &Shape, edit: &mut Shape, doc: &Document) {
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
                    .icons(ProductFilter::All, "")
                    .find(|(_, p)| p.drawing.shapes[0].icon == s.icon)
                    .map(|(_, p)| p.name())
            })
            .unwrap_or("なし");
        let color = s
            .style
            .stroke
            .as_deref()
            .filter(|c| *c != "none")
            .map(rgb)
            .unwrap_or(INK);
        let symbol = ui.make_persistent_id("current-symbol");
        let down = ui.make_persistent_id("icon-menu");
        let preview = !s.icon.is_empty() && s.asset.is_none();
        let button = if preview {
            eg::Button::new((eg::Atom::custom(symbol, Vec2::splat(22.)), current))
        } else {
            eg::Button::new(current)
        }
        .right_text(eg::Atom::custom(down, Vec2::splat(15.)))
        .min_size(vec2(ui.available_width() - 4., 30.))
        .truncate()
        .atom_ui(ui);
        if let Some(r) = button.rect(symbol) {
            part_symbol(ui.painter(), &s.icon, r, color);
        }
        if let Some(r) = button.rect(down) {
            glyph(ui.painter(), Mark::Down, r.center(), 15., MUTED);
        }
        if button.response.clicked() {
            self.lib.icon_query.clear();
            self.lib.icon_filter = ProductFilter::All;
            self.lib.icon_pack_query = None;
        }
        eg::Popup::from_toggle_button_response(&button.response)
            .gap(3.)
            .close_behavior(eg::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width((button.response.rect.width() - 12.).max(216.));
                ui.spacing_mut().item_spacing.y = 2.;
                let filter = self.lib.icon_filter;
                let toggle = library::home::source_button(ui, filter, true).clicked();
                if toggle {
                    self.lib.icon_pack_query = self.lib.icon_pack_query.is_none().then(String::new);
                }
                let choosing = self.lib.icon_pack_query.is_some();
                let (query, hint) = if let Some(name) = &mut self.lib.icon_pack_query {
                    (name, "アイコン集を検索")
                } else {
                    (&mut self.lib.icon_query, "アイコンを検索")
                };
                let field = library::search_box(ui, query, hint);
                if button.response.clicked() || toggle || self.lib.focus_icon_query {
                    field.request_focus();
                    self.lib.focus_icon_query = false;
                }
                let query = query.trim();
                // A popup above the button must not flip below it as the
                // result set shrinks. Keep the search field under the pointer.
                let below = ui.ctx().content_rect().bottom() - button.response.rect.bottom();
                // Leave room for the source selector and query. When the
                // window permits, also show the first network icons.
                let height = if below >= 355. {
                    (below - 95.).min(340.)
                } else {
                    209.
                };
                let next = eg::ScrollArea::vertical()
                    .id_salt(("icons", query, filter, choosing))
                    .min_scrolled_height(height)
                    .max_height(height)
                    .auto_shrink([false, below >= 300.])
                    .show(ui, |ui| {
                        // Keep source selection in this popup so changing the
                        // library does not close the inspector or erase a query.
                        if choosing {
                            let mut groups = self.catalog.icon_sources();
                            let total =
                                groups.iter().map(|(_, n)| n).sum::<usize>() + doc.assets.len();
                            groups.insert(0, (ProductFilter::All, total));
                            return library::home::source_list(ui, &groups, filter, query, true);
                        }
                        let mut found = false;
                        if query.is_empty()
                            && s.kind == Kind::Device
                            && ui
                                .selectable_label(s.icon.is_empty() && s.asset.is_none(), "なし")
                                .clicked()
                        {
                            edit.icon.clear();
                            edit.asset = None;
                            ui.close();
                        }
                        let mut heading = None;
                        for (source, part) in self.catalog.icons(filter, query) {
                            let picture = &part.drawing.shapes[0];
                            let key = picture.icon.as_str();
                            if filter == ProductFilter::All && heading != Some(source) {
                                ui.label(subtle(source.icon_label()));
                                heading = Some(source);
                            }
                            found = true;
                            let id = ui.make_persistent_id(("symbol", key));
                            let row = eg::Button::selectable(
                                s.icon == key && s.asset.is_none(),
                                (eg::Atom::custom(id, Vec2::splat(22.)), part.name()),
                            )
                            .atom_ui(ui);
                            if let Some(r) = row.rect(id)
                                && ui.is_rect_visible(r)
                            {
                                // Show the collection's own colours, even when
                                // comparing several clouds on a tinted device.
                                let ink = picture.style.stroke.as_deref().map(rgb).unwrap_or(color);
                                part_symbol(ui.painter(), key, r, ink);
                            }
                            if row
                                .response
                                .on_hover_text("今の名前と色を保って、図柄だけを変更")
                                .clicked()
                                && !forms::composing(ui.ctx())
                            {
                                edit.icon = key.into();
                                edit.asset = None;
                                edit.hide_icon = false;
                                ui.close();
                            }
                        }
                        let needle = query.to_lowercase();
                        for a in doc.assets.iter().filter(|a| {
                            filter == ProductFilter::All && a.name.to_lowercase().contains(&needle)
                        }) {
                            found = true;
                            if ui
                                .selectable_label(s.asset == Some(a.id), &a.name)
                                .clicked()
                                && !forms::composing(ui.ctx())
                            {
                                edit.asset = Some(a.id);
                                edit.icon.clear();
                                edit.hide_icon = false;
                                ui.close();
                            }
                        }
                        if !found && !query.is_empty() {
                            ui.label(subtle("一致するアイコンがありません"));
                        }
                        None
                    })
                    .inner;
                if let Some(source) = next {
                    self.lib.icon_filter = source;
                    self.lib.icon_pack_query = None;
                    self.lib.focus_icon_query = true;
                }
            });
        if s.kind == Kind::Device {
            ui.checkbox(&mut edit.hide_icon, "アイコンを隠す");
        }
    }
    fn definition_picker(&self, ui: &mut Ui) {
        let Some(cat) = self.selected_category() else {
            return;
        };
        let ids = self.selection.ids();
        let doc = self.edit().doc();
        // A local subnet, for example, must not hide an inherited VLAN.
        let (caption_keys, detail_key): (&[&str], _) = if cat == Category::Network {
            (&["vlan"], "subnet")
        } else {
            (&["speed", "medium"], "standard")
        };
        let mut current = None;
        let mut mixed = false;
        let mut show_caption = true;
        let mut show_detail = true;
        for (index, &id) in ids.iter().enumerate() {
            let Some((_, preset, attrs)) = self.sheet().definition_target(id) else {
                return;
            };
            let assigned = preset
                .and_then(|id| doc.preset(id).ok())
                .filter(|p| p.category == cat);
            if index == 0 {
                current = assigned;
            } else if assigned.map(|p| p.id) != current.map(|p| p.id) {
                mixed = true;
                break;
            }
            if let Some(p) = assigned {
                let inherited = |key: &str| {
                    attrs
                        .get(key)
                        .is_none_or(|v| v == p.attribute(key).unwrap_or_default())
                };
                show_caption &= caption_keys.iter().all(|key| inherited(key));
                show_detail &= inherited(detail_key);
            }
        }
        let title = if mixed {
            "複数の定義".to_string()
        } else if let Some(p) = current {
            if show_caption {
                library::preset_caption(doc, p)
            } else {
                doc.preset_title(p)
            }
        } else {
            "指定なし".into()
        };
        ui.label(subtle(if cat == Category::Physical {
            "配線定義"
        } else {
            "NW定義"
        }));
        eg::ComboBox::from_id_salt(("assign-definition", cat))
            .width(ui.available_width() - 3.)
            .height(350.)
            .truncate()
            .selected_text(&title)
            .close_behavior(eg::PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                ui.set_width(240.);
                let choices = library::networks::palette(doc, cat);
                let query = structure::menu_filter(ui, choices.len(), "定義を検索");
                if ui
                    .selectable_label(!mixed && current.is_none(), "指定なし")
                    .clicked()
                    && !forms::composing(ui.ctx())
                {
                    AfterEdit::apply(
                        ui,
                        Command::AssignDefinition {
                            ids: ids.to_vec(),
                            preset: None,
                            confirm: false,
                        },
                    );
                    ui.close();
                }
                eg::ScrollArea::vertical()
                    .scroll_source(eg::scroll_area::ScrollSource {
                        drag: false,
                        ..Default::default()
                    })
                    .id_salt(("assign-choices", cat, &query))
                    .max_height(200.)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for p in choices
                            .into_iter()
                            .filter(|p| library::preset_match(doc, p, &query))
                        {
                            let label = library::preset_caption(doc, p);
                            let detail = p.attribute("subnet").unwrap_or_default();
                            if forms::wire_choice(
                                ui,
                                &label,
                                detail,
                                &p.preview_style(),
                                !mixed && current.is_some_and(|old| old.id == p.id),
                            )
                            .on_hover_text(&label)
                            .clicked()
                                && !forms::composing(ui.ctx())
                            {
                                AfterEdit::Preset(p.id).queue(ui);
                                ui.close();
                            }
                        }
                    });
                ui.separator();
                if ui.link("＋ 新規定義…").clicked() && !forms::composing(ui.ctx()) {
                    AfterEdit::DefineSelection(cat).queue(ui);
                    ui.close();
                }
            })
            .response
            .on_hover_text(&title);
        if !mixed
            && show_detail
            && let Some(p) = current
            && let Some(v) = p.attribute(detail_key).filter(|s| !s.is_empty())
        {
            ui.label(subtle(v));
        }
    }

    fn individual_values(&self, ui: &mut Ui, category: Category, attrs: &Attributes) {
        let values = definition_keys(category)
            .iter()
            .filter_map(|(key, label)| {
                let value = attrs.get(*key)?;
                Some(format!(
                    "{label}  {}",
                    if value.is_empty() {
                        "指定なし"
                    } else {
                        value
                    }
                ))
            })
            .collect::<Vec<_>>();
        if !values.is_empty() {
            ui.label(subtle(&format!("個別値　{}", values.join("　"))));
        }
    }

    fn multi_fields(&mut self, ui: &mut Ui, ids: &[Id]) {
        self.definition_picker(ui);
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
