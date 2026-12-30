use super::*;
#[path = "../../tests/fixtures/network.rs"]
mod net_fixture;

use tempfile::tempdir;

fn example_app() -> App {
    let mut app = App::default();
    app.ws.editor = Editor::from_document(netcad::sample::example_document()).unwrap();
    app
}

#[test]
fn opening_holds_lease_read_only_can_save_copy_and_conflicts_keep_edits() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("原本.ncad");
    let mut a = Workspace::default();
    a.save_as(&path, None).unwrap();
    let (mut reader, message) = Workspace::open(&path).unwrap();
    assert!(message.is_some() && reader.read_only());
    reader
        .editor
        .apply(&[Command::SetCell {
            at: pt(1, 2),
            text: "別版".into(),
        }])
        .unwrap();
    assert!(reader.save().is_err());
    let copy = dir.path().join("別版.ncad");
    reader.save_as(&copy, None).unwrap();
    assert!(!reader.dirty() && !reader.read_only());
    a.editor
        .apply(&[Command::SetCell {
            at: pt(1, 2),
            text: "未保存".into(),
        }])
        .unwrap();
    std::fs::write(&path, storage::encode(&Document::default()).unwrap()).unwrap();
    assert_eq!(a.save().unwrap_err().code, "conflict");
    assert!(a.dirty() && a.editor.sheet().cell(pt(1, 2)).is_some());
    assert!(storage::read(&path).unwrap().0.sheets[0].cells.is_empty());
    assert!(
        a.save_as(&path, storage::revision(&path).unwrap().as_deref())
            .is_err()
    );
    drop(a);
    assert!(storage::Lease::acquire(&path).is_ok());
}

#[test]
fn recovery_is_an_untitled_copy_until_explicit_save() {
    let dir = tempdir().unwrap();
    let mut backup = storage::Recovery::create(dir.path()).unwrap();
    backup.write(&sample::example().unwrap()).unwrap();
    drop(backup);
    let path = storage::recoverable(dir.path()).unwrap().pop().unwrap();
    let mut recovered = Workspace::recovered(&path).unwrap();
    assert!(recovered.dirty() && recovered.path.is_none());
    assert!(path.exists());
    let copy = dir.path().join("復旧版.ncad");
    recovered.save_as(&copy, None).unwrap();
    assert!(!recovered.dirty());
    assert_eq!(storage::read(&copy).unwrap().0.sheets.len(), 3);
}

#[test]
fn screen_roundtrip_and_target_priority_survive_pan_zoom_and_grouping() {
    use canvas::{Hit, Map};
    let doc = sample::example().unwrap();
    let sheet = &doc.sheets[0];
    let scene = render::render(sheet, &doc);
    let dev = &sheet.shapes[0];
    let port = &dev.port_layout()[0];
    for zoom in [0.35, 0.8, 1., 1.75, 3.] {
        let map = Map::new(
            eg::Rect::from_min_size(pos2(200., 110.), vec2(850., 620.)),
            vec2(10., 50.),
            zoom,
        );
        let pos = map.point(port.point);
        assert_eq!(map.snap(pos), port.point);
        let hit = map.hit(sheet, &scene, &[], pos);
        assert_eq!(hit, Hit::Port(dev.id, port.id));
        assert_eq!(
            map.target(sheet, &scene, pos),
            Endpoint::Port {
                shape: dev.id,
                port: port.id
            }
        );
        assert_eq!(
            map.hit(sheet, &scene, &[dev.id], map.point(dev.bounds.end())),
            Hit::Resize(dev.id, eg::Align2::RIGHT_BOTTOM)
        );
        let center = map.point(dev.center_box().center());
        assert_eq!(map.hit(sheet, &scene, &[], center), Hit::Object(dev.id));
        let offset = map.zoom_offset(center, zoom * 1.2);
        let bigger = Map::new(map.zone, offset, zoom * 1.2);
        assert!(center.distance(bigger.point(dev.center_box().center())) < 0.01);
    }
}
#[test]
fn region_interiors_do_not_steal_cell_selection() {
    use canvas::{Hit, Map};
    let mut e = Editor::new();
    let shape = Shape::new(Kind::Region, "エリア", rect(3, 4, 12, 8));
    let id = shape.id;
    e.apply(&[Command::AddShape { shape }]).unwrap();
    let scene = render::render(e.sheet(), e.doc());
    let map = Map::new(
        eg::Rect::from_min_size(Pos2::ZERO, vec2(800., 600.)),
        Vec2::ZERO,
        1.,
    );
    assert_eq!(map.hit(e.sheet(), &scene, &[], pos2(144., 160.)), Hit::Cell);
    assert_eq!(
        map.hit(e.sheet(), &scene, &[], pos2(144., 105.)),
        Hit::Object(id)
    );
}

#[test]
fn modes_and_view_do_not_mutate_model_and_batch_confirmation_is_reversible() {
    let mut app = App::default();
    app.cell(pt(2, 3), false);
    app.set_text("元の値".into());
    app.cell(pt(3, 3), false);
    app.set_text("削除予定".into());
    let serial = app.edit().serial();
    app.cell(pt(2, 3), false);
    app.cell(pt(3, 3), true);
    let range = app.selection.range().unwrap();
    assert_eq!(range, rect(2, 3, 2, 1));
    app.prefs.mode = Mode::Physical;
    app.prefs.grid = false;
    app.prefs.zoom = 2.;
    assert_eq!(serial, app.edit().serial());
    assert!(!app.exec(Command::Merge {
        range,
        confirm: false
    }));
    assert_eq!(serial, app.edit().serial());
    app.confirm_pending();
    assert_eq!(app.sheet().merges.len(), 1);
    app.history(false);
    assert_eq!(app.sheet().cell(pt(3, 3)).unwrap().text, "削除予定");
    app.history(true);
    assert_eq!(app.sheet().merges.len(), 1);
}
#[test]
fn diagram_tools_create_resize_attach_and_undo_on_one_sheet() {
    let mut app = App::default();
    app.place(Tool::Draw(Kind::Device), pt(3, 5), None);
    let id = app.selection.ids()[0];
    let before = app.sheet().shape(id).unwrap().bounds;
    assert_eq!(before.w, 6);
    app.exec(Command::AddPorts {
        shape: id,
        side: Side::Bottom,
        prefix: "GE".into(),
        start: "1".into(),
        count: 3,
    });
    let port = app.sheet().shape(id).unwrap().ports[1].id;
    app.connect(
        Endpoint::Port { shape: id, port },
        Endpoint::free(15, 16),
        PathMode::Orthogonal,
    );
    let old = app.sheet().links[0].route.points[0];
    app.objects(vec![id], None);
    app.move_selection(pt(4, 2));
    assert_eq!(app.sheet().links[0].route.points[0], old.shifted(pt(4, 2)));
    app.history(false);
    assert_eq!(app.sheet().links[0].route.points[0], old);
}

#[test]
fn clipboard_handles_external_tsv_internal_cut_and_conflict() {
    let mut app = App::default();
    let ctx = Context::default();
    app.cell(pt(1, 2), false);
    app.paste("日本語\t=1+1\r\n\"改行\nあり\"\t20".into(), PasteKind::All);
    assert_eq!(app.selection.range(), Some(rect(1, 2, 2, 2)));
    assert_eq!(app.sheet().cell(pt(1, 3)).unwrap().text, "改行\nあり");
    app.copy(&ctx, true);
    assert!(app.sheet().cell(pt(1, 2)).is_some());
    app.add_sheet();
    app.cell(pt(11, 3), false);
    app.paste(app.clip.as_ref().unwrap().text.clone(), PasteKind::All);
    assert!(app.edit().doc().sheets[0].cells.is_empty());
    assert_eq!(app.sheet().cell(pt(11, 3)).unwrap().text, "日本語");
    app.history(false);
    assert_eq!(app.edit().doc().sheets[0].cells.len(), 4);
    app.sheet_step(-1);
    app.cell(pt(1, 2), false);
    app.copy(&ctx, true);
    app.set_text("更新".into());
    app.cell(pt(8, 8), false);
    app.paste(app.clip.as_ref().unwrap().text.clone(), PasteKind::All);
    assert!(app.sheet().cell(pt(8, 8)).is_none());
    assert_eq!(app.sheet().cell(pt(1, 2)).unwrap().text, "更新");
}
#[test]
fn key_context_never_deletes_the_diagram_while_typing() {
    let ctx = Context::default();
    let mut app = App::default();
    app.place(Tool::Draw(Kind::Device), pt(5, 5), None);
    let key = |key| eg::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: eg::Modifiers::NONE,
    };
    app.begin_text(None);
    app.key_event(&ctx, key(eg::Key::Delete));
    assert_eq!(app.sheet().shapes.len(), 1);
    app.cancel();
    app.key_event(&ctx, key(eg::Key::Delete));
    assert_eq!(app.sheet().shapes.len(), 0);
}
#[test]
fn replacing_dirty_document_can_be_cancelled_and_failed_open_keeps_state() {
    let mut app = App::default();
    app.set_text("大切な変更".into());
    app.request(Next::Blank);
    assert!(matches!(app.dialog, Some(Dialog::Unsaved(_))));
    app.dialog = None;
    let dir = tempdir().unwrap();
    app.proceed(Next::Open(dir.path().join("missing.ncad")));
    assert_eq!(app.sheet().cells[0].text, "大切な変更");
    assert!(app.ws.dirty());
    app.proceed(Next::Blank);
    assert!(app.sheet().empty() && !app.ws.dirty());
}

