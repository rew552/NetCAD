use super::*;
use eg::Key;

#[derive(Clone, Default)]
struct Draft {
    value: String,
    composing: bool,
}

// A click can blur a field and trigger another action in the same frame.
// Commit to the original target before navigating or applying a command.
#[derive(Clone)]
pub(in crate::ui) enum AfterEdit {
    Save(bool),
    Open,
    Recovery,
    Request(Next),
    Export(&'static str),
    Apply(Box<Command>),
    Inspect {
        id: Id,
        port: Option<Id>,
        reveal: bool,
    },
    RenameSheet(Id, String),
    SearchResult {
        id: Option<Id>,
        port: Option<Id>,
        at: Point,
    },
    AddSheet,
    ToggleInspector,
    Definitions(Option<Category>),
    FontToggle(Key),
    Relation(Id, Relation),
    Preset(Id),
    ToggleDrawings,
    NextUnresolved,
    SelectObjects(bool),
    Mode(Mode),
    History(bool),
    Legend,
}

impl AfterEdit {
    pub(in crate::ui) fn apply(ui: &Ui, command: Command) {
        Self::Apply(Box::new(command)).queue(ui);
    }

    pub(super) fn inspect(ui: &Ui, id: Id, port: Option<Id>, reveal: bool) {
        Self::Inspect { id, port, reveal }.queue(ui);
    }

    pub(in crate::ui) fn queue(self, ui: &Ui) {
        ui.data_mut(|d| d.get_temp_mut_or_default::<Finish>(finish_id()).action = Some(self));
    }
}

#[derive(Clone, Default)]
struct Finish {
    action: Option<AfterEdit>,
    draft: Option<(eg::Id, Draft)>,
}

pub(in crate::ui) fn composing(ctx: &Context) -> bool {
    ctx.memory(|m| m.focused())
        .and_then(|id| ctx.data(|d| d.get_temp::<Draft>(id)))
        .is_some_and(|d| d.composing)
}

/// The key that accepts an IME candidate can precede its Commit by
/// several frames. Do not move focus, insert a newline or edit the sheet.
pub(in crate::ui) fn ime_input(
    ctx: &Context,
    id: eg::Id,
    value: &str,
    composing: &mut bool,
) -> bool {
    use eg::{
        Event::Ime,
        ImeEvent::{Commit, Disabled, Preedit},
    };
    // TextEdit replaces the selection as soon as a reading appears.
    // Keep only the displaced text for the duration of this conversion.
    let key = id.with("ime-selection");
    let mut selected = if *composing {
        ctx.data_mut(|d| d.remove_temp::<String>(key))
    } else if ctx.input(|i| {
        i.events
            .iter()
            .any(|e| matches!(e, Ime(Preedit(s)) if !s.is_empty()))
    }) {
        eg::text_edit::TextEditState::load(ctx, id)
            .and_then(|s| s.cursor.char_range())
            .map(|r| r.as_sorted_char_range())
            .filter(|r| !r.is_empty())
            .map(|r| eg::TextBuffer::char_range(&value, r).to_owned())
    } else {
        None
    };
    let mut guard = *composing;
    ctx.input_mut(|i| {
        let mut cancelled = None;
        for (index, event) in i.events.iter().enumerate() {
            match event {
                Ime(Preedit(s)) if !s.is_empty() => {
                    guard = true;
                    *composing = true;
                }
                Ime(Disabled | Preedit(_)) => {
                    if *composing {
                        cancelled = Some(index);
                    }
                    guard = true;
                    *composing = false;
                }
                Ime(Commit(_)) => {
                    cancelled = None;
                    guard = true;
                    *composing = false;
                }
                _ => {}
            }
        }
        // Some native IMEs send only Disabled. Leave the restored text
        // selected so a delayed Commit still replaces it once.
        if let Some(index) = cancelled {
            let original = selected.take().unwrap_or_default();
            if let Ime(Preedit(text)) = &mut i.events[index] {
                *text = original;
            } else {
                i.events.insert(index, Ime(Preedit(original)));
            }
        }
        if guard {
            i.events.retain(|ev| {
                !matches!(
                    ev,
                    eg::Event::Key {
                        key: Key::Escape
                            | Key::Enter
                            | Key::Tab
                            | Key::ArrowLeft
                            | Key::ArrowRight
                            | Key::ArrowUp
                            | Key::ArrowDown
                            | Key::Backspace
                            | Key::Delete,
                        ..
                    }
                )
            });
        }
    });
    if *composing && let Some(text) = selected {
        ctx.data_mut(|d| d.insert_temp(key, text));
    }
    if guard {
        ctx.memory_mut(|m| {
            m.move_focus(eg::FocusDirection::None);
            if m.had_focus_last_frame(id) && m.focused().is_none() {
                m.request_focus(id);
            }
        });
    }
    guard
}

/// egui routes Escape and Tab before TextEdit sees the current frame.
/// Let the IME use them until a Commit or an empty Preedit arrives.
pub(in crate::ui) fn hold_ime_focus(
    response: &eg::Response,
    before: Option<eg::text_edit::TextEditState>,
) {
    // On a click outside, egui collapses the preedit selection before the
    // widget can regain focus. Commit must still replace that exact range.
    if response.lost_focus()
        && let Some(state) = before
    {
        state.store(&response.ctx, response.id);
        response.request_focus();
    }
    response.ctx.memory_mut(|m| {
        m.set_focus_lock_filter(
            response.id,
            eg::EventFilter {
                escape: true,
                tab: true,
                horizontal_arrows: true,
                vertical_arrows: true,
            },
        )
    });
}

pub(in crate::ui) fn hold_editor(ctx: &Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(eg::Id::new("hold-editor")))
        .unwrap_or(false)
}

