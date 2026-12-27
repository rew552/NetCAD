use super::*;
use eg::{Key, Modifiers, TextEdit};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum EditClick {
    None,
    Open,
    Finish,
}

impl App {
    fn text_area(&self, map: Map, target: Target) -> eg::Rect {
        let sheet = self.sheet();
        let area = match target {
            Target::Cell(at) => sheet.cell_rect(at),
            Target::Object(id) => sheet
                .shape(id)
                .map(|s| {
                    if s.kind == Kind::Device {
                        s.heading_box()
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
    pub(super) fn inline(&mut self, ui: &mut Ui, m: Map, click: EditClick) {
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
        // egui retains the modal layer for one frame after closing it. Wait for
        // the canvas to become focusable before restoring the draft.
        if properties::forms::hold_editor(ui.ctx())
            || edit.initial && !ui.memory(|m| m.allows_interaction(ui.layer_id()))
        {
            edit.initial = true;
            self.view.inline = Some(edit);
            return;
        }
        let cell = matches!(edit.target, Target::Cell(_));
        let port = matches!(edit.target, Target::Port(..));
        // Use the same face, weight and anchor as the painted label. Keep
        // rotated port names horizontal while typing so the IME remains usable.
        let scene = self.scene();
        let painted = match edit.target {
            Target::Cell(_) => None,
            Target::Object(id) | Target::Port(id, _) => {
                scene.items.iter().find(|i| i.id == id).and_then(|item| {
                    item.parts.iter().find(|p| {
                        matches!(p.geom, Geometry::Text { .. })
                            && p.port
                                == match edit.target {
                                    Target::Port(_, port) => Some(port),
                                    _ => None,
                                }
                    })
                })
            }
        };
        let r = painted
            .map(|p| m.rect(p.frame))
            .unwrap_or_else(|| self.text_area(m, edit.target));
        let style = painted
            .map(|p| p.style.clone())
            .unwrap_or_else(|| self.current_style());
        let px =
            (m.zoom * f32::from(style.size.unwrap_or(if port { 13 } else { 14 }))).clamp(12., 64.);
        let font = document_font(&style, px);
        let align = match style
            .align
            .unwrap_or(if cell { Align::Left } else { Align::Center })
        {
            Align::Left => eg::Align::Min,
            Align::Right => eg::Align::Max,
            Align::Center => eg::Align::Center,
        };
        let row = ui.fonts_mut(|f| f.row_height(&font));
        let w = r.width().max(208.).min(m.zone.width()).min(640.);
        let h = (edit.text.lines().count().max(1) as f32 * row + 2.)
            .clamp(24., 220.)
            .min(m.zone.height());
        let mut corner = pos2(
            r.left() + (r.width() - w) * align.to_factor(),
            match style.vertical.unwrap_or_default() {
                Vertical::Middle if cell && edit.text.contains('\n') => r.top(),
                Vertical::Middle => r.center().y - h * 0.5,
                Vertical::Top => r.top(),
                Vertical::Bottom => r.bottom() - h,
            },
        );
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
            state
                .cursor
                .set_char_range(Some(eg::text::CCursorRange::one(last)));
            state.store(&ctx, id);
            edit.initial = false;
        }
        let composing = properties::forms::ime_input(&ctx, id, &edit.text, &mut edit.composing);
        if cell && !composing {
            ctx.input_mut(|input| {
                for event in &mut input.events {
                    if let eg::Event::Key {
                        key: key @ (Key::Semicolon | Key::Colon),
                        modifiers,
                        pressed: true,
                        ..
                    } = event
                        && (modifiers.ctrl || modifiers.command)
                        && !modifiers.alt
                    {
                        let format = if *key == Key::Colon || modifiers.shift {
                            "%H:%M"
                        } else {
                            "%Y/%m/%d"
                        };
                        *event = eg::Event::Text(chrono::Local::now().format(format).to_string());
                    }
                }
            });
        }
        let (escape, enter, tab, shift, fill, save) = ctx.input(|i| {
            let mut save = None;
            for event in &i.events {
                match event {
                    eg::Event::Key {
                        key: Key::S,
                        modifiers,
                        pressed: true,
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
            if composing {
                save = None;
            }
            let modifiers = i
                .events
                .iter()
                .find_map(|event| match event {
                    eg::Event::Key {
                        key: Key::Enter | Key::Tab,
                        pressed: true,
                        modifiers,
                        ..
                    } => Some(*modifiers),
                    _ => None,
                })
                .unwrap_or(i.modifiers);
            (
                !composing && i.key_pressed(Key::Escape),
                !composing && !modifiers.alt && i.key_pressed(Key::Enter),
                !composing && i.key_pressed(Key::Tab),
                modifiers.shift,
                modifiers.command || modifiers.ctrl,
                save,
            )
        });
        let widget = if port {
            TextEdit::singleline(&mut edit.text)
        } else {
            TextEdit::multiline(&mut edit.text)
                .return_key(eg::KeyboardShortcut::new(Modifiers::ALT, Key::Enter))
        };
        let preedit = if edit.composing {
            eg::text_edit::TextEditState::load(&ctx, id)
        } else {
            None
        };
        // A canvas click belongs between the two editors. Let the old
        // editor finish processing its text and the new one keep focus.
        let previous = (click != EditClick::None).then(|| {
            ctx.memory_mut(|m| {
                m.request_focus(id);
                std::mem::replace(
                    &mut m.options.input_options.surrender_focus_on,
                    eg::SurrenderFocusOn::Never,
                )
            })
        });
        let response = properties::forms::text_input(ui, id, |ui| {
            ui.put(
                area,
                widget
                    .id(id)
                    .font(font)
                    .margin(eg::Margin::symmetric(3, 1))
                    .horizontal_align(align)
                    .vertical_align(eg::Align::Center)
                    .min_size(area.size())
                    .desired_width(w)
                    .desired_rows(1)
                    .frame(false),
            )
        });
        if let Some(previous) = previous {
            ctx.memory_mut(|m| m.options.input_options.surrender_focus_on = previous);
        }
        if edit.composing {
            properties::forms::hold_ime_focus(&response, preedit);
        }
        if escape {
            ctx.memory_mut(|m| m.surrender_focus(id));
            ctx.request_discard("finish canvas editing");
            return;
        }
        let finish = click == EditClick::Finish || response.lost_focus();
        if edit.composing && finish {
            ctx.memory_mut(|mem| mem.request_focus(id));
            if click == EditClick::Finish {
                ctx.request_discard("keep unconfirmed text above the canvas");
            }
            self.view.inline = Some(edit);
            return;
        }
        self.view.inline = Some(edit);
        if enter || tab || save.is_some() || finish {
            ctx.memory_mut(|m| m.surrender_focus(id));
            ctx.request_discard("finish canvas editing");
            if let Some(as_new) = save {
                self.save(as_new);
            } else if cell && enter && fill {
                let mut draft = self.view.inline.take().unwrap();
                if !self.exec(Command::SetRangeText {
                    range: self.selection.range().unwrap(),
                    text: draft.text.clone(),
                }) {
                    draft.initial = true;
                    self.view.inline = Some(draft);
                }
            } else if self.commit_text() && cell && (tab || enter) {
                self.advance(tab, shift);
            }
        }
    }
}
