use super::*;

impl App {
    pub(super) fn object_list(&mut self, ui: &mut Ui) {
        let response = search_box(ui, &mut self.lib.find, "シート内を検索");
        if response.has_focus() {
            self.focus = Focus::Left;
        }
        if self.lib.focus_search || self.focus_next && self.focus == Focus::Left {
            self.focus = Focus::Left;
            self.focus_next = false;
            response.request_focus();
            self.lib.focus_search = false;
        }
        let width = ui.available_width();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            let tab = (width - 6.) / 4.;
            for (label, filter) in [
                ("すべて", ObjectFilter::All),
                ("機器", ObjectFilter::Devices),
                ("配線", ObjectFilter::Links),
                ("ポート", ObjectFilter::Ports),
            ] {
                if toggle(ui, label, self.lib.filter == filter, tab) {
                    self.lib.filter = filter;
                }
            }
        });
        let filter = self.lib.filter;
        if self.lib.replacing {
            let id = ui.make_persistent_id("replace");
            text_input(ui, id, |ui| {
                ui.add(
                    eg::TextEdit::singleline(&mut self.lib.replace)
                        .id(id)
                        .desired_width(f32::INFINITY)
                        .hint_text("置換後の文字列"),
                )
            });
            if ui
                .add_enabled(!self.lib.find.is_empty(), eg::Button::new("選択範囲で置換"))
                .clicked()
            {
                self.exec(Command::Replace {
                    selection: self.selection.clone(),
                    from: self.lib.find.clone(),
                    to: self.lib.replace.clone(),
                });
            }
        }
        let doc = self.edit().snapshot();
        let sheet = &doc.sheets[self.index()];
        let query = self.lib.find.to_lowercase();
        let occupied: std::collections::HashSet<_> = sheet
            .links
            .iter()
            .flat_map(|l| [&l.start, &l.end])
            .chain(
                sheet
                    .breakouts
                    .iter()
                    .flat_map(|b| b.ends().map(|leg| &leg.end)),
            )
            .filter_map(|end| Some((end.owner()?, end.port_id()?)))
            .collect();
        let mut rows = vec![];
        let mut add = |kind: &str,
                       id: Option<Id>,
                       port: Option<Id>,
                       at: Point,
                       name: &str,
                       detail: String| {
            if query.is_empty()
                || [kind, name, &detail]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&query))
            {
                rows.push((kind.to_owned(), id, port, at, name.to_owned(), detail));
            }
        };
        let detail = |preset: Option<Id>, attrs: &Attributes| {
            let mut values = doc
                .attributes(preset, attrs)
                .into_values()
                .collect::<Vec<_>>();
            if let Some(id) = preset
                && let Ok(p) = doc.preset(id)
                && !p.title_overridden(attrs)
            {
                values.insert(0, doc.preset_title(p));
            }
            values.join("  ")
        };
        for s in sheet.shapes.iter().filter(|s| match filter {
            ObjectFilter::All => true,
            ObjectFilter::Devices => matches!(s.kind, Kind::Device | Kind::Icon),
            ObjectFilter::Links => matches!(s.kind, Kind::Lag | Kind::Team | Kind::Segment),
            ObjectFilter::Ports => false,
        }) {
            let path = properties::structure::path_name(&doc, sheet, s);
            let mut info = detail(s.preset, &s.attrs);
            if let Some(parent) = s.parent.and_then(|id| sheet.shape(id).ok()) {
                info = format!(
                    "{}  {info}",
                    properties::structure::path_name(&doc, sheet, parent)
                );
            }
            if !s.ports.is_empty() {
                let free = s
                    .ports
                    .iter()
                    .filter(|p| !occupied.contains(&(s.id, p.id)))
                    .count();
                info = format!("{} ポート・空き {free}  {info}", s.ports.len());
            }
            for entry in &s.entries {
                info.push_str("  ");
                info.push_str(&doc.entry_info(entry).0);
            }
            add(
                actions::shape_name(s),
                Some(s.id),
                None,
                s.bounds.origin(),
                if s.kind == Kind::Segment {
                    &path
                } else {
                    &s.name
                },
                info,
            );
        }
        if matches!(filter, ObjectFilter::All | ObjectFilter::Links) {
            for l in &sheet.links {
                let caption = render::link_label(&doc, l);
                let mut info = format!("{}  {}", caption, detail(l.preset, &l.attrs));
                for id in &l.trunk {
                    info.push_str("  ");
                    info.push_str(&detail(Some(*id), &Attributes::new()));
                }
                let ends = format!(
                    "{} → {}",
                    properties::links::endpoint_label(&doc, sheet, &l.start),
                    properties::links::endpoint_label(&doc, sheet, &l.end)
                );
                add(
                    l.relation.title(),
                    Some(l.id),
                    None,
                    l.route.points[0],
                    if l.name.trim().is_empty() {
                        &caption
                    } else {
                        &l.name
                    },
                    format!("{ends}  {info}"),
                );
            }
            for b in &sheet.breakouts {
                add(
                    "分岐",
                    Some(b.id),
                    None,
                    b.junction,
                    &b.name,
                    format!(
                        "{}  {}",
                        b.ends()
                            .map(|leg| properties::links::endpoint_label(&doc, sheet, &leg.end))
                            .collect::<Vec<_>>()
                            .join("  /  "),
                        detail(b.preset, &b.attrs)
                    ),
                );
            }
        }
        // Keep cables close to the top even on a switch with hundreds of ports.
        if matches!(filter, ObjectFilter::All | ObjectFilter::Ports) {
            for s in sheet.shapes.iter().filter(|s| !s.ports.is_empty()) {
                let path = properties::structure::path_name(&doc, sheet, s);
                for (p, slot) in s.ports.iter().zip(s.port_layout()) {
                    add(
                        "ポート",
                        Some(s.id),
                        Some(p.id),
                        slot.bounds.origin(),
                        &p.name,
                        format!(
                            "{}  {}  {}  {}",
                            if occupied.contains(&(s.id, p.id)) {
                                "接続済み"
                            } else {
                                "空き"
                            },
                            path,
                            actions::side_name(p.side),
                            p.transceiver
                        ),
                    );
                }
            }
        }
        if filter == ObjectFilter::All && !query.is_empty() {
            for c in &sheet.cells {
                if !c.text.is_empty() {
                    add("セル", None, None, c.at, &c.text, cell_name(c.at));
                }
            }
        }
        ui.horizontal(|ui| {
            ui.label(subtle(&format!("{} 件", rows.len())));
            ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                if ui
                    .link(if self.lib.replacing {
                        "置換を閉じる"
                    } else {
                        "置換…"
                    })
                    .on_hover_text("選択範囲を置換  Ctrl+H")
                    .clicked()
                {
                    self.lib.replacing ^= true;
                }
            });
        });
        if rows.is_empty() {
            ui.label(subtle(if query.is_empty() {
                "このシートに対象はありません"
            } else {
                "一致する項目がありません"
            }));
            return;
        }
        let expanded = filter == ObjectFilter::Links;
        let height = if expanded { 62. } else { 43. };
        eg::ScrollArea::vertical()
            .scroll_source(eg::scroll_area::ScrollSource {
                drag: false,
                ..Default::default()
            })
            .id_salt(("objects", sheet.id, filter))
            .auto_shrink([false, false])
            .show_rows(ui, height, rows.len(), |ui, range| {
                for i in range {
                    let (kind, id, port, at, name, info) = &rows[i];
                    let active = id.is_some() && self.single() == *id && self.port == *port;
                    let (r, response) = ui.allocate_exact_size(
                        vec2(ui.available_width() - 6., height),
                        eg::Sense::click(),
                    );
                    let p = ui.painter_at(r);
                    if let Some(fill) = control_fill(&response, active) {
                        p.rect_filled(r, 4., fill);
                    }
                    focus_ring(&p, &response);
                    let address = cell_name(*at);
                    let extent = p.text(
                        r.right_top() + vec2(-4., 11.),
                        Align2::RIGHT_CENTER,
                        address,
                        FontId::proportional(11.),
                        MUTED,
                    );
                    let text = |y: f32, x: f32, label: &str, color, size| {
                        let mut job = eg::text::LayoutJob::simple_singleline(
                            label.replace(['\r', '\n'], " "),
                            FontId::proportional(size),
                            color,
                        );
                        let margin = if y < 20. { extent.width() + 10. } else { 4. };
                        job.wrap.max_width = (r.width() - x - margin).max(12.);
                        job.wrap.max_rows = 1;
                        let label = p.layout_job(job);
                        p.galley(
                            r.left_top() + vec2(x, y - label.size().y / 2.),
                            label,
                            color,
                        );
                    };
                    let title = if name.is_empty() { kind } else { name };
                    text(11., 5., title, if active { ACCENT } else { INK }, 13.);
                    if expanded && let Some(link) = id.and_then(|id| sheet.link(id).ok()) {
                        for (y, side, end) in [(31., "始点", &link.start), (49., "終点", &link.end)]
                        {
                            text(y, 5., side, MUTED, 11.);
                            text(
                                y,
                                35.,
                                &properties::links::endpoint_label(&doc, sheet, end),
                                INK,
                                12.,
                            );
                        }
                    } else {
                        let subtitle = if title == kind {
                            info.clone()
                        } else {
                            format!("{kind}  {info}")
                        };
                        text(31., 5., &subtitle, MUTED, 11.5);
                    }
                    if response
                        .on_hover_text(format!("{kind}  {name}\n{info}\n{}", cell_name(*at)))
                        .clicked()
                    {
                        properties::forms::AfterEdit::SearchResult {
                            id: *id,
                            port: *port,
                            at: *at,
                        }
                        .queue(ui);
                    }
                }
            });
    }
}