/// egui blurs an editor on click before processing its text. If the OS
/// delivers both in a single frame, only the old editor should see input
/// preceding that click, regardless of the order in which fields are drawn.
pub(in crate::ui) fn text_input(
    ui: &mut Ui,
    id: eg::Id,
    add: impl FnOnce(&mut Ui) -> eg::Response,
) -> eg::Response {
    // Native text editors must never insert the internal drawing token.
    if ui.memory(|m| m.has_focus(id) || m.had_focus_last_frame(id)) {
        ui.input_mut(|i| {
            i.events.retain(
                |ev| !matches!(ev, eg::Event::Paste(text) if clipboard::is_object_marker(text)),
            );
        });
    }
    let split = ui.input(|i| {
        if !i.pointer.any_click() {
            return None;
        }
        let at = i
            .events
            .iter()
            .position(|e| matches!(e, eg::Event::PointerButton { .. }))?;
        i.events[..at]
            .iter()
            .any(|e| {
                matches!(
                    e,
                    eg::Event::Text(_)
                        | eg::Event::Paste(_)
                        | eg::Event::Ime(_)
                        | eg::Event::Cut
                        | eg::Event::Key { pressed: true, .. }
                )
            })
            .then_some(at)
    });
    let Some(at) = split else { return add(ui) };
    let (original, focus) = ui.memory(|m| (m.had_focus_last_frame(id), m.focused()));
    if original && ui.ctx().interaction_snapshot(|s| s.clicked == Some(id)) {
        return add(ui);
    }
    let mut other = ui.input_mut(|i| {
        let mut tail = i.events.split_off(at);
        if !original {
            std::mem::swap(&mut i.events, &mut tail);
        }
        tail
    });
    let previous = original.then(|| {
        ui.memory_mut(|m| {
            m.request_focus(id);
            std::mem::replace(
                &mut m.options.input_options.surrender_focus_on,
                eg::SurrenderFocusOn::Never,
            )
        })
    });
    let response = add(ui);
    ui.input_mut(|i| {
        if !original {
            std::mem::swap(&mut i.events, &mut other);
        }
        i.events.append(&mut other);
    });
    if let Some(previous) = previous {
        ui.memory_mut(|m| {
            m.options.input_options.surrender_focus_on = previous;
            if let Some(next) = focus.filter(|next| *next != id) {
                m.request_focus(next);
            } else if !response.hovered() {
                m.surrender_focus(id);
            }
        });
    }
    response
}

/// Apply palette input immediately, except for unconfirmed IME text.
/// A click on the drawing must not turn a phonetic reading into a label.
pub(in crate::ui) fn live_input(ui: &mut Ui, id: eg::Id, base: &str, width: f32) -> Option<String> {
    live_field(ui, id, base, width, "任意").1
}

pub(in crate::ui) fn live_field(
    ui: &mut Ui,
    id: eg::Id,
    base: &str,
    width: f32,
    hint: &str,
) -> (eg::Response, Option<String>) {
    let focused = ui.memory(|m| m.has_focus(id) || m.had_focus_last_frame(id));
    let mut draft = ui
        .data_mut(|data| data.remove_temp::<Draft>(id))
        .filter(|_| focused)
        .unwrap_or_else(|| Draft {
            value: base.into(),
            composing: false,
        });
    if focused {
        ime_input(ui.ctx(), id, &draft.value, &mut draft.composing);
    }
    let preedit = if draft.composing {
        eg::text_edit::TextEditState::load(ui.ctx(), id)
    } else {
        None
    };
    let response = text_input(ui, id, |ui| {
        ui.add_sized(
            [width, 26.],
            eg::TextEdit::singleline(&mut draft.value)
                .id(id)
                .margin(eg::Margin::symmetric(5, 5))
                .hint_text(hint),
        )
    });
    if draft.composing {
        hold_ime_focus(&response, preedit);
        ui.data_mut(|data| data.insert_temp(id, draft));
        (response, None)
    } else {
        (response, (draft.value != base).then_some(draft.value))
    }
}

