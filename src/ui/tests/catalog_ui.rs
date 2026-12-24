use super::*;
use parts::Library as Collection;

fn isolated(folder: &Path) -> (App, Context) {
    let mut app = App::default();
    (app.local, app.prefs) = Local::init(folder.to_owned()).unwrap();
    app.catalog.load(&app.local).unwrap();
    let ctx = Context::default();
    install(&ctx);
    draw_ui(&mut app, &ctx, vec![]);
    (app, ctx)
}

#[test]
fn register_and_reopen_a_component_in_another_profile_then_add_two_cards() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    click_label(&mut app, &ctx, "モジュール式スイッチ", |p| {
        p.x < 300.
    });
    let position = app.view.map.unwrap().point(pt(1, 1));
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(position)]);
    assert!(app.view.preview.is_some());
    assert!(app.sheet().empty());
    click(&mut app, &ctx, position);
    assert!(app.view.preview.is_none());
    let id = app.single().unwrap();
    assert!(app.set_text("検証用本体".into()));
    let before = app.edit().snapshot();
    click_label(&mut app, &ctx, "＋ 登録", |p| p.x < 300.);
    let Some(Dialog::Library(LibraryAction::Register { part, aliases, .. })) = &mut app.dialog
    else {
        panic!("登録画面")
    };
    let custom = part.id();
    *aliases = "工場 塗装 SW-X".into();
    assert!(!part.additions.is_empty());
    click_label(&mut app, &ctx, "登録", |_| true);
    assert_eq!(before, app.edit().snapshot());
    assert!(app.catalog.custom(custom));
    assert_eq!(app.single(), Some(id));
    let package = app.catalog.all.subset(&[custom]).unwrap();
    let path = dir.path().join("受け渡し.ncadlib");
    storage::Lease::acquire(&path)
        .unwrap()
        .save_library(&package, None)
        .unwrap();
    let remote = tempdir().unwrap();
    let (mut app, ctx) = isolated(remote.path());
    let count = app.catalog.all.parts.len();
    for _ in 0..2 {
        app.apply_library(&LibraryAction::Import(Collection::read(&path).unwrap()))
            .unwrap();
        assert_eq!(app.catalog.all.parts.len(), count + 1);
    }
    app.lib.query = "工場 SW-x".into();
    click_label(&mut app, &ctx, "検証用本体", |p| p.x < 300.);
    let pos = app.view.map.unwrap().point(pt(3, 2));
    click(&mut app, &ctx, pos);
    let sw = app.single().unwrap();
    assert_eq!(app.sheet().shape(sw).unwrap().part, Some(custom));
    for i in 1..=2 {
        click_label(&mut app, &ctx, "＋ 追加", |p| p.x > 1100.);
        click_label(&mut app, &ctx, "8ポート増設カード", |p| p.x > 300.);
        assert_eq!(app.sheet().children(sw).count(), i);
        let card = app.single().unwrap();
        let s = app.sheet().shape(card).unwrap();
        assert_eq!(s.ports.len(), 8);
        assert_eq!(s.parent, Some(sw));
        assert!(app.set_text(format!("Slot {i}")));
        click_label(&mut app, &ctx, "検証用本体", |p| p.x > 1100.);
        assert_eq!(app.single(), Some(sw));
    }
    assert!(app.prefs.recent.contains(&format!("part/{custom}")));
    app.local.save_settings(&app.prefs).unwrap();
    let prefs = std::fs::read_to_string(remote.path().join("view.json")).unwrap();
    assert!(!prefs.contains("検証用本体") && !prefs.contains("塗装"));
    let bytes = storage::encode(app.edit().doc()).unwrap();
    drop(app);
    let (mut app, _) = isolated(remote.path());
    assert!(app.catalog.custom(custom));
    app.apply_library(&LibraryAction::Remove(custom)).unwrap();
    assert!(!app.catalog.custom(custom));
    assert!(!app.prefs.recent.contains(&format!("part/{custom}")));
    let independent = storage::decode(&bytes).unwrap();
    assert_eq!(independent.sheets[0].children(sw).count(), 2);
    assert!(export::xlsx(&independent).is_ok());
}

