use super::*;
use eg::{Event, Key::*, Modifiers as M};
#[path = "excel_paste.rs"]
mod excel_paste;

fn press(app: &mut App, ctx: &Context, key: eg::Key, mods: M) {
    let mut ev = pressed(key, mods);
    draw_ui(app, ctx, vec![ev.clone()]);
    if let Event::Key { pressed, .. } = &mut ev {
        *pressed = false;
    }
    draw_ui(app, ctx, vec![ev]);
}
fn blank() -> (App, Context) {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    draw_ui(&mut app, &ctx, vec![]);
    (app, ctx)
}

fn mouse(pos: Pos2, pressed: bool, modifiers: M) -> Event {
    Event::PointerButton {
        pos,
        button: eg::PointerButton::Primary,
        pressed,
        modifiers,
    }
}

#[test]
fn object_delete_after_click_in_one_frame_targets_the_new_selection() {
    for key in [Backspace, Delete] {
        let (mut app, ctx) = blank();
        app.place(Tool::Draw(Kind::Device), pt(2, 2), None);
        let previous = app.single().unwrap();
        let clicked = Shape::new(Kind::Device, "new", rect(21, 2, 6, 3));
        let new_id = clicked.id;
        assert!(app.exec(Command::AddShape { shape: clicked }));
        app.objects(vec![previous], None);
        draw_ui(&mut app, &ctx, vec![]);
        let before = app.edit().snapshot();
        let pos = app.view.map.unwrap().point(pt(24, 3));
        draw_ui(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(pos), pointer(pos, true)],
        );
        draw_ui(
            &mut app,
            &ctx,
            vec![pointer(pos, false), pressed(key, M::NONE)],
        );
        assert!(
            app.sheet().shape(previous).is_ok(),
            "{key:?} removed the previous selection"
        );
        assert!(
            app.sheet().shape(new_id).is_err(),
            "{key:?} missed the clicked object"
        );
        press(&mut app, &ctx, Z, M::CTRL);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn object_delete_immediately_after_a_cell_never_edits_the_cell() {
    for key in [Backspace, Delete] {
        let (mut app, ctx) = blank();
        let at = pt(1, 1);
        app.cell(at, false);
        assert!(app.set_text("keep".into()));
        let shape = Shape::new(Kind::Device, "switch", rect(5, 5, 6, 3));
        assert!(app.exec(Command::AddShape { shape }));
        draw_ui(&mut app, &ctx, vec![]);
        let pos = app.view.map.unwrap().point(pt(8, 6));
        draw_ui(
            &mut app,
            &ctx,
            vec![
                Event::PointerMoved(pos),
                pointer(pos, true),
                pointer(pos, false),
                pressed(key, M::NONE),
            ],
        );
        assert!(app.view.inline.is_none(), "{key:?} started a cell edit");
        assert_eq!(app.sheet().cell(at).unwrap().text, "keep");
        assert!(app.sheet().shapes.is_empty(), "{key:?} missed the object");
    }
}

#[test]
fn object_delete_key_repeat_stops_at_the_port_and_at_the_device() {
    for key in [Backspace, Delete] {
        let (mut app, ctx) = blank();
        app.cell(pt(1, 1), false);
        assert!(app.set_text("keep".into()));
        app.place(Tool::Draw(Kind::Device), pt(4, 4), None);
        let shape = app.single().unwrap();
        assert!(app.exec(Command::AddPorts {
            shape,
            side: Side::Bottom,
            prefix: "GE".into(),
            start: "1".into(),
            count: 2,
        }));
        let port = app.sheet().shape(shape).unwrap().ports[0].id;
        app.objects(vec![shape], Some(port));
        draw_ui(&mut app, &ctx, vec![]);
        draw_ui(&mut app, &ctx, vec![pressed(key, M::NONE)]);
        assert_eq!(app.sheet().shape(shape).unwrap().ports.len(), 1);
        let after = app.edit().snapshot();
        draw_ui(&mut app, &ctx, vec![pressed(key, M::NONE)]);
        assert!(
            app.sheet().shape(shape).is_ok(),
            "{key:?} repeated onto the parent"
        );
        assert_eq!(app.edit().snapshot(), after);
        assert!(app.view.inline.is_none());
        let mut up = pressed(key, M::NONE);
        if let Event::Key { pressed, .. } = &mut up {
            *pressed = false;
        }
        draw_ui(&mut app, &ctx, vec![up]);
        draw_ui(&mut app, &ctx, vec![pressed(key, M::NONE)]);
        assert!(app.sheet().shapes.is_empty());
        draw_ui(&mut app, &ctx, vec![pressed(key, M::NONE)]);
        assert_eq!(app.sheet().cell(pt(1, 1)).unwrap().text, "keep");
        assert!(app.view.inline.is_none());
        press(&mut app, &ctx, Z, M::CTRL);
        assert_eq!(app.edit().snapshot(), after);
    }
}

#[test]
fn object_delete_during_a_click_on_the_name_field_never_deletes_the_object() {
    for key in [Delete, Backspace] {
        let (mut app, ctx) = blank();
        app.place(Tool::Draw(Kind::Device), pt(4, 4), None);
        let id = app.single().unwrap();
        let name = label_position(&mut app, &ctx, "名前", |p| p.x > 1100.) + vec2(0., 26.);
        draw_ui(
            &mut app,
            &ctx,
            vec![
                Event::PointerMoved(name),
                pointer(name, true),
                pointer(name, false),
                pressed(key, M::NONE),
            ],
        );
        assert!(app.sheet().shape(id).is_ok(), "{key:?} reached the diagram");
        assert!(ctx.wants_keyboard_input());
    }
}

#[test]
fn object_delete_on_marquee_release_does_not_touch_enclosed_cells() {
    let (mut app, ctx) = blank();
    app.switch_mode(&ctx, Mode::Table);
    let shape = Shape::new(Kind::Rectangle, "A", rect(3, 3, 4, 2));
    let at = pt(4, 4);
    assert!(app.batch(vec![
        Command::AddShape { shape },
        Command::SetCell {
            at,
            text: "keep".into()
        },
    ]));
    draw_ui(&mut app, &ctx, vec![]);
    let before = app.edit().snapshot();
    let m = app.view.map.unwrap();
    let (start, end) = (m.point(pt(2, 2)), m.point(pt(8, 6)));
    for events in [
        vec![Event::PointerMoved(start), mouse(start, true, M::ALT)],
        vec![Event::PointerMoved(end)],
    ] {
        let _ = ctx.run(
            eg::RawInput {
                screen_rect: Some(eg::Rect::from_min_size(Pos2::ZERO, vec2(1450., 900.))),
                modifiers: M::ALT,
                events,
                ..Default::default()
            },
            |ctx| app.show(ctx),
        );
    }
    draw_ui(
        &mut app,
        &ctx,
        vec![mouse(end, false, M::ALT), pressed(Delete, M::NONE)],
    );
    assert!(app.sheet().shapes.is_empty());
    assert_eq!(app.sheet().cell(at).unwrap().text, "keep");
    press(&mut app, &ctx, Z, M::CTRL);
    assert_eq!(app.edit().snapshot(), before);
}

fn choose_selection(app: &mut App, ctx: &Context, label: &str) {
    click_label(app, ctx, label, |p| (52.0..95.).contains(&p.y));
    draw_ui(app, ctx, vec![]);
}

#[test]
fn middle_drag_pans_without_leaving_the_current_selection_mode() {
    let (mut app, ctx) = blank();
    app.view.fit = false;
    for (objects, label) in [(false, "セル選択"), (true, "オブジェクト選択")] {
        choose_selection(&mut app, &ctx, label);
        let initial = app.view.offset;
        let selection = app.selection.clone();
        let start = app.view.map.unwrap().zone.center();
        let end = start - vec2(70., 50.);
        let middle = |pos, pressed| Event::PointerButton {
            pos,
            pressed,
            button: eg::PointerButton::Middle,
            modifiers: M::NONE,
        };
        draw_ui(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(start), middle(start, true)],
        );
        draw_ui(&mut app, &ctx, vec![Event::PointerMoved(end)]);
        draw_ui(&mut app, &ctx, vec![middle(end, false)]);
        assert!(app.view.offset.x > initial.x && app.view.offset.y > initial.y);
        assert!(app.view.drag.is_none());
        assert_eq!(app.tool, Tool::Select);
        assert_eq!(app.selection, selection);
        assert_eq!(app.view.object_select, objects);
    }
}

fn sweep(app: &mut App, ctx: &Context, from: Point, to: Point, mods: M) {
    let map = app.view.map.unwrap();
    let (a, b) = (map.point(from), map.point(to));
    draw_ui(
        app,
        ctx,
        vec![
            Event::PointerMoved(a),
            mouse(a, true, mods),
            Event::PointerMoved(b),
            mouse(b, false, mods),
        ],
    );
}

fn add_connected_pair(app: &mut App) -> [Id; 3] {
    let a = Shape::new(Kind::Device, "A", rect(3, 4, 6, 3));
    let b = Shape::new(Kind::Device, "B", rect(21, 4, 6, 3));
    let link = Link::new(a.anchor_at(pt(9, 5)), b.anchor_at(pt(21, 5)));
    let ids = [a.id, b.id, link.id];
    assert!(app.batch(vec![
        Command::AddShape { shape: a },
        Command::AddShape { shape: b },
        Command::AddLink { link },
    ]));
    ids
}

fn start_marquee(app: &mut App, ctx: &Context, from: Point, to: Point) -> Pos2 {
    let m = app.view.map.unwrap();
    let (a, b) = (m.point(from), m.point(to));
    draw_ui(app, ctx, vec![Event::PointerMoved(a), pointer(a, true)]);
    draw_ui(app, ctx, vec![Event::PointerMoved(b)]);
    b
}

#[test]
fn marquee_on_every_tab_deletes_only_the_enclosed_objects_in_one_step() {
    for (mode, key) in [
        (Mode::Table, Backspace),
        (Mode::Rough, Delete),
        (Mode::Physical, Backspace),
        (Mode::Logical, Delete),
    ] {
        let (mut app, ctx) = blank();
        app.switch_mode(&ctx, mode);
        let ids = add_connected_pair(&mut app);
        let c = Shape::new(Kind::Device, "C", rect(16, 10, 6, 4));
        let at = pt(8, 8);
        assert!(app.batch(vec![
            Command::AddShape { shape: c.clone() },
            Command::SetCell {
                at,
                text: "keep".into()
            },
        ]));
        draw_ui(&mut app, &ctx, vec![]);
        let before = app.edit().snapshot();
        sweep(&mut app, &ctx, pt(29, 11), pt(2, 2), M::NONE);
        assert!(
            app.selection.range().is_some_and(|r| r.contains(at)),
            "{mode:?}"
        );
        choose_selection(&mut app, &ctx, "オブジェクト選択");
        let end = start_marquee(&mut app, &ctx, pt(29, 11), pt(2, 2));
        draw_ui(&mut app, &ctx, vec![pointer(end, false)]);
        assert_eq!(app.selection.ids().len(), ids.len(), "{mode:?}");
        assert!(ids.iter().all(|id| app.selection.ids().contains(id)));
        press(&mut app, &ctx, key, M::NONE);
        assert_eq!(app.sheet().order, vec![c.id]);
        assert_eq!(app.sheet().cell(at).unwrap().text, "keep");
        press(&mut app, &ctx, Z, M::CTRL);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn marquee_can_shrink_and_cancel_without_leaving_an_object_selected() {
    let (mut app, ctx) = blank();
    let item = Shape::new(Kind::Device, "A", rect(4, 4, 6, 3));
    let id = item.id;
    assert!(app.exec(Command::AddShape { shape: item }));
    draw_ui(&mut app, &ctx, vec![]);
    choose_selection(&mut app, &ctx, "オブジェクト選択");
    let m = app.view.map.unwrap();
    let b = start_marquee(&mut app, &ctx, pt(2, 2), pt(12, 10));
    assert_eq!(app.single(), Some(id));
    draw_ui(&mut app, &ctx, vec![Event::PointerMoved(m.point(pt(5, 6)))]);
    assert!(app.selection.ids().is_empty());
    assert!(app.selection.range().is_none());
    draw_ui(&mut app, &ctx, vec![Event::PointerMoved(b)]);
    press(&mut app, &ctx, Escape, M::NONE);
    draw_ui(&mut app, &ctx, vec![pointer(b, false)]);
    assert!(app.selection.ids().is_empty());
    assert!(app.view.drag.is_none());
    assert!(app.sheet().shape(id).is_ok());
    sweep(&mut app, &ctx, pt(2, 2), pt(12, 10), M::NONE);
    assert_eq!(app.selection.range(), Some(rect(2, 2, 11, 9)));
}

#[test]
fn marquee_fast_reverse_drag_and_delete_in_one_frame_removes_only_the_wire() {
    let (mut app, ctx) = blank();
    app.switch_mode(&ctx, Mode::Physical);
    add_connected_pair(&mut app);
    let before = app.edit().snapshot();
    choose_selection(&mut app, &ctx, "オブジェクト選択");
    let m = app.view.map.unwrap();
    let (a, b) = (m.point(pt(23, 9)), m.point(pt(7, 2)));
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::PointerMoved(a),
            pointer(a, true),
            Event::PointerMoved(b),
            pointer(b, false),
            Event::PointerMoved(a),
            pressed(Backspace, M::NONE),
        ],
    );
    assert!(app.sheet().links.is_empty());
    assert_eq!(app.sheet().shapes.len(), 2);
    press(&mut app, &ctx, Z, M::CTRL);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn marquee_miss_and_empty_click_do_not_edit_cells_or_the_previous_object() {
    let (mut app, ctx) = blank();
    app.switch_mode(&ctx, Mode::Table);
    app.cell(pt(4, 4), false);
    assert!(app.set_text("keep".into()));
    app.place(Tool::Draw(Kind::Rectangle), pt(5, 5), None);
    let id = app.single().unwrap();
    let before = app.edit().snapshot();
    choose_selection(&mut app, &ctx, "オブジェクト選択");
    sweep(&mut app, &ctx, pt(2, 2), pt(6, 6), M::NONE);
    assert!(app.selection.ids().is_empty());
    assert!(app.selection.range().is_none());
    press(&mut app, &ctx, Delete, M::NONE);
    for key in [C, X, B, D, G] {
        press(&mut app, &ctx, key, M::CTRL);
        assert!(app.notice.is_none(), "{key:?} without a selection");
    }
    press(&mut app, &ctx, A, M::CTRL);
    assert_eq!(app.single(), Some(id));
    let empty = app.view.map.unwrap().point(pt(4, 4));
    click(&mut app, &ctx, empty);
    press(&mut app, &ctx, Backspace, M::NONE);
    assert!(app.view.inline.is_none());
    assert!(app.notice.is_none() && app.dialog.is_none());
    assert_eq!(app.edit().snapshot(), before);
    choose_selection(&mut app, &ctx, "セル選択");
    sweep(&mut app, &ctx, pt(2, 2), pt(20, 12), M::NONE);
    press(&mut app, &ctx, Delete, M::NONE);
    assert!(app.sheet().cell(pt(4, 4)).is_none());
    assert!(app.sheet().shape(id).is_ok());
}

#[test]
fn marquee_switch_commits_the_field_to_the_original_target() {
    let (mut app, ctx, _, nic) = edit_device_name(false, "LAN-A");
    choose_selection(&mut app, &ctx, "セル選択");
    assert_eq!(app.sheet().shape(nic).unwrap().name, "LAN-A");
    assert!(app.selection.range().is_some());
    let (mut app, ctx, _, nic) = edit_device_name(false, &"x".repeat(32768));
    choose_selection(&mut app, &ctx, "セル選択");
    assert_eq!(app.single(), Some(nic));
    assert!(ctx.wants_keyboard_input());
}

#[test]
fn marquee_shortcut_works_on_fast_drags_and_never_targets_hidden_shapes() {
    let (mut app, ctx) = blank();
    app.switch_mode(&ctx, Mode::Table);
    let shape = Shape::new(Kind::Rectangle, "A", rect(3, 3, 5, 4));
    let id = shape.id;
    assert!(app.exec(Command::AddShape { shape }));
    draw_ui(&mut app, &ctx, vec![]);
    sweep(&mut app, &ctx, pt(2, 2), pt(10, 10), M::ALT);
    assert_eq!(app.single(), Some(id));
    app.toggle_drawings();
    draw_ui(&mut app, &ctx, vec![]);
    sweep(&mut app, &ctx, pt(2, 2), pt(10, 10), M::NONE);
    assert!(app.selection.range().is_some());
    press(&mut app, &ctx, Delete, M::NONE);
    assert!(app.view.hide_drawings);
    assert!(app.sheet().shape(id).is_ok());
}

#[test]
fn marquee_partial_network_keeps_the_confirmation_and_one_undo() {
    let (mut app, ctx) = blank();
    let [id, _, _] = add_connected_pair(&mut app);
    choose_selection(&mut app, &ctx, "オブジェクト選択");
    let before = app.edit().snapshot();
    sweep(&mut app, &ctx, pt(2, 2), pt(12, 10), M::NONE);
    assert_eq!(app.single(), Some(id));
    press(&mut app, &ctx, Backspace, M::NONE);
    assert!(matches!(app.dialog, Some(Dialog::Confirm { .. })));
    press(&mut app, &ctx, Escape, M::NONE);
    assert!(app.dialog.is_none());
    assert_eq!(app.edit().snapshot(), before);
    press(&mut app, &ctx, Delete, M::NONE);
    assert!(matches!(app.dialog, Some(Dialog::Confirm { .. })));
    app.confirm_pending();
    assert!(app.sheet().shape(id).is_err());
    assert_eq!(app.sheet().links.len(), 1);
    assert!(app.no_selection());
    press(&mut app, &ctx, Z, M::CTRL);
    assert_eq!(app.edit().snapshot(), before);
    assert!(app.view.object_select);
    app.switch_mode(&ctx, Mode::Logical);
    assert!(!app.view.object_select);
    assert!(app.selection.range().is_some());
}

#[test]
fn marquee_ignores_delete_before_mouse_up_and_clears_the_mode_on_escape() {
    let (mut app, ctx) = blank();
    app.place(Tool::Draw(Kind::Rectangle), pt(4, 4), None);
    let id = app.single().unwrap();
    choose_selection(&mut app, &ctx, "オブジェクト選択");
    let b = start_marquee(&mut app, &ctx, pt(2, 2), pt(23, 16));
    assert_eq!(app.single(), Some(id));
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(Delete, M::NONE), pointer(b, false)],
    );
    assert_eq!(app.single(), Some(id));
    assert!(app.sheet().shape(id).is_ok());
    press(&mut app, &ctx, Escape, M::NONE);
    assert!(!app.view.object_select);
    assert!(app.selection.range().is_some());
}

