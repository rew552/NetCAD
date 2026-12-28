use super::*;
use eg::{Event, Key, Modifiers};

pub(super) fn escape(event: &Event) -> bool {
    matches!(
        event,
        Event::Key {
            key: Key::Escape,
            pressed: true,
            ..
        }
    )
}

/// Keep unfinished selections isolated from both keyboard commands and
/// TextEdit, which also reads egui's input stream directly.
pub(super) fn split_selection_input(events: &mut Vec<Event>, editing: bool) -> Option<Vec<Event>> {
    let primary = |event: &Event| {
        matches!(
            event,
            Event::PointerButton {
                button: eg::PointerButton::Primary,
                ..
            }
        )
    };
    let after = events
        .iter()
        .rposition(primary)
        .filter(|&i| matches!(events[i], Event::PointerButton { pressed: false, .. }))
        .map(|i| events.split_off(i + 1));
    // An open editor still owns text committed before mouse-up. Otherwise
    // only shortcuts before a new press may act on the old selection.
    let before = events
        .iter()
        .position(primary)
        .filter(|&i| editing || matches!(events[i], Event::PointerButton { pressed: true, .. }))
        .unwrap_or(0);
    // Only Escape can act while the button is down. An Escape after
    // mouse-up belongs to the tail and must not cancel a completed edit.
    let cancel = events[before..]
        .iter()
        .find(|e| !editing && escape(e))
        .cloned();
    events.truncate(before);
    events.extend(cancel);
    after
}