fn finish_id() -> eg::Id {
    eg::Id::new("property-file-action")
}

impl App {
    pub(in crate::ui) fn finish_properties(
        &mut self,
        ctx: &Context,
        before: u64,
    ) -> std::result::Result<Option<AfterEdit>, ()> {
        let finish = ctx.data_mut(|d| d.remove_temp::<Finish>(finish_id()));
        let Some(finish) = finish else {
            return Ok(None);
        };
        if matches!(self.dialog, Some(Dialog::Standard(_))) {
            // The modal owns the pending edit. Do not restore the old text
            // field or run the click which caused it to lose focus.
            ctx.memory_mut(|m| m.stop_text_input());
            return Err(());
        }
        if let Some((id, draft)) = finish.draft
            && (draft.composing || self.edit().serial() == before)
        {
            if draft.composing {
                self.warn("日本語の変換を確定または取り消してください");
            }
            ctx.data_mut(|d| d.insert_temp(id, draft));
            ctx.memory_mut(|m| m.request_focus(id));
            return Err(());
        }
        Ok(finish.action)
    }

    pub(in crate::ui) fn after_edit(&mut self, ctx: &Context, action: AfterEdit) {
        match action {
            AfterEdit::Save(as_new) => {
                self.save(as_new);
            }
            AfterEdit::Open => self.open_dialog(),
            AfterEdit::Recovery => {
                if self.commit_text() {
                    self.modal(Dialog::Recovery);
                }
            }
            AfterEdit::Request(next) => self.request(next),
            AfterEdit::Export(ext) => self.export(ctx, ext),
            AfterEdit::Apply(command) => {
                self.exec(*command);
            }
            AfterEdit::Inspect { id, port, reveal } => {
                self.objects(vec![id], port);
                if reveal {
                    self.focus_selection();
                }
            }
            AfterEdit::RenameSheet(id, name) => self.modal(Dialog::Rename(id, name)),
            AfterEdit::SearchResult { id, port, at } => {
                self.use_tool(Tool::Select);
                if self.view.inline.is_none() {
                    if let Some(id) = id {
                        self.objects(vec![id], port);
                    } else {
                        self.cell(at, false);
                    }
                    self.focus_selection();
                }
            }
            AfterEdit::Preset(id) => self.repeat(Repeatable::Preset(id)),
            AfterEdit::Relation(id, relation) => {
                if let Ok(mut link) = self.sheet().link(id).cloned() {
                    link.relation = relation;
                    self.exec(Command::UpdateLink { link });
                }
            }
            AfterEdit::ToggleDrawings => self.toggle_drawings(),
            AfterEdit::NextUnresolved => self.next_unresolved(),
            AfterEdit::AddSheet => self.add_sheet(),
            AfterEdit::ToggleInspector => self.toggle_inspector(),
            AfterEdit::FontToggle(key) => self.font_toggle(key),
            AfterEdit::Definitions(category) => {
                self.new_definition(ctx, category.unwrap_or_else(|| self.definition_category()));
            }
            AfterEdit::SelectObjects(objects) => self.selection_tool(objects),
            AfterEdit::Mode(mode) => self.switch_mode(ctx, mode),
            AfterEdit::History(redo) => self.history(redo),
            AfterEdit::Legend => self.legend_dialog(None, false),
        }
        ctx.request_repaint();
    }
}

// The first available field depends on the active wire layer. Use the
// actual widget ID, including all enclosing scopes of its drop-down.
pub(super) fn focus_wire_field(ui: &Ui) {
    ui.data_mut(|d| d.insert_temp(eg::Id::new("wire-field-focus"), true));
}