fn selection_pair() -> (App, Context, Id, Id) {
    let (mut app, ctx) = blank();
    app.switch_mode(&ctx, Mode::Table);
    let a = Shape::new(Kind::Rectangle, "A", rect(4, 4, 6, 3));
    let b = Shape::new(Kind::Rectangle, "B", rect(20, 4, 6, 3));
    let ids = (a.id, b.id);
    assert!(app.batch(vec![
        Command::AddShape { shape: a },
        Command::AddShape { shape: b },
    ]));
    app.cell(pt(0, 0), false);
    draw_ui(&mut app, &ctx, vec![]);
    (app, ctx, ids.0, ids.1)
}

#[test]
fn fast_marquee_uses_the_release_even_at_a_header_or_before_leaving_the_canvas() {
    for over_header in [false, true] {
        let (mut app, ctx, a, b) = selection_pair();
        choose_selection(&mut app, &ctx, "オブジェクト選択");
        let map = app.view.map.unwrap();
        click(&mut app, &ctx, map.point(pt(23, 5)));
        assert_eq!(app.single(), Some(b));
        let map = app.view.map.unwrap();
        let start = map.point(pt(12, 10));
        let mut end = map.point(pt(2, 2));
        if over_header {
            end.x = map.zone.left() - 5.;
        }
        draw_ui(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(start), pointer(start, true)],
        );
        draw_ui(
            &mut app,
            &ctx,
            vec![
                Event::PointerMoved(end),
                pointer(end, false),
                Event::PointerMoved(pos2(map.zone.left() - 75., end.y)),
            ],
        );
        assert_eq!(app.single(), Some(a));
        press(&mut app, &ctx, Delete, M::NONE);
        assert!(app.sheet().shape(a).is_err());
        assert!(app.sheet().shape(b).is_ok());
    }
}

#[test]
fn option_at_mouse_down_never_targets_the_cells_even_when_drawings_are_hidden() {
    for (hidden, release) in [
        (false, M::ALT),
        (false, M::NONE),
        (true, M::ALT),
        (true, M::NONE),
    ] {
        let (mut app, ctx, a, _) = selection_pair();
        let at = pt(5, 5);
        assert!(app.exec(Command::SetCell {
            at,
            text: "keep".into()
        }));
        if hidden {
            app.toggle_drawings();
        }
        draw_ui(&mut app, &ctx, vec![]);
        let map = app.view.map.unwrap();
        let (start, end) = (map.point(pt(2, 2)), map.point(pt(12, 10)));
        draw_ui(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(start), mouse(start, true, M::ALT)],
        );
        draw_ui(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(end), mouse(end, false, release)],
        );
        press(&mut app, &ctx, Delete, M::NONE);
        assert_eq!(app.sheet().cell(at).unwrap().text, "keep");
        assert_eq!(app.view.hide_drawings, hidden);
        assert_eq!(app.sheet().shape(a).is_ok(), hidden);
    }
}

#[test]
fn a_missed_option_marquee_ignores_delete_then_selects_all_in_cell_mode() {
    let (mut app, ctx, _, _) = selection_pair();
    assert!(app.set_text("keep".into()));
    sweep(&mut app, &ctx, pt(2, 10), pt(10, 16), M::ALT);
    let out = draw_ui(&mut app, &ctx, vec![]);
    assert!(
        out.shapes
            .iter()
            .any(|s| matches!(&s.shape, eg::Shape::Text(t)
        if t.pos.x > 1100. && t.galley.text().contains("上部の「オブジェクト選択」")))
    );
    press(&mut app, &ctx, Backspace, M::NONE);
    assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().text, "keep");
    press(&mut app, &ctx, A, M::COMMAND);
    assert!(app.selection.range().is_some());
    press(&mut app, &ctx, Delete, M::NONE);
    assert_eq!(app.sheet().shapes.len(), 2);
}

// Start a second click before the next redraw. The previous release may
// finish a click, a range selection or a move.
fn release_then_click(up: Pos2, next: Pos2) -> Vec<Event> {
    vec![
        pointer(up, false),
        Event::PointerMoved(next),
        pointer(next, true),
        pointer(next, false),
    ]
}

#[test]
fn only_the_last_click_can_receive_the_following_delete() {
    for marquee in [false, true] {
        for on_b in [false, true] {
            let (mut app, ctx, a, b) = selection_pair();
            choose_selection(&mut app, &ctx, "オブジェクト選択");
            let m = app.view.map.unwrap();
            let up = if marquee {
                let end = start_marquee(&mut app, &ctx, pt(2, 2), pt(12, 10));
                assert_eq!(app.single(), Some(a));
                end
            } else {
                let p = m.point(pt(7, 5));
                draw_ui(
                    &mut app,
                    &ctx,
                    vec![Event::PointerMoved(p), pointer(p, true)],
                );
                p
            };
            let last = m.point(if on_b { pt(23, 5) } else { pt(28, 17) });
            let mut events = release_then_click(up, last);
            events.push(pressed(Backspace, M::NONE));
            draw_ui(&mut app, &ctx, events);
            assert!(app.sheet().shape(a).is_ok());
            assert_eq!(app.sheet().shape(b).is_err(), on_b);
        }
    }
}

#[test]
fn a_delete_between_two_clicks_never_transfers_to_the_later_target() {
    let (mut app, ctx, a, b) = selection_pair();
    choose_selection(&mut app, &ctx, "オブジェクト選択");
    let map = app.view.map.unwrap();
    let first = map.point(pt(7, 5));
    let last = map.point(pt(23, 5));
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::PointerMoved(first),
            pointer(first, true),
            pointer(first, false),
            pressed(Delete, M::NONE),
            Event::PointerMoved(last),
            pointer(last, true),
            pointer(last, false),
        ],
    );
    assert!(app.sheet().shape(a).is_err());
    assert!(app.sheet().shape(b).is_ok());
    assert_eq!(app.single(), Some(b));
}

#[test]
fn undo_after_a_rapid_delete_and_another_click_preserves_the_prior_cell_edit() {
    let (mut app, ctx, a, b) = selection_pair();
    assert!(app.set_text("keep".into()));
    choose_selection(&mut app, &ctx, "オブジェクト選択");
    let map = app.view.map.unwrap();
    let first = map.point(pt(7, 5));
    let last = map.point(pt(23, 5));
    draw_ui(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(first), pointer(first, true)],
    );
    draw_ui(
        &mut app,
        &ctx,
        vec![
            pointer(first, false),
            pressed(Delete, M::NONE),
            Event::PointerMoved(last),
            pointer(last, true),
        ],
    );
    draw_ui(&mut app, &ctx, vec![pointer(last, false)]);
    assert_eq!(app.single(), Some(b));
    assert!(app.sheet().shape(b).is_ok());
    assert!(app.sheet().shape(a).is_err());
    press(&mut app, &ctx, Z, M::COMMAND);
    assert!(app.sheet().shape(a).is_ok() && app.sheet().shape(b).is_ok());
    assert_eq!(
        app.sheet().cell(pt(0, 0)).map(|c| c.text.as_str()),
        Some("keep")
    );
}

#[test]
fn undo_on_mouse_up_reverts_the_completed_move() {
    let (mut app, ctx, a, _) = selection_pair();
    choose_selection(&mut app, &ctx, "オブジェクト選択");
    let old = app.sheet().shape(a).unwrap().clone();
    let map = app.view.map.unwrap();
    let first = map.point(pt(7, 5));
    let last = map.point(pt(14, 11));
    draw_ui(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(first), pointer(first, true)],
    );
    draw_ui(&mut app, &ctx, vec![Event::PointerMoved(last)]);
    draw_ui(
        &mut app,
        &ctx,
        vec![pointer(last, false), pressed(Z, M::COMMAND)],
    );
    assert_eq!(old.bounds, app.sheet().shape(a).unwrap().bounds);
    app.history(true);
    assert_eq!(app.sheet().shape(a).unwrap().bounds, rect(11, 10, 6, 3));
}

#[test]
fn editing_between_two_clicks_commits_once_to_the_first_object() {
    let (mut app, ctx, a, b) = selection_pair();
    let map = app.view.map.unwrap();
    let first = map.point(pt(7, 5));
    let last = map.point(pt(23, 5));
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::PointerMoved(first),
            pointer(first, true),
            pointer(first, false),
            pressed(F2, M::NONE),
            Event::Text("new".into()),
            Event::PointerMoved(last),
            pointer(last, true),
            pointer(last, false),
        ],
    );
    assert_eq!(app.single(), Some(b));
    assert_eq!(app.sheet().shape(a).unwrap().name, "Anew");
    assert_eq!(app.sheet().shape(b).unwrap().name, "B");
    press(&mut app, &ctx, Z, M::COMMAND);
    assert_eq!(app.sheet().shape(a).unwrap().name, "A");
}

#[test]
fn a_click_before_a_marquee_does_not_turn_its_endpoint_into_a_click() {
    let (mut app, ctx, a, b) = selection_pair();
    choose_selection(&mut app, &ctx, "オブジェクト選択");
    let map = app.view.map.unwrap();
    let first = map.point(pt(7, 5));
    let start = map.point(pt(28, 11));
    let end = map.point(pt(7, 4));
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::PointerMoved(first),
            pointer(first, true),
            pointer(first, false),
            Event::PointerMoved(start),
            pointer(start, true),
            Event::PointerMoved(end),
            pointer(end, false),
            pressed(Delete, M::NONE),
        ],
    );
    assert!(app.sheet().shape(a).is_ok(), "only B was enclosed");
    assert!(app.sheet().shape(b).is_err());
}

#[test]
fn clicking_an_object_after_a_range_drag_cannot_extend_and_clear_the_old_range() {
    for header in [false, true] {
        let (mut app, ctx, a, b) = selection_pair();
        let at = pt(14, 4);
        assert!(app.exec(Command::SetCell {
            at,
            text: "keep".into()
        }));
        let m = app.view.map.unwrap();
        let start = if header {
            pos2(m.zone.left() - 9., m.point(pt(4, 3)).y)
        } else {
            m.point(pt(2, 2))
        };
        let up = m.point(pt(12, 10));
        let last = m.point(pt(23, 5));
        draw_ui(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(start), pointer(start, true)],
        );
        draw_ui(&mut app, &ctx, vec![Event::PointerMoved(up)]);
        let mut events = release_then_click(up, last);
        events.push(pressed(Delete, M::NONE));
        draw_ui(&mut app, &ctx, events);
        assert_eq!(app.sheet().cell(at).unwrap().text, "keep");
        assert!(app.sheet().shape(a).is_ok());
        assert!(app.sheet().shape(b).is_err());
    }
}

#[test]
fn header_release_then_hovering_an_object_does_not_delete_the_object() {
    for axis in [Axis::Row, Axis::Column] {
        let (mut app, ctx, _, b) = selection_pair();
        choose_selection(&mut app, &ctx, "オブジェクト選択");
        let map = app.view.map.unwrap();
        let p = map.point(pt(7, 12));
        let head = if axis == Axis::Column {
            pos2(p.x, map.zone.top() - 4.)
        } else {
            pos2(map.zone.left() - 12., p.y)
        };
        draw_ui(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(head), pointer(head, true)],
        );
        draw_ui(
            &mut app,
            &ctx,
            vec![
                pointer(head, false),
                Event::PointerMoved(map.point(pt(23, 5))),
                pressed(Delete, M::NONE),
            ],
        );
        assert!(app.sheet().shape(b).is_ok());
        assert_eq!(app.header, Some(axis));
    }
}

#[test]
fn moving_a_shape_and_immediately_clicking_another_uses_each_release() {
    let (mut app, ctx, a, b) = selection_pair();
    let map = app.view.map.unwrap();
    let src = map.point(pt(7, 5));
    let up = map.point(pt(9, 7));
    let last = map.point(pt(23, 5));
    draw_ui(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(src), pointer(src, true)],
    );
    draw_ui(&mut app, &ctx, vec![Event::PointerMoved(up)]);
    draw_ui(&mut app, &ctx, release_then_click(up, last));
    assert_eq!(app.sheet().shape(b).unwrap().bounds, rect(20, 4, 6, 3));
    assert_eq!(app.sheet().shape(a).unwrap().bounds, rect(6, 6, 6, 3));
    assert_eq!(app.single(), Some(b));
}

#[test]
fn marquee_preview_cannot_be_renamed_or_cut() {
    for event in [
        Event::Text("X".into()),
        Event::Ime(eg::ImeEvent::Commit("誤".into())),
        Event::Cut,
        Event::Copy,
    ] {
        let (mut app, ctx, a, _) = selection_pair();
        choose_selection(&mut app, &ctx, "オブジェクト選択");
        start_marquee(&mut app, &ctx, pt(2, 2), pt(12, 10));
        assert_eq!(app.single(), Some(a));
        let end = app.view.map.unwrap().point(pt(3, 3));
        let mut release = vec![Event::PointerMoved(end), pointer(end, false)];
        if matches!(event, Event::Cut | Event::Copy) {
            draw_ui(&mut app, &ctx, vec![event]);
        } else {
            release.push(event);
        }
        draw_ui(&mut app, &ctx, release);
        press(&mut app, &ctx, Enter, M::NONE);
        assert_eq!(app.sheet().shape(a).unwrap().name, "A");
        assert!(app.clip.is_none());
        assert!(app.no_selection());
    }
}

#[test]
fn fast_marquee_and_ime_commit_do_not_rename_the_previous_object() {
    let (mut app, ctx, _, b) = selection_pair();
    app.objects(vec![b], None);
    choose_selection(&mut app, &ctx, "オブジェクト選択");
    let map = app.view.map.unwrap();
    let start = map.point(pt(2, 2));
    let end = map.point(pt(3, 3));
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::PointerMoved(start),
            pointer(start, true),
            Event::PointerMoved(end),
            pointer(end, false),
            Event::Ime(eg::ImeEvent::Commit("誤".into())),
        ],
    );
    press(&mut app, &ctx, Enter, M::NONE);
    assert_eq!(app.sheet().shape(b).unwrap().name, "B");
    assert!(app.no_selection());
}