fn draw_ui(app: &mut App, ctx: &Context, events: Vec<eg::Event>) -> eg::FullOutput {
    draw_ui_size(app, ctx, vec2(1450., 900.), events)
}
fn draw_ui_size(
    app: &mut App,
    ctx: &Context,
    size: Vec2,
    events: Vec<eg::Event>,
) -> eg::FullOutput {
    let input = eg::RawInput {
        screen_rect: Some(eg::Rect::from_min_size(Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    ctx.run(input, |ctx| app.show(ctx))
}
fn pointer(pos: Pos2, pressed: bool) -> eg::Event {
    eg::Event::PointerButton {
        pos,
        button: eg::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    }
}
fn click(app: &mut App, ctx: &Context, pos: Pos2) {
    draw_ui(
        app,
        ctx,
        vec![eg::Event::PointerMoved(pos), pointer(pos, true)],
    );
    draw_ui(app, ctx, vec![pointer(pos, false)]);
}
#[test]
fn real_widgets_accept_text_cell_range_and_drag() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    draw_ui(&mut app, &ctx, vec![]);
    let output = draw_ui(&mut app, &ctx, vec![]);
    assert!(output.shapes.len() > 100);
    let map = app.view.map.unwrap();
    let pos = map.point(pt(3, 4)) + Vec2::splat(6.);
    click(&mut app, &ctx, pos);
    assert_eq!(app.cursor, pt(3, 4));
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("東京事業所".into())]);
    draw_ui(
        &mut app,
        &ctx,
        vec![eg::Event::Key {
            key: eg::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: eg::Modifiers::NONE,
        }],
    );
    assert_eq!(app.sheet().cell(pt(3, 4)).unwrap().text, "東京事業所");
    let end = map.point(pt(7, 7)) + vec2(6., 6.);
    draw_ui(
        &mut app,
        &ctx,
        vec![eg::Event::PointerMoved(pos), pointer(pos, true)],
    );
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(end)]);
    draw_ui(&mut app, &ctx, vec![pointer(end, false)]);
    assert_eq!(app.selection.range(), Some(rect(3, 4, 5, 4)));
    app.use_tool(Tool::Draw(Kind::Device));
    let at = map.point(pt(9, 11));
    click(&mut app, &ctx, at);
    assert_eq!(app.sheet().shapes[0].bounds.origin(), pt(9, 11));
    let p = at + vec2(60., 21.);
    let q = p + vec2(72., 48.);
    draw_ui(
        &mut app,
        &ctx,
        vec![eg::Event::PointerMoved(p), pointer(p, true)],
    );
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(q)]);
    draw_ui(&mut app, &ctx, vec![pointer(q, false)]);
    assert_eq!(app.sheet().shapes[0].bounds.origin(), pt(12, 13));
}

#[test]
fn extending_port_names_avoids_collisions_only_in_the_edited_row() {
    let mut app = App::default();
    app.place(Tool::Draw(Kind::Device), pt(2, 2), None);
    let id = app.single().unwrap();
    for side in [Side::Top, Side::Bottom] {
        assert!(app.exec(Command::AddPorts {
            shape: id,
            side,
            prefix: "GE".into(),
            start: "1/0/01".into(),
            count: 6,
        }));
    }
    let mut device = app.sheet().shape(id).unwrap().clone();
    let row = device.ports[0].row;
    device.ports[0].name = "uplink".into();
    device.ports.drain(3..5);
    let mut spec = PortRow::from_shape(&device, row);
    spec.count = "6".into();
    let ports = spec.update(&device, row, false).unwrap();
    assert_eq!(&ports[0..4], &device.ports[0..4]);
    assert_eq!(&ports[6..], &device.ports[4..]);
    assert_eq!(ports[4].name, "GE1/0/05");
    assert_eq!(ports[5].name, "GE1/0/04");
    assert_eq!(spec.update(&device, row, true).unwrap()[0].name, "GE1/0/01");
}

#[test]
fn settings_row_preserves_individual_names_until_explicit_renumber() {
    let mut app = App::default();
    app.place(Tool::Draw(Kind::Device), pt(2, 2), None);
    let id = app.single().unwrap();
    app.exec(Command::AddPorts {
        shape: id,
        side: Side::Top,
        prefix: "GE".into(),
        start: "01".into(),
        count: 4,
    });
    let p = app.sheet().shape(id).unwrap().ports[0].clone();
    app.set_label(Target::Port(id, p.id), "uplink".into());
    let spec = PortRow {
        side: Side::Left,
        prefix: "GE".into(),
        start: "01".into(),
        count: "6".into(),
    };
    let shape = app.sheet().shape(id).unwrap();
    let ports = spec.update(shape, p.row, false).unwrap();
    assert_eq!(ports.len(), 6);
    assert_eq!((&ports[0].name, ports[0].id), (&"uplink".to_string(), p.id));
    assert_eq!(ports[5].name, "GE06");
    assert_eq!(ports[5].side, Side::Left);
    assert_eq!(spec.update(shape, p.row, true).unwrap()[0].name, "GE01");
}

#[test]
fn all_property_panels_render_without_side_effects() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    app.proceed(Next::Sample);
    for mode in [Mode::Rough, Mode::Logical, Mode::Physical, Mode::Table] {
        app.prefs.mode = mode;
        for panel in [Panel::Parts, Panel::Objects] {
            app.lib.panel = panel;
            draw_ui(&mut app, &ctx, vec![]);
        }
    }
    for index in 0..3 {
        let doc = app.edit().snapshot();
        let sheet = &doc.sheets[index];
        app.exec(Command::SelectSheet { id: sheet.id });
        let serial = app.edit().serial();
        for &id in &sheet.order {
            app.objects(vec![id], None);
            draw_ui(&mut app, &ctx, vec![]);
            if let Some(port) = sheet.shape(id).ok().and_then(|s| s.ports.first()) {
                app.port = Some(port.id);
                draw_ui(&mut app, &ctx, vec![]);
            }
        }
        assert_eq!(app.edit().serial(), serial);
    }
}

#[test]
fn row_preview_reports_new_overlap_without_moving_original() {
    let mut app = App::default();
    for at in [pt(3, 4), pt(3, 9)] {
        app.place(Tool::Draw(Kind::Device), at, None);
    }
    let before = app.edit().snapshot();
    let preview = app.preview_space(Axis::Row, 5, -4).unwrap();
    assert_eq!(preview.collisions.len(), 2);
    assert_eq!(before, app.edit().snapshot());
}
#[test]
fn modal_previews_show_and_cancel_without_committing() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    app.proceed(Next::Sample);
    let doc = app.edit().snapshot();
    let s = &doc.sheets[0];
    let shape = &s.shapes[0];
    let serial = app.edit().serial();
    for dialog in [
        Dialog::Rename(s.id, s.name.clone()),
        Dialog::Ports(shape.id, vec![PortRow::default()]),
        Dialog::Networks(dialogs::network_table::Wizard::edit(
            &doc,
            doc.presets[0].category,
            doc.presets[0].id,
        )),
        Dialog::Legend(LegendDraft::new(None, doc.legend_candidates(s, &[]), false)),
        Dialog::Cable(CableConfig::default()),
        Dialog::Trunk(s.links[0].id, vec![], false),
        Dialog::Bundle(
            Kind::Lag,
            vec![s.links[0].id, s.links[1].id],
            "LAG 1".into(),
        ),
        Dialog::Space(Axis::Column, 5, -2),
        Dialog::Unsaved(Next::Blank),
        Dialog::Help,
        Dialog::Paste(PasteKind::All, Some(app.paste_input("管理".into()))),
    ] {
        app.modal(dialog);
        for _ in 0..2 {
            draw_ui(&mut app, &ctx, vec![]);
        }
        assert!(app.dialog.is_some());
        draw_ui(
            &mut app,
            &ctx,
            vec![eg::Event::Key {
                key: eg::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
        );
        assert!(app.dialog.is_none());
        assert_eq!(serial, app.edit().serial());
    }
}

#[test]
fn invalid_preferences_do_not_disable_recovery_or_overwrite_the_settings_file() {
    let dir = tempdir().unwrap();
    let settings = dir.path().join("view.json");
    std::fs::write(&settings, b"bad settings").unwrap();
    let (mut local, prefs) = Local::init(dir.path().into()).unwrap();
    assert_eq!(prefs.zoom, 1.);
    let ctx = Context::default();
    local.update(&ctx, &Workspace::default()).unwrap();
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    local.save_settings(&prefs).unwrap();
    assert_eq!(std::fs::read(settings).unwrap(), b"bad settings");
}

#[test]
fn os_close_request_with_unsaved_text_waits_for_a_decision() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    app.set_text("未保存".into());
    let mut input = eg::RawInput::default();
    input
        .viewports
        .get_mut(&eg::ViewportId::ROOT)
        .unwrap()
        .events
        .push(eg::ViewportEvent::Close);
    let out = ctx.run(input, |ctx| app.show(ctx));
    assert!(
        out.viewport_output[&eg::ViewportId::ROOT]
            .commands
            .iter()
            .any(|cmd| matches!(cmd, eg::ViewportCommand::CancelClose))
    );
    assert!(matches!(app.dialog, Some(Dialog::Unsaved(Next::Quit))));
    assert!(app.ws.dirty() && !app.quitting);
}

