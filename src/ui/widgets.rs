use super::*;
use eg::{Align2, FontId, Painter, Response, Stroke, StrokeKind};

pub(super) fn part_symbol(p: &Painter, key: &str, r: eg::Rect, color: Color) {
    if !p.clip_rect().intersects(r) {
        return;
    }
    let map = canvas::Map::new(r, Vec2::ZERO, 1.);
    let bounds = render::frame(0., 0., r.width(), r.height());
    for part in render::symbol(key, bounds, &hex(color)) {
        canvas::paint::primitive(p, map, &part, None);
    }
}

#[derive(Copy, Clone)]
pub(super) enum Mark {
    Templates,
    Image,
    Help,
    Left,
    Right,
    Marquee,
    Cells,
    Undo,
    Redo,
    Connect,
    Segment,
    Branch,
    Direct,
    ArrowConnector,
    Border(Border),
    Align(Align),
    Vertical(Vertical),
    Text,
    Device,
    Fit,
    Save,
    Restore,
    Quit,
    Export,
    Legend,
    Library,
    Merge,
    Grid,
    Search,
    New,
    Open,
    Edit,
    Down,
    Fill,
    Stroke,
}
pub(super) fn brand(p: &Painter, r: eg::Rect) {
    p.rect_filled(r, 7., ACCENT);
    let a = r.min + r.size() * 0.25;
    let b = r.max - r.size() * 0.25;
    let c = pos2(a.x, b.y);
    let d = pos2(b.x, a.y);
    let sea = Color::from_rgb(136, 241, 216);
    p.line_segment([a, d], (1.4, sea));
    for (from, to) in [(c, a), (a, b), (b, d)] {
        p.line_segment([from, to], (2.4, Color::WHITE));
    }
    for pos in [a, b, c, d] {
        p.rect_filled(
            eg::Rect::from_center_size(pos, Vec2::splat(6.)),
            1.5,
            if pos == d { sea } else { Color::WHITE },
        );
    }
}
pub(super) fn glyph(p: &Painter, mark: Mark, center: Pos2, size: f32, color: Color) {
    let stroke = Stroke::new(1.5_f32, color);
    let unit = size / 20.;
    let q = |x: f32, y: f32| center + vec2(x - 10., y - 10.) * unit;
    let path = |pts: &[(f32, f32)]| {
        p.add(eg::Shape::line(
            pts.iter().map(|&(x, y)| q(x, y)).collect(),
            stroke,
        ));
    };
    let wire = |x, y, u, v| path(&[(x, y), (u, v)]);
    let frame = |x, y, w, h| {
        p.rect_stroke(
            eg::Rect::from_min_size(q(x, y), vec2(w, h) * unit),
            2.,
            stroke,
            StrokeKind::Middle,
        );
    };
    let dot = |x, y| {
        p.circle_filled(q(x, y), 1.85 * unit, color);
    };
    match mark {
        Mark::Align(side) => {
            for (i, w) in [16., 10., 16., 12.].into_iter().enumerate() {
                let x = match side {
                    Align::Left => 2.,
                    Align::Right => 18. - w,
                    Align::Center => 10. - w * 0.5,
                };
                let y = 4. + 4. * i as f32;
                wire(x, y, x + w, y);
            }
        }
        Mark::Vertical(side) => {
            let y = match side {
                Vertical::Top => 2.,
                Vertical::Middle => 6.,
                Vertical::Bottom => 10.,
            };
            for dy in [0., 4., 8.] {
                wire(5., y + dy, 15., y + dy);
            }
            for y in [2., 18.] {
                wire(1., y, 2., y);
                wire(18., y, 19., y);
            }
        }
        Mark::Border(mode) => {
            let edge = matches!(mode, Border::All | Border::Outline);
            let middle = matches!(mode, Border::All | Border::Inside | Border::ClearOutline);
            for (a, b, on) in [
                ((2., 2.), (18., 2.), edge || mode == Border::Top),
                ((2., 18.), (18., 18.), edge || mode == Border::Bottom),
                ((2., 2.), (2., 18.), edge || mode == Border::Left),
                ((18., 2.), (18., 18.), edge || mode == Border::Right),
                ((2., 10.), (18., 10.), middle),
                ((10., 2.), (10., 18.), middle),
            ] {
                let points = [q(a.0, a.1), q(b.0, b.1)];
                if on {
                    p.line_segment(points, stroke);
                } else {
                    p.extend(eg::Shape::dashed_line(
                        &points,
                        (0.8, color.gamma_multiply(0.52)),
                        1.6,
                        1.4,
                    ));
                }
            }
            if matches!(mode, Border::ClearOutline | Border::None) {
                p.line_segment(
                    [q(1., 19.), q(19., 1.)],
                    (1.6, Color::from_rgb(196, 58, 46)),
                );
            }
        }
        Mark::Templates => {
            frame(1., 2., 7., 6.);
            frame(12., 12., 7., 6.);
            path(&[(8., 5.), (15.5, 5.), (15.5, 12.)]);
            path(&[(4.5, 8.), (4.5, 15.), (12., 15.)]);
        }
        Mark::Image => {
            frame(1.5, 3., 17., 14.);
            dot(6., 7.5);
            path(&[(2., 15.), (7., 11.), (10., 13.), (14., 8.), (18., 12.)]);
        }
        Mark::New => {
            path(&[
                (12., 1.),
                (3., 1.),
                (3., 19.),
                (17., 19.),
                (17., 6.),
                (12., 1.),
                (12., 6.),
                (17., 6.),
            ]);
            wire(7., 12., 13., 12.);
            wire(10., 9., 10., 15.);
        }
        Mark::Left | Mark::Right => {
            frame(2., 2.5, 16., 15.);
            let x = if matches!(mark, Mark::Left) {
                7.5
            } else {
                12.5
            };
            wire(x, 3., x, 17.);
        }
        Mark::Marquee => {
            for start in [2., 8., 14.] {
                wire(start, 2., start + 4., 2.);
                wire(2., start, 2., start + 4.);
            }
            wire(18., 2., 18., 6.);
            wire(2., 18., 6., 18.);
            p.add(eg::Shape::convex_polygon(
                vec![q(8., 8.), q(19., 13.), q(14., 14.), q(13., 19.)],
                color,
                Stroke::NONE,
            ));
            wire(13., 13., 18., 18.);
        }
        Mark::Cells => {
            frame(1., 3., 18., 14.);
            wire(1., 10., 19., 10.);
            wire(7., 3., 7., 17.);
            wire(13., 3., 13., 17.);
            p.rect_filled(eg::Rect::from_min_max(q(1., 3.), q(7., 10.)), 1., color);
        }
        Mark::Undo | Mark::Redo => {
            let f = |x: f32| {
                if matches!(mark, Mark::Redo) {
                    20. - x
                } else {
                    x
                }
            };
            path(&[(f(7.), 3.), (f(2.), 8.), (f(7.), 13.)]);
            path(&[
                (f(3.), 8.),
                (f(12.), 8.),
                (f(15.), 9.),
                (f(17.), 11.),
                (f(18.), 16.),
            ]);
        }
        Mark::Help => {
            p.circle_stroke(center, size * 0.4, (1.4, color));
            path(&[
                (7., 7.),
                (8., 5.7),
                (11., 5.7),
                (12.6, 7.),
                (12.6, 8.8),
                (10., 10.6),
                (10., 11.7),
            ]);
            dot(10., 14.5);
        }
        Mark::ArrowConnector => {
            dot(2., 15.);
            path(&[(2., 15.), (8., 15.), (8., 5.), (18., 5.)]);
            path(&[(14., 1.), (18., 5.), (14., 9.)]);
        }
        Mark::Connect | Mark::Direct => {
            dot(3., 4.);
            dot(17., 16.);
            if matches!(mark, Mark::Connect) {
                path(&[(3., 4.), (10., 4.), (10., 16.), (17., 16.)]);
            } else {
                wire(3., 4., 17., 16.)
            }
        }
        Mark::Branch => {
            wire(2., 10., 15., 10.);
            path(&[(7., 10.), (11., 4.), (16., 4.)]);
            path(&[(7., 10.), (11., 16.), (16., 16.)]);
            for y in [4., 10., 16.] {
                dot(17., y);
            }
            dot(2., 10.);
        }
        Mark::Segment => {
            p.line_segment([q(1., 9.), q(19., 9.)], (2.8 * unit, color));
            for x in [4., 16.] {
                wire(x, 9., x, 17.);
                dot(x, 17.);
            }
            wire(10., 9., 10., 2.);
            dot(10., 2.);
        }
        Mark::Text => {
            path(&[(3., 6.), (3., 3.), (17., 3.), (17., 6.)]);
            wire(10., 3., 10., 17.);
            wire(7., 17., 13., 17.);
        }
        Mark::Device => {
            frame(1., 4., 18., 12.);
            wire(1., 10., 19., 10.);
            for i in [5., 9., 13.] {
                wire(i, 13., i + 2., 13.);
            }
        }
        Mark::Fit => {
            for i in [-1., 1.] {
                for j in [-1., 1.] {
                    path(&[
                        (10. + 3. * i, 10. + 8. * j),
                        (10. + 8. * i, 10. + 8. * j),
                        (10. + 8. * i, 10. + 3. * j),
                    ]);
                }
            }
        }
        Mark::Restore => {
            path(&[(2., 3.), (2., 8.), (7., 8.)]);
            path(&[
                (2., 8.),
                (4., 4.),
                (8., 2.),
                (12., 2.),
                (16., 4.),
                (18., 8.),
                (18., 12.),
                (16., 16.),
                (12., 18.),
                (8., 18.),
                (4., 16.),
                (2., 13.),
            ]);
            path(&[(10., 6.), (10., 10.), (13., 12.)]);
        }
        Mark::Quit => {
            path(&[
                (11., 4.),
                (11., 2.),
                (2., 2.),
                (2., 18.),
                (11., 18.),
                (11., 16.),
            ]);
            wire(7., 10., 18., 10.);
            path(&[(14., 6.), (18., 10.), (14., 14.)]);
        }
        Mark::Save => {
            path(&[
                (3., 2.),
                (14., 2.),
                (18., 6.),
                (18., 18.),
                (2., 18.),
                (2., 2.),
                (4., 2.),
            ]);
            frame(6., 11., 8., 7.);
            wire(6., 3., 6., 7.);
            wire(6., 7., 13., 7.);
            wire(13., 7., 13., 3.);
        }
        Mark::Export => {
            path(&[(2., 13.), (2., 18.), (18., 18.), (18., 13.)]);
            wire(10., 1., 10., 13.);
            path(&[(5., 8.), (10., 13.), (15., 8.)]);
        }
        Mark::Library => {
            path(&[(2., 6.), (10., 2.), (18., 6.), (10., 10.), (2., 6.)]);
            for y in [10., 14.] {
                path(&[(2., y), (10., y + 4.), (18., y)]);
            }
        }
        Mark::Legend => {
            for y in [4., 10., 16.] {
                dot(3., y);
                wire(8., y, 18., y);
            }
        }
        Mark::Merge => {
            frame(1., 3., 18., 14.);
            wire(1., 10., 7., 10.);
            wire(13., 10., 19., 10.);
            path(&[(5., 7.), (8., 10.), (5., 13.)]);
            path(&[(15., 7.), (12., 10.), (15., 13.)]);
        }
        Mark::Grid => {
            frame(2., 2., 16., 16.);
            wire(2., 10., 18., 10.);
            wire(10., 2., 10., 18.);
        }
        Mark::Search => {
            p.circle_stroke(q(8., 8.), 6. * unit, stroke);
            wire(12.5, 12.5, 18., 18.);
        }
        Mark::Open => {
            path(&[
                (2., 16.),
                (2., 4.),
                (8., 4.),
                (10., 6.),
                (17., 6.),
                (17., 9.),
                (19., 9.),
                (16., 17.),
                (2., 17.),
                (5., 9.),
                (17., 9.),
            ]);
        }
        Mark::Edit => {
            path(&[
                (3., 13.),
                (14., 2.),
                (18., 6.),
                (7., 17.),
                (2., 18.),
                (3., 13.),
            ]);
            wire(11., 5., 15., 9.);
        }
        Mark::Down => path(&[(5., 8.), (10., 13.), (15., 8.)]),
        Mark::Fill => {
            path(&[(3., 9.), (10., 2.), (17., 9.), (10., 16.), (3., 9.)]);
            wire(3., 9., 17., 9.);
            wire(4., 2., 10., 8.);
            dot(17., 15.);
        }
        Mark::Stroke => {
            wire(1., 16., 19., 16.);
            path(&[(5., 12.), (12., 3.), (16., 6.), (8., 13.), (5., 12.)]);
        }
    }
}
pub(super) fn control_fill(res: &Response, active: bool) -> Option<Color> {
    if res.is_pointer_button_down_on() {
        Some(PRESSED)
    } else if active {
        Some(ACTIVE)
    } else {
        res.hovered().then_some(HOVER)
    }
}

