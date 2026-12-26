//! Pick a child for a specific device. The palette remains the place to
//! insert a whole drawing, a standalone machine or a symbol.
use super::*;
use netcad::parts::Part;

#[derive(Copy, Clone, PartialEq, Eq, Hash)]
enum Tab {
    Suggested,
    Physical,
    Interfaces,
    Virtual,
    Storage,
    Mine,
}

fn category(catalog: &Catalog, p: &Part, root: &Shape) -> Option<Tab> {
    use ComponentKind::*;
    if catalog.custom(p.id()) {
        return Some(Tab::Mine);
    }
    if root.logical_role.is_some() {
        return Some(Tab::Interfaces);
    }
    Some(match root.component? {
        Hardware => Tab::Physical,
        Interface => Tab::Interfaces,
        Virtual | Vm | PortGroup => Tab::Virtual,
        Storage | StorageInterface | Share | Lun | Mount => Tab::Storage,
    })
}

pub(super) fn picker(
    ui: &mut Ui,
    catalog: &Catalog,
    host: Option<&Part>,
    owner: &Shape,
    mode: Mode,
) -> Option<Id> {
    ui.set_width(402.);
    let recommended = host.map_or(&[][..], |p| p.additions.as_slice());
    let default = if mode == Mode::Logical {
        Tab::Interfaces
    } else {
        Tab::Physical
    };
    let state = ui.make_persistent_id(("add-part", owner.id));
    let frame = ui.ctx().cumulative_frame_nr();
    let (mut tab, mut query) = ui
        .data(|d| d.get_temp::<(u64, Tab, String)>(state))
        .filter(|(previous, ..)| frame.saturating_sub(*previous) <= 1)
        .map(|(_, tab, text)| (tab, text))
        .unwrap_or((Tab::Suggested, String::new()));
    let mut entries: Vec<_> = catalog
        .all
        .parts
        .iter()
        .filter_map(|p| {
            let root = p.attachment_root()?;
            let priority = recommended.iter().position(|&id| id == p.id());
            let group = category(catalog, p, root);
            (priority.is_some() || group.is_some()).then_some((p, group, priority))
        })
        .collect();
    if tab == Tab::Suggested && !entries.iter().any(|(_, _, n)| n.is_some()) {
        tab = default;
    }

    let product = host.and_then(|p| catalog.product(p.id()));
    ui.horizontal(|ui| {
        ui.label(subtle("追加先"));
        ui.add(eg::Label::new(emphasis(&owner.name)).truncate());
        if let Some(title) = product {
            ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                ui.label(subtle(title));
            });
        }
    });
    library::search_box(ui, &mut query, "部品名・製品名で検索");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        ui.spacing_mut().button_padding.x = 6.;
        for (kind, label) in [
            (Tab::Suggested, "おすすめ"),
            (Tab::Physical, "物理部品"),
            (Tab::Interfaces, "論理 IF"),
            (Tab::Virtual, "仮想化"),
            (Tab::Storage, "ストレージ"),
            (Tab::Mine, "マイ部品"),
        ] {
            if !entries.iter().any(|(_, group, n)| {
                if kind == Tab::Suggested {
                    n.is_some()
                } else {
                    *group == Some(kind)
                }
            }) {
                continue;
            }
            if ui
                .selectable_label(query.trim().is_empty() && kind == tab, label)
                .clicked()
            {
                tab = kind;
                query.clear();
            }
        }
    });
    ui.separator();
    let term = query.trim().to_lowercase();
    if term.is_empty() {
        entries.retain(|(_, group, priority)| {
            if tab == Tab::Suggested {
                priority.is_some()
            } else {
                *group == Some(tab)
            }
        });
        entries.sort_by_key(|(_, _, priority)| priority.unwrap_or(usize::MAX));
    } else {
        // Search across tabs, including product aliases. Do not show a
        // template which happens to contain a matching module.
        let matches: std::collections::HashSet<_> = catalog
            .search(&catalog.all, &term)
            .iter()
            .map(|(p, _)| p.id())
            .collect();
        entries.retain(|(p, _, _)| matches.contains(&p.id()));
        entries.sort_by_cached_key(|(p, _, priority)| {
            let name = p.name().to_lowercase();
            (name != term, !name.contains(&term), priority.is_none())
        });
    }
    ui.data_mut(|d| d.insert_temp(state, (frame, tab, query)));
    eg::ScrollArea::vertical()
        .id_salt((owner.id, tab, term))
        .max_height(if ui.ctx().content_rect().height() < 680. {
            198.
        } else {
            270.
        })
        .show(ui, |ui| {
            if entries.is_empty() {
                ui.label(subtle("一致する部品がありません"));
            }
            for (p, _, _) in entries {
                let hint =
                    if let Some(source) = catalog.product(p.id()).filter(|s| Some(*s) != product) {
                        source.to_owned()
                    } else if let [s] = p.drawing.shapes.as_slice()
                        && s.ports.len() > 1
                        && !p.name().contains("ポート")
                    {
                        format!("{} ポート", s.ports.len())
                    } else if catalog.custom(p.id()) {
                        p.category.clone()
                    } else {
                        String::new()
                    };
                let response = ui
                    .push_id(p.id(), |ui| {
                        ui.add_sized(
                            [ui.available_width(), 28.],
                            eg::Button::new(p.name())
                                .truncate()
                                .right_text(subtle(&hint)),
                        )
                    })
                    .inner;
                if response
                    .on_hover_ui(|ui| {
                        ui.set_width(234.);
                        ui.label(emphasis(p.name()));
                        catalog::preview(ui, p, 145.);
                    })
                    .clicked()
                {
                    return Some(p.id());
                }
            }
            None
        })
        .inner
}