/// Drive actual painted controls instead of duplicating their positions in tests.
fn open_options(app: &mut App, ctx: &Context) {
    click_label(app, ctx, "オプション", |p| p.y < 52.);
}

fn option_action(app: &mut App, ctx: &Context, label: &str) {
    open_options(app, ctx);
    click_label(app, ctx, label, |p| p.y > 36. && p.x > 500.);
}

fn file_action(app: &mut App, ctx: &Context, action: &str) {
    click_label(app, ctx, "ファイル", |p| p.y < 52.);
    click_label(app, ctx, action, |p| p.y > 36. && p.x < 390.);
}

fn click_label(app: &mut App, ctx: &Context, text: &str, area: impl Fn(Pos2) -> bool) {
    let pos = label_position(app, ctx, text, area);
    click(app, ctx, pos);
}
fn label_position(app: &mut App, ctx: &Context, text: &str, area: impl Fn(Pos2) -> bool) -> Pos2 {
    for _ in 0..4 {
        draw_ui(app, ctx, vec![]);
    }
    let output = draw_ui(app, ctx, vec![]);
    output
        .shapes
        .iter()
        .rev()
        .find_map(|shape| {
            if let eg::Shape::Text(t) = &shape.shape {
                let center = t.pos + t.galley.size() * 0.5;
                if t.galley.text() == text && shape.clip_rect.contains(center) && area(center) {
                    return Some(center);
                }
            }
            None
        })
        .unwrap_or_else(|| {
            let labels = output
                .shapes
                .iter()
                .filter_map(|s| {
                    if let eg::Shape::Text(t) = &s.shape {
                        let p = t.pos + t.galley.size() * 0.5;
                        if s.clip_rect.contains(p)
                            && (area(p) || t.galley.text() == text || p.y < 55.)
                        {
                            return Some(format!("{}@{:.0},{:.0}", t.galley.text(), p.x, p.y));
                        }
                    }
                    None
                })
                .take(45)
                .collect::<Vec<_>>();
            panic!("visible control not found {text:?}, visible labels {labels:?}")
        })
}

#[test]
fn library_favorites_survive_restart_without_storing_recent_tools_or_document_data() {
    let dir = tempdir().unwrap();
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    let pos = label_position(&mut app, &ctx, "スイッチ", |p| p.x < 300.);
    for pressed in [true, false] {
        draw_ui(
            &mut app,
            &ctx,
            vec![
                eg::Event::PointerMoved(pos),
                eg::Event::PointerButton {
                    pos,
                    pressed,
                    button: eg::PointerButton::Secondary,
                    modifiers: Default::default(),
                },
            ],
        );
    }
    click_label(&mut app, &ctx, "お気に入りに追加", |_| true);
    assert!(!app.ws.dirty());
    app.place(Tool::Draw(Kind::Device), pt(2, 2), None);
    app.set_text("非公開機器名".into());
    let (local, _) = Local::init(dir.path().into()).unwrap();
    local.save_settings(&app.prefs).unwrap();
    assert!(
        !std::fs::read_to_string(dir.path().join("view.json"))
            .unwrap()
            .contains("非公開")
    );
    let (_, prefs) = Local::init(dir.path().into()).unwrap();
    let mut app = App {
        prefs,
        ..Default::default()
    };
    let ctx = Context::default();
    install(&ctx);
    click_label(&mut app, &ctx, "★", |p| {
        p.x < 300. && p.y > 95. && p.y < 147.
    });
    assert_eq!(app.lib.parts, Parts::Favorites);
    click_label(&mut app, &ctx, "スイッチ", |p| p.x < 300.);
    assert!(
        matches!(app.tool,Tool::Part(id) if app.catalog.all.get(id).unwrap().name()=="スイッチ")
    );
    click_label(&mut app, &ctx, "★", |p| {
        p.x < 300. && p.y > 95. && p.y < 147.
    });
    assert_eq!(app.lib.parts, Parts::All);
    assert!(
        !std::fs::read_to_string(dir.path().join("view.json"))
            .unwrap()
            .contains("recent")
    );
    assert!(!app.ws.dirty());
}

#[test]
fn from_blank_through_port_dialog_drag_and_file_round_trip() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    click_label(&mut app, &ctx, "物理構成図", |p| p.y < 54.);
    for x in [2, 31] {
        click_label(&mut app, &ctx, "スイッチ", |p| p.x < 265.);
        assert!(matches!(app.tool, Tool::Part(_)));
        let pos = app.view.map.unwrap().point(pt(x, 4));
        click(&mut app, &ctx, pos);
        let count = app.sheet().shapes.last().unwrap().ports.len();
        click_label(&mut app, &ctx, "ポートを追加", |p| p.x > 1100.);
        assert!(matches!(app.dialog, Some(Dialog::Ports(..))));
        click_label(&mut app, &ctx, "追加", |p| p.x < 1100.);
        assert!(app.dialog.is_none());
        assert_eq!(app.sheet().shapes.last().unwrap().ports.len(), count + 4);
    }
    click_label(&mut app, &ctx, "線を引く", |p| p.x < 265. && p.y > 95.);
    for _ in 0..4 {
        draw_ui(&mut app, &ctx, vec![]);
    }
    let map = app.view.map.unwrap();
    let target = |s: &Shape| map.point(s.port_layout()[1].point);
    let p = target(&app.sheet().shapes[0]);
    let q = target(&app.sheet().shapes[1]);
    draw_ui(
        &mut app,
        &ctx,
        vec![eg::Event::PointerMoved(p), pointer(p, true)],
    );
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(q)]);
    draw_ui(&mut app, &ctx, vec![pointer(q, false)]);
    assert_eq!(app.sheet().links.len(), 1);
    let link = &app.sheet().links[0];
    assert!(
        matches!(link.start, Endpoint::Port { .. }) && matches!(link.end, Endpoint::Port { .. })
    );
    assert!(!link.route.unresolved);
    let before = app.edit().snapshot();
    app.history(false);
    assert_eq!(app.sheet().links.len(), 0);
    app.history(true);
    assert_eq!(app.edit().snapshot(), before);
    let dir = tempdir().unwrap();
    let file = dir.path().join("接続.ncad");
    app.ws.save_as(&file, None).unwrap();
    app.request(Next::Blank);
    assert!(app.sheet().empty());
    app.request(Next::Open(file));
    assert_eq!(app.edit().snapshot(), before);
    assert!(!app.ws.read_only());
    let output = dir.path().join("接続.xlsx");
    export::write(&output, app.edit().doc(), 0).unwrap();
    assert!(std::fs::metadata(&output).unwrap().len() > 1024);
}

fn pressed(key: eg::Key, modifiers: eg::Modifiers) -> eg::Event {
    eg::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

#[test]
fn enter_during_preedit_does_not_commit_and_save_finishes_confirmed_text() {
    use eg::{Event::Ime, ImeEvent::*, Key, Modifiers};
    let dir = tempdir().unwrap();
    let file = dir.path().join("文字.ncad");
    let mut app = App::default();
    app.ws.save_as(&file, None).unwrap();
    let ctx = Context::default();
    install(&ctx);
    draw_ui(&mut app, &ctx, vec![]);
    draw_ui(
        &mut app,
        &ctx,
        vec![Ime(Enabled), Ime(Preedit("はいせん".into()))],
    );
    draw_ui(&mut app, &ctx, vec![pressed(Key::Enter, Modifiers::NONE)]);
    assert!(app.sheet().cells.is_empty());
    assert!(app.view.inline.is_some());
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Ime(Preedit(String::new())),
            Ime(Commit("配線".into())),
            Ime(Disabled),
        ],
    );
    draw_ui(&mut app, &ctx, vec![pressed(Key::S, Modifiers::COMMAND)]);
    assert!(app.view.inline.is_none());
    assert!(!app.ws.dirty());
    assert_eq!(
        storage::read(&file).unwrap().0.sheets[0].cells[0].text,
        "配線"
    );
}

