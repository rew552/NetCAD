//! Opt-in native rendering checks. Always isolated, never reads a real document.
use super::*;
pub(super) struct Capture {
    app: App,
    dir: PathBuf,
    frame: u32,
    step: usize,
}
impl Capture {
    pub fn new(dir: PathBuf) -> Self {
        std::fs::create_dir(&dir).expect("Use a new, empty output path");
        Self {
            app: App::default(),
            dir,
            frame: 0,
            step: 0,
        }
    }
}
impl eframe::App for Capture {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if self.step >= 9 {
            ctx.send_viewport_cmd(eg::ViewportCommand::Close);
            return;
        }
        self.app.show(ctx);
        self.frame += 1;
        if self.frame == 18 {
            ctx.send_viewport_cmd(eg::ViewportCommand::Screenshot(eg::UserData::default()));
        }
        if let Some(image) = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                eg::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        }) {
            let size =
                resvg::tiny_skia::IntSize::from_wh(image.width() as u32, image.height() as u32)
                    .unwrap();
            let bytes = image.pixels.iter().flat_map(|c| c.to_array()).collect();
            let buffer = resvg::tiny_skia::Pixmap::from_vec(bytes, size).unwrap();
            buffer
                .save_png(self.dir.join(format!("screen-{}.png", self.step)))
                .unwrap();
            self.step += 1;
            self.frame = 0;
            match self.step {
                1 => {
                    self.app.proceed(Next::Sample);
                    self.app.prefs.mode = Mode::Physical;
                }
                2 => {
                    let id = self.app.sheet().shapes[0].id;
                    self.app.objects(vec![id], None);
                }
                3 => {
                    self.app.sheet_step(1);
                    self.app.view.fit = true;
                    self.app.prefs.mode = Mode::Logical;
                    self.app.lib.panel = Panel::Styles;
                    let id = self.app.sheet().links.last().unwrap().id;
                    self.app.objects(vec![id], None);
                }
                4 => {
                    self.app.sheet_step(1);
                    self.app.view.fit = true;
                    self.app.prefs.mode = Mode::Table;
                    self.app.cell(pt(1, 6), false);
                    self.app.cell(pt(38, 12), true);
                }
                5 => {
                    self.app.sheet_step(-1);
                    self.app.sheet_step(-1);
                    self.app.prefs.mode = Mode::Physical;
                    let id = self.app.sheet().shapes[0].id;
                    self.app.objects(vec![id], None);
                    self.app.view.fit = true;
                    self.app.modal(Dialog::Ports(
                        id,
                        vec![
                            PortRow::default(),
                            PortRow {
                                prefix: "TE".into(),
                                side: Side::Top,
                                ..PortRow::default()
                            },
                        ],
                    ));
                }
                6 => self.app.legend_dialog(None, false),
                7 => self.app.modal(Dialog::Space(Axis::Column, 8, -5)),
                8 => self.app.modal(Dialog::Cable(CableConfig::default())),
                _ => {}
            }
        }
        assert!(self.frame < 300, "screenshot timed out");
        ctx.request_repaint();
    }
}
