//! Shared physical and logical definition table. Widgets only edit draft rows.
use super::*;

fn review(ui: &mut Ui, table: &Wizard) {
    let width = ui.available_width() - ui.spacing().item_spacing.x * 2. - 8.;
    let line = |ui: &mut Ui, columns: [eg::RichText; 3]| {
        ui.horizontal_top(|ui| {
            for (text, ratio) in columns.into_iter().zip([0.22, 0.39, 0.39]) {
                let cell = (width * ratio).floor();
                ui.allocate_ui_with_layout(
                    vec2(cell, 21.),
                    eg::Layout::top_down(eg::Align::Min),
                    |ui| {
                        ui.set_width(cell);
                        ui.add(eg::Label::new(text).wrap());
                    },
                );
            }
        });
    };
    line(ui, ["変更対象", "変更前", "変更後"].map(subtle));
    for [scope, before, after] in &table.review {
        ui.separator();
        line(
            ui,
            [
                emphasis(scope),
                eg::RichText::new(before),
                eg::RichText::new(after).color(ACCENT),
            ],
        );
    }
    if table
        .pages()
        .iter()
        .flat_map(|p| &p.saved)
        .any(|r| r.changed() && !r.remove)
    {
        ui.add_space(6.);
        ui.label(subtle(
            "登録済みの定義は参照先と凡例に反映します。各線で個別に指定した値は維持します。",
        ));
    }
}

pub(in crate::ui::dialogs) fn heading(ui: &mut Ui, wizard: &mut Wizard, title: eg::RichText) {
    if !wizard.review.is_empty() {
        ui.label(title);
        return;
    }
    ui.horizontal(|ui| {
        ui.set_min_height(36.);
        ui.label(title);
        divider(ui);
        for cat in [Category::Physical, Category::Network] {
            let selected = wizard.current.category == cat;
            let changed = if selected {
                wizard.current.changes()
            } else {
                wizard.other.changes()
            };
            if toggle(ui, name(cat), selected, 90.) && !selected {
                // Flush any final IME commit in the old page before swapping.
                wizard.switch_tab = true;
            }
            if changed != 0 {
                let pos = ui.cursor().min;
                ui.painter().circle_filled(
                    pos - vec2(ui.spacing().item_spacing.x + 8., -8.),
                    2.5,
                    ACCENT,
                );
            }
        }
        let page = &mut wizard.current;
        if page.saved.len() + page.used.len() > 6 {
            ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
                ui.allocate_ui_with_layout(
                    vec2(214., 36.),
                    eg::Layout::top_down(eg::Align::Min),
                    |ui| {
                        let hint = if page.category == Category::Network {
                            "VLAN・用途を検索"
                        } else {
                            "速度・媒体を検索"
                        };
                        library::search_box(ui, &mut page.query, hint);
                    },
                );
            });
        }
    });
}

const GAP: f32 = 6.;
const SOURCE: f32 = 78.;
const COLOR: f32 = 50.;
const PATTERN: f32 = 110.;
const WEIGHT: f32 = 49.;
const REMOVE: f32 = 25.;

fn pattern(ui: &mut Ui, sample: &Style, target: &mut Style, wires: bool, mixed: bool) -> bool {
    let label = if sample.dashed == Some(true) {
        "破線"
    } else if wires && sample.width.is_some_and(|v| v >= 4) {
        "太線"
    } else {
        "実線"
    };
    let r = if mixed {
        ui.add_sized(
            [ui.available_width(), 27.],
            eg::Button::new("混在").frame(false),
        )
        .on_hover_text("線種を選ぶと、この行の配線をまとめて変更します")
    } else {
        forms::wire_choice(ui, label, "", sample, false).on_hover_text("線種を変更")
    };
    let p = ui.painter();
    p.rect_stroke(
        r.rect,
        4.,
        (
            1.,
            if r.hovered() {
                ACCENT
            } else {
                ui.visuals().widgets.inactive.bg_stroke.color
            },
        ),
        eg::StrokeKind::Inside,
    );
    glyph(
        p,
        Mark::Down,
        r.rect.right_center() - vec2(12., 0.),
        12.,
        MUTED,
    );
    let mut picked = false;
    eg::Popup::menu(&r).show(|ui| {
        ui.set_width(if wires { 222. } else { 148. });
        ui.horizontal(|ui| {
            picked = line_pattern(ui, sample, target, wires);
        });
        if picked {
            ui.close();
        }
    });
    picked
}