pub(super) fn focus_ring(p: &Painter, r: &Response) {
    if r.has_focus() {
        p.rect_stroke(r.rect.shrink(1.), 5., (1.5, BLUE), StrokeKind::Inside);
    }
}
pub(super) fn mode_tab(ui: &mut Ui, label: &str, active: bool, width: f32) -> bool {
    let (r, res) = ui.allocate_exact_size(vec2(width, ui.available_height()), eg::Sense::click());
    let p = ui.painter();
    if let Some(fill) = control_fill(&res, active) {
        p.rect_filled(r.shrink2(vec2(1., 8.)), 5., fill);
    }
    if active {
        p.hline(r.shrink(5.).x_range(), r.bottom() - 1.5, (2., ACCENT));
    }
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        label,
        if active {
            bold(13.5)
        } else {
            FontId::proportional(13.)
        },
        if active { ACCENT } else { MUTED },
    );
    focus_ring(p, &res);
    res.on_hover_cursor(eg::CursorIcon::PointingHand).clicked()
}
pub(super) fn button(ui: &mut Ui, mark: Mark, label: &str, hint: &str, active: bool) -> Response {
    let color = if active { ACCENT } else { INK };
    let text = ui.painter().layout_no_wrap(
        label.into(),
        if active {
            bold(13.)
        } else {
            FontId::proportional(13.)
        },
        color,
    );
    let w = if label.is_empty() {
        30.
    } else {
        36. + text.size().x
    };
    let (area, r) = ui.allocate_exact_size(vec2(w, 30.), eg::Sense::click());
    let p = ui.painter();
    if let Some(fill) = control_fill(&r, active) {
        p.rect_filled(area, 5., fill);
    }
    focus_ring(p, &r);
    glyph(p, mark, area.left_center() + vec2(15., 0.), 17., color);
    if !label.is_empty() {
        p.galley(
            area.left_center() + vec2(28., -text.size().y / 2.),
            text,
            color,
        );
    }
    r.widget_info(|| {
        eg::WidgetInfo::labeled(
            eg::WidgetType::Button,
            ui.is_enabled(),
            if label.is_empty() { hint } else { label },
        )
    });
    let r = r.on_hover_cursor(eg::CursorIcon::PointingHand);
    if hint.is_empty() {
        r
    } else {
        r.on_hover_text(hint)
    }
}
pub(super) fn choice_button(
    ui: &mut Ui,
    width: f32,
    mark: Mark,
    name: &str,
    active: bool,
) -> Response {
    let (r, res) = ui.allocate_exact_size(vec2(width, 29.), eg::Sense::click());
    let p = ui.painter();
    let c = if active { ACCENT } else { INK };
    let bg = control_fill(&res, active).unwrap_or(Color::WHITE);
    p.rect(
        r,
        5.,
        bg,
        (1., if active { ACCENT } else { LINE }),
        StrokeKind::Inside,
    );
    let layout = |size| {
        let font = if active {
            bold(size)
        } else {
            FontId::proportional(size)
        };
        p.layout_no_wrap(name.into(), font, c)
    };
    let full = layout(13.);
    let (text, gap) = if full.size().x + 29. <= width {
        (full, 21.)
    } else {
        (layout(11.5), 17.)
    };
    let left = r.center() - vec2((text.size().x + gap) * 0.5, 0.);
    glyph(p, mark, left + vec2(7., 0.), gap - 4., c);
    p.galley(left + vec2(gap, -text.size().y / 2.), text, c);
    focus_ring(p, &res);
    res.widget_info(|| {
        eg::WidgetInfo::selected(
            eg::WidgetType::SelectableLabel,
            ui.is_enabled(),
            active,
            name,
        )
    });
    res.on_hover_cursor(eg::CursorIcon::PointingHand)
}