/// Keep incomplete input (including IME pre-edit) outside the document. Commit one
/// edit after blur. Typing a label must not create one undo step per character.
pub(in crate::ui) fn field(ui: &mut Ui, label: &str, base: &str, multi: bool) -> Option<String> {
    choice_field(ui, label, base, multi, &[], "", str::eq)
}
fn choice_field(
    ui: &mut Ui,
    label: &str,
    base: &str,
    multi: bool,
    choices: &[&str],
    hint: &str,
    same: impl Fn(&str, &str) -> bool,
) -> Option<String> {
    let id = ui.make_persistent_id(("draft", label));
    if ui
        .data_mut(|d| d.remove_temp::<bool>(eg::Id::new("wire-field-focus")))
        .unwrap_or(false)
    {
        ui.memory_mut(|m| m.request_focus(id));
        ui.scroll_to_cursor(Some(eg::Align::Center));
    }
    let Draft {
        mut value,
        mut composing,
    } = ui
        .data_mut(|data| data.get_temp::<Draft>(id))
        .unwrap_or_else(|| Draft {
            value: base.into(),
            composing: false,
        });
    let paused = id.with("resume-after-preview");
    let suspended = ui.data(|d| d.get_temp::<bool>(paused) == Some(true));
    let leaving = ui.input(|i| close_requested(i) || !i.raw.dropped_files.is_empty())
        || (suspended || ui.memory(|m| m.has_focus(id) || m.had_focus_last_frame(id)))
            && ui.data(|d| d.get_temp::<Finish>(finish_id()).is_some());
    let hold = hold_editor(ui.ctx()) && !leaving;
    let resume =
        suspended && !hold && (leaving || ui.memory(|m| m.allows_interaction(ui.layer_id())));
    if resume {
        ui.data_mut(|d| d.remove::<bool>(paused));
        ui.memory_mut(|m| m.request_focus(id));
    }
    let focused = ui.memory(|m| m.has_focus(id) || composing && m.had_focus_last_frame(id));
    if focused {
        ime_input(ui.ctx(), id, &value, &mut composing);
    }
    let mut save = None;
    ui.input(|i| {
        if focused {
            for event in &i.events {
                match event {
                    eg::Event::Key {
                        key: Key::S,
                        pressed: true,
                        modifiers,
                        ..
                    } if !modifiers.alt && (modifiers.command || modifiers.ctrl) => {
                        save = Some(modifiers.shift)
                    }
                    eg::Event::Key {
                        key: Key::F12,
                        pressed: true,
                        modifiers,
                        ..
                    } if modifiers.is_none() => save = Some(true),
                    _ => {}
                }
            }
        }
    });
    let preedit = if composing {
        eg::text_edit::TextEditState::load(ui.ctx(), id)
    } else {
        None
    };
    let mut chosen = None;
    let response = ui
        .horizontal(|ui| {
            if !label.is_empty() {
                ui.add_sized(
                    [56., 24.],
                    eg::Label::new(subtle(label)).halign(eg::Align::Min),
                );
            }
            let widget = if multi {
                eg::TextEdit::multiline(&mut value).desired_rows(2)
            } else {
                eg::TextEdit::singleline(&mut value)
            };
            let room = if choices.is_empty() {
                0.
            } else {
                12. + 30. + ui.spacing().item_spacing.x
            };
            let response = text_input(ui, id, |ui| {
                ui.add(
                    widget
                        .id(id)
                        .hint_text(hint)
                        .desired_width((ui.available_width() - room).max(36.))
                        .margin(eg::Margin::symmetric(6, 5)),
                )
            });
            if !choices.is_empty() {
                let r = button(ui, Mark::Down, "", &format!("{label}の候補"), false);
                eg::Popup::menu(&r).show(|ui| {
                    for val in choices {
                        if ui.selectable_label(base == *val, *val).clicked() {
                            chosen = Some((*val).to_owned());
                            ui.close();
                        }
                    }
                });
            }
            response
        })
        .inner;
    if let Some(val) = chosen
        && !composing
    {
        return (!same(&val, base)).then_some(val);
    }
    if composing {
        hold_ime_focus(&response, preedit);
    }
    if hold && save.is_none() {
        if response.lost_focus() || response.has_focus() {
            ui.data_mut(|data| {
                data.insert_temp(id, Draft { value, composing });
                data.insert_temp(paused, true);
            });
        }
        return None;
    }
    let escape = !composing && ui.input(|i| i.key_pressed(Key::Escape));
    let finish = (focused || response.lost_focus() || suspended) && (save.is_some() || leaving)
        // Opening File can dismiss Options and move focus away in the
        // same frame. Treat a failed resume like a normal click outside.
        || (response.lost_focus() || resume && !response.has_focus()) && !escape;
    // A valid equivalent value commits without a document command. Do
    // not let finish_properties mistake it for a rejected edit.
    let changed = !same(&value, base);
    if finish {
        let draft = (composing || changed).then(|| {
            (
                id,
                Draft {
                    value: value.clone(),
                    composing,
                },
            )
        });
        ui.data_mut(|d| {
            let pending = d.get_temp_mut_or_default::<Finish>(finish_id());
            if let Some(as_new) = save {
                pending.action = Some(AfterEdit::Save(as_new));
            }
            pending.draft = draft;
        });
    }
    if composing && (response.lost_focus() || finish) {
        response.request_focus();
    }
    if !composing && (finish || response.lost_focus() || (response.has_focus() && escape)) {
        ui.data_mut(|data| data.remove::<Draft>(id));
        response.surrender_focus();
        if escape {
            return None;
        }
        return changed.then_some(value);
    }
    if response.has_focus() {
        ui.data_mut(|data| data.insert_temp(id, Draft { value, composing }));
    }
    None
}
/// The drawing tool has live input. An inspector field commits a single
/// object edit on blur. Both use the same label and drop-down affordance.
pub(in crate::ui) fn picker(
    ui: &mut Ui,
    label: &str,
    base: &str,
    live: Option<eg::Id>,
    hint: &str,
    same: impl Fn(&str, &str) -> bool,
    menu: impl FnOnce(&mut Ui),
) -> Option<String> {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        ui.add_sized(
            [if live.is_some() { 53. } else { 59. }, 26.],
            eg::Label::new(subtle(label)).halign(eg::Align::Min),
        );
        let width = (ui.available_width() - 28.).max(40.);
        let edit = if let Some(id) = live {
            live_input(ui, id, base, width)
        } else {
            ui.allocate_ui_with_layout(
                vec2(width, 27.),
                eg::Layout::top_down(eg::Align::Min),
                |ui| {
                    ui.set_width(width);
                    choice_field(ui, "", base, false, &[], "", same)
                },
            )
            .inner
        };
        let (r, res) = ui.allocate_exact_size(vec2(25., 26.), eg::Sense::click());
        if let Some(bg) = control_fill(&res, false) {
            ui.painter().rect_filled(r, 4., bg);
        }
        glyph(ui.painter(), Mark::Down, r.center(), 15., INK);
        focus_ring(ui.painter(), &res);
        res.widget_info(|| eg::WidgetInfo::labeled(eg::WidgetType::Button, ui.is_enabled(), hint));
        eg::Popup::menu(&res).show(menu);
        res.on_hover_cursor(eg::CursorIcon::PointingHand)
            .on_hover_text(hint);
        edit
    })
    .inner
}