#[test]
fn damaged_or_concurrently_changed_library_cannot_be_replaced() {
    let dir = tempdir().unwrap();
    let (mut app, _) = isolated(dir.path());
    let mut custom = app.catalog.all.parts[0].clone();
    custom.drawing.id = Id::new_v4();
    let register = LibraryAction::Register {
        part: Box::new(custom),
        aliases: "".into(),
        query: "".into(),
        update: false,
    };
    let (mut other, _) = isolated(dir.path());
    let original = other.catalog.all.clone();
    app.apply_library(&register).unwrap();
    let path = app.local.parts_path().unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert!(other.apply_library(&register).is_err());
    assert_eq!(other.catalog.all, original);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    std::fs::write(&path, b"{").unwrap();
    assert!(other.catalog.load(&other.local).is_err());
    assert!(
        app.apply_library(&LibraryAction::Remove(
            app.catalog.all.parts.last().unwrap().id()
        ))
        .is_err()
    );
    assert!(other.apply_library(&register).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"{");
}

#[test]
fn switch_port_directly_in_inspector_and_undo_without_touching_second_path() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    preview_examples(&mut app, &ctx);
    click_label(&mut app, &ctx, "SAS とシェルフ", |_| true);
    let Some(Dialog::Examples(gallery)) = app.dialog.take() else {
        panic!("preview")
    };
    assert_eq!(gallery.key, "sas");
    app.ws = Workspace::from_example(gallery.key).unwrap();
    app.view = View::default();
    assert_eq!(app.edit().doc().sheets.len(), 1);
    let l = app.sheet().links[0].clone();
    let controller = app.sheet().shape(l.start.owner().unwrap()).unwrap();
    let new = controller.ports[1].clone();
    let expected = format!("{}面  {}", actions::side_name(new.side), new.name);
    app.objects(vec![l.id], None);
    let old = app.edit().snapshot();
    let button = label_position(&mut app, &ctx, "ポート変更", |p| {
        p.x > 1100. && p.y < 367.
    });
    // Move from the sheet tab to the properties panel before pressing the button.
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(button)]);
    click(&mut app, &ctx, button);
    assert!(eg::Popup::is_any_open(&ctx));
    click_label(&mut app, &ctx, &expected, |p| p.x > 1000.);
    assert_eq!(
        app.sheet().link(l.id).unwrap().start.port_id(),
        Some(new.id)
    );
    assert_eq!(&app.sheet().links[1..], &old.sheets[0].links[1..]);
    app.history(false);
    assert_eq!(app.edit().snapshot(), old);
}

#[test]
fn zoomed_drag_hits_stock_ports_and_inline_inspector_edits_the_selected_wire() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    for at in [pt(1, 1), pt(4, 10)] {
        click_label(&mut app, &ctx, "スイッチ", |p| p.x < 270.);
        let pos = app.view.map.unwrap().point(at);
        click(&mut app, &ctx, pos);
        assert!(app.dialog.is_none());
    }
    let original = app.edit().snapshot();
    for zoom in [1., 1.5] {
        app.set_zoom(zoom, Some(app.view.map.unwrap().zone.min));
        for _ in 0..4 {
            draw_ui(&mut app, &ctx, vec![]);
        }
        let map = app.view.map.unwrap();
        let endpoint = |i: usize, j: usize| {
            let s = &app.sheet().shapes[i];
            let port = s.port_layout()[j];
            (
                map.point(port.point),
                Endpoint::Port {
                    shape: s.id,
                    port: port.id,
                },
            )
        };
        let (p, a) = endpoint(0, 1);
        let (q, b) = endpoint(1, 4);
        assert!(map.zone.contains(p) && map.zone.contains(q));
        draw_ui(
            &mut app,
            &ctx,
            vec![eg::Event::PointerMoved(p), pointer(p, true)],
        );
        draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(q)]);
        draw_ui(&mut app, &ctx, vec![pointer(q, false)]);
        assert_eq!(app.sheet().links.len(), 1);
        let link = &app.sheet().links[0];
        assert_eq!(link.start, a);
        assert_eq!(link.end, b);
        assert_eq!(link.relation, Relation::Physical);
        assert_eq!(app.single(), Some(link.id));
        for (name, key, text) in [
            ("速度", "speed", "25 GbE"),
            ("媒体", "medium", "光ファイバー"),
        ] {
            let label = label_position(&mut app, &ctx, name, |p| p.x > 1100.);
            click(&mut app, &ctx, label + vec2(102., 0.));
            assert!(ctx.wants_keyboard_input());
            draw_ui(&mut app, &ctx, vec![eg::Event::Text(text.into())]);
            draw_ui(
                &mut app,
                &ctx,
                vec![pressed(eg::Key::Enter, eg::Modifiers::NONE)],
            );
            assert_eq!(
                app.sheet().links[0].attrs.get(key).map(String::as_str),
                Some(text)
            );
            assert!(app.dialog.is_none());
        }
        for _ in 0..3 {
            app.history(false);
        }
        assert_eq!(original, app.edit().snapshot());
    }
}

