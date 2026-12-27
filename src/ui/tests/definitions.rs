use super::*;

fn drawing(mode: Mode) -> (App, Context) {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    let mut doc = Document::default();
    doc.presets.clear();
    app.ws.editor = Editor::from_document(doc).unwrap();
    app.switch_mode(&ctx, mode);
    draw_ui(&mut app, &ctx, vec![]);
    (app, ctx)
}

fn definition(category: Category, name: &str) -> Preset {
    let mut p = dialogs::network_table::blank(category);
    if category == Category::Physical {
        p.attrs.insert("speed".into(), name.into());
    }
    p.name = name.into();
    p
}

fn left(p: Pos2) -> bool {
    p.x < 300. && p.y > 95.
}
fn right(p: Pos2) -> bool {
    p.x > 1120. && p.y > 95.
}
fn dialog(p: Pos2) -> bool {
    p.x > 310. && p.x < 1140. && p.y > 100.
}

#[test]
fn picking_before_drawing_works_for_both_wire_types_lans_and_breakouts() {
    for (mode, cat, name) in [
        (Mode::Physical, Category::Physical, "5GbE"),
        (Mode::Logical, Category::Network, "開発網"),
    ] {
        let (mut app, ctx) = drawing(mode);
        let p = definition(cat, name);
        let id = p.id;
        assert!(app.exec(Command::AddPreset { preset: p }));
        let before = app.edit().snapshot();
        click_label(&mut app, &ctx, "指定なし", left);
        click_label(&mut app, &ctx, name, left);
        assert_eq!(app.tool, Tool::Select);
        assert_eq!(app.lib.style, Some(id));
        assert_eq!(app.edit().snapshot(), before);
        click_label(&mut app, &ctx, "線を引く", left);
        assert_eq!(app.active_wiring().unwrap().id, id);
        app.connect(
            Endpoint::free(2, 4),
            Endpoint::free(12, 4),
            PathMode::Orthogonal,
        );
        assert_eq!(app.sheet().links[0].preset, Some(id));
        if mode == Mode::Physical {
            click_label(&mut app, &ctx, "分岐配線", left);
            click_label(&mut app, &ctx, "配置へ", dialog);
            assert_eq!(app.tool, Tool::Cable);
            app.place(app.tool, pt(24, 20), None);
            let breakout = &app.sheet().breakouts[0];
            assert_eq!(breakout.preset, Some(id));
            assert!(!breakout.attrs.contains_key("speed"));
        } else {
            click_label(&mut app, &ctx, "LANを描く", left);
            assert_eq!(app.tool, Tool::Draw(Kind::Segment));
            app.place(app.tool, pt(24, 20), None);
            assert_eq!(app.sheet().shapes[0].preset, Some(id));
        }
    }
}

#[test]
fn selecting_or_creating_a_definition_after_start_preserves_the_gesture() {
    let (mut app, ctx) = drawing(Mode::Logical);
    let start = Endpoint::free(4, 7);
    app.select_drawing_tool(Tool::Link(PathMode::Straight));
    app.view.wire = Some(start.clone());
    let before = app.edit().snapshot();
    for cancel in [true, false] {
        click_label(&mut app, &ctx, "指定なし", left);
        click_label(&mut app, &ctx, "＋ 新規定義…", left);
        if cancel {
            click_label(&mut app, &ctx, "キャンセル", dialog);
            assert_eq!(app.edit().snapshot(), before);
        } else {
            let Some(Dialog::Networks(w)) = &mut app.dialog else {
                panic!()
            };
            w.current.additions[0].name = "運用".into();
            click_label(&mut app, &ctx, "登録", dialog);
        }
        assert_eq!(app.view.wire.as_ref(), Some(&start));
        assert_eq!(app.tool, Tool::Link(PathMode::Straight));
    }
    let id = app.active_wiring().unwrap().id;
    click_label(&mut app, &ctx, "運用", left);
    click_label(&mut app, &ctx, "指定なし", left);
    assert_eq!(app.view.wire.as_ref(), Some(&start));
    assert!(app.active_wiring().is_none());
    click_label(&mut app, &ctx, "指定なし", left);
    click_label(&mut app, &ctx, "運用", left);
    assert_eq!(app.view.wire.as_ref(), Some(&start));
    app.connect(start, Endpoint::free(10, 7), PathMode::Straight);
    assert_eq!(app.sheet().links[0].preset, Some(id));
}

