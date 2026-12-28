use super::*;

fn drawing(mode: Mode) -> (App, Context) {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    assert!(app.edit().doc().presets.is_empty());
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
    let mut second = Link::new(Endpoint::free(2, 6), Endpoint::free(10, 6));
    second.attrs.insert("standard".into(), "別規格".into());
    let other = second.id;
    assert!(app.exec(Command::AddLink { link: second }));
    app.objects(vec![id, other], None);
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
        let Some(Dialog::Confirm { message, .. }) = &app.dialog else {
            panic!()
        };
        assert!(message.contains("旧規格") && message.contains("別規格"));
        assert_eq!(app.edit().snapshot(), original);
        if commit {
            app.confirm_pending();
            assert_eq!(app.edit().doc().presets.len(), 1);
            for changed in &app.sheet().links {
                assert_eq!(changed.preset, Some(app.edit().doc().presets[0].id));
                assert!(!changed.attrs.contains_key("standard"));
            }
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

fn open_physical_table(app: &mut App, ctx: &Context) {
    click_label(app, ctx, "指定なし", left);
    click_label(app, ctx, "＋ 新規定義…", left);
    label_position(app, ctx, "速度・規格", dialog);
    label_position(app, ctx, "メディア", dialog);
    let labels = catalog_ui::labels_in(app, ctx, dialog);
    assert!(
        !labels
            .iter()
            .any(|s| matches!(s.as_str(), "定義名" | "名前（任意）" | "接続規格"))
    );
}
fn cell_at(app: &mut App, ctx: &Context, head: &str, row: &str) -> Pos2 {
    let col = label_position(app, ctx, head, dialog);
    let row = label_position(app, ctx, row, dialog);
    pos2(col.x, row.y)
}
fn physical_field(app: &mut App, ctx: &Context, head: &str) {
    let at = cell_at(app, ctx, head, "新規 1");
    click(app, ctx, at);
    label_position(app, ctx, "検索または直接入力", dialog);
}
fn draft(app: &App) -> &Preset {
    let Some(Dialog::Networks(w)) = &app.dialog else {
        panic!("definition editor closed")
    };
    &w.current.additions[0]
}

#[test]
fn physical_choices_are_optional_and_search_is_reversible_before_and_after_selection() {
    let (mut app, ctx) = drawing(Mode::Physical);
    let original = app.edit().snapshot();
    open_physical_table(&mut app, &ctx);
    physical_field(&mut app, &ctx, "速度・規格");
    let labels = catalog_ui::labels_in(&mut app, &ctx, dialog);
    for header in [
        "Ethernet",
        "Fibre Channel (FC)",
        "InfiniBand (IB)",
        "SAS",
        "無線",
    ] {
        assert!(labels.iter().any(|s| s == header), "missing {header}");
    }
    assert!(!labels.iter().any(|s| s == "10GbE"));
    click_label(&mut app, &ctx, "Ethernet", dialog);
    label_position(&mut app, &ctx, "10GbE", dialog);
    assert!(draft(&app).attrs.is_empty());
    click_label(&mut app, &ctx, "Ethernet", dialog);
    click_label(&mut app, &ctx, "検索または直接入力", dialog);
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("100".into())]);
    for s in ["100Mbps", "100GbE", "Ethernet", "入力値をそのまま使用"] {
        label_position(&mut app, &ctx, s, dialog);
    }
    assert_eq!(app.edit().snapshot(), original);
    assert!(
        app.edit()
            .doc()
            .legend_candidates(app.sheet(), &[])
            .is_empty()
    );
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Escape, Default::default())],
    );
    assert!(draft(&app).attrs.is_empty());
    physical_field(&mut app, &ctx, "速度・規格");
    click_label(&mut app, &ctx, "Ethernet", dialog);
    click_label(&mut app, &ctx, "10GbE", dialog);
    assert_eq!(draft(&app).attribute("speed"), Some("10GbE"));
    assert!(draft(&app).attribute("medium").is_none());
    physical_field(&mut app, &ctx, "速度・規格");
    label_position(&mut app, &ctx, "25GbE", dialog);
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Escape, Default::default())],
    );
    physical_field(&mut app, &ctx, "メディア");
    click_label(&mut app, &ctx, "MMF", dialog);
    label_position(&mut app, &ctx, "10GbE / MMF", dialog);
    assert_eq!(app.edit().snapshot(), original);
    click_label(&mut app, &ctx, "登録", dialog);
    let doc = app.edit().doc();
    assert_eq!(doc.presets.len(), 1);
    let p = &doc.presets[0];
    assert_eq!(p.name, "10GbE / MMF");
    assert_eq!(p.style.stroke, None);
    assert_eq!(app.lib.style, Some(p.id));
    assert_eq!(app.tool, Tool::Select);
    app.history(false);
    assert_eq!(app.edit().snapshot(), original);
}