impl App {
    pub fn keys(&mut self, ctx: &Context) -> Option<Vec<Event>> {
        // The native backend returns RequestPaste on the next input pass.
        // An empty clipboard must not turn a later normal paste into text-only.
        if self.request_paste
            && ctx.current_pass_index() == 0
            && !ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::Paste(_))))
        {
            self.request_paste = false;
        }
        if self.dialog.is_some() || eg::Popup::is_any_open(ctx) {
            return None;
        }
        // egui may already have blurred the size field on Escape. It
        // still owns this key, including a cancelled IME conversion.
        if ctx.input(|i| i.key_pressed(Key::Escape))
            && ctx.memory(|m| m.had_focus_last_frame(properties::forms::font_size_id()))
        {
            return None;
        }
        // Tab belongs to the sheet (or its inline editor). Prevent egui's
        // default focus traversal from also activating the toolbar.
        if (self.view.inline.is_some() || !ctx.wants_keyboard_input())
            && ctx.input(|i| i.key_pressed(Key::Tab))
        {
            ctx.memory_mut(|m| m.move_focus(eg::FocusDirection::None));
        }
        if self.view.inline.is_some() {
            return None;
        }
        let mut events = ctx.input(|i| i.events.clone());
        let ime = events.iter().any(|e| matches!(e, Event::Ime(_)));
        if (self.lib.panel != Panel::Parts
            || self.lib.parts != Parts::All
                && self.tool == Tool::Select
                && !self.view.object_select)
            && self.prefs.left
            && self.view.drag.is_none()
            && !ime
            && !properties::forms::composing(ctx)
            && ctx.input(|i| i.key_pressed(Key::Escape))
            && (self.focus == Focus::Left || !ctx.wants_keyboard_input())
        {
            self.close_left_view(ctx);
            return None;
        }
        if ctx.wants_keyboard_input() {
            if !ime
                && !properties::forms::composing(ctx)
                && let Some(back) = events.iter().find_map(|event| match event {
                    Event::Key {
                        key: Key::F6,
                        pressed: true,
                        modifiers,
                        ..
                    } if !modifiers.alt && !modifiers.command && !modifiers.ctrl => {
                        Some(modifiers.shift)
                    }
                    _ => None,
                })
            {
                self.cycle_focus(ctx, back);
            }
            return None;
        }
        // Hit testing runs later. While a selection is provisional, edits
        // (including Cut, text and IME) must never reach the old target.
        // Replay the entire tail after the final release, so e.g. Delete
        // then Undo cannot undo a different edit before deleting.
        let mut after_click = None;
        if ctx.input(|i| i.pointer.primary_down() || i.pointer.primary_released())
            || matches!(self.view.drag, Some(canvas::Gesture::Marquee(_)))
        {
            after_click = split_selection_input(&mut events, false);
        }
        self.dispatch_keys(ctx, events);
        after_click
    }
    pub(super) fn dispatch_keys(&mut self, ctx: &Context, events: Vec<Event>) {
        if events.iter().any(|e| {
            matches!(e, Event::Ime(eg::ImeEvent::Preedit(t) | eg::ImeEvent::Commit(t)) if !t.is_empty())
        }) {
            self.begin_text(Some(String::new()));
            return;
        }
        let modifiers = ctx.input(|i| i.modifiers);
        let special = modifiers.alt && (modifiers.ctrl || modifiers.command);
        let mut events = events.into_iter().peekable();
        while let Some(event) = events.next() {
            if self.dialog.is_some() || self.view.inline.is_some() {
                break;
            }
            match &event {
                // A held key must not continue from a port to its owner or
                // from a deleted object to the cell under the selection.
                Event::Key {
                    key: Key::Backspace | Key::Delete,
                    repeat: true,
                    modifiers,
                    ..
                } if modifiers.is_none() => {}
                Event::Text(t)
                    if !t.is_empty()
                        && !ctx.input(|i| {
                            i.modifiers.ctrl || i.modifiers.command || i.modifiers.alt
                        }) =>
                {
                    if t == " "
                        && ctx.input(|i| {
                            i.modifiers.shift || i.key_down(Key::Space) && i.pointer.any_down()
                        })
                    {
                        continue;
                    }
                    self.begin_text(Some(String::new()));
                    break;
                }
                Event::Copy | Event::Cut if special => {}
                Event::Paste(text) => {
                    // winit replaces the V press with Paste. A quick chord can
                    // also release every modifier before this frame is drawn.
                    let m = match events.peek() {
                        Some(Event::Key {
                            key: Key::V,
                            pressed: false,
                            modifiers: m,
                            ..
                        }) if m.ctrl || m.command => *m,
                        _ => modifiers,
                    };
                    if (m.ctrl || m.command) && m.alt {
                        self.choose_paste(ctx, Some(text.clone()));
                    } else if (m.ctrl || m.command) && m.shift {
                        self.request_paste = false;
                        self.paste(text.clone(), PasteKind::Text);
                    } else {
                        self.key_event(ctx, event);
                    }
                }
                _ => self.key_event(ctx, event),
            }
        }
    }
    pub fn key_event(&mut self, ctx: &Context, event: Event) {
        if self.dialog.is_some() || self.view.inline.is_some() {
            return;
        }
        match event {
            Event::Copy => self.copy(ctx, false),
            Event::Cut => self.copy(ctx, true),
            Event::Paste(text) => {
                let plain = std::mem::take(&mut self.request_paste);
                self.paste(
                    text,
                    if plain {
                        PasteKind::Text
                    } else {
                        PasteKind::All
                    },
                )
            }
            Event::Key {
                key,
                modifiers,
                pressed: true,
                ..
            } => self.shortcut(ctx, key, modifiers),
            _ => {}
        }
    }
    fn shortcut(&mut self, ctx: &Context, key: Key, m: Modifiers) {
        use Key::*;
        let cmd = m.command || m.ctrl;
        let cells = self.selection.range().is_some();
        let end = std::mem::take(&mut self.end_mode);
        let extend = m.shift || self.extending;
        if key == Escape {
            if matches!(self.view.drag, None | Some(canvas::Gesture::Marquee(_)))
                && self.view.wire.is_none()
                && self.tool == Tool::Select
            {
                self.cell(self.active, false);
                self.view.inspect_cells = false;
                self.clip = None;
                self.lib.style = None;
                self.notice = None;
            }
            self.cancel();
            return;
        }
        if self.view.drag.is_some() {
            return;
        }
        // Dispatch exact modifier combinations before checking the unmodified
        // command. In particular, zoom must never fall through to row insertion.
        if m.alt {
            match (cmd, m.shift, key) {
                (true, false, V) => self.choose_paste(ctx, None),
                (true, false, Num5) => self.cycle_object(false, true),
                (true, _, Plus | Equals | Minus) => {
                    let n = if key == Minus { -1. } else { 1. };
                    self.set_zoom((self.prefs.zoom * 10. + n).round() / 10., None);
                }
                (false, true, F1) => self.add_sheet(),
                (false, false, F10) => {
                    if self.prefs.left && self.lib.panel == Panel::Objects {
                        self.lib.panel = Panel::Parts;
                    } else {
                        self.search_panel(false);
                        self.lib.focus_search = false;
                    }
                }
                (false, _, PageUp | PageDown) if cells => self.page(true, key == PageUp, extend),
                _ => {}
            }
            return;
        }
        let direction = match key {
            ArrowRight => Some(pt(1, 0)),
            ArrowLeft => Some(pt(-1, 0)),
            ArrowDown => Some(pt(0, 1)),
            ArrowUp => Some(pt(0, -1)),
            _ => None,
        };
        if let Some(d) = direction {
            if cells {
                self.navigate(d, extend, cmd || end);
            } else if !m.shift && self.port.is_none() {
                self.move_selection(d);
            }
            return;
        }
        if cmd {
            match (m.shift, key) {
                (_, S) => {
                    self.save(m.shift);
                }
                (false, N) => self.request(Next::Blank),
                (false, O) => self.open_dialog(),
                (_, Z) => self.history(m.shift),
                (false, Y) => self.redo_or_repeat(),
                (false, A) | (true, Space) => self.select_all(),
                (false, H | F) => self.search_panel(key == H),
                (false, B | I | U) => self.font_toggle(key),
                (false, Num2) => self.font_toggle(B),
                (false, Num3) => self.font_toggle(I),
                (false, Num4) => self.font_toggle(U),
                (false, Num5) => self.font_toggle(Num5),
                (false, Num6) => self.toggle_drawings(),
                (false, Period) if cells => self.next_corner(),
                (false, Backspace) if cells => {
                    self.view.jump = Some(self.sheet().cell_rect(self.active))
                }
                (_, Semicolon | Colon) if cells => self.begin_text(Some(String::new())),
                (true, Num8) if cells => self.select_region(),
                (true, F) if self.font_enabled() => {
                    ctx.data_mut(|d| d.insert_temp(eg::Id::new("open-font-list"), true));
                }
                (false, Num1) => {
                    self.open_inspector();
                    self.show_format = true;
                }
                (true, Num6 | Num7) if cells => self.repeat(Repeatable::Border(Border::Outline)),
                (true, Minus | Backslash) if cells => {
                    self.repeat(Repeatable::Border(Border::ClearOutline))
                }
                (false, D | R) if !self.no_selection() => {
                    let axis = if key == D { Axis::Row } else { Axis::Column };
                    if cells {
                        self.repeat(Repeatable::Fill(axis));
                    } else if self.port.is_none() {
                        self.repeat(Repeatable::Repeat(axis, 1, 0, false));
                    }
                }
                (_, Plus) | (true, Equals) | (false, Minus) if cells => self.space(
                    self.header.unwrap_or(Axis::Row),
                    if key == Minus { -1 } else { 1 },
                ),
                (false, Space) if cells => self.select_header(Axis::Column),
                (false, PageUp | PageDown) => self.sheet_step(if key == PageUp { -1 } else { 1 }),
                (_, Home) if cells => self.jump_cell(pt(0, 0), extend),
                (_, End) if cells => self.jump_cell(
                    self.sheet().used_cells().map_or(pt(0, 0), Rect::last),
                    extend,
                ),
                (false, G) if cells => self.modal(Dialog::Goto(String::new())),
                (_, G) if !self.selection.ids().is_empty() => {
                    let ids = self.selection.ids().to_vec();
                    self.exec(if m.shift {
                        Command::Ungroup { ids }
                    } else {
                        Command::GroupObjects { ids }
                    });
                }
                (false, Enter) if cells => {
                    if let Some(Target::Cell(at)) = self.target() {
                        let text = self
                            .sheet()
                            .cell(at)
                            .map(|c| c.text.clone())
                            .unwrap_or_default();
                        self.exec(Command::SetRangeText {
                            range: self.selection.range().unwrap(),
                            text,
                        });
                    }
                }
                // egui-winit normally emits Copy/Cut/Paste instead of these
                // keys. Physical Control on macOS may arrive as a Key.
                (false, Insert | C) => self.copy(ctx, false),
                (false, X) => self.copy(ctx, true),
                (_, V) => self.request_clipboard(ctx, m.shift),
                _ => {}
            }
            return;
        }
        match (m.shift, key) {
            (true, Space) if cells => self.select_header(Axis::Row),
            (_, Home) if cells => self.jump_cell(pt(0, self.cursor.y), extend),
            (false, End) if cells => {
                self.end_mode = true;
                self.notify("End　矢印でデータの端へ移動");
            }
            (_, PageUp | PageDown) if cells => self.page(false, key == PageUp, extend),
            // The last committed link stays selected during continuous wiring.
            (false, Backspace | Delete) if self.view.wire.is_some() => self.reset_pointer(),
            (true, Backspace) if cells => self.jump_cell(self.active, false),
            (false, Backspace) if cells => self.begin_text(Some(String::new())),
            (false, Delete | Backspace) => self.remove(),
            (true, Delete) => self.copy(ctx, true),
            (true, Insert) => self.request_clipboard(ctx, false),
            (false, F1) => self.modal(Dialog::Help),
            (false, F2) => self.begin_text(None),
            (false, F4) => self.redo_or_repeat(),
            (false, F8) if cells => self.extending = !self.extending,
            (false, F5) => self.modal(Dialog::Goto(String::new())),
            (_, F6) => self.cycle_focus(ctx, m.shift),
            (true, F10) => self.keyboard_menu = true,
            (true, F11) => self.add_sheet(),
            (false, F12) => {
                self.save(true);
            }
            (_, Enter | Tab) if cells => self.advance(key == Tab, m.shift),
            (_, Tab) => self.cycle_object(m.shift, false),
            _ => {}
        }
    }
    fn redo_or_repeat(&mut self) {
        if self.edit().can_redo() {
            self.history(true);
        } else if !self.no_selection()
            && let Some((action, cells)) = self.last.clone()
            && cells == self.selection.range().is_some()
            && self.port.is_none()
        {
            self.repeat(action);
        }
    }
    pub fn close_left_view(&mut self, ctx: &Context) {
        if self.lib.panel == Panel::Parts {
            self.change_parts(Parts::All);
        }
        self.lib.panel = Panel::Parts;
        self.lib.replacing = false;
        self.lib.focus_search = false;
        self.focus = Focus::Canvas;
        ctx.memory_mut(|m| m.stop_text_input());
    }
    pub fn search_panel(&mut self, replacing: bool) {
        if self.lib.panel != Panel::Objects {
            self.lib.find.clear();
        }
        self.prefs.left = true;
        self.lib.panel = Panel::Objects;
        self.lib.filter = ObjectFilter::All;
        self.lib.revealed = None;
        self.lib.replacing = replacing;
        self.lib.focus_search = true;
    }
    pub fn font_toggle(&mut self, key: Key) {
        if !self.font_enabled() {
            return;
        }
        let prev = self.current_style();
        let mut style = Style::default();
        match key {
            Key::B => style.bold = Some(!prev.bold.unwrap_or(false)),
            Key::I => style.italic = Some(!prev.italic.unwrap_or(false)),
            Key::U => style.underline = Some(!prev.underline.unwrap_or(false)),
            Key::Num5 => style.strike = Some(!prev.strike.unwrap_or(false)),
            _ => return,
        }
        self.format(style)
    }
    pub fn navigate(&mut self, d: Point, extend: bool, jump: bool) {
        let s = self.sheet();
        let start = if extend || jump {
            self.cursor
        } else {
            self.active
        };
        let r = s.cell_rect(start);
        let mut at = if d.x > 0 {
            pt(r.right(), start.y)
        } else if d.x < 0 {
            pt(r.x - 1, start.y)
        } else if d.y > 0 {
            pt(start.x, r.bottom())
        } else {
            pt(start.x, r.y - 1)
        };
        if jump && at.cell() {
            at = boundary(s, r, at, d);
        }
        if at.cell() {
            self.cell(at, extend);
            self.view.jump = Some(self.sheet().cell_rect(at));
        }
    }
}