/// The same swatch, title and optional subnet in the speed and network menus.
pub(in crate::ui) fn wire_choice(
    ui: &mut Ui,
    label: &str,
    detail: &str,
    style: &Style,
    selected: bool,
) -> eg::Response {
    let height = if detail.is_empty() { 27. } else { 43. };
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width() - 5., height), eg::Sense::click());
    response.widget_info(|| {
        eg::WidgetInfo::selected(
            eg::WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            label,
        )
    });
    if ui.is_rect_visible(rect) {
        let p = ui.painter_at(rect);
        if let Some(fill) = control_fill(&response, selected) {
            p.rect_filled(rect, 4., fill);
        }
        let at = rect.left_top() + vec2(8., 13.5);
        line(
            &p,
            at,
            at + vec2(23., 0.),
            eg::Stroke::new(
                style.width.unwrap_or(2).min(5) as f32,
                rgb(style.stroke.as_deref().unwrap_or(render::EDGE)),
            ),
            style.dashed.unwrap_or(false),
        );
        let text = |value: &str, pos: Pos2, size, color| {
            let mut job = eg::text::LayoutJob::simple_singleline(
                value.into(),
                eg::FontId::proportional(size),
                color,
            );
            job.wrap.max_width = (rect.right() - pos.x - 5.).max(20.);
            job.wrap.max_rows = 1;
            let title = p.layout_job(job);
            p.galley(pos - vec2(0., title.size().y * 0.5), title, color);
        };
        text(
            label,
            at + vec2(32., 0.),
            13.,
            if selected { ACCENT } else { INK },
        );
        if !detail.is_empty() {
            text(detail, at + vec2(32., 17.), 11.5, MUTED);
        }
        focus_ring(&p, &response);
    }
    response.on_hover_cursor(eg::CursorIcon::PointingHand)
}