/// Keep the same labelled line shapes on the ribbon and in the inspector.
pub(super) fn connector_shape(ui: &mut Ui, current: PathMode, focus: bool) -> Option<PathMode> {
    let mut changed = None;
    ui.spacing_mut().item_spacing.x = 3.;
    for (mode, mark, label, hint) in [
        (
            PathMode::Orthogonal,
            Mark::Connect,
            "カギ線",
            "縦横に曲がる線でつなぐ",
        ),
        (
            PathMode::Straight,
            Mark::Direct,
            "直線",
            "始点と終点をまっすぐつなぐ",
        ),
    ] {
        let r = button(ui, mark, label, hint, mode == current);
        if focus && mode == current {
            r.request_focus();
        }
        if r.clicked() && mode != current {
            changed = Some(mode);
        }
    }
    changed
}

/// A thick network wire is a solid stroke, independent of trunk membership.
/// LAN buses and custom per-object widths keep their own sizing rules.
pub(super) fn line_pattern(
    ui: &mut Ui,
    sample: &Style,
    target: &mut Style,
    allow_thick: bool,
) -> bool {
    let mut picked = false;
    const THICK: u8 = 4;
    ui.spacing_mut().item_spacing.x = 3.;
    let choices = ["実線", "破線", "太線"];
    let n = if allow_thick { 3 } else { 2 };
    let width = ((ui.available_width() + 3.) / n as f32 - 3.).min(86.);
    let wide = allow_thick && sample.width.is_some_and(|v| v >= THICK);
    let current = if sample.dashed == Some(true) {
        1
    } else if wide {
        2
    } else {
        0
    };
    for (i, label) in choices.into_iter().take(n).enumerate() {
        let dashed = i == 1;
        let selected = i == current;
        let (r, res) = ui.allocate_exact_size(vec2(width, 27.), eg::Sense::click());
        let p = ui.painter();
        let color = if selected { ACCENT } else { INK };
        p.rect(
            r,
            4.,
            control_fill(&res, selected).unwrap_or(Color::WHITE),
            (1., if selected { ACCENT } else { LINE }),
            eg::StrokeKind::Inside,
        );
        if width < 52. {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(12.),
                color,
            );
        } else {
            let stroke = sample
                .stroke
                .as_deref()
                .map(rgb)
                .filter(|c| c.intensity() < 0.8)
                .unwrap_or(color);
            let sample = (width - 40.).clamp(14., 28.);
            let a = r.center() - vec2((sample + 29.) / 2., 0.);
            line(
                p,
                a,
                a + vec2(sample, 0.),
                eg::Stroke::new(
                    if i == 2 { THICK as f32 } else { 1.8 },
                    if selected { stroke } else { MUTED },
                ),
                dashed,
            );
            p.text(
                a + vec2(sample + 5., 0.),
                eg::Align2::LEFT_CENTER,
                label,
                FontId::proportional(12.),
                color,
            );
        }
        focus_ring(p, &res);
        res.widget_info(|| {
            eg::WidgetInfo::selected(
                eg::WidgetType::SelectableLabel,
                ui.is_enabled(),
                selected,
                label,
            )
        });
        if res.on_hover_cursor(eg::CursorIcon::PointingHand).clicked() {
            picked = true;
            target.dashed = Some(dashed);
            if i == 2 {
                target.width = Some(THICK);
            } else if wide {
                target.width = Some(2);
            }
        }
    }
    picked
}