#[test]
fn lines_and_arrows_keep_the_drag_direction_even_on_a_single_axis() {
    let mut app = App::default();
    let a = pt(9, 9);
    for (dx, dy) in [
        (5, 0),
        (-7, 0),
        (0, 6),
        (0, -2),
        (-4, -2),
        (4, -1),
        (-3, 2),
        (3, 3),
    ] {
        let b = a.shifted(pt(dx, dy));
        app.place(Tool::Draw(Kind::Arrow), a, Some(b));
        let scene = app.scene();
        let part = &scene.items.last().unwrap().parts[0];
        let render::Geometry::Line { a: from, b: to } = part.geom else {
            panic!("missing arrow")
        };
        assert_eq!(part.style.markers(false)[1].kind, MarkerKind::Arrow);
        assert_eq!(from, (a.x as f32 * 24., a.y as f32 * 24.));
        assert_eq!(to, (b.x as f32 * 24., b.y as f32 * 24.));
    }
    let bytes = storage::encode(app.edit().doc()).unwrap();
    let doc = storage::decode(&bytes).unwrap();
    assert_eq!(*app.edit().doc(), doc);
}
#[test]
fn icon_picker_covers_all_bundled_equipment_without_duplicates() {
    let catalog = Catalog::default();
    let mut keys = std::collections::HashSet::new();
    for (_, part) in catalog.icons(ProductFilter::All, "") {
        let key = part.drawing.shapes[0].icon.as_str();
        assert!(
            !part.name().is_empty() && keys.insert(key),
            "duplicate or unnamed {key}"
        );
    }
    for part in &catalog.all.parts {
        for shape in &part.drawing.shapes {
            assert!(
                shape.icon.is_empty() || keys.contains(shape.icon.as_str()),
                "{} in {}",
                shape.icon,
                part.name()
            );
        }
    }
}

#[test]
fn selected_arrow_can_be_reversed_and_redrawn_from_either_end() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    app.place(Tool::Draw(Kind::Arrow), pt(9, 9), Some(pt(4, 9)));
    for (start, end, expected) in [
        (pt(4, 9), pt(14, 9), (pt(9, 9), pt(14, 9))),
        (pt(9, 9), pt(14, 12), (pt(14, 12), pt(14, 9))),
    ] {
        draw_ui(&mut app, &ctx, vec![]);
        draw_ui(&mut app, &ctx, vec![]);
        let map = app.view.map.unwrap();
        let (p, q) = (map.point(start), map.point(end));
        draw_ui(
            &mut app,
            &ctx,
            vec![eg::Event::PointerMoved(p), pointer(p, true)],
        );
        draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(q)]);
        draw_ui(&mut app, &ctx, vec![pointer(q, false)]);
        assert!(app.sheet().links.is_empty());
        assert_eq!(app.sheet().shapes[0].line_points(), expected);
    }
    app.history(false);
    assert_eq!(app.sheet().shapes[0].line_points(), (pt(9, 9), pt(14, 9)));
}

#[test]
fn cell_font_family_and_weight_reach_the_layout_engine() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    let mut seen = std::collections::HashSet::new();
    for family in [
        render::FONT,
        "Meiryo",
        "MS Gothic",
        "Yu Mincho",
        "Arial",
        "Calibri",
        "Consolas",
    ] {
        for bold in [false, true] {
            let style = Style {
                font: Some(family.into()),
                bold: Some(bold),
                ..Default::default()
            };
            app.set_text("試験 H02".into());
            app.repeat(Repeatable::Format(style));
            let out = draw_ui(&mut app, &ctx, vec![]);
            let font = out
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    eg::Shape::Text(t)
                        if t.galley.text() == "試験 H02"
                            && app
                                .view
                                .map
                                .unwrap()
                                .zone
                                .contains(t.pos + t.galley.size() * 0.5) =>
                    {
                        Some(t.galley.job.sections[0].format.font_id.family.clone())
                    }
                    _ => None,
                })
                .expect("painted cell");
            assert!(
                seen.insert(font),
                "font or weight discarded: {family} {bold}"
            );
        }
    }
}

#[test]
fn ctrl_arrows_follow_content_then_sheet_edges_without_filling_empty_rows() {
    let mut app = App::default();
    for x in [1, 2, 3, 7, 8] {
        app.exec(Command::SetCell {
            at: pt(x, 1),
            text: x.to_string(),
        });
    }
    app.cell(pt(0, 1), false);
    for x in [1, 3, 7, 8, COLS - 1] {
        app.navigate(pt(1, 0), false, true);
        assert_eq!(app.cursor, pt(x, 1));
    }
    app.navigate(pt(-1, 0), true, true);
    assert_eq!(app.selection.range(), Some(rect(8, 1, COLS - 8, 1)));
    app.navigate(pt(0, 1), false, true);
    assert_eq!(app.cursor, pt(8, ROWS - 1));
    app.navigate(pt(0, -1), false, true);
    assert_eq!(app.cursor, pt(8, 1));
    app.navigate(pt(0, -1), false, true);
    assert_eq!(app.cursor, pt(8, 0));
    assert_eq!(app.sheet().cells.len(), 5);
    app.exec(Command::Merge {
        range: rect(11, 1, 4, 3),
        confirm: false,
    });
    app.cell(pt(11, 1), false);
    app.set_text("結合".into());
    app.cell(pt(2, 2), false);
    app.navigate(pt(1, 0), false, true);
    assert_eq!(app.selection.range(), Some(rect(11, 1, 4, 3)));
}

#[test]
fn near_the_last_row_fractional_zoom_keeps_exact_grid_pitch_and_hit_testing() {
    use canvas::Map;
    let at = pt(COLS - 77, ROWS - 97);
    let zone = eg::Rect::from_min_size(pos2(197., 117.), vec2(740., 555.));
    for zoom in [0.35, 0.57, 1.17, 2.65, 3.] {
        let map = Map::new(zone, vec2(at.x as f32, at.y as f32) * 24., zoom);
        for i in 1..8 {
            let cell = at.shifted(pt(i, i));
            let expected = zone.min + Vec2::splat(24. * i as f32 * zoom);
            assert!(
                map.point(cell).distance(expected) < 0.001,
                "zoom {zoom} at {cell:?}"
            );
            assert_eq!(
                map.cell(expected - Vec2::splat(0.25)),
                cell.shifted(pt(-1, -1))
            );
            assert_eq!(map.cell(expected + Vec2::splat(0.25)), cell);
            assert_eq!(map.snap(expected), cell);
        }
    }
}

#[test]
fn fill_handle_repeats_complete_blocks_with_their_contents_atomically() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    app.cell(pt(1, 1), false);
    app.set_text("管理区画01".into());
    assert!(app.exec(Command::AddShape {
        shape: Shape::new(Kind::Rectangle, "機器01", rect(3, 2, 2, 2))
    }));
    app.cell(pt(4, 3), true);
    let original = app.edit().snapshot();
    for target in [pt(5, 10), pt(13, 4)] {
        draw_ui(&mut app, &ctx, vec![]);
        draw_ui(&mut app, &ctx, vec![]);
        let map = app.view.map.unwrap();
        let (p, q) = (map.point(pt(5, 4)), map.point(target));
        draw_ui(
            &mut app,
            &ctx,
            vec![eg::Event::PointerMoved(p), pointer(p, true)],
        );
        draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(q)]);
        assert_eq!(app.edit().snapshot(), original);
        draw_ui(&mut app, &ctx, vec![pointer(q, false)]);
        let s = app.sheet();
        assert_eq!((s.cells.len(), s.shapes.len()), (3, 3));
        assert_eq!(
            s.cell(pt(target.x - 4, target.y - 3)).unwrap().text,
            "管理区画01"
        );
        assert_ne!(s.shapes[0].id, s.shapes[2].id);
        assert_eq!(s.shapes[2].name, "機器01");
        app.history(false);
        assert_eq!(app.edit().snapshot(), original);
        app.cell(pt(1, 1), false);
        app.cell(pt(4, 3), true);
    }
}