#[test]
fn multiple_links_can_be_assigned_replaced_and_cleared_from_the_inspector() {
    let (mut app, ctx) = drawing(Mode::Logical);
    for y in [4, 8, 12] {
        app.connect(
            Endpoint::free(2, y),
            Endpoint::free(12, y),
            PathMode::Orthogonal,
        );
    }
    let ids = app.sheet().links.iter().take(2).map(|l| l.id).collect();
    app.objects(ids, None);
    let p = definition(Category::Network, "管理");
    let id = p.id;
    assert!(app.exec(Command::AddPreset { preset: p }));
    let before = app.edit().snapshot();
    click_label(&mut app, &ctx, "指定なし", right);
    click_label(&mut app, &ctx, "管理", right);
    for (i, l) in app.sheet().links.iter().enumerate() {
        assert_eq!(l.preset, (i < 2).then_some(id));
    }
    let assigned = app.edit().snapshot();
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
    app.history(true);
    click_label(&mut app, &ctx, "管理", right);
    click_label(&mut app, &ctx, "＋ 新規定義…", right);
    let Some(Dialog::Networks(w)) = &mut app.dialog else {
        panic!()
    };
    w.current.additions[0].name = "保守".into();
    click_label(&mut app, &ctx, "登録して適用", dialog);
    let id = app.edit().doc().presets.last().unwrap().id;
    assert!(app.sheet().links[..2].iter().all(|l| l.preset == Some(id)));
    assert!(app.sheet().links[2].preset.is_none());
    app.history(false);
    assert_eq!(app.edit().snapshot(), assigned);
    click_label(&mut app, &ctx, "管理", right);
    click_label(&mut app, &ctx, "指定なし", right);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn document_usage_lists_three_references_on_two_sheets_then_zero_without_merging_names() {
    let (mut app, ctx) = drawing(Mode::Logical);
    let p = definition(Category::Network, "管理");
    let id = p.id;
    let mut same = p.clone();
    same.id = Id::new_v4();
    assert!(app.batch(vec![
        Command::AddPreset { preset: p },
        Command::AddPreset { preset: same }
    ]));
    for i in 0..3 {
        if i == 2 {
            app.add_sheet();
        }
        let mut l = Link::new(Endpoint::free(3, 4 + i * 4), Endpoint::free(14, 4 + i * 4));
        l.relation = Relation::Network;
        l.preset = Some(id);
        assert!(app.exec(Command::AddLink { link: l }));
    }
    let before = app.edit().snapshot();
    app.edit_definition(Category::Network, id);
    label_position(&mut app, &ctx, "3件 / 2シート", dialog);
    label_position(&mut app, &ctx, "0件 / 0シート", dialog);
    let Some(Dialog::Networks(w)) = &mut app.dialog else {
        panic!()
    };
    assert_eq!(w.current.saved.len(), 2);
    w.current.saved[0].draft.name = "新しい管理".into();
    click_label(&mut app, &ctx, "変更を保存", dialog);
    let Some(Dialog::Networks(w)) = &app.dialog else {
        panic!()
    };
    assert_eq!(w.review.len(), 1);
    assert!(w.review[0][0].contains("Sheet1") && w.review[0][0].contains("Sheet2"));
    assert_eq!(app.edit().snapshot(), before);
    click_label(&mut app, &ctx, "変更を適用", dialog);
    assert_eq!(app.edit().doc().preset(id).unwrap().name, "新しい管理");
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
    for i in [1, 0] {
        let s = &before.sheets[i];
        app.exec(Command::SelectSheet { id: s.id });
        app.objects(s.links.iter().map(|l| l.id).collect(), None);
        let title = library::preset_caption(&before, before.preset(id).unwrap());
        click_label(&mut app, &ctx, &title, right);
        click_label(&mut app, &ctx, "指定なし", right);
    }
    assert!(app.edit().doc().references(id).is_empty());
    app.edit_definition(Category::Network, id);
    label_position(&mut app, &ctx, "0件 / 0シート", dialog);
    assert!(app.edit().doc().preset(id).is_ok());
}

#[test]
fn undefined_lines_can_be_drawn_saved_and_exported_without_a_definition() {
    for (mode, relation) in [
        (Mode::Logical, Relation::Network),
        (Mode::Physical, Relation::Physical),
    ] {
        let (mut app, ctx) = drawing(mode);
        let blank = app.edit().snapshot();
        click_label(&mut app, &ctx, "線を引く", left);
        let labels = catalog_ui::labels_in(&mut app, &ctx, left);
        assert!(!labels.iter().any(|s| matches!(
            s.as_str(),
            "速度" | "媒体" | "用途" | "VLAN ID" | "線種" | "線の色"
        )));
        let map = app.view.map.unwrap();
        click(&mut app, &ctx, map.point(pt(2, 3)));
        click(&mut app, &ctx, map.point(pt(14, 3)));
        let doc = app.edit().doc();
        let l = &doc.sheets[0].links[0];
        assert_eq!(l.relation, relation);
        assert!(l.preset.is_none() && l.attrs.is_empty());
        assert!(doc.presets.is_empty());
        let saved = netcad::storage::decode(&netcad::storage::encode(doc).unwrap()).unwrap();
        assert_eq!(saved, *doc);
        for format in ["svg", "xlsx"] {
            assert!(
                !netcad::export::generate(&saved, 0, format)
                    .unwrap()
                    .bytes
                    .is_empty()
            );
        }
        app.history(false);
        assert_eq!(app.edit().snapshot(), blank);
    }
}

#[test]
fn old_and_new_definitions_can_be_chosen_after_a_start_or_from_search() {
    let (mut app, ctx) = drawing(Mode::Logical);
    for name in ["本社", "遠隔"] {
        assert!(app.exec(Command::AddPreset {
            preset: definition(Category::Network, name)
        }));
    }
    let saved = app.edit().snapshot();
    app.lib.query = "本社".into();
    click_label(&mut app, &ctx, "本社", left);
    assert!(app.lib.query.is_empty() && app.tool == Tool::Select);
    click_label(&mut app, &ctx, "線を引く", left);
    let map = app.view.map.unwrap();
    click(&mut app, &ctx, map.point(pt(4, 4)));
    let start = app.view.wire.clone().unwrap();
    for (from, to) in [("本社", "指定なし"), ("指定なし", "遠隔")] {
        click_label(&mut app, &ctx, from, left);
        click_label(&mut app, &ctx, to, left);
        assert_eq!(app.view.wire.as_ref(), Some(&start));
        assert_eq!(app.edit().snapshot(), saved);
    }
    click(&mut app, &ctx, map.point(pt(16, 4)));
    assert_eq!(app.sheet().links[0].preset, Some(saved.presets[1].id));
}

#[test]
fn right_picker_can_create_one_definition_or_cancel_while_preserving_legacy_details() {
    let (mut app, ctx) = drawing(Mode::Physical);
    let mut l = Link::new(Endpoint::free(2, 2), Endpoint::free(10, 2));
    l.attrs.insert("standard".into(), "旧規格".into());
    let id = l.id;
    assert!(app.exec(Command::AddLink { link: l }));
    app.objects(vec![id], None);
    let original = app.edit().snapshot();
    for commit in [false, true] {
        click_label(&mut app, &ctx, "指定なし", right);
        click_label(&mut app, &ctx, "＋ 新規定義…", right);
        let Some(Dialog::Networks(w)) = &mut app.dialog else {
            panic!()
        };
        w.current.additions[0]
            .attrs
            .insert("speed".into(), "40GbE".into());
        click_label(&mut app, &ctx, "登録して適用", dialog);
        assert!(matches!(app.dialog, Some(Dialog::Confirm { .. })));
        assert_eq!(app.edit().snapshot(), original);
        if commit {
            app.confirm_pending();
            assert_eq!(app.edit().doc().presets.len(), 1);
            let changed = app.sheet().link(id).unwrap();
            assert_eq!(changed.preset, Some(app.edit().doc().presets[0].id));
            assert!(!changed.attrs.contains_key("standard"));
            app.history(false);
        } else {
            draw_ui(
                &mut app,
                &ctx,
                vec![pressed(eg::Key::Escape, Default::default())],
            );
            assert!(app.dialog.is_none());
        }
        assert_eq!(app.edit().snapshot(), original);
    }
}