#[test]
fn adding_the_rest_of_a_group_after_a_marquee_never_duplicates_members() {
    for (explicit, modifier) in [(true, M::SHIFT), (false, M::COMMAND)] {
        let (mut app, ctx, a, b) = selection_pair();
        app.objects(vec![a, b], None);
        press(&mut app, &ctx, G, M::COMMAND);
        assert_eq!(app.sheet().groups.len(), 1);
        let before = app.edit().snapshot();
        if explicit {
            choose_selection(&mut app, &ctx, "オブジェクト選択");
        }
        sweep(
            &mut app,
            &ctx,
            pt(2, 2),
            pt(12, 10),
            if explicit { M::NONE } else { M::ALT },
        );
        assert_eq!(app.single(), Some(a));
        let pos = app.view.map.unwrap().point(pt(23, 5));
        draw_ui(
            &mut app,
            &ctx,
            vec![
                Event::PointerMoved(pos),
                mouse(pos, true, modifier),
                mouse(pos, false, modifier),
            ],
        );
        assert_eq!(app.selection.ids(), &[a, b]);
        press(&mut app, &ctx, Delete, M::NONE);
        assert!(app.sheet().shapes.is_empty());
        press(&mut app, &ctx, Z, M::COMMAND);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn clicking_an_object_just_after_a_palette_drop_does_not_delete_the_new_shape() {
    for gallery in [true, false] {
        let (mut app, ctx, a, b) = selection_pair();
        app.objects(vec![a], None);
        choose_selection(&mut app, &ctx, "オブジェクト選択");
        let start = if gallery {
            click_label(&mut app, &ctx, "すべての図形", |p| p.x < 270.);
            label_position(&mut app, &ctx, "四角形", |p| p.x > 190.) + vec2(0., 30.)
        } else {
            app.lib.query = "四角形".into();
            label_position(&mut app, &ctx, "矩形", |p| p.x < 270. && p.y > 146.)
        };
        let m = app.view.map.unwrap();
        let (at, next) = (m.point(pt(14, 16)), m.point(pt(23, 5)));
        draw_ui(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(start), pointer(start, true)],
        );
        draw_ui(&mut app, &ctx, vec![Event::PointerMoved(at)]);
        assert!(app.view.drop.is_some());
        let mut events = release_then_click(at, next);
        if gallery {
            events.push(pressed(Delete, M::NONE));
        }
        draw_ui(&mut app, &ctx, events);
        if !gallery {
            assert_eq!(app.single(), Some(b));
            press(&mut app, &ctx, Delete, M::NONE);
        }
        assert!(app.sheet().shape(b).is_err());
        assert!(app.sheet().shape(a).is_ok());
        assert_eq!(app.sheet().shapes.len(), 2);
        assert!(
            app.sheet()
                .shapes
                .iter()
                .any(|s| s.bounds.origin() == pt(14, 16))
        );
    }
}

#[test]
fn a_click_that_finishes_typing_selects_the_clicked_object_for_delete() {
    for (separate, immediate) in [(true, false), (false, false), (true, true), (false, true)] {
        for cell in [false, true] {
            let (mut app, ctx, a, b) = selection_pair();
            if !cell {
                app.objects(vec![a], None);
            }
            draw_ui(&mut app, &ctx, vec![]);
            let p = app.view.map.unwrap().point(pt(23, 5));
            let mut events = vec![Event::Text("東京".into())];
            if separate {
                draw_ui(&mut app, &ctx, std::mem::take(&mut events));
            }
            events.extend([Event::PointerMoved(p), pointer(p, true), pointer(p, false)]);
            if immediate {
                events.push(pressed(Delete, M::NONE));
            }
            draw_ui(&mut app, &ctx, events);
            if !immediate {
                assert_eq!(app.single(), Some(b));
                press(&mut app, &ctx, Delete, M::NONE);
            }
            assert!(app.sheet().shape(b).is_err());
            assert_eq!(
                app.sheet().shape(a).unwrap().name,
                if cell { "A" } else { "東京" }
            );
            if cell {
                assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().text, "東京");
            }
        }
    }
}

#[test]
fn a_canvas_click_waits_for_the_inline_ime_and_validation() {
    use eg::ImeEvent::*;
    for split in [false, true] {
        let (mut app, ctx, a, b) = selection_pair();
        app.objects(vec![a], None);
        draw_ui(&mut app, &ctx, vec![]);
        let p = app.view.map.unwrap().point(pt(23, 5));
        draw_ui(
            &mut app,
            &ctx,
            vec![
                Event::Ime(Enabled),
                Event::Ime(Preedit("とうきょう".into())),
            ],
        );
        click(&mut app, &ctx, p);
        assert_eq!(app.single(), Some(a));
        assert!(ctx.wants_keyboard_input());
        let mut events = vec![Event::PointerMoved(p), pointer(p, true)];
        if split {
            draw_ui(&mut app, &ctx, std::mem::take(&mut events));
        }
        events.extend([
            pointer(p, false),
            Event::Ime(Preedit(String::new())),
            Event::Ime(Commit("東京".into())),
            Event::Ime(Disabled),
        ]);
        draw_ui(&mut app, &ctx, events);
        assert_eq!(app.single(), Some(b));
        assert_eq!(app.sheet().shape(a).unwrap().name, "東京");

        draw_ui(&mut app, &ctx, vec![Event::Text("X".repeat(4097))]);
        let p = app.view.map.unwrap().point(pt(7, 5));
        draw_ui(
            &mut app,
            &ctx,
            vec![
                Event::PointerMoved(p),
                pointer(p, true),
                pointer(p, false),
                pressed(Delete, M::NONE),
            ],
        );
        assert_eq!(app.single(), Some(b));
        assert_eq!(app.sheet().shape(b).unwrap().name, "B");
        assert_eq!(app.sheet().shape(a).unwrap().name, "東京");
        assert_eq!(app.view.inline.as_ref().unwrap().text.len(), 4097);
    }
}

#[test]
fn escape_before_a_click_never_redirects_delete_to_the_previous_cell() {
    let (mut app, ctx, a, b) = selection_pair();
    assert!(app.set_text("keep".into()));
    app.objects(vec![a], None);
    choose_selection(&mut app, &ctx, "オブジェクト選択");
    let p = app.view.map.unwrap().point(pt(23, 5));
    draw_ui(
        &mut app,
        &ctx,
        vec![
            pressed(Escape, M::NONE),
            Event::PointerMoved(p),
            pointer(p, true),
            pointer(p, false),
        ],
    );
    press(&mut app, &ctx, Delete, M::NONE);
    assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().text, "keep");
    assert!(app.sheet().shape(a).is_ok());
    assert!(app.sheet().shape(b).is_err());
}

#[test]
fn starting_a_cell_edit_on_release_keeps_keyboard_focus() {
    for (key, text) in [(F2, "keepX"), (Backspace, "X")] {
        let (mut app, ctx, a, _) = selection_pair();
        let at = pt(13, 1);
        app.cell(at, false);
        assert!(app.set_text("keep".into()));
        app.objects(vec![a], None);
        draw_ui(&mut app, &ctx, vec![]);
        let p = app.view.map.unwrap().point(at);
        draw_ui(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(p), pointer(p, true)],
        );
        draw_ui(
            &mut app,
            &ctx,
            vec![pointer(p, false), pressed(key, M::NONE)],
        );
        draw_ui(&mut app, &ctx, vec![Event::Text("X".into())]);
        press(&mut app, &ctx, Enter, M::NONE);
        assert_eq!(app.sheet().cell(at).unwrap().text, text);
        assert_eq!(app.sheet().shape(a).unwrap().name, "A");
    }
}

#[test]
fn undo_before_a_new_click_preserves_that_click() {
    for split in [true, false] {
        let (mut app, ctx, a, b) = selection_pair();
        assert!(app.set_text("undo me".into()));
        app.objects(vec![a], None);
        draw_ui(&mut app, &ctx, vec![]);
        let p = app.view.map.unwrap().point(pt(23, 5));
        let mut events = vec![
            pressed(Z, M::COMMAND),
            Event::PointerMoved(p),
            pointer(p, true),
        ];
        if split {
            draw_ui(&mut app, &ctx, std::mem::take(&mut events));
        }
        events.push(pointer(p, false));
        draw_ui(&mut app, &ctx, events);
        assert!(app.sheet().cell(pt(0, 0)).is_none());
        assert_eq!(app.single(), Some(b));
        press(&mut app, &ctx, Delete, M::NONE);
        assert!(app.sheet().shape(a).is_ok());
        assert!(app.sheet().shape(b).is_err());
    }
}

#[test]
fn typing_on_mouse_up_edits_the_new_target_once() {
    for cell in [false, true] {
        for (event, text) in [
            (Event::Text("X".into()), "X"),
            (Event::Ime(eg::ImeEvent::Commit("東京".into())), "東京"),
        ] {
            let (mut app, ctx, a, b) = selection_pair();
            let at = pt(27, 11);
            app.cell(at, false);
            assert!(app.set_text("keep".into()));
            app.objects(vec![a], None);
            if !cell {
                choose_selection(&mut app, &ctx, "オブジェクト選択");
            }
            draw_ui(&mut app, &ctx, vec![]);
            let p = app
                .view
                .map
                .unwrap()
                .point(if cell { at } else { pt(23, 5) });
            draw_ui(
                &mut app,
                &ctx,
                vec![
                    Event::PointerMoved(p),
                    pointer(p, true),
                    pointer(p, false),
                    event,
                ],
            );
            assert!(ctx.wants_keyboard_input());
            press(&mut app, &ctx, Enter, M::NONE);
            assert_eq!(app.sheet().shape(a).unwrap().name, "A");
            assert_eq!(
                app.sheet().shape(b).unwrap().name,
                if cell { "B" } else { text }
            );
            assert_eq!(
                app.sheet().cell(at).unwrap().text,
                if cell { text } else { "keep" }
            );
        }
    }
}

#[test]
fn f2_after_a_marquee_cannot_replay_text_from_before_release() {
    for event in [
        Event::Text("X".into()),
        Event::Paste("Y".into()),
        Event::Ime(eg::ImeEvent::Commit("誤".into())),
    ] {
        let (mut app, ctx, a, _) = selection_pair();
        choose_selection(&mut app, &ctx, "オブジェクト選択");
        let end = start_marquee(&mut app, &ctx, pt(2, 2), pt(12, 10));
        draw_ui(
            &mut app,
            &ctx,
            vec![event, pointer(end, false), pressed(F2, M::NONE)],
        );
        press(&mut app, &ctx, Enter, M::NONE);
        assert_eq!(app.sheet().shape(a).unwrap().name, "A");
    }
}

#[test]
fn immediate_undo_reverses_the_click_delete_not_an_earlier_edit() {
    for objects in [true, false] {
        let (mut app, ctx, a, b) = selection_pair();
        assert!(app.set_text("keep".into()));
        if objects {
            choose_selection(&mut app, &ctx, "オブジェクト選択");
        }
        app.objects(vec![a], None);
        draw_ui(&mut app, &ctx, vec![]);
        let before = app.edit().snapshot();
        let pos = app.view.map.unwrap().point(pt(23, 5));
        draw_ui(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(pos), pointer(pos, true)],
        );
        draw_ui(
            &mut app,
            &ctx,
            vec![
                pointer(pos, false),
                pressed(Delete, M::NONE),
                pressed(Z, M::COMMAND),
            ],
        );
        assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().text, "keep");
        assert!(app.sheet().shape(b).is_ok());
        assert_eq!(app.edit().snapshot(), before);
        assert!(app.edit().can_redo());
    }
}

#[test]
fn cutting_immediately_after_a_click_uses_the_clicked_object() {
    for objects in [false, true] {
        let (mut app, ctx, a, b) = selection_pair();
        if objects {
            choose_selection(&mut app, &ctx, "オブジェクト選択");
        }
        app.objects(vec![a], None);
        draw_ui(&mut app, &ctx, vec![]);
        let pos = app.view.map.unwrap().point(pt(23, 5));
        draw_ui(
            &mut app,
            &ctx,
            vec![
                Event::PointerMoved(pos),
                pointer(pos, true),
                pointer(pos, false),
                Event::Cut,
            ],
        );
        let clip = app.clip.as_ref().unwrap();
        assert!(clip.cut);
        assert_eq!(clip.sel.ids(), &[b]);
    }
}

#[test]
fn shift_delete_cannot_cut_the_previous_object_during_a_marquee() {
    for objects in [false, true] {
        for after in [false, true] {
            let (mut app, ctx, _, b) = selection_pair();
            if objects {
                choose_selection(&mut app, &ctx, "オブジェクト選択");
            }
            app.objects(vec![b], None);
            draw_ui(&mut app, &ctx, vec![]);
            let m = app.view.map.unwrap();
            let (start, end) = (m.point(pt(2, 2)), m.point(pt(3, 3)));
            let down = mouse(start, true, if objects { M::NONE } else { M::ALT });
            let mut events = vec![Event::PointerMoved(start), down, Event::PointerMoved(end)];
            let cut = pressed(Delete, M::SHIFT);
            let up = pointer(end, false);
            events.extend(if after { [up, cut] } else { [cut, up] });
            draw_ui(&mut app, &ctx, events);
            assert!(app.no_selection());
            assert!(app.clip.is_none());
        }
    }
}

#[test]
fn a_later_hover_neither_steals_a_canvas_click_nor_activates_the_hovered_button() {
    for objects in [false, true] {
        for on_b in [false, true] {
            let (mut app, ctx, a, b) = selection_pair();
            if objects {
                choose_selection(&mut app, &ctx, "オブジェクト選択");
            }
            app.objects(vec![a], None);
            let tab = label_position(&mut app, &ctx, "汎用", |p| p.y < 52.);
            let pos = app
                .view
                .map
                .unwrap()
                .point(if on_b { pt(23, 5) } else { pt(14, 4) });
            draw_ui(
                &mut app,
                &ctx,
                vec![
                    Event::PointerMoved(pos),
                    pointer(pos, true),
                    pointer(pos, false),
                    Event::PointerMoved(tab),
                ],
            );
            assert!(app.prefs.mode == Mode::Table);
            if on_b {
                assert_eq!(app.single(), Some(b));
            } else {
                assert_eq!(app.no_selection(), objects);
                assert!(app.selection.ids().is_empty());
            }
            press(&mut app, &ctx, Delete, M::NONE);
            assert!(app.sheet().shape(a).is_ok());
            assert_eq!(app.sheet().shape(b).is_err(), on_b);
            assert_eq!(ctx.input(|i| i.pointer.hover_pos()), Some(tab));
        }
    }
}

#[test]
fn fast_cell_drag_never_leaves_the_previous_object_as_the_delete_target() {
    for header in [false, true] {
        let (mut app, ctx, a, _) = selection_pair();
        app.objects(vec![a], None);
        draw_ui(&mut app, &ctx, vec![]);
        let m = app.view.map.unwrap();
        let start = m.point(pt(2, 2));
        let mut end = m.point(pt(13, 11));
        if header {
            end.x = m.zone.left() - 5.;
        }
        draw_ui(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(start), pointer(start, true)],
        );
        draw_ui(
            &mut app,
            &ctx,
            vec![
                Event::PointerMoved(end),
                pointer(end, false),
                Event::PointerMoved(pos2(m.zone.left() - 75., end.y)),
            ],
        );
        assert_eq!(
            app.selection.range(),
            Some(if header {
                rect(0, 2, 3, 10)
            } else {
                rect(2, 2, 12, 10)
            })
        );
        press(&mut app, &ctx, Delete, M::NONE);
        assert!(app.sheet().shape(a).is_ok());
    }
}

#[test]
fn a_search_box_click_cannot_delete_a_shape_that_is_only_hovered_afterwards() {
    for prior in [false, true] {
        let (mut app, ctx, a, b) = selection_pair();
        choose_selection(&mut app, &ctx, "オブジェクト選択");
        let map = app.view.map.unwrap();
        let field = pos2(82., 119.);
        let mut events = Vec::new();
        if prior {
            let start = map.point(pt(7, 5));
            draw_ui(
                &mut app,
                &ctx,
                vec![Event::PointerMoved(start), pointer(start, true)],
            );
            events.push(pointer(start, false));
        }
        events.extend([
            Event::PointerMoved(field),
            pointer(field, true),
            pointer(field, false),
            Event::PointerMoved(map.point(pt(23, 5))),
            pressed(Delete, M::NONE),
        ]);
        draw_ui(&mut app, &ctx, events);
        assert!(app.sheet().shape(a).is_ok());
        assert!(app.sheet().shape(b).is_ok());
    }
}

#[test]
fn keyboard_context_menu_requires_an_actual_selection() {
    let (mut app, ctx) = blank();
    app.cell(pt(5, 9), false);
    choose_selection(&mut app, &ctx, "オブジェクト選択");
    assert!(app.no_selection());
    press(&mut app, &ctx, F10, M::SHIFT);
    assert!(!eg::Popup::is_any_open(&ctx));
    choose_selection(&mut app, &ctx, "セル選択");
    press(&mut app, &ctx, F10, M::SHIFT);
    assert!(eg::Popup::is_any_open(&ctx));
}

#[test]
fn escape_closes_the_manager_before_leaving_object_selection() {
    let (mut app, ctx, a, _) = selection_pair();
    choose_selection(&mut app, &ctx, "オブジェクト選択");
    let map = app.view.map.unwrap();
    click(&mut app, &ctx, map.point(pt(7, 5)));
    click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
    assert!(matches!(app.dialog, Some(Dialog::Networks(_))));
    press(&mut app, &ctx, Escape, M::NONE);
    assert!(app.lib.panel == Panel::Parts);
    assert_eq!(app.single(), Some(a));
    assert!(app.view.object_select);
    press(&mut app, &ctx, Escape, M::NONE);
    assert!(app.selection.range().is_some());
}

