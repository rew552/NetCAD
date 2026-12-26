use super::*;

impl From<parts::DiagramUse> for Mode {
    fn from(usage: parts::DiagramUse) -> Self {
        match usage {
            parts::DiagramUse::Rough => Self::Rough,
            parts::DiagramUse::Physical => Self::Physical,
            parts::DiagramUse::Logical => Self::Logical,
        }
    }
}

impl ExamplePreview {
    fn new(key: &'static str) -> Result<Self> {
        let doc = sample::example_sheet(key)?;
        Ok(Self {
            key,
            scene: render::render(&doc.sheets[0], &doc),
        })
    }
    fn draw(&self, ui: &mut Ui, height: f32) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), eg::Sense::hover());
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        p.rect(r, 5., Color::WHITE, (1., LINE), eg::StrokeKind::Inside);
        let b = self.scene.bounds;
        let scale = ((r.width() - 24.) / b.w.max(1.)).min((r.height() - 24.) / b.h.max(1.));
        let region = eg::Rect::from_center_size(r.center(), vec2(b.w, b.h) * scale);
        let m = canvas::Map::new(region, vec2(b.x, b.y), scale);
        for part in self
            .scene
            .cells
            .iter()
            .chain(self.scene.items.iter().flat_map(|i| &i.parts))
        {
            canvas::paint::primitive(&p, m, part, None);
        }
    }
}

impl App {
    pub(in crate::ui) fn show_examples(&mut self) {
        let info = sample::EXAMPLES
            .iter()
            .find(|e| Mode::from(e.usage) == self.prefs.mode)
            .unwrap_or(&sample::EXAMPLES[0]);
        match ExamplePreview::new(info.key) {
            Ok(preview) => self.modal(Dialog::Examples(Box::new(preview))),
            Err(e) => self.warn(e),
        }
    }
    pub(super) fn examples_dialog(&mut self, ui: &mut Ui, preview: &mut ExamplePreview) {
        use parts::DiagramUse::*;
        let h = (ui.ctx().content_rect().height() - 240.).clamp(300., 450.);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.;
            ui.allocate_ui(vec2(210., h), |ui| {
                ui.vertical(|ui| {
                    eg::ScrollArea::vertical()
                        .id_salt(("example-list", self.prefs.mode as u8))
                        .max_height(h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let mut views = [
                                (Rough, "汎用"),
                                (Physical, "物理構成図"),
                                (Logical, "論理構成図"),
                            ];
                            views.sort_by_key(|(kind, _)| Mode::from(*kind) != self.prefs.mode);
                            for (kind, label) in views {
                                let mut items = sample::EXAMPLES
                                    .iter()
                                    .filter(|i| i.usage == kind)
                                    .peekable();
                                if items.peek().is_none() {
                                    continue;
                                }
                                ui.add_space(4.);
                                ui.label(subtle(label));
                                for info in items {
                                    let active = info.key == preview.key;
                                    if ui
                                        .add_sized(
                                            [ui.available_width(), 28.],
                                            eg::Button::selectable(active, info.title),
                                        )
                                        .clicked()
                                        && !active
                                    {
                                        match ExamplePreview::new(info.key) {
                                            Ok(p) => *preview = p,
                                            Err(e) => self.warn(e),
                                        }
                                    }
                                }
                            }
                        });
                });
            });
            ui.vertical(|ui| {
                let info = sample::example_info(preview.key).expect("known preview");
                ui.label(emphasis(info.title));
                ui.label(info.description);
                preview.draw(ui, h - 70.);
            });
        });
        ui.label(subtle(
            "選んだ 1 枚を新しい図面として開きます。編集中の図面には追加されません。",
        ));
    }
}