struct Columns {
    fields: Vec<(&'static str, &'static str, f32)>,
}
impl Columns {
    fn new(width: f32, category: Category) -> Self {
        let space = width - SOURCE - COLOR - PATTERN - WEIGHT - REMOVE - 12. - 7. * GAP;
        let fields = if category == Category::Physical {
            let usable = space - GAP;
            let w = (usable * 0.21).floor();
            let standard = (usable * 0.30).floor();
            vec![
                ("speed", "速度", w),
                ("medium", "媒体", w),
                ("standard", "接続規格", standard),
                ("name", "名前（任意）", usable - 2. * w - standard),
            ]
        } else {
            let vlan = (space * 0.20).floor();
            let purpose = (space * 0.35).floor();
            vec![
                ("vlan", "VLAN ID", vlan),
                ("name", "用途", purpose),
                ("subnet", "サブネット", space - vlan - purpose),
            ]
        };
        Self { fields }
    }
    fn header(&self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let mut title = |name: &str, width| {
                ui.add_sized([width, 22.], eg::Label::new(subtle(name)));
            };
            title("区分", SOURCE);
            for &(_, label, w) in &self.fields {
                title(label, w);
            }
            title("線の色", COLOR);
            title("線種", PATTERN);
            title("線幅", WEIGHT);
        });
    }

    fn edit(
        &self,
        ui: &mut Ui,
        p: &mut Preset,
        source: Source,
        focus: bool,
        focused: &mut bool,
    ) -> bool {
        let id = eg::Id::new(("network-row", p.id));
        let physical = p.category == Category::Physical;
        let new = matches!(source, Source::New(_));
        let local = matches!(source, Source::Sheet(..));
        let label = match source {
            Source::Pending => "作図中".into(),
            Source::New(i) => format!("新規 {}", i + 1),
            Source::Sheet(n, ..) => format!("使用中 {n}件"),
            Source::Saved => "登録済み".into(),
        };
        let hint = match source {
            Source::Pending => {
                "作図中の設定は登録しません。入力を変えると新しい定義として登録します"
            }
            Source::New(_) => "この文書に登録して、すべてのシートで使えます",
            Source::Sheet(..) => "このシートで同じ設定を使う配線や LAN をまとめて変更します",
            Source::Saved => "この文書でこの定義を参照する配線や凡例を変更します",
        };
        let label = if new {
            eg::RichText::new(label).color(ACCENT).strong()
        } else {
            subtle(&label)
        };
        ui.add_sized([SOURCE, 26.], eg::Label::new(label))
            .on_hover_text(hint);
        for (index, &(key, _, width)) in self.fields.iter().enumerate() {
            if physical && local && key == "name" {
                ui.add_sized([width, 26.], eg::Label::new(subtle("—")))
                    .on_hover_text("名前は登録済みの定義に付けられます");
                continue;
            }
            let suggested;
            let placeholder = if physical && key == "name" {
                suggested = physical_name(p);
                if !new {
                    ""
                } else if suggested.is_empty() {
                    "自動"
                } else {
                    &suggested
                }
            } else if !new {
                ""
            } else {
                match key {
                    "vlan" => "例 100",
                    "name" => "例 管理",
                    "subnet" => "例 192.0.2.0/24",
                    "speed" => "例 10GbE",
                    "medium" => "例 光",
                    "standard" => "例 10GBASE-SR",
                    _ => "",
                }
            };
            let value = if key == "name" {
                p.name.as_str()
            } else {
                p.attrs.get(key).map(String::as_str).unwrap_or("")
            };
            let (response, change) = forms::live_field(ui, id.with(key), value, width, placeholder);
            // The old field can keep keyboard focus until mouse-up. Only
            // a focus change should override the row selected on mouse-down.
            *focused |= response.gained_focus();
            if focus && index == 0 {
                response.request_focus();
                response.scroll_to_me_animation(None, eg::style::ScrollAnimation::none());
            }
            if !value.is_empty() {
                response.on_hover_text(value);
            }
            if let Some(mut v) = change {
                if key == "name" {
                    p.name = v;
                } else {
                    if (physical || key == "vlan")
                        && let std::borrow::Cow::Owned(s) = geometry::halfwidth_digits(&v)
                    {
                        v = s;
                    }
                    if v.is_empty() {
                        p.attrs.remove(key);
                    } else {
                        p.attrs.insert(key.into(), v);
                    }
                }
            }
        }
        let sample = p.preview_style();
        let layout = eg::Layout::left_to_right(eg::Align::Center);
        ui.allocate_ui_with_layout(vec2(COLOR, 27.), layout, |ui| {
            if let Some(color) =
                forms::color_button(ui, sample.stroke.as_deref().unwrap_or(render::EDGE), false)
            {
                p.style.stroke = Some(color);
            }
        });
        let (wires, mixed) = match source {
            Source::Sheet(_, wires, mixed) => (wires, mixed),
            _ => (true, Mixed::default()),
        };
        let picked = ui
            .allocate_ui_with_layout(vec2(PATTERN, 27.), layout, |ui| {
                pattern(ui, &sample, &mut p.style, wires, mixed.any())
            })
            .inner;
        if wires && mixed.width && !picked {
            ui.add_sized([WEIGHT, 26.], eg::Label::new(subtle("—")))
                .on_hover_text("線幅が異なります。線種を選ぶと幅をそろえられます");
        } else if wires {
            let mut width = p.style.width.unwrap_or(2);
            if ui
                .add_sized(
                    [WEIGHT, 26.],
                    eg::DragValue::new(&mut width).range(1..=16).suffix(" px"),
                )
                .changed()
            {
                p.style.width = Some(width);
            }
        } else {
            ui.add_sized([WEIGHT, 26.], eg::Label::new(subtle("—")))
                .on_hover_text("LAN の幅は図面で個別に変更します");
        }
        picked
    }
}

