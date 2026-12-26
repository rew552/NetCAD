use super::*;
use std::collections::HashSet;

#[derive(Clone)]
pub(in crate::ui) struct Preview {
    shapes: Vec<(Id, Rect, Rect)>,
    pub collisions: HashSet<Id>,
    pub names: Vec<String>,
    pub affected: usize,
}
impl App {
    pub(in crate::ui) fn preview_space(&self, axis: Axis, at: i32, count: i32) -> Result<Preview> {
        let sheet = self.sheet();
        let mut sim = Editor::from_document(self.edit().doc().clone())?;
        sim.apply(&[
            Command::SelectSheet { id: sheet.id },
            Command::Space {
                axis,
                at,
                count,
                confirm: true,
            },
        ])?;
        let mut shapes = sheet
            .shapes
            .iter()
            .zip(sim.sheet().shapes.iter())
            .filter(|(a, _)| !matches!(a.kind, Kind::Region | Kind::Lag | Kind::Team | Kind::Trunk))
            .map(|(a, b)| (a.id, a.bounds, b.bounds))
            .collect::<Vec<_>>();
        shapes.sort_unstable_by_key(|s| s.2.x);
        let mut collisions = HashSet::new();
        for (i, (id, a, b)) in shapes.iter().enumerate() {
            for (id2, c, d) in shapes.iter().skip(i + 1).take_while(|s| s.2.x < b.right()) {
                if !a.intersects(*c) && b.intersects(*d) {
                    collisions.extend([*id, *id2]);
                }
            }
        }
        let affected = sheet
            .cells
            .iter()
            .filter(|c| {
                let v = if axis == Axis::Row { c.at.y } else { c.at.x };
                count < 0 && (at..at - count).contains(&v)
            })
            .count();
        let names = sheet
            .shapes
            .iter()
            .filter(|s| collisions.contains(&s.id))
            .map(|s| {
                if s.name.is_empty() {
                    cell_name(s.bounds.origin())
                } else {
                    s.name.clone()
                }
            })
            .collect();
        Ok(Preview {
            shapes,
            collisions,
            names,
            affected,
        })
    }
    pub(super) fn space_dialog(
        &self,
        ui: &mut Ui,
        axis: &mut Axis,
        at: &mut i32,
        count: &mut i32,
    ) -> bool {
        let sign = count.signum();
        let previous = *axis;
        ui.horizontal(|ui| {
            ui.selectable_value(axis, Axis::Row, "行");
            ui.selectable_value(axis, Axis::Column, "列");
            if previous != *axis {
                *at = if *axis == Axis::Row {
                    self.cursor.y
                } else {
                    self.cursor.x
                };
            }
            let limit = if *axis == Axis::Row { ROWS } else { COLS };
            let mut index = *at + 1;
            ui.label("開始位置");
            ui.add(eg::DragValue::new(&mut index).range(1..=limit));
            *at = index - 1;
            if *axis == Axis::Column {
                ui.label(column_name(*at));
            }
            let mut n = count.abs();
            ui.label("個数");
            ui.add(eg::DragValue::new(&mut n).range(1..=limit - *at));
            *count = sign * n;
        });
        let slot = ui.make_persistent_id("preview");
        let key = slot.with((self.sheet().id, self.edit().serial(), *axis, *at, *count));
        let mut preview = ui.data_mut(|d| {
            d.get_temp::<(eg::Id, std::sync::Arc<Preview>)>(slot)
                .filter(|(k, _)| k == &key)
                .map(|(_, p)| p)
        });
        if preview.is_none() {
            match self.preview_space(*axis, *at, *count) {
                Ok(p) => {
                    let p = std::sync::Arc::new(p);
                    ui.data_mut(|d| d.insert_temp(slot, (key, p.clone())));
                    preview = Some(p);
                }
                Err(e) => {
                    ui.colored_label(DANGER, e.message);
                    return false;
                }
            }
        }
        let p = preview.unwrap();
        if let Some(bounds) = p.shapes.iter().map(|s| s.1.union(s.2)).reduce(Rect::union) {
            ui.add_space(5.);
            let (area, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 166.), eg::Sense::hover());
            let painter = ui.painter_at(area);
            painter.rect_filled(area, 6., PAPER);
            let scale = ((area.width() - 25.) / bounds.w as f32)
                .min((area.height() - 20.) / bounds.h as f32);
            let project = |r: Rect| {
                eg::Rect::from_min_size(
                    area.min
                        + vec2(12., 10.)
                        + scale * vec2((r.x - bounds.x) as f32, (r.y - bounds.y) as f32),
                    scale * vec2(r.w as f32, r.h as f32),
                )
            };
            for (id, a, b) in &p.shapes {
                if a != b {
                    dashed_box(&painter, project(*a), eg::Stroke::new(1.0_f32, MUTED));
                }
                let (fg, bg) = if p.collisions.contains(id) {
                    (DANGER, Color::from_rgba_unmultiplied(215, 70, 75, 80))
                } else {
                    (ACCENT, Color::from_rgba_unmultiplied(30, 145, 140, 50))
                };
                painter.rect(project(*b), 1., bg, (1., fg), eg::StrokeKind::Inside);
            }
            ui.label(subtle("破線は元の位置、実線は変更後の外形です。"));
        }
        if !p.collisions.is_empty() {
            ui.colored_label(
                DANGER,
                format!(
                    "新たに重なる図形 {} 個　{}",
                    p.collisions.len(),
                    p.names
                        .iter()
                        .take(5)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("、")
                ),
            );
        }
        if p.affected > 0 {
            ui.colored_label(
                AMBER,
                format!(
                    "文字または書式を含むセル {} 個が削除範囲にあります。",
                    p.affected
                ),
            );
        }
        true
    }
}