#[test]
fn drop_an_independent_library_review_then_use_its_suggestion_and_persist() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    let before = app.edit().snapshot();
    let count = app.catalog.all.parts.len();
    let path = dir.path().join("現場設備.ncadlib");
    std::fs::write(
        &path,
        include_bytes!("../../../examples/edge-device.ncadlib"),
    )
    .unwrap();
    let drop_file = |app: &mut App| {
        let input = eg::RawInput {
            screen_rect: Some(eg::Rect::from_min_size(Pos2::ZERO, vec2(1450., 900.))),
            dropped_files: vec![eg::DroppedFile {
                path: Some(path.clone()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.show(ctx));
        assert!(matches!(
            app.dialog,
            Some(Dialog::Library(LibraryAction::Import(..)))
        ));
        assert_eq!(app.edit().snapshot(), before);
    };
    drop_file(&mut app);
    click_label(&mut app, &ctx, "キャンセル", |_| true);
    assert_eq!(app.catalog.all.parts.len(), count);
    drop_file(&mut app);
    click_label(&mut app, &ctx, "取り込む", |_| true);
    assert_eq!(app.catalog.all.parts.len(), count + 2);
    assert_eq!(app.edit().snapshot(), before);
    click_label(&mut app, &ctx, "設備監視ユニット", |p| p.x < 270.);
    let pos = app.view.map.unwrap().point(pt(2, 2));
    click(&mut app, &ctx, pos);
    let parent = app.single().unwrap();
    assert_eq!(app.sheet().shapes.len(), 1);
    click_label(&mut app, &ctx, "＋ 追加", |p| p.x > 1100.);
    click_label(&mut app, &ctx, "通信モジュール", |p| p.x > 300.);
    let selected = app.sheet().shape(app.single().unwrap()).unwrap();
    assert_eq!(selected.parent, Some(parent));
    assert_eq!(selected.ports.len(), 2);
    drop(app);
    let (app, _) = isolated(dir.path());
    assert_eq!(app.catalog.all.parts.len(), count + 2);
}

#[test]
fn filter_48_ports_by_name_side_and_availability_then_retarget() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.ws = Workspace::from_example("expansion").unwrap();
    let link = app.sheet().links[0].clone();
    let sw = app.sheet().shape(link.end.owner().unwrap()).unwrap();
    let target = sw.ports[47].id;
    let before = app.edit().snapshot();
    app.objects(vec![link.id], None);
    let button = label_position(&mut app, &ctx, "ポート変更", |p| p.x > 1100.);
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(button)]);
    click(&mut app, &ctx, button);
    let hint = "ポート名・配置面・空きで検索";
    click_label(&mut app, &ctx, hint, |_| true);
    assert!(eg::Popup::is_any_open(&ctx), "popup closed on search focus");
    assert!(ctx.wants_keyboard_input(), "focus lost");
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("空き 下 48".into())]);
    click_label(&mut app, &ctx, "下面  48", |_| true);
    assert_eq!(
        app.sheet().link(link.id).unwrap().end.port_id(),
        Some(target)
    );
    assert_eq!(app.sheet().breakouts, before.sheets[0].breakouts);
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn first_large_template_fits_and_placing_another_does_not_reset_zoom() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    click_label(&mut app, &ctx, "部品名・略称で検索", |p| {
        p.x < 270.
    });
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("ONTAP 構成".into())]);
    click_label(&mut app, &ctx, "ONTAP 2ノード構成", |p| p.x < 270.);
    let anchor = app.view.map.unwrap().point(pt(2, 3));
    click(&mut app, &ctx, anchor);
    for _ in 0..3 {
        draw_ui(&mut app, &ctx, vec![]);
    }
    let primary = app.single().unwrap();
    let root = app.sheet().shape(primary).unwrap();
    assert_eq!(root.bounds.origin(), pt(2, 3));
    assert_eq!(app.sheet().shapes.len(), 14);
    assert_eq!(app.sheet().links.len(), 8);
    let map = app.view.map.unwrap();
    assert!(map.zone.contains_rect(map.rect(root.bounds.into())));
    let part = root.part.unwrap();
    app.set_zoom(1.25, None);
    app.place_part(part, pt(65, 3), None);
    draw_ui(&mut app, &ctx, vec![]);
    assert_eq!(app.prefs.zoom, 1.25);
    assert_eq!(app.sheet().shapes.len(), 28);
    assert_eq!(app.sheet().links.len(), 16);
    let second = app.single().unwrap();
    assert_ne!(primary, second);
    let copies = app.sheet().with_contents(&[second]);
    for l in &app.sheet().links[8..] {
        for end in [&l.start, &l.end] {
            assert!(copies.contains(&end.owner().unwrap()));
        }
    }
}