#[test]
fn cable_info_is_collapsed_per_tab_and_uses_individual_fields() {
    let (mut app, ctx) = drawing(Mode::Physical);
    for y in [4, 8] {
        app.connect(
            Endpoint::free(2, y),
            Endpoint::free(16, y),
            PathMode::Orthogonal,
        );
    }
    let ids = app.sheet().links.iter().map(|l| l.id).collect::<Vec<_>>();
    let visible = |app: &mut App| {
        catalog_ui::labels_in(app, &ctx, right)
            .iter()
            .any(|s| s == "ケーブル番号")
    };
    app.objects(vec![ids[0]], None);
    assert!(!visible(&mut app));
    click_label(&mut app, &ctx, "ケーブル情報", right);
    for (name, value) in [("ケーブル番号", "A-101"), ("備考", "東棟")] {
        let label = label_position(&mut app, &ctx, name, right);
        click(&mut app, &ctx, label + vec2(83., 0.));
        draw_ui(&mut app, &ctx, vec![eg::Event::Text(value.into())]);
        click(&mut app, &ctx, label);
    }
    assert_eq!(app.sheet().links[0].attrs["cable_number"], "A-101");
    assert_eq!(app.sheet().links[0].attrs["notes"], "東棟");
    app.objects(vec![ids[1]], None);
    assert!(visible(&mut app));
    assert!(app.sheet().links[1].attrs.is_empty());
    app.switch_mode(&ctx, Mode::Logical);
    app.objects(vec![ids[0]], None);
    assert!(!visible(&mut app));
    app.switch_mode(&ctx, Mode::Physical);
    app.objects(vec![ids[0]], None);
    assert!(visible(&mut app));
    assert!(app.edit().doc().presets.is_empty());
}

#[test]
fn search_result_and_direct_entry_have_distinct_values_and_never_fill_other_fields() {
    for (field, query, choice, expected) in [
        ("速度・規格", "100", "100Mbps", "100Mbps"),
        ("速度・規格", "100", "100GbE", "100GbE"),
        ("速度・規格", "100", "入力値をそのまま使用", "100"),
        (
            "速度・規格",
            "10GBASE-SR",
            "入力値をそのまま使用",
            "10GBASE-SR",
        ),
        ("速度・規格", "FC", "入力値をそのまま使用", "FC"),
        ("メディア", "DAC", "DAC", "DAC"),
        (
            "メディア",
            "光ファイバー",
            "入力値をそのまま使用",
            "光ファイバー",
        ),
    ] {
        let (mut app, ctx) = drawing(Mode::Physical);
        open_physical_table(&mut app, &ctx);
        physical_field(&mut app, &ctx, field);
        draw_ui(&mut app, &ctx, vec![eg::Event::Text(query.into())]);
        assert!(draft(&app).attrs.is_empty());
        click_label(&mut app, &ctx, choice, dialog);
        assert_eq!(draft(&app).attrs.len(), 1);
        let key = if field == "メディア" {
            "medium"
        } else {
            "speed"
        };
        assert_eq!(draft(&app).attribute(key), Some(expected));
        click_label(&mut app, &ctx, "登録", dialog);
        let preset = app.wire_definition().unwrap();
        assert_eq!(preset.name, expected);
        let id = preset.id;
        click_label(&mut app, &ctx, "線を引く", left);
        app.connect(
            Endpoint::free(2, 2),
            Endpoint::free(26, 2),
            PathMode::Orthogonal,
        );
        app.cancel();
        let object = app.sheet().links[0].id;
        app.objects(vec![object], None);
        label_position(&mut app, &ctx, expected, right);
        let doc = app.edit().doc();
        let l = app.sheet().link(object).unwrap();
        assert_eq!(l.preset, Some(id));
        assert_eq!(
            render::link_label(doc, l).replace(' ', ""),
            expected.replace(' ', "")
        );
        let legend = doc.legend_candidates(app.sheet(), &[]);
        assert_eq!(legend.len(), 1);
        assert_eq!(doc.entry_info(&legend[0]).0, expected);
        assert_eq!(
            netcad::storage::decode(&netcad::storage::encode(doc).unwrap()).unwrap(),
            *doc
        );
    }
}

