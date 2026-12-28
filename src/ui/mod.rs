mod actions;
mod catalog;
use catalog::{Catalog, LibraryAction};
mod bar;
mod clipboard;
mod files;
mod keys;
mod menus;
mod navigation;
mod state;
mod widgets;
use state::*;
use workspace::{Local, Mode, Settings};
mod theme;
use theme::*;
mod canvas;
use eframe::egui as eg;
use eg::{Color32 as Color, Context, Pos2, Ui, Vec2, pos2, vec2};
use netcad::*;
use std::path::{Path, PathBuf};
mod workspace;
use workspace::Workspace;

mod dialogs;
mod library;
mod properties;
#[cfg(any(test, feature = "ui-test"))]
#[path = "../../tests/fixtures/rack.rs"]
mod rack;
#[cfg(feature = "ui-test")]
mod smoke;
#[cfg(test)]
mod tests;

fn install(ctx: &Context) {
    theme::install_theme(ctx);
    ctx.add_plugin(PointerPasses::default());
}

fn icon() -> eg::IconData {
    let tree = resvg::usvg::Tree::from_str(
        include_str!("../../resources/netcad.svg"),
        &Default::default(),
    )
    .unwrap();
    let mut map = resvg::tiny_skia::Pixmap::new(256, 256).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut map.as_mut(),
    );
    let rgba = map
        .pixels()
        .iter()
        .flat_map(|c| {
            let c = c.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    eg::IconData {
        rgba,
        width: 256,
        height: 256,
    }
}
pub fn run(path: Option<PathBuf>, example: Option<&'static sample::ExampleInfo>) -> eframe::Result {
    #[cfg(feature = "ui-test")]
    let start = std::time::Instant::now();
    let options = eframe::NativeOptions {
        viewport: eg::ViewportBuilder::default()
            .with_icon(icon())
            .with_inner_size([1440., 900.])
            .with_min_inner_size([900., 600.])
            .with_title("NetCAD"),
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        "NetCAD",
        options,
        Box::new(move |cc| {
            #[cfg(target_os = "macos")]
            remove_direct_quit();
            install(&cc.egui_ctx);
            #[cfg(feature = "ui-test")]
            if let Some(dir) = std::env::var_os("NETCAD_TEST_OUTPUT") {
                return Ok(Box::new(smoke::Capture::new(dir.into(), start)));
            }
            Ok(Box::new(App::init(
                path,
                example,
                clipboard::Clipboard::system(cc),
            )))
        }),
    )
}

// winit's built-in Quit invokes terminate: directly, bypassing window close
// events. Keep the other system menu items and let the editor handle Cmd-Q.
#[cfg(target_os = "macos")]
fn remove_direct_quit() {
    use objc2::{MainThreadMarker, sel};
    use objc2_app_kit::NSApplication;
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(menu) = NSApplication::sharedApplication(mtm)
        .mainMenu()
        .and_then(|bar| bar.itemAtIndex(0))
        .and_then(|item| item.submenu())
    else {
        return;
    };
    for index in 0..menu.numberOfItems() {
        if menu
            .itemAtIndex(index)
            .is_some_and(|item| item.action() == Some(sel!(terminate:)))
        {
            menu.removeItemAtIndex(index);
            if index > 0
                && menu
                    .itemAtIndex(index - 1)
                    .is_some_and(|item| item.isSeparatorItem())
            {
                menu.removeItemAtIndex(index - 1);
            }
            break;
        }
    }
}

fn close_requested(input: &eg::InputState) -> bool {
    input.viewport().close_requested()
        || input.events.iter().any(|event| {
            matches!(
                event,
                eg::Event::Key {
                    key: eg::Key::Q | eg::Key::W | eg::Key::F4,
                    modifiers,
                    pressed: true,
                    repeat: false,
                    ..
                } if (modifiers.command || modifiers.ctrl) && !modifiers.alt && !modifiers.shift
            )
        })
}

impl App {
    fn sync_inspector(&mut self, ctx: &Context, panel: eg::Id, default_width: f32) {
        let open = self.needs_inspector();
        if open == self.view.inspector_open
            || self.view.drag.is_some()
            || self.view.inline.is_some()
        {
            return;
        }
        // If the panel would cover or move the clicked object, let egui
        // finish recognizing a double-click before changing the viewport.
        if open
            && !self.view.fit
            && self.view.hover.is_some()
            && let Some(id) = self.single()
            && let Some(map) = self.view.map
            && let Some(r) = self.sheet().object_rect(id)
        {
            let width = eg::containers::panel::PanelState::load(ctx, panel)
                .map_or(default_width, |state| state.rect.width());
            if map.rect(r.into()).right() + 10. > map.zone.right() - width {
                let delay = ctx.options(|o| o.input_options.max_double_click_delay) as f32
                    - ctx.input(|i| i.pointer.time_since_last_click());
                if delay > 0. {
                    ctx.request_repaint_after(std::time::Duration::from_secs_f32(delay));
                    return;
                }
            }
        }
        self.view.inspector_open = open;
        self.view.fitted = None;
    }

    fn show(&mut self, ctx: &Context) {
        if self.quitting {
            ctx.send_viewport_cmd(eg::ViewportCommand::Close);
            return;
        }
        let closing = ctx.input(close_requested);
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(eg::ViewportCommand::CancelClose);
        }
        self.poll_job();
        let title = format!(
            "{}{}{}  ·  NetCAD",
            if self.ws.dirty() { "● " } else { "" },
            self.ws.name(),
            if self.ws.read_only() {
                "  (読み取り専用)"
            } else {
                ""
            }
        );
        if self.last_title != title {
            self.last_title = title.clone();
            ctx.send_viewport_cmd(eg::ViewportCommand::Title(title));
        }
        // A click can trigger the IME to commit, even after mouse-up in
        // this frame. Deliver the whole composition to its original editor.
        if ctx.input(|i| i.pointer.any_click())
            && (self.view.inline.as_ref().is_some_and(|e| e.composing)
                || properties::forms::composing(ctx))
        {
            ctx.input_mut(|i| i.events.sort_by_key(|e| !matches!(e, eg::Event::Ime(_))));
        }
        let after_click = self.keys(ctx);
        // Undo can reset a gesture. Capture a new press only after the
        // commands that preceded it have finished.
        let selection_area = self
            .view
            .map
            .filter(|_| self.tool == Tool::Select)
            .map(|m| m.zone);
        self.view.primary.update(ctx, selection_area);
        let width = ctx.content_rect().width();
        let compact = width < 1170.;
        let right = eg::Id::new(("right", compact));
        let right_width = if compact { 226. } else { 274. };
        self.sync_inspector(ctx, right, right_width);
        let white = eg::Frame::NONE.fill(Color::WHITE);
        let soft = eg::Frame::NONE.fill(PAPER);
        eg::TopBottomPanel::top("header")
            .exact_height(52.)
            .frame(white)
            .show(ctx, |ui| self.header_bar(ui));
        eg::TopBottomPanel::top("tools")
            .exact_height(43.)
            .frame(soft)
            .show(ctx, |ui| self.tool_bar(ui));
        eg::TopBottomPanel::bottom("status")
            .exact_height(25.)
            .frame(soft)
            .show(ctx, |ui| self.status(ui));
        eg::TopBottomPanel::bottom("sheets")
            .exact_height(40.)
            .frame(white)
            .show(ctx, |ui| self.footer(ui));
        // Keep user-resized widths per layout. The content keeps a single
        // identity so changing width doesn't interrupt text entry or search.
        if self.prefs.left {
            eg::SidePanel::left(eg::Id::new(("left", compact)))
                .resizable(true)
                .default_width(if compact { 196. } else { 240. })
                .width_range(180.0..=(width * 0.218).clamp(196., 350.))
                .frame(white.inner_margin(eg::Margin::symmetric(if compact { 9 } else { 12 }, 10)))
                .show(ctx, |ui| {
                    ui.set_min_width(ui.available_width().floor());
                    ui.scope_builder(eg::UiBuilder::new().id("library-content"), |ui| {
                        self.library(ui)
                    });
                });
        }
        let before_properties = self.edit().serial();
        if self.view.inspector_open {
            eg::SidePanel::right(right)
                .resizable(true)
                .default_width(right_width)
                .width_range(208.0..=(width * 0.25).clamp(225., 420.))
                .frame(white.inner_margin(eg::Margin::symmetric(if compact { 10 } else { 14 }, 12)))
                .show(ctx, |ui| {
                    if ui.rect_contains_pointer(ui.max_rect())
                        && ctx.input(|i| i.pointer.any_pressed())
                    {
                        self.focus = Focus::Right;
                    }
                    ui.scope_builder(eg::UiBuilder::new().id("property-content"), |ui| {
                        self.properties(ui)
                    });
                });
        }
        // A canvas click can change the selected cell or wire. Resolve the
        // inspector first, while its original target is still selected.
        let pending = self.finish_properties(ctx, before_properties);
        let ready = pending.is_ok();
        eg::CentralPanel::default().frame(white).show(ctx, |ui| {
            self.canvas(ui, ready && !properties::forms::composing(ctx), after_click)
        });
        // The inline editor must also receive this frame's text before a
        // save or navigation requested in the same frame can run.
        if let Ok(Some(action)) = pending
            && self.dialog.is_none()
        {
            self.after_edit(ctx, action);
        }
        if ready && self.dialog.is_none() {
            if closing {
                self.request(Next::Quit);
                ctx.request_repaint();
            } else if let Some(path) =
                ctx.input(|i| i.raw.dropped_files.iter().find_map(|x| x.path.clone()))
            {
                if path
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("ncad"))
                {
                    self.request(Next::Open(path));
                } else if path
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("ncadlib"))
                {
                    match parts::Library::read(&path) {
                        Ok(lib) => self.modal(Dialog::Library(LibraryAction::Import(lib))),
                        Err(e) => self.warn(e),
                    }
                } else {
                    self.warn("図面は .ncad、部品集は .ncadlib 形式です");
                }
            }
        }
        self.dialogs(ctx);
        // TextEdit queues its copy for the end of this frame. Disarm the
        // pending canvas cut even if the OS refuses that later write.
        if self.clip.is_some()
            && self.dialog.is_none()
            && ctx.output(|o| {
                o.commands
                    .iter()
                    .any(|cmd| matches!(cmd, eg::OutputCommand::CopyText(_)))
            })
        {
            self.clip = None;
        }
        if !self.quitting
            && let Err(e) = self.local.update(ctx, &self.ws)
        {
            self.warn(format!("自動復旧データを保存できません。{e}"));
        }
        self.notice(ctx);
    }
    fn notice(&mut self, ctx: &Context) {
        let Some(msg) = self.notice.as_ref() else {
            return;
        };
        let limit = std::time::Duration::from_secs(if msg.message.contains('\n') { 18 } else { 5 });
        if !msg.error && msg.time.elapsed() > limit {
            self.notice = None;
            return;
        }
        if !msg.error {
            ctx.request_repaint_after(limit.saturating_sub(msg.time.elapsed()));
        }
        let mut close = false;
        eg::Area::new(eg::Id::new("notice"))
            .order(eg::Order::Tooltip)
            .movable(false)
            .anchor(eg::Align2::CENTER_BOTTOM, vec2(0., -83.))
            .show(ctx, |ui| {
                eg::Frame::NONE
                    .fill(if msg.error { DANGER } else { INK })
                    .corner_radius(7.)
                    .inner_margin(eg::Margin::symmetric(13, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.set_max_width(590.);
                            if msg.error {
                                ui.label(
                                    eg::RichText::new("!").font(bold(16.)).color(Color::WHITE),
                                );
                            }
                            ui.add(
                                eg::Label::new(eg::RichText::new(&msg.message).color(Color::WHITE))
                                    .wrap(),
                            );
                            close = ui
                                .add(
                                    eg::Button::new(eg::RichText::new("×").color(Color::WHITE))
                                        .frame(false),
                                )
                                .on_hover_text("通知を閉じる")
                                .clicked();
                        });
                    });
            });
        if close {
            self.notice = None;
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.show(ctx);
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if self.quitting {
            return;
        }
        // Direct OS termination can bypass Close. The loop is already exiting,
        // so we can only preserve confirmed edits in a separate recovery file.
        self.commit_text();
        if let Err(err) = self.local.checkpoint(&self.ws) {
            eprintln!("復旧データを保存できません。{err}");
        }
        if let Err(err) = self.local.save_settings(&self.prefs) {
            eprintln!("表示設定を保存できません。{err}");
        }
    }
}