/// Use sparse intervals instead of walking through a million empty cells.
/// Normalizing the direction makes both ends of a merged cell act as boundaries.
fn boundary(sheet: &Sheet, current: Rect, next: Point, d: Point) -> Point {
    let horizontal = d.x != 0;
    let sign = d.x + d.y;
    let along = |p: Point| if horizontal { p.x * sign } else { p.y * sign };
    let across = |p: Point| if horizontal { p.y } else { p.x };
    let start = along(next);
    let edge = if sign < 0 {
        0
    } else if horizontal {
        COLS - 1
    } else {
        ROWS - 1
    };
    let mut spans: Vec<_> = sheet
        .cells
        .iter()
        .filter(|c| !c.text.is_empty() && across(c.at) == across(next) && along(c.at) >= start)
        .map(|c| (along(c.at), along(c.at)))
        .collect();
    for r in &sheet.merges {
        let (a, b) = (r.origin(), r.last());
        if !(across(a)..=across(b)).contains(&across(next))
            || !sheet.cell(a).is_some_and(|c| !c.text.is_empty())
        {
            continue;
        }
        let (a, b) = (along(a), along(b));
        if a.max(b) >= start {
            spans.push((a.min(b), a.max(b)));
        }
    }
    spans.sort_unstable();
    let mut target = edge;
    if let Some(&(a, _)) = spans.first() {
        target = a.max(start);
        let filled = sheet
            .cell(current.origin())
            .is_some_and(|c| !c.text.is_empty());
        if filled && target == start {
            for (a, b) in spans {
                if a > target + 1 {
                    break;
                }
                target = target.max(b);
            }
        }
    }
    if horizontal {
        pt(target * sign, next.y)
    } else {
        pt(next.x, target * sign)
    }
}

pub(super) fn parse_range(address: &str) -> Option<Rect> {
    fn cell(address: &str) -> Option<Point> {
        let s = address.trim().trim_start_matches('$');
        let n = s.bytes().take_while(|b| b.is_ascii_alphabetic()).count();
        if !(1..=3).contains(&n) {
            return None;
        }
        let col = s[..n].bytes().fold(0, |acc, x| {
            acc * 26 + i32::from(x.to_ascii_uppercase() - b'A' + 1)
        });
        let digits = s[n..].strip_prefix('$').unwrap_or(&s[n..]);
        if !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let row = digits.parse::<i32>().ok()?;
        let p = pt(col - 1, row - 1);
        p.cell().then_some(p)
    }
    let (a, b) = address.split_once(':').unwrap_or((address, address));
    Some(Rect::between(cell(a)?, cell(b)?))
}
