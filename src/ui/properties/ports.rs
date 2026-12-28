use super::*;
use forms::side_select;

pub(super) fn used_ports(sheet: &Sheet, shape: Id) -> std::collections::HashSet<Id> {
    sheet
        .links
        .iter()
        .flat_map(|l| [&l.start, &l.end])
        .chain(
            sheet
                .breakouts
                .iter()
                .flat_map(|b| b.ends().map(|e| &e.end)),
        )
        .filter(|e| e.owner() == Some(shape))
        .filter_map(Endpoint::port_id)
        .collect()
}

impl PortRow {
    pub fn quantity(&self, editing: bool) -> Result<u16> {
        let min = u16::from(!editing);
        geometry::halfwidth_digits(&self.count)
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|n| (min..=MAX_PORTS as u16).contains(n))
            .ok_or_else(|| {
                Error::invalid(format!(
                    "ポート数は {min}～{MAX_PORTS} の整数で入力してください"
                ))
            })
    }

    pub fn names(&self, editing: bool) -> Result<Vec<String>> {
        let count = self.quantity(editing)?;
        if count == 0 {
            return Ok(vec![]);
        }
        geometry::port_series(&self.prefix, &self.start, count)
    }

    pub fn from_shape(s: &Shape, row: u32) -> Self {
        let group = s.ports.iter().filter(|p| p.row == row).collect::<Vec<_>>();
        let Some(first) = group.first() else {
            return Self::default();
        };
        // A manually named port (e.g. "uplink2") must not change the
        // numbering of the other ports when the row is extended.
        let mut series = std::collections::BTreeMap::new();
        for (i, p) in group.iter().enumerate() {
            let head = p.name.trim_end_matches(|c: char| c.is_ascii_digit());
            let tail = &p.name[head.len()..];
            if let Some(n) = tail
                .parse::<u64>()
                .ok()
                .and_then(|v| v.checked_sub(i as u64))
            {
                let entry = series.entry((head, n)).or_insert((0usize, i, tail.len()));
                entry.0 += 1;
            }
        }
        let (prefix, start) = if let Some(((head, n), (_, _, width))) = series
            .into_iter()
            .max_by_key(|(_, (count, i, _))| (*count, std::cmp::Reverse(*i)))
        {
            // Keep a slot/module prefix in the start field, including leading zeros.
            let prefix =
                head.trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '/' | '／'));
            let slot = &head[prefix.len()..];
            (prefix.to_owned(), format!("{slot}{n:0width$}"))
        } else {
            (first.name.clone(), "1".into())
        };
        Self {
            side: first.side,
            prefix,
            start,
            count: group.len().to_string(),
        }
    }
    /// Keep existing slots, including deliberate duplicates. Only a colliding
    /// addition needs a spare number from the same generated series.
    pub fn keep_names(s: &Shape, row: u32, names: &mut [String]) -> bool {
        let old: Vec<_> = s
            .ports
            .iter()
            .filter(|p| p.row == row)
            .take(names.len())
            .collect();
        let taken: std::collections::HashSet<_> = old.iter().map(|p| p.name.trim()).collect();
        let (kept, extra) = names.split_at_mut(old.len());
        let mut spare = kept
            .iter()
            .rev()
            .filter(|name| !taken.contains(name.trim()));
        let mut adjusted = false;
        for name in extra {
            if taken.contains(name.trim()) {
                // Each collision in the suffix frees at least one slot in
                // the prefix because the generated series has unique names.
                name.clone_from(spare.next().expect("unused number in the same row"));
                adjusted = true;
            }
        }
        for (name, port) in kept.iter_mut().zip(old) {
            name.clone_from(&port.name);
        }
        adjusted
    }

    pub fn update(&self, s: &Shape, row: u32, renumber: bool) -> Result<Vec<Port>> {
        let mut names = self.names(true)?;
        if !renumber {
            Self::keep_names(s, row, &mut names);
        }
        let mut ports = vec![];
        let mut i = 0;
        let mut insert = None;
        let old_side = Self::from_shape(s, row).side;
        for p in &s.ports {
            if p.row != row {
                ports.push(p.clone());
                continue;
            }
            if let Some(name) = names.get(i) {
                let mut port = p.clone();
                if old_side != self.side {
                    port.side = self.side;
                }
                port.name.clone_from(name);
                ports.push(port);
                insert = Some(ports.len());
            }
            i += 1;
        }
        let at = insert.unwrap_or(ports.len());
        ports.splice(
            at..at,
            names.into_iter().skip(i).map(|name| Port {
                id: Id::new_v4(),
                name,
                side: self.side,
                row,
                ..Default::default()
            }),
        );
        Ok(ports)
    }
}
impl App {
    pub(super) fn port_fields(&mut self, ui: &mut Ui, s: &Shape, pid: Id) {
        let Some(i) = s.ports.iter().position(|p| p.id == pid) else {
            return;
        };
        let doc = self.edit().snapshot();
        let sheet = &doc.sheets[self.index()];
        if ui
            .link(structure::path_name(&doc, sheet, s))
            .on_hover_text("機器を選択")
            .clicked()
        {
            AfterEdit::inspect(ui, s.id, None, false);
        }
        self.connection_list(ui, sheet, s.id, Some(pid));
        let mut ports = s.ports.clone();
        let p = &mut ports[i];
        if let Some(name) = forms::field(ui, "名称", &p.name, false) {
            p.name = name;
        }
        ui.horizontal(|ui| {
            ui.add_sized(
                [56., 24.],
                eg::Label::new(subtle("配置面")).halign(eg::Align::Min),
            );
            side_select(ui, "side", &mut p.side);
        });
        ui.label(subtle("トランシーバー"));
        if let Some(value) = forms::field(ui, "", &p.transceiver, false) {
            p.transceiver = value;
        }
        ui.checkbox(&mut p.show_transceiver, "ポート名に併記");
        let side = p.side;
        ui.horizontal_wrapped(|ui| {
            let prev = (0..i).rev().find(|&k| ports[k].side == side);
            let next = (i + 1..ports.len()).find(|&k| ports[k].side == side);
            if ui
                .add_enabled(prev.is_some(), eg::Button::new("前へ"))
                .clicked()
                && let Some(k) = prev
            {
                ports.swap(i, k)
            }
            if ui
                .add_enabled(next.is_some(), eg::Button::new("後へ"))
                .clicked()
                && let Some(k) = next
            {
                ports.swap(i, k)
            }
            if ui.button("削除").clicked() {
                ports.remove(i);
            }
        });
        if ports != s.ports {
            self.exec(Command::SetPorts {
                shape: s.id,
                ports,
                confirm: false,
            });
        }
    }
    pub(super) fn ports(&mut self, ui: &mut Ui, s: &Shape) {
        let used = used_ports(self.sheet(), s.id);
        ui.separator();
        let free = s.ports.len().saturating_sub(used.len());
        ui.label(emphasis(&format!("空き {free} / {}", s.ports.len())))
            .on_hover_text(format!(
                "{} ポートのうち {free} ポートが未接続",
                s.ports.len()
            ));
        let rows = s
            .ports
            .iter()
            .map(|p| p.row)
            .collect::<std::collections::BTreeSet<_>>();
        for row in rows {
            let spec = PortRow::from_shape(s, row);
            let name = spec.prefix.trim();
            let label = if name.is_empty() {
                format!("{}面  {} ポート", side_name(spec.side), spec.count)
            } else {
                format!("{}面  {name} × {}", side_name(spec.side), spec.count)
            };
            ui.push_id(row, |ui| {
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [(ui.available_width() - 75.).max(60.), 23.],
                        eg::Label::new(subtle(&label))
                            .halign(eg::Align::Min)
                            .truncate(),
                    )
                    .on_hover_text(&label);
                    if ui
                        .small_button("一括編集")
                        .on_hover_text("この列のポート名・数・配置面をまとめて変更")
                        .clicked()
                    {
                        self.modal(Dialog::EditRow(s.id, row, spec, false));
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(3., 3.);
                    for port in s.ports.iter().filter(|p| p.row == row) {
                        let occupied = used.contains(&port.id);
                        let status = if occupied { "接続済み" } else { "空き" };
                        let button = eg::Button::new(eg::RichText::new(&port.name).size(12.))
                            .min_size(vec2(23., 24.))
                            .truncate()
                            .selected(occupied);
                        ui.spacing_mut().button_padding = vec2(3., 3.);
                        let response = ui.add(button);
                        if occupied {
                            ui.painter().circle_filled(
                                response.rect.right_top() + vec2(-4., 4.),
                                2.,
                                ACCENT,
                            );
                        }
                        if response
                            .on_hover_text(format!(
                                "{}  ·  {status}\n「線を引く」を選んでポートを接続\n{}+ドラッグでポートを並べ替え",
                                port.label(), if cfg!(target_os = "macos") { "Option" } else { "Alt" }
                            ))
                            .clicked()
                        {
                            AfterEdit::inspect(ui, s.id, Some(port.id), false);
                        }
                    }
                });
            });
        }
    }
}
