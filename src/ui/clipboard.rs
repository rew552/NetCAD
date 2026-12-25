use super::*;
impl App {
    pub fn copy(&mut self, ctx: &Context, cut: bool) {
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
        ctx.copy_text(text.clone());
        self.clip = Some(Clip {
            source: s.id,
            sel: self.selection.clone(),
            data,
            text,
            cut,
            doc: self.edit().snapshot(),
        });
        self.notify(if cut {
            "切り取りを準備しました。貼り付け先を選択してください"
        } else {
            "コピーしました"
        });
    }
    pub fn paste(&mut self, text: String, plain: bool) {
        let mut at = self.selection.range().map_or(self.cursor, Rect::origin);
        let clip = self
            .clip
            .as_ref()
            .filter(|c| !plain && c.text.replace("\r\n", "\n") == text.replace("\r\n", "\n"))
            .cloned();
        if std::mem::take(&mut self.paste_formats) {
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
                self.select_range(rect(at.x, at.y, from.w, from.h));
            }
            return;
        }
        let (area, op, objects, cut) = if let Some(clip) = clip {
            if self.single().is_some() || !self.selection.ids().is_empty() {
                at = self
                    .sheet()
                    .selection_rect(&self.selection)
                    .unwrap_or(clip.data.area)
                    .origin()
                    .shifted(pt(1, 1));
            }
            let area = rect(at.x, at.y, clip.data.area.w, clip.data.area.h);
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
            (area, op, objects, clip.cut)
        } else {
            if text.starts_with("NetCAD 図形 ") && !plain {
                self.warn("図形は同じ文書内で貼り付けてください");
                return;
            }
            let rows = match tsv::parse(&text) {
                Ok(v) => v,
                Err(e) => {
                    self.warn(e);
                    return;
                }
            };
            let r = rect(
                at.x,
                at.y,
                rows.iter().map(Vec::len).max().unwrap_or(1) as i32,
                rows.len() as i32,
            );
            (r, Command::PasteTsv { at, text }, false, false)
        };
        let before = self.sheet().order.len();
        if self.exec(op) {
            if objects {
                self.select_pasted_objects(before);
            } else {
                self.cell(area.origin(), false);
                self.cell(area.last(), true);
            }
            if cut {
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
        self.paste_formats = false;
        ctx.send_viewport_cmd(eg::ViewportCommand::RequestPaste);
    }
}

fn pasted_ids(sel: &Selection, source: &[Id], pasted: &[Id]) -> Vec<Id> {
    let selected: std::collections::HashSet<_> = sel.ids().iter().collect();
    source
        .iter()
        .zip(pasted)
        .filter_map(|(old, new)| selected.contains(old).then_some(*new))
        .collect()
}
