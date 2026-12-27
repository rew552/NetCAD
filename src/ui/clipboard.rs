use super::*;
mod native;
// Tests and screenshot runs use an isolated clipboard unless they explicitly
// supply a private native pasteboard. Only the desktop entry point binds the OS.
#[derive(Default)]
pub(super) struct Clipboard {
    #[cfg(windows)]
    window: Option<std::num::NonZeroIsize>,
    #[cfg(any(test, feature = "ui-test"))]
    system: bool,
    #[cfg(all(feature = "ui-test", target_os = "macos"))]
    board: Option<objc2::rc::Retained<objc2_app_kit::NSPasteboard>>,
}

#[cfg(any(test, feature = "ui-test"))]
thread_local! {
    static GENERATION: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

impl Clipboard {
    pub(super) fn system(_cc: &eframe::CreationContext<'_>) -> Self {
        #[cfg(windows)]
        let window = {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            _cc.window_handle().ok().and_then(|h| match h.as_raw() {
                RawWindowHandle::Win32(w) => Some(w.hwnd),
                _ => None,
            })
        };
        Self {
            #[cfg(windows)]
            window,
            #[cfg(any(test, feature = "ui-test"))]
            system: true,
            #[cfg(all(feature = "ui-test", target_os = "macos"))]
            board: None,
        }
    }

    fn write(&self, ctx: &Context, text: &str) -> Option<u64> {
        #[cfg(any(test, feature = "ui-test"))]
        if !self.system {
            GENERATION.set(GENERATION.get() + 1);
            return Some(GENERATION.get());
        }
        self.native_write(ctx, text)
    }

    fn generation(&self) -> Option<u64> {
        #[cfg(any(test, feature = "ui-test"))]
        if !self.system {
            return Some(GENERATION.get());
        }
        self.native_generation()
    }
}

#[cfg(all(feature = "ui-test", target_os = "macos"))]
pub(super) fn check_private_pasteboard() {
    use objc2_app_kit::NSPasteboard;
    use objc2_foundation::{NSString, ns_string};
    let board = NSPasteboard::pasteboardWithUniqueName();
    let other = NSPasteboard::pasteboardWithName(&board.name());
    let format = ns_string!("public.utf8-plain-text");
    let mut app = App {
        clipboard: Clipboard {
            system: true,
            board: Some(board),
        },
        ..App::default()
    };
    let ctx = Context::default();
    let source = pt(0, 0);
    let dest = pt(1, 0);
    app.set_text("管理".into());
    app.format(Style {
        bold: Some(true),
        ..Style::default()
    });
    app.copy(&ctx, true);
    let initial = app.clip.as_ref().unwrap().generation;
    let text = other.stringForType(format).unwrap().to_string();
    assert_eq!(text, "管理");
    assert_eq!(other.changeCount() as u64, initial);
    let before = app.edit().snapshot();
    app.cell(dest, false);
    other.clearContents();
    assert!(other.setString_forType(&NSString::from_str(&text), format));
    assert_ne!(app.clipboard.generation(), Some(initial));
    app.paste(text.clone(), PasteKind::All);
    assert_eq!(app.sheet().cell(source), before.sheets[0].cell(source));
    assert_eq!(app.sheet().cell(dest).unwrap().text, text);
    assert_eq!(app.sheet().cell(dest).unwrap().style.bold, None);
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
    app.cell(source, false);
    app.copy(&ctx, false);
    app.cell(dest, false);
    app.paste(text, PasteKind::All);
    assert_eq!(app.sheet().cell(dest).unwrap().style.bold, Some(true));
    other.clearContents();
}

impl App {
    pub fn copy(&mut self, ctx: &Context, cut: bool) {
        if self.no_selection() {
            return;
        }
        let s = self.sheet();
        let data = match s.copy(&self.selection) {
            Ok(d) => d,
            Err(e) => {
                self.warn(e);
                return;
            }
        };
        let text = if data.with_cells {
            match s.tsv(data.area) {
                Ok(s) => s,
                Err(e) => {
                    self.warn(e);
                    return;
                }
            }
        } else {
            format!(
                "NetCAD 図形 {} 点  {}",
                data.content.order.len(),
                data.content.id
            )
        };
        // The native clipboard normalizes Windows newlines on paste.
        let normalized = text.replace("\r\n", "\n");
        let Some(generation) = self.clipboard.write(ctx, &text) else {
            self.clip = None;
            self.warn(
                "コピー元を確認できません。切り取りや書式の貼り付けにはコピーし直してください。",
            );
            return;
        };
        self.clip = Some(Clip {
            generation,
            source: s.id,
            sel: self.selection.clone(),
            data,
            text: normalized,
            cut,
            doc: self.edit().snapshot(),
        });
        self.request_paste = false;
        self.notify(if cut {
            "切り取りを準備しました。貼り付け先を選択してください"
        } else if !self.clip.as_ref().is_some_and(|c| c.data.with_cells) {
            "コピーしました"
        } else if cfg!(target_os = "macos") {
            "コピーしました　Option+⌘V で貼り付け形式を選択"
        } else {
            "コピーしました　Ctrl+Alt+V で貼り付け形式を選択"
        });
    }
    pub fn choose_paste(&mut self, ctx: &Context, text: Option<String>) {
        self.request_paste = false;
        self.notice = None;
        if text.is_none() {
            ctx.send_viewport_cmd(eg::ViewportCommand::RequestPaste);
        }
        let input = text.map(|s| self.paste_input(s));
        self.modal(Dialog::Paste(PasteKind::All, input));
    }

    /// Resolve the clipboard once, before offering any choices. A different
    /// payload invalidates the old selection and pending cut even on cancel.
    pub(super) fn paste_input(&mut self, text: String) -> PasteInput {
        self.clip
            .take_if(|c| c.text != text || self.clipboard.generation() != Some(c.generation));
        let size = if let Some(source) = &self.clip {
            let area = source.data.area;
            Ok((area.w, area.h))
        } else if is_object_marker(&text) {
            Err(Error::invalid(
                "図形・配線は同じ文書内でコピーし直してください。",
            ))
        } else {
            tsv::parse(&text).map(|rows| {
                (
                    rows.iter().map(Vec::len).max().unwrap_or(1) as i32,
                    rows.len() as i32,
                )
            })
        };
        PasteInput { text, size }
    }

    pub fn paste(&mut self, text: String, kind: PasteKind) {
        let input = self.paste_input(text);
        self.apply_paste(input, kind);
    }

    // A cut may be awaiting paste options or a second confirmation before
    // detaching connected objects. Never move the source on a stale request.
    pub(super) fn cut_is_current(&mut self) -> bool {
        if self
            .clip
            .as_ref()
            .is_some_and(|c| c.cut && self.clipboard.generation() == Some(c.generation))
        {
            return true;
        }
        self.clip = None;
        self.warn(
            "クリップボードが変わったため、切り取りを中止しました。もう一度切り取ってください。",
        );
        false
    }

    // The preview and every paste shortcut must agree on the visible destination.
    pub(super) fn paste_area(&self, input: &PasteInput) -> Result<Rect> {
        let (w, h) = input.size.clone()?;
        let objects = self.clip.as_ref().is_some_and(|c| !c.data.with_cells);
        let at = if let Some(range) = self.selection.range() {
            let at = range.origin();
            // Dragging from bottom-left to top-right can put this corner
            // inside a merge whose actual text lies outside the selection.
            if !objects && self.sheet().cell_rect(at).origin() != at {
                return Err(Error::invalid(
                    "結合セル全体を選んでから貼り付けてください。",
                ));
            }
            at
        } else if objects {
            self.sheet()
                .selection_rect(&self.selection)?
                .origin()
                .shifted(pt(1, 1))
        } else {
            return Err(Error::invalid("貼り付け先のセルを選んでください。"));
        };
        let area = rect(at.x, at.y, w, h);
        if !area.valid() {
            return Err(Error::invalid("貼り付け先がシート外です。"));
        }
        Ok(area)
    }

    pub(super) fn apply_paste(&mut self, input: PasteInput, kind: PasteKind) {
        let area = match self.paste_area(&input) {
            Ok(area) => area,
            Err(err) => return self.warn(err),
        };
        let at = area.origin();
        let source = self.clip.as_ref();
        if kind == PasteKind::Text && source.is_some_and(|c| !c.data.with_cells) {
            self.warn("図形・配線は通常の貼り付けを使ってください");
            return;
        }
        let text_from_cut = kind == PasteKind::Text && source.is_some_and(|c| c.cut);
        let clip = source.filter(|_| kind != PasteKind::Text).cloned();
        if kind == PasteKind::Formats {
            let Some(clip) = clip.filter(|c| c.data.with_cells && !c.cut) else {
                self.warn("コピー元が変わりました。セルをコピーし直してください");
                return;
            };
            let from = clip.data.area;
            if self.exec(Command::PasteFormats {
                from,
                cells: clip.data.content.cells,
                to: at,
            }) {
                self.select_range(area);
                self.notify("書式だけを貼り付けました");
            }
            return;
        }
        let (op, objects, cut) = if let Some(clip) = clip {
            let objects = !clip.data.with_cells;
            let op = if clip.cut {
                if !self.cut_is_current() {
                    return;
                }
                let original = clip.doc.sheets.iter().find(|s| s.id == clip.source);
                let source = self
                    .edit()
                    .doc()
                    .sheets
                    .iter()
                    .find(|s| s.id == clip.source);
                if original != source {
                    self.warn("切り取り元が変更されました。範囲を選び直してください");
                    return;
                }
                Command::Cut {
                    source: clip.source,
                    selection: clip.sel,
                    to: at,
                    confirm: false,
                }
            } else {
                Command::Paste {
                    data: Box::new(clip.data),
                    to: at,
                }
            };
            (op, objects, clip.cut)
        } else {
            (
                Command::PasteTsv {
                    at,
                    text: input.text,
                },
                false,
                false,
            )
        };
        let before = self.sheet().order.len();
        if self.exec(op) {
            if objects {
                self.select_pasted_objects(before);
            } else {
                self.cell(area.origin(), false);
                self.cell(area.last(), true);
            }
            // Text-only paste is a copy. Never let a later Cmd+V silently
            // finish an earlier cut after leaving the source in place.
            if cut || text_from_cut {
                self.clip = None;
            }
            self.notify(format!(
                "{} ～ {} に貼り付けました",
                cell_name(at),
                cell_name(area.last())
            ));
        }
    }
    // Drag-copy uses the same fragment and validation as paste without
    // replacing the user's clipboard or pending cut.
    pub(super) fn drag_copy(&mut self, delta: Point) {
        if delta == Point::default() {
            return;
        }
        let data = match self.sheet().copy(&self.selection) {
            Ok(d) => d,
            Err(e) => return self.warn(e),
        };
        let to = data.area.origin().shifted(delta);
        let before = self.sheet().order.len();
        let source = data.content.order.clone();
        if self.exec(Command::Paste {
            data: Box::new(data),
            to,
        }) {
            let ids = pasted_ids(&self.selection, &source, &self.sheet().order[before..]);
            self.objects(ids, None);
        }
    }

    // Paste appends the fragment in its original draw order. Restore only
    // explicitly selected objects, not their implicit contents or wiring.
    pub(super) fn select_pasted_objects(&mut self, before: usize) {
        let Some(clip) = &self.clip else { return };
        if clip.data.with_cells {
            return;
        }
        let source = &clip.data.content.order;
        let pasted = if clip.cut && clip.source == self.sheet().id {
            source.as_slice()
        } else {
            &self.sheet().order[before..]
        };
        let ids = pasted_ids(&clip.sel, source, pasted);
        self.objects(ids, None);
    }

    pub fn request_clipboard(&mut self, ctx: &Context, plain: bool) {
        self.request_paste = plain;
        ctx.send_viewport_cmd(eg::ViewportCommand::RequestPaste);
    }
}

pub(super) fn is_object_marker(text: &str) -> bool {
    text.strip_prefix("NetCAD 図形 ")
        .and_then(|s| s.split_once(" 点  "))
        .is_some_and(|(count, id)| count.parse::<usize>().is_ok() && Id::parse_str(id).is_ok())
}

fn pasted_ids(sel: &Selection, source: &[Id], pasted: &[Id]) -> Vec<Id> {
    let selected: std::collections::HashSet<_> = sel.ids().iter().collect();
    source
        .iter()
        .zip(pasted)
        .filter_map(|(old, new)| selected.contains(old).then_some(*new))
        .collect()
}
