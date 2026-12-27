use super::*;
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
        ctx.copy_text(text);
        self.clip = Some(Clip {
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
        self.clip.take_if(|c| c.text != text);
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