#[test]
fn adding_legend_items_again_keeps_the_edited_description_without_duplicates() {
    let mut app = App::default();
    app.proceed(Next::Sample);
    let legend = app
        .sheet()
        .shapes
        .iter()
        .find(|s| s.kind == Kind::Legend)
        .unwrap()
        .clone();
    let mut edit = legend.clone();
    let entry = &mut edit.entries[0];
    entry.description = "上位接続".into();
    entry.hide_details = true;
    let id = app
        .sheet()
        .links
        .iter()
        .find(|l| l.preset == entry.preset)
        .unwrap()
        .id;
    assert!(app.exec(Command::UpdateShape {
        shape: edit.clone()
    }));
    app.objects(vec![id], None);
    app.legend_dialog(Some(legend.id), true);
    let Some(Dialog::Legend(draft)) = app.dialog else {
        panic!("missing editor")
    };
    let entries = draft.entries();
    assert_eq!(entries.len(), edit.entries.len());
    assert_eq!(entries[0], edit.entries[0]);
}

#[test]
fn changing_tools_or_sheets_preserves_the_text_in_the_original_cell() {
    let mut app = App::default();
    app.begin_text(Some("確定".into()));
    app.use_tool(Tool::Draw(Kind::Device));
    assert!(app.view.inline.is_none());
    assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().text, "確定");
    app.use_tool(Tool::Select);
    app.cell(pt(1, 2), false);
    app.begin_text(Some("構成図".into()));
    app.add_sheet();
    assert!(app.view.inline.is_none());
    assert_eq!(
        app.edit().doc().sheets[0].cell(pt(1, 2)).unwrap().text,
        "構成図"
    );
    assert!(app.sheet().cells.is_empty());
    app.begin_text(Some("元に戻す".into()));
    app.history(false);
    assert!(app.sheet().cells.is_empty());
    assert_eq!(app.index(), 1);
    app.history(true);
    assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().text, "元に戻す");
}

#[test]
fn invalid_or_composing_text_stays_editable_when_switching_context() {
    let mut app = App::default();
    app.add_sheet();
    let id = app.edit().doc().sheets[0].id;
    app.begin_text(Some("へんしゅう".into()));
    app.view.inline.as_mut().unwrap().composing = true;
    assert!(!app.exec(Command::SelectSheet { id }));
    assert_ne!(app.sheet().id, id);
    assert_eq!(app.view.inline.as_ref().unwrap().text, "へんしゅう");
    app.cancel();
    app.begin_text(Some("a".repeat(32768)));
    app.use_tool(Tool::Draw(Kind::Device));
    assert_eq!(app.tool, Tool::Select);
    app.history(false);
    assert_ne!(app.sheet().id, id);
    assert_eq!(app.view.inline.as_ref().unwrap().text.len(), 32768);
    assert!(app.sheet().cells.is_empty());
}

fn enter_property_text(app: &mut App, ctx: &Context, value: &str) {
    install(ctx);
    draw_ui(app, ctx, vec![pressed(eg::Key::Num1, eg::Modifiers::CTRL)]);
    let title = label_position(app, ctx, "セルの内容", |pos| pos.x > 1100.);
    click(app, ctx, title + vec2(0., 26.));
    assert!(ctx.wants_keyboard_input());
    draw_ui(app, ctx, vec![eg::Event::Text(value.into())]);
    assert!(app.view.inline.is_none());
}

fn edit_device_name(host_selected: bool, text: &str) -> (App, Context, Id, Id) {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    let mut host = Shape::new(Kind::Device, "Host-01", rect(3, 3, 20, 17));
    host.container = true;
    let mut nic = Shape::new(Kind::Device, "NIC-01", rect(4, 8, 8, 3));
    nic.parent = Some(host.id);
    let (parent, child) = (host.id, nic.id);
    assert!(app.batch(vec![
        Command::AddShape { shape: host },
        Command::AddShape { shape: nic },
    ]));
    app.objects(vec![if host_selected { parent } else { child }], None);
    let name = label_position(&mut app, &ctx, "名前", |p| p.x > 1100.);
    click(&mut app, &ctx, name + vec2(0., 26.));
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::A, eg::Modifiers::COMMAND)],
    );
    draw_ui(&mut app, &ctx, vec![eg::Event::Text(text.into())]);
    assert!(ctx.wants_keyboard_input());
    (app, ctx, parent, child)
}

#[test]
fn inspector_parent_navigation_commits_the_name_to_the_child() {
    let (mut app, ctx, host, nic) = edit_device_name(false, "管理 LAN");
    click_label(&mut app, &ctx, "Host-01", |p| p.x > 1100.);
    assert_eq!(app.single(), Some(host));
    assert_eq!(app.sheet().shape(host).unwrap().name, "Host-01");
    assert_eq!(app.sheet().shape(nic).unwrap().name, "管理 LAN");
}

#[test]
fn inspector_header_change_preserves_the_pending_name() {
    let (mut app, ctx, host, _) = edit_device_name(true, "監視");
    click_label(&mut app, &ctx, "見出しの上", |p| p.x > 1100.);
    let s = app.sheet().shape(host).unwrap();
    assert_eq!(s.name, "監視");
    assert!(s.heading_bottom);
}

#[test]
fn inspector_does_not_leave_a_child_with_an_invalid_name() {
    let (mut app, ctx, host, nic) = edit_device_name(false, &"x".repeat(32768));
    click_label(&mut app, &ctx, "Host-01", |p| p.x > 1100.);
    assert_eq!(app.single(), Some(nic));
    assert_eq!(app.sheet().shape(host).unwrap().name, "Host-01");
    assert!(ctx.wants_keyboard_input());
}

#[test]
fn inspector_changes_path_without_undoing_a_wire_name_edit() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    app.switch_mode(&ctx, Mode::Logical);
    app.connect(
        Endpoint::free(3, 2),
        Endpoint::free(9, 1),
        PathMode::Orthogonal,
    );
    let label = label_position(&mut app, &ctx, "配線名", |p| p.x > 1100.);
    click(&mut app, &ctx, label + vec2(67., 0.));
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("100".into())]);
    click_label(&mut app, &ctx, "直線", |p| p.x > 1100.);
    let wire = &app.sheet().links[0];
    assert_eq!(wire.name, "100");
    assert_eq!(wire.mode, PathMode::Straight);
    assert_eq!(wire.route.points, [pt(3, 2), pt(9, 1)]);
}

fn close_window(app: &mut App, ctx: &Context) {
    let mut input = eg::RawInput {
        screen_rect: Some(eg::Rect::from_min_size(Pos2::ZERO, vec2(1450., 900.))),
        ..Default::default()
    };
    input
        .viewports
        .get_mut(&eg::ViewportId::ROOT)
        .unwrap()
        .events
        .push(eg::ViewportEvent::Close);
    let _ = ctx.run(input, |ctx| app.show(ctx));
}

#[test]
fn close_with_focused_property_draft_offers_to_save_the_change() {
    let mut app = App::default();
    let ctx = Context::default();
    enter_property_text(&mut app, &ctx, "編集中のセル");
    assert!(!app.ws.dirty());
    close_window(&mut app, &ctx);
    assert!(!app.quitting);
    assert!(matches!(app.dialog, Some(Dialog::Unsaved(Next::Quit))));
    assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().text, "編集中のセル");
}

#[test]
fn keyboard_save_commits_property_draft_to_the_file() {
    let mut app = App::default();
    let dir = tempdir().unwrap();
    let file = dir.path().join("テスト.ncad");
    app.ws.save_as(&file, None).unwrap();
    let ctx = Context::default();
    enter_property_text(&mut app, &ctx, "接続先ポート");
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::S, eg::Modifiers::COMMAND)],
    );
    assert!(!app.ws.dirty());
    assert_eq!(
        storage::read(&file).unwrap().0.sheets[0]
            .cell(pt(0, 0))
            .unwrap()
            .text,
        "接続先ポート"
    );
}

#[test]
fn property_buttons_save_once_and_prompt_before_replacing_the_drawing() {
    let mut app = App::default();
    let dir = tempdir().unwrap();
    let file = dir.path().join("図面.ncad");
    app.ws.save_as(&file, None).unwrap();
    let ctx = Context::default();
    enter_property_text(&mut app, &ctx, "上流回線");
    file_action(&mut app, &ctx, "保存");
    assert!(!app.ws.dirty());
    assert_eq!(
        storage::read(&file).unwrap().0.sheets[0]
            .cell(pt(0, 0))
            .unwrap()
            .text,
        "上流回線"
    );

    app.cell(pt(0, 1), false);
    enter_property_text(&mut app, &ctx, "下流回線");
    click_label(&mut app, &ctx, "ファイル", |p| p.y < 52.);
    let pos = label_position(&mut app, &ctx, "新規", |p| p.y > 42.);
    draw_ui(
        &mut app,
        &ctx,
        vec![
            eg::Event::PointerMoved(pos),
            pointer(pos, true),
            pointer(pos, false),
        ],
    );
    assert!(matches!(app.dialog, Some(Dialog::Unsaved(Next::Blank))));
    assert_eq!(app.sheet().cell(pt(0, 1)).unwrap().text, "下流回線");
}