#[test]
fn japanese_conversion_enter_does_not_choose_a_value_or_submit_the_table() {
    use eg::{Event, ImeEvent::*};
    let (mut app, ctx) = drawing(Mode::Physical);
    open_physical_table(&mut app, &ctx);
    physical_field(&mut app, &ctx, "速度・規格");
    draw_ui(
        &mut app,
        &ctx,
        vec![Event::Ime(Enabled), Event::Ime(Preedit("むせん".into()))],
    );
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Enter, Default::default())],
    );
    assert!(draft(&app).attrs.is_empty());
    assert!(eg::Popup::is_any_open(&ctx));
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::Ime(Preedit(String::new())),
            Event::Ime(Commit("無線".into())),
            Event::Ime(Disabled),
            pressed(eg::Key::Enter, Default::default()),
        ],
    );
    assert!(draft(&app).attrs.is_empty());
    assert!(app.edit().doc().presets.is_empty());
    click_label(&mut app, &ctx, "入力値をそのまま使用", dialog);
    assert_eq!(draft(&app).attribute("speed"), Some("無線"));
    physical_field(&mut app, &ctx, "速度・規格");
    draw_ui(&mut app, &ctx, vec![Event::Text("別の方式".into())]);
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Escape, Default::default())],
    );
    assert_eq!(draft(&app).attribute("speed"), Some("無線"));
    physical_field(&mut app, &ctx, "速度・規格");
    click_label(&mut app, &ctx, "指定なし", |p| dialog(p) && p.y > 315.);
    assert!(draft(&app).attrs.is_empty());
}

#[test]
fn changing_a_legacy_definition_reviews_standard_removal_and_preserves_the_alias() {
    let mut app = example_app();
    let ctx = Context::default();
    install(&ctx);
    let id = app
        .edit()
        .doc()
        .presets
        .iter()
        .find(|p| p.name == "10G SR")
        .unwrap()
        .id;
    let before = app.edit().snapshot();
    for (header, value) in [
        ("速度・規格", "25GbE"),
        ("速度・規格", "10GbE"),
        ("メディア", "SMF"),
    ] {
        app.edit_definition(Category::Physical, id);
        let at = cell_at(&mut app, &ctx, header, "10G SR");
        click(&mut app, &ctx, at);
        label_position(&mut app, &ctx, "検索または直接入力", dialog);
        draw_ui(&mut app, &ctx, vec![eg::Event::Text(value.into())]);
        click_label(&mut app, &ctx, "入力値をそのまま使用", dialog);
        click_label(&mut app, &ctx, "変更を保存", dialog);
        let Some(Dialog::Networks(w)) = &app.dialog else {
            panic!("must review losing the old standard")
        };
        assert!(w.review[0][1].contains("10GBASE-SR"));
        assert!(!w.review[0][2].contains("10GBASE-SR"));
        assert_eq!(app.edit().snapshot(), before);
        click_label(&mut app, &ctx, "変更を適用", dialog);
        let p = app.edit().doc().preset(id).unwrap();
        assert_eq!(p.name, "10G SR");
        assert_eq!(p.attribute("standard"), None);
        assert_eq!(p.style, before.preset(id).unwrap().style);
        app.history(false);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn a_style_alone_can_be_a_physical_definition_and_manual_color_can_return_to_auto() {
    let (mut app, ctx) = drawing(Mode::Physical);
    open_physical_table(&mut app, &ctx);
    let Some(Dialog::Networks(w)) = &mut app.dialog else {
        panic!()
    };
    w.current.additions[0].style.stroke = Some("#008877".into());
    click_label(&mut app, &ctx, "手動", dialog);
    click_label(&mut app, &ctx, "自動", dialog);
    assert_eq!(draft(&app).style.stroke, None);
    click_label(&mut app, &ctx, "実線", dialog);
    click_label(&mut app, &ctx, "破線", dialog);
    assert_eq!(draft(&app).style.dashed, Some(true));
    click_label(&mut app, &ctx, "登録", dialog);
    let p = app.wire_definition().unwrap();
    assert_eq!(p.name, "破線");
    assert_eq!(p.style.stroke, None);
    assert!(p.attrs.is_empty());
    click_label(&mut app, &ctx, "線を引く", left);
    app.connect(
        Endpoint::free(2, 3),
        Endpoint::free(15, 3),
        PathMode::Orthogonal,
    );
    let l = &app.sheet().links[0];
    assert_eq!(l.display_style(app.edit().doc()).dashed, Some(true));
    assert!(render::link_label(app.edit().doc(), l).is_empty());
    let items = app.edit().doc().legend_candidates(app.sheet(), &[]);
    assert_eq!(items.len(), 1);
    assert_eq!(app.edit().doc().entry_info(&items[0]).0, "破線");
}