#[test]
fn control_drag_copies_shift_constrains_and_regular_drag_moves_only_the_target() {
    for (mods, delta, expected, copy) in [
        (M::CTRL, pt(11, 4), pt(11, 4), true),
        (M::CTRL | M::SHIFT, pt(11, 4), pt(11, 0), true),
        (M::MAC_CMD | M::COMMAND | M::SHIFT, pt(3, 9), pt(0, 9), true),
        (M::SHIFT, pt(3, 9), pt(0, 9), false),
        (M::NONE, pt(11, 4), pt(11, 4), false),
    ] {
        let (mut app, ctx) = blank();
        let other = Shape::new(Kind::Device, "SW-02", rect(17, 15, 6, 3));
        let item = Shape::new(Kind::Device, "SW-01", rect(2, 2, 6, 3));
        assert!(app.batch(vec![
            Command::AddShape {
                shape: other.clone()
            },
            Command::AddShape {
                shape: item.clone()
            },
        ]));
        app.objects(vec![other.id], None);
        app.copy(&ctx, false);
        let stored = app.clip.as_ref().unwrap().text.clone();
        let before = app.edit().snapshot();
        draw_ui(&mut app, &ctx, vec![]);
        let m = app.view.map.unwrap();
        let start = m.point(pt(5, 3));
        let end = m.point(pt(5, 3).shifted(delta));
        // Even a quick drag can arrive with the modifiers already released by redraw time.
        draw_ui(
            &mut app,
            &ctx,
            vec![
                Event::PointerMoved(start),
                mouse(start, true, mods),
                Event::PointerMoved(end),
                mouse(end, false, mods),
                Event::PointerMoved(start),
            ],
        );
        assert_eq!(app.sheet().shapes.len(), 2 + usize::from(copy), "{mods:?}");
        assert_eq!(app.sheet().shape(other.id).unwrap(), &other);
        let selected = app.sheet().shape(app.single().unwrap()).unwrap();
        assert_eq!(selected.bounds, item.bounds.shifted(expected));
        assert_eq!(selected.id != item.id, copy);
        if copy {
            assert_eq!(app.sheet().shape(item.id).unwrap(), &item);
        }
        assert_eq!(app.clip.as_ref().unwrap().text, stored);
        press(&mut app, &ctx, Z, M::CTRL);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn drag_changes_modifiers_live_copies_connected_selection_and_cancels_on_escape() {
    let (mut app, ctx) = blank();
    let a = Shape::new(Kind::Device, "A", rect(1, 2, 6, 2));
    let b = Shape::new(Kind::Device, "B", rect(1, 12, 6, 2));
    let wire = Link::new(a.anchor_at(pt(3, 4)), b.anchor_at(pt(3, 12)));
    assert!(app.batch(vec![
        Command::AddShape { shape: a.clone() },
        Command::AddShape { shape: b.clone() },
        Command::AddLink { link: wire }
    ]));
    app.objects(vec![a.id, b.id], None);
    let before = app.edit().snapshot();
    draw_ui(&mut app, &ctx, vec![]);
    let m = app.view.map.unwrap();
    let (start, end) = (m.point(pt(4, 3)), m.point(pt(16, 6)));
    let mods = M::CTRL | M::SHIFT;
    for cancel in [true, false] {
        draw_ui(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(start), pointer(start, true)],
        );
        draw_ui(&mut app, &ctx, vec![Event::PointerMoved(end)]);
        assert!(app.view.drag.is_some());
        let _ = ctx.run(
            eg::RawInput {
                modifiers: mods,
                ..Default::default()
            },
            |ctx| app.show(ctx),
        );
        if cancel {
            press(&mut app, &ctx, Escape, M::NONE);
        }
        draw_ui(&mut app, &ctx, vec![mouse(end, false, mods)]);
        assert!(app.view.drag.is_none());
        if cancel {
            assert_eq!(app.edit().snapshot(), before);
        }
    }
    assert_eq!(app.sheet().shapes.len(), 4);
    assert_eq!(app.sheet().links.len(), 2);
    let l = &app.sheet().links[1];
    assert_eq!(l.route.points, [pt(15, 4), pt(15, 12)]);
    assert_eq!(
        app.selection.ids(),
        &[l.start.owner().unwrap(), l.end.owner().unwrap()]
    );
    press(&mut app, &ctx, Z, M::CTRL);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn selected_line_can_be_copied_from_the_keyboard_or_by_dragging_a_segment() {
    let (mut app, ctx) = blank();
    let shape = Shape::new(Kind::Device, "SW", rect(1, 1, 6, 2));
    let wire = Link::new(shape.anchor_at(pt(4, 3)), Endpoint::free(4, 13));
    let id = wire.id;
    assert!(app.batch(vec![
        Command::AddShape { shape },
        Command::AddLink { link: wire }
    ]));
    app.objects(vec![id], None);
    draw_ui(&mut app, &ctx, vec![Event::Copy]);
    let marker = app.clip.as_ref().unwrap().text.clone();
    app.cell(pt(10, 3), false);
    let out = draw_ui(&mut app, &ctx, vec![]);
    for at in [pt(4, 3), pt(4, 13)] {
        let pos = app.view.map.unwrap().point(at);
        assert!(
            out.shapes
                .iter()
                .any(|s| matches!(&s.shape, eg::Shape::Circle(c)
            if c.center.distance(pos) < 0.5 && c.stroke.color == ACCENT))
        );
    }
    draw_ui(&mut app, &ctx, vec![Event::Paste(marker)]);
    let new = app.single().unwrap();
    assert_eq!(app.sheet().link(new).unwrap().start, Endpoint::free(10, 3));
    app.objects(vec![id], None);
    let m = app.view.map.unwrap();
    let (start, end) = (m.point(pt(4, 7)), m.point(pt(16, 9)));
    let mods = M::CTRL | M::SHIFT;
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::PointerMoved(start),
            mouse(start, true, mods),
            Event::PointerMoved(end),
            mouse(end, false, mods),
        ],
    );
    assert_eq!(app.sheet().links.len(), 3);
    let copy = app.sheet().link(app.single().unwrap()).unwrap();
    assert_eq!(copy.start, Endpoint::free(16, 3));
    assert_eq!(copy.end, Endpoint::free(16, 13));
    assert_eq!(
        app.sheet().link(id).unwrap().route.points,
        [pt(4, 3), pt(4, 13)]
    );
}

#[test]
fn fill_down_and_right_never_copy_the_device_or_change_cells_outside_selection() {
    let (mut app, ctx) = blank();
    let shape = Shape::new(Kind::Device, "SW-01", rect(0, 0, 6, 2));
    let marker = Endpoint::free(2, 3);
    assert!(app.batch(vec![
        Command::AddShape { shape },
        Command::AddLink {
            link: Link::new(marker, Endpoint::free(9, 3))
        },
        Command::PasteTsv {
            at: pt(0, 0),
            text: "業務\t旧\t旧\t予備\n旧\n旧\n管理".into()
        },
        Command::FormatCells {
            range: rect(0, 0, 1, 1),
            style: Style {
                bold: Some(true),
                fill: Some("#FCFAFF".into()),
                ..Default::default()
            }
        }
    ]));
    let before = app.edit().snapshot();
    for (key, r) in [(D, rect(0, 0, 1, 3)), (R, rect(0, 0, 3, 1))] {
        app.select_range(r);
        press(&mut app, &ctx, key, M::CTRL);
        let now = app.sheet();
        for at in r.cells().unwrap() {
            let c = now.cell(at).unwrap();
            assert_eq!(c.text, "業務");
            assert_eq!(c.style, now.cell(pt(0, 0)).unwrap().style);
        }
        let old = &before.sheets[0];
        assert_eq!(old.shapes, now.shapes);
        assert_eq!(old.links, now.links);
        assert!(
            old.cells
                .iter()
                .filter(|c| !r.contains(c.at))
                .all(|c| now.cell(c.at) == Some(c))
        );
        press(&mut app, &ctx, Z, M::CTRL);
        assert_eq!(app.edit().snapshot(), before);
    }
    app.cell(pt(0, 1), false);
    press(&mut app, &ctx, D, M::CTRL);
    assert_eq!(app.sheet().cell(pt(0, 1)).unwrap().text, "業務");
}

#[test]
fn f2_appends_direct_text_replaces_and_control_enter_commits_one_operation() {
    let (mut app, ctx) = blank();
    app.set_text("SW-01".into());
    press(&mut app, &ctx, F2, M::NONE);
    draw_ui(&mut app, &ctx, vec![Event::Text("A".into())]);
    press(&mut app, &ctx, Enter, M::NONE);
    assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().text, "SW-01A");
    assert_eq!(app.active, pt(0, 1));
    let old = app.edit().snapshot();
    let r = rect(0, 0, 2, 3);
    app.select_range(r);
    draw_ui(&mut app, &ctx, vec![Event::Text("業務".into())]);
    press(&mut app, &ctx, Enter, M::CTRL);
    assert!(
        r.cells()
            .unwrap()
            .all(|at| app.sheet().cell(at).is_some_and(|c| c.text == "業務"))
    );
    assert_eq!(app.selection.range(), Some(r));
    press(&mut app, &ctx, Tab, M::NONE);
    assert_eq!(app.active, pt(1, 0));
    press(&mut app, &ctx, Enter, M::SHIFT);
    assert_eq!(app.active, pt(0, 2));
    press(&mut app, &ctx, Tab, M::SHIFT);
    assert_eq!(app.active, pt(1, 1));
    press(&mut app, &ctx, Backspace, M::NONE);
    assert_eq!(app.view.inline.as_ref().unwrap().text, "");
    press(&mut app, &ctx, Escape, M::NONE);
    press(&mut app, &ctx, Z, M::CTRL);
    assert_eq!(app.edit().snapshot(), old);
}

#[test]
fn row_and_column_transfers_include_wires_beyond_the_last_cell() {
    for (range, modifier, start, end) in [
        (rect(1, 0, 3, 1), M::CTRL, pt(2, 10), pt(2, 16)),
        (rect(0, 1, 1, 3), M::SHIFT, pt(10, 2), pt(16, 2)),
    ] {
        for cut in [false, true] {
            let (mut app, ctx) = blank();
            app.prefs.mode = Mode::Table;
            app.cell(if range.y == 0 { pt(2, 0) } else { pt(0, 2) }, false);
            app.set_text("VLAN".into());
            let link = Link::new(Endpoint::Free { at: start }, Endpoint::Free { at: end });
            assert!(app.exec(Command::AddLink { link }));
            app.select_range(range);
            press(&mut app, &ctx, Space, modifier);
            draw_ui(
                &mut app,
                &ctx,
                vec![if cut { Event::Cut } else { Event::Copy }],
            );
            let clip = app.clip.as_ref().unwrap();
            assert_eq!(clip.data.content.links.len(), 1);
            let text = clip.text.clone();
            app.add_sheet();
            app.cell(range.origin(), false);
            let before = app.edit().snapshot();
            draw_ui(&mut app, &ctx, vec![Event::Paste(text)]);
            assert_eq!(app.sheet().links[0].route.points, [start, end]);
            assert_eq!(app.sheet().cells.len(), 1);
            assert_eq!(app.edit().doc().sheets[0].links.len(), usize::from(!cut));
            app.history(false);
            assert_eq!(app.edit().snapshot(), before);
        }
    }
}