pub(in crate::ui) fn attributes(
    ui: &mut Ui,
    attrs: &mut Attributes,
    preset: Option<&Preset>,
    keys: &[(&str, &str)],
) -> bool {
    let mut changed = false;
    for &(key, title) in keys {
        let hint = preset.and_then(|p| p.attribute(key));
        let value = attrs.get(key).map(String::as_str).or(hint).unwrap_or("");
        let choices: &[&str] = match key {
            "speed" => &[
                "1GbE", "10GbE", "25GbE", "40GbE", "100GbE", "200GbE", "400GbE", "800GbE",
            ],
            "medium" => &["銅線", "DAC", "AOC", "MMF", "SMF", "SAS"],
            _ => &[],
        };
        let example = match key {
            "start_interface" | "end_interface" => "例　Vlan100",
            "ip" if title == "管理 IP" => "例　192.0.2.10",
            "start_ip" | "end_ip" | "ip" => "例　.254",
            "lun" => "例　0",
            "model" => "製品名・型番",
            "role" => "図での役割",
            "vlan" => "例　100",
            "subnet" => "例　192.0.2.0/24",
            _ => "",
        };
        if let Some(text) =
            choice_field(ui, title, value, key == "notes", choices, example, str::eq)
        {
            if text.is_empty() && hint.is_none() || hint == Some(&text) {
                attrs.remove(key);
            } else {
                attrs.insert(key.into(), text);
            }
            changed = true;
        }
    }
    changed
}
pub(in crate::ui) fn side_select(ui: &mut Ui, id: impl std::hash::Hash, side: &mut Side) -> bool {
    let before = *side;
    eg::ComboBox::from_id_salt(id)
        .width(63.)
        .selected_text(side_name(*side))
        .show_ui(ui, |ui| {
            for &s in Side::ALL {
                ui.selectable_value(side, s, side_name(s));
            }
        });
    before != *side
}
pub(in crate::ui) fn color_field(
    ui: &mut Ui,
    name: &str,
    base: &str,
    transparent: bool,
) -> Option<String> {
    ui.horizontal(|ui| {
        ui.add_sized(
            [56., 24.],
            eg::Label::new(subtle(name)).halign(eg::Align::Min),
        );
        color_button(ui, base, transparent)
    })
    .inner
}
pub(in crate::ui) fn color_button(ui: &mut Ui, base: &str, transparent: bool) -> Option<String> {
    let mut change = None;
    let text = if base == "none" { "なし" } else { base };
    let (r, response) = ui.allocate_exact_size(
        vec2(ui.available_width().min(154.), 27.),
        eg::Sense::click(),
    );
    let border = if response.hovered() {
        ACCENT
    } else {
        ui.visuals().widgets.inactive.bg_stroke.color
    };
    let p = ui.painter();
    p.rect_stroke(r, 5., (1., border), eg::StrokeKind::Inside);
    let swatch = eg::Rect::from_center_size(r.left_center() + vec2(16., 0.), Vec2::splat(15.));
    p.rect(swatch, 3., rgb(base), (1., LINE), eg::StrokeKind::Middle);
    if base == "none" {
        p.line_segment([swatch.left_bottom(), swatch.right_top()], (1., DANGER));
    }
    if r.width() >= 112. {
        p.text(
            r.left_center() + vec2(31., 0.),
            eg::Align2::LEFT_CENTER,
            text,
            eg::FontId::proportional(12.),
            INK,
        );
    }
    glyph(p, Mark::Down, r.right_center() - vec2(13., 0.), 12., MUTED);
    menus::color_menu(&response).show(|ui| {
        change = menus::colors(ui, base, transparent);
        if change.is_some() {
            ui.close();
        }
    });

    change
}
pub(in crate::ui) fn line_fields(ui: &mut Ui, current: &Style, fill: bool) -> Style {
    line_options(ui, current, fill, false)
}
pub(super) fn line_options(ui: &mut Ui, current: &Style, fill: bool, trunk: bool) -> Style {
    let mut patch = Style::default();
    if fill {
        patch.fill = color_field(ui, "塗り", current.fill.as_deref().unwrap_or("none"), true);
    }
    patch.stroke = color_field(
        ui,
        "線の色",
        current.stroke.as_deref().unwrap_or(render::EDGE),
        true,
    );
    ui.horizontal(|ui| {
        ui.add_sized(
            [56., 24.],
            eg::Label::new(subtle("線幅")).halign(eg::Align::Min),
        );
        let mut w = current.width.unwrap_or(1);
        if ui
            .add(
                eg::DragValue::new(&mut w)
                    .range((if trunk { 4 } else { 1 })..=16)
                    .suffix(" px"),
            )
            .changed()
        {
            patch.width = Some(w);
        }
        let mut dashed = current.dashed.unwrap_or(false);
        if trunk {
            ui.label(subtle("実線"));
        } else if ui.checkbox(&mut dashed, "破線").changed() {
            patch.dashed = Some(dashed);
        }
    });
    patch
}
/// Use stable, directional samples so switching a tip never moves the
/// controls. The size menu applies to this end only.
pub(super) fn marker_fields(
    ui: &mut Ui,
    label: &str,
    mut end: LineMarker,
    start: bool,
) -> Option<LineMarker> {
    let original = end;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        ui.add_sized(
            [34., 26.],
            eg::Label::new(subtle(label)).halign(eg::Align::Min),
        );
        for (kind, name) in [
            (MarkerKind::None, "なし"),
            (MarkerKind::Arrow, "矢印"),
            (MarkerKind::Circle, "丸"),
        ] {
            let (r, res) = ui.allocate_exact_size(vec2(30., 26.), eg::Sense::click());
            let active = end.kind == kind;
            let ink = if active { ACCENT } else { INK };
            let p = ui.painter();
            p.rect(
                r,
                4.,
                control_fill(&res, active).unwrap_or(Color::WHITE),
                (1., if active { ACCENT } else { LINE }),
                eg::StrokeKind::Inside,
            );
            let delta = vec2(if start { -8. } else { 8. }, 0.);
            let tip = r.center() + delta;
            let from = r.center() - delta;
            p.line_segment([from, tip], (1.5, ink));
            canvas::paint::marker_at(
                p,
                tip,
                from,
                kind,
                if kind == MarkerKind::Circle { 7. } else { 10. },
                ink,
            );
            focus_ring(p, &res);
            let hint = format!("{label}　{name}");
            res.widget_info(|| {
                eg::WidgetInfo::selected(
                    eg::WidgetType::SelectableLabel,
                    ui.is_enabled(),
                    active,
                    &hint,
                )
            });
            if res
                .on_hover_text(hint)
                .on_hover_cursor(eg::CursorIcon::PointingHand)
                .clicked()
            {
                end.kind = kind;
            }
        }
        ui.add_enabled_ui(end.kind != MarkerKind::None, |ui| {
            let sizes = [
                (MarkerSize::Small, "小"),
                (MarkerSize::Medium, "中"),
                (MarkerSize::Large, "大"),
            ];
            let name = sizes.iter().find(|(size, _)| *size == end.size).unwrap().1;
            eg::ComboBox::from_id_salt(("marker-size", start))
                .width((ui.available_width() - 3.).clamp(42., 62.))
                .selected_text(name)
                .show_ui(ui, |ui| {
                    for (size, name) in sizes {
                        ui.selectable_value(&mut end.size, size, name);
                    }
                })
                .response
                .on_hover_text(format!("{label}の大きさ"));
        });
    });
    (original != end).then_some(end)
}