#[test]
fn property_buttons_keep_the_old_sheet_until_the_draft_is_valid() {
    let mut app = App::default();
    app.add_sheet();
    app.sheet_step(-1);
    let ctx = Context::default();
    enter_property_text(&mut app, &ctx, &"x".repeat(32768));
    click_label(&mut app, &ctx, "Sheet2", |p| p.y > 790.);
    assert_eq!(app.index(), 0);
    assert!(ctx.wants_keyboard_input());
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Backspace, eg::Modifiers::NONE)],
    );
    click_label(&mut app, &ctx, "Sheet2", |p| p.y > 790.);
    assert_eq!(app.index(), 1);
    assert_eq!(
        app.edit().doc().sheets[0]
            .cell(pt(0, 0))
            .unwrap()
            .text
            .len(),
        32767
    );
}

#[test]
fn property_buttons_do_not_discard_ime_preedit() {
    use eg::{Event::Ime, ImeEvent::*};
    let mut app = App::default();
    let ctx = Context::default();
    enter_property_text(&mut app, &ctx, "");
    draw_ui(
        &mut app,
        &ctx,
        vec![Ime(Enabled), Ime(Preedit("かいせん".into()))],
    );
    file_action(&mut app, &ctx, "新規");
    assert!(ctx.wants_keyboard_input() && app.dialog.is_none() && !app.ws.dirty());
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Ime(Preedit(String::new())),
            Ime(Commit("回線".into())),
            Ime(Disabled),
        ],
    );
    click_label(&mut app, &ctx, "＋", |p| p.y > 790. && p.x < 100.);
    assert_eq!(app.index(), 1);
    assert_eq!(
        app.edit().doc().sheets[0].cell(pt(0, 0)).unwrap().text,
        "回線"
    );
}

#[test]
fn opening_the_examples_menu_cannot_hide_a_draft_from_file_actions() {
    for action in ["新規", "保存", "閉じる", "自動復旧データ…", "別セル"] {
        let mut app = App::default();
        let ctx = Context::default();
        let dir = tempdir().unwrap();
        let file = dir.path().join("編集中.ncad");
        if action == "自動復旧データ…" {
            let mut recovery = storage::Recovery::create(dir.path()).unwrap();
            recovery.write(&Document::default()).unwrap();
            drop(recovery);
            (app.local, app.prefs) = Local::init(dir.path().to_owned()).unwrap();
        }
        app.ws.save_as(&file, None).unwrap();
        enter_property_text(&mut app, &ctx, "本社");
        open_options(&mut app, &ctx);
        label_position(&mut app, &ctx, "作例を見る", |_| true);
        assert!(!app.ws.dirty());
        if action == "閉じる" {
            close_window(&mut app, &ctx);
        } else if action == "別セル" {
            let pos = app.view.map.unwrap().point(pt(11, 12));
            click(&mut app, &ctx, pos);
            assert_eq!(app.cursor, pt(0, 0));
            file_action(&mut app, &ctx, "保存");
        } else if action == "自動復旧データ…" {
            click_label(&mut app, &ctx, action, |p| p.y > 33.);
            assert!(matches!(app.dialog, Some(Dialog::Recovery)));
            click_label(&mut app, &ctx, "開く", |p| p.y > 200.);
            assert!(matches!(
                app.dialog,
                Some(Dialog::Unsaved(Next::Recover(_)))
            ));
        } else {
            file_action(&mut app, &ctx, action);
        }
        assert!(!app.quitting);
        assert_eq!(
            app.sheet()
                .cell(pt(0, 0))
                .unwrap_or_else(|| panic!("missing draft for {action}"))
                .text,
            "本社"
        );
        if matches!(action, "保存" | "別セル") {
            assert_eq!(
                storage::read(&file).unwrap().0.sheets[0]
                    .cell(pt(0, 0))
                    .unwrap()
                    .text,
                "本社"
            );
        } else {
            assert!(matches!(app.dialog, Some(Dialog::Unsaved(_))));
        }
    }
}

#[test]
fn a_save_click_keeps_the_complete_ime_commit_in_either_editor() {
    use eg::{Event, ImeEvent::*};
    for inline in [false, true] {
        for order in 0..=4 {
            let mut app = App::default();
            let ctx = Context::default();
            let dir = tempdir().unwrap();
            let file = dir.path().join("拠点.ncad");
            app.ws.save_as(&file, None).unwrap();
            if inline {
                install(&ctx);
                draw_ui(&mut app, &ctx, vec![]);
                app.begin_text(Some("支店".into()));
                draw_ui(&mut app, &ctx, vec![]);
            } else {
                enter_property_text(&mut app, &ctx, "支店");
            }
            let save = label_position(&mut app, &ctx, "ファイル", |p| p.y < 52.);
            if order != 0 {
                draw_ui(
                    &mut app,
                    &ctx,
                    vec![
                        Event::Ime(Enabled),
                        Event::Ime(Preedit("とうきょう".into())),
                    ],
                );
            }
            let (down, up) = (pointer(save, true), pointer(save, false));
            let clear = Event::Ime(Preedit(String::new()));
            let commit = Event::Ime(Commit("東京".into()));
            let end = Event::Ime(Disabled);
            let mut events = vec![Event::PointerMoved(save)];
            events.extend(match order {
                0 => vec![Event::Paste("東京".into()), down, up],
                1 => vec![clear, commit, end, down, up],
                2 => vec![down, clear, commit, end, up],
                3 => vec![clear, down, commit, end, up],
                _ => vec![down, up, clear, commit, end],
            });
            draw_ui(&mut app, &ctx, events);
            click_label(&mut app, &ctx, "保存", |p| p.y > 42.);
            let doc = storage::read(&file).unwrap().0;
            assert_eq!(
                doc.sheets[0].cell(pt(0, 0)).unwrap().text,
                "支店東京",
                "inline={inline} order={order}"
            );
            assert!(!app.ws.dirty());
        }
    }
}

#[test]
fn switching_from_the_inspector_to_search_does_not_paste_twice() {
    let mut app = App::default();
    let ctx = Context::default();
    app.search_panel(false);
    enter_property_text(&mut app, &ctx, "拠点");
    let pos = label_position(&mut app, &ctx, "シート内を検索", |p| p.x < 270.);
    draw_ui(
        &mut app,
        &ctx,
        vec![
            eg::Event::Paste("東京".into()),
            eg::Event::PointerMoved(pos),
            pointer(pos, true),
            pointer(pos, false),
            eg::Event::Text("回線".into()),
        ],
    );
    assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().text, "拠点東京");
    assert_eq!(app.lib.find, "回線");
}

#[test]
fn clicking_again_in_one_field_keeps_text_on_both_sides_of_the_click() {
    let mut app = App::default();
    let ctx = Context::default();
    enter_property_text(&mut app, &ctx, "A");
    let pos = label_position(&mut app, &ctx, "セルの内容", |p| p.x > 1100.) + vec2(60., 26.);
    // Let the original focus click fall outside the double-click interval.
    for _ in 0..40 {
        draw_ui(&mut app, &ctx, vec![]);
    }
    draw_ui(
        &mut app,
        &ctx,
        vec![
            eg::Event::Text("B".into()),
            eg::Event::PointerMoved(pos),
            pointer(pos, true),
            pointer(pos, false),
            eg::Event::Text("C".into()),
        ],
    );
    file_action(&mut app, &ctx, "新規");
    assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().text, "ABC");
}

#[test]
fn save_in_the_same_frame_keeps_the_last_inline_character() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    let dir = tempdir().unwrap();
    let file = dir.path().join("入力中.ncad");
    app.ws.save_as(&file, None).unwrap();
    draw_ui(&mut app, &ctx, vec![]);
    let save = label_position(&mut app, &ctx, "ファイル", |p| p.y < 52.);
    app.begin_text(Some("本".into()));
    draw_ui(&mut app, &ctx, vec![]);
    draw_ui(
        &mut app,
        &ctx,
        vec![
            eg::Event::Text("社".into()),
            eg::Event::PointerMoved(save),
            pointer(save, true),
            pointer(save, false),
        ],
    );
    click_label(&mut app, &ctx, "保存", |p| p.y > 42.);
    let doc = storage::read(&file).unwrap().0;
    assert_eq!(doc.sheets[0].cell(pt(0, 0)).unwrap().text, "本社");
    assert!(!app.ws.dirty());
}