pub(super) fn icon_toggle(ui: &mut Ui, mark: Mark, hint: &str, active: bool, width: f32) -> bool {
    let (area, r) = ui.allocate_exact_size(vec2(width, 28.), eg::Sense::click());
    let p = ui.painter();
    if let Some(fill) = control_fill(&r, active) {
        p.rect_filled(area, 4., fill);
    }
    glyph(
        p,
        mark,
        area.center(),
        18.,
        if active { ACCENT } else { INK },
    );
    focus_ring(p, &r);
    r.widget_info(|| {
        eg::WidgetInfo::selected(
            eg::WidgetType::SelectableLabel,
            ui.is_enabled(),
            active,
            hint,
        )
    });
    r.on_hover_cursor(eg::CursorIcon::PointingHand)
        .on_hover_text(hint)
        .clicked()
}
pub(super) fn toggle(ui: &mut Ui, label: &str, active: bool, width: f32) -> bool {
    let (area, r) = ui.allocate_exact_size(vec2(width, 30.), eg::Sense::click());
    let p = ui.painter();
    if let Some(fill) = control_fill(&r, active) {
        p.rect_filled(area, 5., fill);
    }
    p.text(
        area.center(),
        Align2::CENTER_CENTER,
        label,
        if active {
            bold(13.)
        } else {
            FontId::proportional(13.)
        },
        if active { ACCENT } else { MUTED },
    );
    focus_ring(p, &r);
    r.widget_info(|| {
        eg::WidgetInfo::selected(
            eg::WidgetType::SelectableLabel,
            ui.is_enabled(),
            active,
            label,
        )
    });
    r.on_hover_cursor(eg::CursorIcon::PointingHand).clicked()
}
pub(super) fn divider(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(12., 22.), eg::Sense::hover());
    ui.painter().vline(r.center().x, r.y_range(), (1., LINE));
}
pub(super) fn menu(ui: &mut Ui, label: &str, shortcut: &str) -> bool {
    let r = ui.add(eg::Button::new(label).shortcut_text(shortcut));
    if r.clicked() {
        ui.close();
        true
    } else {
        false
    }
}

pub(super) fn icon_menu(ui: &mut Ui, mark: Mark, label: &str, shortcut: &str) -> bool {
    let (area, r) = ui.allocate_exact_size(vec2(ui.available_width(), 28.), eg::Sense::click());
    let p = ui.painter();
    if let Some(fill) = control_fill(&r, false) {
        p.rect_filled(area, 4., fill);
    }
    let c = if ui.is_enabled() { INK } else { MUTED };
    glyph(p, mark, area.left_center() + vec2(14., 0.), 17., c);
    p.text(
        area.left_center() + vec2(31., 0.),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.),
        c,
    );
    if !shortcut.is_empty() {
        p.text(
            area.right_center() - vec2(7., 0.),
            Align2::RIGHT_CENTER,
            shortcut,
            FontId::proportional(12.),
            MUTED,
        );
    }
    r.widget_info(|| eg::WidgetInfo::labeled(eg::WidgetType::Button, ui.is_enabled(), label));
    focus_ring(p, &r);
    if r.on_hover_cursor(eg::CursorIcon::PointingHand).clicked() {
        ui.close();
        true
    } else {
        false
    }
}