#[test]
fn whole_sheet_copy_and_cut_use_the_same_extent_for_cells_merges_and_wiring() {
    for cut in [false, true] {
        let (mut app, ctx) = blank();
        app.prefs.mode = Mode::Table;
        app.cell(pt(0, 0), false);
        app.paste("Host\tAddress\r\nSW-A\t192.0.2.1".into(), PasteKind::All);
        app.cell(pt(2, 3), false);
        app.set_text("SW-C".into());
        let sw = Shape::new(Kind::Device, "SW-A", rect(7, 6, 6, 3));
        let wire = Link::new(Endpoint::free(2, 12), Endpoint::free(15, 12));
        assert!(app.batch(vec![
            Command::Merge {
                range: rect(1, 13, 2, 2),
                confirm: false
            },
            Command::AddShape { shape: sw },
            Command::AddLink { link: wire },
        ]));
        if cut {
            app.cell(pt(0, 0), false);
            press(&mut app, &ctx, A, M::CTRL);
            assert_eq!(app.selection.range(), Some(rect(0, 0, 2, 2)));
        } else {
            app.cell(pt(5, 7), false);
        }
        press(&mut app, &ctx, A, M::COMMAND);
        draw_ui(
            &mut app,
            &ctx,
            vec![if cut { Event::Cut } else { Event::Copy }],
        );
        assert_eq!(app.selection.range(), Some(rect(0, 0, COLS, ROWS)));
        let clip = app.clip.as_ref().unwrap();
        assert_eq!(clip.data.area, rect(0, 0, 15, 15));
        let text = clip.text.clone();
        assert!(text.contains("SW-A\t192.0.2.1"));
        app.add_sheet();
        app.cell(pt(2, 1), false);
        let before = app.edit().snapshot();
        draw_ui(&mut app, &ctx, vec![Event::Paste(text)]);
        let sheet = app.sheet();
        assert_eq!(sheet.cells.len(), 5);
        assert_eq!(sheet.cell(pt(4, 4)).unwrap().text, "SW-C");
        assert_eq!(sheet.merges, [rect(3, 14, 2, 2)]);
        assert_eq!(sheet.shapes[0].bounds, rect(9, 7, 6, 3));
        assert_eq!(sheet.links[0].end, Endpoint::free(17, 13));
        assert_eq!(app.edit().doc().sheets[0].empty(), cut);
        app.history(false);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn whole_sheet_copy_guards_empty_and_oversize_content_but_keeps_a_far_corner_cell() {
    let (mut app, ctx) = blank();
    let whole = rect(0, 0, COLS, ROWS);
    app.select_range(whole);
    app.copy(&ctx, false);
    assert!(app.clip.is_none());
    assert!(app.notice.as_ref().unwrap().message.contains("空"));
    let last = whole.last();
    assert!(app.exec(Command::SetCell {
        at: last,
        text: "end".into()
    }));
    app.select_range(whole);
    app.copy(&ctx, false);
    assert_eq!(app.clip.as_ref().unwrap().text, "end");
    app.clip = None;
    assert!(app.exec(Command::SetCell {
        at: pt(0, 0),
        text: "start".into()
    }));
    app.select_range(whole);
    app.copy(&ctx, true);
    assert!(app.clip.is_none());
    assert!(app.notice.as_ref().unwrap().message.contains("250000"));
}

#[test]
fn goto_region_limits_and_paging_do_not_write_cells() {
    for (addr, r) in [
        ("A1", rect(0, 0, 1, 1)),
        ("$B$3:f9", rect(1, 2, 5, 7)),
        ("XFD1048576", rect(COLS - 1, ROWS - 1, 1, 1)),
    ] {
        assert_eq!(keys::parse_range(addr), Some(r));
    }
    for bad in [
        "", "A0", "XFE1", "A1048577", "1A", "A9:B3:Z2", "AA-1", "$B$", "A1+",
    ] {
        assert_eq!(keys::parse_range(bad), None);
    }
    let (mut app, ctx) = blank();
    app.exec(Command::PasteTsv {
        at: pt(2, 3),
        text: "a\tb\nc\td".into(),
    });
    app.exec(Command::SetCell {
        at: pt(13, 15),
        text: "別表".into(),
    });
    let before = app.edit().snapshot();
    app.cell(pt(2, 3), false);
    press(&mut app, &ctx, A, M::CTRL);
    assert_eq!(app.selection.range(), Some(rect(2, 3, 2, 2)));
    press(&mut app, &ctx, A, M::CTRL);
    assert_eq!(app.selection.range(), Some(rect(0, 0, COLS, ROWS)));
    press(&mut app, &ctx, Home, M::CTRL);
    assert_eq!(app.selection.range(), Some(rect(0, 0, 1, 1)));
    press(&mut app, &ctx, End, M::CTRL | M::SHIFT);
    assert_eq!(app.selection.range(), Some(rect(0, 0, 14, 16)));
    press(&mut app, &ctx, End, M::CTRL);
    assert_eq!(app.active, pt(13, 15));
    press(&mut app, &ctx, Home, M::NONE);
    assert_eq!(app.active, pt(0, 15));
    press(&mut app, &ctx, PageDown, M::ALT);
    assert!(app.active.x > 10);
    press(&mut app, &ctx, PageDown, M::NONE);
    assert!(app.active.y > 15);
    press(&mut app, &ctx, PageUp, M::ALT);
    press(&mut app, &ctx, PageUp, M::NONE);
    assert_eq!(app.active, pt(0, 15));
    app.view.offset = vec2(3200., 1600.);
    press(&mut app, &ctx, Backspace, M::CTRL);
    let map = app.view.map.unwrap();
    assert!(map.zone.contains_rect(map.rect(rect(0, 15, 1, 1).into())));
    press(&mut app, &ctx, G, M::CTRL);
    assert!(matches!(app.dialog, Some(Dialog::Goto(_))));
    draw_ui(&mut app, &ctx, vec![Event::Text("C4:D5".into())]);
    press(&mut app, &ctx, Enter, M::NONE);
    assert_eq!(app.selection.range(), Some(rect(2, 3, 2, 2)));
    assert_eq!(app.edit().snapshot(), before);
}
#[test]
fn alternative_clipboard_keys_request_paste_and_cut_only_when_pasted() {
    let (mut app, ctx) = blank();
    app.set_text("管理系".to_owned());
    let original = app.edit().snapshot();
    for (key, mods, cut) in [(Insert, M::CTRL, false), (Delete, M::SHIFT, true)] {
        app.cell(pt(0, 0), false);
        press(&mut app, &ctx, key, mods);
        let clip = app.clip.as_ref().unwrap();
        assert_eq!(clip.cut, cut);
        assert_eq!(app.edit().snapshot(), original);
        let text = clip.text.clone();
        app.cell(pt(2, 3), false);
        let out = draw_ui(&mut app, &ctx, vec![pressed(Insert, M::SHIFT)]);
        assert!(
            out.viewport_output
                .values()
                .flat_map(|v| &v.commands)
                .any(|c| matches!(c, eg::ViewportCommand::RequestPaste))
        );
        draw_ui(&mut app, &ctx, vec![Event::Paste(text)]);
        assert_eq!(app.sheet().cell(pt(2, 3)).unwrap().text, "管理系");
        assert_eq!(app.sheet().cell(pt(0, 0)).is_none(), cut);
        press(&mut app, &ctx, Z, M::CTRL);
        assert_eq!(app.edit().snapshot(), original);
    }
}
#[test]
fn modifiers_route_to_zoom_borders_formatting_and_sheets() {
    let (mut app, ctx) = blank();
    let before = app.edit().snapshot();
    press(&mut app, &ctx, Plus, M::CTRL | M::ALT);
    assert_eq!(app.prefs.zoom, 1.1);
    press(&mut app, &ctx, Minus, M::CTRL | M::ALT);
    assert_eq!(app.prefs.zoom, 1.);
    for key in [Equals, Num0, Num8] {
        press(&mut app, &ctx, key, M::CTRL);
    }
    assert!(app.dialog.is_none());
    assert_eq!(app.edit().snapshot(), before);
    for key in [Num2, Num3, Num4] {
        press(&mut app, &ctx, key, M::CTRL);
    }
    let style = app.current_style();
    assert_eq!(
        (style.bold, style.italic, style.underline),
        (Some(true), Some(true), Some(true))
    );
    for key in [Num7, Num6] {
        press(&mut app, &ctx, key, M::CTRL | M::SHIFT);
        assert_eq!(app.current_style().borders, Some(15));
        press(&mut app, &ctx, Minus, M::CTRL | M::SHIFT);
        assert_eq!(app.current_style().borders, None);
        assert!(app.dialog.is_none());
    }
    press(&mut app, &ctx, F11, M::SHIFT);
    press(&mut app, &ctx, F1, M::SHIFT | M::ALT);
    assert_eq!(app.edit().doc().sheets.len(), 3);
    press(&mut app, &ctx, PageUp, M::CTRL);
    assert_eq!(app.index(), 1);
    press(&mut app, &ctx, PageDown, M::CTRL);
    assert_eq!(app.index(), 2);
    press(&mut app, &ctx, Space, M::CTRL);
    assert_eq!(app.header, Some(Axis::Column));
    press(&mut app, &ctx, Plus, M::CTRL);
    assert!(matches!(
        app.dialog,
        Some(Dialog::Space(Axis::Column, 0, 1))
    ));
}

#[test]
fn panel_focus_menu_and_object_shortcuts_reach_all_objects_and_respect_text_fields() {
    let (mut app, ctx) = blank();
    app.place(Tool::Draw(Kind::Device), pt(2, 3), None);
    let first = app.single().unwrap();
    app.place(Tool::Draw(Kind::Device), pt(10, 3), None);
    let second = app.single().unwrap();
    app.place(Tool::Draw(Kind::Device), pt(18, 3), None);
    let third = app.single().unwrap();
    app.cell(pt(0, 0), false);
    press(&mut app, &ctx, Num5, M::CTRL | M::ALT);
    assert_eq!(app.single(), Some(first));
    press(&mut app, &ctx, Tab, M::SHIFT);
    assert_eq!(app.single(), Some(third));
    press(&mut app, &ctx, Tab, M::NONE);
    assert_eq!(app.single(), Some(first));
    press(&mut app, &ctx, Space, M::SHIFT | M::CTRL);
    assert_eq!(app.selection.ids(), &[first, second, third]);
    app.objects(vec![first], None);
    press(&mut app, &ctx, F6, M::NONE);
    assert_eq!(app.focus, Focus::Left);
    assert!(ctx.wants_keyboard_input());
    press(&mut app, &ctx, F6, M::NONE);
    assert_eq!(app.focus, Focus::Right);
    assert!(ctx.wants_keyboard_input());
    press(&mut app, &ctx, A, M::CTRL);
    press(&mut app, &ctx, Delete, M::NONE);
    assert_eq!(app.sheet().shapes.len(), 3);
    press(&mut app, &ctx, F6, M::NONE);
    assert_eq!(app.focus, Focus::Canvas);
    press(&mut app, &ctx, F10, M::ALT);
    assert_eq!(app.lib.panel, Panel::Objects);
    press(&mut app, &ctx, F10, M::SHIFT);
    assert!(eg::Popup::is_any_open(&ctx));
}

#[test]
fn copying_the_same_text_from_an_inline_field_disarms_a_cut() {
    for special in [false, true] {
        let (mut app, ctx) = blank();
        app.set_text("管理".into());
        press(&mut app, &ctx, B, M::CTRL);
        app.copy(&ctx, true);
        press(&mut app, &ctx, F2, M::NONE);
        press(&mut app, &ctx, A, M::COMMAND);
        let output = draw_ui(&mut app, &ctx, vec![Event::Copy]);
        assert!(
            output
                .platform_output
                .commands
                .iter()
                .any(|cmd| matches!(cmd, eg::OutputCommand::CopyText(text) if text == "管理"))
        );
        press(&mut app, &ctx, Escape, M::NONE);
        app.cell(pt(1, 0), false);
        if special {
            app.choose_paste(&ctx, Some("管理".into()));
            draw_ui(&mut app, &ctx, vec![]);
            press(&mut app, &ctx, Enter, M::NONE);
        } else {
            draw_ui(&mut app, &ctx, vec![Event::Paste("管理".into())]);
        }
        assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().style.bold, Some(true));
        let dest = app.sheet().cell(pt(1, 0)).unwrap();
        assert_eq!(dest.text, "管理");
        assert_eq!(dest.style.bold, None);
    }
}

#[test]
fn focus_change_alone_preserves_repeated_pastes_and_the_copy_preview() {
    let (mut app, ctx) = blank();
    app.set_text("管理".into());
    press(&mut app, &ctx, B, M::CTRL);
    app.copy(&ctx, false);
    for x in [1, 2] {
        draw_ui(&mut app, &ctx, vec![Event::WindowFocused(false)]);
        draw_ui(&mut app, &ctx, vec![Event::WindowFocused(true)]);
        app.cell(pt(x, 0), false);
        draw_ui(&mut app, &ctx, vec![Event::Paste("管理".into())]);
        assert_eq!(app.sheet().cell(pt(x, 0)).unwrap().style.bold, Some(true));
    }
    app.cell(pt(3, 0), false);
    app.choose_paste(&ctx, Some("管理".into()));
    draw_ui(&mut app, &ctx, vec![]);
    let (mut other, other_ctx) = blank();
    other.set_text("別の文字".into());
    other.copy(&other_ctx, false);
    press(&mut app, &ctx, Enter, M::NONE);
    let pasted = app.sheet().cell(pt(3, 0)).unwrap();
    assert_eq!(pasted.text, "管理");
    assert_eq!(pasted.style.bold, Some(true));
    app.cell(pt(4, 0), false);
    draw_ui(&mut app, &ctx, vec![Event::Paste("別の文字".into())]);
    let pasted = app.sheet().cell(pt(4, 0)).unwrap();
    assert_eq!(pasted.text, "別の文字");
    assert_eq!(pasted.style.bold, None);
}

#[test]
fn changed_clipboard_during_a_cut_preview_never_deletes_the_source() {
    let (mut app, ctx) = blank();
    app.set_text("管理".into());
    let before = app.edit().snapshot();
    app.copy(&ctx, true);
    app.cell(pt(1, 0), false);
    app.choose_paste(&ctx, Some("管理".into()));
    draw_ui(&mut app, &ctx, vec![]);
    let (mut other, other_ctx) = blank();
    other.set_text("管理".into());
    other.copy(&other_ctx, false);
    press(&mut app, &ctx, Enter, M::NONE);
    assert!(app.sheet().cell(pt(0, 0)).is_some());
    assert_eq!(app.edit().snapshot(), before);
    assert!(app.clip.is_none());
    assert!(app.notice.as_ref().is_some_and(|n| n.error));
}

#[test]
fn same_text_from_another_window_keeps_the_source_and_destination_styles() {
    for cut in [false, true] {
        for special in [false, true] {
            let (mut app, ctx) = blank();
            let (mut other, other_ctx) = blank();
            app.set_text("管理".into());
            press(&mut app, &ctx, B, M::CTRL);
            app.cell(pt(1, 0), false);
            press(&mut app, &ctx, I, M::CTRL);
            app.cell(pt(0, 0), false);
            let before = app.edit().snapshot();
            app.copy(&ctx, cut);
            other.set_text("管理".into());
            other.copy(&other_ctx, false);
            app.cell(pt(1, 0), false);
            if special {
                app.choose_paste(&ctx, Some("管理".into()));
                draw_ui(&mut app, &ctx, vec![]);
                press(&mut app, &ctx, Enter, M::NONE);
            } else {
                draw_ui(&mut app, &ctx, vec![Event::Paste("管理".into())]);
            }
            let dest = app.sheet().cell(pt(1, 0)).unwrap();
            assert_eq!(dest.text, "管理");
            assert_eq!(dest.style.italic, Some(true));
            assert_eq!(dest.style.bold, None);
            assert_eq!(app.sheet().cell(pt(0, 0)), before.sheets[0].cell(pt(0, 0)));
            assert!(app.clip.is_none());
            app.history(false);
            assert_eq!(app.edit().snapshot(), before);
        }
    }
}

#[test]
fn paste_special_keys_separate_text_format_and_normal_copy_and_are_undoable() {
    let (mut app, ctx) = blank();
    assert!(app.batch(vec![
        Command::SetCell {
            at: pt(1, 1),
            text: "業務".into()
        },
        Command::SetCell {
            at: pt(5, 4),
            text: "管理".into()
        },
        Command::FormatCells {
            range: rect(1, 1, 1, 1),
            style: Style {
                bold: Some(true),
                ..Default::default()
            }
        },
        Command::FormatCells {
            range: rect(5, 4, 1, 1),
            style: Style {
                italic: Some(true),
                ..Default::default()
            }
        },
    ]));
    let old = app.edit().snapshot();
    for (choice, text, bold) in [(T, "管理", true), (V, "業務", false), (A, "業務", true)] {
        app.cell(pt(1, 1), false);
        draw_ui(&mut app, &ctx, vec![Event::Copy]);
        let data = app.clip.as_ref().unwrap().text.clone();
        app.cell(pt(5, 4), false);
        press(&mut app, &ctx, V, M::CTRL | M::ALT);
        assert!(matches!(app.dialog, Some(Dialog::Paste(..))));
        draw_ui(&mut app, &ctx, vec![Event::Paste(data)]);
        press(&mut app, &ctx, choice, M::NONE);
        press(&mut app, &ctx, Enter, M::NONE);
        assert!(app.dialog.is_none());
        let target = app.sheet().cell(pt(5, 4)).unwrap();
        assert_eq!(target.text, text);
        assert_eq!(target.style.bold.unwrap_or_default(), bold);
        assert_eq!(target.style.italic.unwrap_or_default(), !bold);
        press(&mut app, &ctx, Z, M::CTRL);
        assert_eq!(app.edit().snapshot(), old);
    }
}

#[test]
fn context_menu_paste_previews_the_range_and_applies_the_chosen_format_once() {
    let (mut app, ctx) = blank();
    app.set_text("SW-01".into());
    app.cell(pt(1, 1), true);
    press(&mut app, &ctx, B, M::CTRL);
    draw_ui(&mut app, &ctx, vec![Event::Copy]);
    let data = app.clip.as_ref().unwrap().text.clone();
    app.cell(pt(2, 3), false);
    app.set_text("FW-01".into());
    let before = app.edit().snapshot();
    press(&mut app, &ctx, F10, M::SHIFT);
    click_label(&mut app, &ctx, "形式を選択して貼り付け…", |_| true);
    assert!(matches!(app.dialog, Some(Dialog::Paste(_, None))));
    draw_ui(&mut app, &ctx, vec![Event::Paste(data)]);
    let modal = |p: Pos2| p.x > 400. && p.y > 150.;
    label_position(&mut app, &ctx, "貼り付け先　C4:D5", modal);
    click_label(&mut app, &ctx, "文字のみ  (V)", modal);
    assert!(matches!(
        app.dialog,
        Some(Dialog::Paste(PasteKind::Text, _))
    ));
    click_label(&mut app, &ctx, "文字を残して、色や罫線などを上書き", modal);
    assert!(matches!(
        app.dialog,
        Some(Dialog::Paste(PasteKind::Formats, _))
    ));
    // Contents received after the preview must not replace the accepted source.
    draw_ui(&mut app, &ctx, vec![Event::Paste("別のコピー".into())]);
    assert_eq!(app.edit().snapshot(), before);
    click_label(&mut app, &ctx, "貼り付け", modal);
    assert!(app.dialog.is_none());
    assert_eq!(app.sheet().cell(pt(2, 3)).unwrap().text, "FW-01");
    assert_eq!(app.sheet().cell(pt(3, 4)).unwrap().style.bold, Some(true));
    press(&mut app, &ctx, Z, M::CTRL);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn a_plain_paste_with_no_clipboard_response_does_not_affect_the_next_paste() {
    let (mut app, ctx) = blank();
    app.set_text("SW-A".into());
    press(&mut app, &ctx, B, M::CTRL);
    app.copy(&ctx, false);
    let data = app.clip.as_ref().unwrap().text.clone();
    app.cell(pt(0, 1), false);
    app.request_clipboard(&ctx, true);
    draw_ui(&mut app, &ctx, vec![]);
    draw_ui(&mut app, &ctx, vec![Event::Paste(data.clone())]);
    assert_eq!(app.current_style().bold, Some(true));
    app.cell(pt(0, 2), false);
    app.request_clipboard(&ctx, true);
    draw_ui(&mut app, &ctx, vec![Event::Paste(data)]);
    assert_eq!(app.sheet().cell(pt(0, 2)).unwrap().text, "SW-A");
    assert_eq!(app.current_style().bold, None);
}

#[test]
fn pasting_text_from_a_cut_never_moves_the_source_on_a_later_paste() {
    let (mut app, ctx) = blank();
    app.set_text("SW-01".into());
    press(&mut app, &ctx, B, M::CTRL);
    draw_ui(&mut app, &ctx, vec![Event::Cut]);
    let data = app.clip.as_ref().unwrap().text.clone();
    let before = app.edit().snapshot();
    app.cell(pt(3, 1), false);
    app.choose_paste(&ctx, Some(data.clone()));
    draw_ui(&mut app, &ctx, vec![]);
    press(&mut app, &ctx, T, M::NONE);
    assert!(matches!(app.dialog, Some(Dialog::Paste(PasteKind::All, _))));
    press(&mut app, &ctx, V, M::NONE);
    press(&mut app, &ctx, Enter, M::NONE);
    assert!(app.clip.is_none());
    app.cell(pt(4, 1), false);
    draw_ui(&mut app, &ctx, vec![Event::Paste(data)]);
    for at in [pt(0, 0), pt(3, 1), pt(4, 1)] {
        let cell = app.sheet().cell(at).unwrap();
        assert_eq!(cell.text, "SW-01");
        assert_eq!(cell.style.bold.unwrap_or_default(), at == pt(0, 0));
    }
    for _ in 0..2 {
        press(&mut app, &ctx, Z, M::CTRL);
    }
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn external_table_preview_uses_quoted_cells_and_rejects_bad_destinations() {
    let (mut app, ctx) = blank();
    app.set_text("A".into());
    app.copy(&ctx, true);
    app.cell(pt(1, 4), false);
    let before = app.edit().snapshot();
    let table = "\"SW-01\nLAN\"\t管理\nSW-02\t業務".to_owned();
    app.choose_paste(&ctx, Some(table.clone()));
    let modal = |p: Pos2| p.x > 400. && p.y > 150.;
    label_position(&mut app, &ctx, "貼り付け先　B5:C6", modal);
    assert!(app.clip.is_none());
    press(&mut app, &ctx, Escape, M::NONE);
    assert_eq!(app.edit().snapshot(), before);
    for (at, text, error) in [
        (pt(COLS - 1, 4), table, "貼り付け先がシート外です。"),
        (
            pt(1, 4),
            "\"SW-01".to_owned(),
            "TSV の引用符が閉じていません",
        ),
    ] {
        app.cell(at, false);
        app.choose_paste(&ctx, Some(text));
        label_position(&mut app, &ctx, error, modal);
        press(&mut app, &ctx, Enter, M::NONE);
        assert!(matches!(app.dialog, Some(Dialog::Paste(..))));
        press(&mut app, &ctx, Escape, M::NONE);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn paste_special_uses_the_actual_clipboard_and_does_not_insert_a_shape_id() {
    let (mut app, ctx) = blank();
    app.set_text("コピー元".into());
    press(&mut app, &ctx, C, M::CTRL);
    app.cell(pt(2, 3), false);
    press(&mut app, &ctx, B, M::CTRL);
    let before = app.edit().snapshot();
    press(&mut app, &ctx, V, M::CTRL | M::ALT);
    draw_ui(&mut app, &ctx, vec![Event::Paste("外部の文字".into())]);
    assert_eq!(app.edit().snapshot(), before);
    label_position(&mut app, &ctx, "文字のみ", |p| p.x > 300. && p.y > 130.);
    press(&mut app, &ctx, T, M::NONE);
    press(&mut app, &ctx, Enter, M::NONE);
    let target = app.sheet().cell(pt(2, 3)).unwrap();
    assert_eq!(target.text, "外部の文字");
    assert_eq!(target.style.bold, Some(true));
    press(&mut app, &ctx, Z, M::CTRL);
    assert_eq!(app.edit().snapshot(), before);
    app.place(Tool::Draw(Kind::Device), pt(2, 2), None);
    app.copy(&ctx, false);
    let marker = app.clip.as_ref().unwrap().text.clone();
    app.cell(pt(5, 18), false);
    let before = app.edit().snapshot();
    let event = |modifiers| eg::RawInput {
        screen_rect: Some(eg::Rect::from_min_size(Pos2::ZERO, vec2(1450., 900.))),
        modifiers,
        events: vec![Event::Paste(marker.clone())],
        ..Default::default()
    };
    let _ = ctx.run(event(M::CTRL | M::SHIFT), |ctx| app.show(ctx));
    assert_eq!(
        app.edit().snapshot(),
        before,
        "Never insert an object marker as text"
    );
    let _ = ctx.run(event(M::CTRL | M::ALT), |ctx| app.show(ctx));
    label_position(&mut app, &ctx, "図形・配線", |p| p.y > 130.);
    press(&mut app, &ctx, Escape, M::NONE);
    assert_eq!(app.edit().snapshot(), before);
    assert!(app.dialog.is_none());
    app.set_text("既存".into());
    press(&mut app, &ctx, F2, M::NONE);
    draw_ui(&mut app, &ctx, vec![Event::Paste(marker)]);
    draw_ui(&mut app, &ctx, vec![Event::Paste("の文字".into())]);
    press(&mut app, &ctx, Enter, M::NONE);
    assert_eq!(app.sheet().cell(pt(5, 18)).unwrap().text, "既存の文字");
}

#[test]
fn f8_extended_selection_multirow_headers_and_repeat_respect_the_active_target() {
    let (mut app, ctx) = blank();
    app.place(Tool::Draw(Kind::Device), pt(6, 7), None);
    let id = app.single().unwrap();
    app.cell(pt(1, 1), false);
    app.exec(Command::PasteTsv {
        at: pt(1, 1),
        text: "A\tB\nC\tD".into(),
    });
    press(&mut app, &ctx, F8, M::NONE);
    press(&mut app, &ctx, ArrowRight, M::NONE);
    press(&mut app, &ctx, ArrowDown, M::NONE);
    assert_eq!(app.selection.range(), Some(rect(1, 1, 2, 2)));
    press(&mut app, &ctx, F8, M::NONE);
    assert!(!app.extending);
    press(&mut app, &ctx, Space, M::SHIFT);
    assert_eq!(app.selection.range().unwrap().h, 2);
    assert_eq!(app.header, Some(Axis::Row));
    app.cell(pt(1, 1), false);
    press(&mut app, &ctx, Num8, M::CTRL | M::SHIFT);
    press(&mut app, &ctx, Space, M::CTRL);
    assert_eq!(app.selection.range().unwrap().w, 2);
    assert_eq!(app.header, Some(Axis::Column));
    app.cell(pt(1, 1), false);
    press(&mut app, &ctx, Num5, M::CTRL);
    assert_eq!(app.current_style().strike, Some(true));
    let applied = app.edit().snapshot();
    press(&mut app, &ctx, Z, M::CTRL);
    press(&mut app, &ctx, F4, M::NONE);
    assert_eq!(app.edit().snapshot(), applied);
    app.objects(vec![id], None);
    press(&mut app, &ctx, Y, M::CTRL);
    assert_eq!(app.edit().snapshot(), applied);
    app.cell(pt(2, 2), false);
    press(&mut app, &ctx, F4, M::NONE);
    assert_eq!(app.current_style().strike, Some(true));
    assert_eq!(app.sheet().shape(id).unwrap().style.strike, None);
    app.set_text("別の操作".to_owned());
    app.cell(pt(2, 3), false);
    let before = app.edit().snapshot();
    press(&mut app, &ctx, F4, M::NONE);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn ime_composition_keeps_tab_escape_f6_f10_and_enter_in_the_editor() {
    let (mut app, ctx) = blank();
    app.cell(pt(3, 4), false);
    let old = app.edit().snapshot();
    press(&mut app, &ctx, F2, M::NONE);
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::Ime(eg::ImeEvent::Enabled),
            Event::Ime(eg::ImeEvent::Preedit("とうきょう".into())),
        ],
    );
    for key in [Tab, F6, F10, Escape, Enter] {
        press(&mut app, &ctx, key, M::NONE);
        assert!(app.view.inline.as_ref().is_some_and(|e| e.composing));
        assert_eq!(app.focus, Focus::Canvas);
        assert!(app.dialog.is_none() && !eg::Popup::is_any_open(&ctx));
        assert_eq!(app.edit().snapshot(), old);
    }
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::Ime(eg::ImeEvent::Commit("東京事業所".into())),
            pressed(Enter, M::NONE),
        ],
    );
    assert_eq!(app.active, pt(3, 4));
    press(&mut app, &ctx, Enter, M::NONE);
    assert_eq!(app.sheet().cell(pt(3, 4)).unwrap().text, "東京事業所");
    assert_eq!(app.active, pt(3, 5));
}

#[test]
fn property_ime_consumes_navigation_keys_and_confirm_then_f6_returns_to_canvas() {
    use eg::ImeEvent::*;
    let (mut app, ctx) = blank();
    enter_property_text(&mut app, &ctx, "");
    let old = app.edit().snapshot();
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::Ime(Enabled),
            Event::Ime(Preedit("とうきょう".into())),
        ],
    );
    for key in [Tab, F6, F10, Escape, Enter, ArrowLeft, Backspace] {
        press(&mut app, &ctx, key, M::NONE);
        assert_eq!(app.focus, Focus::Right);
        assert!(properties::forms::composing(&ctx));
        assert!(app.dialog.is_none() && !eg::Popup::is_any_open(&ctx));
        assert_eq!(app.edit().snapshot(), old);
    }
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::Ime(Commit("東京事業所".into())),
            pressed(Enter, M::NONE),
        ],
    );
    assert_eq!(app.edit().snapshot(), old);
    press(&mut app, &ctx, F6, M::NONE);
    assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().text, "東京事業所");
    assert_eq!(app.focus, Focus::Canvas);
}