#[test]
fn picking_a_search_result_commits_the_previous_inspector_target() {
    let mut app = App::default();
    let ctx = Context::default();
    let dir = tempdir().unwrap();
    let file = dir.path().join("検索.ncad");
    let mut link = Link::new(Endpoint::free(10, 8), Endpoint::free(20, 8));
    link.name = "Link-99".into();
    let id = link.id;
    assert!(app.exec(Command::AddLink { link }));
    app.cell(pt(0, 0), false);
    app.ws.save_as(&file, None).unwrap();
    app.search_panel(false);
    enter_property_text(&mut app, &ctx, "本社");
    click_label(&mut app, &ctx, "Link-99", |p| p.x < 270.);
    assert_eq!(app.single(), Some(id));
    file_action(&mut app, &ctx, "保存");
    let doc = storage::read(&file).unwrap().0;
    assert_eq!(doc.sheets[0].cell(pt(0, 0)).unwrap().text, "本社");
    assert_eq!(doc.sheets[0].links[0].name, "Link-99");
}

#[test]
fn canvas_selection_waits_for_an_invalid_or_composing_field() {
    use eg::{Event::Ime, ImeEvent::*};
    for ime in [true, false] {
        let mut app = App::default();
        let ctx = Context::default();
        if ime {
            enter_property_text(&mut app, &ctx, "拠点");
            draw_ui(
                &mut app,
                &ctx,
                vec![Ime(Enabled), Ime(Preedit("とうきょう".into()))],
            );
        } else {
            enter_property_text(&mut app, &ctx, &"A".repeat(32768));
        }
        let cell = app.view.map.unwrap().point(pt(11, 12));
        click(&mut app, &ctx, cell);
        assert_eq!(app.cursor, pt(0, 0));
        assert!(ctx.wants_keyboard_input());
        assert!(!app.ws.dirty());
        if ime {
            draw_ui(
                &mut app,
                &ctx,
                vec![Ime(Commit("東京".into())), Ime(Disabled)],
            );
        } else {
            draw_ui(
                &mut app,
                &ctx,
                vec![pressed(eg::Key::Backspace, eg::Modifiers::NONE)],
            );
        }
        click(&mut app, &ctx, cell);
        assert_eq!(app.cursor, pt(11, 12));
        let text = &app.sheet().cell(pt(0, 0)).unwrap().text;
        if ime {
            assert_eq!(text, "拠点東京");
        } else {
            assert_eq!(text.len(), 32767);
        }
    }
}

#[test]
fn hiding_drawings_commits_the_selected_wires_properties() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    app.prefs.mode = Mode::Logical;
    app.connect(
        Endpoint::free(3, 3),
        Endpoint::free(13, 3),
        PathMode::Orthogonal,
    );
    let pos = label_position(&mut app, &ctx, "配線名", |p| p.x > 1100.);
    click(&mut app, &ctx, pos + vec2(67., 0.));
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("123".into())]);
    click_label(&mut app, &ctx, "図形 0   配線 1", |p| p.y > 820.);
    assert!(app.view.hide_drawings);
    assert_eq!(app.sheet().links[0].name, "123");
}

#[test]
fn sheet_context_menu_never_copies_a_stale_cell_or_drops_a_draft() {
    use eg::{Event::Ime, ImeEvent::*};
    for ime in [false, true] {
        let mut app = App::default();
        let ctx = Context::default();
        if ime {
            enter_property_text(&mut app, &ctx, "本社");
            draw_ui(
                &mut app,
                &ctx,
                vec![Ime(Enabled), Ime(Preedit("かいせん".into()))],
            );
        } else {
            enter_property_text(&mut app, &ctx, &"x".repeat(32768));
        }
        let duplicate = |app: &mut App| {
            let pos = label_position(app, &ctx, "Sheet1", |p| p.y > 790.);
            for pressed in [true, false] {
                draw_ui(
                    app,
                    &ctx,
                    vec![
                        eg::Event::PointerMoved(pos),
                        eg::Event::PointerButton {
                            pos,
                            button: eg::PointerButton::Secondary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
            click_label(app, &ctx, "複製", |p| p.y > 630.);
        };
        duplicate(&mut app);
        assert_eq!(app.edit().doc().sheets.len(), 1);
        assert!(ctx.wants_keyboard_input());
        let value = if ime {
            draw_ui(
                &mut app,
                &ctx,
                vec![Ime(Commit("回線".into())), Ime(Disabled)],
            );
            "本社回線".to_string()
        } else {
            draw_ui(
                &mut app,
                &ctx,
                vec![pressed(eg::Key::Backspace, eg::Modifiers::NONE)],
            );
            "x".repeat(32767)
        };
        duplicate(&mut app);
        assert_eq!(app.edit().doc().sheets.len(), 2);
        for sheet in &app.edit().doc().sheets {
            assert_eq!(sheet.cell(pt(0, 0)).unwrap().text, value);
        }
    }
}

#[test]
fn preedit_in_a_property_blocks_close_until_commit_and_drop_offers_to_save() {
    use eg::{Event::Ime, ImeEvent::*};
    let mut app = App::default();
    let ctx = Context::default();
    enter_property_text(&mut app, &ctx, "");
    draw_ui(
        &mut app,
        &ctx,
        vec![Ime(Enabled), Ime(Preedit("かいせん".into()))],
    );
    close_window(&mut app, &ctx);
    assert!(!app.quitting && app.dialog.is_none() && !app.ws.dirty());
    assert!(ctx.wants_keyboard_input());
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Ime(Preedit(String::new())),
            Ime(Commit("回線".into())),
            Ime(Disabled),
        ],
    );
    let dir = tempdir().unwrap();
    let path = dir.path().join("次の図面.ncad");
    let mut ws = Workspace::default();
    ws.save_as(&path, None).unwrap();
    drop(ws);
    let input = eg::RawInput {
        screen_rect: Some(eg::Rect::from_min_size(Pos2::ZERO, vec2(1450., 900.))),
        dropped_files: vec![eg::DroppedFile {
            path: Some(path),
            ..Default::default()
        }],
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| app.show(ctx));
    assert!(matches!(app.dialog, Some(Dialog::Unsaved(Next::Open(_)))));
    assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().text, "回線");
}

#[test]
fn invalid_property_input_cannot_close_a_clean_document() {
    let mut app = App::default();
    let ctx = Context::default();
    enter_property_text(&mut app, &ctx, &"A".repeat(32768));
    close_window(&mut app, &ctx);
    assert!(!app.quitting && app.dialog.is_none() && !app.ws.dirty());
    assert!(app.notice.as_ref().is_some_and(|n| n.error));
    assert!(ctx.wants_keyboard_input());
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Backspace, eg::Modifiers::NONE)],
    );
    close_window(&mut app, &ctx);
    assert!(matches!(app.dialog, Some(Dialog::Unsaved(Next::Quit))));
    assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().text.len(), 32767);
}

#[test]
fn selected_port_and_device_use_the_cell_edge_without_round_connection_markers() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    app.place(Tool::Draw(Kind::Device), pt(3, 4), None);
    let id = app.single().unwrap();
    assert!(app.exec(Command::AddPorts {
        shape: id,
        side: Side::Bottom,
        prefix: "GE".into(),
        start: "01".into(),
        count: 4
    }));
    let port = app.sheet().shape(id).unwrap().port_layout()[1];
    app.objects(vec![id], Some(port.id));
    draw_ui(&mut app, &ctx, vec![]);
    let output = draw_ui(&mut app, &ctx, vec![]);
    let map = app.view.map.unwrap();
    let pos = map.point(port.point);
    assert!(
        !output
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, eg::Shape::Circle(c) if c.center.distance(pos)<2.))
    );
    let scene = app.scene();
    assert_eq!(
        map.hit(app.sheet(), &scene, &[id], pos),
        canvas::Hit::Port(id, port.id)
    );
}

#[test]
fn selected_wire_highlight_does_not_cross_over_text() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    app.connect(
        Endpoint::Free { at: pt(3, 4) },
        Endpoint::Free { at: pt(17, 4) },
        PathMode::Orthogonal,
    );
    app.set_text("認証系の回線".into());
    draw_ui(&mut app, &ctx, vec![]);
    let output = draw_ui(&mut app, &ctx, vec![]);
    let map = app.view.map.unwrap();
    let halo=output.shapes.iter().position(|s|matches!(&s.shape, eg::Shape::LineSegment{points,stroke} if stroke.width==6. && points[0].distance(map.point(pt(3,4))) < 2.)).unwrap();
    let label=output.shapes.iter().position(|s|matches!(&s.shape, eg::Shape::Text(t) if t.galley.text()=="認証系の回線" && map.zone.contains(t.pos))).unwrap();
    assert!(halo < label);
}
#[test]
fn quit_shortcuts_confirm_focused_changes_and_save_preferences_on_clean_exit() {
    for key in [eg::Key::Q, eg::Key::W, eg::Key::F4] {
        let mut app = App::default();
        let dir = tempdir().unwrap();
        (app.local, app.prefs) = Local::init(dir.path().to_owned()).unwrap();
        app.prefs.mode = Mode::Physical;
        let ctx = Context::default();
        enter_property_text(&mut app, &ctx, "終了確認");
        let quit = || pressed(key, eg::Modifiers::COMMAND);
        draw_ui(&mut app, &ctx, vec![quit()]);
        assert!(!app.quitting);
        assert!(matches!(app.dialog, Some(Dialog::Unsaved(Next::Quit))));
        assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().text, "終了確認");
        app.dialog = None;
        app.history(false);
        assert!(!app.ws.dirty());
        let mut release = quit();
        if let eg::Event::Key { pressed, .. } = &mut release {
            *pressed = false;
        }
        draw_ui(&mut app, &ctx, vec![release]);
        draw_ui(&mut app, &ctx, vec![quit()]);
        assert!(app.quitting);
        assert_eq!(
            Local::init(dir.path().to_owned()).unwrap().1.mode,
            Mode::Physical
        );
    }
}

