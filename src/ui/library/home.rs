//! Templates, components and icons share a selector and keep independent lists.
use super::*;
use parts::DiagramUse;

impl ProductFilter {
    pub(in crate::ui) fn name(self) -> &'static str {
        match self {
            Self::All => "すべて",
            Self::Standard => "標準",
            Self::Product(name) => name,
        }
    }

    fn label(self) -> &'static str {
        self.name()
            .split_once(' ')
            .map_or(self.name(), |(_, label)| label)
    }
}

pub(super) fn diagram_name(diagram: Option<DiagramUse>) -> &'static str {
    match diagram {
        None => "すべて",
        Some(DiagramUse::Rough) => "汎用",
        Some(DiagramUse::Physical) => "物理",
        Some(DiagramUse::Logical) => "論理",
    }
}

fn product_key(text: &str) -> String {
    parts::search_key(text)
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '-' | 'ー' | '・'))
        .collect()
}

pub(in crate::ui) fn source_button(
    ui: &mut Ui,
    current: ProductFilter,
    icons: bool,
) -> eg::Response {
    let compact = icons && ui.available_width() < 205.;
    let (caption, label, offset) = if compact {
        // Keep Microsoft and Microsoft Azure distinguishable at 900 px.
        (
            "アイコン集",
            current
                .name()
                .strip_prefix("Microsoft ")
                .unwrap_or(current.name()),
            73.,
        )
    } else if icons {
        ("アイコン集", current.name(), 78.)
    } else {
        ("製品", current.label(), 44.)
    };
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 29.), eg::Sense::click());
    let p = ui.painter_at(rect);
    p.rect(
        rect,
        5.,
        Color::WHITE,
        (1., if response.hovered() { ACCENT } else { LINE }),
        StrokeKind::Inside,
    );
    p.text(
        rect.left_center() + vec2(8., 0.),
        Align2::LEFT_CENTER,
        caption,
        FontId::proportional(12.),
        MUTED,
    );
    let mut label = eg::text::LayoutJob::simple_singleline(
        label.into(),
        bold(if compact { 11.5 } else { 12.5 }),
        INK,
    );
    label.wrap.max_width = rect.width() - offset - 24.;
    label.wrap.max_rows = 1;
    let text = p.layout_job(label);
    p.galley(
        rect.left_center() + vec2(offset, -text.size().y / 2.),
        text,
        INK,
    );
    glyph(
        &p,
        Mark::Down,
        rect.right_center() - vec2(13., 0.),
        15.,
        MUTED,
    );
    focus_ring(&p, &response);
    response.widget_info(|| {
        eg::WidgetInfo::labeled(
            eg::WidgetType::ComboBox,
            ui.is_enabled(),
            format!("{caption} {}", current.name()),
        )
    });
    response
        .on_hover_cursor(eg::CursorIcon::PointingHand)
        .on_hover_text(current.name())
}

pub(in crate::ui) fn source_list(
    ui: &mut Ui,
    groups: &[(ProductFilter, usize)],
    current: ProductFilter,
    query: &str,
    icons: bool,
) -> Option<ProductFilter> {
    let key = product_key(query);
    let mut found = false;
    for &(source, count) in groups {
        let aliases = match source.name() {
            "AWS" => "amazon アマゾン",
            "Google Cloud" => "gcp グーグルクラウド",
            "Oracle Cloud" => "oci オラクル",
            "Microsoft Azure" => "msazure マイクロソフト アジュール",
            "Microsoft" => "ms マイクロソフト",
            "VMware" => "ブイエムウェア",
            "Cisco" => "シスコ",
            "NetApp" => "ネットアップ",
            _ => "",
        };
        if !product_key(source.name()).contains(&key) && !product_key(aliases).contains(&key) {
            continue;
        }
        found = true;
        let name = if icons { source.name() } else { source.label() };
        let button = eg::Button::new(name)
            .shortcut_text(format!("{count} 件"))
            .selected(source == current)
            .truncate();
        if ui
            .add_sized([ui.available_width(), 28.], button)
            .on_hover_text(source.name())
            .clicked()
            && !properties::forms::composing(ui.ctx())
        {
            return Some(source);
        }
    }
    if !found {
        ui.label(subtle(if icons {
            "該当するアイコン集がありません"
        } else {
            "該当する製品がありません"
        }));
    }
    None
}

