use super::*;
use eg::{Key, Modifiers, TextEdit};
impl App {
    fn text_area(&self, map: Map, target: Target) -> eg::Rect {
        let sheet = self.sheet();
        let area = match target {
            Target::Cell(at) => sheet.cell_rect(at),
            Target::Object(id) => sheet
                .shape(id)
                .map(|s| {
                    if s.kind == Kind::Device {
                        s.center_box()
                    } else {
                        s.bounds
                    }
                })
                .ok()
                .or_else(|| sheet.object_rect(id))
                .unwrap_or_default(),
            Target::Port(id, port) => sheet
                .shape(id)
                .ok()
                .and_then(|s| s.port_layout().into_iter().find(|x| x.id == port))
                .map(|x| x.bounds)
                .unwrap_or_default(),
        };
        map.rect(area.into())
    }
    pub(super) fn inline(&mut self, ui: &mut Ui, m: Map) {
        let Some(mut edit) = self.view.inline.take() else {
            if self.dialog.is_none()
                && !ui.ctx().wants_keyboard_input()
                && let Some(target) = self.target()
            {
                let r = self.text_area(m, target);
                if m.zone.intersects(r) {
                    ui.ctx().output_mut(|o| {
                        o.ime = Some(eg::output::IMEOutput {
                            rect: r,
                            cursor_rect: eg::Rect::from_min_size(r.min, vec2(1., r.height())),
                        })
                    });
                }
            }
            return;
        };
        let cell = matches!(edit.target, Target::Cell(_));
        let port = matches!(edit.target, Target::Port(..));
        let r = self.text_area(m, edit.target);
        let px = (m.zoom * 14.).clamp(13., 34.);
        let w = r.width().max(208.).min(m.zone.width()).min(640.);
        let h = if port {
            px + 13.
        } else {
            ((edit.text.lines().count().max(1) as f32 + 0.2) * px * 1.5 + 6.).min(220.)
        };
        let mut corner = if cell {
            r.min
        } else {
            r.center() - vec2(w, h) * 0.5
        };
        corner = corner.min(m.zone.max - vec2(w, h)).max(m.zone.min);
        let area = eg::Rect::from_min_size(corner, vec2(w, h));
        ui.painter().rect(
            area.expand(2.),
            2.,
            Color::WHITE,
            (2., BLUE),
            eg::StrokeKind::Outside,
        );
        let id = ui.id().with("canvas-text");
        let ctx = ui.ctx().clone();
        if edit.initial {
            // egui collapses an active IME selection when a widget first
            // gains focus. Keep the initial preedit selected for replacement.
            ctx.input_mut(|i| {
                i.events
                    .retain(|ev| !matches!(ev, eg::Event::Ime(eg::ImeEvent::Enabled)))
            });
            ctx.memory_mut(|mem| mem.request_focus(id));
            let mut state = eg::text_edit::TextEditState::default();
            let last = eg::text::CCursor::new(edit.text.chars().count());
            state.cursor.set_char_range(Some(if edit.replace {
                eg::text::CCursorRange::two(eg::text::CCursor::new(0), last)
            } else {
                eg::text::CCursorRange::one(last)
            }));
            state.store(&ctx, id);
            edit.initial = false;
        }
        let (escape, enter, tab, shift, save) = ctx.input_mut(|i| {
            // The key that accepts an IME candidate can precede its Commit
            // event by one or more frames. It must not advance to the next cell.
            let mut composing = edit.composing;
            let mut save = None;
            for event in &i.events {
                match event {
                    eg::Event::Ime(eg::ImeEvent::Preedit(text)) => {
                        composing = true;
                        edit.composing = !text.is_empty();
                    }
                    eg::Event::Ime(eg::ImeEvent::Commit(_) | eg::ImeEvent::Disabled) => {
                        composing = true;
                        edit.composing = false;
                    }
                    eg::Event::Key {
                        key: Key::S,
                        modifiers,
                        pressed: true,
                        ..
                    } if modifiers.command || modifiers.ctrl => save = Some(modifiers.shift),
                    _ => {}
                }
            }
            if composing {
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
                save = None;
            }
            (
                !composing && i.key_pressed(Key::Escape),
                !composing && !i.modifiers.alt && i.key_pressed(Key::Enter),
                !composing && i.key_pressed(Key::Tab),
                i.modifiers.shift,
                save,
            )
        });
        let widget = if port {
            TextEdit::singleline(&mut edit.text)
        } else {
            TextEdit::multiline(&mut edit.text)
                .return_key(eg::KeyboardShortcut::new(Modifiers::ALT, Key::Enter))
        };
        let response = ui.put(
            area,
            widget
                .id(id)
                .font(eg::FontId::proportional(px))
                .desired_width(w)
                .desired_rows(1)
                .frame(false),
        );
        if escape {
            ctx.memory_mut(|m| m.surrender_focus(id));
            ctx.request_discard("finish canvas editing");
            return;
        }
        if edit.composing && response.lost_focus() {
            ctx.memory_mut(|mem| mem.request_focus(id));
            self.view.inline = Some(edit);
            return;
        }
        self.view.inline = Some(edit);
        if enter || tab || save.is_some() || response.lost_focus() {
            ctx.memory_mut(|m| m.surrender_focus(id));
            ctx.request_discard("finish canvas editing");
            if let Some(as_new) = save {
                self.save(as_new);
            } else if self.commit_text() && cell && (tab || enter) {
                let d = if shift { -1 } else { 1 };
                self.navigate(if tab { pt(d, 0) } else { pt(0, d) }, false, false);
            }
        }
    }
}