#[test]
fn retarget_lif_by_node_and_vlan_in_inspector_preserves_ownership_and_other_node() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.ws = Workspace::from_example("ontap").unwrap();
    let sheet = app.sheet();
    let lif = sheet
        .shapes
        .iter()
        .find(|s| s.name == "lif01")
        .unwrap()
        .clone();
    let link = sheet
        .links
        .iter()
        .find(|l| l.start.owner() == Some(lif.id))
        .unwrap()
        .clone();
    let vlan = sheet
        .shapes
        .iter()
        .find(|s| s.name == "a0a-100" && link.end.owner() != Some(s.id))
        .unwrap()
        .clone();
    let label = format!(
        "Cluster-01 / Node-02 / a0a-100    ·    {}",
        cell_name(vlan.bounds.origin())
    );
    let before = app.edit().snapshot();
    app.objects(vec![link.id], None);
    // There are two change buttons, the second belongs to the destination.
    click_label(&mut app, &ctx, "接続先変更", |p| p.x > 1100.);
    click_label(&mut app, &ctx, "機器名・所属・IP で検索", |_| {
        true
    });
    draw_ui(
        &mut app,
        &ctx,
        vec![eg::Event::Text("node-02 a0a-100".into())],
    );
    click_label(&mut app, &ctx, &label, |_| true);
    let new = app.sheet().link(link.id).unwrap();
    assert_eq!(new.start, link.start);
    assert_eq!(new.end.owner(), Some(vlan.id));
    assert!(!new.route.unresolved);
    assert_eq!(app.sheet().shape(lif.id).unwrap(), &lif);
    for old in &before.sheets[0].links {
        if old.id != link.id {
            assert_eq!(app.sheet().link(old.id).unwrap(), old);
        }
    }
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn connect_to_shared_storage_from_inspector_and_release_only_that_end() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    let mut hardware = vec![];
    for (name, y) in [("Host-01", 1), ("共有先", 17)] {
        let shape = Shape::new(Kind::Device, name, rect(2, y, 12, 3));
        hardware.push(shape.id);
        assert!(app.exec(Command::AddShape { shape }));
    }
    app.objects(vec![hardware[0]], None);
    click_label(&mut app, &ctx, "＋ 接続", |p| p.x > 1100.);
    let item = label_position(&mut app, &ctx, "ストレージ利用", |p| p.x > 850.);
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(item)]);
    click_label(&mut app, &ctx, "共有先    ·    C18", |p| p.x > 650.);
    let l = app.sheet().links.first().unwrap().clone();
    assert_eq!(l.relation, Relation::Storage);
    assert_eq!(l.route.points, [pt(8, 4), pt(8, 17)]);
    assert_eq!(app.single(), Some(l.id));
    assert!(!eg::Popup::is_any_open(&ctx));
    click_label(&mut app, &ctx, "接続先変更", |p| p.x > 1100.);
    click_label(&mut app, &ctx, "接続を外す", |_| true);
    assert_eq!(app.sheet().links[0].start, l.start);
    assert_eq!(app.sheet().links[0].end, Endpoint::free(8, 17));
    app.history(false);
    assert_eq!(app.sheet().links[0], l);
}

