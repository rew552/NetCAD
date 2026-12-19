use crate::*;
impl Sheet {
    pub(super) fn edit_cells(&mut self, r: Rect, mut edit: impl FnMut(&mut Cell)) -> Result<()> {
        // Merge sparse edits in one pass, including formatting of previously unused cells.
        let mut changes = vec![];
        for p in r.cells()? {
            let mut c = self.cell(p).cloned().unwrap_or(Cell {
                at: p,
                ..Default::default()
            });
            edit(&mut c);
            if !c.text.is_empty() || c.style != Style::default() {
                changes.push(c);
            }
        }
        self.cells.retain(|c| !r.contains(c.at));
        self.cells.extend(changes);
        self.sort_cells();
        Ok(())
    }
    pub(super) fn sort_cells(&mut self) {
        self.cells.sort_unstable_by_key(|c| (c.at.y, c.at.x));
    }
    pub(super) fn borders(&mut self, r: Rect, mode: Border) -> Result<()> {
        self.edit_cells(r, |c| {
            let p = c.at;
            let edge = u8::from(p.y == r.y)
                | (u8::from(p.x == r.right() - 1) << 1)
                | (u8::from(p.y == r.bottom() - 1) << 2)
                | (u8::from(p.x == r.x) << 3);
            let bits = match mode {
                Border::All => 15,
                Border::None => 0,
                Border::Outline => edge,
                Border::Inside => 15 ^ edge,
                Border::Top => edge & 1,
                Border::Right => edge & 2,
                Border::Bottom => edge & 4,
                Border::Left => edge & 8,
            };
            c.style.borders = if mode == Border::None {
                None
            } else {
                Some(c.style.borders.unwrap_or(0) | bits)
            };
        })
    }
    pub(super) fn clear_cells(&mut self, r: Rect, formats: bool) -> Result<()> {
        ensure!(r.valid(), "範囲が不正です");
        self.cells.retain_mut(|c| {
            if !r.contains(c.at) {
                return true;
            }
            c.text.clear();
            !formats && c.style != Style::default()
        });
        Ok(())
    }
    pub(super) fn merge(&mut self, r: Rect, confirm: bool) -> Result<()> {
        ensure!(
            r.valid() && (r.w > 1 || r.h > 1),
            "2セル以上を選択してください"
        );
        ensure!(
            self.merges
                .iter()
                .all(|m| !m.intersects(r) || r.encloses(*m)),
            "既存の結合範囲が分割されます"
        );
        if !confirm
            && self
                .cells
                .iter()
                .any(|c| r.contains(c.at) && c.at != r.origin() && !c.text.is_empty())
        {
            return Err(Error::confirm("結合すると左上以外の文字が失われます"));
        }
        self.cells.retain_mut(|c| {
            if r.contains(c.at) && c.at != r.origin() {
                c.text.clear();
                return c.style != Style::default();
            }
            true
        });
        self.merges.retain(|m| !r.encloses(*m));
        self.merges.push(r);
        self.merges.sort_unstable_by_key(|r| (r.y, r.x));
        Ok(())
    }
    pub(super) fn paste_tsv(&mut self, at: Point, text: &str) -> Result<()> {
        let rows = tsv::parse(text)?;
        let area = rect(
            at.x,
            at.y,
            rows.iter().map(Vec::len).max().unwrap_or(0) as i32,
            rows.len() as i32,
        );
        ensure!(area.valid(), "貼り付け先がシート外です");
        if area.w == 1 && area.h == 1 {
            let at = self.cell_rect(at).origin();
            let mut cell = self.cell(at).cloned().unwrap_or(Cell {
                at,
                ..Default::default()
            });
            cell.text = rows.into_iter().next().unwrap().into_iter().next().unwrap();
            self.put(cell);
            return Ok(());
        }
        ensure!(
            self.merges.iter().all(|r| !r.intersects(area)),
            "貼り付け範囲に結合セルがあります。結合を解除してください"
        );
        self.edit_cells(area, |c| {
            c.text = rows[(c.at.y - at.y) as usize]
                .get((c.at.x - at.x) as usize)
                .cloned()
                .unwrap_or_default();
        })
    }
    pub(super) fn replace(&mut self, sel: &Selection, from: &str, to: &str) -> Result<()> {
        ensure!(!from.is_empty(), "検索文字を入力してください");
        crate::validation::text(from, 4096)?;
        crate::validation::text(to, 4096)?;
        let mut budget = MAX_DOCUMENT;
        let mut change = |s: &mut String| -> Result<()> {
            let size = s.len() + s.matches(from).count() * to.len().saturating_sub(from.len());
            ensure!(
                size <= budget && size <= 131068,
                "置換後の文字数が上限を超えます"
            );
            budget -= size;
            *s = s.replace(from, to);
            Ok(())
        };
        match sel {
            Selection::Cells { range } => {
                ensure!(range.valid(), "範囲が不正です");
                for c in &mut self.cells {
                    if range.contains(c.at) {
                        change(&mut c.text)?;
                    }
                }
                self.cells
                    .retain(|c| !c.text.is_empty() || c.style != Style::default());
            }
            Selection::Objects { ids } => {
                self.require_ids(ids, true)?;
                for s in self.shapes.iter_mut().filter(|s| ids.contains(&s.id)) {
                    change(&mut s.name)?;
                }
                for l in self.links.iter_mut().filter(|l| ids.contains(&l.id)) {
                    change(&mut l.name)?;
                }
                for b in self.breakouts.iter_mut().filter(|b| ids.contains(&b.id)) {
                    change(&mut b.name)?;
                }
            }
        }
        Ok(())
    }
}
