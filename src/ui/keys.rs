use super::*;
use eg::{Event, Key, Modifiers};

impl App {
    pub fn keys(&mut self, ctx: &Context) {
        if self.dialog.is_some() || self.view.inline.is_some() || eg::Popup::is_any_open(ctx) {
            return;
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        let special = ctx.input(|i| i.modifiers.alt && (i.modifiers.ctrl || i.modifiers.command));
        for event in events {
            match &event {
                Event::Text(t)
                    if !t.is_empty() && !ctx.input(|i| i.modifiers.ctrl || i.modifiers.command) =>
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
                Event::Ime(eg::ImeEvent::Preedit(t) | eg::ImeEvent::Commit(t)) if !t.is_empty() => {
                    self.begin_text(Some(String::new()));
                    break;
                }
                Event::Paste(_) if special => self.modal(Dialog::Paste),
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
                self.paste(text, plain)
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
    fn shortcut(&mut self, _ctx: &Context, key: Key, m: Modifiers) {
        use Key::*;
        let cmd = m.command || m.ctrl;
        let direction = match key {
            ArrowRight => Some(pt(1, 0)),
            ArrowLeft => Some(pt(-1, 0)),
            ArrowUp => Some(pt(0, -1)),
            ArrowDown => Some(pt(0, 1)),
            _ => None,
        };
        if key == Escape {
            if self.view.drag.is_none() && self.view.wire.is_none() && self.tool == Tool::Select {
                self.cell(self.cursor, false);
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
        if let Some(dir) = direction {
            if self.selection.range().is_some() {
                self.navigate(dir, m.shift, cmd);
            } else {
                self.move_selection(dir);
            }
            return;
        }
        if cmd {
            match key {
                S => {
                    self.save(m.shift);
                }
                N => self.request(Next::Blank),
                O => self.open_dialog(),
                Z => self.history(m.shift),
                Y => self.history(true),
                A => {
                    if self.selection.range().is_some() {
                        if let Some(r) = self.sheet().used_cells() {
                            self.cell(r.origin(), false);
                            self.cell(r.last(), true);
                        }
                    } else {
                        let ids = self
                            .sheet()
                            .order
                            .iter()
                            .copied()
                            .filter(|id| !self.sheet().locked(*id))
                            .collect();
                        self.objects(ids, None)
                    }
                }
                H | F => self.search_panel(key == H),
                V if m.alt => self.modal(Dialog::Paste),
                B | I | U => self.font_toggle(key),
                Num1 => self.prefs.right = true,
                D | R => self.repeat(Repeatable::Repeat(
                    if key == D { Axis::Row } else { Axis::Column },
                    1,
                    0,
                    false,
                )),
                Plus | Equals | Minus => self.space(
                    self.header.unwrap_or(Axis::Row),
                    if key == Minus { -1 } else { 1 },
                ),
                Space => self.header(Axis::Column, self.cursor.x, self.cursor.x),
                PageUp | PageDown => self.sheet_step(if key == PageUp { -1 } else { 1 }),
                G => {
                    let ids = self.selection.ids().to_vec();
                    if !ids.is_empty() {
                        self.exec(if m.shift {
                            Command::Ungroup { ids }
                        } else {
                            Command::GroupObjects { ids }
                        });
                    }
                }
                _ => {}
            }
            return;
        }
        match key {
            Space if m.shift => self.header(Axis::Row, self.cursor.y, self.cursor.y),
            Delete | Backspace => self.remove(),
            F1 => self.modal(Dialog::Help),
            F2 => self.begin_text(None),
            F4 => {
                if let Some(op) = self.last.clone() {
                    self.repeat(op)
                }
            }
            Enter | Tab if self.selection.range().is_some() => {
                let d = if m.shift { -1 } else { 1 };
                self.navigate(if key == Tab { pt(d, 0) } else { pt(0, d) }, false, false);
            }
            _ => {}
        }
    }
    pub fn search_panel(&mut self, replacing: bool) {
        self.prefs.left = true;
        self.lib.panel = Panel::Objects;
        self.lib.replacing = replacing;
        self.lib.focus_search = true;
    }
    pub fn font_toggle(&mut self, key: Key) {
        let prev = self.current_style();
        let mut style = Style::default();
        match key {
            Key::B => style.bold = Some(!prev.bold.unwrap_or(false)),
            Key::I => style.italic = Some(!prev.italic.unwrap_or(false)),
            Key::U => style.underline = Some(!prev.underline.unwrap_or(false)),
            _ => return,
        }
        self.format(style)
    }
    pub fn navigate(&mut self, d: Point, extend: bool, jump: bool) {
        let s = self.sheet();
        let r = s.cell_rect(self.cursor);
        let mut at = if d.x > 0 {
            pt(r.right(), self.cursor.y)
        } else if d.x < 0 {
            pt(r.x - 1, self.cursor.y)
        } else if d.y > 0 {
            pt(self.cursor.x, r.bottom())
        } else {
            pt(self.cursor.x, r.y - 1)
        };
        if jump {
            let horizontal = d.x != 0;
            let positive = d.x + d.y > 0;
            let mut along: Vec<_> = s
                .cells
                .iter()
                .filter(|c| !c.text.is_empty())
                .filter_map(|c| {
                    if horizontal && c.at.y == at.y {
                        Some(c.at.x)
                    } else if !horizontal && c.at.x == at.x {
                        Some(c.at.y)
                    } else {
                        None
                    }
                })
                .collect();
            if !positive {
                along.reverse();
            }
            let mut value = if horizontal { at.x } else { at.y };
            let mut found = false;
            for n in along {
                if (positive && n < value) || (!positive && n > value) {
                    continue;
                }
                if n != value && (!found || n.abs_diff(value) != 1) {
                    if !found {
                        value = n;
                    }
                    break;
                }
                value = n;
                found = true;
            }
            if horizontal {
                at.x = value
            } else {
                at.y = value
            }
        }
        if at.cell() {
            self.cell(at, extend);
            self.view.jump = Some(self.sheet().cell_rect(at));
        }
    }
}