#[test]
fn hide_objects_edits_cells_beneath_them_without_altering_the_export() {
    let (mut app, ctx) = blank();
    let shape = Shape::new(Kind::Device, "SW-01", rect(1, 1, 8, 3));
    let id = shape.id;
    app.exec(Command::AddShape { shape });
    app.objects(vec![id], None);
    let before = app.edit().snapshot();
    let drawing = export::xlsx(&before).unwrap().bytes;
    press(&mut app, &ctx, Num6, M::CTRL);
    assert!(app.view.hide_drawings && app.scene().items.is_empty());
    assert_eq!(app.edit().snapshot(), before);
    assert_eq!(export::xlsx(app.edit().doc()).unwrap().bytes, drawing);
    let pos = app.view.map.unwrap().point(pt(3, 2)) + vec2(4., 4.);
    click(&mut app, &ctx, pos);
    assert_eq!(app.target(), Some(Target::Cell(pt(3, 2))));
    draw_ui(&mut app, &ctx, vec![Event::Text("収容先".into())]);
    press(&mut app, &ctx, Enter, M::NONE);
    press(&mut app, &ctx, Num6, M::CTRL);
    assert_eq!(app.sheet().cell(pt(3, 2)).unwrap().text, "収容先");
    assert_eq!(app.scene().items[0].id, id);
    assert_eq!(app.sheet().shapes, before.sheets[0].shapes);
}

#[test]
fn selection_corner_date_time_and_cancellation_in_the_cell_editor() {
    let (mut app, ctx) = blank();
    let area = rect(2, 1, 7, 4);
    app.select_range(area);
    for corner in [pt(8, 1), pt(8, 4), pt(2, 4), pt(2, 1)] {
        press(&mut app, &ctx, Period, M::CTRL);
        assert_eq!(app.selection.range(), Some(area));
        assert_eq!(app.active, corner);
    }
    press(&mut app, &ctx, Backspace, M::SHIFT);
    assert_eq!(app.selection.range(), Some(rect(2, 1, 1, 1)));
    press(&mut app, &ctx, Semicolon, M::CTRL);
    let text = app.view.inline.as_ref().unwrap().text.clone();
    assert!(
        chrono::NaiveDate::parse_from_str(&text, "%Y/%m/%d").is_ok(),
        "{text}"
    );
    draw_ui(&mut app, &ctx, vec![Event::Text(" ".into())]);
    press(&mut app, &ctx, Colon, M::CTRL | M::SHIFT);
    let timestamp = app.view.inline.as_ref().unwrap().text.clone();
    assert!(
        chrono::NaiveDateTime::parse_from_str(&timestamp, "%Y/%m/%d %H:%M").is_ok(),
        "{timestamp}"
    );
    press(&mut app, &ctx, Escape, M::NONE);
    assert!(app.sheet().cells.is_empty());
    press(&mut app, &ctx, Semicolon, M::CTRL | M::SHIFT);
    press(&mut app, &ctx, Enter, M::NONE);
    assert!(
        chrono::NaiveTime::parse_from_str(&app.sheet().cell(pt(2, 1)).unwrap().text, "%H:%M")
            .is_ok()
    );
}

#[test]
fn normalized_clipboard_events_match_shortcuts_and_paste_values_only() {
    let (mut app, ctx) = blank();
    app.set_text("管理ネットワーク".into());
    press(&mut app, &ctx, B, M::CTRL);
    press(&mut app, &ctx, C, M::CTRL);
    let source = app.clip.as_ref().unwrap().text.clone();
    app.cell(pt(0, 2), false);
    let old = app.edit().snapshot();
    let event = |modifiers| eg::RawInput {
        screen_rect: Some(eg::Rect::from_min_size(Pos2::ZERO, vec2(1450., 900.))),
        modifiers,
        events: vec![Event::Paste(source.clone())],
        ..Default::default()
    };
    let _ = ctx.run(event(M::CTRL | M::ALT), |ctx| app.show(ctx));
    assert!(matches!(app.dialog, Some(Dialog::Paste(..))));
    press(&mut app, &ctx, Escape, M::NONE);
    assert_eq!(old, app.edit().snapshot());
    let _ = ctx.run(event(M::CTRL | M::SHIFT), |ctx| app.show(ctx));
    assert_eq!(app.sheet().cell(pt(0, 2)).unwrap().text, "管理ネットワーク");
    assert_eq!(app.current_style().bold, None);
    press(&mut app, &ctx, Z, M::CTRL);
    assert_eq!(old, app.edit().snapshot());
    let _ = ctx.run(event(M::CTRL), |ctx| app.show(ctx));
    assert_eq!(app.current_style().bold, Some(true));
    draw_ui(&mut app, &ctx, vec![Event::Cut]);
    app.cell(pt(2, 1), false);
    let _ = ctx.run(event(M::CTRL), |ctx| app.show(ctx));
    assert_eq!(app.current_style().bold, Some(true));
    assert!(app.sheet().cell(pt(0, 2)).is_none());
    assert!(app.sheet().cell(pt(0, 0)).is_some());
}

#[test]
fn sheet_tabs_list_and_keyboard_restore_each_view_without_editing() {
    let (mut app, ctx) = blank();
    let mut doc = sample::example().unwrap();
    doc.sheets.push(Sheet::new("予備"));
    doc.sheets[0].name = "物理".into();
    doc.sheets[1].name = "論理".into();
    app.ws.editor = Editor::from_document(doc).unwrap();
    let before = app.edit().snapshot();
    let device = &before.sheets[0].shapes[0];
    let port = device.port_layout()[0].id;
    let offset = vec2(1134.25, 2104.5);
    app.view.offset = offset;
    app.objects(vec![device.id], Some(port));
    draw_ui(&mut app, &ctx, vec![]);
    press(&mut app, &ctx, PageDown, M::CTRL);
    assert_eq!(app.view.offset, Vec2::ZERO);
    assert_eq!(app.active, pt(0, 0));
    let other = vec2(238.5, 88.);
    app.view.offset = other;
    app.cell(pt(22, 23), false);
    app.cell(pt(19, 20), true);
    let range = app.selection.clone();
    let tab = |p: Pos2| p.y > 830.;
    for route in 0..3 {
        for _ in 0..3 {
            for (name, key) in [("物理", PageUp), ("論理", PageDown)] {
                match route {
                    0 => click_label(&mut app, &ctx, name, tab),
                    1 => {
                        click_label(&mut app, &ctx, "シート", tab);
                        click_label(&mut app, &ctx, name, |p| p.y < 834.);
                    }
                    _ => press(&mut app, &ctx, key, M::CTRL),
                }
                draw_ui(&mut app, &ctx, vec![]);
                assert_eq!(app.sheet().name, name);
                if key == PageUp {
                    assert_eq!(app.view.offset, offset);
                    assert_eq!((app.single(), app.port), (Some(device.id), Some(port)));
                } else {
                    assert_eq!(app.view.offset, other);
                    assert_eq!(app.selection, range);
                    assert_eq!((app.pivot, app.cursor), (pt(22, 23), pt(19, 20)));
                    assert_eq!(app.active, pt(22, 23));
                }
            }
        }
    }
    assert_eq!(app.edit().snapshot(), before);
    assert!(!app.ws.dirty() && !app.edit().can_undo() && !app.edit().can_redo());
}

#[test]
fn sheet_views_follow_ids_discard_gestures_and_validate_deleted_objects() {
    let (mut app, _) = blank();
    let first = app.sheet().id;
    app.place(Tool::Draw(Kind::Device), pt(40, 50), None);
    let id = app.single().unwrap();
    app.cell(pt(37, 44), false);
    app.objects(vec![id], None);
    app.view.offset = vec2(770., 850.);
    app.tool = Tool::Link(PathMode::default());
    app.view.wire = Some(Endpoint::Free { at: pt(3, 5) });
    app.view.drag = Some(canvas::Gesture::Move(pt(4, 6)));
    app.view.jump = Some(rect(55, 60, 1, 1));
    app.add_sheet();
    let second = app.sheet().id;
    assert!(app.view.jump.is_none());
    assert!(app.exec(Command::RenameSheet {
        id: first,
        name: "移動後".into()
    }));
    assert!(app.exec(Command::ReorderSheet {
        id: first,
        index: 1
    }));
    app.sheet_step(1);
    assert_eq!(app.sheet().name, "移動後");
    assert_eq!(app.single(), Some(id));
    assert_eq!(app.view.offset, vec2(770., 850.));
    assert_eq!(app.tool, Tool::Select);
    assert!(app.view.wire.is_none() && app.view.drag.is_none());
    app.sheet_step(-1);
    assert!(app.batch(vec![
        Command::SelectSheet { id: first },
        Command::Delete {
            ids: vec![id],
            confirm: true
        },
        Command::SelectSheet { id: second },
    ]));
    app.sheet_step(1);
    assert_eq!(app.selection, Selection::cells(rect(37, 44, 1, 1)));
    app.history(false);
    assert_eq!(app.sheet().id, second);
    assert!(app.edit().can_redo());
    app.sheet_step(1);
    assert!(app.sheet().shape(id).is_ok() && app.edit().can_redo());
}