pub(in crate::ui) fn font_family(ui: &mut Ui, current: &Style, width: f32) -> Option<String> {
    let font = current.font.as_deref().unwrap_or(render::FONT);
    let mut next = None;
    let open = ui
        .data_mut(|d| d.remove_temp::<bool>(eg::Id::new("open-font-list")))
        .unwrap_or(false);
    if open && ui.is_enabled() {
        let id = ui.make_persistent_id(eg::Id::new("font-family"));
        eg::Popup::open_id(ui.ctx(), id.with("popup"));
    }
    eg::ComboBox::from_id_salt("font-family")
        .width(width)
        .height(260.)
        .truncate()
        .selected_text(font)
        .show_ui(ui, |ui| {
            for family in FONTS {
                if ui.selectable_label(family == font, family).clicked() {
                    next = Some(family.to_owned());
                }
            }
        })
        .response
        .on_hover_text("フォント  Ctrl+Shift+F")
        .on_disabled_hover_text("文字のある図形またはセルを選択してください");
    next
}

pub(in crate::ui) fn font_size_id() -> eg::Id {
    eg::Id::new("ribbon-font-size")
}

// Keep drag adjustment, but handle typing like the other text fields. A
// DragValue on its own treats the IME's Enter as a completed numeric edit.
fn size_entry(ui: &mut Ui, current: u8) -> Option<u8> {
    let id = font_size_id();
    let Some(mut draft) = ui.data_mut(|d| d.remove_temp::<Draft>(id)) else {
        let mut size = current;
        let response = ui
            .add(eg::DragValue::new(&mut size).range(6..=96))
            .on_hover_text("フォントサイズ（6～96 px）　クリックで入力");
        if response.has_focus() {
            let value = size.to_string();
            let mut state = eg::text_edit::TextEditState::default();
            state
                .cursor
                .set_char_range(Some(eg::text::CCursorRange::two(
                    eg::text::CCursor::default(),
                    eg::text::CCursor::new(value.len()),
                )));
            state.store(ui.ctx(), id);
            ui.data_mut(|d| {
                d.insert_temp(
                    id,
                    Draft {
                        value,
                        composing: false,
                    },
                )
            });
            ui.memory_mut(|m| m.request_focus(id));
        }
        return (size != current).then_some(size);
    };
    let ime = ime_input(ui.ctx(), id, &draft.value, &mut draft.composing);
    let preedit = if draft.composing {
        eg::text_edit::TextEditState::load(ui.ctx(), id)
    } else {
        None
    };
    let response = text_input(ui, id, |ui| {
        ui.add_sized(
            [29., 26.],
            eg::TextEdit::singleline(&mut draft.value)
                .id(id)
                .margin(eg::Margin::symmetric(3, 5)),
        )
    });
    // Same-value edits still matter for a mixed selection. Focusing
    // the field or cancelling an IME candidate is not an edit.
    let typed = id.with("typed");
    let mut entered = ui
        .data_mut(|d| d.remove_temp::<bool>(typed))
        .unwrap_or(false);
    if response.changed() {
        entered |= !ime
            || ui.input(|i| {
                i.events
                    .iter()
                    .any(|e| matches!(e, eg::Event::Ime(eg::ImeEvent::Commit(t)) if !t.is_empty()))
            });
    }
    if draft.composing {
        hold_ime_focus(&response, preedit);
    } else if ui.input(|i| i.key_pressed(Key::Escape)) {
        response.surrender_focus();
        return None;
    } else if !response.has_focus() {
        let size = geometry::halfwidth_digits(&draft.value)
            .trim()
            .parse::<u8>()
            .ok()?
            .clamp(6, 96);
        return (size != current || entered).then_some(size);
    }
    ui.data_mut(|d| {
        d.insert_temp(id, draft);
        d.insert_temp(typed, entered);
    });
    None
}