#[test]
fn product_templates_still_place_directly_from_global_search_and_offer_children() {
    for (query, name, count, links, add) in [
        ("vSphere", "標準スイッチ構成", 5, 2, "VMkernel NIC"),
        (
            "vSphere 構成",
            "分散スイッチ構成",
            5,
            0,
            "分散ポートグループ",
        ),
        ("Hyper-V 構成", "外部スイッチ構成", 7, 5, "SET チーム"),
        ("Hyper-V 構成", "内部スイッチ構成", 4, 2, "管理 OS 仮想 NIC"),
        ("Hyper-V 構成", "プライベート構成", 4, 2, "仮想マシン"),
        ("NetApp 構成", "ONTAP 2ノード構成", 14, 8, "SVM"),
    ] {
        let dir = tempdir().unwrap();
        let (mut app, ctx) = isolated(dir.path());
        click_label(&mut app, &ctx, "部品名・略称で検索", |p| {
            p.x < 270.
        });
        draw_ui(&mut app, &ctx, vec![eg::Event::Text(query.into())]);
        click_label(&mut app, &ctx, name, |p| p.x < 270.);
        let pos = app.view.map.unwrap().point(pt(1, 2));
        click(&mut app, &ctx, pos);
        assert_eq!(app.sheet().shapes.len(), count, "{name}");
        assert_eq!(app.sheet().links.len(), links, "{name}");
        assert!(app.dialog.is_none());
        let root = app.single().unwrap();
        let original = app.edit().snapshot();
        click_label(&mut app, &ctx, "＋ 追加", |p| p.x > 1100.);
        click_label(&mut app, &ctx, add, |p| p.x > 300.);
        assert_eq!(
            app.sheet().shape(app.single().unwrap()).unwrap().parent,
            Some(root)
        );
        app.history(false);
        assert_eq!(app.edit().snapshot(), original);
        assert!(!dir.path().join("parts.ncadlib").exists());
    }
}

#[test]
fn product_shelves_expose_templates_and_a_whole_portable_pack() {
    for (pack, template) in [
        ("VMware vSphere", "標準スイッチ構成"),
        ("Microsoft Hyper-V", "外部スイッチ構成"),
        ("NetApp ONTAP", "ONTAP 2ノード構成"),
    ] {
        let dir = tempdir().unwrap();
        let (mut app, ctx) = isolated(dir.path());
        let before = app.edit().snapshot();
        click_label(&mut app, &ctx, "製品別", |p| p.x < 270.);
        click_label(&mut app, &ctx, pack, |p| p.x < 270.);
        for _ in 0..12 {
            draw_ui(&mut app, &ctx, vec![]);
        }
        click_label(&mut app, &ctx, template, |p| p.x < 270.);
        assert!(matches!(app.tool, Tool::Part(_)));
        click_label(&mut app, &ctx, "部品集を書き出す…", |p| {
            p.x < 270.
        });
        let Some(Dialog::Library(LibraryAction::Export { ids, .. })) = &app.dialog else {
            panic!("書き出し")
        };
        let snapshot = app.catalog.all.subset(ids).unwrap();
        let bytes = parts::PRODUCT_LIBRARIES
            .iter()
            .find(|(label, _)| *label == pack)
            .unwrap()
            .1;
        let original = Collection::decode(bytes).unwrap();
        assert_eq!(snapshot.parts.len(), original.parts.len());
        for p in &original.parts {
            assert_eq!(snapshot.get(p.id()), Some(p));
        }
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn generic_topology_is_one_click_undoable_with_editable_endpoints() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    let empty = app.edit().snapshot();
    click_label(&mut app, &ctx, "構成", |p| p.x < 270.);
    click_label(&mut app, &ctx, "冗長ネットワーク", |p| p.x < 270.);
    let pos = app.view.map.unwrap().point(pt(1, 1));
    click(&mut app, &ctx, pos);
    assert!(app.dialog.is_none());
    assert_eq!(app.sheet().links.len(), 5);
    assert_eq!(app.selection.ids().len(), 4);
    let sheet = app.sheet();
    let sw = &sheet.shapes[0];
    assert_eq!(sw.name, "Core-A");
    let source = app.catalog.all.get(sw.part.unwrap()).unwrap();
    assert_eq!(source.name(), "スイッチ");
    assert_eq!(
        app.catalog.all.get(source.additions[0]).unwrap().name(),
        "8ポート増設カード"
    );
    app.history(false);
    assert_eq!(app.edit().snapshot(), empty);
    app.history(true);
    assert_eq!(app.sheet().links.len(), 5);
    let saved = app.edit().snapshot();
    for label in ["製品別", "構成", "汎用"] {
        click_label(&mut app, &ctx, label, |p| p.x < 270.);
        assert_eq!(app.edit().snapshot(), saved);
    }
}

#[test]
fn shared_vm_is_discoverable_by_product_or_short_name_without_duplicate_entries() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    let vm = app
        .catalog
        .generic()
        .iter()
        .find(|p| p.name() == "仮想マシン")
        .unwrap()
        .id();
    for name in ["vSphere 仮想マシン", "Hyper-V 仮想マシン", "仮想マシン"] {
        let hits = app.catalog.search(&app.catalog.all, name);
        assert_eq!(hits.iter().filter(|(p, _)| p.id() == vm).count(), 1);
    }
    click_label(&mut app, &ctx, "部品名・略称で検索", |p| {
        p.x < 270.
    });
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("vmk".into())]);
    click_label(&mut app, &ctx, "VMkernel NIC", |p| p.x < 270.);
    let position = app.view.map.unwrap().point(pt(1, 1));
    click(&mut app, &ctx, position);
    assert_eq!(app.sheet().shapes[0].name, "vmk0");
    let placed = app.edit().snapshot();
    let count = app.catalog.all.parts.len();
    for &(name, data) in parts::PRODUCT_LIBRARIES {
        let incoming = Collection::decode(data).unwrap();
        app.apply_library(&LibraryAction::Import(incoming)).unwrap();
        assert_eq!(app.lib.query, name);
        assert_eq!(app.catalog.all.parts.len(), count);
    }
    assert_eq!(app.edit().snapshot(), placed);
    assert!(!dir.path().join("parts.ncadlib").exists());
}

