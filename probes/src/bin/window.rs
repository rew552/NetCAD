use eframe::egui::{self, *};
use netcad_probes::Block;

struct WindowCheck {
    block: Block,
    start: Option<Pos2>,
    cell: (i32, i32),
    frames: usize,
}

impl eframe::App for WindowCheck {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("機器名");
                ui.text_edit_singleline(&mut self.block.name);
                ui.label(format!("選択 {:?}", self.cell));
            });
            let (r, s) = ui.allocate_exact_size(vec2(600., 360.), Sense::click_and_drag());
            let p = ui.painter();
            for i in 0..=25 {
                let x = r.left() + i as f32 * 24.;
                p.vline(x, r.y_range(), (1., Color32::LIGHT_GRAY));
            }
            for i in 0..=15 {
                p.hline(
                    r.x_range(),
                    r.top() + i as f32 * 24.,
                    (1., Color32::LIGHT_GRAY),
                );
            }
            let pos = pos2(self.block.x as f32 * 24., self.block.y as f32 * 24.);
            let rect = Rect::from_min_size(r.min + pos.to_vec2(), vec2(192., 96.));
            p.rect_filled(rect, 0., Color32::from_rgb(20, 85, 124));
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                &self.block.name,
                FontId::proportional(17.),
                Color32::WHITE,
            );
            let label =
                p.layout_no_wrap("GE1".to_owned(), FontId::proportional(12.), Color32::WHITE);
            p.add(
                epaint::TextShape::new(rect.min + vec2(14., 38.), label, Color32::WHITE)
                    .with_angle(-std::f32::consts::FRAC_PI_2),
            );
            if let Some(at) = s.interact_pointer_pos() {
                if s.clicked() {
                    self.cell = (
                        ((at.x - r.min.x) / 24.) as i32,
                        ((at.y - r.min.y) / 24.) as i32,
                    );
                }
                if s.drag_started()
                    && ctx.input(|i| i.pointer.press_origin().is_some_and(|o| rect.contains(o)))
                {
                    self.start = Some(pos);
                }
                if let Some(pt) = self.start {
                    let to =
                        pt + ctx.input(|i| i.pointer.press_origin().map_or(Vec2::ZERO, |o| at - o));
                    self.block.drop_at(to.x.min(408.), to.y.min(264.));
                }
            }
            if s.drag_stopped() {
                self.start = None;
            }
        });
        self.frames += 1;
        if std::env::var_os("NETCAD_PROBE_ONCE").is_some() {
            if self.frames > 3 {
                println!("rendered {} frames", self.frames);
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            ctx.request_repaint();
        }
    }
}

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default().with_inner_size([640., 435.]),
        ..Default::default()
    };
    eframe::run_native(
        "NetCAD / window check",
        opts,
        Box::new(|cc| {
            let mut fonts = FontDefinitions::default();
            for filename in [
                "C:/Windows/Fonts/YuGothM.ttc",
                "/System/Library/Fonts/ヒラギノ角ゴシック W4.ttc",
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            ] {
                if let Ok(contents) = std::fs::read(filename) {
                    fonts
                        .font_data
                        .insert("jp".into(), FontData::from_owned(contents).into());
                    fonts
                        .families
                        .get_mut(&FontFamily::Proportional)
                        .unwrap()
                        .push("jp".into());
                    break;
                }
            }
            cc.egui_ctx.set_fonts(fonts);
            cc.egui_ctx.set_visuals(egui::Visuals::light());
            Ok(Box::new(WindowCheck {
                block: Block {
                    name: "スイッチ".into(),
                    x: 3,
                    y: 3,
                },
                start: None,
                cell: (0, 0),
                frames: 0,
            }))
        }),
    )
}