#[test]
fn input_movement_and_sheet_changes_reset_transient_modes() {
    let (mut app, ctx) = blank();
    for (axis, modifiers) in [(Axis::Row, M::SHIFT), (Axis::Column, M::CTRL)] {
        app.cell(pt(8, 9), false);
        app.cell(pt(6, 7), true);
        press(&mut app, &ctx, Space, modifiers);
        assert_eq!(app.active, pt(8, 9));
        assert_eq!(app.header, Some(axis));
        assert!(app.selection.range().unwrap().encloses(rect(6, 7, 3, 3)));
    }
    app.cell(pt(0, 0), false);
    app.exec(Command::PasteTsv {
        at: pt(0, 0),
        text: "a\tb\tc\n1\t2\t3".to_owned(),
    });
    let old = app.edit().snapshot();
    press(&mut app, &ctx, End, M::NONE);
    press(&mut app, &ctx, ArrowRight, M::SHIFT);
    assert_eq!(app.selection.range(), Some(rect(0, 0, 3, 1)));
    press(&mut app, &ctx, Delete, M::NONE);
    assert!(app.sheet().cell(pt(1, 0)).is_none());
    assert_eq!(app.sheet().cell(pt(1, 1)).unwrap().text, "2");
    press(&mut app, &ctx, Z, M::CTRL);
    assert_eq!(app.edit().snapshot(), old);
    press(&mut app, &ctx, ArrowDown, M::CTRL | M::SHIFT);
    assert_eq!(app.selection.range(), Some(rect(0, 0, 3, 2)));
    press(&mut app, &ctx, Backspace, M::NONE);
    draw_ui(&mut app, &ctx, vec![Event::Text("拠点".into())]);
    press(&mut app, &ctx, Enter, M::ALT);
    draw_ui(&mut app, &ctx, vec![Event::Text("東京".into())]);
    press(&mut app, &ctx, Enter, M::NONE);
    assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().text, "拠点\n東京");
    assert_eq!(app.sheet().cell(pt(1, 0)).unwrap().text, "b");
    press(&mut app, &ctx, F8, M::NONE);
    app.request_paste = true;
    press(&mut app, &ctx, F11, M::SHIFT);
    assert!(!app.extending && !app.request_paste);
    assert_eq!(app.active, pt(0, 0));
    press(&mut app, &ctx, N, M::CTRL);
    assert!(matches!(app.dialog, Some(Dialog::Unsaved(Next::Blank))));
}