#[derive(Clone, Copy)]
enum Source {
    Pending,
    New(usize),
    Sheet(usize, bool, Mixed),
    Saved,
}

#[derive(Clone, Copy)]
enum Row {
    New(usize),
    Used(usize),
    Saved(usize),
}

impl Table {
    fn row(&self, r: Row) -> &Preset {
        match r {
            Row::New(i) => &self.additions[i],
            Row::Used(i) => &self.used[i].draft,
            Row::Saved(i) => &self.saved[i].draft,
        }
    }

    fn visible(&self, doc: &Document) -> Vec<Row> {
        let query = self.query.trim().to_lowercase();
        let mut rows = (0..self.additions.len()).map(Row::New).collect::<Vec<_>>();
        for (i, item) in self.used.iter().enumerate() {
            if query.is_empty() || library::preset_match(doc, &item.original, &query) {
                rows.push(Row::Used(i));
            }
        }
        for (i, item) in self.saved.iter().enumerate() {
            if query.is_empty()
                || library::preset_match(
                    doc,
                    doc.preset(item.draft.id).unwrap_or(&item.initial),
                    &query,
                )
            {
                rows.push(Row::Saved(i));
            }
        }
        rows
    }

    fn grid(&mut self, ui: &mut Ui, doc: &Document, first: bool) {
        let cols = Columns::new(ui.available_width(), self.category);
        cols.header(ui);
        ui.spacing_mut().item_spacing.y = 3.;
        let rows = self.visible(doc);
        let request = self.focus.take().or_else(|| first.then_some(self.active));
        if !rows.iter().any(|&r| self.row(r).id == self.active) {
            self.active = Id::nil();
        }
        let pending = self.pending().map(|r| r.id);
        // Keep the search box and footer stationary while narrowing the list.
        const HEIGHT: f32 = 36.;
        let stride = HEIGHT + ui.spacing().item_spacing.y;
        let visible = ((ui.ctx().content_rect().height() - 285.) / stride)
            .floor()
            .clamp(3., 9.)
            .min((self.additions.len() + self.saved.len() + self.used.len()).max(1) as f32);
        let mut scroll = eg::ScrollArea::vertical()
            .max_height(visible * stride - ui.spacing().item_spacing.y)
            .auto_shrink([false, false])
            .id_salt(("definition-list", self.id));
        if let Some(target) = request
            && let Some(i) = rows.iter().position(|&r| self.row(r).id == target)
        {
            scroll = scroll.vertical_scroll_offset((i as f32 + 1. - visible).max(0.) * stride);
        }
        let mut remove = None;
        let count = self.additions.len();
        let no_matches = !self.query.is_empty() && rows.len() == count;
        scroll.show_rows(
            ui,
            HEIGHT,
            rows.len() + usize::from(no_matches),
            |ui, range| {
                for i in range {
                    let Some(&row) = rows.get(i) else {
                        ui.label(subtle("一致する定義がありません"));
                        continue;
                    };
                    let id = self.row(row).id;
                    let selected = id == self.active;
                    let focus = request == Some(id);
                    let (draft, source, pattern, changed, deleted) = match row {
                        Row::New(index) => (
                            &mut self.additions[index],
                            if pending == Some(id) {
                                Source::Pending
                            } else {
                                Source::New(index)
                            },
                            None,
                            false,
                            false,
                        ),
                        Row::Used(index) => {
                            let r = &mut self.used[index];
                            let changed = r.changed();
                            let mixed = if r.pattern_chosen {
                                Mixed::default()
                            } else {
                                r.mixed
                            };
                            (
                                &mut r.draft,
                                Source::Sheet(r.ids.len(), r.has_wires, mixed),
                                Some(&mut r.pattern_chosen),
                                changed,
                                false,
                            )
                        }
                        Row::Saved(index) => {
                            let r = &mut self.saved[index];
                            let changed = r.changed();
                            (&mut r.draft, Source::Saved, None, changed, r.remove)
                        }
                    };
                    let (area, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), HEIGHT),
                        eg::Sense::hover(),
                    );
                    let plain = !selected
                        && !changed
                        && !matches!(row, Row::New(_))
                        && !ui.rect_contains_pointer(area);
                    if selected || changed {
                        let p = ui.painter();
                        p.rect_filled(area, 4., if selected { HOVER } else { ACTIVE });
                        p.rect_filled(
                            eg::Rect::from_min_size(area.min, vec2(3., HEIGHT)),
                            1.,
                            if deleted { DANGER } else { ACCENT },
                        );
                    }
                    if !selected && !changed {
                        ui.painter()
                            .hline(area.x_range(), area.bottom() + 1., (1., HOVER));
                    }
                    let mut focused = false;
                    {
                        let ui = &mut ui.new_child(
                            eg::UiBuilder::new()
                                .id_salt(id)
                                .max_rect(area)
                                .layout(eg::Layout::left_to_right(eg::Align::Center)),
                        );
                        if plain {
                            let visuals = ui.visuals_mut();
                            visuals.extreme_bg_color = Color::TRANSPARENT;
                            visuals.widgets.inactive.bg_stroke = eg::Stroke::NONE;
                            visuals.widgets.inactive.weak_bg_fill = Color::TRANSPARENT;
                        }
                        if deleted {
                            ui.disable();
                        }
                        if cols.edit(ui, draft, source, focus, &mut focused)
                            && let Some(pattern) = pattern
                        {
                            *pattern = true;
                            if matches!(source, Source::Sheet(_, true, _)) {
                                draft.style.width.get_or_insert(2);
                            }
                        }
                        if let Row::New(i) = row
                            && count > 1
                            && ui
                                .add_sized([REMOVE, 27.], eg::Button::new("×").frame(false))
                                .on_hover_text("この行を削除")
                                .clicked()
                        {
                            remove = Some(i);
                        }
                    }
                    if focused
                        || (ui.rect_contains_pointer(area)
                            && ui.input(|i| i.pointer.primary_pressed()))
                    {
                        self.active = id;
                    }
                }
            },
        );
        if let Some(i) = remove {
            self.additions.remove(i);
            self.active = self.additions[i.min(self.additions.len() - 1)].id;
        }
    }

    fn append(&mut self, p: Preset) {
        self.active = p.id;
        self.focus = Some(p.id);
        self.additions.push(p);
    }

    fn row_actions(&mut self, ui: &mut Ui, doc: &Document, other: &Table) {
        ui.horizontal(|ui| {
            if ui.button("＋ 行を追加").clicked() {
                self.append(blank(self.category));
            }
            if let Some(usage) = self.used.iter_mut().find(|r| r.draft.id == self.active) {
                ui.separator();
                ui.checkbox(&mut usage.register, "文書に登録")
                    .on_hover_text("この設定を登録し、他のシートでも使えるようにします");
            } else if let Some(s) = self.saved.iter_mut().find(|r| r.draft.id == self.active) {
                ui.separator();
                let refs = doc.references(s.draft.id);
                if s.remove {
                    if ui.button("取り消す").clicked() {
                        s.remove = false;
                    }
                    ui.label(subtle("削除予定"));
                } else if ui.button("別名で登録").clicked() {
                    let mut copy = clean(s.draft.clone());
                    copy.id = Id::new_v4();
                    copy.name.push_str(" のコピー");
                    s.draft.clone_from(&s.initial);
                    self.pick = false;
                    if self.additions.last().is_some_and(empty) {
                        self.additions.pop();
                    }
                    self.append(copy);
                } else {
                    if refs.is_empty() && ui.button("削除").clicked() {
                        s.remove = true;
                    }
                    if !refs.is_empty() {
                        let refs = format!("参照シート　{}", refs.join("、"));
                        ui.add(eg::Label::new(subtle(&refs)).truncate())
                            .on_hover_text(refs);
                    }
                }
            } else if self.changes() == 0 {
                let count = other.changes();
                if count > 0 {
                    ui.label(subtle(&format!(
                        "{}に{count}件の変更があります",
                        name(other.category)
                    )));
                    return;
                }
                ui.label(subtle(if !self.used.is_empty() {
                    "使用中はこのシート、登録済みは参照先すべてに反映"
                } else if self.category == Category::Physical {
                    "名前は速度・媒体・接続規格から自動入力"
                } else {
                    "VLAN ID か用途を入力してください"
                }));
            }
        });
    }
}