pub(super) fn picker(
    ui: &mut Ui,
    groups: &[(ProductFilter, usize)],
    current: ProductFilter,
    query: &mut String,
    icons: bool,
) -> Option<ProductFilter> {
    let response = source_button(ui, current, icons);
    if response.clicked() {
        query.clear();
    }
    let mut choice = None;
    eg::Popup::from_toggle_button_response(&response)
        .gap(3.)
        .close_behavior(eg::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(response.rect.width().max(210.) - 12.);
            let search = search_box(
                ui,
                query,
                if icons {
                    "アイコン集を検索"
                } else {
                    "製品名で検索"
                },
            );
            if response.clicked() {
                search.request_focus();
            }
            let key = product_key(query);
            eg::ScrollArea::vertical()
                .id_salt(("products", &key))
                // Popups remember their previous height. Allow the list to
                // grow back after a search matched just one product.
                .min_scrolled_height(224.)
                .max_height(224.)
                .show(ui, |ui| {
                    choice = source_list(ui, groups, current, query, icons);
                    if choice.is_some() {
                        ui.close();
                    }
                });
        });
    choice
}

impl App {
    pub(super) fn home_browser(&mut self, ui: &mut Ui) {
        use DiagramUse::*;
        use HomeSection::*;
        let mut home = self.lib.home;
        ui.spacing_mut().item_spacing.y = 4.;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            let width = ui.available_width() - 4.;
            for (section, name, icon, fraction) in [
                (Templates, "構成テンプレート", Mark::Templates, 0.63),
                (Components, "部品集", Mark::Library, 0.37),
            ] {
                let active = home.section == section;
                let w = width * fraction;
                let response = if width >= 179. {
                    choice_button(ui, w, icon, name, active)
                } else {
                    ui.spacing_mut().button_padding.x = 1.;
                    ui.add_sized(
                        [w, 29.],
                        eg::Button::new(eg::RichText::new(name).size(11.5))
                            .selected(active)
                            .truncate(),
                    )
                };
                if response.clicked() {
                    home.section = section;
                }
            }
        });
        if home.section == Templates {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                ui.spacing_mut().button_padding.x = 1.;
                let w = (ui.available_width() - 9.) / 4.;
                for diagram in [None, Some(Rough), Some(Physical), Some(Logical)] {
                    let active = home.diagram == diagram;
                    let button = eg::Button::new(
                        eg::RichText::new(diagram_name(diagram))
                            .size(if w < 40. { 11. } else { 12. })
                            .color(if active { ACCENT } else { INK }),
                    )
                    .selected(active)
                    .truncate();
                    if ui.add_sized([w, 26.], button).clicked() && !active {
                        home.diagram = diagram;
                        home.templates.selected = None;
                    }
                }
            });
        }
        let all = self.catalog.all.clone();
        let diagram = if home.section == Templates {
            home.diagram
        } else {
            None
        };
        let groups = self.catalog.home_groups(&all, home.section, diagram);
        let list = home.current_mut();
        let counts = groups
            .iter()
            .map(|(source, items)| (*source, items.len()))
            .collect::<Vec<_>>();
        if let Some(product) = picker(
            ui,
            &counts,
            list.product,
            &mut self.lib.product_query,
            false,
        ) && product != list.product
        {
            *list = HomeList {
                product,
                selected: None,
            };
        }
        let product = list.product;
        let rows = groups.iter().find(|(key, _)| *key == product);
        if rows.is_none() {
            ui.label(subtle(&format!(
                "{} に「{}」の構成はありません。",
                product.label(),
                diagram_name(diagram)
            )));
            if ui.link("製品を「すべて」に戻す").clicked() {
                *list = HomeList::default();
            }
        }
        // A remembered highlight never arms a placement on its own.
        if home != self.lib.home && matches!(self.tool, Tool::Part(_)) {
            self.use_tool(Tool::Select);
        }
        self.lib.home = home;
        let Some((_, rows)) = rows else {
            return;
        };
        eg::ScrollArea::vertical()
            .id_salt(("home", home.section, diagram, product))
            .scroll_source(eg::scroll_area::ScrollSource {
                drag: false,
                ..Default::default()
            })
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width() - 6.);
                ui.spacing_mut().item_spacing.y = 2.;
                for part in rows {
                    self.part_row(ui, part, true);
                }
            });
    }

    pub(super) fn home_caption(&self, part: &parts::Part, preview: bool) -> String {
        let filter = self.lib.home.current().product;
        let mut source = if filter == ProductFilter::All {
            self.catalog
                .products
                .iter()
                .filter(|pack| pack.members.contains(&part.id()))
                .map(|pack| ProductFilter::Product(pack.name).label())
                .filter(|name| preview || !part.name().contains(name))
                .collect::<Vec<_>>()
                .join("・")
        } else if preview {
            filter.label().to_owned()
        } else {
            String::new()
        };
        if preview {
            if source.is_empty() {
                source.push_str("標準");
            }
            let kind = if part.is_template() {
                match part.uses.first() {
                    Some(DiagramUse::Rough) => "汎用",
                    Some(DiagramUse::Physical) => "物理構成図",
                    Some(DiagramUse::Logical) => "論理構成図",
                    None => "構成テンプレート",
                }
            } else {
                "部品"
            };
            source.push_str("    ·    ");
            source.push_str(kind);
        }
        source
    }
}
