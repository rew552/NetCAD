//! Opt-in native rendering checks. Always isolated, never reads a real document.
use super::*;
use std::time::Instant;
#[path = "../../tests/fixtures/campus.rs"]
mod fixture;

const CAMPUS: usize = 12;
const WARMUP: u32 = 30;
const FRAMES: u32 = 120;
pub(super) struct Capture {
    app: App,
    dir: PathBuf,
    frame: u32,
    step: usize,
    start: Instant,
    last: Instant,
    gaps: Vec<f64>,
    work: Vec<f64>,
}
impl Capture {
    pub fn new(dir: PathBuf, start: Instant) -> Self {
        std::fs::create_dir(&dir).expect("Use a new, empty output path");
        Self {
            app: App::default(),
            dir,
            frame: 0,
            step: 0,
            start,
            last: start,
            gaps: vec![],
            work: vec![],
        }
    }
    fn campus(&mut self) {
        let mut app = App::default();
        let (commands, _) = fixture::campus();
        app.ws.editor.apply(&commands).unwrap();
        let id = app.sheet().id;
        app.ws
            .editor
            .apply(&[
                Command::DuplicateSheet { id },
                Command::DuplicateSheet { id },
                Command::SelectSheet { id },
            ])
            .unwrap();
        assert_eq!(app.edit().doc().sheets.len(), 3);
        assert_eq!(
            (app.sheet().shapes.len(), app.sheet().links.len()),
            (100, 200)
        );
        app.prefs.zoom = 0.35;
        app.prefs.mode = Mode::Logical;
        self.app = app;
    }
    fn report(&mut self, ctx: &Context) {
        assert_eq!(self.gaps.len(), FRAMES as usize);
        self.gaps.sort_by(f64::total_cmp);
        self.work.sort_by(f64::total_cmp);
        let p95 = self.gaps.len() * 95 / 100 - 1;
        eprintln!(
            "NetCAD native size={:?} scale={} {} frames | {:.1} updates/s | p95 interval {:.2} ms | p95 UI work {:.2} ms",
            ctx.content_rect().size(),
            ctx.pixels_per_point(),
            FRAMES,
            1000. * f64::from(FRAMES) / self.gaps.iter().sum::<f64>(),
            self.gaps[p95],
            self.work[p95]
        );
    }
}
impl eframe::App for Capture {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if self.step > CAMPUS {
            ctx.send_viewport_cmd(eg::ViewportCommand::Close);
            return;
        }
        let tick = Instant::now();
        if self.step == CAMPUS {
            self.app.view.offset.x = self.frame.min(WARMUP + FRAMES) as f32 * 3.;
        }
        self.app.show(ctx);
        if self.step == 0 && self.frame == 0 {
            eprintln!(
                "NetCAD GUI entry to first UI pass {:.2} ms",
                self.start.elapsed().as_secs_f64() * 1000.
            );
        }
        if self.step == CAMPUS && (WARMUP..WARMUP + FRAMES).contains(&self.frame) {
            self.gaps
                .push(tick.duration_since(self.last).as_secs_f64() * 1000.);
            self.work.push(tick.elapsed().as_secs_f64() * 1000.);
        }
        self.last = tick;
        self.frame += 1;
        let goal = if self.step == CAMPUS {
            WARMUP + FRAMES
        } else {
            18
        };
        if self.frame == goal {
            if self.step == CAMPUS {
                self.report(ctx);
            }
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
                9 => {
                    self.app = App::default();
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(900., 600.)));
                }
                10 => {
                    self.app.proceed(Next::Sample);
                    self.app.prefs.mode = Mode::Physical;
                    self.app.view.fit = true;
                    self.app.objects(vec![self.app.sheet().shapes[0].id], None);
                }
                11 => {
                    let id = self.app.sheet().shapes[0].id;
                    self.app.modal(Dialog::Ports(
                        id,
                        vec![PortRow::default(), PortRow::default()],
                    ));
                }
                CAMPUS => {
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(1440., 900.)));
                    self.campus();
                }
                _ => {}
            }
        }
        assert!(self.frame < 300, "screenshot timed out");
        ctx.request_repaint();
    }
}