/// Keep the inspector's numeric entry and the ribbon's common sizes together.
pub(in crate::ui) fn font_size(ui: &mut Ui, current: u8) -> Option<u8> {
    let mut chosen = None;
    let field = eg::Frame::NONE
        .stroke((1., LINE))
        .corner_radius(5.)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                ui.spacing_mut().button_padding.x = 3.;
                ui.spacing_mut().interact_size.x = 29.;
                ui.style_mut().drag_value_text_style = eg::TextStyle::Body;
                ui.visuals_mut().widgets.inactive.bg_stroke = eg::Stroke::NONE;
                chosen = size_entry(ui, current);
                let (r, arrow) = ui.allocate_exact_size(vec2(21., 26.), eg::Sense::click());
                if let Some(fill) = control_fill(&arrow, false) {
                    ui.painter().rect_filled(r, 4., fill);
                }
                glyph(ui.painter(), Mark::Down, r.center(), 16., INK);
                focus_ring(ui.painter(), &arrow);
                arrow.widget_info(|| {
                    eg::WidgetInfo::labeled(
                        eg::WidgetType::ComboBox,
                        ui.is_enabled(),
                        "フォントサイズを選択",
                    )
                });
                arrow.on_hover_text("フォントサイズを選択")
            })
            .inner
        });
    eg::Popup::menu(&field.inner)
        .anchor(field.response.rect)
        .show(|ui| {
            ui.set_min_width(42.);
            eg::ScrollArea::vertical().max_height(300.).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.;
                for n in [
                    6, 8, 9, 10, 11, 12, 13, 14, 16, 18, 20, 22, 24, 28, 32, 36, 40, 48, 56, 64,
                    72, 96,
                ] {
                    let option = ui.selectable_label(current == n, n.to_string());
                    if n == current && (field.inner.clicked() || ui.is_sizing_pass()) {
                        option.scroll_to_me_animation(
                            Some(eg::Align::Center),
                            eg::style::ScrollAnimation::none(),
                        );
                    }
                    if option.clicked() {
                        chosen = Some(n);
                        ui.close();
                    }
                }
            });
        });
    chosen
}

pub(super) fn text_layout(ui: &mut Ui, current: &Style, cell: bool) -> Style {
    let mut patch = Style::default();
    let align = current
        .align
        .unwrap_or(if cell { Align::Left } else { Align::Center });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.;
        let w = (ui.available_width() - 18.) / 6.;
        for (a, hint) in [
            (Align::Left, "左揃え"),
            (Align::Center, "中央揃え"),
            (Align::Right, "右揃え"),
        ] {
            if icon_toggle(ui, Mark::Align(a), hint, align == a, w) {
                patch.align = Some(a);
            }
        }
        ui.separator();
        for (v, hint) in [
            (Vertical::Top, "上揃え"),
            (Vertical::Middle, "上下中央揃え"),
            (Vertical::Bottom, "下揃え"),
        ] {
            if icon_toggle(
                ui,
                Mark::Vertical(v),
                hint,
                current.vertical.unwrap_or_default() == v,
                w,
            ) {
                patch.vertical = Some(v);
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        let mut wrap = current.wrap.unwrap_or(false);
        if ui.checkbox(&mut wrap, "折り返し").changed() {
            patch.wrap = Some(wrap);
        }
        let mut strike = current.strike.unwrap_or(false);
        if ui
            .checkbox(&mut strike, "取り消し線")
            .on_hover_text("取り消し線  Ctrl+5")
            .changed()
        {
            patch.strike = Some(strike);
        }
    });
    patch
}
