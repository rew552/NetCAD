#[cfg(windows)]
mod probe {
    use gpui::{
        div, prelude::*, px, rgb, size, App, Application, Bounds, Context, MouseButton,
        Entity, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Window, WindowBounds,
        WindowOptions,
    };

    use gpui_component::{input::{Input, InputState}, Root};

    const PITCH: f32 = 24.;

    struct Grid {
        x: f32,
        y: f32,
        drag: Option<(Point<Pixels>, f32, f32)>,
        selected: bool,
        input: Entity<InputState>,
    }

    impl Grid {
        fn down(&mut self, event: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
            self.selected = true;
            self.drag = Some((event.position, self.x, self.y));
            cx.notify();
        }

        fn move_pointer(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
            if let Some((origin, x, y)) = self.drag {
                let delta = event.position - origin;
                self.x = (x + f32::from(delta.x) / PITCH).round().clamp(0., 13.);
                self.y = (y + f32::from(delta.y) / PITCH).round().clamp(0., 8.);
                cx.notify();
            }
        }

        fn up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
            self.drag = None;
        }
    }

    impl Render for Grid {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .flex_col()
                .p_4()
                .gap_3()
                .size_full()
                .bg(rgb(0xf0f4f8))
                .child("NetCAD P01　機器をドラッグ")
                .child(
                    div()
                        .relative()
                        .w(px(PITCH * 18.))
                        .h(px(PITCH * 11.))
                        .bg(rgb(0xffffff))
                        .on_mouse_move(cx.listener(Self::move_pointer))
                        .on_mouse_up(MouseButton::Left, cx.listener(Self::up))
                        .on_mouse_up_out(MouseButton::Left, cx.listener(Self::up))
                        .children((0..=18).map(|i| {
                            div().absolute().left(px(i as f32 * PITCH)).w(px(1.))
                                .h_full().bg(rgb(0xdbe5ee))
                        }))
                        .children((0..=11).map(|i| {
                            div().absolute().top(px(i as f32 * PITCH)).h(px(1.))
                                .w_full().bg(rgb(0xdbe5ee))
                        }))
                        .child(
                            div()
                                .absolute()
                                .left(px(self.x * PITCH))
                                .top(px(self.y * PITCH))
                                .w(px(5. * PITCH))
                                .h(px(3. * PITCH))
                                .border_1()
                                .border_color(rgb(0x16756f))
                                .bg(rgb(if self.selected { 0xade2db } else { 0xdaf3ef }))
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_mouse_down(MouseButton::Left, cx.listener(Self::down))
                                .child(div().w(px(96.)).child(Input::new(&self.input))),
                        ),
                )
        }
    }

    pub fn run() {
        Application::new().run(|cx: &mut App| {
            gpui_component::init(cx);
            let bounds = Bounds::centered(None, size(px(500.), px(372.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |window, cx| {
                    let input = cx.new(|cx| InputState::new(window, cx).default_value("スイッチ"));
                    let grid = cx.new(|_| Grid { x: 2., y: 2., drag: None, selected: false, input });
                    cx.new(|cx| Root::new(grid, window, cx))
                },
            )
            .expect("open P01 window");
            cx.activate(true);
        });
    }
}

fn main() {
    #[cfg(windows)]
    probe::run();
    #[cfg(not(windows))]
    eprintln!("P01 requires Windows.");
}