#[test]
fn system_termination_checkpoints_last_edit_without_writing_the_original() {
    let mut app = App::default();
    let dir = tempdir().unwrap();
    (app.local, app.prefs) = Local::init(dir.path().to_owned()).unwrap();
    app.prefs.mode = Mode::Table;
    let original = dir.path().join("原本.ncad");
    app.ws.save_as(&original, None).unwrap();
    app.begin_text(Some("復旧内容".into()));
    eframe::App::on_exit(&mut app, None);
    drop(app);
    let (local, prefs) = Local::init(dir.path().to_owned()).unwrap();
    assert_eq!(prefs.mode, Mode::Table);
    assert_eq!(local.available.len(), 1);
    assert_eq!(
        storage::read(&local.available[0]).unwrap().0.sheets[0]
            .cell(pt(0, 0))
            .unwrap()
            .text,
        "復旧内容"
    );
    assert!(
        storage::read(&original).unwrap().0.sheets[0]
            .cells
            .is_empty()
    );
}

#[test]
fn intentional_discard_never_leaves_a_recovery_on_exit() {
    let mut app = App::default();
    let dir = tempdir().unwrap();
    (app.local, app.prefs) = Local::init(dir.path().to_owned()).unwrap();
    app.request(Next::Sample);
    app.request(Next::Quit);
    assert!(matches!(app.dialog, Some(Dialog::Unsaved(Next::Quit))));
    app.proceed(Next::Quit);
    eframe::App::on_exit(&mut app, None);
    drop(app);
    assert!(storage::recoverable(dir.path()).unwrap().is_empty());
}
#[test]
fn object_list_focus_reveals_selected_port_on_a_wide_device() {
    let mut app = App::default();
    let s = Shape::new(Kind::Device, "SW", rect(3, 3, 6, 2));
    app.ws
        .editor
        .apply(&[
            Command::AddShape { shape: s.clone() },
            Command::AddPorts {
                shape: s.id,
                side: Side::Top,
                prefix: "GE".into(),
                start: "1".into(),
                count: 48,
            },
        ])
        .unwrap();
    let device = app.sheet().shape(s.id).unwrap();
    let last = device.ports.last().unwrap().id;
    let bounds = device.port_layout().last().unwrap().bounds;
    app.objects(vec![s.id], Some(last));
    app.focus_selection();
    let ctx = Context::default();
    install(&ctx);
    draw_ui(&mut app, &ctx, vec![]);
    let map = app.view.map.unwrap();
    assert!(map.zone.contains_rect(map.rect(bounds.into())));
    assert_eq!(app.port, Some(last));
}

#[test]
fn resaving_a_recovered_copy_never_removes_a_newer_snapshot() {
    let dir = tempdir().unwrap();
    let mut recovery = storage::Recovery::create(dir.path()).unwrap();
    let original = sample::example().unwrap();
    recovery.write(&original).unwrap();
    drop(recovery);
    let mut app = App::default();
    (app.local, app.prefs) = Local::init(dir.path().to_owned()).unwrap();
    let path = app.local.available[0].clone();
    app.request(Next::Recover(path.clone()));
    let prev = storage::revision(&path).unwrap().unwrap();
    let newer = Document::default();
    storage::Lease::acquire(&path)
        .unwrap()
        .save(&newer, Some(&prev))
        .unwrap();
    let copy = dir.path().join("別ファイル.ncad");
    app.ws.save_as(&copy, None).unwrap();
    assert!(app.save(false));
    assert_eq!(storage::read(&copy).unwrap().0, original);
    assert!(path.is_file());
    assert_eq!(storage::read(&path).unwrap().0, newer);
    assert_eq!(app.local.available, [path]);
    assert!(app.notice.as_ref().is_some_and(|notice| notice.error));
}

#[test]
fn recovery_requires_a_different_save_destination() {
    let dir = tempdir().unwrap();
    let mut recovery = storage::Recovery::create(dir.path()).unwrap();
    recovery.write(&Document::default()).unwrap();
    drop(recovery);
    let path = storage::recoverable(dir.path()).unwrap().pop().unwrap();
    let mut ws = Workspace::recovered(&path).unwrap();
    let before = storage::revision(&path).unwrap();
    ws.editor
        .apply(&[Command::SetCell {
            at: pt(1, 1),
            text: "復旧後".into(),
        }])
        .unwrap();
    assert!(ws.save_as(&path, before.as_deref()).is_err());
    assert_eq!(storage::revision(&path).unwrap(), before);
    assert!(ws.dirty());
}

#[test]
fn multiline_vertical_segment_rotates_the_whole_text_block() {
    let mut app = App::default();
    let mut band = Shape::new(Kind::Segment, "管理01\n業務02", rect(2, 2, 3, 8));
    band.vertical = true;
    app.ws
        .editor
        .apply(&[Command::AddShape { shape: band }])
        .unwrap();
    let ctx = Context::default();
    install(&ctx);
    draw_ui(&mut app, &ctx, vec![]);
    let out = draw_ui(&mut app, &ctx, vec![]);
    let center = |expected: &str| {
        out.shapes
            .iter()
            .find_map(|p| {
                if let eg::Shape::Text(t) = &p.shape
                    && t.galley.text() == expected
                    && t.angle < -1.5
                {
                    let center = t.visual_bounding_rect().center();
                    assert!(p.clip_rect.contains(center));
                    return Some(center);
                }
                None
            })
            .unwrap()
    };
    let first = center("管理01");
    let second = center("業務02");
    assert!(first.x + 10. < second.x, "{first:?} {second:?}");
    assert!((first.y - second.y).abs() < 2.);
}

#[test]
fn annotation_lines_do_not_capture_wires_through_their_bounding_box() {
    use canvas::Map;
    for kind in [Kind::Line, Kind::Arrow] {
        let mut edit = Editor::new();
        let sw = Shape::new(Kind::Device, "SW", rect(2, 15, 6, 2));
        let line = Shape::new(kind, "", rect(2, 2, 20, 20));
        let id = sw.id;
        edit.apply(&[
            Command::AddShape { shape: sw },
            Command::AddPorts {
                shape: id,
                side: Side::Bottom,
                prefix: "GE".into(),
                start: "1".into(),
                count: 2,
            },
            Command::AddShape { shape: line },
        ])
        .unwrap();
        let scene = render::render(edit.sheet(), edit.doc());
        let map = Map::new(
            eg::Rect::from_min_size(Pos2::ZERO, vec2(800., 600.)),
            Vec2::ZERO,
            1.,
        );
        let slot = edit.sheet().shape(id).unwrap().port_layout()[0];
        assert_eq!(slot.point, pt(3, 20));
        assert_eq!(
            map.target(edit.sheet(), &scene, map.point(slot.point)),
            Endpoint::Port {
                shape: id,
                port: slot.id
            }
        );
        assert_eq!(
            map.target(edit.sheet(), &scene, map.point(pt(4, 12))),
            Endpoint::free(4, 12)
        );
    }
}

#[test]
fn hiding_a_current_preset_does_not_apply_it_to_new_objects() {
    let mut app = App::default();
    let id = net_fixture::register(&mut app.ws.editor, "業務系");
    app.lib.style = Some(id);
    app.place(Tool::Draw(Kind::Segment), pt(1, 1), None);
    assert_eq!(app.sheet().shapes[0].preset, Some(id));
    app.lib.style = Some(id);
    assert!(app.exec(Command::DeletePreset { id }));
    assert!(app.edit().doc().preset(id).unwrap().hidden);
    assert_eq!(app.lib.style, None);
    app.place(Tool::Draw(Kind::Segment), pt(1, 8), None);
    assert_eq!(app.sheet().shapes[1].preset, None);
    assert_eq!(app.sheet().shapes[0].preset, Some(id));
}
mod catalog_ui;
mod definitions;
mod shortcuts;

mod visual;