#[test]
fn preview_preserves_workspace() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    let before = app.edit().snapshot();
    preview_examples(&mut app, &ctx);
    assert_eq!(
        app.edit().doc().sheets.len(),
        1,
        "preview switched the open document"
    );
    assert_eq!(app.edit().snapshot(), before);
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Escape, Default::default())],
    );
    assert!(!app.ws.dirty());
    let path = dir.path().join("親図面.ncad");
    app.ws.save_as(&path, None).unwrap();
    let (mut reader, reader_ctx) = isolated(dir.path());
    reader.ws = Workspace::open(&path).unwrap().0;
    preview_examples(&mut reader, &reader_ctx);
    assert!(reader.ws.read_only());
    assert_eq!(reader.ws.path, app.ws.path);
    assert!(app.exec(Command::AddSheet {
        name: "作業中".into()
    }));
    app.cell(pt(4, 6), false);
    app.prefs.zoom = 1.5;
    app.local.checkpoint(&app.ws).unwrap();
    let backup = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("recover-")
                && p.extension().is_some_and(|e| e == "ncad")
        })
        .unwrap();
    let original = std::fs::read(&backup).unwrap();
    let before = app.edit().snapshot();
    let selection = app.selection.clone();
    let serial = app.edit().serial();
    app.begin_text(Some("未確定 12".into()));
    draw_ui(&mut app, &ctx, vec![]);
    preview_examples(&mut app, &ctx);
    click_label(&mut app, &ctx, "SAS とシェルフ", |_| true);
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Escape, Default::default())],
    );
    assert!(app.dialog.is_none());
    assert_eq!(app.edit().serial(), serial);
    assert_eq!(app.edit().snapshot(), before);
    assert_eq!(app.selection, selection);
    assert_eq!(app.prefs.zoom, 1.5);
    assert_eq!(app.ws.path, reader.ws.path);
    assert!(app.edit().can_undo());
    assert!(storage::Lease::acquire(&path).is_err());
    assert_eq!(std::fs::read(&backup).unwrap(), original);
    assert!(storage::Lease::acquire(&backup).is_err());
    assert_eq!(app.view.inline.as_ref().unwrap().text, "未確定 12");
    draw_ui(&mut app, &ctx, vec![]);
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("3".into())]);
    assert_eq!(app.view.inline.as_ref().unwrap().text, "未確定 123");
}

fn preview_examples(app: &mut App, ctx: &Context) {
    let open = label_position(app, ctx, "開く", |p| p.y < 55.);
    click_label(app, ctx, "▼", |p| {
        (p.y - open.y).abs() < 8. && p.x > open.x && p.x < open.x + 57.
    });
    click_label(app, ctx, "作例を見る", |_| true);
    assert!(matches!(app.dialog, Some(Dialog::Examples(_))));
}

#[test]
fn single_example_is_untitled() {
    let copy = Workspace::from_example("sas").unwrap();
    assert_eq!(copy.editor.doc().sheets.len(), 1);
    assert_eq!(copy.editor.sheet().name, "SAS とシェルフ");
    assert!(copy.path.is_none() && !copy.read_only());
    assert!(copy.recovery_source.is_none());
    assert!(!copy.editor.can_undo());
    assert!(Workspace::from_example("../../foo.ncad").is_err());
    let dir = tempdir().unwrap();
    assert!(files::launch_example(&dir.path().join("missing"), "sas").is_err());
}