#[test]
fn font_size_can_be_typed_cancelled_and_chosen_without_the_inspector() {
    let (mut app, ctx) = blank();
    app.switch_mode(&ctx, Mode::Logical);
    app.prefs.right = false;
    app.cell(pt(2, 3), false);
    let row = |p: Pos2| (52.0..95.).contains(&p.y);
    let num = label_position(&mut app, &ctx, "14", row);
    let before = app.edit().snapshot();
    for accept in [false, true] {
        click(&mut app, &ctx, num);
        draw_ui(&mut app, &ctx, vec![]);
        draw_ui(&mut app, &ctx, vec![Event::Text("１７".into())]);
        assert_eq!(app.edit().snapshot(), before);
        press(&mut app, &ctx, if accept { Enter } else { Escape }, M::NONE);
        if accept {
            assert_eq!(app.current_style().size, Some(17));
            press(&mut app, &ctx, Z, M::CTRL);
        }
        assert_eq!(app.edit().snapshot(), before);
    }
    click(&mut app, &ctx, num + vec2(25., 0.));
    click_label(&mut app, &ctx, "12", |p| {
        p.y > 90. && (p.x - num.x).abs() < 30.
    });
    assert_eq!(app.current_style().size, Some(12));
    assert!(!app.view.inspector_open);
    press(&mut app, &ctx, Z, M::CTRL);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn formatting_search_and_group_shortcuts_follow_current_selection() {
    let (mut app, ctx) = blank();
    app.prefs.right = false;
    press(&mut app, &ctx, Num1, M::CTRL);
    assert!(app.prefs.right && !app.show_format);
    app.prefs.right = false;
    press(&mut app, &ctx, F, M::CTRL | M::SHIFT);
    assert!(!app.prefs.right && !app.show_format);
    click_label(&mut app, &ctx, "Meiryo", |p| p.y > 95. && p.x < 900.);
    assert_eq!(app.current_style().font.as_deref(), Some("Meiryo"));
    for k in [B, I, U] {
        press(&mut app, &ctx, k, M::CTRL);
    }
    let st = app.current_style();
    assert_eq!(
        (st.bold, st.italic, st.underline),
        (Some(true), Some(true), Some(true))
    );
    for (k, replace) in [(F, false), (H, true)] {
        press(&mut app, &ctx, k, M::CTRL);
        assert_eq!(app.lib.panel, Panel::Objects);
        assert_eq!(app.lib.replacing, replace);
        assert!(ctx.wants_keyboard_input());
        press(&mut app, &ctx, F6, M::SHIFT);
        assert_eq!(app.focus, Focus::Canvas);
    }
    for x in [3, 16] {
        app.place(Tool::Draw(Kind::Device), pt(x, 3), None);
    }
    press(&mut app, &ctx, A, M::CTRL);
    press(&mut app, &ctx, G, M::CTRL);
    assert_eq!(app.sheet().groups.len(), 1);
    press(&mut app, &ctx, G, M::CTRL | M::SHIFT);
    assert!(app.sheet().groups.is_empty());
    press(&mut app, &ctx, F5, M::NONE);
    assert!(matches!(app.dialog, Some(Dialog::Goto(_))));
    press(&mut app, &ctx, Escape, M::NONE);
    press(&mut app, &ctx, F1, M::NONE);
    assert!(matches!(app.dialog, Some(Dialog::Help)));
}

#[test]
fn tab_and_enter_visit_each_merged_heading_once_in_both_directions() {
    let cases = [
        (Tab, rect(0, 0, 4, 9), rect(0, 0, 4, 10), pt(0, 9), pt(3, 9)),
        (
            Enter,
            rect(0, 0, 9, 4),
            rect(0, 0, 10, 4),
            pt(9, 0),
            pt(9, 3),
        ),
    ];
    for (key, merged, area, first, last) in cases {
        let (mut app, ctx) = blank();
        assert!(app.exec(Command::Merge {
            range: merged,
            confirm: false
        }));
        app.select_range(area);
        for (mods, next) in [
            (M::NONE, first),
            (M::SHIFT, pt(0, 0)),
            (M::SHIFT, last),
            (M::NONE, pt(0, 0)),
        ] {
            press(&mut app, &ctx, key, mods);
            assert_eq!(app.active, next, "{key:?} {mods:?}");
            assert_eq!(app.selection.range(), Some(area));
        }
    }
}

#[test]
fn pasted_and_moved_assemblies_keep_the_selected_host_ready_for_f2() {
    let (mut app, ctx) = blank();
    app.ws.editor = Editor::from_document(sample::infrastructure().unwrap()).unwrap();
    app.sheet_step(1);
    assert_eq!(app.sheet().name, "仮想基盤");
    let source = app
        .sheet()
        .shapes
        .iter()
        .find(|s| s.name == "ESXi-01")
        .unwrap()
        .id;
    assert!(app.sheet().children(source).count() > 1);
    let original = app.sheet().shape(source).unwrap().clone();
    app.objects(vec![source], None);
    draw_ui(&mut app, &ctx, vec![Event::Copy]);
    draw_ui(&mut app, &ctx, vec![Event::WindowFocused(false)]);
    draw_ui(&mut app, &ctx, vec![Event::WindowFocused(true)]);
    app.cell(pt(70, 3), false);
    let data = app.clip.as_ref().unwrap().text.clone();
    draw_ui(&mut app, &ctx, vec![Event::Paste(data)]);
    let host = app
        .single()
        .expect("select the copied host, not all of its parts");
    assert_ne!(host, source);
    assert_eq!(
        app.sheet().children(host).count(),
        app.sheet().children(source).count()
    );
    press(&mut app, &ctx, F2, M::NONE);
    draw_ui(&mut app, &ctx, vec![Event::Text("-copy".into())]);
    press(&mut app, &ctx, Enter, M::NONE);
    assert_eq!(
        app.sheet().shape(host).unwrap().name,
        format!("{}-copy", original.name)
    );
    assert_eq!(app.sheet().shape(source).unwrap(), &original);

    app.objects(vec![host], None);
    draw_ui(&mut app, &ctx, vec![Event::Cut]);
    app.cell(pt(70, 30), false);
    let data = app.clip.as_ref().unwrap().text.clone();
    draw_ui(&mut app, &ctx, vec![Event::Paste(data)]);
    assert_eq!(app.single(), Some(host));
    assert_eq!(app.sheet().shape(host).unwrap().bounds.origin(), pt(70, 30));
}

#[test]
fn moving_a_wired_host_to_another_sheet_keeps_it_selected_after_confirmation() {
    let (mut app, ctx) = blank();
    app.ws.editor = Editor::from_document(sample::infrastructure().unwrap()).unwrap();
    app.sheet_step(1);
    assert_eq!(app.sheet().name, "仮想基盤");
    let host = app
        .sheet()
        .shapes
        .iter()
        .find(|s| s.name == "ESXi-01")
        .unwrap()
        .id;
    let before = app.edit().snapshot();
    app.objects(vec![host], None);
    draw_ui(&mut app, &ctx, vec![Event::Cut]);
    press(&mut app, &ctx, PageDown, M::CTRL);
    app.cell(pt(75, 3), false);
    let data = app.clip.as_ref().unwrap().text.clone();
    draw_ui(&mut app, &ctx, vec![Event::Paste(data)]);
    assert!(matches!(app.dialog, Some(Dialog::Confirm { .. })));
    assert_eq!(app.edit().snapshot(), before);
    let (mut other, other_ctx) = blank();
    other.set_text("別のコピー".into());
    other.copy(&other_ctx, false);
    app.confirm_pending();
    assert!(app.clip.is_none());
    assert_eq!(
        app.edit().snapshot(),
        before,
        "do not detach wires after another copy"
    );
    press(&mut app, &ctx, PageUp, M::CTRL);
    app.objects(vec![host], None);
    draw_ui(&mut app, &ctx, vec![Event::Cut]);
    press(&mut app, &ctx, PageDown, M::CTRL);
    app.cell(pt(75, 3), false);
    let data = app.clip.as_ref().unwrap().text.clone();
    draw_ui(&mut app, &ctx, vec![Event::Paste(data)]);
    assert!(matches!(app.dialog, Some(Dialog::Confirm { .. })));
    app.confirm_pending();
    assert!(app.clip.is_none());
    let moved = app.single().unwrap();
    assert_eq!(app.sheet().shape(moved).unwrap().name, "ESXi-01");
    assert_eq!(
        app.sheet().children(moved).count(),
        before.sheets[1].children(host).count()
    );
    assert!(app.edit().doc().sheets[1].shape(host).is_err());
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn f6_edits_the_visible_wire_field_without_starting_a_label_or_writing_to_a_cell() {
    for (kind, key, text) in [
        (Relation::Network, "network", "管理用"),
        (Relation::Physical, "speed", "25GbE"),
        (Relation::Storage, "protocol", "NFS"),
    ] {
        let (mut app, ctx) = blank();
        app.switch_mode(
            &ctx,
            if kind == Relation::Physical {
                Mode::Physical
            } else {
                Mode::Logical
            },
        );
        let mut link = Link::new(Endpoint::free(3, 3), Endpoint::free(12, 3));
        let id = link.id;
        link.relation = kind;
        app.exec(Command::AddLink { link });
        app.objects(vec![id], None);
        app.focus = Focus::Canvas;
        draw_ui(&mut app, &ctx, vec![]);
        press(&mut app, &ctx, F6, M::SHIFT);
        assert_eq!(app.focus, Focus::Right);
        assert!(ctx.wants_keyboard_input(), "{kind:?}");
        draw_ui(&mut app, &ctx, vec![Event::Text(text.into())]);
        press(&mut app, &ctx, F6, M::NONE);
        assert_eq!(app.focus, Focus::Canvas);
        assert!(app.view.inline.is_none());
        let changed = app.sheet().link(id).unwrap();
        if kind == Relation::Storage {
            assert_eq!(changed.attrs.get(key).map(String::as_str), Some(text));
            assert!(changed.name.is_empty());
        } else {
            assert_eq!(changed.name, text);
            assert!(changed.attrs.is_empty());
        }
        assert!(app.sheet().cells.is_empty());
    }
}

#[test]
fn pasting_cells_while_a_device_is_selected_never_writes_to_a_stale_cell() {
    for cut in [false, true] {
        let (mut app, ctx) = blank();
        let shape = Shape::new(Kind::Device, "SV-01", rect(7, 6, 8, 3));
        let id = shape.id;
        assert!(app.exec(Command::AddShape { shape }));
        app.cell(pt(1, 1), false);
        app.set_text("元の管理IP".into());
        if cut {
            app.cell(pt(0, 0), false);
            app.set_text("新規VLAN".into());
            app.copy(&ctx, true);
            app.cell(pt(1, 1), false);
        }
        let before = app.edit().snapshot();
        let at = app.view.map.unwrap().point(pt(9, 7));
        click(&mut app, &ctx, at);
        assert_eq!(app.single(), Some(id));
        let paste = || Event::Paste("新規VLAN".into());
        let hint = "貼り付け先のセルを選んでください。";
        draw_ui(&mut app, &ctx, vec![paste()]);
        assert_eq!(app.notice.as_ref().unwrap().message, hint);
        assert_eq!(app.edit().snapshot(), before);
        app.request_clipboard(&ctx, true);
        draw_ui(&mut app, &ctx, vec![paste()]);
        assert_eq!(app.edit().snapshot(), before);
        press(&mut app, &ctx, V, M::CTRL | M::ALT);
        draw_ui(&mut app, &ctx, vec![paste()]);
        label_position(&mut app, &ctx, hint, |p| p.y > 150.);
        press(&mut app, &ctx, Enter, M::NONE);
        assert!(matches!(app.dialog, Some(Dialog::Paste(..))));
        assert_eq!(app.edit().snapshot(), before);
        press(&mut app, &ctx, Escape, M::NONE);
        assert_eq!(app.single(), Some(id));
        assert_eq!(app.clip.as_ref().is_some_and(|c| c.cut), cut);
        app.cell(pt(2, 4), false);
        draw_ui(&mut app, &ctx, vec![paste()]);
        assert_eq!(app.sheet().cell(pt(2, 4)).unwrap().text, "新規VLAN");
        assert_eq!(app.sheet().cell(pt(1, 1)).unwrap().text, "元の管理IP");
        assert!(app.sheet().cell(pt(0, 0)).is_none());
        press(&mut app, &ctx, Z, M::CTRL);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn object_paste_preview_matches_the_offset_copy_with_the_source_selected() {
    let (mut app, ctx) = blank();
    let shape = Shape::new(Kind::Device, "SV-01", rect(7, 6, 8, 3));
    let id = shape.id;
    assert!(app.exec(Command::AddShape { shape }));
    app.objects(vec![id], None);
    app.copy(&ctx, false);
    let marker = app.clip.as_ref().unwrap().text.clone();
    let before = app.edit().snapshot();
    app.choose_paste(&ctx, Some(marker));
    label_position(&mut app, &ctx, "貼り付け先　I8:P10", |_| true);
    press(&mut app, &ctx, Enter, M::NONE);
    let copy = app.single().unwrap();
    assert_ne!(copy, id);
    assert_eq!(app.sheet().shape(copy).unwrap().bounds, rect(8, 7, 8, 3));
    press(&mut app, &ctx, Z, M::CTRL);
    assert_eq!(app.edit().snapshot(), before);
}

fn fill_palette(app: &mut App, ctx: &Context) {
    let u = label_position(app, ctx, "U", |p| p.y > 52. && p.y < 95.);
    click(app, ctx, u + vec2(63., 0.));
    label_position(app, ctx, "塗りつぶし", |p| p.y > 94.);
}

fn pick_red(app: &mut App, ctx: &Context) {
    let out = draw_ui(app, ctx, vec![]);
    let red = out
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            eg::Shape::Rect(r)
                if r.fill == rgb("#CC3737")
                    && (r.rect.width() - 22.).abs() < 1.
                    && s.clip_rect.contains(r.rect.center()) =>
            {
                Some(r.rect.center())
            }
            _ => None,
        })
        .expect("standard red");
    click(app, ctx, red);
}

#[test]
fn grouped_fill_ignores_arrows_in_either_order_and_undo_restores_the_whole_group() {
    for other in [Kind::Arrow, Kind::Rectangle] {
        let (mut app, ctx) = blank();
        app.switch_mode(&ctx, Mode::Rough);
        let a = Shape::new(Kind::Rectangle, "", rect(2, 3, 8, 3));
        let b = Shape::new(other, "", rect(13, 3, 8, 3));
        let (first, second) = (a.id, b.id);
        assert!(app.batch(vec![
            Command::AddShape { shape: a },
            Command::AddShape { shape: b }
        ]));
        app.objects(vec![first, second], None);
        press(&mut app, &ctx, G, M::CTRL);
        assert_eq!(app.sheet().groups.len(), 1);
        let before = app.edit().snapshot();
        for ids in [vec![first, second], vec![second, first]] {
            app.objects(ids, None);
            assert_eq!(app.font_enabled(), other == Kind::Rectangle);
            fill_palette(&mut app, &ctx);
            pick_red(&mut app, &ctx);
            let fill = |id| app.sheet().shape(id).unwrap().style.fill.as_deref();
            assert_eq!(fill(first), Some("#CC3737"));
            assert_eq!(
                fill(second),
                (other == Kind::Rectangle).then_some("#CC3737")
            );
            press(&mut app, &ctx, Z, M::CTRL);
            assert_eq!(app.edit().snapshot(), before);
        }
    }
}

fn adjust_custom_color(app: &mut App, ctx: &Context) {
    let other = label_position(app, ctx, "その他の色", |_| true);
    click(app, ctx, other);
    label_position(app, ctx, "適用", |_| true);
    let out = draw_ui(app, ctx, vec![]);
    let sv = out
        .shapes
        .iter()
        .find_map(|s| {
            let eg::Shape::Mesh(m) = &s.shape else {
                return None;
            };
            let r = m.calc_bounds();
            (r.width() > 160.
                && (r.width() - r.height()).abs() < 2.
                && s.clip_rect.contains_rect(r))
            .then_some(r)
        })
        .expect("visible saturation/value control");
    for ratio in [0.3, 0.9] {
        let pos = sv.left_top() + sv.size() * vec2(ratio, 0.1);
        click(app, ctx, pos);
    }
}

#[test]
fn custom_fill_waits_for_apply_discards_cancelled_changes_and_undoes_once() {
    let (mut app, ctx) = blank();
    app.switch_mode(&ctx, Mode::Table);
    let before = app.edit().snapshot();
    fill_palette(&mut app, &ctx);
    adjust_custom_color(&mut app, &ctx);
    click_label(&mut app, &ctx, "戻る", |_| true);
    adjust_custom_color(&mut app, &ctx);
    press(&mut app, &ctx, Escape, M::NONE);
    assert!(!eg::Popup::is_any_open(&ctx));
    assert_eq!(app.edit().snapshot(), before);
    fill_palette(&mut app, &ctx);
    adjust_custom_color(&mut app, &ctx);
    assert_eq!(app.edit().snapshot(), before);
    click_label(&mut app, &ctx, "適用", |_| true);
    let fill = app.current_style().fill.unwrap();
    assert!(rgb(&fill).r() > 200 && rgb(&fill).g() < 110, "{fill}");
    assert!(!eg::Popup::is_any_open(&ctx));
    press(&mut app, &ctx, Z, M::CTRL);
    assert_eq!(app.edit().snapshot(), before);
    fill_palette(&mut app, &ctx);
    pick_red(&mut app, &ctx);
    assert_eq!(app.current_style().fill.as_deref(), Some("#CC3737"));
    press(&mut app, &ctx, Z, M::CTRL);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn border_color_picker_keeps_the_border_controls_reachable_after_apply() {
    let (mut app, ctx) = blank();
    app.switch_mode(&ctx, Mode::Table);
    let before = app.edit().snapshot();
    click_label(&mut app, &ctx, "罫線", |p| p.y < 95.);
    adjust_custom_color(&mut app, &ctx);
    assert_eq!(app.edit().snapshot(), before);
    click_label(&mut app, &ctx, "適用", |_| true);
    label_position(&mut app, &ctx, "外枠", |_| true);
    assert!(app.current_style().stroke.is_some());
    press(&mut app, &ctx, Escape, M::NONE);
    press(&mut app, &ctx, Z, M::CTRL);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn context_fill_survives_nested_menus() {
    let (mut app, ctx) = blank();
    app.switch_mode(&ctx, Mode::Table);
    app.keyboard_menu = true;
    let at = label_position(&mut app, &ctx, "文字の書式", |_| true);
    draw_ui(&mut app, &ctx, vec![Event::PointerMoved(at)]);
    let fill = label_position(&mut app, &ctx, "塗りつぶし", |_| true);
    draw_ui(&mut app, &ctx, vec![Event::PointerMoved(fill)]);
    adjust_custom_color(&mut app, &ctx);
    click_label(&mut app, &ctx, "適用", |_| true);
    assert!(app.current_style().fill.is_some());
}

#[test]
fn a_custom_color_in_the_vlan_table_belongs_only_to_its_row_until_registration() {
    let (mut app, ctx) = blank();
    app.switch_mode(&ctx, Mode::Logical);
    let before = app.edit().snapshot();
    click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
    let modal = |p: Pos2| p.x > 300. && p.y > 130.;
    let x = label_position(&mut app, &ctx, "線の色", modal).x;
    let y = label_position(&mut app, &ctx, "実線", modal).y;
    draw_ui(&mut app, &ctx, vec![Event::Text("200".into())]);
    click(&mut app, &ctx, pos2(x, y));
    adjust_custom_color(&mut app, &ctx);
    press(&mut app, &ctx, Escape, M::NONE);
    assert!(matches!(app.dialog, Some(Dialog::Networks(_))));
    assert!(!eg::Popup::is_any_open(&ctx));
    click(&mut app, &ctx, pos2(x, y));
    adjust_custom_color(&mut app, &ctx);
    let color = draw_ui(&mut app, &ctx, vec![])
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            eg::Shape::Text(t)
                if t.galley.text().starts_with('#')
                    && t.galley.text().len() == 7
                    && s.clip_rect.contains(t.pos) =>
            {
                Some(t.galley.text().to_owned())
            }
            _ => None,
        })
        .unwrap();
    click_label(&mut app, &ctx, "適用", |_| true);
    assert_eq!(app.edit().snapshot(), before);
    click_label(&mut app, &ctx, "登録", modal);
    let row = app.edit().doc().presets.last().unwrap();
    assert_eq!(row.style.stroke.as_ref(), Some(&color));
    assert_eq!(row.attrs["vlan"], "200");
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn paste_cannot_write_outside_a_selection_starting_inside_a_merge() {
    let (mut app, ctx) = blank();
    app.switch_mode(&ctx, Mode::Table);
    assert!(app.exec(Command::Merge {
        range: rect(1, 1, 3, 3),
        confirm: false
    }));
    app.cell(pt(1, 1), false);
    app.set_text("見出し".into());
    let before = app.edit().snapshot();
    draw_ui(&mut app, &ctx, vec![]);
    let pos = app.view.map.unwrap();
    // Neither end of C6 -> F3 is merged, but C3 belongs to B2:D4.
    let from = pos.point(pt(2, 5)) + vec2(6., 6.);
    let to = pos.point(pt(5, 2)) + vec2(6., 6.);
    draw_ui(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(from), pointer(from, true)],
    );
    draw_ui(&mut app, &ctx, vec![Event::PointerMoved(to)]);
    draw_ui(&mut app, &ctx, vec![pointer(to, false)]);
    assert_eq!(app.selection.range(), Some(rect(2, 2, 4, 4)));
    draw_ui(&mut app, &ctx, vec![Event::Paste("外部データ".into())]);
    assert_eq!(app.edit().snapshot(), before);
    app.choose_paste(&ctx, Some("外部データ".into()));
    label_position(
        &mut app,
        &ctx,
        "結合セル全体を選んでから貼り付けてください。",
        |p| p.x > 400. && p.y > 150.,
    );
    press(&mut app, &ctx, Enter, M::NONE);
    assert!(matches!(app.dialog, Some(Dialog::Paste(..))));
    press(&mut app, &ctx, Escape, M::NONE);
    assert_eq!(app.edit().snapshot(), before);
    app.cell(pt(2, 2), false);
    draw_ui(&mut app, &ctx, vec![Event::Paste("変更後".into())]);
    assert_eq!(app.sheet().cell(pt(1, 1)).unwrap().text, "変更後");
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn the_ribbon_waits_for_the_last_input_before_toggling_text_style() {
    for last in [Event::Paste("東京".into()), Event::Text("東京".into())] {
        let (mut app, ctx) = blank();
        app.switch_mode(&ctx, Mode::Logical);
        app.prefs.right = false;
        let at = label_position(&mut app, &ctx, "B", |p| (52.0..95.).contains(&p.y));
        draw_ui(&mut app, &ctx, vec![Event::Text("支店".into())]);
        draw_ui(
            &mut app,
            &ctx,
            vec![
                Event::PointerMoved(at),
                last,
                pointer(at, true),
                pointer(at, false),
            ],
        );
        let c = app.sheet().cell(pt(0, 0)).unwrap();
        assert_eq!((c.text.as_str(), c.style.bold), ("支店東京", Some(true)));
    }
}

fn edit_size(app: &mut App, ctx: &Context, current: &str) {
    click_label(app, ctx, current, |p| (52.0..95.).contains(&p.y));
    draw_ui(app, ctx, vec![]);
}

#[test]
fn escape_in_font_size_preserves_the_range_or_device_and_pending_clipboard() {
    for device in [true, false] {
        let (mut app, ctx) = blank();
        app.switch_mode(&ctx, Mode::Logical);
        if device {
            app.place(Tool::Draw(Kind::Device), pt(7, 6), None);
        } else {
            app.cell(pt(2, 3), false);
            app.cell(pt(6, 9), true);
        }
        app.copy(&ctx, device);
        let selected = app.selection.clone();
        let serial = app.edit().serial();
        edit_size(&mut app, &ctx, "14");
        draw_ui(&mut app, &ctx, vec![Event::Text("１７".into())]);
        press(&mut app, &ctx, Escape, M::NONE);
        assert_eq!(app.edit().serial(), serial);
        assert_eq!(app.selection, selected);
        assert_eq!(app.clip.as_ref().map(|c| c.cut), Some(device));
        press(&mut app, &ctx, Escape, M::NONE);
        assert!(app.clip.is_none());
    }
}

#[test]
fn font_size_keeps_ime_confirmation_and_cancellation_out_of_the_cell() {
    use eg::ImeEvent::*;
    for (delayed, cancel) in [(false, false), (true, false), (true, true)] {
        let (mut app, ctx) = blank();
        app.switch_mode(&ctx, Mode::Table);
        app.set_text("業務NW".into());
        let before = app.edit().snapshot();
        edit_size(&mut app, &ctx, "14");
        draw_ui(
            &mut app,
            &ctx,
            vec![Event::Ime(Enabled), Event::Ime(Preedit("１７".into()))],
        );
        let mut events = vec![pressed(if cancel { Escape } else { Enter }, M::NONE)];
        if delayed {
            draw_ui(&mut app, &ctx, std::mem::take(&mut events));
            draw_ui(&mut app, &ctx, vec![]);
        }
        events.push(Event::Ime(Disabled));
        if !cancel {
            events.extend([Event::Ime(Commit("１８".into())), Event::Ime(Disabled)]);
        }
        draw_ui(&mut app, &ctx, events);
        assert_eq!(app.edit().snapshot(), before);
        assert!(app.view.inline.is_none());
        press(&mut app, &ctx, Enter, M::NONE);
        let c = app.sheet().cell(pt(0, 0)).unwrap();
        assert_eq!(c.text, "業務NW");
        assert_eq!(c.style.size, (!cancel).then_some(18));
        if !cancel {
            app.history(false);
            assert_eq!(app.edit().snapshot(), before);
        }
    }
}

#[test]
fn font_size_blur_applies_only_to_the_original_cell_and_waits_for_conversion() {
    use eg::ImeEvent::*;
    for ime in [false, true] {
        let (mut app, ctx) = blank();
        app.switch_mode(&ctx, Mode::Table);
        app.set_text("業務NW".into());
        let before = app.edit().snapshot();
        edit_size(&mut app, &ctx, "14");
        let target = pt(13, 13);
        let dest = app.view.map.unwrap().point(target) + vec2(6., 6.);
        if ime {
            draw_ui(
                &mut app,
                &ctx,
                vec![Event::Ime(Enabled), Event::Ime(Preedit("１７".into()))],
            );
            click(&mut app, &ctx, dest);
            assert_eq!(app.edit().snapshot(), before);
            assert_eq!(app.active, pt(0, 0));
            draw_ui(
                &mut app,
                &ctx,
                vec![Event::Ime(Commit("１８".into())), Event::Ime(Disabled)],
            );
            press(&mut app, &ctx, Enter, M::NONE);
        } else {
            draw_ui(
                &mut app,
                &ctx,
                vec![
                    Event::PointerMoved(dest),
                    Event::Text("１８".into()),
                    pointer(dest, true),
                    pointer(dest, false),
                ],
            );
            assert_eq!(app.active, target);
        }
        assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().style.size, Some(18));
        assert!(app.sheet().cell(target).is_none());
        app.history(false);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn picking_the_displayed_size_unifies_mixed_cells_only_on_confirmation() {
    for typed in [false, true] {
        let (mut app, ctx) = blank();
        app.switch_mode(&ctx, Mode::Table);
        app.prefs.right = false;
        for (col, size) in [(0, 12), (1, 24)] {
            app.cell(pt(col, 0), false);
            app.format(Style {
                size: Some(size),
                ..Default::default()
            });
        }
        app.cell(pt(0, 0), false);
        app.cell(pt(1, 0), true);
        let before = app.edit().snapshot();
        let num = label_position(&mut app, &ctx, "12", |p| (52.0..95.).contains(&p.y));
        edit_size(&mut app, &ctx, "12");
        if typed {
            draw_ui(&mut app, &ctx, vec![Event::Text("12".into())]);
            press(&mut app, &ctx, Enter, M::NONE);
        } else {
            click(&mut app, &ctx, num + vec2(25., 0.));
            assert_eq!(app.edit().snapshot(), before);
            click_label(&mut app, &ctx, "12", |p| {
                p.y > 90. && (p.x - num.x).abs() < 50.
            });
        }
        assert_eq!(app.sheet().cell(pt(1, 0)).unwrap().style.size, Some(12));
        press(&mut app, &ctx, Z, M::CTRL);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn cancelling_conversion_restores_the_selected_cell_text_and_accepts_a_later_commit() {
    use eg::ImeEvent::*;
    for (empty, commit, partial) in [
        (false, false, false),
        (true, false, false),
        (false, true, false),
        (true, true, false),
        (false, false, true),
        (true, true, true),
    ] {
        let (mut app, ctx) = blank();
        app.switch_mode(&ctx, Mode::Table);
        app.set_text("業務NW".into());
        let before = app.edit().snapshot();
        press(&mut app, &ctx, F2, M::NONE);
        if partial {
            press(&mut app, &ctx, ArrowLeft, M::SHIFT);
            press(&mut app, &ctx, ArrowLeft, M::SHIFT);
        } else {
            press(&mut app, &ctx, A, M::COMMAND);
        }
        draw_ui(
            &mut app,
            &ctx,
            vec![Event::Ime(Enabled), Event::Ime(Preedit("かんし".into()))],
        );
        let mut clear = vec![];
        if empty {
            clear.push(Event::Ime(Preedit(String::new())));
        }
        clear.push(Event::Ime(Disabled));
        draw_ui(&mut app, &ctx, clear);
        if commit {
            draw_ui(
                &mut app,
                &ctx,
                vec![Event::Ime(Commit("監視".into())), Event::Ime(Disabled)],
            );
        }
        press(&mut app, &ctx, Enter, M::NONE);
        if commit {
            assert_eq!(
                app.sheet().cell(pt(0, 0)).unwrap().text,
                if partial { "業務監視" } else { "監視" }
            );
            app.history(false);
        }
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn escape_on_mouse_up_does_not_discard_a_preceding_delete() {
    let (mut app, ctx, a, b) = selection_pair();
    assert!(app.set_text("keep".into()));
    choose_selection(&mut app, &ctx, "オブジェクト選択");
    let p = app.view.map.unwrap().point(pt(7, 5));
    draw_ui(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(p), pointer(p, true)],
    );
    draw_ui(
        &mut app,
        &ctx,
        vec![
            pointer(p, false),
            pressed(Delete, M::NONE),
            pressed(Escape, M::NONE),
        ],
    );
    assert!(app.sheet().shape(b).is_ok());
    assert!(!app.view.object_select);
    assert!(app.sheet().shape(a).is_err());
    press(&mut app, &ctx, Z, M::COMMAND);
    assert!(app.sheet().shape(a).is_ok());
    assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().text, "keep");
}

#[test]
fn undo_on_mouse_up_reverts_a_click_placement() {
    let (mut app, ctx, _, _) = selection_pair();
    assert!(app.set_text("keep".into()));
    let before = app.edit().snapshot();
    app.use_tool(Tool::Draw(Kind::Rectangle));
    let p = app.view.map.unwrap().point(pt(12, 12));
    draw_ui(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(p), pointer(p, true)],
    );
    draw_ui(
        &mut app,
        &ctx,
        vec![pointer(p, false), pressed(Z, M::COMMAND)],
    );
    assert_eq!(app.edit().snapshot(), before);
    app.history(true);
    assert_eq!(app.sheet().shapes.len(), 3);
}

#[test]
fn escape_after_a_wire_click_only_cancels_an_unfinished_wire() {
    for finish in [false, true] {
        let (mut app, ctx, _, _) = selection_pair();
        app.switch_mode(&ctx, Mode::Logical);
        app.select_tab_tool(Tool::Link(PathMode::Orthogonal));
        draw_ui(&mut app, &ctx, vec![]);
        let map = app.view.map.unwrap();
        if finish {
            click(&mut app, &ctx, map.point(pt(7, 5)));
            assert!(app.view.wire.is_some());
        }
        let end = map.point(pt(23, 5));
        draw_ui(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(end), pointer(end, true)],
        );
        draw_ui(
            &mut app,
            &ctx,
            vec![pointer(end, false), pressed(Escape, M::NONE)],
        );
        assert_eq!(app.sheet().links.len(), usize::from(finish));
        assert!(app.view.wire.is_none() && app.tool == Tool::Select);
    }
}