pub(in crate::ui::dialogs) fn editor(
    ui: &mut Ui,
    doc: &Document,
    wizard: &mut Wizard,
    first: bool,
) -> bool {
    if !wizard.review.is_empty() {
        review(ui, wizard);
        return true;
    }
    ui.spacing_mut().item_spacing.x = GAP;
    let table = &mut wizard.current;
    table.grid(ui, doc, first);
    ui.add_space(5.);
    table.row_actions(ui, doc, &wizard.other);
    if std::mem::take(&mut wizard.switch_tab) && !forms::composing(ui.ctx()) {
        std::mem::swap(&mut wizard.current, &mut wizard.other);
        wizard.current.focus = Some(wizard.current.active);
        ui.ctx().request_repaint();
    }
    wizard.sync_seed();
    let pages = wizard.pages();
    let edits = pages.iter().map(|p| p.edits()).sum::<usize>();
    let count = pages.iter().map(|p| p.additions().count()).sum::<usize>();
    wizard.submit = if edits > 0 {
        "変更を保存".into()
    } else if count > 1 {
        format!("{count}件を登録")
    } else {
        "登録".into()
    };
    if edits + count == 0 {
        return false;
    }
    if let Err(message) = wizard.validate(doc) {
        ui.colored_label(DANGER, message);
        return false;
    }
    !forms::composing(ui.ctx())
}
