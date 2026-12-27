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
fn rough_icon_picker_shows_the_picture_and_changes_only_the_symbol() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.prefs.mode = Mode::Rough;
    let mut s = Shape::new(Kind::Icon, "VSW-01", rect(4, 4, 6, 5));
    s.icon = "vswitch".into();
    assert!(app.exec(Command::AddShape { shape: s.clone() }));
    app.objects(vec![s.id], None);
    let before = app.edit().snapshot();
    click_label(&mut app, &ctx, "仮想スイッチ", |p| p.x > 1100.);
    let p = label_position(&mut app, &ctx, "スイッチ", |p| p.x > 1100.);
    let out = draw_ui(&mut app, &ctx, vec![]);
    let icon = out
        .shapes
        .iter()
        .find_map(|item| {
            if let eg::Shape::Mesh(mesh) = &item.shape {
                let r = mesh.calc_bounds();
                if r.left() > 1100.
                    && r.right() < p.x
                    && (r.center().y - p.y).abs() < 6.
                    && r.width() > 15.
                {
                    return Some(r.center());
                }
            }
            None
        })
        .expect("a clickable switch symbol next to its name");
    click(&mut app, &ctx, icon);
    s.icon = "switch".into();
    assert_eq!(app.sheet().shape(s.id).unwrap(), &s);
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn register_and_reopen_a_component_in_another_profile_then_add_two_cards() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    click_label(&mut app, &ctx, "図形・機器・配線を検索", |p| {
        p.x < 270.
    });
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("モジュール式".into())]);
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
    let target = app.view.map.unwrap().point(pt(4, 2));
    for pressed in [true, false] {
        draw_ui(
            &mut app,
            &ctx,
            vec![
                eg::Event::PointerMoved(target),
                eg::Event::PointerButton {
                    pos: target,
                    button: eg::PointerButton::Secondary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
    click_label(&mut app, &ctx, "マイ部品に保存", |_| true);
    let Some(Dialog::Library(LibraryAction::Register { part, aliases, .. })) = &mut app.dialog
    else {
        panic!("登録画面")
    };
    let custom = part.id();
    *aliases = "工場 塗装 SW-X".into();
    assert!(!part.additions.is_empty());
    click_label(&mut app, &ctx, "保存", |p| p.y > 200.);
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
        click_label(&mut app, &ctx, "部品を追加", |p| p.x > 1100.);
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
    app.prefs.favorites.push(format!("part/{custom}"));
    app.local.save_settings(&app.prefs).unwrap();
    let prefs = std::fs::read_to_string(remote.path().join("view.json")).unwrap();
    assert!(!prefs.contains("検証用本体") && !prefs.contains("塗装"));
    let bytes = storage::encode(app.edit().doc()).unwrap();
    drop(app);
    let (mut app, _) = isolated(remote.path());
    assert!(app.catalog.custom(custom));
    app.apply_library(&LibraryAction::Remove(custom)).unwrap();
    assert!(!app.catalog.custom(custom));
    assert!(!app.prefs.favorites.contains(&format!("part/{custom}")));
    let independent = storage::decode(&bytes).unwrap();
    assert_eq!(independent.sheets[0].children(sw).count(), 2);
    assert!(export::xlsx(&independent).is_ok());
}

#[test]
fn removing_a_shared_proxy_preserves_local_connection_targets_after_reopening() {
    let dir = tempdir().unwrap();
    let (mut app, _) = isolated(dir.path());
    let mut guest = app
        .catalog
        .all
        .parts
        .iter()
        .find(|p| p.name() == "VM と仮想 NIC")
        .unwrap()
        .clone();
    guest.drawing.id = Id::new_v4();
    let guest_id = guest.id();
    let hint = guest.connection.as_mut().unwrap();
    let mut proxy = app.catalog.all.get(hint.shared_via[0]).unwrap().clone();
    proxy.drawing.id = Id::new_v4();
    let removed = proxy.id();
    hint.shared_via = vec![removed];
    let targets = hint.targets.clone();
    let mut all = (*app.catalog.all).clone();
    all.parts.extend([guest, proxy]);
    app.catalog.save(&app.local, all).unwrap();
    app.apply_library(&LibraryAction::Remove(removed)).unwrap();
    drop(app);
    let (mut app, _) = isolated(dir.path());
    assert!(app.catalog.all.get(removed).is_none());
    let host = app
        .catalog
        .all
        .parts
        .iter()
        .find(|p| p.name() == "ESXi 内部ネットワーク")
        .unwrap()
        .id();
    app.place_part(host, pt(2, 2), None);
    let hint = app
        .catalog
        .all
        .get(guest_id)
        .unwrap()
        .connection
        .as_ref()
        .unwrap();
    assert!(hint.shared_via.is_empty());
    assert_eq!(hint.targets, targets);
    let parent = app
        .sheet()
        .shapes
        .iter()
        .find(|s| s.parent.is_none())
        .unwrap()
        .id;
    let candidates = hint.candidates(app.sheet(), parent);
    assert!(candidates.iter().any(|p| p.name == "PG-業務"));
    assert!(candidates.iter().any(|p| p.name == "PG-管理"));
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
    let start = label_position(&mut app, &ctx, "接続元", |p| p.x > 1050.);
    let end = label_position(&mut app, &ctx, "接続先", |p| p.x > 1050.);
    let button = label_position(&mut app, &ctx, "変更", |p| {
        p.x > start.x && (p.y - start.y).abs() < 12. && p.y < end.y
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
    click_label(&mut app, &ctx, "物理構成図", |p| p.y < 54.);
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
        click_label(&mut app, &ctx, "線を引く", left_diagram);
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
    click_label(&mut app, &ctx, "部品を追加", |p| p.x > 1100.);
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
    let button = label_position(&mut app, &ctx, "変更", |p| p.x > 1100.);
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
    click_label(&mut app, &ctx, "図形・機器・配線を検索", |p| {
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
    assert_eq!(app.sheet().links.len(), 10);
    let map = app.view.map.unwrap();
    assert!(map.zone.contains_rect(map.rect(root.bounds.into())));
    let part = root.part.unwrap();
    app.set_zoom(1.25, None);
    app.place_part(part, pt(65, 3), None);
    draw_ui(&mut app, &ctx, vec![]);
    assert_eq!(app.prefs.zoom, 1.25);
    assert_eq!(app.sheet().shapes.len(), 28);
    assert_eq!(app.sheet().links.len(), 20);
    let second = app.single().unwrap();
    assert_ne!(primary, second);
    let copies = app.sheet().with_contents(&[second]);
    for l in &app.sheet().links[10..] {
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
    app.objects(vec![lif.id], None);
    for (label, node) in [("ホーム", "Node-01"), ("現在", "Node-02")] {
        label_position(
            &mut app,
            &ctx,
            &format!("{label}　Cluster-01 / {node} / a0a-100"),
            |p| p.x > 1080.,
        );
    }
    app.objects(vec![link.id], None);
    // There are two change buttons, the second belongs to the destination.
    click_label(&mut app, &ctx, "変更", |p| p.x > 1100.);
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
    click_label(&mut app, &ctx, "接続する", |p| p.x > 1100.);
    let item = label_position(&mut app, &ctx, "ストレージ利用", |p| p.x > 850.);
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(item)]);
    click_label(&mut app, &ctx, "共有先    ·    C18", |p| p.x > 650.);
    let l = app.sheet().links.first().unwrap().clone();
    assert_eq!(l.relation, Relation::Storage);
    assert_eq!(l.route.points, [pt(8, 4), pt(8, 17)]);
    assert_eq!(app.single(), Some(l.id));
    assert!(!eg::Popup::is_any_open(&ctx));
    click_label(&mut app, &ctx, "変更", |p| p.x > 1100.);
    click_label(&mut app, &ctx, "接続を外す", |_| true);
    assert_eq!(app.sheet().links[0].start, l.start);
    assert_eq!(app.sheet().links[0].end, Endpoint::free(8, 17));
    app.history(false);
    assert_eq!(app.sheet().links[0], l);
}

#[test]
fn product_templates_still_place_directly_from_global_search_and_offer_children() {
    for (query, name, count, links, add) in [
        ("vSphere", "ESXi 内部ネットワーク", 9, 4, "VMkernel NIC"),
        (
            "vSphere 構成",
            "分散スイッチ構成",
            18,
            8,
            "分散ポートグループ",
        ),
        (
            "Hyper-V 構成",
            "外部（管理共有＋SET）",
            8,
            4,
            "外部仮想スイッチ",
        ),
        ("Hyper-V 構成", "内部スイッチ構成", 5, 2, "管理 OS 仮想 NIC"),
        ("Hyper-V 構成", "プライベート構成", 6, 2, "仮想マシン"),
        ("NetApp 構成", "ONTAP 2ノード構成", 14, 10, "SVM"),
    ] {
        let dir = tempdir().unwrap();
        let (mut app, ctx) = isolated(dir.path());
        click_label(&mut app, &ctx, "図形・機器・配線を検索", |p| {
            p.x < 270.
        });
        draw_ui(&mut app, &ctx, vec![eg::Event::Text(query.into())]);
        click_label(&mut app, &ctx, name, |p| p.x < 270.);
        let pos = app.view.map.unwrap().point(pt(1, 2));
        click(&mut app, &ctx, pos);
        assert_eq!(app.sheet().shapes.len(), count, "{name}");
        assert_eq!(app.sheet().links.len(), links, "{name}");
        assert!(app.dialog.is_none());
        let root = app.sheet().shapes[0].id;
        assert!(app.selection.ids().contains(&root));
        app.objects(vec![root], None);
        let original = app.edit().snapshot();
        click_label(&mut app, &ctx, "部品を追加", |p| p.x > 1100.);
        click_label(&mut app, &ctx, add, |p| p.x > 300.);
        assert_eq!(
            app.sheet().shape(app.single().unwrap()).unwrap().parent,
            Some(root)
        );
        app.history(false);
        assert_eq!(app.edit().snapshot(), original);
        assert!(!app.local.parts_path().unwrap().exists());
    }
}

#[test]
fn product_shelves_offer_direct_placement_and_resolve_the_same_portable_pack() {
    for (pack, template) in [
        ("VMware vSphere", "ESXi 内部ネットワーク"),
        ("Microsoft Hyper-V", "外部（管理共有＋SET）"),
        ("NetApp ONTAP", "ONTAP 2ノード構成"),
    ] {
        let dir = tempdir().unwrap();
        let (mut app, ctx) = isolated(dir.path());
        let before = app.edit().snapshot();
        click_label(&mut app, &ctx, "論理構成図", |p| p.y < 54.);
        click_label(&mut app, &ctx, "ホーム", |p| p.y < 55.);
        click_label(&mut app, &ctx, pack.split_once(' ').unwrap().1, |p| {
            p.x < 270.
        });
        for _ in 0..12 {
            draw_ui(&mut app, &ctx, vec![]);
        }
        click_label(&mut app, &ctx, template, |p| p.x < 270.);
        assert!(matches!(app.tool, Tool::Part(_)));
        let ids = &app
            .catalog
            .products
            .iter()
            .find(|p| p.name == pack)
            .unwrap()
            .members;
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
    click_label(&mut app, &ctx, "物理構成図", |p| p.y < 54.);
    click_label(&mut app, &ctx, "ホーム", |p| p.y < 55.);
    click_label(&mut app, &ctx, "物理構成図", left_diagram);
    for _ in 0..14 {
        draw_ui(&mut app, &ctx, vec![]);
    }
    click_label(&mut app, &ctx, "冗長ネットワーク", |p| p.x < 270.);
    let pos = app.view.map.unwrap().point(pt(1, 1));
    click(&mut app, &ctx, pos);
    assert!(app.dialog.is_none());
    assert_eq!(app.prefs.mode, Mode::Table);
    label_position(&mut app, &ctx, "冗長ネットワーク", left_diagram);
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
    click_label(&mut app, &ctx, "ホーム", |p| p.y < 55.);
    for _ in 0..14 {
        draw_ui(&mut app, &ctx, vec![]);
    }
    for label in ["vSphere", "汎用", "構成テンプレート"] {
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
    click_label(&mut app, &ctx, "図形・機器・配線を検索", |p| {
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
    assert!(!app.local.parts_path().unwrap().exists());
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
    open_options(app, ctx);
    click_label(app, ctx, "作例を見る", |_| true);
    assert!(matches!(app.dialog, Some(Dialog::Examples(_))));
}

fn open_example_menu_during_composition(app: &mut App, ctx: &Context) {
    open_options(app, ctx);
    click_label(app, ctx, "作例を見る", |_| true);
    assert!(app.dialog.is_none());
    for _ in 0..3 {
        draw_ui(app, ctx, vec![]);
    }
}

#[test]
fn property_preedit_survives_example_menu() {
    use eg::{Event::Ime, ImeEvent::*};
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    enter_property_text(&mut app, &ctx, "支店");
    draw_ui(
        &mut app,
        &ctx,
        vec![Ime(Enabled), Ime(Preedit("とうきょう".into()))],
    );
    open_example_menu_during_composition(&mut app, &ctx);
    assert!(app.sheet().cells.is_empty());
    draw_ui(
        &mut app,
        &ctx,
        vec![Ime(Commit("東京".into())), Ime(Disabled)],
    );
    let pos = app.view.map.unwrap().point(pt(3, 4));
    click(&mut app, &ctx, pos);
    assert_eq!(app.sheet().cell(pt(0, 0)).unwrap().text, "支店東京");
}

#[test]
fn example_menu_keeps_ime_preedit_replaceable_until_commit() {
    use eg::{Event::Ime, ImeEvent::*};
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.cell(pt(3, 4), false);
    app.begin_text(Some("支店".into()));
    draw_ui(&mut app, &ctx, vec![]);
    draw_ui(
        &mut app,
        &ctx,
        vec![Ime(Enabled), Ime(Preedit("とうきょう".into()))],
    );
    assert_eq!(app.view.inline.as_ref().unwrap().text, "支店とうきょう");
    open_example_menu_during_composition(&mut app, &ctx);
    assert!(app.sheet().cells.is_empty());
    draw_ui(
        &mut app,
        &ctx,
        vec![Ime(Commit("東京".into())), Ime(Disabled)],
    );
    assert_eq!(app.view.inline.as_ref().unwrap().text, "支店東京");
    preview_examples(&mut app, &ctx);
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Escape, Default::default())],
    );
    draw_ui(&mut app, &ctx, vec![]);
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Enter, Default::default())],
    );
    assert_eq!(app.sheet().cell(pt(3, 4)).unwrap().text, "支店東京");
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

fn wire_fixture() -> (App, Context, [Endpoint; 4]) {
    let mut app = App::default();
    app.prefs.mode = Mode::Physical;
    let ctx = Context::default();
    install(&ctx);
    let sw = app
        .catalog
        .generic()
        .iter()
        .find(|p| p.name() == "スイッチ" && !p.drawing.shapes[0].ports.is_empty())
        .unwrap()
        .id();
    app.place_part(sw, pt(1, 1), None);
    app.place_part(sw, pt(4, 11), None);
    app.prefs.zoom = 1.;
    app.view.fit = false;
    app.view.offset = Vec2::ZERO;
    let endpoints = std::array::from_fn(|i| {
        let sw = &app.sheet().shapes[i % 2];
        Endpoint::Port {
            shape: sw.id,
            port: sw.ports[1 + i].id,
        }
    });
    app.cell(pt(0, 0), false);
    draw_ui(&mut app, &ctx, vec![]);
    (app, ctx, endpoints)
}

fn wire_points(app: &App, a: &Endpoint, b: &Endpoint) -> (Pos2, Pos2) {
    let point = |endpoint| {
        app.view
            .map
            .unwrap()
            .point(app.sheet().resolve(endpoint).unwrap().0)
    };
    (point(a), point(b))
}

#[test]
fn arrangement_menu_only_lists_actions_for_independent_shapes() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let (first, second) = (a.owner().unwrap(), b.owner().unwrap());
    app.place(Tool::Draw(Kind::Device), pt(23, 4), None);
    let third = app.single().unwrap();
    app.connect(a, b, PathMode::Orthogonal);
    let line = app.single().unwrap();
    let before = app.edit().snapshot();
    for (ids, align, distribute) in [
        (vec![first], false, false),
        (vec![line], false, false),
        (vec![line, second], false, false),
        (vec![first, second], true, false),
        (vec![first, second, third], true, true),
    ] {
        app.objects(ids, None);
        click_label(&mut app, &ctx, "配置", |p| (52.0..95.).contains(&p.y));
        let names = labels_in(&mut app, &ctx, |p| p.x > 450. && p.x < 1150.);
        let has = |name: &str| names.iter().any(|s| s == name);
        assert!(has("最前面へ"));
        assert_eq!(has("左揃え"), align);
        assert_eq!(has("左右に均等配置"), distribute);
        escape(&mut app, &ctx);
    }
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn switching_a_trunk_to_storage_usage_hides_network_controls_until_switched_back() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let mut link = Link::new(a, b);
    link.relation = Relation::Network;
    link.attrs.insert("vlan".into(), "317".into());
    link.set_trunk(true);
    let id = link.id;
    assert!(app.exec(Command::AddLink { link }));
    app.objects(vec![id], None);
    let right = |p: Pos2| p.x > 1100.;
    let before = app.edit().snapshot();
    app.keyboard_menu = true;
    click_label(&mut app, &ctx, "ストレージ利用に変更", |_| true);
    let labels = labels_in(&mut app, &ctx, right);
    assert_eq!(app.sheet().link(id).unwrap().relation, Relation::Storage);
    assert!(!labels.iter().any(|s| s.contains("トランク")), "{labels:?}");
    assert!(labels.iter().any(|s| s == "方式と利用先を表示"));
    click_label(&mut app, &ctx, "ストレージ利用", right);
    click_label(&mut app, &ctx, "論理配線", right);
    label_position(&mut app, &ctx, "トランク", right);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn wire_context_prioritizes_trunks_for_ethernet_without_showing_them_for_sas_or_sketch_arrows() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    for (mode, speed, trunk) in [
        (Mode::Physical, "SAS", false),
        (Mode::Physical, "10GbE", true),
        (Mode::Rough, "", false),
        (Mode::Logical, "", true),
    ] {
        app.switch_mode(&ctx, mode);
        let mut link = app.proposed_link(a.clone(), b.clone(), PathMode::Orthogonal);
        if !speed.is_empty() {
            link.attrs.insert("speed".to_owned(), speed.to_owned());
        }
        let id = link.id;
        assert!(app.exec(Command::AddLink { link }));
        app.objects(vec![id], None);
        assert!(app.stroke_only());
        let output = ctx.run(Default::default(), |ctx| {
            eg::CentralPanel::default().show(ctx, |ui| app.context_menu(ui));
        });
        let has = |label| {
            output
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, eg::Shape::Text(t) if t.galley.text() == label))
        };
        assert!(has("直線に変更"));
        assert_eq!(has("トランクを設定…"), trunk);
        app.history(false);
    }
    app.objects(vec![a.owner().unwrap()], None);
    assert!(!app.stroke_only());
}

#[test]
fn repeated_wiring_preserves_the_view_until_inspection_or_escape() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    let zone = app.view.map.unwrap().zone;
    choose_wire(&mut app, &ctx, "10GbE");
    for (a, b) in [(&a, &b), (&c, &d)] {
        let (start, end) = wire_points(&app, a, b);
        drag_between(&mut app, &ctx, start, end);
        draw_ui(&mut app, &ctx, vec![]);
        assert_eq!(app.view.map.unwrap().zone, zone);
        assert!(!app.view.inspector_open);
    }
    assert_eq!(app.sheet().links.len(), 2);
    escape(&mut app, &ctx);
    draw_ui(&mut app, &ctx, vec![]);
    assert!(app.view.inspector_open);
    assert_eq!(app.single(), Some(app.sheet().links[1].id));
    app.cell(pt(0, 0), false);
    draw_ui(&mut app, &ctx, vec![]);
    choose_wire(&mut app, &ctx, "25GbE");
    let (start, end) = wire_points(&app, &a, &d);
    drag_between(&mut app, &ctx, start, end);
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Num1, eg::Modifiers::CTRL)],
    );
    assert!(app.view.inspector_open && app.active_wiring().is_some());
}

#[test]
fn switching_the_next_route_keeps_the_first_click_and_speed() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let (from, to) = wire_points(&app, &a, &b);
    choose_wire(&mut app, &ctx, "25GbE");
    let preset = app.lib.style;
    click(&mut app, &ctx, from);
    click_label(&mut app, &ctx, "直線", |p| (52.0..95.).contains(&p.y));
    assert_eq!(app.view.wire, Some(a.clone()));
    assert_eq!(app.tool, Tool::Link(PathMode::Straight));
    assert_eq!(app.lib.style, preset);
    choose_wire(&mut app, &ctx, "10GbE");
    assert_eq!(app.view.wire, Some(a.clone()));
    assert_eq!(app.tool, Tool::Link(PathMode::Straight));
    assert_ne!(app.lib.style, preset);
    let preset = app.lib.style;
    click(&mut app, &ctx, to);
    let link = &app.sheet().links[0];
    assert_eq!((&link.start, &link.end), (&a, &b));
    assert_eq!(link.preset, preset);
    assert_eq!(link.mode, PathMode::Straight);
    click_label(&mut app, &ctx, "カギ線", |p| (52.0..95.).contains(&p.y));
    assert_eq!(app.tool, Tool::Link(PathMode::Orthogonal));
    assert_eq!(app.lib.style, preset);
    assert_eq!(app.sheet().links[0].mode, PathMode::Straight);
}

#[test]
fn mode_does_not_leak_presets() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let id = app
        .edit()
        .doc()
        .presets
        .iter()
        .find(|p| p.name == "10GbE")
        .unwrap()
        .id;
    app.use_tool(Tool::Link(PathMode::Orthogonal));
    app.lib.style = Some(id);
    app.view.wire = Some(a.clone());
    app.lib.query = "10G".into();
    let before = app.edit().snapshot();
    click_label(&mut app, &ctx, "論理構成図", |p| p.y < 54.);
    assert_eq!(app.edit().snapshot(), before);
    let stale = app.view.wire.is_some() || !app.lib.query.is_empty() || app.tool != Tool::Select;
    app.connect(a, b, PathMode::Orthogonal);
    let l = &app.sheet().links[0];
    assert_eq!(l.relation, Relation::Network);
    assert!(l.preset.is_none());
    assert!(!stale);
}

#[test]
fn toolsets_follow_mode_without_editing() {
    let (mut app, ctx, _) = wire_fixture();
    let before = app.edit().snapshot();
    let mut fixed = None;
    for (mode, section) in [
        ("物理構成図", "物理配線"),
        ("論理構成図", "論理配線"),
        ("汎用", "アイコンを置く"),
        ("ホーム", "構成テンプレート"),
    ] {
        click_label(&mut app, &ctx, mode, |p| p.y < 54.);
        label_position(&mut app, &ctx, section, |p| p.x < 300.);
        if mode != "ホーム" {
            let pos = label_position(&mut app, &ctx, "基本図形", |p| p.x < 300.);
            assert_eq!(*fixed.get_or_insert(pos), pos);
        }
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn logical_preset_swatches_agree_with_the_result_including_unspecified_dashes() {
    for (override_dash, expected) in [(None, false), (Some(None), false), (Some(Some(true)), true)]
    {
        let (mut app, ctx, [a, b, ..]) = wire_fixture();
        app.switch_mode(&ctx, Mode::Logical);
        app.new_definition(&ctx, Category::Network);
        let p = &mut definition_table_mut(&mut app).additions[0];
        p.name = "開発セグメント".into();
        p.attrs.insert("vlan".into(), "20".into());
        p.style.stroke = Some("#4B1C5F".into());
        if let Some(setting) = override_dash {
            p.style.dashed = setting;
        }
        let id = p.id;
        let sample = |app: &mut App, label: Pos2| {
            let output = draw_ui(app, &ctx, vec![]);
            let count = output
                .shapes
                .iter()
                .filter(|s| {
                    matches!(&s.shape,
                        eg::Shape::LineSegment { points, stroke } if stroke.width == 2.
                            && (points[0].y - label.y).abs() < 4. && points[0].y == points[1].y
                            && (0.0..135.).contains(&(label.x - points[0].x))
                    )
                })
                .count();
            assert!(count > 0);
            count > 1
        };
        let title = label_position(
            &mut app,
            &ctx,
            if expected { "破線" } else { "実線" },
            |p| p.x > 300.,
        );
        let dialog = sample(&mut app, title);
        click_label(&mut app, &ctx, "登録", |_| true);
        wire_menu(&mut app, &ctx);
        let pos = label_position(&mut app, &ctx, "開発セグメント", |p| p.x < 280.);
        let palette = sample(&mut app, pos);
        click(&mut app, &ctx, pos);
        app.connect(a, b, PathMode::Orthogonal);
        let doc = app.edit().doc();
        let wire = app.sheet().links.last().unwrap();
        assert_eq!(wire.preset, Some(id));
        assert_eq!(wire.relation, Relation::Network);
        let rendered = wire.display_style(doc).dashed == Some(true);
        let summary = doc.preset(id).unwrap().summary().contains("破線");
        assert_eq!([dialog, palette, rendered, summary], [expected; 4]);
    }
}

#[test]
fn right_menu_distinguishes_vlan_defaults_before_applying_them() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    app.prefs.mode = Mode::Logical;
    let mut doc = app.edit().doc().clone();
    doc.presets = vec![net_fixture::network("管理系")];
    let mut p = doc.presets[0].clone();
    for number in ["100", "200"] {
        p.id = Id::new_v4();
        p.attrs.insert("vlan".into(), number.into());
        doc.presets.push(p.clone());
    }
    app.ws.editor = Editor::from_document(doc).unwrap();
    app.connect_as(
        Endpoint::free(3, 3),
        Endpoint::free(12, 3),
        PathMode::Orthogonal,
        Relation::Network,
    );
    wire_menu(&mut app, &ctx);
    label_position(&mut app, &ctx, "VLAN 200", |q| q.x < 280.);
    let labels = left_text(&mut app, &ctx);
    assert!(!labels.iter().any(|s| s == "VLAN 未指定"));
    assert_eq!(labels.iter().filter(|s| *s == "管理系").count(), 2);
    escape(&mut app, &ctx);
    open_wire_picker(&mut app, &ctx, "用途", true);
    for title in ["管理系", "管理系  VLAN 100", "管理系  VLAN 200"] {
        label_position(&mut app, &ctx, title, |q| q.x > 1030.);
    }
    click_label(&mut app, &ctx, "管理系  VLAN 200", |q| q.x > 1030.);
    assert_eq!(app.sheet().links[0].preset, Some(p.id));
    app.start_connection(p.id);
    assert_eq!(
        app.wiring_title().as_deref(),
        Some("論理配線  管理系  VLAN 200")
    );
}

#[test]
fn same_name_and_vlan_show_the_same_key_when_choosing_drawing_and_editing() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let mut p = net_fixture::network("業務系");
    p.name = "拠点 LAN".into();
    p.attrs.insert("vlan".into(), "20".into());
    for _ in 0..2 {
        p.id = Id::new_v4();
        assert!(app.exec(Command::AddPreset { preset: p.clone() }));
    }
    let title = app.edit().doc().preset_title(&p);
    assert!(title.contains('#'));
    app.switch_mode(&ctx, Mode::Logical);
    choose_wire(&mut app, &ctx, &title);
    assert_eq!(app.lib.style, Some(p.id));
    let (start, end) = wire_points(&app, &a, &b);
    let caption = |app: &mut App, pos| {
        let output = draw_ui(app, &ctx, vec![eg::Event::PointerMoved(pos)]);
        assert!(
            output
                .shapes
                .iter()
                .any(|s| matches!(&s.shape,eg::Shape::Text(t) if
            t.galley.text().starts_with("論理配線") && t.galley.text().contains(&title)))
        );
    };
    caption(&mut app, start);
    click(&mut app, &ctx, start);
    caption(&mut app, end);
    click(&mut app, &ctx, end);
    assert_eq!(app.sheet().links[0].preset, Some(p.id));
    let tag = app
        .edit()
        .doc()
        .network_labels(Some(p.id), &p.attrs)
        .join("  ");
    assert!(tag.contains('#'));
    wire_details(&mut app, &ctx);
    open_wire_picker(&mut app, &ctx, "用途", false);
    label_position(&mut app, &ctx, &tag, |q| q.x < 520.);
    escape(&mut app, &ctx);
    app.prefs.left = false;
    let output = draw_ui(&mut app, &ctx, vec![]);
    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
        eg::Shape::Text(t) if t.pos.y > 870. && t.galley.text().contains("Esc で終了")
            && t.galley.text().contains(&title) && t.galley.text().contains("VLAN 20"))));
    app.prefs.left = true;
    escape(&mut app, &ctx);
    open_wire_picker(&mut app, &ctx, "用途", true);
    label_position(&mut app, &ctx, &tag, |q| q.x > 1040.);
    escape(&mut app, &ctx);
    click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
    definition_table_mut(&mut app).query = title.clone();
    let keys: Vec<_> = definition_table(&app)
        .saved
        .iter()
        .filter(|r| library::preset_match(app.edit().doc(), &r.draft, &title))
        .map(|r| r.draft.id)
        .collect();
    assert_eq!(keys, vec![p.id]);
    click_label(&mut app, &ctx, "拠点 LAN", |q| q.x > 320. && q.x < 1000.);
    assert_eq!(definition_table(&app).active, p.id);
}

fn wire_button(app: &mut App, ctx: &Context, at: Pos2, down: bool) {
    draw_ui(
        app,
        ctx,
        vec![eg::Event::PointerMoved(at), pointer(at, down)],
    );
}

fn escape(app: &mut App, ctx: &Context) {
    draw_ui(app, ctx, vec![pressed(eg::Key::Escape, Default::default())]);
}

#[test]
fn drawing_preset_starts_link() {
    for (name, mode, relation) in [
        ("10GbE", "物理構成図", Relation::Physical),
        ("VLAN 20", "論理構成図", Relation::Network),
        ("業務系", "論理構成図", Relation::Network),
    ] {
        let (mut app, ctx, [a, b, c, d]) = wire_fixture();
        net_fixture::register(&mut app.ws.editor, "業務系");
        let mut vlan = net_fixture::network("業務系");
        vlan.name = "VLAN 20".into();
        vlan.id = Id::new_v4();
        vlan.attrs.insert("vlan".into(), "20".into());
        assert!(app.exec(Command::AddPreset { preset: vlan }));
        click_label(&mut app, &ctx, mode, |p| p.y < 54.);
        let id = app
            .edit()
            .doc()
            .presets
            .iter()
            .find(|p| p.name == name)
            .unwrap()
            .id;
        app.objects(vec![a.owner().unwrap()], None);
        app.lib.query = name.into();
        let before = app.edit().snapshot();
        click_label(&mut app, &ctx, name, |p| p.x < 280.);
        assert_eq!(app.edit().snapshot(), before);
        assert_eq!(app.tool, Tool::Link(PathMode::Orthogonal));

        // One choice, two independent pairs, using both input methods.
        let check = |app: &App, from: &Endpoint, to: &Endpoint| {
            let link = app.sheet().links.last().unwrap();
            assert_eq!((&link.start, &link.end), (from, to));
            assert_eq!(app.single(), Some(link.id));
            assert_eq!(link.relation, relation);
            assert_eq!(link.preset, Some(id));
            let attrs = app.edit().doc().attributes(link.preset, &link.attrs);
            match name {
                "10GbE" => {
                    assert_eq!(attrs["speed"], "10GbE");
                    assert!(!attrs.contains_key("medium"));
                }
                "VLAN 20" => assert_eq!(attrs["vlan"], "20"),
                _ => assert!(!attrs.contains_key("vlan")),
            }
            assert_eq!(app.lib.style, Some(id));
            assert_eq!(app.tool, Tool::Link(PathMode::Orthogonal));
            assert!(app.view.wire.is_none() && app.view.drag.is_none());
        };
        let (p, q) = wire_points(&app, &a, &b);
        click(&mut app, &ctx, p);
        assert_eq!(app.view.wire, Some(a.clone()));
        click(&mut app, &ctx, q);
        check(&app, &a, &b);
        let after_first = app.edit().snapshot();

        let (p, q) = wire_points(&app, &c, &d);
        for key in [eg::Key::Backspace, eg::Key::Delete] {
            click(&mut app, &ctx, p);
            assert_eq!(app.view.wire.as_ref(), Some(&c));
            draw_ui(&mut app, &ctx, vec![pressed(key, Default::default())]);
            assert_eq!(app.sheet().links.len(), 1, "{mode} {key:?}");
            check(&app, &a, &b);
            assert_eq!(app.edit().snapshot(), after_first);
            assert!(app.edit().wire_preview().is_none());
        }
        wire_button(&mut app, &ctx, p, true);
        draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(q)]);
        draw_ui(
            &mut app,
            &ctx,
            vec![pointer(q, false), eg::Event::PointerMoved(p)],
        );
        check(&app, &c, &d);
        assert_eq!(app.sheet().links.len(), 2);

        let drawn = app.edit().snapshot();
        escape(&mut app, &ctx);
        assert_eq!(app.tool, Tool::Select);
        assert_eq!(app.lib.style, None);
        assert_eq!(app.edit().snapshot(), drawn);
        app.history(false);
        assert_eq!(app.edit().snapshot(), after_first);
        app.history(false);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn fast_wire_drags_do_not_require_a_frame_between_moving_and_releasing() {
    for preset in [None, Some("10GbE"), Some("業務系")] {
        let (mut app, ctx, [a, b, c, d]) = wire_fixture();
        net_fixture::register(&mut app.ws.editor, "業務系");
        if let Some(name) = preset {
            if name == "業務系" {
                app.switch_mode(&ctx, Mode::Logical);
                click_label(&mut app, &ctx, "線を引く", left_diagram);
                open_purposes(&mut app, &ctx);
            } else {
                wire_menu(&mut app, &ctx);
            }
            click_label(&mut app, &ctx, name, |p| p.x < 280.);
        }
        if preset.is_none() {
            click_label(&mut app, &ctx, "線を引く", left_diagram);
        }
        let expected = app.lib.style;
        let (p, q) = wire_points(&app, &a, &b);
        let (r, s) = wire_points(&app, &c, &d);
        // A fast macOS drag can deliver the entire gesture in one update.
        draw_ui(
            &mut app,
            &ctx,
            vec![
                eg::Event::PointerMoved(p),
                pointer(p, true),
                eg::Event::PointerMoved(q),
                eg::Event::PointerMoved(q),
                pointer(q, false),
                // Already heading for the next port before the next paint.
                eg::Event::PointerMoved(r),
            ],
        );
        assert_eq!(app.sheet().links.len(), 1, "{preset:?}");
        if preset.is_none() {
            assert_eq!(app.tool, Tool::Select);
            click_label(&mut app, &ctx, "線を引く", left_diagram);
        }
        wire_button(&mut app, &ctx, r, true);
        wire_button(&mut app, &ctx, s, false);
        assert_eq!(app.sheet().links.len(), 2);
        for (link, pair) in app.sheet().links.iter().zip([(&a, &b), (&c, &d)]) {
            assert_eq!((&link.start, &link.end), pair);
            assert_eq!(link.preset, expected);
        }
        assert_eq!(app.lib.style, expected);
        assert!(app.view.wire.is_none() && app.view.drag.is_none());
    }
}

#[test]
fn fast_wire_drag_ignores_escape_and_presses_outside_the_diagram() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    choose_wire(&mut app, &ctx, "10GbE");
    let (p, q) = wire_points(&app, &a, &b);
    let before = app.edit().snapshot();
    let outside = label_position(&mut app, &ctx, "10GbE", |pos| pos.x < 280.);
    draw_ui(
        &mut app,
        &ctx,
        vec![
            eg::Event::PointerMoved(outside),
            pointer(outside, true),
            eg::Event::PointerMoved(q),
            pointer(q, false),
        ],
    );
    assert_eq!(app.edit().snapshot(), before);
    wire_button(&mut app, &ctx, p, true);
    escape(&mut app, &ctx);
    wire_button(&mut app, &ctx, q, false);
    assert_eq!(app.edit().snapshot(), before);
    assert_eq!(app.tool, Tool::Select);
}

#[test]
fn drawing_preset_escape_during_second_drag_drops_only_the_preview() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    let (p, q) = wire_points(&app, &a, &b);
    choose_wire(&mut app, &ctx, "10GbE");
    click(&mut app, &ctx, p);
    click(&mut app, &ctx, q);
    let first = app.edit().snapshot();
    assert!(app.lib.style.is_some());
    let (p, q) = wire_points(&app, &c, &d);
    wire_button(&mut app, &ctx, p, true);
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(q)]);
    assert!(matches!(app.view.drag, Some(canvas::Gesture::Wire(..))));
    escape(&mut app, &ctx);
    draw_ui(&mut app, &ctx, vec![pointer(q, false)]);
    assert_eq!(app.edit().snapshot(), first);
    assert!(app.view.drag.is_none() && app.view.wire.is_none());
    assert!(app.lib.style.is_none() && app.tool == Tool::Select);
    click(&mut app, &ctx, p);
    assert_eq!(app.port, c.port_id());
    assert!(app.view.wire.is_none());
}

#[test]
fn drawing_preset_stops_if_its_definition_disappears() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    let (p, q) = wire_points(&app, &a, &b);
    choose_wire(&mut app, &ctx, "10GbE");
    let id = app.lib.style.unwrap();
    click(&mut app, &ctx, p);
    click(&mut app, &ctx, q);
    app.history(false);
    assert!(app.sheet().links.is_empty());
    assert_eq!(app.lib.style, Some(id));
    let (p, q) = wire_points(&app, &c, &d);
    click(&mut app, &ctx, p);
    assert_eq!(app.view.wire, Some(c));
    assert!(app.exec(Command::DeletePreset { id }));
    assert!(app.lib.style.is_none() && app.view.wire.is_none() && app.tool == Tool::Select);
    click(&mut app, &ctx, q);
    assert!(app.sheet().links.is_empty());
}

#[test]
fn drawing_preset_preserves_selection_targets() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    let shapes = app.sheet().shapes.clone();
    let (p, q) = wire_points(&app, &a, &b);
    choose_wire(&mut app, &ctx, "10GbE");
    click(&mut app, &ctx, p);
    click(&mut app, &ctx, q);
    let first = app.sheet().links[0].clone();
    let before = app.edit().snapshot();
    let (p, q) = wire_points(&app, &c, &d);
    click(&mut app, &ctx, q);
    assert_eq!(app.view.wire, Some(d.clone()));
    choose_wire(&mut app, &ctx, "25GbE");
    assert_eq!(app.view.wire, Some(d.clone()));
    assert_eq!(app.single(), Some(first.id));
    assert_eq!(app.edit().snapshot(), before);
    click(&mut app, &ctx, p);
    assert_eq!(app.sheet().links.len(), 2);
    assert_eq!(app.sheet().links[0], first);
    let second = &app.sheet().links[1];
    assert_eq!((&second.start, &second.end), (&d, &c));
    assert_eq!(
        app.edit().doc().attributes(second.preset, &second.attrs)["speed"],
        "25GbE"
    );
    assert_eq!(app.sheet().shapes, shapes);
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
    choose_wire(&mut app, &ctx, "10GbE");
    click(&mut app, &ctx, p);
    escape(&mut app, &ctx);
    assert!(app.lib.style.is_none() && app.view.wire.is_none() && app.tool == Tool::Select);
    assert_eq!(app.edit().snapshot(), before);
    assert!(app.edit().can_redo());
    choose_wire(&mut app, &ctx, "25GbE");
    app.use_tool(Tool::Draw(Kind::Device));
    app.place(app.tool, pt(22, 3), None);
    assert!(app.sheet().shapes.last().unwrap().preset.is_none());
    choose_wire(&mut app, &ctx, "10GbE");
    app.add_sheet();
    assert!(app.lib.style.is_none() && app.view.wire.is_none() && app.tool == Tool::Select);
}

#[test]
fn definitions_and_sheet_search_have_distinct_targets() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.connect(a, b, PathMode::Orthogonal);
    let line = app.single().unwrap();
    let before = app.edit().snapshot();
    click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
    click_label(&mut app, &ctx, "10GbE", |p| p.x > 300. && p.y > 130.);
    assert_eq!(
        definition_table(&app).active,
        app.edit()
            .doc()
            .presets
            .iter()
            .find(|p| p.name == "10GbE")
            .unwrap()
            .id
    );
    click_label(&mut app, &ctx, "別名で登録", |_| true);
    let p = &mut definition_table_mut(&mut app).additions[0];
    p.name = "検証系 DAC".into();
    p.attrs.insert("medium".into(), "DAC".into());
    let id = p.id;
    click_label(&mut app, &ctx, "登録", |_| true);
    assert!(app.dialog.is_none());
    let new = app.edit().doc();
    assert_eq!(new.presets.len(), before.presets.len() + 1);
    assert_eq!(new.sheets, before.sheets);
    assert_eq!(new.preset(id).unwrap().attrs["medium"], "DAC");
    assert_eq!(app.single(), Some(line));
    assert!(app.lib.style.is_none() && app.tool == Tool::Select);
    wire_menu(&mut app, &ctx);
    assert_eq!(app.lib.panel, Panel::Parts);
    click_label(&mut app, &ctx, "検証系 DAC", |p| p.x < 300.);
    assert_eq!(app.lib.style, Some(id));
    assert!(app.wiring_title().unwrap().contains("10GbE"));
    escape(&mut app, &ctx);
    app.lib.query = "10G".into();
    click_label(&mut app, &ctx, "コンポーネント一覧", |p| {
        p.y < 105.
    });
    assert!(app.lib.find.is_empty());
    let name = app.sheet().shapes[0].name.clone();
    click_label(&mut app, &ctx, &name, |p| p.x < 275.);
    let selected = app.single().unwrap();
    assert!(app.sheet().shape(selected).is_ok());
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Escape, Default::default())],
    );
    assert_eq!(app.single(), Some(selected));
    assert_eq!(app.lib.panel, Panel::Parts);
    assert_eq!(app.lib.query, "10G");
}

#[test]
fn explicit_wiring_respects_the_diagram_even_on_ports_and_inherits_a_lan() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    click_label(&mut app, &ctx, "論理構成図", |p| p.y < 54.);
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    let (p, q) = wire_points(&app, &a, &b);
    drag_between(&mut app, &ctx, p, q);
    assert_eq!(app.sheet().links[0].relation, Relation::Network);
    assert!(app.lib.style.is_none() && app.tool == Tool::Select);
    click_label(&mut app, &ctx, "物理構成図", |p| p.y < 54.);
    let seg = Shape::new(Kind::Segment, "共通 LAN", rect(20, 12, 12, 2));
    let end = seg.anchor_at(pt(21, 12));
    assert!(app.exec(Command::AddShape { shape: seg }));
    app.connect(b, end, PathMode::Orthogonal);
    assert_eq!(app.sheet().links[1].relation, Relation::Network);
    assert_eq!(app.tool, Tool::Select);
    app.use_tool(Tool::Link(PathMode::Straight));
    app.connect(
        Endpoint::free(1, 1),
        Endpoint::free(5, 5),
        PathMode::Straight,
    );
    assert_eq!(app.sheet().links[2].preset, None);
    assert_eq!(app.tool, Tool::Select);
}

#[test]
fn home_exposes_templates_and_each_wiring_palette_only_defines_its_own_kind() {
    let (mut app, ctx, _) = wire_fixture();
    let before = app.edit().snapshot();
    for (mode, heading) in [(Mode::Physical, "物理配線"), (Mode::Logical, "論理配線")] {
        app.switch_mode(&ctx, mode);
        let header = labels_in(&mut app, &ctx, |p| p.y < 94.);
        assert!(header.iter().any(|s| s == "NW定義"), "{header:?}");
        assert!(
            !header
                .iter()
                .any(|s| matches!(s.as_str(), "汎用機器" | "構成テンプレート"))
        );
        label_position(&mut app, &ctx, heading, left_diagram);
        let labels = labels_in(&mut app, &ctx, left_diagram);
        assert!(!labels.iter().any(|s| s == "VLANを追加"));
        for (kind, action) in [
            (Mode::Physical, "速度・媒体を選択"),
            (Mode::Logical, "用途・VLANを選択"),
        ] {
            assert_eq!(
                labels.iter().any(|s| s == action),
                mode == kind,
                "{labels:?}"
            );
        }
    }
    click_label(&mut app, &ctx, "ホーム", |p| p.y < 54.);
    for label in [
        "構成テンプレート",
        "汎用",
        "物理構成図",
        "論理構成図",
        "vSphere",
        "Hyper-V",
        "ONTAP",
    ] {
        label_position(&mut app, &ctx, label, left_diagram);
    }
    assert!(
        !labels_in(&mut app, &ctx, left_diagram)
            .iter()
            .any(|l| l.contains("最近"))
    );
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn header_names_document_operations_and_keeps_shortcuts_available() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    let header = labels_in(&mut app, &ctx, |p| p.y < 52.);
    for label in [
        "新規",
        "開く",
        "保存",
        "マイ部品",
        "定義の管理",
        "文書操作",
        "Excel 出力",
    ] {
        assert!(!header.iter().any(|t| t == label), "{label}: {header:?}");
    }
    for label in ["ファイル", "NW定義", "凡例を挿入"] {
        assert!(header.iter().any(|t| t == label), "{label}: {header:?}");
    }
    click_label(&mut app, &ctx, "ファイル", |p| p.y < 52.);
    for label in [
        "新規",
        "開く",
        "保存",
        "名前を付けて保存…",
        "Excel に出力…",
        "PNG を出力…",
        "SVG を出力…",
    ] {
        label_position(&mut app, &ctx, label, |p| p.y > 40.);
    }
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Escape, Default::default())],
    );
    open_options(&mut app, &ctx);
    let options = labels_in(&mut app, &ctx, |p| p.y > 38.);
    assert!(
        !options
            .iter()
            .any(|s| matches!(s.as_str(), "定義の管理" | "NW定義"))
    );
    for label in ["マイ部品", "作例を見る", "自動復旧データ…", "終了"] {
        label_position(&mut app, &ctx, label, |p| p.y > 36.);
    }
    assert!(
        !left_text(&mut app, &ctx)
            .iter()
            .any(|t| t == "名前を付けて保存…")
    );
}

#[test]
fn rough_arrows_and_ime_protect_a_draft() {
    let (mut app, ctx, _) = wire_fixture();
    let before = app.edit().snapshot();
    app.begin_text(Some("管理用 VLAN 20".into()));
    app.view.inline.as_mut().unwrap().composing = true;
    app.switch_mode(&ctx, Mode::Rough);
    assert_eq!(app.prefs.mode, Mode::Physical);
    assert_eq!(app.view.inline.as_ref().unwrap().text, "管理用 VLAN 20");
    assert_eq!(app.edit().snapshot(), before);
    app.view.inline = None;
    click_label(&mut app, &ctx, "汎用", |p| p.y < 54.);
    click_label(&mut app, &ctx, "矢印でつなぐ", left_diagram);
    assert_eq!(app.tool, Tool::Link(PathMode::Orthogonal));
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn selection_opens_the_matching_page_without_a_second_registration_command() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let mut segment = Shape::new(Kind::Segment, "業務", rect(20, 10, 12, 2));
    segment.attrs.insert("vlan".into(), "20".into());
    let id = segment.id;
    assert!(app.exec(Command::AddShape { shape: segment }));
    app.objects(vec![id], None);
    open_definitions(&mut app, &ctx);
    assert_eq!(definition_table(&app).category, Category::Network);
    assert_eq!(definition_table(&app).used[0].draft.attrs["vlan"], "20");
    let labels = labels_in(&mut app, &ctx, |p| p.x > 330.);
    assert!(!labels.iter().any(|s| matches!(
        s.as_str(),
        "選択から登録" | "非表示も含める" | "再表示" | "共通書式"
    )));
    escape(&mut app, &ctx);
    app.connect_as(a, b, PathMode::Orthogonal, Relation::Network);
    open_definitions(&mut app, &ctx);
    assert_eq!(definition_table(&app).category, Category::Network);
}

#[test]
fn drawing_a_lan_or_a_link_needs_neither_a_system_name_nor_a_saved_preset() {
    for (label, lan) in [("LANを描く", true), ("線を引く", false)] {
        let (mut app, ctx, [a, b, ..]) = wire_fixture();
        app.switch_mode(&ctx, Mode::Logical);
        click_label(&mut app, &ctx, label, left_diagram);
        let input = label_position(&mut app, &ctx, "VLAN ID", |p| p.x < 270.);
        click(&mut app, &ctx, input + vec2(57., 0.));
        draw_ui(
            &mut app,
            &ctx,
            vec![
                eg::Event::Text("310".into()),
                pressed(eg::Key::Enter, Default::default()),
            ],
        );
        let (preset, attrs) = if lan {
            let map = app.view.map.unwrap();
            click(&mut app, &ctx, map.point(pt(3, 19)));
            let s = app.sheet().shapes.last().unwrap();
            assert_eq!(s.kind, Kind::Segment);
            (s.preset, &s.attrs)
        } else {
            let (p, q) = wire_points(&app, &a, &b);
            click(&mut app, &ctx, p);
            click(&mut app, &ctx, q);
            let link = app.sheet().links.last().unwrap();
            assert_eq!(link.relation, Relation::Network);
            (link.preset, &link.attrs)
        };
        assert_eq!(preset, None);
        assert_eq!(attrs["vlan"], "310");
        assert!(!attrs.contains_key("network"));
        assert!(!left_text(&mut app, &ctx).iter().any(|s| s == "VLAN 未指定"));
    }
}

#[test]
fn subnet_line_is_drawn_from_the_wiring_palette_in_either_selection_order() {
    for pick_network_first in [true, false] {
        let (mut app, ctx, _) = wire_fixture();
        net_fixture::register(&mut app.ws.editor, "管理系");
        app.switch_mode(&ctx, Mode::Logical);
        let left = |p: Pos2| p.x < 270.;
        if !pick_network_first {
            click_label(&mut app, &ctx, "LANを描く", left_diagram);
        } else {
            click_label(&mut app, &ctx, "線を引く", left_diagram);
        }
        open_purposes(&mut app, &ctx);
        click_label(&mut app, &ctx, "管理系", |p| p.x < 420.);
        let field = label_position(&mut app, &ctx, "VLAN ID", left);
        click(&mut app, &ctx, field + vec2(47., 0.));
        draw_ui(
            &mut app,
            &ctx,
            vec![
                eg::Event::Text("123".into()),
                pressed(eg::Key::Enter, Default::default()),
            ],
        );
        if pick_network_first {
            click_label(&mut app, &ctx, "LANを描く", left_diagram);
        }
        assert_eq!(app.tool, Tool::Draw(Kind::Segment));
        assert_eq!(app.lib.wire.fields["vlan"], "123");
        let map = app.view.map.unwrap();
        let start = map.point(pt(24, 20));
        let end = map.point(pt(2, 19));
        draw_fast_drag(&mut app, &ctx, start, end, end, 3);
        let scene = app.scene();
        let lan = app.sheet().shapes.last().unwrap();
        assert_eq!(lan.kind, Kind::Segment);
        assert!(lan.thin && !lan.vertical && lan.show_details);
        assert_eq!(lan.bounds, rect(2, 20, 22, 1));
        let p = app.edit().doc().preset(lan.preset.unwrap()).unwrap();
        assert_eq!(p.name, "管理系");
        assert_eq!(lan.central_label(Some(p)), "VLAN 123");
        assert_eq!(app.current_style().width, Some(4));
        let target = pt(8, 20);
        assert_eq!(
            map.target(app.sheet(), &scene, map.point(target)),
            lan.anchor_at(target)
        );
        assert_eq!(app.tool, Tool::Select);
        click_label(&mut app, &ctx, "LANを描く", left_diagram);
        click_label(&mut app, &ctx, "線を引く", left_diagram);
        assert!(matches!(app.tool, Tool::Link(_)));
    }
}

#[test]
fn lan_end_handles_resize_along_the_line_without_sliding_existing_drops() {
    for vertical in [false, true] {
        let dir = tempdir().unwrap();
        let (mut app, ctx) = isolated(dir.path());
        app.switch_mode(&ctx, Mode::Logical);
        app.prefs.zoom = 1.;
        app.view.fit = false;
        app.view.offset = Vec2::ZERO;
        let pos = |a, b| if vertical { pt(b, a) } else { pt(a, b) };
        app.place(Tool::Draw(Kind::Segment), pos(6, 9), Some(pos(19, 9)));
        let id = app.single().unwrap();
        let end = app.sheet().shape(id).unwrap().anchor_at(pos(12, 9));
        let mut link = Link::new(Endpoint::Free { at: pos(12, 4) }, end);
        link.relation = Relation::Network;
        assert!(app.exec(Command::AddLink { link }));
        app.objects(vec![id], None);
        draw_ui(&mut app, &ctx, vec![]);
        let before = app.edit().snapshot();
        let m = app.view.map.unwrap();
        let q = |a, b| m.point(pos(a, b));
        for (from, to, lo, hi, attached) in [
            (6, 2, 2, 19, 12),
            (19, 21, 2, 21, 12),
            (2, 13, 13, 21, 13),
            (21, 10, 13, 14, 13),
        ] {
            drag_between(&mut app, &ctx, q(from, 9), q(to, 11));
            let s = app.sheet();
            let r = s.shape(id).unwrap().bounds;
            assert_eq!(r.origin(), pos(lo, 9));
            assert_eq!(r.end(), pos(hi, 10));
            assert_eq!(s.links.len(), 1);
            assert_eq!(s.resolve(&s.links[0].end).unwrap().0, pos(attached, 9));
            assert_eq!(app.single(), Some(id));
        }
        for _ in 0..4 {
            app.history(false);
        }
        assert_eq!(app.edit().snapshot(), before);
        // The body of a selected LAN moves it. The wiring tool still
        // connects anywhere along the line.
        app.objects(vec![id], None);
        drag_between(&mut app, &ctx, q(16, 9), q(16, 12));
        assert_eq!(app.sheet().shape(id).unwrap().bounds.origin(), pos(6, 12));
        assert_eq!(app.sheet().links.len(), 1);
        assert_eq!(
            app.sheet().resolve(&app.sheet().links[0].end).unwrap().0,
            pos(12, 12)
        );
        app.use_tool(Tool::Link(PathMode::Orthogonal));
        drag_between(&mut app, &ctx, q(16, 12), q(16, 17));
        assert_eq!(app.sheet().links.len(), 2);
        assert_eq!(app.sheet().links[1].start.owner(), Some(id));
    }
}

#[test]
fn a_single_cell_lan_keeps_the_drag_direction() {
    let mut app = App::default();
    for to in [pt(3, 3), pt(4, 4)] {
        app.place(Tool::Draw(Kind::Segment), pt(3, 4), Some(to));
        let s = app.sheet().shape(app.single().unwrap()).unwrap();
        assert_eq!(
            s.line_points(),
            if to.y == 3 {
                (to, pt(3, 4))
            } else {
                (pt(3, 4), to)
            }
        );
    }
}

#[test]
fn a_network_definition_can_also_place_a_shared_lan_without_starting_a_wire() {
    let (mut app, ctx, _) = wire_fixture();
    net_fixture::register(&mut app.ws.editor, "管理系");
    app.switch_mode(&ctx, Mode::Logical);
    app.lib.query = "管理系".into();
    let pos = label_position(&mut app, &ctx, "管理系", |p| p.x < 270.);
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
    click_label(&mut app, &ctx, "この定義でLANを横線で描く", |_| true);
    assert_eq!(app.tool, Tool::Draw(Kind::Segment));
    let at = app.view.map.unwrap().point(pt(2, 20));
    click(&mut app, &ctx, at);
    let lan = app.sheet().shapes.last().unwrap();
    assert_eq!(lan.kind, Kind::Segment);
    assert_eq!(
        app.edit().doc().preset(lan.preset.unwrap()).unwrap().name,
        "管理系"
    );
    assert!(app.lib.style.is_none() && app.view.wire.is_none());
}

#[test]
fn the_next_wire_reuses_a_local_standard_only_with_its_speed_and_medium() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    let mut wire = Link::new(a, b);
    wire.relation = Relation::Physical;
    wire.attrs = [
        ("speed".into(), "10GbE".into()),
        ("medium".into(), "MMF".into()),
        ("standard".into(), "個別規格".into()),
    ]
    .into();
    assert!(app.exec(Command::AddLink { link: wire }));
    let before = app.edit().snapshot();
    choose_wire(&mut app, &ctx, "10GbE MMF 個別規格");
    wire_details(&mut app, &ctx);
    for (key, changed, original) in [("速度", "25GbE", "10GbE"), ("媒体", "SMF", "MMF")] {
        type_network_input(&mut app, &ctx, key, changed);
        let proposal = app.proposed_link(c.clone(), d.clone(), PathMode::Orthogonal);
        assert!(!proposal.attrs.contains_key("standard"), "{key}");
        assert!(!app.wiring_title().unwrap().contains("個別規格"));
        type_network_input(&mut app, &ctx, key, original);
        let proposal = app.proposed_link(c.clone(), d.clone(), PathMode::Orthogonal);
        assert_eq!(proposal.attrs["standard"], "個別規格");
        assert_eq!(app.edit().snapshot(), before);
    }
}

fn edit_physical_field(app: &mut App, ctx: &Context, label: &str, value: &str) {
    let field = label_position(app, ctx, label, |p| p.x > 1100.);
    click(app, ctx, field + vec2(82., 0.));
    draw_ui(
        app,
        ctx,
        vec![
            pressed(eg::Key::A, eg::Modifiers::COMMAND),
            eg::Event::Text(value.into()),
            pressed(eg::Key::Enter, Default::default()),
        ],
    );
}

#[test]
fn inherited_standard_tracks_inspector_and_reuse_without_creating_a_definition() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    let mut wire = Link::new(a, b);
    wire.relation = Relation::Physical;
    wire.preset = Some(
        app.edit()
            .doc()
            .presets
            .iter()
            .find(|p| p.name == "10G SR")
            .unwrap()
            .id,
    );
    let id = wire.id;
    assert!(app.exec(Command::AddLink { link: wire }));
    app.objects(vec![id], None);
    let before = app.edit().snapshot();
    edit_physical_field(&mut app, &ctx, "媒体", "SMF");
    assert!(app.dialog.is_none());
    assert_eq!(app.sheet().link(id).unwrap().attrs["standard"], "");
    edit_physical_field(&mut app, &ctx, "媒体", "MMF");
    assert_eq!(app.edit().snapshot(), before);
    edit_physical_field(&mut app, &ctx, "速度", "25GbE");
    assert!(app.dialog.is_none());
    let doc = app.edit().doc();
    let changed = app.sheet().link(id).unwrap();
    assert_eq!(changed.attrs["standard"], "");
    assert!(render::link_label(doc, changed).contains("25 GbE"));
    choose_wire(&mut app, &ctx, "25GbE MMF");
    let next = app.proposed_link(c, d, PathMode::Orthogonal);
    assert_eq!(next.attrs["speed"], "25GbE");
    assert_eq!(next.attrs["medium"], "MMF");
    assert!(!next.attrs.contains_key("standard"));
    assert_eq!(app.edit().doc().presets, before.presets);
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn sample_wire_standard_can_be_removed_or_kept_before_changing_speed() {
    for action in ["規格を外す", "規格を残す", "キャンセル"] {
        let mut app = App {
            ws: Workspace::from_example("network").unwrap(),
            ..Default::default()
        };
        let ctx = Context::default();
        install(&ctx);
        app.switch_mode(&ctx, Mode::Physical);
        let before = app.edit().snapshot();
        let id = app.sheet().links[0].id;
        app.objects(vec![id], None);
        edit_physical_field(&mut app, &ctx, "速度", "25GbE");
        assert!(app.dialog.is_some(), "a local standard needs review");
        assert_eq!(app.edit().snapshot(), before);
        label_position(&mut app, &ctx, "10GBASE-SR", |p| p.x < 1100.);
        click_label(&mut app, &ctx, action, |p| p.x < 1100.);
        if action != "キャンセル" {
            let expected = (action == "規格を残す").then_some("10GBASE-SR");
            let doc = storage::decode(&storage::encode(app.edit().doc()).unwrap()).unwrap();
            let sheet = &doc.sheets[0];
            assert_eq!(sheet.links[0].attrs["speed"], "25GbE");
            assert_eq!(&sheet.links[1..], &before.sheets[0].links[1..]);
            let uses = library::networks::sheet_uses(&doc, sheet, Category::Physical);
            let row = uses.iter().find(|u| u.ids.contains(&id)).unwrap();
            assert_eq!(row.draft.attribute("standard"), expected);
            let entries = doc.legend_candidates(sheet, &[id]);
            assert_eq!(
                doc.entry_info(&entries[0]).0.contains("10GBASE-SR"),
                expected.is_some()
            );
            app.history(false);
        }
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn wire_tracking_and_speed_options_remain_local_to_their_target() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    let mut logical = Link::new(a, b);
    logical.relation = Relation::Network;
    logical.attrs.insert("vlan".into(), "20".into());
    let id = logical.id;
    app.exec(Command::AddLink { link: logical });
    app.objects(vec![id], None);
    let old = app.edit().snapshot();
    let before = netcad::export::svg(&app.scene(), &old).unwrap();
    let (p, q) = wire_points(&app, &c, &d);
    choose_wire(&mut app, &ctx, "10GbE");
    click(&mut app, &ctx, p);
    let out = draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(q)]);
    let badge = out
        .shapes
        .iter()
        .find_map(|s| {
            if let eg::Shape::Text(t) = &s.shape
                && t.galley.text().starts_with("物理配線  10GbE")
            {
                return Some(eg::Rect::from_min_size(t.pos, t.galley.size()).expand(8.));
            }
            None
        })
        .unwrap();
    assert!(!badge.contains(q));
    assert_eq!(Some(id), app.single());
    assert_eq!(app.edit().snapshot(), old);
    assert_eq!(netcad::export::svg(&app.scene(), &old).unwrap(), before);
    click(&mut app, &ctx, q);
    let speed = label_position(&mut app, &ctx, "速度", |p| p.x > 1100.);
    let arrow = pos2(app.view.map.unwrap().zone.right() + 242., speed.y);
    click(&mut app, &ctx, arrow);
    click_label(&mut app, &ctx, "25GbE", |p| p.x > 1100.);
    let changed = app.sheet().links[1].preset.unwrap();
    assert_eq!(
        app.edit().doc().preset(changed).unwrap().attrs["speed"],
        "25GbE"
    );
    assert_eq!(app.sheet().links[0].attrs["vlan"], "20");
    let speed = label_position(&mut app, &ctx, "速度", |p| p.x > 1100.);
    click(&mut app, &ctx, speed + vec2(82., 0.));
    draw_ui(
        &mut app,
        &ctx,
        vec![
            pressed(eg::Key::A, eg::Modifiers::COMMAND),
            eg::Event::Text("40GbE".into()),
            pressed(eg::Key::Enter, Default::default()),
        ],
    );
    assert_eq!(app.sheet().links[1].attrs["speed"], "40GbE");
    assert_eq!(
        app.edit().doc().preset(changed).unwrap().attrs["speed"],
        "25GbE"
    );
    click_label(&mut app, &ctx, "定義の値に戻す", |p| p.x > 1100.);
    assert!(!app.sheet().links[1].attrs.contains_key("speed"));
}

#[test]
fn add_vm_to_selected_pg_from_inspector_and_retarget_then_save() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    click_label(&mut app, &ctx, "論理構成図", |p| p.y < 54.);
    click_label(&mut app, &ctx, "図形・機器・配線を検索", |p| {
        p.x < 270.
    });
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("ESXi".into())]);
    let label = label_position(&mut app, &ctx, "ESXi 内部ネットワーク", |p| {
        p.x < 270.
    });
    let blank = label_position(&mut app, &ctx, "ESXi ホスト", |p| p.x < 270.);
    assert!(label.y < blank.y);
    click(&mut app, &ctx, label);
    let at = app.view.map.unwrap().point(pt(1, 1));
    click(&mut app, &ctx, at);
    let owner = app.single().unwrap();
    let before = app.edit().snapshot();
    click_label(&mut app, &ctx, "VM を追加", |p| p.x > 1080.);
    click_label(&mut app, &ctx, "PG-業務  /  VLAN 20", |p| p.x > 830.);
    let new = app.single().unwrap();
    assert_eq!(app.sheet().shape(new).unwrap().parent, Some(owner));
    let nic = app.sheet().children(new).next().unwrap().id;
    let target = |app: &App| {
        app.sheet()
            .links
            .iter()
            .find(|l| l.start.owner() == Some(nic))
            .unwrap()
            .end
            .owner()
            .unwrap()
    };
    let first = target(&app);
    assert_eq!(app.sheet().shape(first).unwrap().attrs["vlan"], "20");
    let connected = app.edit().snapshot();
    click_label(&mut app, &ctx, "PG-業務  /  VLAN 20", |p| p.x > 1100.);
    click_label(&mut app, &ctx, "PG-管理  /  VLAN 10", |p| p.x > 830.);
    assert_eq!(app.sheet().shape(target(&app)).unwrap().attrs["vlan"], "10");
    app.history(false);
    assert_eq!(app.edit().snapshot(), connected);
    let path = dir.path().join("ESXi.ncad");
    app.ws.save_as(&path, None).unwrap();
    let (again, _) = Workspace::open(&path).unwrap();
    assert_eq!(again.editor.snapshot(), connected);
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
    app.objects(vec![owner], None);
    click_label(&mut app, &ctx, "VM を追加", |p| p.x > 1080.);
    click_label(&mut app, &ctx, "未接続で追加", |p| p.x > 830.);
    assert_eq!(app.sheet().links, before.sheets[0].links);
    assert_eq!(app.sheet().shapes.len(), before.sheets[0].shapes.len() + 2);
}

#[test]
fn registering_the_host_with_a_selected_descendant_keeps_the_hosts_actions() {
    let dir = tempdir().unwrap();
    let (mut app, _) = isolated(dir.path());
    let source = app
        .catalog
        .all
        .parts
        .iter()
        .find(|p| p.name() == "ESXi 内部ネットワーク")
        .unwrap()
        .id();
    app.place_part(source, pt(1, 1), None);
    let host = app.single().unwrap();
    let guest = app
        .sheet()
        .children(host)
        .find(|s| s.name == "VM-01")
        .unwrap()
        .id;
    let nic = app.sheet().children(guest).next().unwrap().id;
    let original = app.sheet().shape(host).unwrap();
    let name = original.name.clone();
    let candidates = app
        .catalog
        .all
        .get(original.part.unwrap())
        .unwrap()
        .additions
        .clone();
    assert!(!candidates.is_empty());
    for ids in [
        vec![guest, host],
        vec![host, guest],
        vec![nic, host],
        vec![host],
    ] {
        app.objects(ids, None);
        app.register_selection();
        let Some(Dialog::Library(LibraryAction::Register { part, .. })) = app.dialog.take() else {
            panic!("登録画面がありません")
        };
        assert_eq!(part.name(), name);
        assert_eq!(part.additions, candidates);
        assert!(part.connection.is_none());
        part.validate().unwrap();
    }
}

#[test]
fn inserting_a_large_assembly_off_center_and_recapturing_its_guest() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    let part = app
        .catalog
        .all
        .parts
        .iter()
        .find(|p| p.name() == "ESXi 内部ネットワーク")
        .unwrap()
        .id();
    app.place_part(part, pt(12, 10), None);
    for _ in 0..3 {
        draw_ui(&mut app, &ctx, vec![]);
    }
    let map = app.view.map.unwrap();
    let host = app.sheet().shape(app.single().unwrap()).unwrap();
    assert!(map.zone.contains_rect(map.rect(host.bounds.into())));
    let guest = app
        .sheet()
        .children(host.id)
        .find(|s| s.name == "VM-01")
        .unwrap()
        .id;
    app.objects(vec![guest], None);
    app.register_selection();
    let Some(Dialog::Library(LibraryAction::Register { part, .. })) = &app.dialog else {
        panic!("登録画面がありません")
    };
    let hint = part.connection.as_ref().unwrap();
    assert_eq!(part.drawing.shape(hint.source).unwrap().name, "vNIC0");
    assert_eq!(hint.action, "VM を追加");
    part.validate().unwrap();
}

fn esxi_guest(dir: &std::path::Path) -> (App, Context, Id) {
    let (mut app, ctx) = isolated(dir);
    app.switch_mode(&ctx, Mode::Logical);
    let part = app
        .catalog
        .all
        .parts
        .iter()
        .find(|p| p.name() == "ESXi 内部ネットワーク")
        .unwrap()
        .id();
    app.place_part(part, pt(2, 2), None);
    let vm = app
        .sheet()
        .shapes
        .iter()
        .find(|s| s.name == "VM-01")
        .unwrap()
        .id;
    (app, ctx, vm)
}

#[test]
fn guest_adapters_can_be_identified_and_connected_individually() {
    let dir = tempdir().unwrap();
    let (mut app, ctx, vm) = esxi_guest(dir.path());
    let right = |p: Pos2| p.x > 1100.;
    app.objects(vec![vm], None);
    for _ in 0..2 {
        click_label(&mut app, &ctx, "部品を追加", right);
        click_label(&mut app, &ctx, "仮想 NIC", |p| p.x > 800.);
        app.objects(vec![vm], None);
    }
    let nics: Vec<_> = app.sheet().children(vm).cloned().collect();
    assert_eq!(
        nics.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(),
        ["vNIC0", "vNIC1", "vNIC2"]
    );
    let before = app.edit().snapshot();
    let second = label_position(&mut app, &ctx, "vNIC1 の接続先", right);
    let third = label_position(&mut app, &ctx, "vNIC2 の接続先", right);
    click_label(&mut app, &ctx, "未接続", |p| {
        right(p) && (second.y..third.y).contains(&p.y)
    });
    click_label(&mut app, &ctx, "PG-管理  /  VLAN 10", |p| p.x > 830.);
    let after = app.sheet();
    let target = |id| {
        after
            .links
            .iter()
            .find(|l| l.start.owner() == Some(id))
            .and_then(|l| l.end.owner())
            .map(|id| after.shape(id).unwrap().name.as_str())
    };
    assert_eq!(target(nics[0].id), Some("PG-業務"));
    assert_eq!(target(nics[1].id), Some("PG-管理"));
    assert_eq!(target(nics[2].id), None);
    // There is one clear column between the third adapter and the VM
    // outline. Use it instead of hiding a bend on the frame.
    let new = after.links.last().unwrap();
    let lane = &new.route.points;
    // Excel can keep the connector attached to a side's midpoint.
    let r = nics[1].bounds;
    assert_eq!(lane[0], Side::Bottom.point(r, r.w / 2));
    let edge = after.shape(vm).unwrap().bounds.right();
    let columns: Vec<_> = lane
        .windows(2)
        .filter(|ab| ab[0].x == ab[1].x)
        .map(|ab| ab[0].x)
        .collect();
    assert!(
        columns
            .iter()
            .any(|&x| x > nics[2].bounds.right() && x < edge),
        "{lane:?}"
    );
    assert!(!columns.contains(&edge), "{lane:?}");
    for wire in &after.links {
        assert!(!wire.route.unresolved, "{:?}", wire.route);
    }
    app.history(false);
    assert_eq!(before, app.edit().snapshot());
}

#[test]
fn matching_adapter_names_show_their_locations_without_renaming_either_one() {
    let dir = tempdir().unwrap();
    let (mut app, ctx, vm) = esxi_guest(dir.path());
    let mut shape = app.sheet().children(vm).next().unwrap().clone();
    shape.id = Id::new_v4();
    shape.bounds.x += 9;
    assert!(app.exec(Command::AddShape { shape }));
    let before = app.edit().snapshot();
    app.objects(vec![vm], None);
    let labels = labels_in(&mut app, &ctx, |p| p.x > 1100.);
    for nic in app.sheet().children(vm) {
        let address = cell_name(nic.bounds.origin());
        assert!(
            labels
                .iter()
                .any(|l| l.contains("vNIC0") && l.contains(&address)),
            "{labels:?}"
        );
    }
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn guest_adapter_reports_the_other_end_even_when_it_has_no_device() {
    assert_eq!(actions::grid_address(pt(COLS, 0)), "XFD1 右上");
    assert_eq!(actions::grid_address(pt(0, ROWS)), "A1048576 左下");
    assert_eq!(actions::grid_address(pt(COLS, ROWS)), "XFD1048576 右下");
    let dir = tempdir().unwrap();
    let (mut app, ctx, vm) = esxi_guest(dir.path());
    let nic = app.sheet().children(vm).next().unwrap().id;
    let mut wire = app
        .sheet()
        .links
        .iter()
        .find(|l| l.start.owner() == Some(nic))
        .unwrap()
        .clone();
    let parent = Link::new(Endpoint::free(3, 46), Endpoint::free(20, 46));
    let id = parent.id;
    assert!(app.exec(Command::AddLink { link: parent }));
    let tap = app.sheet().link(id).unwrap().tap_at(pt(12, 46)).unwrap();
    app.objects(vec![vm], None);
    for (end, label) in [
        (tap, "配線の途中  M47"),
        (Endpoint::free(22, 46), "未接続  W47"),
    ] {
        wire.end = end;
        assert!(app.exec(Command::UpdateLink { link: wire.clone() }));
        let before = app.edit().snapshot();
        label_position(&mut app, &ctx, label, |p| p.x > 1100.);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn trunk_editor_previews_the_label_then_updates_only_one_wire() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    net_fixture::register(&mut app.ws.editor, "業務系");
    let mut v = app
        .edit()
        .doc()
        .presets
        .iter()
        .find(|p| p.name == "業務系")
        .unwrap()
        .clone();
    v.attrs.insert("vlan".into(), "20".into());
    let id = v.id;
    assert!(app.exec(Command::UpdatePreset {
        preset: v,
        confirm: true
    }));
    app.connect(c, d, PathMode::Orthogonal);
    app.connect(a, b, PathMode::Orthogonal);
    click_label(&mut app, &ctx, "トランク", |p| p.x > 1080.);
    let before = app.edit().snapshot();
    for accept in [false, true] {
        click_label(&mut app, &ctx, "詳細…", |p| p.x > 1080.);
        click_label(&mut app, &ctx, "業務系  VLAN 20", |p| p.x > 400.);
        label_position(&mut app, &ctx, "VLAN 20", |p| p.x > 400.);
        assert_eq!(app.edit().snapshot(), before);
        click_label(
            &mut app,
            &ctx,
            if accept { "適用" } else { "キャンセル" },
            |_| true,
        );
        if !accept {
            assert_eq!(app.edit().snapshot(), before);
        }
    }
    assert_eq!(app.sheet().shapes, before.sheets[0].shapes);
    assert_eq!(app.sheet().links[0], before.sheets[0].links[0]);
    assert_eq!(app.sheet().links[1].trunk, vec![id]);
    assert_eq!(app.sheet().links[1].route, before.sheets[0].links[1].route);
    click_label(&mut app, &ctx, "詳細…", |p| p.x > 1080.);
    click_label(&mut app, &ctx, "選択をすべて解除", |_| true);
    click_label(&mut app, &ctx, "適用", |_| true);
    assert_eq!(app.edit().snapshot(), before);
    app.history(false);
    assert_eq!(app.sheet().links[1].trunk, vec![id]);
}
#[test]
fn distant_lag_has_two_real_click_targets_and_one_membership_editor() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.prefs.mode = Mode::Physical;
    app.prefs.zoom = 1.;
    app.view.fit = false;
    for x in [4, 26, 16] {
        app.connect(
            Endpoint::free(x, 3),
            Endpoint::free(x, 16),
            PathMode::Orthogonal,
        );
    }
    let keep = app.sheet().links.clone();
    app.objects(keep[..2].iter().map(|l| l.id).collect(), None);
    app.bundle(Kind::Lag);
    click_label(&mut app, &ctx, "作成", |_| true);
    let id = app.single().unwrap();
    for _ in 0..3 {
        draw_ui(&mut app, &ctx, vec![]);
    }
    let scene = app.scene();
    let group = scene.items.iter().find(|i| i.id == id).unwrap();
    let map = app.view.map.unwrap();
    let mid = map.rect(group.bounds).center() - eg::vec2(50., 0.);
    assert_eq!(map.hit(app.sheet(), &scene, &[], mid), canvas::Hit::Cell);
    let markers: Vec<_> = group.bundle_frames().collect();
    assert_eq!(markers.len(), 2);
    for (wire, frame) in keep.iter().zip(&markers) {
        app.objects(vec![wire.id], None);
        assert!(
            map.zone.contains_rect(map.rect(*frame)),
            "{map:?} {frame:?}"
        );
        assert_eq!(
            map.hit(app.sheet(), &scene, &[], map.rect(*frame).center()),
            canvas::Hit::Object(id)
        );
        assert_eq!(
            map.hit(app.sheet(), &scene, &[wire.id], map.rect(*frame).center()),
            canvas::Hit::Object(id)
        );
        click(&mut app, &ctx, map.rect(*frame).center());
        assert_eq!(app.single(), Some(id));
        label_position(&mut app, &ctx, "各リンクに表示", |p| p.x > 1080.);
    }
    app.objects(vec![keep[1].id], None);
    let p = map.rect(markers[1]).center();
    let q = p + eg::vec2(24., 48.);
    draw_ui(
        &mut app,
        &ctx,
        vec![eg::Event::PointerMoved(p), pointer(p, true)],
    );
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(q)]);
    draw_ui(&mut app, &ctx, vec![pointer(q, false)]);
    let moved = app.sheet().shape(id).unwrap();
    assert!(moved.manual_bundle);
    assert!(map.rect(moved.bounds.into()).contains(q));
    click_label(&mut app, &ctx, "自動配置に戻す", |p| p.x > 1080.);
    assert!(!app.sheet().shape(id).unwrap().manual_bundle);
    assert_eq!(
        app.scene()
            .items
            .iter()
            .find(|i| i.id == id)
            .unwrap()
            .bundle_frames()
            .count(),
        2
    );
    click_label(&mut app, &ctx, "LAG を解除", |p| p.x > 1080.);
    assert!(app.sheet().shape(id).is_err());
    assert_eq!(app.sheet().links, keep);
    app.history(false);
    assert_eq!(
        app.sheet().shape(id).unwrap().members,
        vec![keep[0].id, keep[1].id]
    );
}

#[test]
fn vds_actions_pick_the_shared_group_and_only_edit_the_selected_proxy() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.ws = Workspace::from_example("vsphere").unwrap();
    app.prefs.mode = Mode::Logical;
    let host = app
        .sheet()
        .shapes
        .iter()
        .find(|s| s.name == "ESXi-02")
        .unwrap()
        .id;
    let pg = app
        .sheet()
        .shapes
        .iter()
        .find(|s| s.name == "dPG-基幹")
        .unwrap()
        .id;
    let proxy = app
        .sheet()
        .children(host)
        .find(|s| s.name == "プロキシスイッチ")
        .unwrap()
        .id;
    app.objects(vec![host], None);
    let before = app.edit().snapshot();
    click_label(&mut app, &ctx, "VM を追加", |p| p.x > 1080.);
    click_label(&mut app, &ctx, "dPG-基幹  /  VLAN 30", |p| p.x > 840.);
    assert_eq!(app.sheet().links.last().unwrap().end.owner(), Some(pg));
    assert_eq!(
        app.sheet().shape(app.single().unwrap()).unwrap().parent,
        Some(host)
    );
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
    app.objects(vec![proxy], None);
    label_position(&mut app, &ctx, "dvUplink1 の接続先", |p| p.x > 1080.);
    let u = app
        .sheet()
        .children(proxy)
        .find(|s| s.name == "dvUplink1")
        .unwrap()
        .id;
    let mut new = app
        .sheet()
        .children(host)
        .find(|s| s.name == "vmnic0")
        .unwrap()
        .clone();
    new.id = Id::new_v4();
    new.name = "vmnic2".into();
    new.bounds = new.bounds.shifted(pt(0, 5));
    assert!(app.exec(Command::AddShape { shape: new.clone() }));
    app.objects(vec![proxy], None);
    let before = app.edit().snapshot();
    click_label(&mut app, &ctx, "vmnic0", |p| p.x > 1080.);
    click_label(&mut app, &ctx, "vmnic2", |p| p.x > 850.);
    for (l, original) in app.sheet().links.iter().zip(&before.sheets[0].links) {
        if l.start.owner() == Some(u) {
            assert_eq!(l.end.owner(), Some(new.id));
        } else if !app
            .sheet()
            .with_contents(&[host])
            .contains(&l.start.owner().unwrap())
        {
            assert_eq!(l, original);
        }
    }
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn palette_search_finds_moved_tools_by_their_visible_names() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    app.switch_mode(&ctx, Mode::Rough);
    for query in ["矢印でつなぐ", "線を引く"] {
        app.lib.query = query.to_string();
        click_label(&mut app, &ctx, "矢印でつなぐ", |p| {
            left_diagram(p) && p.y > 150.
        });
        assert_eq!(app.tool, Tool::Link(PathMode::Orthogonal));
        app.cancel();
    }
    for (query, label, kind) in [
        ("四角形", "矩形", Kind::Rectangle),
        ("領域", "領域", Kind::Region),
        ("矢印", "矢印", Kind::Arrow),
    ] {
        app.lib.query = query.to_string();
        click_label(&mut app, &ctx, label, |p| left_diagram(p) && p.y > 150.);
        assert_eq!(app.tool, Tool::Draw(kind));
        app.cancel();
    }
    app.switch_mode(&ctx, Mode::Physical);
    app.lib.query = "ブレークアウト配線".into();
    click_label(&mut app, &ctx, "分岐配線", left_diagram);
    assert!(matches!(app.dialog, Some(Dialog::Cable(_))));
}

#[test]
fn the_connector_label_fits_in_search_and_favorites_on_narrow_panes() {
    for width in [900., 1170., 1440.] {
        for favorites in [false, true] {
            let mut app = App::default();
            let ctx = Context::default();
            install(&ctx);
            app.switch_mode(&ctx, Mode::Rough);
            if favorites {
                app.prefs.favorites.push("link/Orthogonal".into());
                app.change_parts(Parts::Favorites);
            } else {
                app.lib.query = "矢印でつなぐ".into();
            }
            let size = vec2(width, 600.);
            draw_ui_size(&mut app, &ctx, size, vec![]);
            let out = draw_ui_size(&mut app, &ctx, size, vec![]);
            assert!(
                out.shapes
                    .iter()
                    .any(|s| matches!(&s.shape, eg::Shape::Text(t)
                if t.pos.x < 250. && t.pos.y > 145. && !t.galley.elided
                && t.galley.text() == "矢印でつなぐ")),
                "width={width}, favorites={favorites}"
            );
        }
    }
}

#[test]
fn rough_arrows_from_search_and_favorites_reset_physical_wiring_like_the_palette() {
    for (query, parts) in [
        ("", Parts::All),
        ("矢印でつなぐ", Parts::All),
        ("", Parts::Favorites),
    ] {
        let (mut app, ctx, [a, b, ..]) = wire_fixture();
        app.switch_mode(&ctx, Mode::Rough);
        app.lib.query = "10GbE".into();
        click_label(&mut app, &ctx, "10GbE", left_diagram);
        assert_eq!(app.active_wiring().unwrap().category, Category::Physical);
        app.prefs.favorites.push("link/Orthogonal".into());
        app.change_parts(parts);
        app.lib.query = query.into();
        click_label(&mut app, &ctx, "矢印でつなぐ", left_diagram);
        let (from, to) = wire_points(&app, &a, &b);
        click(&mut app, &ctx, from);
        click(&mut app, &ctx, to);
        let link = &app.sheet().links[0];
        assert!(link.arrow);
        assert_eq!(link.relation, Relation::Network);
        assert_eq!(link.preset, None);
        assert_eq!(app.tool, Tool::Select);
    }
}

#[test]
fn rough_palette_arrow_connects_icons_follows_moves_and_can_reverse() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.prefs.zoom = 1.;
    app.view.fit = false;
    app.switch_mode(&ctx, Mode::Rough);
    for (key, x) in [("icon-users", 3), ("icon-server", 20)] {
        let part = app
            .catalog
            .generic()
            .iter()
            .find(|p| p.aliases[0] == key)
            .unwrap()
            .id();
        app.place_part(part, pt(x, 4), None);
    }
    let (a, b) = (app.sheet().shapes[0].clone(), app.sheet().shapes[1].clone());
    app.cell(pt(0, 0), false);
    click_label(&mut app, &ctx, "矢印でつなぐ", left_diagram);
    let m = app.view.map.unwrap();
    for point in [
        pt(a.bounds.right(), a.bounds.y + 2),
        pt(b.bounds.x, b.bounds.y + 2),
    ] {
        click(&mut app, &ctx, m.point(point));
    }
    assert_eq!(app.sheet().links.len(), 1);
    let l = app.sheet().links[0].clone();
    assert_eq!((l.start.owner(), l.end.owner()), (Some(a.id), Some(b.id)));
    assert_eq!(l.relation, Relation::Network);
    let before = app.edit().snapshot();
    let arrow_count = |app: &mut App| {
        app.scene()
            .items
            .iter()
            .find(|i| i.id == l.id)
            .unwrap()
            .parts
            .iter()
            .filter(|p| {
                matches!(p.geom, render::Geometry::Line { .. })
                    && p.style.markers(false)[1].kind == MarkerKind::Arrow
            })
            .count()
    };
    assert_eq!(arrow_count(&mut app), 1);
    click_label(&mut app, &ctx, "向きを反転", |p| p.x > 1080.);
    let rev = &app.sheet().links[0];
    assert_eq!((&rev.start, &rev.end), (&l.end, &l.start));
    assert_eq!(arrow_count(&mut app), 1);
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
    app.objects(vec![l.id], None);
    let pos = label_position(&mut app, &ctx, "終点", |p| p.x > 1080.);
    click(&mut app, &ctx, pos + vec2(36., 0.));
    assert_eq!(arrow_count(&mut app), 0);
    app.history(false);
    // Drag the connected icon with the arrow still selected.
    app.objects(vec![l.id], None);
    draw_ui(&mut app, &ctx, vec![]);
    let m = app.view.map.unwrap();
    let from = m.rect(b.bounds.into()).center();
    let to = from + vec2(1., 4.) * m.step();
    draw_fast_drag(&mut app, &ctx, from, to, to, 3);
    assert_eq!(app.sheet().shapes.len(), 2);
    assert_eq!(
        app.sheet().shape(b.id).unwrap().bounds.origin(),
        b.bounds.origin().shifted(pt(1, 4))
    );
    assert_eq!(arrow_count(&mut app), 1);
    let updated = &app.sheet().links[0];
    assert_ne!(updated.route.points, l.route.points);
    assert_eq!(
        updated.route.points.last().copied(),
        Some(app.sheet().resolve(&updated.end).unwrap().0)
    );
    assert_eq!(
        storage::decode(&storage::encode(app.edit().doc()).unwrap()).unwrap(),
        *app.edit().doc()
    );
}

#[test]
fn home_templates_stay_in_the_same_places_from_every_diagram() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    let mut positions = None;
    for name in ["物理構成図", "汎用", "論理構成図"] {
        click_label(&mut app, &ctx, name, |p| p.y < 54.);
        click_label(&mut app, &ctx, "ホーム", |p| p.y < 54.);
        assert_eq!(app.prefs.mode, Mode::Table);
        let now = [
            "構成テンプレート",
            "汎用",
            "物理構成図",
            "論理構成図",
            "vSphere",
            "Hyper-V",
            "ONTAP",
        ]
        .map(|part| label_position(&mut app, &ctx, part, left_diagram));
        assert_eq!(*positions.get_or_insert(now), now);
        for (tab, example) in [
            ("論理構成図", "拠点間 VPN"),
            ("汎用", "負荷分散と DB"),
            ("物理構成図", "冗長ネットワーク"),
        ] {
            click_label(&mut app, &ctx, tab, left_diagram);
            label_position(&mut app, &ctx, example, left_diagram);
            assert_eq!(app.prefs.mode, Mode::Table);
        }
    }
    assert!(app.sheet().empty());
}

#[test]
fn home_reveals_physical_templates_and_prefers_tor_over_storage() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    click_label(&mut app, &ctx, "物理構成図", |p| p.y < 54.);
    click_label(&mut app, &ctx, "ホーム", |p| p.y < 55.);
    click_label(&mut app, &ctx, "物理構成図", left_diagram);
    for _ in 0..26 {
        draw_ui(&mut app, &ctx, vec![]);
    }
    for name in [
        "冗長ネットワーク",
        "サーバーと ToR",
        "LAG と 802.1Q トランク",
    ] {
        label_position(&mut app, &ctx, name, |p| p.x < 270.);
    }
    click_label(&mut app, &ctx, "図形・機器・配線を検索", |p| {
        p.x < 270.
    });
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("ToR".into())]);
    let tor = label_position(&mut app, &ctx, "サーバーと ToR", |p| p.x < 270.);
    // Substring matches such as "storage" remain available, below actual names.
    let other = label_position(&mut app, &ctx, "共有データストア", |p| p.x < 270.);
    assert!(tor.y < other.y && tor.y < 240., "{tor:?} {other:?}");
    click(&mut app, &ctx, tor);
    let pos = app.view.map.unwrap().point(pt(2, 2));
    click(&mut app, &ctx, pos);
    assert_eq!(app.sheet().links.len(), 4);
}

#[test]
fn shift_release_in_the_same_frame_keeps_both_links_for_lag() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.prefs.mode = Mode::Physical;
    app.view.fit = false;
    for x in [4, 26, 16] {
        app.connect(
            Endpoint::free(x, 3),
            Endpoint::free(x, 16),
            PathMode::Orthogonal,
        );
    }
    app.cell(pt(0, 0), false);
    draw_ui(&mut app, &ctx, vec![]);
    let map = app.view.map.unwrap();
    click(&mut app, &ctx, map.point(pt(4, 8)));
    assert_eq!(app.single(), Some(app.sheet().links[0].id));
    let pos = map.point(pt(26, 8));
    for pressed in [true, false] {
        draw_ui(
            &mut app,
            &ctx,
            vec![
                eg::Event::PointerMoved(pos),
                eg::Event::PointerButton {
                    pos,
                    button: eg::PointerButton::Primary,
                    pressed,
                    modifiers: eg::Modifiers::SHIFT,
                },
            ],
        );
    }
    assert_eq!(
        app.selection.ids(),
        &[app.sheet().links[0].id, app.sheet().links[1].id]
    );
    click_label(&mut app, &ctx, "LAG を作成…", |p| p.x > 1070.);
    click_label(&mut app, &ctx, "作成", |_| true);
    assert_eq!(
        app.scene()
            .items
            .iter()
            .find(|i| i.id == app.single().unwrap())
            .unwrap()
            .bundle_frames()
            .count(),
        2
    );
}

#[test]
fn wiring_drag_adjusts_existing_stroke_and_click_creates_a_live_branch() {
    for selected in [true, false] {
        let (mut app, ctx, _) = wire_fixture();
        let map = app.view.map.unwrap();
        let link = Link::new(Endpoint::free(1, 21), Endpoint::free(19, 21));
        let id = link.id;
        assert!(app.exec(Command::AddLink { link }));
        if selected {
            app.objects(vec![id], None);
        }
        let speed = app
            .edit()
            .doc()
            .presets
            .iter()
            .find(|p| p.name == "10GbE")
            .unwrap()
            .id;
        app.start_connection(speed);
        let from = map.point(pt(10, 21));
        let to = map.point(pt(10, 23));
        assert!(map.zone.contains(to));
        wire_button(&mut app, &ctx, from, true);
        draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(to)]);
        let (_, draft) = app.edit().wire_preview().unwrap();
        let predicted = draft.sheets[0].link(id).unwrap().route.clone();
        assert_eq!(
            app.sheet().link(id).unwrap().route.points,
            vec![pt(1, 21), pt(19, 21)]
        );
        wire_button(&mut app, &ctx, to, false);
        assert_eq!(app.sheet().links.len(), 1);
        assert_eq!(app.sheet().link(id).unwrap().route, predicted);
        assert!(predicted.points.iter().any(|p| p.y == 23));
        assert_eq!(app.lib.style, Some(speed));
        click(&mut app, &ctx, to);
        assert_eq!(
            app.view.wire.as_ref().and_then(Endpoint::tap_link),
            Some(id)
        );
        click(&mut app, &ctx, map.point(pt(10, 26)));
        assert_eq!(app.sheet().links.len(), 2);
        assert_eq!(app.sheet().links[1].start.tap_link(), Some(id));
        assert_eq!(app.sheet().links[1].preset, Some(speed));
        assert_eq!(app.lib.style, Some(speed));
        escape(&mut app, &ctx);
        assert_eq!(app.tool, Tool::Select);
    }
}

fn switches_three_rows_apart(zoom: f32) -> (App, Context, Endpoint, Endpoint) {
    let mut app = App::default();
    app.prefs.mode = Mode::Logical;
    app.prefs.zoom = zoom;
    app.view.fit = false;
    app.view.offset = Vec2::ZERO;
    let ctx = Context::default();
    install(&ctx);
    let mut top = Shape::new(Kind::Device, "L3 SW-01", rect(7, 16, 13, 4));
    top.container = true;
    let bottom = Shape::new(Kind::Device, "SW-01", rect(7, 23, 13, 4));
    let a = top.anchor_at(pt(13, 20));
    let b = bottom.anchor_at(pt(13, 23));
    assert!(app.batch(vec![
        Command::AddShape { shape: top },
        Command::AddShape { shape: bottom },
    ]));
    draw_ui(&mut app, &ctx, vec![]);
    (app, ctx, a, b)
}

#[test]
fn selection_never_suggests_wiring_on_an_edge_and_line_tool_still_snaps() {
    let (mut app, ctx, a, b) = switches_three_rows_apart(1.);
    let (from, to) = wire_points(&app, &a, &b);
    let center = app.view.map.unwrap().point(pt(13, 25));
    let original = app.edit().snapshot();
    let out = draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(center)]);
    assert_eq!(out.platform_output.cursor_icon, eg::CursorIcon::Move);
    let dot = |out: &eg::FullOutput, at: Pos2, radius: f32| {
        out.shapes.iter().any(|s|
        matches!(&s.shape, eg::Shape::Circle(c) if c.center.distance(at) < 0.1 && c.radius == radius)
    )
    };
    assert!(!dot(&out, to, 4.));
    let near = from + vec2(3., -1.);
    let out = draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(near)]);
    assert_ne!(out.platform_output.cursor_icon, eg::CursorIcon::Crosshair);
    assert!(!dot(&out, from, 5.));
    assert_eq!(app.edit().snapshot(), original);
    drag_between(&mut app, &ctx, near, from - vec2(0., 32.));
    assert!(app.sheet().links.is_empty());
    assert!(app.view.wire.is_none());
    assert_ne!(app.edit().snapshot(), original);
    app.history(false);
    assert_eq!(app.edit().snapshot(), original);
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    drag_between(&mut app, &ctx, near, to);
    assert_eq!(app.sheet().links.len(), 1);
    let link = &app.sheet().links[0];
    assert_eq!((&link.start, &link.end), (&a, &b));
    assert_eq!(link.relation, Relation::Network);
    assert_eq!(app.single(), Some(link.id));
    assert_eq!(app.tool, Tool::Select);
    draw_ui(&mut app, &ctx, vec![]);
    assert!(app.view.inspector_open);
    app.history(false);
    assert_eq!(app.edit().snapshot(), original);
}

#[test]
fn snapped_edge_attaches_at_n24_in_the_guide_and_on_release() {
    for zoom in [0.65, 1., 1.2] {
        let (mut app, ctx, a, b) = switches_three_rows_apart(zoom);
        let (p, q) = wire_points(&app, &a, &b);
        let m = app.view.map.unwrap();
        // Still in the same grid cell's snap radius, outside the old 6pt hit box.
        let just_outside = q - vec2(0., m.step() * 0.45);
        assert_eq!(m.snap(just_outside), pt(13, 23));
        app.use_tool(Tool::Link(PathMode::Orthogonal));
        click(&mut app, &ctx, p);
        draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(just_outside)]);
        let (_, doc) = app.edit().wire_preview().unwrap();
        let preview = doc.sheets[0].links[0].clone();
        assert_eq!(preview.end, b, "{zoom} {:?}", preview.route);
        assert!(!preview.route.unresolved);
        assert_eq!(preview.route.points, [pt(13, 20), pt(13, 23)]);
        click(&mut app, &ctx, just_outside);
        assert_eq!(app.sheet().links[0], preview);
        app.use_tool(Tool::Select);
        app.objects(vec![b.owner().unwrap()], None);
        app.move_selection(pt(0, 2));
        assert_eq!(app.sheet().links[0].route.points.last(), Some(&pt(13, 25)));
        app.history(false);
        app.history(false);
        app.use_tool(Tool::Link(PathMode::Orthogonal));
        drag_between(&mut app, &ctx, p, just_outside);
        assert_eq!(app.sheet().links[0].end, b);
        let scene = app.scene();
        assert_eq!(
            m.target(app.sheet(), &scene, m.point(pt(12, 22))),
            Endpoint::free(12, 22)
        );
    }
}

#[test]
fn snapped_port_beats_the_frame_when_approaching_from_outside() {
    let (mut app, _, [first, ..]) = wire_fixture();
    let scene = app.scene();
    let m = app.view.map.unwrap();
    let (at, side) = app.sheet().resolve(&first).unwrap();
    let v = match side.unwrap() {
        Side::Top => vec2(0., -1.),
        Side::Bottom => vec2(0., 1.),
        Side::Left => vec2(-1., 0.),
        Side::Right => vec2(1., 0.),
    };
    assert_eq!(
        m.target(app.sheet(), &scene, m.point(at) + v * (m.step() * 0.45)),
        first
    );
    assert!(matches!(
        m.target(app.sheet(), &scene, m.point(at) + v * (m.step() * 0.55)),
        Endpoint::Free { .. }
    ));
}

#[test]
fn status_visits_offscreen_routes_and_each_branch_until_repaired() {
    let (mut app, ctx, start, end) = switches_three_rows_apart(1.);
    let line = Link::new(start, Endpoint::free(13, 23));
    let wire = line.id;
    let cable = Breakout::new(pt(126, 97), Side::Bottom, 2, "", "").unwrap();
    let bundle = cable.id;
    let obstacle = Shape::new(Kind::Device, "壁", rect(123, 101, 6, 4));
    let block = obstacle.id;
    assert!(app.batch(vec![
        Command::AddLink { link: line },
        Command::AddShape { shape: obstacle },
        Command::AddBreakout { cable },
    ]));
    app.ws.editor.mark_saved();
    let before = app.edit().snapshot();
    let cable = &before.sheets[0].breakouts[0];
    assert!(!cable.input.route.unresolved);
    assert!(cable.outputs.iter().all(|b| b.route.unresolved));
    let scene = app.scene();
    let item = scene.items.iter().find(|part| part.id == bundle).unwrap();
    for branch in cable.ends() {
        let marked = item
            .parts
            .iter()
            .filter(|part| part.unresolved_route == Some(branch.id))
            .count();
        assert_eq!(
            marked,
            if branch.route.unresolved {
                branch.route.points.len() - 1
            } else {
                0
            }
        );
    }
    let status = |p: Pos2| p.y > 875.;
    app.view.offset = vec2(4000., 4500.);
    app.toggle_drawings();
    for (id, at, label) in [
        (wire, pt(13, 23), "配線"),
        (bundle, pt(125, 102), "出力 1"),
        (bundle, pt(127, 102), "出力 2"),
        (wire, pt(13, 23), "配線"),
    ] {
        click_label(&mut app, &ctx, "暫定経路 3", status);
        let labels = labels_in(&mut app, &ctx, status);
        assert!(labels.iter().any(|s| s.contains(label)), "{labels:?}");
        assert_eq!(app.single(), Some(id));
        assert!(!app.view.hide_drawings);
        let map = app.view.map.unwrap();
        assert!(map.zone.contains(map.point(at)));
        assert_eq!(app.edit().snapshot(), before);
        assert!(!app.ws.dirty());
    }
    let mut link = app.sheet().link(wire).unwrap().clone();
    link.end = end;
    assert!(app.exec(Command::UpdateLink { link }));
    click_label(&mut app, &ctx, "暫定経路 2", status);
    assert_eq!(app.single(), Some(bundle));
    assert!(app.exec(Command::Delete {
        ids: vec![block],
        confirm: true
    }));
    assert!(
        !labels_in(&mut app, &ctx, status)
            .iter()
            .any(|s| s.contains("暫定経路"))
    );
    app.history(false);
    click_label(&mut app, &ctx, "暫定経路 2", status);
    assert_eq!(app.single(), Some(bundle));
    assert!(app.edit().can_redo());
    app.add_sheet();
    assert!(
        !labels_in(&mut app, &ctx, status)
            .iter()
            .any(|s| s.contains("暫定経路"))
    );
}

#[test]
fn unresolved_free_end_on_a_device_can_be_attached_without_redrawing() {
    let (mut app, ctx, a, b) = switches_three_rows_apart(1.);
    let mut link = Link::new(a, Endpoint::free(13, 23));
    link.relation = Relation::Network;
    link.attrs.insert("vlan".into(), "100".into());
    let id = link.id;
    assert!(app.exec(Command::AddLink { link }));
    app.view.offset = vec2(3000., 2500.);
    let before = app.edit().snapshot();
    assert!(app.sheet().link(id).unwrap().route.unresolved);
    click_label(&mut app, &ctx, "暫定経路 1", |p| p.y > 875.);
    draw_ui(&mut app, &ctx, vec![]);
    assert_eq!(app.single(), Some(id));
    let map = app.view.map.unwrap();
    assert!(map.zone.contains(map.point(pt(13, 23))));
    assert_eq!(app.edit().snapshot(), before);
    click_label(&mut app, &ctx, "SW-01 / 上面に接続", |p| p.x > 1100.);
    let fixed = app.sheet().link(id).unwrap();
    assert_eq!(fixed.end, b);
    assert!(!fixed.route.unresolved);
    assert_eq!(fixed.attrs["vlan"], "100");
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn actual_wire_guide_uses_final_route_and_leaves_history_alone() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let (p, q) = wire_points(&app, &a, &b);
    let before = app.edit().snapshot();
    let serial = app.edit().serial();
    app.use_tool(Tool::Link(PathMode::Orthogonal));
    click(&mut app, &ctx, p);
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(q)]);
    let (_, doc) = app.edit().wire_preview().unwrap();
    let wire = doc.sheets[0].links[0].clone();
    let draft = app.view.wire_scene.clone().unwrap();
    draw_ui(
        &mut app,
        &ctx,
        vec![eg::Event::PointerMoved(q + vec2(1., 0.))],
    );
    assert!(std::sync::Arc::ptr_eq(
        &draft,
        app.view.wire_scene.as_ref().unwrap()
    ));
    assert!(wire.route.points.len() > 2);
    assert_eq!(app.edit().serial(), serial);
    assert_eq!(app.edit().doc(), before.as_ref());
    click(&mut app, &ctx, q);
    assert_eq!(app.sheet().links[0], wire);
    assert!(app.view.wire_scene.is_none());
    assert_eq!(format!("{draft:?}"), format!("{:?}", app.scene()));
    app.history(false);
    assert_eq!(app.edit().doc(), before.as_ref());
}

fn left_text(app: &mut App, ctx: &Context) -> Vec<String> {
    labels_in(app, ctx, |p| p.x < 240.)
}

fn labels_in(app: &mut App, ctx: &Context, area: impl Fn(Pos2) -> bool) -> Vec<String> {
    draw_ui(app, ctx, vec![]);
    draw_ui(app, ctx, vec![])
        .shapes
        .into_iter()
        .filter_map(|item| {
            let eg::Shape::Text(t) = item.shape else {
                return None;
            };
            let p = t.pos + t.galley.size() * 0.5;
            (area(p) && item.clip_rect.contains(p)).then(|| t.galley.text().to_owned())
        })
        .collect()
}

#[test]
fn hand_entered_networks_can_be_reused_without_a_definition_even_after_reopening() {
    for system in ["管理系", "監視専用"] {
        let (mut app, ctx, [a, b, ..]) = wire_fixture();
        app.switch_mode(&ctx, Mode::Logical);
        let mut wire = Link::new(Endpoint::free(3, 23), Endpoint::free(19, 23));
        wire.relation = Relation::Network;
        wire.name = "個別名".into();
        wire.attrs = [
            ("network".into(), system.into()),
            ("vlan".into(), "137".into()),
            ("notes".into(), "個別".into()),
        ]
        .into();
        assert!(app.exec(Command::AddLink { link: wire }));
        let mut doc = storage::decode(&storage::encode(app.edit().doc()).unwrap()).unwrap();
        if system == "監視専用" {
            doc.presets.retain(|p| p.category != Category::Network);
        }
        app.ws.editor = Editor::from_document(doc.clone()).unwrap();
        assert!(!left_text(&mut app, &ctx).iter().any(|s| s == "VLAN 未指定"));
        choose_wire(&mut app, &ctx, "VLAN 137");
        assert_eq!(app.edit().doc(), &doc);
        assert_eq!(
            app.wiring_title().unwrap(),
            format!("論理配線  {system}  VLAN 137")
        );
        for _ in 0..2 {
            app.connect(a.clone(), b.clone(), PathMode::Orthogonal);
            let drawn = app.sheet().links.last().unwrap();
            assert_eq!(drawn.relation, Relation::Network);
            assert_eq!(drawn.preset, None);
            assert_eq!(
                drawn.attrs,
                [
                    ("network".into(), system.into()),
                    ("vlan".into(), "137".into())
                ]
                .into()
            );
            assert!(drawn.name.is_empty());
        }
        assert_eq!(app.sheet().links.len(), 3);
        assert_eq!(app.edit().doc().presets, doc.presets);
        escape(&mut app, &ctx);
        assert!(app.wiring_title().is_none() && app.lib.wire.fields.is_empty());
    }
}

#[test]
fn a_subnet_alone_has_one_reusable_label_and_no_missing_vlan_message() {
    let (mut app, ctx, a, b) = switches_three_rows_apart(1.);
    let mut wire = Link::new(a, b);
    wire.relation = Relation::Network;
    let subnet = "192.0.2.0/24";
    wire.attrs.insert("subnet".into(), subnet.into());
    assert!(app.exec(Command::AddLink { link: wire }));
    wire_menu(&mut app, &ctx);
    let left = left_text(&mut app, &ctx);
    assert_eq!(left.iter().filter(|s| *s == subnet).count(), 1);
    assert!(
        !left
            .iter()
            .any(|s| matches!(s.as_str(), "用途なし" | "VLAN 未指定"))
    );
    click_label(&mut app, &ctx, subnet, |p| p.x < 250.);
    assert_eq!(
        app.wiring_title().as_deref(),
        Some("論理配線  192.0.2.0/24")
    );
    assert_eq!(app.lib.wire.fields.len(), 1);
}

#[test]
fn palette_reuses_the_subnet_but_not_endpoint_notes_and_clearing_a_vlan_is_local() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    net_fixture::register(&mut app.ws.editor, "業務系");
    app.switch_mode(&ctx, Mode::Logical);
    let p = app
        .edit()
        .doc()
        .presets
        .iter()
        .find(|p| p.name == "業務系")
        .unwrap()
        .id;
    let mut lan = Shape::new(Kind::Segment, "", rect(2, 24, 24, 1));
    lan.preset = Some(p);
    lan.show_details = true;
    lan.attrs = [
        ("vlan".into(), "100".into()),
        ("subnet".into(), "192.0.2.0/24".into()),
        ("notes".into(), "この帯だけ".into()),
    ]
    .into();
    assert!(app.exec(Command::AddShape { shape: lan }));
    let before = app.edit().snapshot();
    wire_menu(&mut app, &ctx);
    click_label(&mut app, &ctx, "192.0.2.0/24", |p| p.x < 240.);
    let link = app.proposed_link(a.clone(), b.clone(), PathMode::Orthogonal);
    assert_eq!(link.preset, Some(p));
    assert_eq!(link.attrs.len(), 2);
    assert_eq!(link.attrs["subnet"], "192.0.2.0/24");
    assert_eq!(link.attrs["vlan"], "100");
    wire_details(&mut app, &ctx);
    let field = label_position(&mut app, &ctx, "VLAN ID", |p| p.x < 240.);
    click(&mut app, &ctx, field + vec2(48., 0.));
    draw_ui(
        &mut app,
        &ctx,
        vec![
            pressed(eg::Key::A, eg::Modifiers::COMMAND),
            pressed(eg::Key::Backspace, Default::default()),
        ],
    );
    let link = app.proposed_link(a, b, PathMode::Orthogonal);
    assert_eq!(link.preset, Some(p));
    assert!(link.attrs.is_empty(), "{:?}", link.attrs);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn management_wire_variants_in_the_palette_reuse_each_vlan_without_editing_the_definition() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    net_fixture::register(&mut app.ws.editor, "管理系");
    app.switch_mode(&ctx, Mode::Logical);
    let presets = app.edit().doc().presets.clone();
    let p = presets.iter().find(|p| p.name == "管理系").unwrap().id;
    for (n, start, end) in [("100", a.clone(), b.clone()), ("200", c, d)] {
        app.start_connection(p);
        app.connect(start, end, PathMode::Orthogonal);
        let mut link = app.sheet().links.last().unwrap().clone();
        link.attrs.insert("vlan".into(), n.into());
        assert!(app.exec(Command::UpdateLink { link }));
    }
    app.cancel();
    let original = app.edit().snapshot();
    wire_menu(&mut app, &ctx);
    let labels = left_text(&mut app, &ctx);
    assert!(!labels.iter().any(|s| s == "VLAN 未指定"));
    assert_eq!(labels.iter().filter(|s| *s == "管理系").count(), 2);
    escape(&mut app, &ctx);
    for n in ["200", "100"] {
        choose_wire(&mut app, &ctx, &format!("VLAN {n}"));
        assert!(
            app.wiring_title()
                .is_some_and(|title| title.contains("管理系") && title.contains(n))
        );
        for _ in 0..2 {
            app.connect(a.clone(), b.clone(), PathMode::Orthogonal);
            let l = app.sheet().links.last().unwrap();
            assert_eq!(l.attrs["vlan"], n);
            assert_eq!(l.preset, Some(p));
        }
        escape(&mut app, &ctx);
    }
    assert_eq!(app.edit().doc().presets, presets);
    assert_eq!(&app.sheet().links[..2], original.sheets[0].links.as_slice());
    app.start_connection(p);
    app.connect(a, b, PathMode::Orthogonal);
    assert!(!app.sheet().links.last().unwrap().attrs.contains_key("vlan"));
}

#[test]
fn new_legend_previews_only_checked_rows_and_places_in_one_undo_step() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    for (name, start, end) in [("10GbE", a, b), ("25GbE", c, d)] {
        let id = app
            .edit()
            .doc()
            .presets
            .iter()
            .find(|p| p.name == name)
            .unwrap()
            .id;
        app.start_connection(id);
        app.connect(start, end, PathMode::Orthogonal);
    }
    let before = app.edit().snapshot();
    let pos = label_position(&mut app, &ctx, "凡例を挿入", |p| p.y < 52.);
    ctx.style_mut(|style| style.interaction.tooltip_delay = 0.);
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(pos)]);
    let hover = labels_in(&mut app, &ctx, |p| p.x > 730. && p.y > 43.);
    for expected in ["10GbE", "25GbE"] {
        assert!(hover.iter().any(|s| s.contains(expected)), "{hover:?}");
    }
    assert!(app.dialog.is_none());
    assert_eq!(*before, *app.edit().doc());
    click(&mut app, &ctx, pos);
    label_position(&mut app, &ctx, "凡例を挿入", |p| p.y > 52.);
    click_label(&mut app, &ctx, "25GbE", |p| p.x > 300. && p.x < 700.);
    click_label(&mut app, &ctx, "横並び", |_| true);
    assert_eq!(*before, *app.edit().doc());
    click_label(&mut app, &ctx, "配置場所を選ぶ", |_| true);
    assert_eq!(app.tool, Tool::Draw(Kind::Legend));
    assert_eq!(app.lib.legend.len(), 1);
    let at = pt(3, 19);
    let pos = app.view.map.unwrap().point(at);
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(pos)]);
    let preview = app.planned_legend(at, None);
    assert!(preview.bounds.w > 1 && preview.vertical);
    click(&mut app, &ctx, pos);
    let result = app.sheet().shapes.last().unwrap();
    assert_eq!(result.bounds, preview.bounds);
    assert_eq!(app.edit().doc().entry_info(&result.entries[0]).0, "10GbE");
    app.history(false);
    assert_eq!(*before, *app.edit().doc());
}

#[test]
fn palette_default_width_centres_on_a_grid_line_but_a_drag_sets_the_exact_size() {
    let at = pt(3, 4);
    for tool in [
        Kind::Rectangle,
        Kind::RoundRect,
        Kind::Ellipse,
        Kind::Line,
        Kind::Arrow,
        Kind::Text,
        Kind::Region,
        Kind::Device,
        Kind::Segment,
    ]
    .into_iter()
    .map(Tool::Draw)
    .chain(AutoShape::ALL.iter().copied().map(Tool::AutoShape))
    .chain([Tool::Asset(Id::new_v4())])
    {
        let r = actions::bounds(tool, at, None);
        assert_eq!(r.w % 2, 0, "{tool:?}");
        assert_eq!(r, actions::bounds(tool, at, Some(at)));
        if tool == Tool::Draw(Kind::Segment) {
            assert_eq!(actions::bounds(tool, at, Some(pt(10, 7))), rect(3, 4, 7, 1));
            assert_eq!(actions::bounds(tool, at, Some(pt(4, 13))), rect(3, 4, 1, 9));
        } else {
            assert_eq!(actions::bounds(tool, at, Some(pt(10, 7))), rect(3, 4, 7, 3));
        }
    }
}

#[test]
fn shape_gallery_and_search_create_sized_editable_objects_and_remember_the_preset() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    click_label(&mut app, &ctx, "すべての図形", |p| p.x < 270.);
    let heading = label_position(&mut app, &ctx, "四角形", |p| p.x > 190.);
    let first = heading + vec2(0., 30.);
    click(&mut app, &ctx, first);
    assert_eq!(app.tool, Tool::Draw(Kind::Rectangle));
    assert!(app.sheet().empty());
    click_label(&mut app, &ctx, "図形・機器・配線を検索", |p| {
        p.x < 270.
    });
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("ひし形".into())]);
    click_label(&mut app, &ctx, "ひし形", |p| p.x < 270.);
    let preset = Tool::AutoShape(AutoShape::Diamond);
    assert_eq!(app.tool, preset);
    let map = app.view.map.unwrap();
    let a = map.point(pt(2, 3));
    let b = map.point(pt(10, 7));
    draw_ui(
        &mut app,
        &ctx,
        vec![eg::Event::PointerMoved(a), pointer(a, true)],
    );
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(b)]);
    draw_ui(&mut app, &ctx, vec![pointer(b, false)]);
    let id = app.single().unwrap();
    let shape = app.sheet().shape(id).unwrap();
    assert_eq!(
        (shape.kind, shape.auto_shape),
        (Kind::AutoShape, Some(AutoShape::Diamond))
    );
    assert_eq!(shape.bounds, rect(2, 3, 8, 4));
    assert!(app.set_text("冗長？".into()));
    app.prefs.favorites.push("preset/diamond".into());
    app.change_parts(Parts::Favorites);
    click_label(&mut app, &ctx, "ひし形", |p| p.x < 270.);
    assert_eq!(app.tool, preset);
    assert_eq!(app.sheet().shapes.len(), 1);
}

fn drag_between(app: &mut App, ctx: &Context, from: Pos2, to: Pos2) {
    wire_button(app, ctx, from, true);
    draw_ui(app, ctx, vec![eg::Event::PointerMoved(to)]);
    wire_button(app, ctx, to, false);
}

#[test]
fn port_tooltip_explains_how_to_start_wiring_in_selection_mode() {
    let (mut app, ctx, [a, ..]) = wire_fixture();
    app.objects(vec![a.owner().unwrap()], None);
    assert_eq!(app.tool, Tool::Select);
    let label = label_position(&mut app, &ctx, "2", |p| p.x > 1150. && p.y > 150.);
    ctx.style_mut(|style| style.interaction.tooltip_delay = 0.);
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(label)]);
    let drag_key = if cfg!(target_os = "macos") {
        "Option"
    } else {
        "Alt"
    };
    assert!(
        labels_in(&mut app, &ctx, |_| true).iter().any(
            |txt| txt.contains("「線を引く」") && txt.contains(&format!("{drag_key}+ドラッグ"))
        )
    );
}

#[test]
fn copying_a_wire_shows_the_platform_modifier_in_the_status_bar() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.connect(a, b, PathMode::Orthogonal);
    let key = if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl"
    };
    let status = labels_in(&mut app, &ctx, |p| p.y > 875.);
    assert!(
        status
            .iter()
            .any(|s| s.contains(&format!("{key}+ドラッグでコピー"))),
        "{status:?}"
    );
}

#[test]
fn selection_never_draws_from_ports_and_explicit_wiring_still_connects() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let before = app.edit().snapshot();
    let (p, q) = wire_points(&app, &a, &b);
    drag_between(&mut app, &ctx, p, q);
    assert!(app.sheet().links.is_empty());
    assert!(app.view.wire.is_none());
    if app.edit().doc() != &*before {
        app.history(false);
    }
    assert_eq!(app.edit().snapshot(), before);
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    let (p, q) = wire_points(&app, &a, &b);
    drag_between(&mut app, &ctx, p, q);
    let link = &app.sheet().links[0];
    assert_eq!((&link.start, &link.end), (&a, &b));
    assert_eq!(link.relation, Relation::Physical);
}

#[test]
fn selection_resizes_from_all_eight_grips_without_drawing_wires() {
    let (mut app, ctx, _) = wire_fixture();
    let s = Shape::new(Kind::Rectangle, "", rect(20, 6, 8, 6));
    assert!(app.exec(Command::AddShape { shape: s.clone() }));
    app.objects(vec![s.id], None);
    let before = app.edit().snapshot();
    for (x, y) in [
        (-1, -1),
        (0, -1),
        (1, -1),
        (-1, 0),
        (1, 0),
        (-1, 1),
        (0, 1),
        (1, 1),
    ] {
        app.objects(vec![s.id], None);
        draw_ui(&mut app, &ctx, vec![]);
        let m = app.view.map.unwrap();
        let grip = pt(24 + x * 4, 9 + y * 3);
        let to = pt(grip.x + 2 * x, grip.y + 2 * y);
        drag_between(&mut app, &ctx, m.point(grip), m.point(to));
        assert!(app.sheet().links.is_empty(), "{x},{y}");
        let expected = rect(
            20 + x.min(0) * 2,
            6 + y.min(0) * 2,
            8 + x.abs() * 2,
            6 + y.abs() * 2,
        );
        assert_eq!(app.sheet().shape(s.id).unwrap().bounds, expected, "{x},{y}");
        app.history(false);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn wire_mode_drag_on_selected_end_reconnects_and_click_on_that_port_still_starts_another_link() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    choose_wire(&mut app, &ctx, "10GbE");
    let (p, q) = wire_points(&app, &a, &b);
    let (r, t) = wire_points(&app, &c, &d);
    drag_between(&mut app, &ctx, p, q);
    assert_eq!(app.sheet().links.len(), 1);
    let id = app.single().unwrap();
    let initial = app.edit().snapshot();
    wire_button(&mut app, &ctx, q, true);
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(t)]);
    let (_, proposed) = app.edit().wire_preview().unwrap();
    assert_eq!(proposed.sheets[0].links.len(), 1);
    assert_eq!(proposed.sheets[0].link(id).unwrap().end, d);
    wire_button(&mut app, &ctx, t, false);
    assert_eq!(app.sheet().link(id).unwrap().end, d);
    assert_eq!(app.sheet().link(id).unwrap().start, a);
    assert_eq!(app.sheet().links.len(), 1);
    click(&mut app, &ctx, t);
    assert_eq!(app.view.wire, Some(d.clone()));
    click(&mut app, &ctx, r);
    assert_eq!(app.sheet().links.len(), 2);
    assert_eq!(app.sheet().links[1].start, d);
    app.history(false);
    app.history(false);
    assert_eq!(app.edit().doc(), initial.as_ref());
}

#[test]
fn wire_mode_drag_adjusts_a_stroke_and_click_still_starts_a_branch_after_undo() {
    let (mut app, ctx, _) = wire_fixture();
    let trunk = Link::new(Endpoint::free(1, 21), Endpoint::free(19, 21));
    let id = trunk.id;
    assert!(app.exec(Command::AddLink { link: trunk }));
    choose_wire(&mut app, &ctx, "10GbE");
    let original = app.edit().snapshot();
    let m = app.view.map.unwrap();
    let start = m.point(pt(8, 21));
    drag_between(&mut app, &ctx, start, m.point(pt(8, 24)));
    assert_eq!(app.sheet().links.len(), 1);
    assert_ne!(app.edit().doc(), original.as_ref());
    app.history(false);
    assert_eq!(app.edit().doc(), original.as_ref());
    click(&mut app, &ctx, start);
    assert_eq!(
        app.view.wire.as_ref().and_then(Endpoint::tap_link),
        Some(id)
    );
}

#[test]
fn host_contents_flip_with_the_corner_handle_and_the_inspector() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.switch_mode(&ctx, Mode::Logical);
    let template = app
        .catalog
        .generic()
        .iter()
        .find(|p| p.name() == "仮想化ホスト" && p.drawing.shapes[0].container)
        .unwrap()
        .id();
    app.place_part(template, pt(3, 11), None);
    let id = app.single().unwrap();
    draw_ui(&mut app, &ctx, vec![]);
    let initial = app.sheet().shape(id).unwrap().clone();
    let map = app.view.map.unwrap();
    let h = initial.heading_box();
    let below = map.point(initial.resize_handle());
    let above = map.point(pt(initial.bounds.right(), 4));
    drag_between(&mut app, &ctx, below, above);
    let flipped = app.sheet().shape(id).unwrap();
    assert!(flipped.heading_bottom);
    assert_eq!(flipped.content_area().bottom(), h.y);
    assert_eq!(flipped.heading_box(), h);
    assert_eq!(map.point(flipped.resize_handle()), above);
    drag_between(&mut app, &ctx, above, below);
    assert_eq!(app.sheet().shape(id).unwrap(), &initial);
    for frames in [1, 2] {
        draw_fast_drag(&mut app, &ctx, below, above, below, frames);
        assert!(
            app.sheet().shape(id).unwrap().heading_bottom,
            "{frames} frames"
        );
        draw_fast_drag(&mut app, &ctx, above, below, above, frames);
        assert_eq!(app.sheet().shape(id).unwrap(), &initial);
    }
    click_label(&mut app, &ctx, "見出しの上", |p| p.x > 1100.);
    assert!(app.sheet().shape(id).unwrap().heading_bottom);
    app.history(false);
    assert_eq!(app.sheet().shape(id).unwrap(), &initial);
}

#[test]
fn paste_and_field_switch_in_one_frame_edit_just_the_intended_network_field() {
    for reverse in [false, true] {
        for after in [true, false] {
            let (mut app, ctx, _) = wire_fixture();
            app.switch_mode(&ctx, Mode::Logical);
            app.connect(
                Endpoint::free(3, 3),
                Endpoint::free(15, 3),
                PathMode::Orthogonal,
            );
            let mut fields = ["用途", "VLAN ID"]
                .map(|name| label_position(&mut app, &ctx, name, |p| p.x > 1100.) + vec2(67., 0.));
            if reverse {
                fields.reverse();
            }
            click(&mut app, &ctx, fields[0]);
            let pos = fields[1];
            let mut events = vec![
                eg::Event::PointerMoved(pos),
                pointer(pos, true),
                pointer(pos, false),
            ];
            events.insert(if after { 3 } else { 0 }, eg::Event::Paste("200".into()));
            draw_ui(&mut app, &ctx, events);
            file_action(&mut app, &ctx, "新規");
            let key = if after != reverse { "vlan" } else { "network" };
            assert_eq!(
                app.sheet().links[0].attrs,
                [(key.into(), "200".into())].into(),
                "reverse={reverse}, after={after}"
            );
        }
    }
}

#[test]
fn switching_to_vlan_during_an_ime_commit_finishes_the_network_name_only() {
    use eg::{Event, ImeEvent::*};
    let (mut app, ctx, _) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    app.connect(
        Endpoint::free(3, 3),
        Endpoint::free(15, 3),
        PathMode::Orthogonal,
    );
    let [name, vlan] = ["用途", "VLAN ID"]
        .map(|field| label_position(&mut app, &ctx, field, |p| p.x > 1100.) + vec2(67., 0.));
    click(&mut app, &ctx, name);
    draw_ui(&mut app, &ctx, vec![Event::Text("支店".into())]);
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::Ime(Enabled),
            Event::Ime(Preedit("とうきょう".into())),
        ],
    );
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::PointerMoved(vlan),
            pointer(vlan, true),
            Event::Ime(Preedit(String::new())),
            Event::Ime(Commit("東京".into())),
            Event::Ime(Disabled),
            pointer(vlan, false),
        ],
    );
    file_action(&mut app, &ctx, "新規");
    assert_eq!(
        app.sheet().links[0].attrs,
        [("network".into(), "支店東京".into())].into()
    );
}

#[test]
fn choose_vlan_before_wiring_and_adjust_only_one_wire_from_the_right() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    net_fixture::register(&mut app.ws.editor, "管理系");
    app.switch_mode(&ctx, Mode::Logical);
    let presets = app.edit().doc().presets.clone();
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    open_purposes(&mut app, &ctx);
    click_label(&mut app, &ctx, "管理系", |p| p.x < 420.);
    let active = app.active_wiring().unwrap().id;
    let field = label_position(&mut app, &ctx, "VLAN ID", |p| p.x < 270.);
    click(&mut app, &ctx, field + vec2(47., 0.));
    draw_ui(
        &mut app,
        &ctx,
        vec![
            eg::Event::Text("100".into()),
            pressed(eg::Key::Enter, Default::default()),
        ],
    );
    assert_eq!(
        app.lib.wire.fields.get("vlan").map(String::as_str),
        Some("100")
    );
    let labels = left_text(&mut app, &ctx);
    assert!(!labels.iter().any(|s| s == "VLAN 未指定"));
    assert!(!labels.iter().any(|s| s == "VLAN 100"));
    for (x, y) in [(&a, &b), (&c, &d)] {
        let (p, q) = wire_points(&app, x, y);
        click(&mut app, &ctx, p);
        click(&mut app, &ctx, q);
    }
    assert_eq!(app.sheet().links.len(), 2);
    open_wire_picker(&mut app, &ctx, "VLAN ID", false);
    assert_eq!(
        labels_in(&mut app, &ctx, |p| p.x < 500.)
            .iter()
            .filter(|s| *s == "VLAN 100  管理系")
            .count(),
        1
    );
    escape(&mut app, &ctx);
    assert!(matches!(app.tool, Tool::Link(_)));
    for link in &app.sheet().links {
        assert_eq!(link.preset, Some(active));
        assert_eq!(render::link_label(app.edit().doc(), link), "VLAN 100");
    }
    let dir = tempdir().unwrap();
    let file = dir.path().join("VLAN.ncad");
    app.ws.save_as(&file, None).unwrap();
    // Explicitly edit the last line without leaving continuous wiring.
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Num1, eg::Modifiers::CTRL)],
    );
    let rhs = label_position(&mut app, &ctx, "VLAN ID", |p| p.x > 1100.);
    click(&mut app, &ctx, rhs + vec2(63., 0.));
    draw_ui(
        &mut app,
        &ctx,
        vec![
            pressed(eg::Key::A, eg::Modifiers::COMMAND),
            eg::Event::Text("200".into()),
        ],
    );
    file_action(&mut app, &ctx, "保存");
    assert!(!app.ws.dirty());
    assert_eq!(
        storage::read(&file).unwrap().0.sheets[0].links[1].attrs["vlan"],
        "200"
    );
    let doc = app.edit().doc();
    assert_eq!(render::link_label(doc, &app.sheet().links[0]), "VLAN 100");
    assert_eq!(render::link_label(doc, &app.sheet().links[1]), "VLAN 200");
    assert_eq!(app.lib.wire.fields["vlan"], "100");
    assert_eq!(doc.presets, presets);
    app.set_text("上流回線".into());
    app.use_tool(Tool::Select);
    open_definitions(&mut app, &ctx);
    let p = &definition_table(&app)
        .used
        .iter()
        .find(|u| u.draft.attribute("vlan") == Some("200"))
        .unwrap()
        .draft;
    assert_eq!(p.name, "管理系");
    assert_eq!(p.attrs["vlan"], "200");
    assert_eq!(p.network_name(), Some("管理系"));
    assert_eq!(p.network_preview(), "管理系  VLAN 200");
}

#[test]
fn network_definition_shows_a_single_name_and_previews_the_actual_combination() {
    let (mut app, ctx, _) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    app.new_definition(&ctx, Category::Network);
    let p = &mut definition_table_mut(&mut app).additions[0];
    p.name = "検証用管理系".into();
    p.attrs.insert("vlan".into(), "222".into());
    label_position(&mut app, &ctx, "用途", |p| p.x > 320.);
    let purpose = label_position(&mut app, &ctx, "検証用管理系", |p| p.x > 320.);
    let vlan = label_position(&mut app, &ctx, "222", |p| p.x > 320.);
    assert!(vlan.x < purpose.x && (vlan.y - purpose.y).abs() < 2.);
    click_label(&mut app, &ctx, "登録", |p| p.x > 340.);
    choose_wire(&mut app, &ctx, "検証用管理系");
    assert_eq!(app.active_wiring().unwrap().attrs["vlan"], "222");
}

#[test]
fn home_opens_named_packs_and_preserves_their_physical_and_logical_templates() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    for (mode, pack, title) in [
        (Mode::Logical, "vSphere", "ESXi 内部ネットワーク"),
        (Mode::Logical, "Hyper-V", "外部（管理共有＋SET）"),
        (Mode::Logical, "ONTAP", "ONTAP 2ノード構成"),
        (Mode::Physical, "ONTAP", "FAS8700 と DS224C 3 段"),
    ] {
        app.switch_mode(&ctx, mode);
        click_label(&mut app, &ctx, "ホーム", |p| p.y < 54.);
        assert!(app.prefs.left);
        for name in [
            "汎用",
            "物理構成図",
            "論理構成図",
            "vSphere",
            "Hyper-V",
            "ONTAP",
        ] {
            label_position(&mut app, &ctx, name, |p| left_diagram(p) && p.y < 350.);
        }
        click_label(&mut app, &ctx, pack, |p| p.x < 270.);
        label_position(&mut app, &ctx, title, left_diagram);
        assert!(app.sheet().empty());
        assert_eq!(app.prefs.mode, Mode::Table);
    }
}

#[test]
fn dragging_an_attached_segment_leaves_space_to_exit_both_devices_without_backtracking() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.switch_mode(&ctx, Mode::Physical);
    let left = Shape::new(Kind::Device, "A", rect(2, 2, 8, 4));
    let right = Shape::new(Kind::Device, "B", rect(26, 2, 8, 4));
    let start = Endpoint::Anchor {
        shape: left.id,
        side: Side::Right,
        offset: 2,
    };
    let end = Endpoint::Anchor {
        shape: right.id,
        side: Side::Left,
        offset: 2,
    };
    assert!(app.batch(vec![
        Command::AddShape { shape: left },
        Command::AddShape { shape: right }
    ]));
    choose_wire(&mut app, &ctx, "10GbE");
    app.connect(start, end, PathMode::Orthogonal);
    let m = app.view.map.unwrap();
    let from = m.point(pt(18, 4));
    let to = m.point(pt(18, 10));
    drag_between(&mut app, &ctx, from, to);
    let link = &app.sheet().links[0];
    assert_eq!(link.route.via, vec![pt(11, 10), pt(25, 10)]);
    assert!(!link.route.unresolved);
    let points = &link.route.points;
    assert!(
        points.windows(2).all(|pair| pair[0].x <= pair[1].x),
        "{points:?}"
    );
    assert_eq!(app.sheet().links.len(), 1);
}

#[test]
fn a_diagonal_tap_is_painted_at_the_pointer_and_the_branch_routes_from_the_nearest_grid_point() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    let mut base = Link::new(Endpoint::free(2, 2), Endpoint::free(18, 10));
    base.mode = PathMode::Straight;
    let id = base.id;
    assert!(app.exec(Command::AddLink { link: base }));
    for zoom in [1., 1.75, 0.5] {
        app.prefs.zoom = zoom;
        app.view.fit = false;
        app.view.offset = Vec2::ZERO;
        app.use_tool(Tool::Link(PathMode::Orthogonal));
        draw_ui(&mut app, &ctx, vec![]);
        let map = app.view.map.unwrap();
        let point = map.point(pt(2, 2)) + vec2(5.4, 2.7) * map.step();
        click(&mut app, &ctx, point);
        assert_eq!(
            app.view.wire.as_ref().and_then(Endpoint::tap_link),
            Some(id)
        );
        let end = map.point(pt(7, 14));
        draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(end)]);
        let scene = app.view.wire_scene.as_ref().unwrap();
        let marker = scene
            .items
            .iter()
            .flat_map(|i| &i.parts)
            .find(|p| p.name == "接続点")
            .unwrap();
        let pos = map.rect(marker.frame).center();
        assert!(pos.distance(point) < 0.1, "{point:?} vs {pos:?}");
        click(&mut app, &ctx, end);
        assert_eq!(app.sheet().links[1].route.points[0], pt(7, 5));
        app.history(false);
    }
}

fn draw_fast_drag(app: &mut App, ctx: &Context, start: Pos2, stop: Pos2, after: Pos2, frames: u8) {
    let mut events = vec![eg::Event::PointerMoved(start), pointer(start, true)];
    if frames > 1 {
        draw_ui(app, ctx, std::mem::take(&mut events));
    }
    events.push(eg::Event::PointerMoved(stop));
    if frames > 2 {
        draw_ui(app, ctx, std::mem::take(&mut events));
    }
    events.extend([pointer(stop, false), eg::Event::PointerMoved(after)]);
    draw_ui(app, ctx, events);
}

#[test]
fn quick_shape_drag_respects_release_point_even_when_input_is_coalesced() {
    let dir = tempdir().unwrap();
    for frames in [3, 2, 1] {
        for tool in [
            Tool::AutoShape(AutoShape::Diamond),
            Tool::Draw(Kind::Rectangle),
        ] {
            let (mut app, ctx) = isolated(dir.path());
            draw_ui(&mut app, &ctx, vec![]);
            app.use_tool(tool);
            let m = app.view.map.unwrap();
            draw_fast_drag(
                &mut app,
                &ctx,
                m.point(pt(3, 2)),
                m.point(pt(12, 9)),
                m.point(pt(17, 13)),
                frames,
            );
            assert_eq!(app.sheet().shapes.len(), 1, "{tool:?} in {frames}");
            assert_eq!(
                app.sheet().shapes[0].bounds,
                rect(3, 2, 9, 7),
                "{tool:?} in {frames}"
            );
            assert_eq!(app.tool, Tool::Select);
        }
    }
}

#[test]
fn quick_drag_from_gallery_places_once_and_closes_overlay() {
    let dir = tempdir().unwrap();
    for frames in [3, 2, 1] {
        let (mut app, ctx) = isolated(dir.path());
        click_label(&mut app, &ctx, "すべての図形", |p| p.x < 270.);
        let heading = label_position(&mut app, &ctx, "四角形", |p| p.x > 190.);
        let first = heading + vec2(0., 30.);
        let m = app.view.map.unwrap();
        draw_fast_drag(
            &mut app,
            &ctx,
            first,
            m.point(pt(22, 12)),
            m.point(pt(24, 16)),
            frames,
        );
        assert_eq!(app.sheet().shapes.len(), 1, "{frames} frames");
        let s = &app.sheet().shapes[0];
        assert_eq!(s.kind, Kind::Rectangle);
        assert_eq!(s.bounds, rect(22, 12, 6, 3), "{frames} frames");
        assert!(app.view.drop.is_none() && app.view.drag.is_none());
        assert!(!eg::Popup::is_id_open(&ctx, eg::Id::new("shape-gallery")));
    }
}

#[test]
fn anchor_on_diamond_shares_the_guide_wire_and_reconnection_handle() {
    use netcad::render::Geometry;
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    let mut shape = Shape::new(Kind::AutoShape, "", rect(10, 8, 12, 8));
    shape.auto_shape = Some(AutoShape::Diamond);
    assert!(app.exec(Command::AddShape { shape }));
    app.use_tool(Tool::Link(PathMode::Orthogonal));
    draw_ui(&mut app, &ctx, vec![]);
    let map = app.view.map.unwrap();
    let at = map.point(pt(13, 10));
    click(&mut app, &ctx, map.point(pt(13, 3)));
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(at)]);
    let preview = app.view.wire_scene.as_ref().unwrap();
    assert!(
        preview
            .items
            .iter()
            .flat_map(|i| &i.parts)
            .any(|p| matches!(p.geom,Geometry::Line{b,..} if map.xy(b.0,b.1).distance(at)<0.1))
    );
    click(&mut app, &ctx, at);
    let endpoint = app.sheet().links[0].end.clone();
    assert!(matches!(
        endpoint,
        Endpoint::Anchor {
            side: Side::Top,
            offset: 3,
            ..
        }
    ));
    drag_between(&mut app, &ctx, at, map.point(pt(5, 8)));
    assert_eq!(app.sheet().links.len(), 1);
    assert_eq!(app.sheet().links[0].end, Endpoint::free(5, 8));
}

#[test]
fn vlan_only_definition_has_no_stale_system_name_while_editing_the_number() {
    let (mut app, ctx, _) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let mut preset = Preset {
        id: Id::new_v4(),
        category: Category::Network,
        name: "VLAN100".into(),
        ..Default::default()
    };
    preset.attrs.insert("vlan".into(), "100".into());
    let id = preset.id;
    assert!(app.exec(Command::AddPreset { preset }));
    app.start_connection(id);
    assert_eq!(app.wiring_title().as_deref(), Some("論理配線  VLAN100"));
    app.lib.wire.fields.insert("vlan".into(), "200".into());
    assert_eq!(app.wiring_title().as_deref(), Some("論理配線  VLAN 200"));
    wire_details(&mut app, &ctx);
    label_position(&mut app, &ctx, "VLAN ID", |p| p.x < 270.);
    app.lib.wire.fields.insert("vlan".into(), String::new());
    assert_eq!(app.wiring_title().as_deref(), Some("論理配線  VLAN 未指定"));
    assert!(!left_text(&mut app, &ctx).iter().any(|s| s == "VLAN 未指定"));
    assert_eq!(app.edit().doc().preset(id).unwrap().attrs["vlan"], "100");
}

#[test]
fn logical_palette_keeps_controls_still_and_only_lists_reusable_networks() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let left = |p: Pos2| p.x < 260.;
    let labels = left_text(&mut app, &ctx);
    for old in [
        "管理系",
        "業務系",
        "ストレージ系",
        "次の論理線",
        "用途・VLANから選ぶ（任意）",
    ] {
        assert!(!labels.iter().any(|s| s == old), "{labels:?}");
    }
    net_fixture::register(&mut app.ws.editor, "管理系");
    let pos = |app: &mut App| {
        [
            label_position(app, &ctx, "線を引く", left_diagram),
            label_position(app, &ctx, "LANを描く", left_diagram),
            label_position(app, &ctx, "VLAN ID", left),
            label_position(app, &ctx, "機器を置く", left),
        ]
    };
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    let start = pos(&mut app);
    let serial = app.edit().serial();
    click(&mut app, &ctx, start[2] + vec2(45., 0.));
    draw_ui(
        &mut app,
        &ctx,
        vec![
            eg::Event::Text("316".into()),
            pressed(eg::Key::Enter, Default::default()),
        ],
    );
    assert!(matches!(app.tool, Tool::Link(_)));
    assert_eq!(app.lib.wire.fields["vlan"], "316");
    assert_eq!(pos(&mut app), start);
    open_purposes(&mut app, &ctx);
    click_label(&mut app, &ctx, "管理系", |p| p.x < 420.);
    assert_eq!(app.active_wiring().unwrap().name, "管理系");
    assert_eq!(app.lib.wire.fields["vlan"], "316");
    assert_eq!(pos(&mut app), start);
    assert_eq!(app.edit().serial(), serial);
    assert!(!left_text(&mut app, &ctx).iter().any(|s| s == "VLAN 316"));
    let (p, q) = wire_points(&app, &a, &b);
    click(&mut app, &ctx, p);
    click(&mut app, &ctx, q);
    let wire = &app.sheet().links[0];
    assert_eq!(wire.relation, Relation::Network);
    assert_eq!(wire.attrs["vlan"], "316");
    let preset = wire.preset;
    escape(&mut app, &ctx);
    let right = labels_in(&mut app, &ctx, |p| p.x > 1100.);
    assert_eq!(right.iter().filter(|s| *s == "管理系").count(), 1);
    choose_wire(&mut app, &ctx, "VLAN 316");
    assert_eq!(app.active_wiring().map(|p| p.id), preset);
    assert_eq!(app.lib.wire.fields["vlan"], "316");
}

#[test]
fn changing_purpose_or_drawing_tool_keeps_the_number_and_subnet_until_the_vlan_changes() {
    let (mut app, ctx, _) = wire_fixture();
    net_fixture::register(&mut app.ws.editor, "管理系");
    app.switch_mode(&ctx, Mode::Logical);
    let mut preset = Preset {
        id: Id::new_v4(),
        name: "検証".into(),
        category: Category::Network,
        ..Default::default()
    };
    preset.attrs.insert("vlan".into(), "123".into());
    preset.attrs.insert("subnet".into(), "192.0.2.0/24".into());
    assert!(app.exec(Command::AddPreset { preset }));
    let before = app.edit().snapshot();
    let left = |p: Pos2| p.x < 270.;
    choose_wire(&mut app, &ctx, "VLAN 123");
    wire_details(&mut app, &ctx);
    open_purposes(&mut app, &ctx);
    click_label(&mut app, &ctx, "管理系", |p| p.x < 410.);
    assert_eq!(app.active_wiring().unwrap().name, "管理系");
    click_label(&mut app, &ctx, "LANを描く", left_diagram);
    assert_eq!(app.lib.wire.fields["subnet"], "192.0.2.0/24");
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    assert_eq!(app.active_wiring().unwrap().name, "管理系");
    open_purposes(&mut app, &ctx);
    click_label(&mut app, &ctx, "用途なし", |p| p.x < 410.);
    assert_eq!(app.lib.style, None);
    assert_eq!(app.lib.wire.fields["vlan"], "123");
    assert_eq!(app.lib.wire.fields["subnet"], "192.0.2.0/24");
    let pos = label_position(&mut app, &ctx, "VLAN ID", left);
    click(&mut app, &ctx, pos + vec2(46., 0.));
    draw_ui(
        &mut app,
        &ctx,
        vec![
            pressed(eg::Key::A, eg::Modifiers::COMMAND),
            eg::Event::Text("4094".into()),
        ],
    );
    assert_eq!(app.lib.wire.fields["vlan"], "4094");
    assert!(!app.lib.wire.fields.contains_key("subnet"));
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn a_card_near_the_edge_only_scrolls_enough_to_show_the_new_ports() {
    let (mut app, ctx, _) = wire_fixture();
    let server = app
        .catalog
        .generic()
        .iter()
        .find(|p| p.aliases[0] == "server")
        .unwrap()
        .id();
    app.place_part(server, pt(2, 26), None);
    let right = |p: Pos2| p.x > 1100.;
    click_label(&mut app, &ctx, "部品を追加", right);
    let before = app.view.map.unwrap();
    click_label(&mut app, &ctx, "NIC", |p| p.x > 800.);
    draw_ui(&mut app, &ctx, vec![]);
    let after = app.view.map.unwrap();
    let bounds = app.sheet().shape(app.single().unwrap()).unwrap().bounds;
    let visible = after.rect(bounds.into());
    assert!(after.zone.contains_rect(visible));
    assert_eq!(before.point(pt(0, 0)).x, after.point(pt(0, 0)).x);
    assert!((after.zone.bottom() - visible.bottom()) < after.step());
}

#[test]
fn internal_parts_are_one_click_away_and_tabs_do_not_offer_standalone_equipment() {
    let (mut app, ctx, _) = wire_fixture();
    let menu = |p: Pos2| p.x > 850. && p.y > 100.;
    for (name, local) in [("switch", "8ポート増設カード"), ("server", "NIC")] {
        let part = app
            .catalog
            .generic()
            .iter()
            .find(|p| p.aliases[0] == name)
            .unwrap()
            .id();
        app.place_part(part, pt(23, 2), None);
        let parent = app.single().unwrap();
        let original = app.edit().snapshot();
        click_label(&mut app, &ctx, "部品を追加", menu);
        for label in [
            "おすすめ",
            "物理部品",
            "論理 IF",
            "仮想化",
            "ストレージ",
            local,
        ] {
            label_position(&mut app, &ctx, label, menu);
        }
        click_label(&mut app, &ctx, "論理 IF", menu);
        label_position(&mut app, &ctx, "VLAN インターフェース", menu);
        click_label(&mut app, &ctx, "物理部品", menu);
        let list = labels_in(&mut app, &ctx, menu);
        assert!(
            !list.iter().any(|s| matches!(
                s.as_str(),
                "VLAN インターフェース" | "24ポートスイッチ" | "無線 LAN と PoE" | "利用者"
            )),
            "{list:?}"
        );
        click_label(&mut app, &ctx, local, menu);
        let child = app.sheet().children(parent).next().unwrap();
        assert_eq!(child.ports.len(), if name == "server" { 2 } else { 8 });
        assert!(app.sheet().alignment_targets(&[parent, child.id]).is_err());
        app.history(false);
        assert_eq!(&*original, app.edit().doc());
        app.objects(vec![parent], None);
        click_label(&mut app, &ctx, "部品を追加", menu);
        click_label(&mut app, &ctx, local, menu);
        assert_eq!(app.sheet().children(parent).count(), 1);
        app.history(false);
    }
}

#[test]
fn internal_part_search_spans_tabs_and_never_imports_a_diagram_or_icon() {
    for q in ["24ポートスイッチ", "冗長ネットワーク", "利用者", "NIC"] {
        let (mut app, ctx, _) = wire_fixture();
        app.place(Tool::Draw(Kind::Device), pt(22, 2), None);
        let parent = app.single().unwrap();
        let menu = |p: Pos2| p.x > 850. && p.y > 100.;
        click_label(&mut app, &ctx, "部品を追加", menu);
        click_label(&mut app, &ctx, "ストレージ", menu);
        click_label(&mut app, &ctx, "部品名・製品名で検索", menu);
        draw_ui(&mut app, &ctx, vec![eg::Event::Text(q.into())]);
        if q == "NIC" {
            click_label(&mut app, &ctx, "NIC", menu);
            assert_eq!(app.sheet().children(parent).next().unwrap().ports.len(), 2);
        } else {
            label_position(&mut app, &ctx, "一致する部品がありません", menu);
            assert_eq!(app.sheet().children(parent).count(), 0);
        }
    }
}

#[test]
fn device_fields_follow_the_component_after_renaming_and_changing_the_icon() {
    for (name, group, expected, absent) in [
        ("switch", "機器情報", "管理 IP", "LUN ID"),
        ("lun", "LUN 情報", "LUN ID", "管理 IP"),
        ("nfs", "共有情報", "パス", "LUN ID"),
        ("logical_nic", "インターフェース情報", "IP", "型番"),
    ] {
        let (mut app, ctx, _) = wire_fixture();
        let id = app
            .catalog
            .generic()
            .iter()
            .find(|p| p.aliases[0] == name)
            .unwrap()
            .id();
        app.place_part(id, pt(23, 2), None);
        let mut shape = app.sheet().shape(app.single().unwrap()).unwrap().clone();
        shape.icon = "switch".into();
        shape.name = "A".into();
        assert!(app.exec(Command::UpdateShape { shape }));
        let right = |p: Pos2| p.x > 1100. && p.y > 96.;
        if !labels_in(&mut app, &ctx, right)
            .iter()
            .any(|l| l == expected)
        {
            click_label(&mut app, &ctx, group, right);
        }
        let list = labels_in(&mut app, &ctx, right);
        assert!(list.iter().any(|s| s == expected), "{name} {list:?}");
        assert!(
            !list
                .iter()
                .any(|s| s == absent || matches!(s.as_str(), "公開ポリシー" | "LUN" | "方式")),
            "{name} {list:?}"
        );
    }
}

#[test]
fn rack_still_offers_servers_and_an_existing_switch_can_be_attached() {
    let (mut app, ctx, [a, ..]) = wire_fixture();
    let rack = app
        .catalog
        .generic()
        .iter()
        .find(|p| p.aliases[0] == "rack")
        .unwrap()
        .id();
    app.place_part(rack, pt(22, 2), None);
    let id = app.single().unwrap();
    let right = |p: Pos2| p.x > 1050.;
    click_label(&mut app, &ctx, "部品を追加", right);
    click_label(&mut app, &ctx, "サーバー", |p| p.x > 800.);
    assert_eq!(app.sheet().children(id).next().unwrap().name, "SV-01");
    app.objects(vec![id], None);
    let before = app.edit().snapshot();
    click_label(&mut app, &ctx, "部品を追加", right);
    click_label(&mut app, &ctx, "配置済みの機器を移す", |p| {
        p.x > 800.
    });
    click_label(&mut app, &ctx, "SW-01    ·    B2", |p| p.x > 300.);
    assert_eq!(
        app.sheet().shape(a.owner().unwrap()).unwrap().parent,
        Some(id)
    );
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn l3_template_offers_only_one_choice_per_example_network() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    app.prefs.mode = Mode::Logical;
    let id = app
        .catalog
        .generic()
        .iter()
        .find(|p| p.matches("l3_segments"))
        .unwrap()
        .id();
    app.place_part(id, pt(2, 2), None);
    app.cell(pt(0, 0), false);
    wire_menu(&mut app, &ctx);
    let labels = left_text(&mut app, &ctx);
    escape(&mut app, &ctx);
    for (purpose, vlan, subnet) in [
        ("業務系", "100", "198.51.100.0/24"),
        ("管理系", "200", "203.0.113.0/24"),
    ] {
        for key in [purpose, &format!("VLAN {vlan}"), subnet] {
            assert_eq!(labels.iter().filter(|s| *s == key).count(), 1, "{labels:?}");
        }
        choose_wire(&mut app, &ctx, purpose);
        let p = app.wire_definition().unwrap();
        assert_eq!(p.name, purpose);
        assert_eq!(p.attrs["vlan"], vlan);
        assert_eq!(p.attrs["subnet"], subnet);
        escape(&mut app, &ctx);
    }
}

#[test]
fn adding_the_lan_subnet_later_keeps_one_reusable_choice() {
    let (mut app, ctx, _) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let mut lan = Shape::new(Kind::Segment, "", rect(2, 20, 18, 1));
    lan.thin = true;
    lan.show_details = true;
    lan.attrs.insert("vlan".into(), "310".into());
    let mut link = Link::new(Endpoint::free(16, 16), lan.anchor_at(pt(16, 20)));
    link.relation = Relation::Network;
    assert!(app.exec(Command::AddShape { shape: lan.clone() }));
    assert!(app.exec(Command::AddLink { link }));
    lan.attrs.insert("subnet".into(), "192.0.2.0/24".into());
    assert!(app.exec(Command::UpdateShape { shape: lan }));
    app.cancel();
    wire_menu(&mut app, &ctx);
    let labels = left_text(&mut app, &ctx);
    for value in ["VLAN 310", "192.0.2.0/24"] {
        assert_eq!(
            labels.iter().filter(|s| *s == value).count(),
            1,
            "{labels:?}"
        );
    }
    click_label(&mut app, &ctx, "VLAN 310", |p| p.x < 280.);
    assert_eq!(app.lib.wire.fields["subnet"], "192.0.2.0/24");
}

#[test]
fn common_lan_uses_the_current_vlan_and_keeps_a_user_title() {
    let (mut app, ctx, _) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let preset = Preset {
        id: Id::new_v4(),
        name: "VLAN 100".into(),
        category: Category::Network,
        attrs: [("vlan".into(), "100".into())].into(),
        ..Default::default()
    };
    let id = preset.id;
    assert!(app.exec(Command::AddPreset { preset }));
    app.use_tool(Tool::Draw(Kind::Segment));
    app.lib.style = Some(id);
    app.lib.wire.fields.insert("vlan".into(), "200".into());
    app.place(app.tool, pt(2, 20), None);
    let mut lan = app.sheet().shapes.last().unwrap().clone();
    let definition = app.edit().doc().preset(id).unwrap();
    assert_eq!(lan.central_label(Some(definition)), "VLAN 200");
    lan.attrs.insert("vlan".into(), "300".into());
    lan.name = "拠点間".into();
    assert_eq!(lan.central_label(Some(definition)), "拠点間  VLAN 300");
    app.lib.panel = Panel::Objects;
    for (query, count) in [("VLAN 100", "0 件"), ("VLAN 200", "1 件")] {
        app.lib.find = query.into();
        label_position(&mut app, &ctx, count, |p| p.x < 275.);
    }
}

#[test]
fn shared_lans_show_their_network_as_wire_targets_and_follow_new_definitions() {
    let (mut app, ctx, _) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let [base, other] = ["100", "300"].map(|vlan| {
        let preset = Preset {
            id: Id::new_v4(),
            name: "管理系".into(),
            category: Category::Network,
            attrs: [("vlan".into(), vlan.into())].into(),
            ..Default::default()
        };
        let id = preset.id;
        assert!(app.exec(Command::AddPreset { preset }));
        id
    });
    for (y, number) in [(20, "100"), (28, "200")] {
        app.use_tool(Tool::Draw(Kind::Segment));
        app.lib.style = Some(base);
        if number == "200" {
            app.lib.wire.fields.insert("vlan".into(), number.into());
        }
        app.place(app.tool, pt(2, y), None);
        let lan = app.sheet().shapes.last().unwrap();
        let end = lan.anchor_at(pt(6, y + 3));
        let label = properties::links::endpoint_label(app.edit().doc(), app.sheet(), &end);
        assert_eq!(label, format!("管理系  VLAN {number}"));
    }
    let id = app.single().unwrap();
    // Explicit legacy entries continue to render. New documents no longer
    // create these unrelated style presets.
    let format = Id::new_v4();
    assert!(app.exec(Command::AddPreset {
        preset: Preset {
            id: format,
            name: "強調".into(),
            category: Category::Format,
            ..Default::default()
        }
    }));
    for (preset, expected) in [(other, "VLAN 300"), (format, "VLAN 300")] {
        assert!(app.exec(Command::ApplyPreset {
            ids: vec![id],
            preset
        }));
        let lan = app.sheet().shape(id).unwrap();
        let p = app.edit().doc().preset(preset).unwrap();
        assert_eq!(lan.central_label(Some(p)), expected);
        let mut named = lan.clone();
        named.name = "拠点間".into();
        assert_eq!(named.central_label(Some(p)), format!("拠点間  {expected}"));
    }
}

#[test]
fn near_the_first_visible_row_esxi_can_be_flipped_back_without_scrolling() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.switch_mode(&ctx, Mode::Logical);
    let part = app
        .catalog
        .all
        .parts
        .iter()
        .find(|p| p.name() == "ESXi 内部ネットワーク")
        .unwrap()
        .id();
    app.place_part(part, pt(2, 2), None);
    let id = app.single().unwrap();
    let original = app.edit().snapshot();
    app.view.fit = false;
    app.view.jump = None;
    app.view.offset = Vec2::splat(netcad::geometry::PITCH);
    app.prefs.zoom = 1.07;
    draw_ui(&mut app, &ctx, vec![]);
    let map = app.view.map.unwrap();
    let below = map.point(app.sheet().shape(id).unwrap().resize_handle());
    let top = pos2(below.x, map.zone.top() + 5.);
    assert!(map.zone.contains(below));
    draw_fast_drag(&mut app, &ctx, below, top, below, 1);
    let host = app.sheet().shape(id).unwrap();
    assert!(host.heading_bottom);
    let viewport = app.view.map.unwrap();
    let above = viewport.point(host.resize_handle());
    assert!(
        viewport.zone.shrink(5.).contains(above),
        "{above:?} in {:?}",
        viewport.zone
    );
    assert!(above.distance(top) < 4.);
    let end = viewport.point(original.sheets[0].shape(id).unwrap().resize_handle());
    draw_fast_drag(&mut app, &ctx, above, end, top, 1);
    assert_eq!(app.sheet().shapes, original.sheets[0].shapes);
    assert_eq!(app.sheet().links, original.sheets[0].links);
}

#[test]
fn editing_a_number_only_definition_updates_the_preview_before_confirmation() {
    let (mut app, ctx, _) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let mut p = Preset {
        id: Id::new_v4(),
        category: Category::Network,
        name: "VLAN 100".into(),
        attrs: [("vlan".into(), "100".into())].into(),
        ..Default::default()
    };
    assert!(app.exec(Command::AddPreset { preset: p.clone() }));
    let id = p.id;
    app.edit_definition(p.category, p.id);
    label_position(&mut app, &ctx, "登録済み", |p| p.x > 300.);
    draw_ui(
        &mut app,
        &ctx,
        vec![
            pressed(eg::Key::A, eg::Modifiers::COMMAND),
            eg::Event::Text("200".into()),
        ],
    );
    let draft = &definition_table(&app)
        .saved
        .iter()
        .find(|s| s.draft.id == id)
        .unwrap()
        .draft;
    assert_eq!(draft.network_preview(), "VLAN 200");
    assert_eq!(app.edit().doc().preset(id).unwrap(), &p);
    apply_definition_edits(&mut app, &ctx);
    p.name = "VLAN 200".into();
    p.attrs.insert("vlan".into(), "200".into());
    assert_eq!(app.edit().doc().preset(id).unwrap(), &p);
}

#[test]
fn inventory_lists_devices_links_and_ports_even_without_a_search_term() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let mut line = Link::new(a.clone(), b.clone());
    line.attrs.insert("speed".into(), "25GbE".into());
    let wire = line.id;
    assert!(app.exec(Command::AddLink { link: line }));
    app.prefs.left = false;
    let before = app.edit().snapshot();
    click_label(&mut app, &ctx, "コンポーネント一覧", |p| {
        p.y > 50. && p.y < 95.
    });
    assert!(app.prefs.left && app.lib.find.is_empty());
    let left = |p: Pos2| p.x < 265. && p.y > 124.;
    click_label(&mut app, &ctx, "機器", left);
    label_position(&mut app, &ctx, "2 件", left);
    // Both switches are still named SW-01. Their locations distinguish them.
    label_position(&mut app, &ctx, "E12", left);
    click_label(&mut app, &ctx, "B2", left);
    assert_eq!(app.single(), a.owner());
    click_label(&mut app, &ctx, "配線", left);
    label_position(&mut app, &ctx, "1 件", left);
    for end in [&a, &b] {
        let name = properties::links::endpoint_label(app.edit().doc(), app.sheet(), end);
        label_position(&mut app, &ctx, &name, left);
    }
    click_label(&mut app, &ctx, "25 GbE", left);
    assert_eq!(app.single(), Some(wire));
    click_label(&mut app, &ctx, "機器", left);
    click_label(&mut app, &ctx, "2", |p| left(p) && p.x < 175. && p.y < 380.);
    assert_eq!(app.port, a.port_id());
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn inventory_follows_a_sheet_change_and_resets_only_sheet_specific_state() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    app.proceed(Next::Sample);
    let original = app.edit().snapshot();
    app.search_panel(false);
    let left = |p: Pos2| p.x < 260. && p.y > 135.;
    click_label(&mut app, &ctx, "配線", left);
    let check = |app: &mut App, index: usize| {
        let sheet = &original.sheets[index];
        click_label(app, &ctx, &sheet.name, |p| p.y > 820.);
        assert_eq!(app.sheet().id, sheet.id);
        assert_eq!(app.lib.panel, Panel::Objects);
        assert_eq!(app.lib.filter, ObjectFilter::Links);
        assert!(app.lib.find.is_empty() && !app.lib.replacing && app.lib.expanded.is_empty());
        let total = sheet.links.len() + sheet.breakouts.len();
        label_position(app, &ctx, &format!("{total} 件"), left);
    };
    app.lib.find = "LAG".into();
    app.lib.replacing = true;
    app.lib.expanded.insert(original.sheets[0].shapes[0].id);
    check(&mut app, 1);
    check(&mut app, 2);
    check(&mut app, 0);
    assert_eq!(app.edit().snapshot().sheets, original.sheets);
    app.proceed(Next::Blank);
    assert_eq!(app.lib.panel, Panel::Parts);
}

#[test]
fn an_unnamed_wire_shows_its_kind_once_and_both_ends() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let link = Link::new(a, b);
    assert!(app.exec(Command::AddLink { link }));
    app.search_panel(false);
    app.lib.filter = ObjectFilter::Links;
    let left = |p: Pos2| p.x < 245. && p.y > 205.;
    label_position(&mut app, &ctx, "物理配線", left);
    let out = draw_ui(&mut app, &ctx, vec![]);
    assert!(!out.shapes.iter().any(|s| matches!(&s.shape,
        eg::Shape::Text(t) if left(t.pos) && t.galley.text() == "物理"
    )));
}

#[test]
fn inventory_keeps_keyboard_search_including_cells_and_breakouts() {
    let (mut app, ctx, _) = wire_fixture();
    app.set_text("回線予備".into());
    let mut cable = Breakout::new(pt(30, 20), Side::Bottom, 4, "100G", "25G").unwrap();
    cable.name = "分岐".into();
    let id = cable.id;
    assert!(app.exec(Command::AddBreakout { cable }));
    app.search_panel(false);
    let left = |p: Pos2| p.x < 265. && p.y > 124.;
    click_label(&mut app, &ctx, "配線", left);
    label_position(&mut app, &ctx, "1 件", left);
    click_label(&mut app, &ctx, "分岐", left);
    assert_eq!(app.single(), Some(id));
    app.search_panel(false);
    app.lib.find = "回線予備".into();
    click_label(&mut app, &ctx, "回線予備", left);
    assert!(app.selection.range().is_some());
}

#[test]
fn inventory_keeps_a_port_under_its_card_and_server_on_selection_and_search() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    let id = app
        .catalog
        .generic()
        .iter()
        .find(|p| p.aliases[0] == "server_io")
        .unwrap()
        .id();
    app.place_part(id, pt(2, 2), None);
    let card = app
        .sheet()
        .shapes
        .iter()
        .find(|s| s.parent.is_some() && !s.ports.is_empty())
        .unwrap();
    let (device, card, port, parent_name, card_name, port_name) = (
        card.parent.unwrap(),
        card.id,
        card.ports[0].id,
        app.sheet()
            .shape(card.parent.unwrap())
            .unwrap()
            .name
            .clone(),
        card.name.clone(),
        card.ports[0].name.clone(),
    );
    let nic = app
        .catalog
        .generic()
        .iter()
        .find(|p| p.aliases[0] == "nic")
        .unwrap()
        .id();
    app.place_part(nic, pt(0, 0), Some(device));
    assert!(app.sheet().shapes.iter().any(|s| s.name == "NIC 2"));
    app.cell(pt(0, 0), false);
    let before = app.edit().snapshot();
    app.search_panel(false);
    let left = |p: Pos2| p.x < 255. && p.y > 205. && p.y < 790.;
    click_label(&mut app, &ctx, "＋", left);
    let parent = label_position(&mut app, &ctx, &parent_name, left);
    let child = label_position(&mut app, &ctx, &card_name, left);
    assert!(child.x > parent.x && child.y > parent.y);
    click_label(&mut app, &ctx, &card_name, left);
    click_label(&mut app, &ctx, &port_name, left);
    assert_eq!(app.target(), Some(Target::Port(card, port)));
    click_label(&mut app, &ctx, "−", |p| left(p) && p.y < child.y - 10.);
    assert_eq!(app.target(), Some(Target::Port(card, port)));
    app.lib.find = format!("{parent_name} {card_name} {port_name}");
    label_position(&mut app, &ctx, "1 件", left);
    label_position(&mut app, &ctx, &parent_name, left);
    label_position(&mut app, &ctx, &card_name, left);
    click_label(&mut app, &ctx, &port_name, left);
    app.lib.find.clear();
    app.objects(vec![device], None);
    draw_ui(&mut app, &ctx, vec![]);
    app.objects(vec![card], Some(port));
    label_position(&mut app, &ctx, &port_name, left);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn inventory_counts_each_wire_once_and_searches_the_bundle_it_belongs_to() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    app.prefs.mode = Mode::Physical;
    app.proceed(Next::Sample);
    let wires = app.sheet().links.len() + app.sheet().breakouts.len();
    let group = app
        .sheet()
        .shapes
        .iter()
        .find(|s| s.kind == Kind::Lag)
        .unwrap();
    let (name, total) = (group.name.clone(), group.members.len());
    app.search_panel(false);
    let left = |p: Pos2| p.x < 265. && p.y > 130.;
    click_label(&mut app, &ctx, "配線", left);
    label_position(&mut app, &ctx, &format!("{wires} 件"), left);
    app.lib.find = name;
    label_position(&mut app, &ctx, &format!("{total} 件"), left);
}

#[test]
fn endpoint_menu_can_switch_from_a_port_to_another_device_and_back() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let target = Shape::new(Kind::Device, "予備機", rect(27, 12, 7, 3));
    let target_id = target.id;
    assert!(app.exec(Command::AddShape { shape: target }));
    app.connect(a.clone(), b.clone(), PathMode::Orthogonal);
    let before = app.edit().snapshot();
    let id = app.sheet().links[0].id;
    let right = |p: Pos2| p.x > 1120.;
    click_label(&mut app, &ctx, "変更", right);
    click_label(&mut app, &ctx, "別の機器", right);
    click_label(&mut app, &ctx, "予備機    ·    AB13", |_| true);
    let link = app.sheet().link(id).unwrap();
    assert_eq!(link.start, a);
    assert_eq!(link.end.owner(), Some(target_id));
    assert_eq!(link.end.port_id(), None);
    assert!(!eg::Popup::is_any_open(&ctx));
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
    app.objects(vec![id], None);
    click_label(&mut app, &ctx, "変更", right);
    click_label(&mut app, &ctx, "接続を外す", |_| true);
    assert_eq!(app.sheet().link(id).unwrap().start, a);
    assert_eq!(app.sheet().link(id).unwrap().end.owner(), None);
}

#[test]
fn logical_line_density_is_a_local_choice_and_the_legend_keeps_all_values() {
    let (mut app, ctx, a, b) = switches_three_rows_apart(1.);
    let mut l = Link::new(a, b);
    l.relation = Relation::Network;
    l.attrs = [
        ("network".into(), "管理系".into()),
        ("vlan".into(), "101".into()),
        ("subnet".into(), "192.0.2.0/24".into()),
        ("start_ip".into(), ".254".into()),
    ]
    .into();
    let id = l.id;
    assert!(app.exec(Command::AddLink { link: l }));
    app.objects(vec![id], None);
    let rendered = |app: &App| render::link_label(app.edit().doc(), app.sheet().link(id).unwrap());
    let right = |p: Pos2| p.x > 1100.;
    assert_eq!(rendered(&app), "VLAN 101");
    for (current, choice, text) in [
        ("自動（VLAN ID）", "IPセグメント", "192.0.2.0/24"),
        (
            "IPセグメント",
            "VLAN ID と IPセグメント",
            "VLAN 101  192.0.2.0/24",
        ),
        ("VLAN ID と IPセグメント", "表示しない", ""),
    ] {
        click_label(&mut app, &ctx, current, right);
        click_label(&mut app, &ctx, choice, right);
        assert_eq!(rendered(&app), text);
    }
    let doc = app.edit().doc();
    let legend = doc.legend_candidates(app.sheet(), &[]);
    assert_eq!(
        doc.entry_info(&legend[0]).0,
        "管理系  VLAN 101  192.0.2.0/24"
    );
    assert_eq!(app.sheet().link(id).unwrap().attrs["start_ip"], ".254");
}

#[test]
fn inspector_can_label_each_logical_interface_independently() {
    let (mut app, ctx, a, b) = switches_three_rows_apart(1.);
    app.connect_as(a, b, PathMode::Orthogonal, Relation::Network);
    let id = app.single().unwrap();
    click_label(&mut app, &ctx, "論理IF・IPアドレス", |p| p.x > 1100.);
    for (label, value, end) in [
        ("IF 名", "Vlan100", false),
        ("IP", ".254", false),
        ("IP", "192.0.2.1", true),
    ] {
        let mut fields = draw_ui(&mut app, &ctx, vec![])
            .shapes
            .into_iter()
            .filter_map(|s| {
                if let eg::Shape::Text(t) = s.shape
                    && t.galley.text() == label
                    && t.pos.x > 1100.
                {
                    return Some(t.pos + t.galley.size() * 0.5);
                }
                None
            })
            .collect::<Vec<_>>();
        fields.sort_by(|a, b| a.y.total_cmp(&b.y));
        assert_eq!(fields.len(), 2);
        click(&mut app, &ctx, fields[usize::from(end)] + vec2(74., 0.));
        draw_ui(
            &mut app,
            &ctx,
            vec![
                eg::Event::Text(value.into()),
                pressed(eg::Key::Enter, Default::default()),
            ],
        );
    }
    let link = app.sheet().link(id).unwrap();
    assert_eq!(link.attrs["start_interface"], "Vlan100");
    assert_eq!(link.attrs["start_ip"], ".254");
    assert_eq!(link.attrs["end_ip"], "192.0.2.1");
    assert!(!link.attrs.contains_key("end_interface"));
    app.history(false);
    assert!(!app.sheet().link(id).unwrap().attrs.contains_key("end_ip"));
}

#[test]
fn wire_reset_uses_the_selected_definition_and_preserves_other_categories() {
    for (relation, category, reset, original, keep, other) in [
        (
            Relation::Physical,
            Category::Network,
            "vlan",
            "100",
            "speed",
            "10GbE",
        ),
        (
            Relation::Network,
            Category::Physical,
            "speed",
            "25GbE",
            "vlan",
            "200",
        ),
        (
            Relation::Physical,
            Category::Format,
            "vlan",
            "100",
            "speed",
            "10GbE",
        ),
    ] {
        let (mut app, ctx, [a, b, ..]) = wire_fixture();
        let mut preset = Preset {
            id: Id::new_v4(),
            category,
            name: "拠点A".into(),
            ..Default::default()
        };
        if category != Category::Format {
            preset.attrs.insert(reset.into(), original.into());
        }
        let mut wire = Link::new(a, b);
        wire.preset = Some(preset.id);
        wire.relation = relation;
        wire.attrs.insert(keep.into(), other.into());
        wire.attrs.insert(
            reset.into(),
            if reset == "vlan" { "310" } else { "40GbE" }.into(),
        );
        let id = wire.id;
        assert!(app.exec(Command::AddPreset { preset }));
        assert!(app.exec(Command::AddLink { link: wire }));
        app.objects(vec![id], None);
        let before = app.edit().snapshot();
        if category == Category::Format {
            assert!(
                !labels_in(&mut app, &ctx, |p| p.x > 1000.)
                    .iter()
                    .any(|t| t == "定義の値に戻す")
            );
            assert_eq!(app.edit().snapshot(), before);
            continue;
        }
        // A reset must only be offered for the layer whose values are visible.
        assert!(
            !labels_in(&mut app, &ctx, |p| p.x > 1160.)
                .iter()
                .any(|t| t == "定義の値に戻す")
        );
        let active = if category == Category::Network {
            "論理配線"
        } else {
            "物理配線"
        };
        click_label(&mut app, &ctx, active, |p| p.x > 1160.);
        let switched = app.edit().snapshot();
        click_label(&mut app, &ctx, "定義の値に戻す", |p| p.x > 1050.);
        let l = app.sheet().link(id).unwrap();
        let values = app.edit().doc().attributes(l.preset, &l.attrs);
        assert_eq!(values.get(keep).map(String::as_str), Some(other));
        assert_eq!(values.get(reset).map(String::as_str), Some(original));
        assert!(!l.attrs.contains_key(reset));
        app.history(false);
        assert_eq!(app.edit().snapshot(), switched);
        app.history(false);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn inventory_search_uses_the_effective_vlan_without_the_preset_disambiguator() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let mut line = Link::new(a, b);
    line.relation = Relation::Network;
    for vlan in ["100", "200"] {
        let preset = Preset {
            id: Id::new_v4(),
            category: Category::Network,
            name: "システムA".into(),
            attrs: [("vlan".to_owned(), vlan.to_owned())].into(),
            ..Default::default()
        };
        line.preset.get_or_insert(preset.id);
        assert!(app.exec(Command::AddPreset { preset }));
    }
    line.name = "QA".into();
    line.attrs.insert("vlan".into(), "310".into());
    assert!(app.exec(Command::AddLink { link: line }));
    app.search_panel(false);
    app.lib.filter = ObjectFilter::Links;
    for (term, expected) in [
        ("VLAN 310", "1 件"),
        ("システムA", "1 件"),
        ("VLAN 100", "0 件"),
        ("VLAN 200", "0 件"),
    ] {
        app.lib.find = term.to_owned();
        let labels = left_text(&mut app, &ctx);
        assert!(labels.iter().any(|s| s == expected), "{term}: {labels:?}");
    }
}

fn left_diagram(p: Pos2) -> bool {
    p.y > 98. && p.x < 237.
}
fn open_purposes(app: &mut App, ctx: &Context) {
    let purpose = label_position(app, ctx, "用途", left_diagram);
    let right = label_position(app, ctx, "★", left_diagram);
    click(app, ctx, pos2(right.x, purpose.y));
}
fn type_network_input(app: &mut App, ctx: &Context, label: &str, value: &str) {
    let at = label_position(app, ctx, label, left_diagram);
    click(app, ctx, at + vec2(65., 0.));
    draw_ui(
        app,
        ctx,
        vec![
            pressed(eg::Key::A, eg::Modifiers::COMMAND),
            eg::Event::Text(value.into()),
            pressed(eg::Key::Enter, Default::default()),
        ],
    );
}
fn choose_line_color(app: &mut App, ctx: &Context, color: &str) {
    let at = label_position(app, ctx, "線の色", left_diagram);
    click(app, ctx, at + vec2(68., 0.));
    if color == "自動" {
        click_label(app, ctx, color, |p| p.x < 400.);
        return;
    }
    for _ in 0..9 {
        draw_ui(app, ctx, vec![]);
    }
    let out = draw_ui(app, ctx, vec![]);
    let pos = out
        .shapes
        .iter()
        .find_map(|s| {
            if let eg::Shape::Rect(r) = &s.shape
                && r.fill == rgb(color)
                && (r.rect.width() - 22.).abs() < 1.
                && r.rect.center().x < 420.
                && s.clip_rect.contains(r.rect.center())
            {
                return Some(r.rect.center());
            }
            None
        })
        .expect("visible swatch");
    click(app, ctx, pos);
}

#[test]
fn logical_tool_accepts_free_purpose_vlan_or_neither_and_keeps_color_local() {
    for (purpose, vlan) in [("予備回線", ""), ("", "901"), ("予備回線", "901"), ("", "")] {
        let (mut app, ctx, [a, b, c, d]) = wire_fixture();
        app.switch_mode(&ctx, Mode::Logical);
        let before = app.edit().snapshot();
        assert!(!left_text(&mut app, &ctx).iter().any(|s| matches!(
            s.as_str(),
            "用途" | "VLAN ID" | "線の色" | "管理系" | "VLAN 未指定"
        )));
        click_label(&mut app, &ctx, "線を引く", left_diagram);
        if !purpose.is_empty() {
            type_network_input(&mut app, &ctx, "用途", purpose);
        }
        if !vlan.is_empty() {
            type_network_input(&mut app, &ctx, "VLAN ID", vlan);
        }
        choose_line_color(&mut app, &ctx, "#7741BD");
        let preview = app.proposed_link(a.clone(), b.clone(), PathMode::Orthogonal);
        assert_eq!(preview.style.stroke.as_deref(), Some("#7741BD"));
        assert_eq!(app.edit().snapshot(), before);
        for (from, to) in [(&a, &b), (&c, &d)] {
            let (p, q) = wire_points(&app, from, to);
            click(&mut app, &ctx, p);
            click(&mut app, &ctx, q);
            let l = app.sheet().links.last().unwrap();
            assert_eq!(l.preset, None);
            assert_eq!(l.relation, Relation::Network);
            assert_eq!(l.attrs.get("vlan").map_or("", String::as_str), vlan);
            assert_eq!(l.attrs.get("network").map_or("", String::as_str), purpose);
            assert_eq!(l.style.stroke.as_deref(), Some("#7741BD"));
        }
        assert_eq!(app.sheet().links.len(), 2);
        assert_eq!(app.edit().doc().presets, before.presets);
        escape(&mut app, &ctx);
        assert_eq!(app.tool, Tool::Select);
        assert!(
            !left_text(&mut app, &ctx)
                .iter()
                .any(|s| matches!(s.as_str(), "用途" | "VLAN ID" | "線の色"))
        );
        click_label(&mut app, &ctx, "線を引く", left_diagram);
        let blank = app.proposed_link(a.clone(), b.clone(), PathMode::Orthogonal);
        assert!(blank.attrs.is_empty() && blank.style.stroke.is_none() && blank.preset.is_none());
        if !vlan.is_empty() || !purpose.is_empty() {
            escape(&mut app, &ctx);
            let saved = storage::encode(app.edit().doc()).unwrap();
            app.ws.editor = Editor::from_document(storage::decode(&saved).unwrap()).unwrap();
            wire_menu(&mut app, &ctx);
            click_label(
                &mut app,
                &ctx,
                if vlan.is_empty() { purpose } else { "VLAN 901" },
                left_diagram,
            );
            let again = app.proposed_link(a, b, PathMode::Orthogonal);
            assert_eq!(again.attrs, preview.attrs);
            assert_eq!(again.style.stroke, preview.style.stroke);
        }
    }
}

#[test]
fn reopening_the_palette_preserves_color_across_lan_and_line_tools() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    net_fixture::register(&mut app.ws.editor, "管理系");
    app.switch_mode(&ctx, Mode::Logical);
    click_label(&mut app, &ctx, "論理配線", left_diagram);
    app.prefs.left = false;
    app.change_parts(Parts::Mine);
    draw_ui(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, pos2(24., 73.));
    assert!(app.prefs.left);
    click_label(&mut app, &ctx, "戻る", left_diagram);
    click_label(&mut app, &ctx, "論理配線", left_diagram);
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    let doc = app.edit().snapshot();
    open_purposes(&mut app, &ctx);
    click_label(&mut app, &ctx, "管理系", |p| p.x < 410.);
    type_network_input(&mut app, &ctx, "VLAN ID", "405");
    choose_line_color(&mut app, &ctx, "#CC3737");
    click_label(&mut app, &ctx, "LANを描く", left_diagram);
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    let first = app.proposed_link(a.clone(), b.clone(), PathMode::Orthogonal);
    assert_eq!(first.style.stroke.as_deref(), Some("#CC3737"));
    choose_line_color(&mut app, &ctx, "自動");
    let reset = app.proposed_link(a, b, PathMode::Orthogonal);
    assert_eq!(reset.style.stroke, None);
    assert_eq!(reset.display_style(&doc).stroke.as_deref(), Some("#16803D"));
    choose_line_color(&mut app, &ctx, "#7741BD");
    click_label(&mut app, &ctx, "LANを描く", left_diagram);
    assert_eq!(app.edit().snapshot(), doc);
    let pos = app.view.map.unwrap().point(pt(2, 20));
    click(&mut app, &ctx, pos);
    let s = app.sheet().shapes.last().unwrap();
    assert_eq!(s.kind, Kind::Segment);
    assert_eq!(s.style.stroke.as_deref(), Some("#7741BD"));
    assert_eq!(s.preset, first.preset);
    assert_eq!(s.attrs["vlan"], "405");
    assert_eq!(doc.presets, app.edit().doc().presets);
    let p = s.preset;
    choose_wire(&mut app, &ctx, "VLAN 405");
    assert_eq!(app.lib.style, p);
    let l = app.proposed_link(
        Endpoint::free(2, 1),
        Endpoint::free(2, 3),
        PathMode::Orthogonal,
    );
    assert_eq!(l.style.stroke.as_deref(), Some("#7741BD"));
}

#[test]
fn typing_a_japanese_purpose_cannot_send_uncommitted_reading_to_a_wire_or_cell() {
    use eg::{Event, ImeEvent::*};
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    let [name, vlan] = ["用途", "VLAN ID"]
        .map(|l| label_position(&mut app, &ctx, l, left_diagram) + vec2(64., 0.));
    click(&mut app, &ctx, name);
    draw_ui(&mut app, &ctx, vec![Event::Text("本社".into())]);
    draw_ui(
        &mut app,
        &ctx,
        vec![Event::Ime(Enabled), Event::Ime(Preedit("かんし".into()))],
    );
    assert_eq!(app.lib.wire.fields["network"], "本社");
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Enter, Default::default())],
    );
    let (p, q) = wire_points(&app, &a, &b);
    click(&mut app, &ctx, p);
    assert!(app.view.wire.is_none() && app.sheet().links.is_empty());
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::PointerMoved(vlan),
            pointer(vlan, true),
            Event::Ime(Preedit(String::new())),
            Event::Ime(Commit("監視".into())),
            Event::Ime(Disabled),
            pointer(vlan, false),
        ],
    );
    assert_eq!(
        app.lib.wire.fields,
        [("network".into(), "本社監視".into())].into()
    );
    assert!(app.view.inline.is_none());
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::Text("205".into()),
            pressed(eg::Key::Enter, Default::default()),
        ],
    );
    click(&mut app, &ctx, p);
    click(&mut app, &ctx, q);
    let l = &app.sheet().links[0];
    assert_eq!(
        l.attrs,
        [
            ("network".into(), "本社監視".into()),
            ("vlan".into(), "205".into())
        ]
        .into()
    );
    assert!(app.sheet().cells.is_empty());
}

#[test]
fn switching_back_to_logical_wiring_after_search_does_not_attach_vlan_to_a_physical_wire() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    app.lib.query = "10GbE".into();
    click_label(&mut app, &ctx, "10GbE", left_diagram);
    assert_eq!(app.active_wiring().unwrap().category, Category::Physical);
    app.close_left_view(&ctx);
    assert!(!left_text(&mut app, &ctx).iter().any(|s| s == "VLAN ID"));
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    type_network_input(&mut app, &ctx, "VLAN ID", "77");
    let l = app.proposed_link(a, b, PathMode::Orthogonal);
    assert_eq!(l.relation, Relation::Network);
    assert_eq!(l.preset, None);
    assert_eq!(l.attrs, [("vlan".into(), "77".into())].into());
}

#[test]
fn a_purpose_can_be_reused_in_two_colors_without_restyling_the_first_line_or_its_legend() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    type_network_input(&mut app, &ctx, "用途", "監視");
    for (from, to, color) in [(&a, &b, "#7741BD"), (&c, &d, "#CC3737")] {
        choose_line_color(&mut app, &ctx, color);
        let (p, q) = wire_points(&app, from, to);
        click(&mut app, &ctx, p);
        click(&mut app, &ctx, q);
    }
    escape(&mut app, &ctx);
    let doc = app.edit().doc();
    let entries = doc.legend_candidates(app.sheet(), &[]);
    assert_eq!(entries.len(), 2);
    for (l, c) in app.sheet().links.iter().zip(["#7741BD", "#CC3737"]) {
        assert_eq!(l.style.stroke.as_deref(), Some(c));
        assert!(
            entries
                .iter()
                .any(|e| e.attrs["network"] == "監視" && e.style.stroke.as_deref() == Some(c))
        );
    }
    wire_menu(&mut app, &ctx);
    assert_eq!(
        left_text(&mut app, &ctx)
            .iter()
            .filter(|s| *s == "監視")
            .count(),
        2
    );
}

fn open_wire_picker(app: &mut App, ctx: &Context, label: &str, right: bool) {
    let at = label_position(app, ctx, label, |p| {
        if right { p.x > 1150. } else { left_diagram(p) }
    });
    let x = if right {
        app.view.map.unwrap().zone.right() + 242.
    } else {
        label_position(app, ctx, "★", left_diagram).x
    };
    click(app, ctx, pos2(x, at.y));
}

#[test]
fn wire_picker_reselecting_an_empty_field_keeps_the_subnet_and_history() {
    for (name, field, choice) in [
        (None, "VLAN ID", "VLAN なし"),
        (Some("保守"), "VLAN ID", "VLAN なし"),
        (Some("VLAN 317"), "用途", "用途なし"),
    ] {
        let (mut app, ctx, [a, b, ..]) = wire_fixture();
        app.switch_mode(&ctx, Mode::Logical);
        let mut link = Link::new(a, b);
        link.relation = Relation::Network;
        if let Some(name) = name {
            let mut preset = net_fixture::network(name);
            if field == "用途" {
                preset.attrs.insert("vlan".into(), "317".into());
            }
            preset.attrs.insert("subnet".into(), "192.0.2.0/24".into());
            link.preset = Some(preset.id);
            assert!(app.exec(Command::AddPreset { preset }));
        } else {
            link.attrs.insert("subnet".into(), "192.0.2.0/24".into());
        }
        let id = link.id;
        assert!(app.exec(Command::AddLink { link }));
        app.objects(vec![id], None);
        let before = app.edit().snapshot();
        let serial = app.edit().serial();
        open_wire_picker(&mut app, &ctx, field, true);
        click_label(&mut app, &ctx, choice, |p| p.x > 950.);
        assert_eq!(app.edit().serial(), serial, "{name:?} {choice}");
        assert_eq!(app.edit().doc(), &*before);
        app.history(false);
        assert!(app.sheet().links.is_empty());
    }
}

#[test]
fn wire_picker_clearing_a_purpose_keeps_the_definition_and_its_style() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let mut preset = net_fixture::network("保守");
    preset.attrs.insert("vlan".into(), "317".into());
    preset.attrs.insert("subnet".into(), "192.0.2.0/24".into());
    preset.style.stroke = Some("#D1353B".into());
    preset.style.width = Some(5);
    preset.style.dashed = Some(false);
    assert!(app.exec(Command::AddPreset {
        preset: preset.clone()
    }));
    app.start_connection(preset.id);
    app.connect(a, b, PathMode::Orthogonal);
    app.cancel();
    let before = app.sheet().links[0].clone();
    app.objects(vec![before.id], None);
    open_wire_picker(&mut app, &ctx, "用途", true);
    click_label(&mut app, &ctx, "用途なし", |p| p.x > 950.);
    let wire = &app.sheet().links[0];
    assert_eq!(wire.preset, Some(preset.id));
    assert_eq!(wire.attrs["network"], "");
    let doc = app.edit().doc();
    assert_eq!(wire.display_style(doc), before.display_style(doc));
    assert_eq!(
        doc.attributes(wire.preset, &wire.attrs)["subnet"],
        "192.0.2.0/24"
    );

    preset.attrs.insert("vlan".into(), "318".into());
    preset.style.stroke = Some("#056399".into());
    assert!(app.exec(Command::UpdatePreset {
        preset,
        confirm: true
    }));
    let doc = app.edit().doc();
    let wire = &app.sheet().links[0];
    assert_eq!(doc.attributes(wire.preset, &wire.attrs)["vlan"], "318");
    assert_eq!(wire.display_style(doc).stroke.as_deref(), Some("#056399"));
    assert_eq!(wire.attrs["network"], "");
    app.objects(vec![before.id], None);
    open_wire_picker(&mut app, &ctx, "VLAN ID", true);
    click_label(&mut app, &ctx, "VLAN なし", |p| p.x > 950.);
    let wire = &app.sheet().links[0];
    assert_eq!(wire.attrs["vlan"], "");
    assert_eq!(wire.attrs["subnet"], "");
    app.history(false);
    app.history(false);
    app.history(false);
    assert_eq!(before, app.sheet().links[0]);
}

#[test]
fn both_pickers_apply_saved_and_in_use_networks_to_new_wires_lans_and_only_the_selected_line() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let mut saved = net_fixture::network("保守");
    saved.attrs = [
        ("vlan".into(), "210".into()),
        ("subnet".into(), "192.0.2.0/24".into()),
    ]
    .into();
    let pid = saved.id;
    app.exec(Command::AddPreset { preset: saved });
    let first = app.edit().snapshot();
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    open_wire_picker(&mut app, &ctx, "VLAN ID", false);
    click_label(&mut app, &ctx, "VLAN 210  保守", |p| p.x < 550.);
    assert_eq!(app.lib.style, Some(pid));
    assert_eq!(first, app.edit().snapshot());
    for (from, to) in [(a, b), (c, d)] {
        app.connect(from, to, PathMode::Orthogonal);
    }
    let old = app.sheet().links[0].clone();
    let target = app.sheet().links[1].id;
    app.cancel();
    app.objects(vec![target], None);
    let value = label_position(&mut app, &ctx, "VLAN ID", |p| p.x > 1150.);
    click(&mut app, &ctx, value + vec2(78., 0.));
    draw_ui(
        &mut app,
        &ctx,
        vec![
            pressed(eg::Key::A, eg::Modifiers::COMMAND),
            eg::Event::Text("220".into()),
            pressed(eg::Key::Enter, Default::default()),
        ],
    );
    assert_eq!(app.sheet().link(target).unwrap().attrs["vlan"], "220");
    let attrs = app
        .edit()
        .doc()
        .attributes(Some(pid), &app.sheet().link(target).unwrap().attrs);
    assert!(attrs.get("subnet").is_none_or(String::is_empty));
    assert_eq!(old, app.sheet().links[0]);
    assert_eq!(app.edit().doc().presets, first.presets);
    click_label(&mut app, &ctx, "LANを描く", left_diagram);
    open_wire_picker(&mut app, &ctx, "用途", false);
    click_label(&mut app, &ctx, "保守  VLAN 220", |p| p.x < 510.);
    assert_eq!(app.lib.wire.fields["vlan"], "220");
    assert_eq!(app.tool, Tool::Draw(Kind::Segment));
    app.cancel();
    app.objects(vec![target], None);
    open_wire_picker(&mut app, &ctx, "VLAN ID", true);
    click_label(&mut app, &ctx, "VLAN 210  保守", |p| p.x > 950.);
    let next = app.sheet().link(target).unwrap();
    assert!(next.attrs.is_empty(), "{:?}", next.attrs);
    assert_eq!(next.preset, Some(pid));
    assert_eq!(old, app.sheet().links[0]);
    assert_eq!(app.edit().doc().presets, first.presets);
    wire_menu(&mut app, &ctx);
    assert!(!left_text(&mut app, &ctx).iter().any(|t| t == "VLAN 220"));
    app.history(false);
    assert!(left_text(&mut app, &ctx).iter().any(|t| t == "VLAN 220"));
}

#[test]
fn sheet_label_switch_preserves_wiring_and_restores_the_inspector_for_the_selected_link() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let right = |p: Pos2| p.x > 1100. && p.y < 820.;
    let footer = |p: Pos2| p.y > 820.;
    let (p, q) = wire_points(&app, &a, &b);
    choose_wire(&mut app, &ctx, "10GbE");
    click(&mut app, &ctx, p);
    click_label(&mut app, &ctx, "配線ラベル", footer);
    assert_eq!(app.view.wire, Some(a));
    click(&mut app, &ctx, q);
    assert_eq!(app.sheet().links.len(), 1);
    let link = app.sheet().links[0].clone();
    let id = link.id;
    let diagram = |p: Pos2| p.x > 255. && p.x < 1100. && p.y > 100. && p.y < 820.;
    assert!(
        !labels_in(&mut app, &ctx, diagram)
            .iter()
            .any(|v| v == "10 GbE")
    );
    app.cancel();
    app.objects(vec![id], None);
    let hidden = labels_in(&mut app, &ctx, right);
    assert!(!hidden.iter().any(|s| s == "速度・媒体を表示"));
    click_label(&mut app, &ctx, "一括で表示", right);
    assert_eq!(app.single(), Some(id));
    assert_eq!(app.sheet().links[0], link);
    assert!(
        labels_in(&mut app, &ctx, diagram)
            .iter()
            .any(|v| v == "10 GbE")
    );
    label_position(&mut app, &ctx, "速度・媒体を表示", right);
    app.history(false);
    assert!(
        !labels_in(&mut app, &ctx, diagram)
            .iter()
            .any(|v| v == "10 GbE")
    );
    app.switch_mode(&ctx, Mode::Logical);
    click_label(&mut app, &ctx, "配線ラベル", footer);
    assert!(
        labels_in(&mut app, &ctx, diagram)
            .iter()
            .any(|v| v == "10 GbE")
    );
    assert_eq!(app.sheet().links[0], link);
}

#[test]
fn sheet_networks_do_not_outlive_usage_or_duplicate_manual_definitions() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let mut saved = net_fixture::network("登録済み");
    saved.attrs.insert("vlan".into(), "411".into());
    app.exec(Command::AddPreset {
        preset: saved.clone(),
    });
    let before = app.edit().doc().presets.clone();
    let mut ids = vec![];
    for (from, to, name, id) in [
        (a.clone(), b.clone(), "登録済み", "411"),
        (a, b, "作図中", "412"),
        (c, d, "作図中", "412"),
    ] {
        let mut link = Link::new(from, to);
        link.relation = Relation::Network;
        link.attrs = [("network".into(), name.into()), ("vlan".into(), id.into())].into();
        link.style.stroke = saved.style.stroke.clone();
        ids.push(link.id);
        assert!(app.exec(Command::AddLink { link }));
    }
    wire_menu(&mut app, &ctx);
    let labels = left_text(&mut app, &ctx);
    assert_eq!(labels.iter().filter(|s| *s == "VLAN 411").count(), 1);
    assert_eq!(labels.iter().filter(|s| *s == "VLAN 412").count(), 1);
    let id = ids.pop().unwrap();
    assert!(app.exec(Command::Delete { ids, confirm: true }));
    assert!(left_text(&mut app, &ctx).iter().any(|s| s == "VLAN 412"));
    assert!(app.exec(Command::Delete {
        ids: vec![id],
        confirm: true
    }));
    let labels = left_text(&mut app, &ctx);
    assert!(!labels.iter().any(|s| s == "VLAN 412"));
    assert!(labels.iter().any(|s| s == "VLAN 411"));
    assert_eq!(app.edit().doc().presets, before);
}

#[test]
fn inspector_type_buttons_switch_only_the_selected_line_without_stale_controls() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    let pid = app
        .edit()
        .doc()
        .presets
        .iter()
        .find(|p| p.name == "10GbE")
        .unwrap()
        .id;
    app.start_connection(pid);
    app.connect(a, b, PathMode::Orthogonal);
    app.connect(c, d, PathMode::Orthogonal);
    app.cancel();
    let untouched = app.sheet().links[0].clone();
    let id = app.sheet().links[1].id;
    app.objects(vec![id], None);
    let right = |p: Pos2| p.x > 1160.;
    for (label, mode, active, other) in [
        ("論理配線", Relation::Network, "VLAN ID", "速度"),
        ("物理配線", Relation::Physical, "速度", "VLAN ID"),
    ] {
        click_label(&mut app, &ctx, label, right);
        let wire = app.sheet().link(id).unwrap();
        assert_eq!(wire.relation, mode);
        assert_eq!(app.sheet().links[0], untouched);
        assert_eq!(wire.preset, Some(pid));
        assert_eq!(
            render::link_label(app.edit().doc(), wire),
            if mode == Relation::Network {
                ""
            } else {
                "10 GbE"
            }
        );
        let labels = labels_in(&mut app, &ctx, right);
        assert!(labels.iter().any(|v| v == active), "{labels:?}");
        assert!(
            !labels.iter().any(|v| v == other
                || matches!(
                    v.as_str(),
                    "定義を変更…"
                        | "定義を適用…"
                        | "文字色"
                        | "定義と凡例"
                        | "線の詳細"
                        | "備考と凡例の説明"
                )),
            "{labels:?}"
        );
    }
    app.history(false);
    assert_eq!(app.sheet().link(id).unwrap().relation, Relation::Network);
}

#[test]
fn definition_manager_starts_in_context_and_takes_a_vlan_without_a_purpose() {
    let (mut app, ctx, _) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let before = app.edit().snapshot();
    click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
    assert!(!left_text(&mut app, &ctx).iter().any(|s| s == "10GbE"));
    definition_tab(&mut app, &ctx, true);
    assert_eq!(definition_table(&app).category, Category::Physical);
    label_position(&mut app, &ctx, "10GbE", |p| p.x > 300.);
    definition_tab(&mut app, &ctx, false);
    let field = label_position(&mut app, &ctx, "VLAN ID", |p| p.x > 330. && p.x < 1040.);
    click(&mut app, &ctx, field + vec2(0., 32.));
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("310".into())]);
    let labels = labels_in(&mut app, &ctx, |p| p.x > 335. && p.x < 1040.);
    assert!(
        !labels
            .iter()
            .any(|s| s == "文字の詳細" || s == "塗り" || s.contains("別の用途名")),
        "{labels:?}"
    );
    click_label(&mut app, &ctx, "登録", |p| p.x > 330.);
    let net = app.edit().doc().presets.last().unwrap();
    assert_eq!(net.category, Category::Network);
    assert_eq!(net.name, "VLAN 310");
    assert_eq!(net.network_name(), None);
    assert_eq!(net.attrs["vlan"], "310");
    assert_eq!(app.edit().doc().sheets, before.sheets);
}

#[test]
fn changing_an_in_use_network_is_sheet_scoped_and_keeps_notes_and_custom_ends() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let mut ids = vec![];
    for (start, end, vlan) in [(a.clone(), b.clone(), "310"), (c, d, "310"), (a, b, "320")] {
        let mut l = Link::new(start, end);
        l.relation = Relation::Network;
        l.attrs = [
            ("network".into(), "監視".into()),
            ("vlan".into(), vlan.into()),
            ("start_ip".into(), ".254".into()),
            ("notes".into(), "local".into()),
        ]
        .into();
        l.style.end_marker = Some(LineMarker {
            kind: MarkerKind::Arrow,
            size: MarkerSize::Large,
        });
        ids.push(l.id);
        assert!(app.exec(Command::AddLink { link: l }));
    }
    let before = app.edit().snapshot();
    click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
    select_usage(&mut app, &ctx, "310");
    label_position(&mut app, &ctx, "使用中 2件", |p| p.x > 300.);
    draw_ui(
        &mut app,
        &ctx,
        vec![
            pressed(eg::Key::A, eg::Modifiers::COMMAND),
            eg::Event::Text("311".into()),
        ],
    );
    assert_eq!(app.edit().snapshot(), before);
    apply_definition_edits(&mut app, &ctx);
    for id in &ids[..2] {
        let mut expected = before.sheets[0].link(*id).unwrap().clone();
        expected.attrs.insert("vlan".into(), "311".into());
        assert_eq!(*app.sheet().link(*id).unwrap(), expected);
    }
    assert_eq!(
        app.sheet().link(ids[2]).unwrap(),
        before.sheets[0].link(ids[2]).unwrap()
    );
    assert_eq!(app.edit().doc().presets, before.presets);
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn in_use_vlan_offers_the_same_thick_line_as_registration_and_changes_only_its_wires() {
    for register in [false, true] {
        let (mut app, ctx, [a, b, c, d]) = wire_fixture();
        app.switch_mode(&ctx, Mode::Logical);
        for (start, end, width) in [(a, b, 3), (c, d, 2)] {
            let mut wire = Link::new(start, end);
            wire.relation = Relation::Network;
            wire.attrs.insert("vlan".into(), "310".into());
            wire.style.width = Some(width);
            assert!(app.exec(Command::AddLink { link: wire }));
        }
        let mut lan = Shape::new(Kind::Segment, "", rect(2, 24, 24, 1));
        lan.attrs.insert("vlan".into(), "310".into());
        lan.style.width = Some(7);
        let lan_id = lan.id;
        assert!(app.exec(Command::AddShape { shape: lan }));
        let before = app.edit().snapshot();
        click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
        select_usage(&mut app, &ctx, "310");
        let modal = |p: Pos2| p.x > 400. && p.y > 170.;
        label_position(&mut app, &ctx, "使用中 3件", |p| p.x > 300.);
        edit_used_pattern(&mut app, &ctx, "太線");
        if register {
            click_label(&mut app, &ctx, "文書に登録", modal);
        }
        assert_eq!(app.edit().snapshot(), before);
        apply_definition_edits(&mut app, &ctx);
        for l in &app.sheet().links {
            assert_eq!(l.display_style(app.edit().doc()).width, Some(4));
            assert_eq!(l.style.width, (!register).then_some(4));
            assert_eq!(l.preset.is_some(), register);
            assert!(!l.is_trunk());
        }
        assert_eq!(app.sheet().shape(lan_id).unwrap().style.width, Some(7));
        app.history(false);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn registering_a_used_vlan_ignores_the_inactive_physical_line_style() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let p = app
        .edit()
        .doc()
        .presets
        .iter()
        .find(|p| p.name == "10G SR")
        .unwrap()
        .id;
    app.start_connection(p);
    app.connect(a, b, PathMode::Orthogonal);
    app.use_tool(Tool::Select);
    app.objects(vec![app.sheet().links[0].id], None);
    let right = |p: Pos2| p.x > 1120.;
    click_label(&mut app, &ctx, "論理配線", right);
    let value = label_position(&mut app, &ctx, "VLAN ID", right);
    click(&mut app, &ctx, value + vec2(78., 0.));
    draw_ui(
        &mut app,
        &ctx,
        vec![
            pressed(eg::Key::A, eg::Modifiers::COMMAND),
            eg::Event::Text("123".into()),
            pressed(eg::Key::Enter, Default::default()),
        ],
    );
    let link = &app.sheet().links[0];
    assert_eq!(link.preset, Some(p));
    assert_eq!(link.relation, Relation::Network);
    let before = app.edit().snapshot();
    let style = link.display_style(&before);
    click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
    select_usage(&mut app, &ctx, "123");
    let modal = |p: Pos2| p.x > 375. && p.x < 995.;
    click_label(&mut app, &ctx, "文書に登録", modal);
    apply_definition_edits(&mut app, &ctx);
    let doc = app.edit().doc();
    let link = &app.sheet().links[0];
    assert_ne!(link.preset, Some(p));
    assert_eq!(link.attrs["speed"], "10GbE");
    assert_eq!(link.attrs["medium"], "MMF");
    assert_eq!(
        doc.preset(link.preset.unwrap()).unwrap().preview_style(),
        style
    );
    assert_eq!(link.display_style(doc), style);
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn registering_a_used_vlan_keeps_inherited_width_live_and_manual_width_local() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let mut p = net_fixture::network("保守");
    p.attrs.insert("vlan".into(), "100".into());
    p.style.width = Some(7);
    assert!(app.exec(Command::AddPreset { preset: p.clone() }));
    for (y, width) in [(22, None), (24, Some(5))] {
        let mut link = Link::new(Endpoint::free(2, y), Endpoint::free(12, y));
        link.relation = Relation::Network;
        link.preset = Some(p.id);
        link.attrs.insert("vlan".into(), "123".into());
        link.style.width = width;
        assert!(app.exec(Command::AddLink { link }));
    }
    let doc = app.edit().doc();
    let mut usage = library::networks::choices(doc, app.sheet())
        .into_iter()
        .find(|n| !n.saved())
        .unwrap()
        .usage();
    usage.register = true;
    let mut preset = usage.draft.clone();
    assert_eq!(preset.style.width, Some(7));
    assert!(app.batch(usage.commands(doc, app.sheet(), &Default::default())));
    preset.style.width = Some(10);
    assert!(app.exec(Command::UpdatePreset {
        preset: preset.clone(),
        confirm: true
    }));
    app.start_connection(preset.id);
    app.connect(a, b, PathMode::Orthogonal);
    let wires = &app.sheet().links;
    assert_eq!(wires[0].style.width, None);
    assert_eq!(wires[1].style.width, Some(5));
    assert_eq!(
        wires[0].display_style(app.edit().doc()),
        wires[2].display_style(app.edit().doc())
    );
    assert_eq!(wires[0].display_style(app.edit().doc()).width, Some(10));
}

#[test]
fn mixed_definition_and_override_styles_have_no_order_dependent_default() {
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let (mut app, ctx, _) = wire_fixture();
        app.switch_mode(&ctx, Mode::Logical);
        let mut p = net_fixture::network("受注");
        p.attrs.insert("vlan".into(), "200".into());
        p.style.width = Some(7);
        p.style.dashed = Some(false);
        let mut q = p.clone();
        q.id = Id::new_v4();
        q.attrs.insert("vlan".into(), "300".into());
        let presets = [p.id, p.id, q.id];
        assert!(app.batch(vec![
            Command::AddPreset { preset: p },
            Command::AddPreset { preset: q }
        ]));
        for (y, index) in [22, 24, 26].into_iter().zip(order) {
            let mut l = Link::new(Endpoint::free(2, y), Endpoint::free(12, y));
            l.relation = Relation::Network;
            l.preset = Some(presets[index]);
            l.attrs.insert("vlan".into(), "123".into());
            if index == 1 {
                l.style.width = Some(3);
                l.style.dashed = Some(true);
            }
            assert!(app.exec(Command::AddLink { link: l }));
        }
        let styles = |app: &App| {
            app.sheet()
                .links
                .iter()
                .map(|l| l.display_style(app.edit().doc()))
                .collect::<Vec<_>>()
        };
        let before = styles(&app);
        let doc = app.edit().doc();
        let mut usage = library::networks::choices(doc, app.sheet())
            .into_iter()
            .find(|n| !n.saved())
            .unwrap()
            .usage();
        usage.register = true;
        assert_eq!(usage.ids.len(), 3);
        assert_eq!(
            (usage.draft.style.width, usage.draft.style.dashed),
            (None, None),
            "{order:?}"
        );
        assert!(app.batch(usage.commands(doc, app.sheet(), &Default::default())));
        assert_eq!(styles(&app), before);
        let mut next = Link::new(Endpoint::free(2, 28), Endpoint::free(12, 28));
        next.relation = Relation::Network;
        let plain = next.display_style(app.edit().doc());
        next.preset = Some(usage.draft.id);
        assert!(app.exec(Command::AddLink { link: next }));
        let actual = &styles(&app)[3];
        assert_eq!((actual.width, actual.dashed), (plain.width, plain.dashed));
    }
}

#[test]
fn registering_one_vlan_from_different_presets_keeps_each_lines_appearance() {
    for reverse in [false, true] {
        let (mut app, ctx, _) = wire_fixture();
        app.switch_mode(&ctx, Mode::Logical);
        let mut p = net_fixture::network("受注");
        p.attrs.insert("vlan".into(), "200".into());
        p.style.width = Some(7);
        p.style.dashed = Some(false);
        let mut q = p.clone();
        q.id = Id::new_v4();
        q.attrs.insert("vlan".into(), "300".into());
        q.style.width = None;
        q.style.dashed = None;
        let mut sources = [p.id, q.id];
        if reverse {
            sources.reverse()
        }
        assert!(app.batch(vec![
            Command::AddPreset { preset: p },
            Command::AddPreset { preset: q }
        ]));
        for (y, id) in [22, 24].into_iter().zip(sources) {
            let mut link = Link::new(Endpoint::free(2, y), Endpoint::free(12, y));
            link.relation = Relation::Network;
            link.preset = Some(id);
            link.attrs.insert("vlan".into(), "123".into());
            assert!(app.exec(Command::AddLink { link }));
        }
        let styles = |app: &App| {
            app.sheet()
                .links
                .iter()
                .map(|l| l.display_style(app.edit().doc()))
                .collect::<Vec<_>>()
        };
        let before = styles(&app);
        let doc = app.edit().doc();
        let mut usage = library::networks::choices(doc, app.sheet())
            .into_iter()
            .find(|n| !n.saved())
            .unwrap()
            .usage();
        usage.register = true;
        assert_eq!(usage.ids.len(), 2);
        let id = usage.draft.id;
        assert!(app.batch(usage.commands(doc, app.sheet(), &Default::default())));
        assert!(app.sheet().links.iter().all(|l| l.preset == Some(id)));
        assert_eq!(styles(&app), before);
    }
}

#[test]
fn registration_from_usage_is_explicit_atomic_and_preserves_anonymous_lan_ends() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let mut link = Link::new(a, b);
    let mut lan = Shape::new(Kind::Segment, "", rect(20, 12, 10, 1));
    link.relation = Relation::Network;
    lan.attrs = [
        ("network".into(), "保守".into()),
        ("vlan".into(), "641".into()),
        ("subnet".into(), "192.0.2.0/24".into()),
    ]
    .into();
    link.attrs = lan.attrs.clone();
    link.attrs.insert("end_ip".into(), ".12".into());
    link.style = Style {
        width: Some(4),
        end_marker: Some(LineMarker {
            kind: MarkerKind::Arrow,
            size: MarkerSize::Small,
        }),
        ..Default::default()
    };
    let ids = vec![link.id, lan.id];
    assert!(app.batch(vec![
        Command::AddShape { shape: lan.clone() },
        Command::AddLink { link: link.clone() }
    ]));
    let before = app.edit().snapshot();
    click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
    let edit = |app: &mut App| {
        select_usage(app, &ctx, "641");
        click_label(app, &ctx, "文書に登録", |p| p.x > 375. && p.x < 995.);
    };
    let modal = |p: Pos2| p.x > 375. && p.x < 995.;
    edit(&mut app);
    click_label(&mut app, &ctx, "キャンセル", modal);
    assert_eq!(app.edit().snapshot(), before);
    edit(&mut app);
    apply_definition_edits(&mut app, &ctx);
    assert!(app.dialog.is_none());
    let registered = app.edit().snapshot();
    assert_eq!(registered.presets.len(), before.presets.len() + 1);
    let preset = registered.presets.last().unwrap();
    assert_eq!(preset.name, "保守");
    assert_eq!(preset.attrs["vlan"], "641");
    assert!(!preset.attrs.contains_key("end_ip"));
    let net = app.sheet().link(link.id).unwrap();
    assert_eq!(net.preset, Some(preset.id));
    assert_eq!(net.attrs["end_ip"], ".12");
    assert_eq!(net.style.end_marker, link.style.end_marker);
    assert_eq!(net.style.width, link.style.width);
    assert_eq!(app.sheet().shape(lan.id).unwrap().preset, Some(preset.id));
    assert_eq!(
        library::networks::choices(&registered, app.sheet()).len(),
        1
    );
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
    app.history(true);
    assert_eq!(app.edit().snapshot(), registered);
    app.exec(Command::Delete { ids, confirm: true });
    app.add_sheet();
    let after = app.edit().doc();
    let list = library::networks::choices(after, app.sheet());
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id(), Some(preset.id));
    assert_eq!(list[0].get("vlan"), "641");
}

#[test]
fn trunk_setup_on_a_blank_document_explains_where_to_register_the_first_network() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    app.connect_as(a, b, PathMode::Orthogonal, Relation::Network);
    click_label(&mut app, &ctx, "トランク", |p| p.x > 1090.);
    let before = app.edit().snapshot();
    click_label(&mut app, &ctx, "詳細…", |p| p.x > 1090.);
    click_label(&mut app, &ctx, "NW定義を開く", |p| p.x > 335.);
    assert_eq!(definition_table(&app).category, Category::Network);
    assert_eq!(app.edit().snapshot(), before);
    label_position(&mut app, &ctx, "VLAN ID", |p| p.x > 330.);
    escape(&mut app, &ctx);
    assert!(matches!(app.dialog, Some(Dialog::Trunk(..))));
}

#[test]
fn switching_a_cable_to_an_empty_network_keeps_the_layer_switch_even_on_the_general_tab() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.connect_as(a, b, PathMode::Orthogonal, Relation::Physical);
    app.switch_mode(&ctx, Mode::Rough);
    let right = |p: Pos2| p.x > 1150.;
    click_label(&mut app, &ctx, "論理配線", right);
    label_position(&mut app, &ctx, "用途", right);
    click_label(&mut app, &ctx, "物理配線", right);
    label_position(&mut app, &ctx, "速度", right);
    assert_eq!(app.sheet().links[0].relation, Relation::Physical);
}

#[test]
fn a_reused_network_shows_and_draws_the_same_stroke_without_copying_arrowheads() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let mut wire = Link::new(a, b);
    wire.relation = Relation::Network;
    wire.attrs = [
        ("network".into(), "保守".into()),
        ("vlan".into(), "320".into()),
    ]
    .into();
    wire.style = Style {
        width: Some(3),
        dashed: Some(false),
        stroke: Some("#087B75".into()),
        end_marker: Some(LineMarker {
            kind: MarkerKind::Arrow,
            size: MarkerSize::Large,
        }),
        ..Style::default()
    };
    assert!(app.exec(Command::AddLink { link: wire.clone() }));
    let want = wire.display_style(app.edit().doc()).without_markers();
    let choices = library::networks::choices(app.edit().doc(), app.sheet());
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0].style(), want);
    assert_eq!(choices[0].clone().usage().draft.preview_style(), want);
    choose_wire(&mut app, &ctx, "VLAN 320");
    let preview = app.proposed_link(c.clone(), d.clone(), PathMode::Orthogonal);
    assert_eq!(preview.display_style(app.edit().doc()), want);
    app.cancel();
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    open_wire_picker(&mut app, &ctx, "VLAN ID", false);
    click_label(&mut app, &ctx, "VLAN 320  保守", |p| p.x < 550.);
    app.connect(c, d, PathMode::Orthogonal);
    let mut second = app.sheet().links[1].clone();
    assert_eq!(second.display_style(app.edit().doc()), want);
    assert_eq!(
        app.edit().doc().legend_candidates(app.sheet(), &[]).len(),
        1
    );
    // Distinct local formatting must not turn a single VLAN into several choices.
    second.style.dashed = Some(true);
    second.style.width = Some(1);
    assert!(app.exec(Command::UpdateLink { link: second }));
    let choices = library::networks::choices(app.edit().doc(), app.sheet());
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0].style().dashed, Some(false));
    assert_eq!(choices[0].style().width, Some(2));
    assert_eq!(app.sheet().link(wire.id).unwrap().style, wire.style);
}

#[test]
fn parallel_move_by_keyboard_and_drag_keeps_the_same_two_device_faces_and_preview() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.switch_mode(&ctx, Mode::Logical);
    let a = Shape::new(Kind::Device, "SW", rect(2, 2, 14, 4));
    let b = Shape::new(Kind::Device, "L3", rect(2, 15, 14, 4));
    let mut wire = Link::new(a.anchor_at(pt(9, 6)), b.anchor_at(pt(9, 15)));
    wire.relation = Relation::Network;
    let id = wire.id;
    assert!(app.batch(vec![
        Command::AddShape { shape: a },
        Command::AddShape { shape: b },
        Command::AddLink { link: wire }
    ]));
    app.objects(vec![id], None);
    draw_ui(&mut app, &ctx, vec![]);
    let m = app.view.map.unwrap();
    let from = m.point(pt(9, 10));
    let to = m.point(pt(11, 11));
    wire_button(&mut app, &ctx, from, true);
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(to)]);
    let preview = app.edit().wire_preview().unwrap().1.clone();
    assert_eq!(
        preview.sheets[0].link(id).unwrap().route.points,
        [pt(11, 6), pt(11, 15)]
    );
    wire_button(&mut app, &ctx, to, false);
    assert_eq!(app.edit().doc(), &preview);
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::ArrowLeft, Default::default())],
    );
    assert_eq!(
        app.sheet().link(id).unwrap().route.points,
        [pt(10, 6), pt(10, 15)]
    );
    assert_eq!(app.sheet().links.len(), 1);
}

#[test]
fn logical_palette_is_reversible_and_switches_networks_while_drawing() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    for number in ["100", "200"] {
        let mut preset = net_fixture::network("管理系");
        preset.id = Id::new_v4();
        preset.name = format!("VLAN {number}");
        preset.attrs.insert("vlan".into(), number.into());
        assert!(app.exec(Command::AddPreset { preset }));
    }
    let before = app.edit().snapshot();
    let initial = label_position(&mut app, &ctx, "線を引く", left_diagram);
    for tool in ["線を引く", "LANを描く"] {
        click_label(&mut app, &ctx, tool, left_diagram);
        label_position(&mut app, &ctx, "VLAN ID", left_diagram);
        assert_eq!(
            initial,
            label_position(&mut app, &ctx, "線を引く", left_diagram)
        );
        click_label(&mut app, &ctx, tool, left_diagram);
        assert_eq!(app.tool, Tool::Select);
        assert!(!left_text(&mut app, &ctx).contains(&"用途".to_owned()));
        assert_eq!(app.edit().snapshot(), before);
    }
    choose_wire(&mut app, &ctx, "VLAN 100");
    let (from, to) = wire_points(&app, &a, &b);
    click(&mut app, &ctx, from);
    choose_wire(&mut app, &ctx, "VLAN 200");
    assert_eq!(app.view.wire, Some(a.clone()));
    click(&mut app, &ctx, to);
    let link = &app.sheet().links[0];
    assert_eq!(render::link_label(app.edit().doc(), link), "VLAN 200");
    assert_eq!(link.start, a);
    assert_eq!(link.end, b);
    escape(&mut app, &ctx);
    assert_eq!(app.tool, Tool::Select);
}

fn open_network_table(app: &mut App, ctx: &Context) {
    if app.dialog.is_none() {
        open_definitions(app, ctx);
    }
    if definition_table(app).category != Category::Network {
        definition_tab(app, ctx, false);
    }
    assert_eq!(definition_table(app).category, Category::Network);
}

fn wire_menu(app: &mut App, ctx: &Context) {
    let label = if app.prefs.mode == Mode::Physical {
        "速度・媒体を選択"
    } else {
        "用途・VLANを選択"
    };
    let at = label_position(app, ctx, "線を引く", left_diagram);
    if matches!(app.tool, Tool::Link(_) | Tool::Draw(Kind::Segment)) {
        click(app, ctx, at + vec2(0., 34.));
    } else {
        click_label(app, ctx, label, left_diagram);
    }
}
fn wire_details(app: &mut App, ctx: &Context) {
    if !app.lib.wire_options {
        let x = label_position(app, ctx, "★", left_diagram).x;
        let y = label_position(app, ctx, "線を引く", left_diagram).y;
        click(app, ctx, pos2(x, y + 34.));
    }
    assert!(app.lib.wire_options);
}
fn select_usage(app: &mut App, ctx: &Context, value: &str) {
    open_network_table(app, ctx);
    click_label(app, ctx, value, |p| p.x > 365. && p.x < 570. && p.y > 100.);
    let page = definition_table(app);
    assert!(page.used.iter().any(|r| r.draft.id == page.active));
}
fn choose_wire(app: &mut App, ctx: &Context, name: &str) {
    wire_menu(app, ctx);
    click_label(app, ctx, name, |p| p.x < 325. && p.y > 100.);
}
fn define_from_picker(app: &mut App, ctx: &Context, physical: bool) {
    wire_menu(app, ctx);
    click_label(
        app,
        ctx,
        if physical {
            "物理NWを定義…"
        } else {
            "論理NWを定義…"
        },
        |p| p.x < 315.,
    );
    assert!(matches!(app.dialog, Some(Dialog::Networks(_))));
}
#[test]
fn network_manager_preserves_wiring_and_the_selected_palette_when_toggled() {
    let (mut app, ctx, [a, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    app.use_tool(Tool::Link(PathMode::Straight));
    app.lib.wire.fields.insert("vlan".into(), "110".into());
    app.view.wire = Some(a.clone());
    let before = app.edit().snapshot();
    let saved = app.selection.clone();
    for close_by_escape in [false, true] {
        click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
        assert_eq!(app.lib.panel, Panel::Parts);
        assert_eq!(definition_table(&app).category, Category::Network);
        if close_by_escape {
            escape(&mut app, &ctx);
        } else {
            click_label(&mut app, &ctx, "キャンセル", |p| p.x > 300.);
        }
        assert!(app.dialog.is_none());
        assert_eq!(app.lib.panel, Panel::Parts);
        assert_eq!(app.selection, saved);
        assert_eq!(app.tool, Tool::Link(PathMode::Straight));
        assert_eq!(app.view.wire.as_ref(), Some(&a));
        assert_eq!(app.lib.wire.fields["vlan"], "110");
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn definition_table_groups_only_current_sheet_uses_and_preserves_other_fields() {
    for (kind, relation, key, old, new) in [
        (Category::Network, Relation::Network, "vlan", "270", "271"),
        (
            Category::Physical,
            Relation::Physical,
            "speed",
            "50GbE",
            "25GbE",
        ),
    ] {
        let (mut app, ctx, [a, b, c, d]) = wire_fixture();
        let saved = Preset {
            category: kind,
            name: "登録済み回線".into(),
            id: Id::new_v4(),
            attrs: [(key.into(), old.into())].into(),
            ..Default::default()
        };
        assert!(app.exec(Command::AddPreset {
            preset: saved.clone()
        }));
        for (i, (from, to)) in [
            (a.clone(), b.clone()),
            (c.clone(), d.clone()),
            (a, b),
            (c, d),
        ]
        .into_iter()
        .enumerate()
        {
            let mut link = Link::new(from, to);
            link.relation = relation;
            link.name = format!("回線{i}");
            if i == 2 {
                link.preset = Some(saved.id);
            } else {
                link.attrs.insert(key.into(), old.into());
                if kind == Category::Network {
                    link.attrs.insert("network".into(), saved.name.clone());
                }
            }
            link.attrs.insert("notes".into(), format!("配線メモ{i}"));
            if i == 3 {
                link.style.stroke = Some("#B3261E".into());
            }
            assert!(app.exec(Command::AddLink { link }));
        }
        let before = app.edit().snapshot();
        app.new_definition(&ctx, kind);
        let Some(Dialog::Networks(table)) = &mut app.dialog else {
            panic!()
        };
        let table = &mut table.current;
        assert!(table.saved.iter().any(|s| s.draft.id == saved.id));
        assert_eq!(table.used.len(), 2);
        let group = table.used.iter_mut().find(|r| r.ids.len() == 2).unwrap();
        group.draft.attrs.insert(key.into(), new.into());
        let ops = group.commands(&before, &before.sheets[0], &Default::default());
        assert_eq!(ops.len(), 2);
        assert_eq!(before, app.edit().snapshot());
        assert!(app.batch(ops));
        for (idx, link) in app.sheet().links.iter().enumerate() {
            let mut expected = before.sheets[0].links[idx].clone();
            if idx < 2 {
                expected.attrs.insert(key.into(), new.into());
            }
            assert_eq!(link, &expected);
        }
        assert_eq!(app.edit().doc().presets, before.presets);
        app.history(false);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn physical_definition_from_either_entry_has_no_vlan_fields_and_can_be_cancelled() {
    let (mut app, ctx, _) = wire_fixture();
    let before = app.edit().snapshot();
    for manager in [false, true] {
        if manager {
            app.switch_mode(&ctx, Mode::Logical);
            open_definitions(&mut app, &ctx);
            definition_tab(&mut app, &ctx, true);
        } else {
            define_from_picker(&mut app, &ctx, true);
        }
        assert!(
            matches!(&app.dialog, Some(Dialog::Networks(p)) if p.current.category == Category::Physical)
        );
        let labels = labels_in(&mut app, &ctx, |p| p.x > 330. && p.x < 1110.);
        for control in ["物理配線", "速度", "媒体", "接続規格"] {
            assert!(labels.iter().any(|s| s == control), "{labels:?}");
        }
        assert!(
            !labels
                .iter()
                .any(|s| matches!(s.as_str(), "用途" | "VLAN ID" | "サブネット"))
        );
        click_label(&mut app, &ctx, "キャンセル", |p| p.x > 330.);
        assert!(app.dialog.is_none());
        assert_eq!(app.lib.panel, Panel::Parts);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn physical_definition_suggests_a_name_and_reveals_the_result_only_on_registration() {
    let (mut app, ctx, _) = wire_fixture();
    let original = app.edit().snapshot();
    click_label(&mut app, &ctx, "物理配線", left_diagram);
    let modal = |p: Pos2| p.x > 300. && p.x < 1140. && p.y > 100.;
    for commit in [false, true] {
        assert!(!left_text(&mut app, &ctx).iter().any(|s| s == "線を引く"));
        open_definitions(&mut app, &ctx);
        label_position(&mut app, &ctx, "速度", modal);
        draw_ui(&mut app, &ctx, vec![eg::Event::Text("５０GbE".into())]);
        let medium = label_position(&mut app, &ctx, "媒体", modal);
        let y = label_position(&mut app, &ctx, "新規 1", modal).y;
        click(&mut app, &ctx, pos2(medium.x, y));
        draw_ui(&mut app, &ctx, vec![eg::Event::Text("DAC".into())]);
        label_position(&mut app, &ctx, "50GbE DAC", modal);
        assert_eq!(app.edit().snapshot(), original);
        click_label(
            &mut app,
            &ctx,
            if commit { "登録" } else { "キャンセル" },
            modal,
        );
        assert!(app.dialog.is_none());
        if !commit {
            assert_eq!(app.edit().snapshot(), original);
        }
    }
    assert!(!left_text(&mut app, &ctx).iter().any(|s| s == "線を引く"));
    click_label(&mut app, &ctx, "物理配線", left_diagram);
    wire_menu(&mut app, &ctx);
    label_position(&mut app, &ctx, "50GbE DAC", left_diagram);
    let p = app.edit().doc().presets.last().unwrap();
    assert_eq!(p.name, "50GbE DAC");
    assert_eq!(p.attrs["speed"], "50GbE");
    assert_eq!(p.attrs["medium"], "DAC");
    assert_eq!(app.tool, Tool::Select);
    escape(&mut app, &ctx);
    click_label(&mut app, &ctx, "物理配線", left_diagram);
    assert!(!left_text(&mut app, &ctx).iter().any(|s| s == "線を引く"));
    app.history(false);
    assert_eq!(app.edit().snapshot(), original);
}

#[test]
fn editing_a_physical_definition_tracks_the_speed_only_in_the_suggested_name() {
    for (name, expected) in [("", "25GbE DAC"), ("サーバー間", "サーバー間")] {
        let (mut app, ctx, _) = wire_fixture();
        open_definitions(&mut app, &ctx);
        let Some(Dialog::Networks(table)) = &mut app.dialog else {
            panic!()
        };
        let table = &mut table.current;
        let preset = &mut table.additions[0];
        preset.attrs.insert("speed".into(), "50GbE".into());
        preset.attrs.insert("medium".into(), "DAC".into());
        preset.name = name.into();
        let id = preset.id;
        let modal = |p: Pos2| p.x > 300. && p.x < 1140. && p.y > 100.;
        click_label(&mut app, &ctx, "登録", modal);
        let before = app.edit().snapshot();
        click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
        change_table_cell(&mut app, &ctx, "50GbE", "速度", "25GbE");
        apply_definition_edits(&mut app, &ctx);
        let p = app.edit().doc().preset(id).unwrap();
        assert_eq!(p.attrs["speed"], "25GbE");
        assert_eq!(p.name, expected);
        app.history(false);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn physical_definition_during_wiring_preserves_the_start_and_applies_the_new_line() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let (p, q) = wire_points(&app, &a, &b);
    let before = app.edit().snapshot();
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    click(&mut app, &ctx, p);
    assert_eq!(app.view.wire.as_ref(), Some(&a));
    open_definitions(&mut app, &ctx);
    let Some(Dialog::Networks(table)) = &mut app.dialog else {
        panic!("expected the physical definition dialog")
    };
    let table = &mut table.current;
    let preset = &mut table.additions[0];
    preset.name = "構内光回線".into();
    preset.attrs.insert("speed".into(), "50GbE".into());
    preset.attrs.insert("medium".into(), "光".into());
    let id = preset.id;
    click_label(&mut app, &ctx, "登録", |p| p.x > 330.);
    assert!(app.dialog.is_none());
    assert_eq!(app.lib.panel, Panel::Parts);
    assert_eq!(app.lib.style, Some(id));
    assert_eq!(app.view.wire.as_ref(), Some(&a));
    assert!(
        left_text(&mut app, &ctx)
            .iter()
            .any(|s| s.contains("構内光回線"))
    );
    click(&mut app, &ctx, q);
    let link = &app.sheet().links[0];
    assert_eq!(link.preset, Some(id));
    assert_eq!(link.relation, Relation::Physical);
    assert_eq!(link.end, b);
    app.cancel();
    app.history(false);
    assert_eq!(app.edit().doc().preset(id).unwrap().attrs["speed"], "50GbE");
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn network_table_opens_from_the_logical_palette_or_manager_and_cancels_without_side_effects() {
    let (mut app, ctx, _) = wire_fixture();
    let before = app.edit().snapshot();
    for mode in [Mode::Table, Mode::Rough, Mode::Physical, Mode::Logical] {
        app.switch_mode(&ctx, mode);
        for header in [true, false] {
            if header {
                open_network_table(&mut app, &ctx);
            } else if mode == Mode::Logical {
                define_from_picker(&mut app, &ctx, false);
            } else {
                continue;
            }
            for label in [
                "論理配線",
                "VLAN ID",
                "用途",
                "サブネット",
                "線の色",
                "線種",
                "実線",
                "線幅",
            ] {
                label_position(&mut app, &ctx, label, |p| {
                    p.x > 300. && p.x < 1130. && p.y > 130.
                });
            }
            click_label(&mut app, &ctx, "＋ 行を追加", |p| p.x > 300.);
            click_label(&mut app, &ctx, "キャンセル", |p| p.x > 300.);
            assert!(app.dialog.is_none());
            assert_eq!(app.lib.panel, Panel::Parts);
            assert_eq!(app.prefs.mode, mode);
            assert_eq!(app.edit().snapshot(), before);
        }
    }
}

fn definition_table(app: &App) -> &dialogs::network_table::Table {
    let Some(Dialog::Networks(rows)) = &app.dialog else {
        panic!("network editor should be open")
    };
    &rows.current
}
fn definition_table_mut(app: &mut App) -> &mut dialogs::network_table::Table {
    let Some(Dialog::Networks(rows)) = &mut app.dialog else {
        panic!()
    };
    &mut rows.current
}
fn network_rows(app: &App) -> &[Preset] {
    &definition_table(app).additions
}
fn apply_definition_edits(app: &mut App, ctx: &Context) {
    click_label(app, ctx, "変更を保存", |p| p.x > 300.);
    if matches!(&app.dialog,Some(Dialog::Networks(t)) if !t.review.is_empty()) {
        click_label(app, ctx, "変更を適用", |p| p.x > 300.);
    }
}
fn change_table_cell(app: &mut App, ctx: &Context, row: &str, column: &str, value: &str) {
    let dialog = |p: Pos2| p.x > 300. && p.x < 1140. && p.y > 110.;
    let Pos2 { x, y: label_y } = label_position(app, ctx, column, dialog);
    let y = label_position(app, ctx, row, |p| dialog(p) && p.y > label_y && p.x < 850.).y;
    click(app, ctx, pos2(x, y));
    draw_ui(
        app,
        ctx,
        vec![
            pressed(eg::Key::A, eg::Modifiers::COMMAND),
            eg::Event::Text(value.into()),
        ],
    );
}

#[test]
fn definition_table_updates_mixed_sources_with_a_scope_preview_and_one_undo() {
    for physical in [true, false] {
        let (mut app, ctx, [a, b, c, d]) = wire_fixture();
        let (category, relation, key, heading, old, updated, added) = if physical {
            (
                Category::Physical,
                Relation::Physical,
                "speed",
                "速度",
                "50GbE",
                "800GbE",
                "5GbE",
            )
        } else {
            app.switch_mode(&ctx, Mode::Logical);
            (
                Category::Network,
                Relation::Network,
                "vlan",
                "VLAN ID",
                "270",
                "271",
                "272",
            )
        };
        let saved = if physical {
            app.edit()
                .doc()
                .presets
                .iter()
                .find(|p| p.name == "1GbE")
                .unwrap()
                .clone()
        } else {
            let preset = Preset {
                id: Id::new_v4(),
                category,
                name: "基幹".into(),
                attrs: [("vlan".into(), "180".into())].into(),
                ..Default::default()
            };
            assert!(app.exec(Command::AddPreset {
                preset: preset.clone()
            }));
            preset
        };
        for (start, end) in [(a, b), (c, d)] {
            let mut link = Link::new(start, end);
            link.relation = relation;
            link.attrs.insert(key.into(), old.into());
            assert!(app.exec(Command::AddLink { link }));
        }
        app.add_sheet();
        for (x, referenced) in [(4, true), (8, false)] {
            let mut link = Link::new(
                Endpoint::Free { at: pt(x, 2) },
                Endpoint::Free { at: pt(x, 8) },
            );
            link.relation = relation;
            if referenced {
                link.preset = Some(saved.id)
            } else {
                link.attrs.insert(key.into(), old.into());
            }
            assert!(app.exec(Command::AddLink { link }));
        }
        app.sheet_step(-1);
        if !physical {
            app.switch_mode(&ctx, Mode::Logical);
        }
        let before = app.edit().snapshot();
        let dialog = |p: Pos2| p.x > 300.;
        open_definitions(&mut app, &ctx);
        assert_eq!(definition_table(&app).category, category);
        change_table_cell(&mut app, &ctx, "新規 1", heading, added);
        change_table_cell(&mut app, &ctx, "使用中 2件", heading, updated);
        let original = saved.attribute(key).unwrap();
        let new = if physical { "2.5GbE" } else { "181" };
        change_table_cell(&mut app, &ctx, original, heading, new);
        for back in [true, false] {
            click_label(&mut app, &ctx, "変更を保存", dialog);
            let review = labels_in(&mut app, &ctx, dialog).join(" ");
            for expected in [
                "Sheet1", "2件", "Sheet2", original, new, old, updated, added,
            ] {
                assert!(review.contains(expected), "{expected} missing in {review}");
            }
            assert_eq!(before, app.edit().snapshot());
            if back {
                click_label(&mut app, &ctx, "戻る", dialog);
                assert_eq!(network_rows(&app)[0].attrs[key], added);
            }
        }
        click_label(&mut app, &ctx, "変更を適用", dialog);
        assert!(app.dialog.is_none());
        let after = app.edit().snapshot();
        assert_eq!(after.presets.len(), before.presets.len() + 1);
        assert_eq!(after.presets.last().unwrap().attrs[key], added);
        assert_eq!(after.preset(saved.id).unwrap().attrs[key], new);
        for l in &after.sheets[0].links {
            assert_eq!(l.attrs[key], updated);
        }
        assert_eq!(after.sheets[1], before.sheets[1]);
        assert_eq!(
            after.attributes(Some(saved.id), &after.sheets[1].links[0].attrs)[key],
            new
        );
        app.history(false);
        assert_eq!(app.edit().snapshot(), before);
        app.history(true);
        assert_eq!(app.edit().snapshot(), after);
    }
}

#[test]
fn physical_manager_shows_local_cables_and_keeps_their_branch_configuration() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let mut link = Link::new(a, b);
    link.attrs.insert("speed".into(), "50GbE".into());
    // Match the actual breakout input, including its colour and width.
    link.style = render::stroke("#2563EB", 3);
    assert!(app.exec(Command::AddLink { link }));
    let cable = Breakout::new(pt(30, 20), Side::Bottom, 2, "50GbE", "25GbE").unwrap();
    assert!(app.exec(Command::AddBreakout { cable }));
    let before = app.edit().snapshot();
    click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
    click_label(&mut app, &ctx, "50GbE", |p| p.x > 300.);
    let t = definition_table(&app);
    assert_eq!(t.active, t.used[0].draft.id);
    assert_eq!(t.used[0].ids.len(), 2);
    change_table_cell(&mut app, &ctx, "使用中 2件", "媒体", "DAC");
    apply_definition_edits(&mut app, &ctx);
    let mut expected = before.sheets[0].breakouts[0].clone();
    expected.attrs.insert("medium".into(), "DAC".into());
    assert_eq!(app.sheet().breakouts[0], expected);
    assert_eq!(app.sheet().links[0].attrs["medium"], "DAC");
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn editing_an_existing_group_does_not_register_the_pending_wire() {
    let (mut app, ctx, [a, b, c, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let mut link = Link::new(a, b);
    link.relation = Relation::Network;
    link.attrs.insert("vlan".into(), "630".into());
    assert!(app.exec(Command::AddLink { link }));
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    type_network_input(&mut app, &ctx, "VLAN ID", "505");
    app.view.wire = Some(c.clone());
    let before = app.edit().snapshot();
    open_definitions(&mut app, &ctx);
    assert_eq!(network_rows(&app)[0].attrs["vlan"], "505");
    change_table_cell(&mut app, &ctx, "使用中 1件", "VLAN ID", "631");
    apply_definition_edits(&mut app, &ctx);
    assert!(app.dialog.is_none());
    assert_eq!(app.edit().doc().presets, before.presets);
    assert_eq!(app.sheet().links[0].attrs["vlan"], "631");
    assert_eq!(app.view.wire, Some(c));
    assert_eq!(app.lib.wire.fields["vlan"], "505");
}

#[test]
fn filtering_definitions_keeps_the_search_box_stationary_and_hides_inactive_row_actions() {
    let (mut app, ctx, _) = wire_fixture();
    click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
    let dialog = |p: Pos2| p.x > 300. && p.y > 90.;
    change_table_cell(&mut app, &ctx, "10GbE", "媒体", "DAC");
    let search = label_position(&mut app, &ctx, "速度・媒体を検索", dialog);
    click(&mut app, &ctx, search);
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("400GbE".into())]);
    let filtered = label_position(&mut app, &ctx, "400GbE", |p| p.x > 850. && p.y > 90.);
    assert!(
        (search.y - filtered.y).abs() < 3.,
        "{search:?} {filtered:?}"
    );
    let labels = labels_in(&mut app, &ctx, dialog);
    assert!(
        !labels.iter().any(|s| s == "削除" || s == "別名で登録"),
        "{labels:?}"
    );
    change_table_cell(&mut app, &ctx, "400GbE", "媒体", "光");
    apply_definition_edits(&mut app, &ctx);
    for (name, medium) in [("10GbE DAC", "DAC"), ("400GbE 光", "光")] {
        let p = app
            .edit()
            .doc()
            .presets
            .iter()
            .find(|p| p.name == name)
            .unwrap();
        assert_eq!(p.attrs["medium"], medium);
    }
}

#[test]
fn line_style_overrides_of_a_registered_network_remain_editable_in_the_table() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    let preset = Preset {
        id: Id::new_v4(),
        category: Category::Network,
        name: "監視".into(),
        attrs: [("vlan".into(), "156".into())].into(),
        ..Default::default()
    };
    assert!(app.exec(Command::AddPreset {
        preset: preset.clone()
    }));
    for (from, to, style) in [(a, b, Some(true)), (c, d, Some(false))] {
        let mut link = Link::new(from, to);
        link.relation = Relation::Network;
        link.preset = Some(preset.id);
        link.style.dashed = style;
        assert!(app.exec(Command::AddLink { link }));
    }
    app.switch_mode(&ctx, Mode::Logical);
    open_definitions(&mut app, &ctx);
    let t = definition_table(&app);
    assert_eq!(t.used.len(), 1);
    assert_eq!(t.used[0].ids, vec![app.sheet().links[0].id]);
    change_table_cell(&mut app, &ctx, "使用中 1件", "用途", "検証");
    apply_definition_edits(&mut app, &ctx);
    assert_eq!(app.sheet().links[0].attrs["network"], "検証");
    assert!(app.sheet().links[1].attrs.is_empty());
    assert_eq!(app.edit().doc().preset(preset.id).unwrap(), &preset);
}

#[test]
fn local_values_are_compared_to_the_updated_definition_in_the_same_save() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    let p = Preset {
        id: Id::new_v4(),
        category: Category::Network,
        name: "管理".into(),
        attrs: [("vlan".into(), "100".into())].into(),
        ..Default::default()
    };
    assert!(app.exec(Command::AddPreset { preset: p.clone() }));
    for (from, to, custom) in [(a, b, true), (c, d, false)] {
        let mut line = Link::new(from, to);
        line.relation = Relation::Network;
        line.preset = Some(p.id);
        if custom {
            line.attrs.insert("vlan".into(), "200".into());
        }
        assert!(app.exec(Command::AddLink { link: line }));
    }
    app.switch_mode(&ctx, Mode::Logical);
    let before = app.edit().snapshot();
    open_definitions(&mut app, &ctx);
    change_table_cell(&mut app, &ctx, "登録済み", "VLAN ID", "300");
    change_table_cell(&mut app, &ctx, "使用中 1件", "VLAN ID", "100");
    apply_definition_edits(&mut app, &ctx);
    for (link, expected) in app.sheet().links.iter().zip(["100", "300"]) {
        assert_eq!(
            app.edit().doc().attributes(link.preset, &link.attrs)["vlan"],
            expected
        );
    }
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

fn edit_used_pattern(app: &mut App, ctx: &Context, label: &str) {
    let heading = label_position(app, ctx, "線種", |p| p.x > 300.);
    let count = definition_table(app)
        .used
        .iter()
        .find(|u| u.draft.id == definition_table(app).active)
        .unwrap()
        .ids
        .len();
    let row = label_position(app, ctx, &format!("使用中 {count}件"), |p| p.x > 300.);
    click(app, ctx, pos2(heading.x, row.y));
    click_label(app, ctx, label, |p| p.x > 410.);
}

#[test]
fn network_table_styles_are_independent_and_registration_is_one_undo() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    choose_wire(&mut app, &ctx, "10GbE");
    let (start, _) = wire_points(&app, &a, &b);
    click(&mut app, &ctx, start);
    let speed = app.active_wiring().unwrap().id;
    let before = app.edit().snapshot();
    // The common manager remains available during physical wiring.
    open_network_table(&mut app, &ctx);
    let modal = |p: Pos2| p.x > 300. && p.x < 1130. && p.y > 120.;
    label_position(&mut app, &ctx, "VLAN ID", modal);
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("１００".into())]);
    assert_eq!(network_rows(&app)[0].attrs["vlan"], "100");
    let dash = label_position(&mut app, &ctx, "実線", modal);
    let purpose = label_position(&mut app, &ctx, "用途", modal);
    let subnet = label_position(&mut app, &ctx, "サブネット", modal);
    let color = label_position(&mut app, &ctx, "線の色", modal);
    for (x, text) in [(purpose.x, "管理"), (subnet.x, "10.0.0.0/24")] {
        click(&mut app, &ctx, pos2(x, dash.y));
        draw_ui(&mut app, &ctx, vec![eg::Event::Text(text.into())]);
    }
    click(&mut app, &ctx, dash);
    click_label(&mut app, &ctx, "破線", |p| p.x > 410.);
    click(&mut app, &ctx, pos2(color.x, dash.y));
    for _ in 0..6 {
        draw_ui(&mut app, &ctx, vec![]);
    }
    let out = draw_ui(&mut app, &ctx, vec![]);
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
        .expect("color palette");
    click(&mut app, &ctx, red);
    click_label(&mut app, &ctx, "＋ 行を追加", modal);
    label_position(&mut app, &ctx, "新規 2", modal);
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("200".into())]);
    assert_eq!(network_rows(&app)[1].attrs["vlan"], "200");
    let heading = label_position(&mut app, &ctx, "線種", modal);
    click_label(&mut app, &ctx, "実線", |p| {
        modal(p) && p.y > heading.y + 48.
    });
    click_label(&mut app, &ctx, "太線", |p| p.x > 410.);
    assert_eq!(app.edit().snapshot(), before);
    click_label(&mut app, &ctx, "2件を登録", modal);
    assert!(app.dialog.is_none());
    assert_eq!(app.view.wire, Some(a.clone()));
    assert_eq!(app.active_wiring().unwrap().id, speed);
    assert_eq!(app.prefs.mode, Mode::Physical);
    let after = app.edit().snapshot();
    assert_eq!(after.sheets, before.sheets);
    assert_eq!(after.presets.len(), before.presets.len() + 2);
    let one = &after.presets[before.presets.len()];
    let two = after.presets.last().unwrap();
    assert_eq!(one.category, Category::Network);
    assert_eq!(one.network_name(), Some("管理"));
    assert_eq!(one.attrs["subnet"], "10.0.0.0/24");
    assert_eq!(one.attrs["vlan"], "100");
    assert_eq!(one.style.stroke.as_deref(), Some("#CC3737"));
    assert_ne!(two.style.stroke, one.style.stroke);
    assert_eq!((one.style.width, one.style.dashed), (Some(2), Some(true)));
    assert_eq!(two.name, "VLAN 200");
    assert!(two.network_name().is_none() && !two.attrs.contains_key("subnet"));
    assert_eq!((two.style.width, two.style.dashed), (Some(4), Some(false)));
    app.cancel();
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
    app.history(true);
    assert_eq!(app.edit().snapshot(), after);
    app.switch_mode(&ctx, Mode::Logical);
    for (name, preset, from, to) in [("管理", one, a, b), ("VLAN 200", two, c, d)] {
        choose_wire(&mut app, &ctx, name);
        let (p, q) = wire_points(&app, &from, &to);
        drag_between(&mut app, &ctx, p, q);
        let link = app.sheet().links.last().unwrap();
        assert_eq!(link.preset, Some(preset.id));
        assert_eq!(link.display_style(app.edit().doc()), preset.preview_style());
    }
}

#[test]
fn network_table_keeps_unconfirmed_japanese_out_of_the_draft() {
    use eg::{Event, ImeEvent::*};
    let (mut app, ctx, _) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let before = app.edit().snapshot();
    open_network_table(&mut app, &ctx);
    let modal = |p: Pos2| p.x > 300. && p.x < 1130. && p.y > 120.;
    let purpose = label_position(&mut app, &ctx, "用途", modal);
    let line = label_position(&mut app, &ctx, "実線", modal);
    click(&mut app, &ctx, pos2(purpose.x, line.y));
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::Ime(Enabled),
            Event::Ime(Preedit("ひょうじゅん".into())),
        ],
    );
    assert!(network_rows(&app)[0].name.is_empty());
    assert_eq!(app.edit().snapshot(), before);
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Enter, Default::default())],
    );
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::Ime(Preedit(String::new())),
            Event::Ime(Commit("標準".into())),
            Event::Ime(Disabled),
        ],
    );
    assert_eq!(network_rows(&app)[0].name, "標準");
    click_label(&mut app, &ctx, "登録", modal);
    assert!(app.dialog.is_none());
    let preset = app.edit().doc().presets.last().unwrap();
    assert_eq!(preset.network_name(), Some("標準"));
    assert!(!preset.attrs.contains_key("vlan"));
    let preset_id = preset.id;
    open_network_table(&mut app, &ctx);
    click_label(&mut app, &ctx, "標準", modal);
    assert_eq!(definition_table(&app).active, preset_id);
    label_position(&mut app, &ctx, "標準", modal);
}

#[test]
fn cancelling_japanese_conversion_keeps_all_network_rows_until_a_second_escape() {
    use eg::{Event, ImeEvent::*};
    let (mut app, ctx, _) = wire_fixture();
    open_network_table(&mut app, &ctx);
    let modal = |p: Pos2| p.x > 300. && p.x < 1130. && p.y > 120.;
    label_position(&mut app, &ctx, "VLAN ID", modal);
    draw_ui(&mut app, &ctx, vec![Event::Text("110".into())]);
    click_label(&mut app, &ctx, "＋ 行を追加", modal);
    label_position(&mut app, &ctx, "新規 2", modal);
    draw_ui(&mut app, &ctx, vec![Event::Text("120".into())]);
    let t = label_position(&mut app, &ctx, "用途", modal);
    let line = label_position(&mut app, &ctx, "実線", |p| modal(p) && p.y > t.y + 48.);
    click(&mut app, &ctx, pos2(t.x, line.y));
    draw_ui(
        &mut app,
        &ctx,
        vec![Event::Ime(Enabled), Event::Ime(Preedit("かんり".into()))],
    );
    assert!(properties::forms::composing(&ctx));
    escape(&mut app, &ctx);
    draw_ui(
        &mut app,
        &ctx,
        vec![Event::Ime(Preedit(String::new())), Event::Ime(Disabled)],
    );
    let rows = network_rows(&app);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].attrs["vlan"], "110");
    assert_eq!(rows[1].attrs["vlan"], "120");
    assert!(rows[1].name.is_empty());
    escape(&mut app, &ctx);
    assert!(app.dialog.is_none());
}

#[test]
fn invalid_or_duplicate_network_rows_block_the_entire_registration() {
    let (mut app, ctx, _) = wire_fixture();
    let before = app.edit().snapshot();
    let dialog = |p: Pos2| p.x > 300. && p.x < 1130. && p.y > 120.;
    open_network_table(&mut app, &ctx);
    label_position(&mut app, &ctx, "VLAN ID", dialog);
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("44".into())]);
    click_label(&mut app, &ctx, "＋ 行を追加", dialog);
    for invalid in ["0", "4095", "44", "1-3", "12,13"] {
        let Some(Dialog::Networks(rows)) = &mut app.dialog else {
            panic!()
        };
        rows.current.additions[1]
            .attrs
            .insert("vlan".into(), invalid.into());
        click_label(&mut app, &ctx, "2件を登録", dialog);
        assert_eq!(network_rows(&app).len(), 2);
        assert_eq!(app.edit().snapshot(), before);
    }
    // Removing the bad row preserves the first ID and enables registration.
    let y = label_position(&mut app, &ctx, "線種", dialog).y;
    click_label(&mut app, &ctx, "×", |p| dialog(p) && p.y > y + 48.);
    assert_eq!(network_rows(&app).len(), 1);
    assert_eq!(network_rows(&app)[0].attrs["vlan"], "44");
    click_label(&mut app, &ctx, "登録", dialog);
    let saved = app.edit().snapshot();
    assert_eq!(saved.presets.len(), before.presets.len() + 1);
    open_network_table(&mut app, &ctx);
    label_position(&mut app, &ctx, "VLAN ID", dialog);
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("0044".into())]);
    click_label(&mut app, &ctx, "登録", dialog);
    assert_eq!(app.edit().snapshot(), saved);
    assert!(app.dialog.is_some());
    escape(&mut app, &ctx);
    assert!(app.dialog.is_none());
}

#[test]
fn shortening_port_names_allows_a_chassis_to_shrink_from_an_edge_or_corner() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.switch_mode(&ctx, Mode::Physical);
    let part = app
        .catalog
        .generic()
        .iter()
        .find(|p| p.name() == "モジュール式スイッチ")
        .unwrap()
        .id();
    app.place_part(part, pt(5, 4), None);
    let s = app.sheet().shapes.last().unwrap().clone();
    assert!(s.container && app.catalog.offers_ports(&s));
    assert!(app.exec(Command::AddPorts {
        shape: s.id,
        side: Side::Top,
        prefix: "TenGigabitEthernet1/0/".into(),
        start: "1".into(),
        count: 1
    }));
    let mut ports = app.sheet().shape(s.id).unwrap().ports.clone();
    ports[0].name = "Te1".into();
    assert!(app.exec(Command::SetPorts {
        shape: s.id,
        ports,
        confirm: false
    }));
    let before = app.edit().snapshot();
    let old = before.sheets[0].shape(s.id).unwrap();
    let b = old.bounds;
    // Stop the corner short of the heading: crossing it would flip the chassis.
    for (x, height) in [(b.x + b.w / 2, 6), (b.right(), b.h - 1)] {
        app.objects(vec![s.id], None);
        draw_ui(&mut app, &ctx, vec![]);
        let m = app.view.map.unwrap();
        drag_between(
            &mut app,
            &ctx,
            m.point(pt(x, b.bottom())),
            m.point(pt(x, b.y + height)),
        );
        let new = app.sheet().shape(s.id).unwrap();
        assert_eq!(new.bounds, rect(b.x, b.y, b.w, height));
        assert_eq!(new.heading_bottom, old.heading_bottom);
        assert_eq!(new.ports, old.ports);
        assert!(new.depths[0] < old.depths[0]);
        app.history(false);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn a_legend_stops_at_its_minimum_without_moving_the_opposite_corner() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    let mut s = Shape::new(Kind::Legend, "凡例", rect(5, 5, 1, 1));
    s.entries = vec![Entry {
        description: "VLAN 110  管理".into(),
        ..Default::default()
    }];
    assert!(app.exec(Command::AddShape { shape: s.clone() }));
    app.objects(vec![s.id], None);
    let before = app.edit().snapshot();
    let bounds = app.sheet().shape(s.id).unwrap().bounds;
    draw_ui(&mut app, &ctx, vec![]);
    let m = app.view.map.unwrap();
    let corner = m.point(bounds.origin());
    let inside = m.point(pt(bounds.x + 2, bounds.y + 1));
    drag_between(&mut app, &ctx, corner, inside);
    assert_eq!(app.edit().snapshot(), before);
    let outside = m.point(pt(bounds.x - 2, bounds.y - 1));
    drag_between(&mut app, &ctx, corner, outside);
    let larger = app.sheet().shape(s.id).unwrap().bounds;
    assert!(larger.w > bounds.w && larger.h > bounds.h);
    assert_eq!(larger.end(), bounds.end());
    drag_between(&mut app, &ctx, outside, inside);
    assert_eq!(app.sheet().shape(s.id).unwrap().bounds, bounds);
}

#[test]
fn resizing_a_host_from_the_top_left_keeps_its_contents_and_wire_in_place() {
    let (mut app, ctx, [_, b, ..]) = wire_fixture();
    let mut parent = Shape::new(Kind::Device, "ホスト", rect(20, 4, 16, 11));
    parent.container = true;
    let mut nic = Shape::new(Kind::Device, "NIC", rect(24, 9, 6, 3));
    nic.parent = Some(parent.id);
    let edge = nic.anchor_at(pt(26, 12));
    let link = Link::new(edge.clone(), b);
    let id = parent.id;
    assert!(app.batch(vec![
        Command::AddShape { shape: parent },
        Command::AddShape { shape: nic.clone() },
        Command::AddLink { link }
    ]));
    let old = app.edit().snapshot();
    let child = app.sheet().shape(nic.id).unwrap().clone();
    let point = app.sheet().resolve(&edge).unwrap();
    for to in [pt(18, 2), pt(28, 11)] {
        app.objects(vec![id], None);
        draw_ui(&mut app, &ctx, vec![]);
        let m = app.view.map.unwrap();
        let corner = m.point(pt(20, 4));
        drag_between(&mut app, &ctx, corner, m.point(to));
        let host = app.sheet().shape(id).unwrap();
        assert_ne!(host.bounds, old.sheets[0].shape(id).unwrap().bounds);
        assert_eq!(host.bounds.end(), pt(36, 15));
        assert!(host.content_area().covers(child.bounds.origin()));
        assert_eq!(app.sheet().shape(nic.id).unwrap(), &child);
        assert_eq!(app.sheet().links.len(), 1);
        assert_eq!(app.sheet().resolve(&edge).unwrap(), point);
        app.history(false);
        assert_eq!(app.edit().snapshot(), old);
    }
}

#[test]
fn logical_palette_registers_a_draft_without_losing_the_first_end_or_changing_existing_lines() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let doc = app.edit().snapshot();
    open_definitions(&mut app, &ctx);
    assert_eq!(network_rows(&app)[0].category, Category::Network);
    click_label(&mut app, &ctx, "キャンセル", |p| p.x > 350.);
    assert_eq!(app.tool, Tool::Select);
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    type_network_input(&mut app, &ctx, "VLAN ID", "791");
    choose_line_color(&mut app, &ctx, "#7741BD");
    click_label(&mut app, &ctx, "実線", left_diagram);
    let (from, to) = wire_points(&app, &a, &b);
    click(&mut app, &ctx, from);
    for ok in [false, true] {
        open_definitions(&mut app, &ctx);
        let p = &network_rows(&app)[0];
        assert_eq!(p.attrs["vlan"], "791");
        assert_eq!(p.style.stroke.as_deref(), Some("#7741BD"));
        assert_eq!(p.style.dashed, Some(false));
        assert_eq!(app.edit().snapshot(), doc);
        click_label(
            &mut app,
            &ctx,
            if ok { "登録" } else { "キャンセル" },
            |p| p.x > 350.,
        );
        assert_eq!(app.view.wire, Some(a.clone()));
    }
    let id = app.active_wiring().unwrap().id;
    assert_eq!(app.edit().doc().presets.len(), doc.presets.len() + 1);
    assert_eq!(app.edit().doc().sheets, doc.sheets);
    draw_ui(&mut app, &ctx, vec![]);
    draw_ui(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, to);
    let l = app.sheet().links.last().unwrap();
    assert_eq!(l.preset, Some(id));
    assert_eq!(l.display_style(app.edit().doc()).dashed, Some(false));
    assert_eq!(l.style.dashed, None);
    assert_eq!(l.end, b);
}

#[test]
fn logical_wires_start_solid_and_quick_styles_match_the_preview_and_the_wire() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    for (label, dashed, width) in [
        (None, false, 2),
        (Some("太線"), false, 4),
        (Some("破線"), true, 2),
        (Some("太線"), false, 4),
        (Some("実線"), false, 2),
    ] {
        if !app.tab_wire_active() {
            click_label(&mut app, &ctx, "線を引く", left_diagram);
        }
        if let Some(label) = label {
            click_label(&mut app, &ctx, label, left_diagram);
        }
        let preview = app.lib.wire.preview(None, false);
        assert_eq!(
            (preview.dashed, preview.width),
            (Some(dashed), Some(width)),
            "{label:?}"
        );
        let (from, to) = wire_points(&app, &a, &b);
        click(&mut app, &ctx, from);
        click(&mut app, &ctx, to);
        let link = app.sheet().links.last().unwrap();
        let style = link.display_style(app.edit().doc());
        assert_eq!((style.dashed, style.width), (preview.dashed, preview.width));
        assert_eq!(link.relation, Relation::Network);
        assert!(!link.is_trunk());
    }
    assert_eq!(app.sheet().links.len(), 5);
}

#[test]
fn logical_palette_pattern_alone_repeats_and_survives_lan_preview_and_placement() {
    let (mut app, ctx, [a, b, c, d]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    click_label(&mut app, &ctx, "実線", left_diagram);
    for (start, end) in [(a, b), (c, d)] {
        let (from, to) = wire_points(&app, &start, &end);
        click(&mut app, &ctx, from);
        click(&mut app, &ctx, to);
        assert_eq!(app.sheet().links.last().unwrap().style.dashed, Some(false));
        assert!(app.tab_wire_active());
    }
    click_label(&mut app, &ctx, "破線", left_diagram);
    click_label(&mut app, &ctx, "LANを描く", left_diagram);
    let preview = app.lib.wire.preview(app.wire_definition(), true);
    assert_eq!(preview.dashed, Some(true));
    let at = app.view.map.unwrap().point(pt(2, 20));
    click(&mut app, &ctx, at);
    let lan = app.sheet().shapes.last().unwrap();
    assert_eq!(lan.kind, Kind::Segment);
    assert_eq!(lan.display_style(app.edit().doc()).dashed, Some(true));
    assert_eq!(lan.display_style(app.edit().doc()).width, preview.width);
}

#[test]
fn logical_palette_and_manager_leave_no_unrelated_format_tabs_or_presets() {
    let (mut app, ctx, _) = wire_fixture();
    assert!(
        app.edit()
            .doc()
            .presets
            .iter()
            .all(|p| p.category == Category::Physical)
    );
    for mode in [Mode::Rough, Mode::Logical, Mode::Physical] {
        app.switch_mode(&ctx, mode);
        open_definitions(&mut app, &ctx);
        let labels = labels_in(&mut app, &ctx, |p| p.x > 300. && p.y > 95.);
        assert!(labels.iter().any(|s| s == "論理配線"));
        assert!(labels.iter().any(|s| s == "物理配線"));
        assert!(!labels.iter().any(|s| s == "書式" || s == "選択から登録"));
        assert_ne!(definition_table(&app).category, Category::Format);
        definition_tab(&mut app, &ctx, false);
        let labels = labels_in(&mut app, &ctx, |p| p.x > 400. && p.x < 999.);
        assert!(!labels.iter().any(|s| matches!(
            s.as_str(),
            "共通書式" | "物理NW" | "定義名" | "文字の詳細" | "塗り"
        )));
        click_label(&mut app, &ctx, "キャンセル", |p| p.x > 350.);
    }
}

#[test]
fn editing_allowed_vlans_while_labels_are_hidden_preserves_the_trunk_display_choices() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let mut p = net_fixture::network("業務系");
    p.attrs.insert("vlan".into(), "100".into());
    let mut q = net_fixture::network("管理系");
    q.attrs.insert("vlan".into(), "200".into());
    let mut wire = Link::new(a, b);
    wire.trunk = vec![p.id];
    wire.show_trunk_vlans = true;
    wire.hide_summary = true;
    let (id, next) = (wire.id, q.id);
    assert!(app.batch(vec![
        Command::AddPreset { preset: p },
        Command::AddPreset { preset: q },
        Command::AddLink { link: wire },
        Command::SetLinkLabels { visible: false },
    ]));
    app.objects(vec![id], None);
    let doc = app.edit().snapshot();
    let other = library::preset_caption(&doc, doc.preset(next).unwrap());
    click_label(&mut app, &ctx, "詳細…", |p| p.x > 1100.);
    assert!(
        !labels_in(&mut app, &ctx, |_| true)
            .iter()
            .any(|v| v == "図に許可 VLAN を表示")
    );
    click_label(&mut app, &ctx, "選択をすべて解除", |_| true);
    click_label(&mut app, &ctx, &other, |p| p.x > 260.);
    click_label(&mut app, &ctx, "適用", |_| true);
    let link = app.sheet().link(id).unwrap();
    assert_eq!(link.trunk, [next]);
    assert!(link.show_trunk_vlans && link.hide_summary);
    assert!(app.sheet().hide_link_labels);
}

#[test]
fn a_trunk_shows_only_configured_networks_and_returns_to_single_vlan_when_cleared() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let mut p = net_fixture::network("管理系");
    p.attrs.insert("vlan".into(), "210".into());
    let mut l = Link::new(a, b);
    l.relation = Relation::Network;
    l.trunk = vec![p.id];
    l.attrs.insert("vlan".into(), "101".into());
    let id = l.id;
    assert!(app.batch(vec![
        Command::AddPreset { preset: p },
        Command::AddLink { link: l }
    ]));
    app.objects(vec![id], None);
    let right = |p: Pos2| p.x > 1100.;
    let before = app.edit().snapshot();
    label_position(&mut app, &ctx, "詳細…", right);
    assert!(
        !labels_in(&mut app, &ctx, right)
            .iter()
            .any(|t| matches!(t.as_str(), "VLAN ID" | "用途"))
    );
    assert!(!left_text(&mut app, &ctx).iter().any(|v| v == "VLAN 101"));
    assert_eq!(
        render::link_label(app.edit().doc(), app.sheet().link(id).unwrap()),
        "トランク"
    );
    click_label(&mut app, &ctx, "詳細…", right);
    click_label(&mut app, &ctx, "図に許可 VLAN を表示", |_| true);
    click_label(&mut app, &ctx, "適用", |_| true);
    assert_eq!(
        render::link_label(app.edit().doc(), app.sheet().link(id).unwrap()),
        "トランク VLAN 210"
    );
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
    click_label(&mut app, &ctx, "トランク", right);
    label_position(&mut app, &ctx, "VLAN ID", right);
    assert_eq!(
        render::link_label(app.edit().doc(), app.sheet().link(id).unwrap()),
        "VLAN 101"
    );
}

#[test]
fn vrf_adds_an_svi_in_one_click_and_exposes_just_address_and_membership() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.switch_mode(&ctx, Mode::Logical);
    let catalog = app.catalog.all.clone();
    let part = |name| {
        catalog
            .parts
            .iter()
            .find(|p| p.name() == name)
            .unwrap()
            .id()
    };
    let right = |p: Pos2| p.x > 1080.;
    app.place_part(part("L3 スイッチ"), pt(2, 2), None);
    let host = app.single().unwrap();
    app.place_part(part("VRF"), pt(0, 0), Some(host));
    let vrf = app.single().unwrap();
    click_label(&mut app, &ctx, "SVI を追加", right);
    let svi = app.single().unwrap();
    assert_eq!(app.sheet().shape(svi).unwrap().parent, Some(vrf));
    let labels = labels_in(&mut app, &ctx, right);
    for hidden in ["部品を追加", "ポートを追加", "機器の詳細", "LUN"] {
        assert!(!labels.iter().any(|s| s == hidden));
    }
    for (key, value) in [("VLAN ID", "220"), ("IP", ".254")] {
        let p = label_position(&mut app, &ctx, key, right);
        click(&mut app, &ctx, p + vec2(82., 0.));
        draw_ui(
            &mut app,
            &ctx,
            vec![
                eg::Event::Text(value.into()),
                pressed(eg::Key::Enter, Default::default()),
            ],
        );
    }
    assert_eq!(
        app.sheet().shape(svi).unwrap().central_label(None),
        "SVI 220\n.254"
    );
    click_label(&mut app, &ctx, "VRF 1", right);
    click_label(&mut app, &ctx, "なし（機器直下）", right);
    assert_eq!(app.sheet().shape(svi).unwrap().parent, Some(host));
    assert_eq!(app.sheet().shape(svi).unwrap().attrs["ip"], ".254");
    app.history(false);
    assert_eq!(app.sheet().shape(svi).unwrap().parent, Some(vrf));
}

#[test]
fn a_trunk_can_be_drawn_without_any_definitions_and_toggled_without_losing_the_original() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let mut link = Link::new(a, b);
    link.attrs.insert("vlan".into(), "150".into());
    link.style = Style {
        stroke: Some("#007754".into()),
        width: Some(2),
        dashed: Some(true),
        ..Style::default()
    };
    link.relation = Relation::Network;
    let id = link.id;
    assert!(app.exec(Command::AddLink { link }));
    app.objects(vec![id], None);
    let before = app.edit().snapshot();
    let right = |p: Pos2| p.x > 1090.;
    click_label(&mut app, &ctx, "トランク", right);
    assert!(app.dialog.is_none());
    let wire = app.sheet().link(id).unwrap();
    assert!(
        wire.trunk.is_empty()
            && app
                .edit()
                .doc()
                .presets
                .iter()
                .all(|p| p.category != Category::Network)
    );
    let style = wire.display_style(app.edit().doc());
    assert!(style.width.unwrap() >= 4 && style.dashed != Some(true));
    assert_eq!(style.stroke.as_deref(), Some("#007754"));
    assert_eq!(render::link_label(app.edit().doc(), wire), "トランク");
    assert!(!render::link_description(app.edit().doc(), wire).contains("150"));
    let saved = storage::decode(&storage::encode(app.edit().doc()).unwrap()).unwrap();
    assert_eq!(
        render::link_label(&saved, saved.sheets[0].link(id).unwrap()),
        "トランク"
    );
    click_label(&mut app, &ctx, "トランク", right);
    assert_eq!(app.edit().snapshot(), before);
    app.history(false);
    assert_eq!(app.edit().snapshot(), std::sync::Arc::new(saved));
}

#[test]
fn trunk_frame_with_a_five_cell_gap_keeps_each_line_clickable() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.switch_mode(&ctx, Mode::Logical);
    let mut a = Link::new(Endpoint::free(5, 4), Endpoint::free(5, 13));
    let mut b = Link::new(Endpoint::free(10, 4), Endpoint::free(10, 13));
    for (l, vlan) in [(&mut a, "100"), (&mut b, "200")] {
        l.relation = Relation::Network;
        l.attrs.insert("vlan".into(), vlan.into());
        assert!(app.exec(Command::AddLink { link: l.clone() }));
    }
    let before = app.edit().snapshot();
    app.objects(vec![a.id, b.id], None);
    let right = |p: Pos2| p.x > 1090.;
    click_label(&mut app, &ctx, "トランク枠を追加", right);
    let group = app.single().unwrap();
    let frame = app.sheet().shape(group).unwrap();
    assert!(frame.members.is_empty());
    assert_eq!(frame.bounds, rect(4, 7, 7, 2));
    assert_eq!(frame.kind, Kind::Trunk);
    let center = app.sheet().shape(group).unwrap().bounds.center().y;
    for (id, x) in [(a.id, 5), (b.id, 10)] {
        draw_ui(&mut app, &ctx, vec![]);
        let at = app.view.map.unwrap().point(pt(x, center));
        click(&mut app, &ctx, at);
        assert_eq!(app.single(), Some(id));
        label_position(&mut app, &ctx, "VLAN ID", right);
        let edge = app.view.map.unwrap().point(pt(4, center));
        click(&mut app, &ctx, edge);
        assert_eq!(app.single(), Some(group));
    }
    assert!(app.exec(Command::Delete {
        ids: vec![group],
        confirm: false
    }));
    assert_eq!(app.sheet().links, before.sheets[0].links);
    assert!(app.sheet().shapes.is_empty());
}

#[test]
fn short_horizontal_wires_and_crossings_can_be_framed_and_resized() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.switch_mode(&ctx, Mode::Logical);
    let mut selected = vec![];
    for y in [5, 10, 17] {
        let mut l = Link::new(Endpoint::free(3, y), Endpoint::free(6, y));
        l.relation = Relation::Network;
        selected.push(l.id);
        assert!(app.exec(Command::AddLink { link: l }));
    }
    let crossing = Link::new(Endpoint::free(4, 2), Endpoint::free(4, 20));
    assert!(app.exec(Command::AddLink { link: crossing }));
    let original = app.sheet().links.clone();
    app.objects(selected, None);
    click_label(&mut app, &ctx, "トランク枠を追加", |p| p.x > 1050.);
    let frame = app.single().unwrap();
    let r = app.sheet().shape(frame).unwrap().bounds;
    assert_eq!(r, rect(3, 4, 2, 14));
    draw_ui(&mut app, &ctx, vec![]);
    let m = app.view.map.unwrap();
    let end = r.end();
    let to = m.point(end.shifted(pt(2, 1)));
    wire_button(&mut app, &ctx, m.point(end), true);
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(to)]);
    wire_button(&mut app, &ctx, to, false);
    assert_eq!(app.sheet().shape(frame).unwrap().bounds, rect(3, 4, 4, 15));
    assert_eq!(app.sheet().links, original);
    app.history(false);
    assert_eq!(app.sheet().shape(frame).unwrap().bounds, r);
}

#[test]
fn trunk_frames_can_be_drawn_directly_or_after_selecting_nonparallel_links() {
    let temp = tempdir().unwrap();
    let (mut app, ctx) = isolated(temp.path());
    app.switch_mode(&ctx, Mode::Logical);
    let mut a = Link::new(Endpoint::free(4, 3), Endpoint::free(4, 8));
    let mut b = Link::new(Endpoint::free(10, 6), Endpoint::free(17, 6));
    a.relation = Relation::Network;
    b.relation = Relation::Network;
    let ids = vec![a.id, b.id];
    assert!(app.batch(vec![
        Command::AddLink { link: a },
        Command::AddLink { link: b }
    ]));
    app.objects(ids, None);
    click_label(&mut app, &ctx, "トランク枠を追加", |p| p.x > 1050.);
    assert_eq!(app.tool, Tool::Draw(Kind::Trunk));
    app.cancel();
    assert!(app.sheet().shapes.is_empty());
    app.lib.query = "トランク枠".into();
    click_label(&mut app, &ctx, "トランク枠", |p| p.x < 300.);
    let m = app.view.map.unwrap();
    let to = m.point(pt(7, 7));
    wire_button(&mut app, &ctx, m.point(pt(2, 5)), true);
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(to)]);
    wire_button(&mut app, &ctx, to, false);
    let shape = app.sheet().shape(app.single().unwrap()).unwrap();
    assert_eq!(shape.kind, Kind::Trunk);
    assert_eq!(shape.bounds, rect(2, 5, 5, 2));
    assert!(shape.members.is_empty());
    assert_eq!(app.tool, Tool::Select);
}

#[test]
fn shift_select_and_drag_a_frame_without_moving_either_wire_or_device() {
    let tmp = tempdir().unwrap();
    let (mut app, ctx) = isolated(tmp.path());
    app.switch_mode(&ctx, Mode::Logical);
    let a = Shape::new(Kind::Device, "SW-A", rect(2, 2, 14, 4));
    let b = Shape::new(Kind::Device, "SW-B", rect(2, 15, 14, 4));
    let mut cmds = vec![
        Command::AddShape { shape: a.clone() },
        Command::AddShape { shape: b.clone() },
    ];
    let mut ids = vec![];
    for (x, vlan) in [(6, "100"), (11, "200")] {
        let mut link = Link::new(a.anchor_at(pt(x, 6)), b.anchor_at(pt(x, 15)));
        link.relation = Relation::Network;
        link.attrs.insert("vlan".into(), vlan.into());
        ids.push(link.id);
        cmds.push(Command::AddLink { link });
    }
    assert!(app.batch(cmds));
    draw_ui(&mut app, &ctx, vec![]);
    let map = app.view.map.unwrap();
    click(&mut app, &ctx, map.point(pt(6, 8)));
    assert_eq!(app.single(), Some(ids[0]));
    draw_ui(&mut app, &ctx, vec![]);
    let pos = app.view.map.unwrap().point(pt(11, 8));
    for pressed in [true, false] {
        draw_ui(
            &mut app,
            &ctx,
            vec![
                eg::Event::PointerMoved(pos),
                eg::Event::PointerButton {
                    pos,
                    pressed,
                    button: eg::PointerButton::Primary,
                    modifiers: eg::Modifiers::SHIFT,
                },
            ],
        );
    }
    assert_eq!(app.selection.ids(), ids);
    click_label(&mut app, &ctx, "トランク枠を追加", |p| p.x > 1090.);
    let mark = app.single().unwrap();
    let center = app.sheet().shape(mark).unwrap().bounds.center();
    draw_ui(&mut app, &ctx, vec![]);
    let m = app.view.map.unwrap();
    let scene = app.scene();
    assert!(matches!(
        m.hit(app.sheet(), &scene, &[mark], m.point(center)),
        canvas::Hit::Cell
    ));
    // Drag the outline between handles, just outside the dashed stroke.
    let frame = app.sheet().shape(mark).unwrap().bounds;
    let edge = m.point(pt(frame.x + 2, frame.y));
    let from = edge - eg::vec2(0., 3.);
    let to = from + eg::vec2(m.step() * 2., 0.);
    let before = app.edit().snapshot();
    wire_button(&mut app, &ctx, from, true);
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(to)]);
    assert_eq!(app.edit().snapshot(), before);
    wire_button(&mut app, &ctx, to, false);
    assert_eq!(&app.sheet().shapes[..2], &before.sheets[0].shapes[..2]);
    assert_eq!(app.sheet().links, before.sheets[0].links);
    assert_eq!(
        app.sheet().shape(mark).unwrap().bounds,
        before.sheets[0]
            .shape(mark)
            .unwrap()
            .bounds
            .shifted(pt(2, 0))
    );
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn every_tab_formats_from_the_ribbon_even_with_the_inspector_closed() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    let row = |p: Pos2| p.y < 95.;
    for mode in [Mode::Table, Mode::Rough, Mode::Physical, Mode::Logical] {
        app.switch_mode(&ctx, mode);
        app.cell(pt(2, 3), false);
        app.prefs.right = false;
        let before = app.edit().snapshot();
        let font = label_position(&mut app, &ctx, render::FONT, row);
        let text = label_position(&mut app, &ctx, "文字", row);
        assert!(font.x < text.x + 100., "Clipboard buttons returned");
        click(&mut app, &ctx, font);
        click_label(&mut app, &ctx, "Meiryo", |p| p.y > 95.);
        assert_eq!(app.current_style().font.as_deref(), Some("Meiryo"));
        click_label(&mut app, &ctx, "B", row);
        assert_eq!(app.current_style().bold, Some(true));
        assert!(!app.view.inspector_open);
        app.history(false);
        app.history(false);
        assert_eq!(before, app.edit().snapshot());
        app.open_inspector();
        let labels = labels_in(&mut app, &ctx, |p| p.x > 1150. && p.y > 100.);
        assert!(
            labels.iter().any(|t| t == "折り返し"),
            "{mode:?} {labels:?}"
        );
        assert!(
            !labels.iter().any(|t| matches!(
                t.as_str(),
                "B" | "I"
                    | "U"
                    | "文字色"
                    | "背景色"
                    | "罫線"
                    | "セルを結合"
                    | "複製・展開"
                    | "下へ展開"
                    | "右へ展開"
            ) || t == render::FONT),
            "{labels:?}"
        );
    }
}

#[test]
fn inspector_cleanup_home_font_applies_to_cells_but_is_disabled_for_wires() {
    let tmp = tempdir().unwrap();
    let (mut app, ctx) = isolated(tmp.path());
    app.switch_mode(&ctx, Mode::Table);
    app.cell(pt(2, 3), false);
    app.cell(pt(3, 4), true);
    let top = |p: Pos2| p.y < 95.;
    let labels = labels_in(&mut app, &ctx, top);
    for old in ["切り取り", "コピー", "貼り付け"] {
        assert!(!labels.iter().any(|s| s == old), "{labels:?}");
    }
    let from = label_position(&mut app, &ctx, render::FONT, top);
    click(&mut app, &ctx, from);
    click_label(&mut app, &ctx, "Meiryo", |p| p.x < 900.);
    for at in [pt(2, 3), pt(3, 4)] {
        assert_eq!(
            app.sheet().cell(at).unwrap().style.font.as_deref(),
            Some("Meiryo")
        );
    }
    app.history(false);
    assert!(app.sheet().cells.is_empty());
    let l = Link::new(Endpoint::free(1, 5), Endpoint::free(10, 5));
    assert!(app.exec(Command::AddLink { link: l.clone() }));
    app.objects(vec![l.id], None);
    let pos = label_position(&mut app, &ctx, render::FONT, top);
    assert!((pos.x - from.x).abs() < 1.);
    click(&mut app, &ctx, pos);
    assert!(
        !labels_in(&mut app, &ctx, |p| p.x < 900.)
            .iter()
            .any(|s| s == "Meiryo")
    );
    assert_eq!(app.sheet().link(l.id).unwrap().style.font, None);
    let arrow = Shape::new(Kind::Arrow, "", rect(4, 3, 10, 1));
    let box_shape = Shape::new(Kind::Rectangle, "A", rect(7, 7, 6, 2));
    assert!(app.batch(vec![
        Command::AddShape {
            shape: arrow.clone()
        },
        Command::AddShape {
            shape: box_shape.clone()
        }
    ]));
    for ids in [
        vec![arrow.id],
        vec![arrow.id, box_shape.id],
        vec![box_shape.id, l.id],
    ] {
        app.objects(ids, None);
        let font = label_position(&mut app, &ctx, render::FONT, top);
        click(&mut app, &ctx, font);
        assert!(
            !labels_in(&mut app, &ctx, |p| p.x < 900.)
                .iter()
                .any(|s| s == "Consolas")
        );
    }
    app.objects(vec![box_shape.id], None);
    click_label(&mut app, &ctx, render::FONT, top);
    click_label(&mut app, &ctx, "Arial", |p| p.x < 900.);
    assert_eq!(
        app.sheet()
            .shape(box_shape.id)
            .unwrap()
            .style
            .font
            .as_deref(),
        Some("Arial")
    );
}

#[test]
fn inspector_cleanup_cells_use_the_border_menu_instead_of_shape_line_settings() {
    let tmp = tempdir().unwrap();
    let (mut app, ctx) = isolated(tmp.path());
    app.switch_mode(&ctx, Mode::Table);
    app.cell(pt(1, 1), false);
    let right = |p: Pos2| p.x > 1080. && p.y > 100.;
    let labels = labels_in(&mut app, &ctx, right);
    assert!(!labels.iter().any(|s| s == "塗りと線" || s == "線の色"));
    assert!(
        !labels.iter().any(|s| s == "背景色" || s == "罫線"),
        "{labels:?}"
    );
    click_label(&mut app, &ctx, "罫線", |p| p.y < 95.);
    label_position(&mut app, &ctx, "罫線の色", |_| true);
    click_label(&mut app, &ctx, "破線", |_| true);
    label_position(&mut app, &ctx, "その他の色", |_| true);
    let popup = draw_ui(&mut app, &ctx, vec![]);
    let teal = popup
        .shapes
        .iter()
        .find_map(|p| match &p.shape {
            eg::Shape::Rect(r) if r.fill == rgb("#087D86") && r.rect.width() == 22. => {
                Some(r.rect.center())
            }
            _ => None,
        })
        .expect("border color swatches");
    click(&mut app, &ctx, teal);
    click_label(&mut app, &ctx, "外枠", |_| true);
    let c = &app.sheet().cell(pt(1, 1)).unwrap().style;
    assert_eq!(c.borders, Some(15));
    assert_eq!(c.dashed, Some(true));
    assert_eq!(c.stroke.as_deref(), Some("#087D86"));
    assert_eq!(c.fill, None);
}

#[test]
fn inspector_cleanup_port_fields_have_labels_and_converted_names() {
    let tmp = tempdir().unwrap();
    let (mut app, ctx) = isolated(tmp.path());
    let device = Shape::new(Kind::Device, "SW-01", rect(3, 3, 10, 4));
    assert!(app.exec(Command::AddShape {
        shape: device.clone()
    }));
    app.modal(Dialog::Ports(
        device.id,
        vec![PortRow {
            prefix: "２５GE".into(),
            start: "１/０/０８".into(),
            count: "４".into(),
            ..Default::default()
        }],
    ));
    let labels = labels_in(&mut app, &ctx, |_| true);
    for label in [
        "配置面",
        "ポート名の先頭",
        "開始番号",
        "ポート数",
        "25GE",
        "1/0/08",
        "4",
    ] {
        assert!(labels.iter().any(|s| s == label), "{label}: {labels:?}");
    }
    click_label(&mut app, &ctx, "追加", |_| true);
    let ports = &app.sheet().shape(device.id).unwrap().ports;
    assert_eq!(ports.len(), 4);
    assert_eq!(ports[0].name, "25GE1/0/08");
    assert_eq!(ports[3].name, "25GE1/0/11");
    let port = ports[0].id;
    assert!(app.set_label(Target::Port(device.id, port), "ｐ１-３".into()));
    assert_eq!(app.sheet().shape(device.id).unwrap().ports[0].name, "ｐ1-3");
    let shape = app.sheet().shape(device.id).unwrap();
    let row = shape.ports[0].row;
    let spec = PortRow::from_shape(shape, row);
    assert_eq!(spec.prefix, "25GE");
    assert_eq!(spec.start, "1/0/08");
    app.modal(Dialog::EditRow(device.id, row, spec, false));
    label_position(
        &mut app,
        &ctx,
        "ｐ1-3、25GE1/0/09、25GE1/0/10、25GE1/0/11",
        |_| true,
    );
    click_label(&mut app, &ctx, "既存ポートも再採番する", |_| {
        true
    });
    label_position(
        &mut app,
        &ctx,
        "25GE1/0/08、25GE1/0/09、25GE1/0/10、25GE1/0/11",
        |_| true,
    );
}

#[test]
fn a_full_enclosure_warns_before_adding_a_part_across_a_connection() {
    let tmp = tempdir().unwrap();
    let (mut app, ctx) = isolated(tmp.path());
    app.switch_mode(&ctx, Mode::Logical);
    let [template, nic] = ["L3 スイッチと VLAN", "ホスト NIC"].map(|name| {
        app.catalog
            .all
            .parts
            .iter()
            .find(|p| p.name() == name)
            .unwrap()
            .id()
    });
    app.place_part(template, pt(5, 5), None);
    let host = app
        .sheet()
        .shapes
        .iter()
        .find(|s| s.name == "Web-01")
        .unwrap()
        .id;
    app.place_part(nic, Point::default(), Some(host));
    assert!(app.dialog.is_none());
    let before = app.edit().snapshot();
    for proceed in [false, true] {
        app.objects(vec![host], None);
        app.place_part(nic, Point::default(), Some(host));
        let Some(Dialog::Confirm { message, .. }) = &app.dialog else {
            panic!("追加前の警告がありません");
        };
        assert!(
            message.contains("Web-01") && message.contains("配線"),
            "{message}"
        );
        assert_eq!(app.edit().snapshot(), before);
        click_label(
            &mut app,
            &ctx,
            if proceed {
                "続ける"
            } else {
                "キャンセル"
            },
            |_| true,
        );
        if proceed {
            assert_eq!(app.sheet().children(host).count(), 2);
            assert_eq!(
                app.sheet().shape(app.single().unwrap()).unwrap().parent,
                Some(host)
            );
            app.history(false);
        }
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn expanding_a_row_reuses_the_missing_number_and_previews_the_final_names() {
    let mut app = App {
        ws: Workspace::from_example("network").unwrap(),
        ..Default::default()
    };
    let ctx = Context::default();
    install(&ctx);
    let device = app
        .sheet()
        .shapes
        .iter()
        .find(|s| s.name == "Core-B")
        .unwrap();
    let id = device.id;
    let mut ports = device.ports.clone();
    let row = ports.remove(6).row;
    assert!(app.exec(Command::SetPorts {
        shape: id,
        ports: ports.clone(),
        confirm: false
    }));
    let before = app.edit().snapshot();
    let mut spec = PortRow::from_shape(app.sheet().shape(id).unwrap(), row);
    spec.count = "8".into();
    app.modal(Dialog::EditRow(id, row, spec, false));
    label_position(&mut app, &ctx, "1、2、3、4、5、6、8、7", |_| true);
    click_label(&mut app, &ctx, "変更", |_| true);
    let result = &app.sheet().shape(id).unwrap().ports;
    assert_eq!(&result[..7], ports);
    assert_eq!(result[7].name, "7");
    assert_eq!(app.sheet().links, before.sheets[0].links);
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn part_preview_checks_collisions_between_displaced_siblings_before_committing() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    let mut rack = Shape::new(Kind::Device, "Rack", rect(1, 1, 56, 35));
    rack.container = true;
    let mut a = Shape::new(Kind::Device, "SW-A", rect(3, 5, 6, 6));
    a.container = true;
    let host = a.id;
    let b = Shape::new(Kind::Device, "SW-B", rect(10, 5, 10, 13));
    let c = Shape::new(Kind::Device, "SW-C", rect(22, 12, 10, 6));
    let parent = rack.id;
    assert!(app.exec(Command::AddShape { shape: rack }));
    for mut shape in [a, b, c] {
        shape.parent = Some(parent);
        assert!(app.exec(Command::AddShape { shape }));
    }
    let card = app
        .catalog
        .all
        .parts
        .iter()
        .find(|p| p.name() == "8ポート増設カード")
        .unwrap()
        .id();
    app.objects(vec![host], None);
    let before = app.edit().snapshot();
    app.place_part(card, Point::default(), Some(host));
    let Some(Dialog::Confirm { message, .. }) = &app.dialog else {
        panic!("移動した SW-B と SW-C の重なりを確定前に確認する必要があります");
    };
    assert!(
        message.contains("SW-B") && message.contains("SW-C"),
        "{message}"
    );
    assert_eq!(app.edit().snapshot(), before);
    click_label(&mut app, &ctx, "キャンセル", |_| true);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn port_preview_names_the_neighbour_that_would_cover_the_new_ports() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    let [server, nic] = ["サーバー", "NIC"].map(|name| {
        app.catalog
            .generic()
            .iter()
            .find(|p| p.name() == name)
            .unwrap()
            .id()
    });
    app.place_part(server, pt(3, 4), None);
    let parent = app.single().unwrap();
    app.place_part(nic, Point::default(), Some(parent));
    let first = app.single().unwrap();
    app.place_part(nic, Point::default(), Some(parent));
    let next = app.single().unwrap();
    let before = app.edit().snapshot();
    let spec = PortRow {
        prefix: "p".into(),
        start: "3".into(),
        count: "2".into(),
        side: Side::Bottom,
    };
    app.modal(Dialog::Ports(first, vec![spec]));
    let warning = |text: &String| text.contains("NIC 2") && text.contains("重な");
    let labels = labels_in(&mut app, &ctx, |_| true);
    assert!(labels.iter().any(warning), "{labels:?}");
    assert_eq!(app.edit().snapshot(), before);
    if let Some(Dialog::Ports(_, rows)) = &mut app.dialog {
        rows[0].side = Side::Top;
    }
    assert!(!labels_in(&mut app, &ctx, |_| true).iter().any(warning));
    click_label(&mut app, &ctx, "追加", |_| true);
    assert_eq!(app.sheet().shape(first).unwrap().ports.len(), 4);
    assert_eq!(
        app.sheet().shape(next).unwrap(),
        before.sheets[0].shape(next).unwrap()
    );
}

#[test]
fn port_preview_matches_the_real_enclosure_and_warns_about_a_blocked_svi() {
    let tmp = tempdir().unwrap();
    let (mut app, ctx) = isolated(tmp.path());
    let mut host = Shape::new(Kind::Device, "L3 SW-01", rect(6, 2, 14, 9));
    host.container = true;
    let mut vrf = Shape::new(Kind::Device, "VRF", rect(7, 5, 12, 5));
    vrf.container = true;
    vrf.parent = Some(host.id);
    let mut svi = Shape::new(Kind::Device, "SVI", rect(8, 7, 4, 2));
    svi.parent = Some(vrf.id);
    let mut link = Link::new(svi.anchor_at(pt(10, 9)), Endpoint::free(10, 17));
    link.relation = Relation::Network;
    let id = host.id;
    assert!(app.batch(vec![
        Command::AddShape { shape: host },
        Command::AddShape { shape: vrf },
        Command::AddShape { shape: svi },
        Command::AddLink { link }
    ]));
    let original = app.edit().snapshot();
    assert!(!app.sheet().links[0].route.unresolved);
    let spec = PortRow {
        prefix: "25GE".into(),
        start: "1/0/08".into(),
        count: "4".into(),
        side: Side::Bottom,
    };
    app.modal(Dialog::Ports(id, vec![spec.clone()]));
    let warn = |text: &String| text.contains("配線 1 本の通り道");
    let labels = labels_in(&mut app, &ctx, |_| true);
    assert!(
        labels.iter().any(|s| s.contains("外形 14 × 13 セル")),
        "{labels:?}"
    );
    assert!(labels.iter().any(warn));
    assert_eq!(original, app.edit().snapshot());
    if let Some(Dialog::Ports(_, rows)) = &mut app.dialog {
        rows[0].side = Side::Right;
    }
    let labels = labels_in(&mut app, &ctx, |_| true);
    assert!(!labels.iter().any(warn));
    assert_eq!(original, app.edit().snapshot());
    click_label(&mut app, &ctx, "追加", |_| true);
    assert!(!app.sheet().links[0].route.unresolved);
    let host = app.sheet().shape(id).unwrap();
    let size = format!("外形 {} × {} セル", host.bounds.w, host.bounds.h);
    assert!(
        labels.iter().any(|s| s.contains(&size)),
        "{labels:?} {size}"
    );
    let row = host.ports[0].row;
    app.modal(Dialog::EditRow(id, row, spec, false));
    assert!(labels_in(&mut app, &ctx, |_| true).iter().any(warn));
    assert!(!app.sheet().links[0].route.unresolved);
}

#[test]
fn terminal_parts_have_consistent_actions_in_the_inspector_and_on_right_click() {
    for name in ["switch", "lun", "nfs", "logical_nic"] {
        let tmp = tempdir().unwrap();
        let (mut app, ctx) = isolated(tmp.path());
        app.switch_mode(&ctx, Mode::Physical);
        let key = app
            .catalog
            .generic()
            .iter()
            .find(|p| p.aliases[0] == name)
            .unwrap()
            .id();
        app.place_part(key, pt(4, 4), None);
        let expected = name == "switch";
        let ribbon = labels_in(&mut app, &ctx, |p| p.y < 95.);
        assert!(
            !ribbon
                .iter()
                .any(|s| s == "ポートを追加" || s == "ポート追加")
        );
        let labels = labels_in(&mut app, &ctx, |p| p.x > 1100.);
        assert_eq!(
            labels.iter().filter(|s| *s == "ポートを追加").count(),
            usize::from(expected),
            "{name} {labels:?}"
        );
        assert_eq!(labels.iter().any(|s| s == "部品を追加"), expected);
        let output = ctx.run(Default::default(), |ctx| {
            eg::CentralPanel::default().show(ctx, |ui| app.context_menu(ui));
        });
        assert_eq!(
            output
                .shapes
                .iter()
                .any(|s| matches!(&s.shape,eg::Shape::Text(t) if t.galley.text()=="ポートを追加…")),
            expected
        );
    }
}

#[test]
fn registering_from_the_manager_carries_the_pending_wire_into_the_new_vlan() {
    for mode in [Mode::Logical, Mode::Physical] {
        let (mut app, ctx, [a, b, ..]) = wire_fixture();
        app.switch_mode(&ctx, mode);
        if mode == Mode::Physical {
            net_fixture::register(&mut app.ws.editor, "受注");
            click_label(&mut app, &ctx, "図形・機器・配線を検索", left_diagram);
            draw_ui(&mut app, &ctx, vec![eg::Event::Text("受注".into())]);
            click_label(&mut app, &ctx, "受注", left_diagram);
        } else {
            click_label(&mut app, &ctx, "線を引く", left_diagram);
        }
        type_network_input(&mut app, &ctx, "VLAN ID", "110");
        choose_line_color(&mut app, &ctx, "#7741BD");
        click_label(&mut app, &ctx, "破線", left_diagram);
        let (start, _) = wire_points(&app, &a, &b);
        click(&mut app, &ctx, start);
        assert_eq!(app.view.wire, Some(a.clone()));
        open_network_table(&mut app, &ctx);
        let modal = |p: Pos2| p.x > 300. && p.x < 1130. && p.y > 120.;
        label_position(&mut app, &ctx, "VLAN ID", modal);
        let first = &network_rows(&app)[0];
        assert_eq!(first.attrs["vlan"], "110");
        if mode == Mode::Physical {
            assert_eq!(first.name, "受注");
        }
        assert_eq!(first.style.stroke.as_deref(), Some("#7741BD"));
        assert_eq!(first.style.dashed, Some(true));
        draw_ui(
            &mut app,
            &ctx,
            vec![
                pressed(eg::Key::A, eg::Modifiers::COMMAND),
                eg::Event::Text("220".into()),
            ],
        );
        assert_eq!(network_rows(&app)[0].attrs["vlan"], "220");
        click_label(&mut app, &ctx, "登録", modal);
        assert!(app.dialog.is_none());
        let added = app.edit().doc().presets.last().unwrap();
        assert_eq!(added.attrs["vlan"], "220");
        let id = added.id;
        assert_eq!(app.view.wire, Some(a.clone()));
        draw_ui(&mut app, &ctx, vec![]);
        let (_, end) = wire_points(&app, &a, &b);
        click(&mut app, &ctx, end);
        let l = app.sheet().links.last().unwrap();

        assert_eq!(l.preset, Some(id));
        assert_eq!(l.start, a);
        assert_eq!(l.end, b);
        assert_eq!(render::link_label(app.edit().doc(), l), "VLAN 220");
        let style = l.display_style(app.edit().doc());
        assert_eq!(style.stroke.as_deref(), Some("#7741BD"));
        assert_eq!(style.dashed, Some(true));
        assert_eq!(l.relation, Relation::Network);
        assert_eq!(app.prefs.mode, mode);
    }
}

#[test]
fn opening_the_manager_never_steals_a_pending_japanese_commit_from_the_wire() {
    use eg::{Event, ImeEvent::*};
    for delay in [false, true] {
        let (mut app, ctx, [a, b, ..]) = wire_fixture();
        app.switch_mode(&ctx, Mode::Logical);
        click_label(&mut app, &ctx, "線を引く", left_diagram);
        let manage = label_position(&mut app, &ctx, "NW定義", |p| p.y < 52.);
        let purpose = label_position(&mut app, &ctx, "用途", left_diagram) + vec2(64., 0.);
        click(&mut app, &ctx, purpose);
        draw_ui(&mut app, &ctx, vec![Event::Text("本社".into())]);
        draw_ui(
            &mut app,
            &ctx,
            vec![Event::Ime(Enabled), Event::Ime(Preedit("かんし".into()))],
        );
        assert_eq!(app.lib.wire.fields["network"], "本社");
        let events = vec![
            Event::Ime(Preedit(String::new())),
            Event::Ime(Commit("監視".into())),
            Event::Ime(Disabled),
        ];
        draw_ui(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(manage), pointer(manage, true)],
        );
        let mut release = vec![pointer(manage, false)];
        if !delay {
            release.extend(events.clone());
        }
        draw_ui(&mut app, &ctx, release);
        if delay {
            draw_ui(&mut app, &ctx, events);
        }
        for _ in 0..4 {
            draw_ui(&mut app, &ctx, vec![]);
        }
        assert_eq!(app.lib.wire.fields["network"], "本社監視");
        assert!(app.sheet().cells.is_empty());
        if matches!(app.dialog, Some(Dialog::Networks(_))) {
            escape(&mut app, &ctx);
        }
        for _ in 0..4 {
            draw_ui(&mut app, &ctx, vec![]);
        }
        let (p, q) = wire_points(&app, &a, &b);
        click(&mut app, &ctx, p);
        click(&mut app, &ctx, q);
        assert_eq!(
            app.sheet().links.last().unwrap().attrs["network"],
            "本社監視"
        );
    }
}

#[test]
fn editing_vlan_line_patterns_repeatedly_changes_only_wire_widths_even_with_a_lan() {
    for with_lan in [true, false] {
        let (mut app, ctx, [a, b, c, d]) = wire_fixture();
        app.switch_mode(&ctx, Mode::Logical);
        for (start, end, width) in [(a, b, 3), (c, d, 2)] {
            let mut wire = Link::new(start, end);
            wire.relation = Relation::Network;
            wire.attrs.insert("vlan".into(), "310".into());
            wire.style.width = Some(width);
            assert!(app.exec(Command::AddLink { link: wire }));
        }
        let mut lan = Shape::new(Kind::Segment, "", rect(2, 24, 24, 1));
        lan.attrs.insert("vlan".into(), "310".into());
        lan.style.width = Some(7);
        if with_lan {
            assert!(app.exec(Command::AddShape { shape: lan.clone() }));
        }
        click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
        for (pattern, width, dashed) in [
            ("太線", 4, false),
            ("実線", 2, false),
            ("太線", 4, false),
            ("破線", 2, true),
        ] {
            let before = app.edit().snapshot();
            select_usage(&mut app, &ctx, "310");
            edit_used_pattern(&mut app, &ctx, pattern);
            apply_definition_edits(&mut app, &ctx);
            for wire in &app.sheet().links {
                let style = wire.display_style(app.edit().doc());
                assert_eq!(style.width, Some(width));
                assert_eq!(style.dashed, Some(dashed));
            }
            if with_lan {
                assert_eq!(app.sheet().shape(lan.id).unwrap().style.width, Some(7));
            }
            app.history(false);
            assert_eq!(app.edit().snapshot(), before);
            app.history(true);
        }
    }
}

#[test]
fn registering_a_used_vlan_reveals_its_new_number_despite_the_old_filter() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let mut l = Link::new(a, b);
    l.relation = Relation::Network;
    l.attrs.insert("vlan".into(), "110".into());
    assert!(app.exec(Command::AddLink { link: l }));
    for n in 1..=7 {
        let mut p = net_fixture::network(&format!("VLAN {n}"));
        p.attrs.insert("vlan".into(), n.to_string());
        assert!(app.exec(Command::AddPreset { preset: p }));
    }
    click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
    click_label(&mut app, &ctx, "VLAN・用途を検索", |p| p.x > 810.);
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("110".into())]);
    assert_eq!(definition_table(&app).query, "110");
    let before = app.edit().snapshot();
    select_usage(&mut app, &ctx, "110");
    let modal = |p: Pos2| p.x > 375. && p.x < 995. && p.y > 170.;
    label_position(&mut app, &ctx, "VLAN ID", modal);
    draw_ui(
        &mut app,
        &ctx,
        vec![
            pressed(eg::Key::A, eg::Modifiers::COMMAND),
            eg::Event::Text("220".into()),
        ],
    );
    click_label(&mut app, &ctx, "文書に登録", modal);
    apply_definition_edits(&mut app, &ctx);
    let preset = app.edit().doc().presets.last().unwrap();
    assert_eq!(preset.attrs["vlan"], "220");
    assert_eq!(app.sheet().links.last().unwrap().preset, Some(preset.id));
    assert!(app.dialog.is_none());
    wire_menu(&mut app, &ctx);
    label_position(&mut app, &ctx, "VLAN 220", left_diagram);
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn registering_multiple_vlans_from_the_manager_keeps_the_active_manual_wire() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    type_network_input(&mut app, &ctx, "VLAN ID", "110");
    click_label(&mut app, &ctx, "太線", left_diagram);
    let (start, _) = wire_points(&app, &a, &b);
    click(&mut app, &ctx, start);
    let draft = app.lib.wire.clone();
    let before = app.edit().snapshot();
    open_network_table(&mut app, &ctx);
    click_label(&mut app, &ctx, "＋ 行を追加", |p| p.x > 300.);
    label_position(&mut app, &ctx, "新規 2", |p| p.x > 300.);
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("220".into())]);
    click_label(&mut app, &ctx, "2件を登録", |p| p.x > 300.);
    assert_eq!(app.edit().doc().presets.len(), before.presets.len() + 2);
    assert_eq!(app.lib.style, None);
    assert!(app.lib.wire == draft);
    assert_eq!(app.view.wire, Some(a));
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn registering_wires_keeps_the_rendered_width_of_a_lan_with_implicit_width() {
    for (thin, inherited) in [(true, false), (false, false), (true, true)] {
        let (mut app, ctx, [a, b, ..]) = wire_fixture();
        app.switch_mode(&ctx, Mode::Logical);
        let mut wire = Link::new(a, b);
        wire.relation = Relation::Network;
        wire.attrs.insert("vlan".into(), "310".into());
        if inherited {
            wire.preset = Some(net_fixture::register(&mut app.ws.editor, "受注"));
        } else {
            wire.style.width = Some(8);
        }
        let mut lan = Shape::new(Kind::Segment, "", rect(2, 24, 24, 1));
        lan.thin = thin;
        lan.preset = wire.preset;
        lan.attrs = wire.attrs.clone();
        let id = lan.id;
        assert!(app.batch(vec![
            Command::AddLink { link: wire },
            Command::AddShape { shape: lan }
        ]));
        let before = app.edit().snapshot();
        let lan_width = |app: &App| {
            app.sheet()
                .shape(id)
                .unwrap()
                .display_style(app.edit().doc())
                .width
                .unwrap_or(1)
        };
        let old = lan_width(&app);
        click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
        select_usage(&mut app, &ctx, "310");
        let modal = |p: Pos2| p.x > 400. && p.y > 170.;
        if inherited {
            assert_eq!(old, 4);
            edit_used_pattern(&mut app, &ctx, "太線");
        }
        click_label(&mut app, &ctx, "文書に登録", modal);
        apply_definition_edits(&mut app, &ctx);
        let doc = app.edit().doc();
        let added = doc.presets.last().unwrap();
        let width = Some(if inherited { 4 } else { 8 });
        assert_eq!(added.style.width, width);
        assert_eq!(app.sheet().shape(id).unwrap().preset, Some(added.id));
        assert_eq!(app.sheet().links[0].display_style(doc).width, width);
        assert_eq!(lan_width(&app), old);
        app.history(false);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn choosing_a_pattern_overrides_mixed_widths_and_dashes_but_registration_alone_preserves_them() {
    for (base, choice, register) in [
        (true, Some("太線"), false),
        (true, Some("実線"), true),
        (false, Some("破線"), false),
        (false, Some("太線"), true),
        (true, None, true),
        (false, None, true),
    ] {
        let (mut app, ctx, [a, b, c, d]) = wire_fixture();
        app.switch_mode(&ctx, Mode::Logical);
        let preset = base.then(|| net_fixture::register(&mut app.ws.editor, "受注"));
        for (start, end, width, dashed) in [(a, b, 2, None), (c, d, 4, Some(true))] {
            let mut wire = Link::new(start, end);
            wire.relation = Relation::Network;
            wire.preset = preset;
            wire.attrs.insert("vlan".into(), "310".into());
            wire.style.width = Some(width);
            wire.style.dashed = dashed;
            assert!(app.exec(Command::AddLink { link: wire }));
        }
        let before = app.edit().snapshot();
        click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
        select_usage(&mut app, &ctx, "310");
        let modal = |p: Pos2| p.x > 400. && p.y > 170.;
        label_position(&mut app, &ctx, "混在", modal);
        if let Some(pattern) = choice {
            edit_used_pattern(&mut app, &ctx, pattern);
            assert!(!labels_in(&mut app, &ctx, modal).iter().any(|s| s == "混在"));
        }
        if register {
            click_label(&mut app, &ctx, "文書に登録", modal);
        }
        apply_definition_edits(&mut app, &ctx);
        let styles: Vec<_> = app
            .sheet()
            .links
            .iter()
            .map(|wire| {
                let style = wire.display_style(app.edit().doc());
                (style.width.unwrap(), style.dashed.unwrap())
            })
            .collect();
        if let Some(pattern) = choice {
            let width = if pattern == "太線" { 4 } else { 2 };
            assert_eq!(styles, [(width, pattern == "破線"); 2]);
        } else {
            assert_eq!(styles, [(2, false), (4, true)]);
        }
        app.history(false);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn a_cancelled_conversion_and_a_last_paste_reach_the_wire_before_registration() {
    use eg::{Event, ImeEvent::*};
    let (mut app, ctx, _) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    let add = label_position(&mut app, &ctx, "NW定義", |p| p.y < 52.);
    let purpose = label_position(&mut app, &ctx, "用途", left_diagram) + vec2(64., 0.);
    click(&mut app, &ctx, purpose);
    draw_ui(&mut app, &ctx, vec![Event::Text("本社".into())]);
    draw_ui(
        &mut app,
        &ctx,
        vec![Event::Ime(Enabled), Event::Ime(Preedit("かんし".into()))],
    );
    // macOS can report only Disabled when a conversion was cancelled.
    draw_ui(&mut app, &ctx, vec![Event::Ime(Disabled)]);
    assert_eq!(app.lib.wire.fields["network"], "本社");
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::PointerMoved(add),
            Event::Paste("監視".into()),
            pointer(add, true),
            pointer(add, false),
        ],
    );
    draw_ui(&mut app, &ctx, vec![]);
    assert_eq!(app.lib.wire.fields["network"], "本社監視");
    assert_eq!(network_rows(&app)[0].name, "本社監視");
    assert_eq!(
        network_rows(&app)[0]
            .attrs
            .get("vlan")
            .map(String::as_str)
            .unwrap_or(""),
        ""
    );
}

#[test]
fn pending_lan_connection_opens_the_matching_manager_without_overriding_a_speed() {
    for physical in [false, true] {
        let (mut app, ctx, [end, ..]) = wire_fixture();
        app.place(Tool::Draw(Kind::Segment), pt(6, 21), Some(pt(19, 21)));
        let id = app.single().unwrap();
        if physical {
            choose_wire(&mut app, &ctx, "10GbE");
        } else {
            click_label(&mut app, &ctx, "線を引く", left_diagram);
        }
        let from = app.view.map.unwrap().point(pt(12, 21));
        click(&mut app, &ctx, from);
        let start = app.view.wire.clone().unwrap();
        assert_eq!(start.owner(), Some(id));
        let proposal = app.proposed_link(start.clone(), end.clone(), PathMode::Orthogonal);
        click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
        assert_eq!(
            definition_table(&app).category,
            if physical {
                Category::Physical
            } else {
                Category::Network
            }
        );
        if physical {
            definition_tab(&mut app, &ctx, false);
        }
        let modal = |p: Pos2| p.x > 300. && p.x < 1130. && p.y > 120.;
        label_position(&mut app, &ctx, "VLAN ID", modal);
        draw_ui(&mut app, &ctx, vec![eg::Event::Text("220".into())]);
        click_label(&mut app, &ctx, "登録", modal);
        assert!(app.dialog.is_none());
        assert_eq!(app.view.wire.as_ref(), Some(&start));
        draw_ui(&mut app, &ctx, vec![]);
        let (_, to) = wire_points(&app, &start, &end);
        click(&mut app, &ctx, to);
        let wire = app.sheet().links.last().unwrap();
        assert_eq!(wire.relation, proposal.relation);
        if physical {
            assert_eq!(wire.relation, Relation::Physical);
            assert_eq!(wire.preset, proposal.preset);
        } else {
            assert_eq!(wire.relation, Relation::Network);
            assert_eq!(render::link_label(app.edit().doc(), wire), "VLAN 220");
        }
    }
}

fn open_definitions(app: &mut App, ctx: &Context) {
    click_label(app, ctx, "NW定義", |p| p.y < 52.);
    assert!(matches!(app.dialog, Some(Dialog::Networks(_))));
}

fn definition_tab(app: &mut App, ctx: &Context, physical: bool) {
    click_label(
        app,
        ctx,
        if physical {
            "物理配線"
        } else {
            "論理配線"
        },
        |p| p.x > 300. && p.x < 980. && p.y > 70.,
    );
}

#[test]
fn tabbed_wizard_keeps_the_sidebar_and_commits_both_drafts_as_one_change() {
    let (mut app, ctx, _) = wire_fixture();
    let before = app.edit().snapshot();
    app.prefs.left = false;
    open_definitions(&mut app, &ctx);
    assert!(!app.prefs.left);
    assert_eq!(definition_table(&app).category, Category::Physical);
    change_table_cell(&mut app, &ctx, "新規 1", "速度", "50GbE");
    definition_tab(&mut app, &ctx, false);
    change_table_cell(&mut app, &ctx, "新規 1", "VLAN ID", "１７５");
    definition_tab(&mut app, &ctx, true);
    assert_eq!(network_rows(&app)[0].attrs["speed"], "50GbE");
    assert_eq!(before, app.edit().snapshot());
    click_label(&mut app, &ctx, "2件を登録", |p| p.x > 300.);
    for expected in ["50GbE", "VLAN 175"] {
        assert!(
            labels_in(&mut app, &ctx, |p| p.x > 300.)
                .join(" ")
                .contains(expected)
        );
    }
    click_label(&mut app, &ctx, "戻る", |p| p.x > 300.);
    definition_tab(&mut app, &ctx, false);
    assert_eq!(network_rows(&app)[0].attrs["vlan"], "175");
    click_label(&mut app, &ctx, "2件を登録", |p| p.x > 300.);
    click_label(&mut app, &ctx, "変更を適用", |p| p.x > 300.);
    assert!(app.dialog.is_none() && !app.prefs.left);
    assert_eq!(app.prefs.mode, Mode::Physical);
    assert_eq!(app.edit().doc().presets.len(), before.presets.len() + 2);
    app.history(false);
    assert_eq!(before, app.edit().snapshot());
}

#[test]
fn tabbed_wizard_checks_the_other_tab_and_cancel_discards_both_drafts() {
    let (mut app, ctx, _) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let before = app.edit().snapshot();
    app.lib.panel = Panel::Objects;
    open_definitions(&mut app, &ctx);
    change_table_cell(&mut app, &ctx, "新規 1", "VLAN ID", "4095");
    definition_tab(&mut app, &ctx, true);
    change_table_cell(&mut app, &ctx, "新規 1", "速度", "50GbE");
    let labels = labels_in(&mut app, &ctx, |p| p.x > 300.);
    assert!(
        labels
            .iter()
            .any(|s| s.contains("論理配線") && s.contains("4094"))
    );
    click_label(&mut app, &ctx, "2件を登録", |p| p.x > 300.);
    assert_eq!(network_rows(&app)[0].attrs["speed"], "50GbE");
    escape(&mut app, &ctx);
    assert!(app.dialog.is_none());
    assert_eq!(before, app.edit().snapshot());
    assert_eq!(app.lib.panel, Panel::Objects);
}

#[test]
fn compact_wiring_pickers_share_one_flow_and_keep_the_first_endpoint() {
    for physical in [false, true] {
        let (mut app, ctx, [a, b, ..]) = wire_fixture();
        let (picker, choice) = if physical {
            ("速度・媒体を選択", "10GbE")
        } else {
            app.switch_mode(&ctx, Mode::Logical);
            let mut p = net_fixture::network("業務 LAN");
            p.attrs.insert("vlan".into(), "310".into());
            assert!(app.exec(Command::AddPreset { preset: p }));
            ("用途・VLANを選択", "業務 LAN")
        };
        assert!(
            !left_text(&mut app, &ctx)
                .iter()
                .any(|s| s == choice || s.ends_with("NWを定義"))
        );
        let (start, end) = wire_points(&app, &a, &b);
        click_label(&mut app, &ctx, "線を引く", left_diagram);
        click(&mut app, &ctx, start);
        click_label(&mut app, &ctx, picker, left_diagram);
        click_label(&mut app, &ctx, choice, left_diagram);
        assert_eq!(app.view.wire.as_ref(), Some(&a));
        let id = app.active_wiring().unwrap().id;
        click(&mut app, &ctx, end);
        assert_eq!(app.sheet().links[0].preset, Some(id));
        assert_eq!(app.active_wiring().unwrap().id, id);
        click_label(&mut app, &ctx, "線を引く", left_diagram);
        assert_eq!(app.tool, Tool::Select);
    }
}

#[test]
fn unregistered_settings_can_be_reused_in_both_pickers_and_never_duplicate_the_active_row() {
    for physical in [true, false] {
        let (mut app, ctx, [a, b, c, d]) = wire_fixture();
        if !physical {
            app.switch_mode(&ctx, Mode::Logical);
        }
        let (field, value, item, kind) = if physical {
            ("速度", "５０GbE", "50GbE DAC", Relation::Physical)
        } else {
            ("VLAN ID", "310", "VLAN 310", Relation::Network)
        };
        let saved = app.edit().doc().presets.clone();
        click_label(&mut app, &ctx, "線を引く", left_diagram);
        wire_details(&mut app, &ctx);
        type_network_input(&mut app, &ctx, field, value);
        if physical {
            type_network_input(&mut app, &ctx, "媒体", "DAC");
        }
        click_label(&mut app, &ctx, "破線", left_diagram);
        let (start, end) = wire_points(&app, &a, &b);
        click(&mut app, &ctx, start);
        click(&mut app, &ctx, end);
        assert_eq!(app.tool, Tool::Link(PathMode::Orthogonal));
        let first = app.sheet().links[0].clone();
        assert_eq!(first.relation, kind);
        assert_eq!(first.style.dashed, Some(true));
        assert!(first.preset.is_none());
        if physical {
            assert_eq!(first.attrs["speed"], "50GbE");
            assert!(app.wiring_title().unwrap().contains("50GbE DAC"));
        }
        open_definitions(&mut app, &ctx);
        let page = definition_table(&app);
        assert_eq!(page.used.len(), 1);
        assert_eq!(page.active, page.used[0].draft.id);
        assert!(page.additions[0].attrs.is_empty());
        assert!(page.additions[0].name.is_empty());
        escape(&mut app, &ctx);
        escape(&mut app, &ctx);
        choose_wire(&mut app, &ctx, item);
        app.connect(c, d, PathMode::Orthogonal);
        let second = &app.sheet().links[1];
        assert_eq!(second.relation, kind);
        assert_eq!(second.attrs, first.attrs);
        assert_eq!(
            first.display_style(app.edit().doc()),
            second.display_style(app.edit().doc())
        );
        assert!(second.preset.is_none());
        assert_eq!(app.edit().doc().presets, saved);
    }
}

#[test]
fn the_first_click_on_a_definition_label_selects_it_even_after_holding_the_pointer() {
    for held in [false, true] {
        let (mut app, ctx, _) = wire_fixture();
        open_definitions(&mut app, &ctx);
        let dialog = |p: Pos2| p.x > 300. && p.x < 1130. && p.y > 110.;
        let row = label_position(&mut app, &ctx, "1GbE", dialog);
        let target = label_position(&mut app, &ctx, "登録済み", |p| {
            dialog(p) && (p.y - row.y).abs() < 10.
        });
        let saved = app
            .edit()
            .doc()
            .presets
            .iter()
            .find(|r| r.name == "1GbE")
            .unwrap()
            .id;
        assert_ne!(definition_table(&app).active, saved);
        let mut events = vec![eg::Event::PointerMoved(target), pointer(target, true)];
        if held {
            draw_ui(&mut app, &ctx, std::mem::take(&mut events));
            draw_ui(&mut app, &ctx, vec![]);
        }
        events.push(pointer(target, false));
        draw_ui(&mut app, &ctx, events);
        draw_ui(&mut app, &ctx, vec![]);
        assert_eq!(definition_table(&app).active, saved, "held {held}");
        assert!(
            labels_in(&mut app, &ctx, dialog)
                .iter()
                .any(|s| s == "削除")
        );
    }
}

#[test]
fn only_unused_definitions_offer_delete_and_one_undo_restores_them() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    choose_wire(&mut app, &ctx, "10GbE");
    app.connect(a, b, PathMode::Orthogonal);
    escape(&mut app, &ctx);
    let before = app.edit().snapshot();
    open_definitions(&mut app, &ctx);
    let dialog = |p: Pos2| p.x > 300. && p.x < 1130. && p.y > 110.;
    click_label(&mut app, &ctx, "10GbE", dialog);
    let labels = labels_in(&mut app, &ctx, dialog);
    assert!(!labels.iter().any(|s| matches!(
        s.as_str(),
        "選択から登録" | "再表示" | "一覧から非表示" | "削除"
    )));
    assert!(labels.iter().any(|s| s.contains("Sheet1")));
    click_label(&mut app, &ctx, "1GbE", dialog);
    click_label(&mut app, &ctx, "削除", dialog);
    apply_definition_edits(&mut app, &ctx);
    assert_eq!(app.edit().doc().presets.len() + 1, before.presets.len());
    assert_eq!(app.edit().doc().sheets, before.sheets);
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn tabbed_wizard_does_not_register_a_pending_wire_when_only_the_other_page_is_changed() {
    let (mut app, ctx, [a, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    app.start_connection(None);
    app.lib.wire.fields.insert("vlan".into(), "112".into());
    app.view.wire = Some(a.clone());
    let before = app.edit().snapshot();
    open_definitions(&mut app, &ctx);
    assert_eq!(network_rows(&app)[0].attrs["vlan"], "112");
    definition_tab(&mut app, &ctx, true);
    change_table_cell(&mut app, &ctx, "新規 1", "速度", "50GbE");
    click_label(&mut app, &ctx, "登録", |p| p.x > 315.);
    assert!(app.dialog.is_none());
    assert_eq!(app.edit().doc().presets.len(), before.presets.len() + 1);
    assert_eq!(app.edit().doc().presets.last().unwrap().name, "50GbE");
    assert_eq!(app.lib.wire.fields["vlan"], "112");
    assert_eq!(app.view.wire, Some(a));
    assert!(app.lib.style.is_none());
}

#[test]
fn wire_picker_opens_below_the_field_at_the_minimum_window_size() {
    let size = vec2(900., 600.);
    for (mode, picker, action) in [
        (Mode::Physical, "速度・媒体を選択", "物理NWを定義…"),
        (Mode::Logical, "用途・VLANを選択", "論理NWを定義…"),
    ] {
        let (mut app, ctx, _) = wire_fixture();
        app.switch_mode(&ctx, mode);
        let mut frame = |events| draw_ui_size(&mut app, &ctx, size, events);
        let label = |output: eg::FullOutput, name: &str| {
            output
                .shapes
                .into_iter()
                .rev()
                .find_map(|v| {
                    let eg::Shape::Text(t) = v.shape else {
                        return None;
                    };
                    let center = t.pos + t.galley.size() * 0.5;
                    (v.clip_rect.contains(center) && t.galley.text() == name).then_some(center)
                })
                .unwrap_or_else(|| panic!("missing {name}"))
        };
        for _ in 0..3 {
            frame(vec![]);
        }
        let at = label(frame(vec![]), picker);
        frame(vec![eg::Event::PointerMoved(at), pointer(at, true)]);
        frame(vec![pointer(at, false)]);
        for _ in 0..4 {
            frame(vec![]);
        }
        let first = label(frame(vec![]), "指定なし");
        let footer = label(frame(vec![]), action);
        assert!(
            first.y > at.y && first.x < at.x && footer.y > first.y && footer.y < size.y - 10.,
            "{at:?} {first:?} {footer:?}"
        );
    }
}

#[test]
fn wire_picker_context_opens_the_chosen_definition_without_drawing() {
    let (mut app, ctx, _) = wire_fixture();
    let before = app.edit().snapshot();
    let id = before
        .presets
        .iter()
        .find(|p| p.name == "10GbE")
        .unwrap()
        .id;
    wire_menu(&mut app, &ctx);
    let pos = label_position(&mut app, &ctx, "10GbE", left_diagram);
    for pressed in [true, false] {
        draw_ui(
            &mut app,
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
    click_label(&mut app, &ctx, "定義を編集…", |_| true);
    assert_eq!(definition_table(&app).active, id);
    escape(&mut app, &ctx);
    assert!(!left_text(&mut app, &ctx).iter().any(|s| s == "指定なし"));
    assert_eq!(app.tool, Tool::Select);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn registering_the_current_in_use_setting_preserves_the_next_start_and_uses_the_new_id() {
    for physical in [true, false] {
        let (mut app, ctx, [a, b, c, d]) = wire_fixture();
        if !physical {
            app.switch_mode(&ctx, Mode::Logical);
        }
        click_label(&mut app, &ctx, "線を引く", left_diagram);
        let (field, value) = if physical {
            ("速度", "50GbE")
        } else {
            ("VLAN ID", "317")
        };
        type_network_input(&mut app, &ctx, field, value);
        app.connect(a, b, PathMode::Orthogonal);
        let (start, end) = wire_points(&app, &c, &d);
        click(&mut app, &ctx, start);
        let before = app.edit().snapshot();
        open_definitions(&mut app, &ctx);
        let id = definition_table(&app).used[0].draft.id;
        let dialog = |p: Pos2| p.x > 300.;
        click_label(&mut app, &ctx, "文書に登録", dialog);
        click_label(&mut app, &ctx, "変更を保存", dialog);
        let Some(Dialog::Networks(wizard)) = &app.dialog else {
            panic!()
        };
        let [_, from, to] = &wizard.review[0];
        assert!(from.contains("使用中") && from.contains(value));
        assert!(to.contains("登録済み") && to.contains(value));
        click_label(&mut app, &ctx, "変更を適用", dialog);
        assert_eq!(app.sheet().links[0].preset, Some(id));
        assert_eq!(app.view.wire.as_ref(), Some(&c));
        assert_eq!(app.lib.style, Some(id));
        assert!(app.dialog.is_none());
        draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(end)]);
        click(&mut app, &ctx, end);
        assert_eq!(app.sheet().links.len(), 2);
        assert_eq!(app.sheet().links[1].preset, Some(id));
        app.history(false);
        app.history(false);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn single_change_in_the_other_tab_explains_what_is_about_to_be_saved() {
    let (mut app, ctx, _) = wire_fixture();
    open_definitions(&mut app, &ctx);
    change_table_cell(&mut app, &ctx, "新規 1", "速度", "50GbE");
    definition_tab(&mut app, &ctx, false);
    let dialog = |p: Pos2| p.x > 300. && p.y > 120.;
    let info = labels_in(&mut app, &ctx, dialog);
    assert!(
        info.iter()
            .any(|v| v.contains("物理配線") && v.contains("1件"))
    );
    assert!(!info.iter().any(|v| v.contains("入力してください")));
    click_label(&mut app, &ctx, "登録", dialog);
    let Some(Dialog::Networks(wizard)) = &app.dialog else {
        panic!()
    };
    assert_eq!(wizard.review.len(), 1);
    assert!(wizard.review[0][0].contains("物理配線"));
    escape(&mut app, &ctx);
    definition_tab(&mut app, &ctx, true);
    assert_eq!(network_rows(&app)[0].attrs["speed"], "50GbE");
}

#[test]
fn ime_commit_on_a_definition_tab_click_stays_in_its_original_row() {
    use eg::{Event::Ime, ImeEvent::*};
    let (mut app, ctx, _) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let before = app.edit().snapshot();
    open_definitions(&mut app, &ctx);
    let inside = |p: Pos2| p.x > 300. && p.y > 115.;
    let tab = label_position(&mut app, &ctx, "物理配線", inside);
    let x = label_position(&mut app, &ctx, "用途", inside).x;
    let y = label_position(&mut app, &ctx, "新規 1", inside).y;
    click(&mut app, &ctx, pos2(x, y));
    draw_ui(
        &mut app,
        &ctx,
        vec![Ime(Enabled), Ime(Preedit("うんよう".into()))],
    );
    assert!(network_rows(&app)[0].name.is_empty());
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Ime(Preedit(String::new())),
            Ime(Commit("運用".into())),
            Ime(Disabled),
            eg::Event::PointerMoved(tab),
            pointer(tab, true),
            pointer(tab, false),
        ],
    );
    assert_eq!(definition_table(&app).category, Category::Physical);
    assert!(network_rows(&app)[0].name.is_empty());
    definition_tab(&mut app, &ctx, false);
    assert_eq!(network_rows(&app)[0].name, "運用");
    escape(&mut app, &ctx);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn picker_search_depends_on_distinct_settings_in_the_current_layer_only() {
    let (mut app, ctx, _) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    for n in 1..=10 {
        let mut link = Link::new(Endpoint::free(14, n), Endpoint::free(20, n));
        link.relation = Relation::Physical;
        link.attrs.insert("speed".into(), format!("{n}GbE"));
        assert!(app.exec(Command::AddLink { link }));
    }
    wire_menu(&mut app, &ctx);
    assert!(
        !left_text(&mut app, &ctx)
            .iter()
            .any(|s| s == "VLAN・用途を検索")
    );
    escape(&mut app, &ctx);
    for n in 1..=9 {
        let mut lan = Shape::new(Kind::Segment, "", rect(20, n * 3, 8, 1));
        lan.attrs.insert("vlan".into(), n.to_string());
        assert!(app.exec(Command::AddShape { shape: lan }));
    }
    wire_menu(&mut app, &ctx);
    click_label(&mut app, &ctx, "VLAN・用途を検索", left_diagram);
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("VLAN 9".into())]);
    let labels = left_text(&mut app, &ctx);
    assert!(!labels.iter().any(|s| s == "VLAN 8"));
    click_label(&mut app, &ctx, "VLAN 9", left_diagram);
    assert_eq!(app.lib.wire.fields["vlan"], "9");
}

#[test]
fn registering_a_physical_wire_keeps_its_inactive_logical_purpose() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let saved = Preset {
        category: Category::Network,
        name: "運用監視".into(),
        id: Id::new_v4(),
        attrs: [
            ("vlan".into(), "200".into()),
            ("subnet".into(), "192.0.2.0/24".into()),
        ]
        .into(),
        ..Default::default()
    };
    let mut link = Link::new(a, b);
    link.relation = Relation::Network;
    link.preset = Some(saved.id);
    let id = link.id;
    assert!(app.exec(Command::AddPreset {
        preset: saved.clone()
    }));
    assert!(app.exec(Command::AddLink { link }));
    app.objects(vec![id], None);
    let right = |p: Pos2| p.x > 1120.;
    click_label(&mut app, &ctx, "物理配線", right);
    let x = label_position(&mut app, &ctx, "速度", right);
    click(&mut app, &ctx, x + vec2(81., 0.));
    draw_ui(
        &mut app,
        &ctx,
        vec![
            pressed(eg::Key::A, eg::Modifiers::COMMAND),
            eg::Event::Text("50GbE".into()),
            pressed(eg::Key::Enter, Default::default()),
        ],
    );
    let l = &app.sheet().links[0];
    assert_eq!(l.preset, Some(saved.id));
    assert_eq!(l.relation, Relation::Physical);
    assert_eq!(l.attrs["speed"], "50GbE");
    open_definitions(&mut app, &ctx);
    let middle = |p: Pos2| p.x > 310. && p.x < 1080.;
    click_label(&mut app, &ctx, "使用中 1件", middle);
    click_label(&mut app, &ctx, "文書に登録", middle);
    apply_definition_edits(&mut app, &ctx);
    assert!(app.dialog.is_none());
    assert_ne!(app.sheet().links[0].preset, Some(saved.id));
    click_label(&mut app, &ctx, "論理配線", right);
    let l = &app.sheet().links[0];
    assert_eq!(l.relation, Relation::Network);
    assert_eq!(l.attrs["vlan"], "200");
    assert_eq!(l.attrs["subnet"], "192.0.2.0/24");
    let labels = app.edit().doc().network_labels(l.preset, &l.attrs);
    assert!(
        labels.iter().any(|s| s.contains("運用監視")),
        "purpose lost, labels {labels:?}"
    );
}

#[test]
fn opening_definitions_while_wiring_selects_the_current_definition() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    choose_wire(&mut app, &ctx, "10GbE");
    let (at, _) = wire_points(&app, &a, &b);
    click(&mut app, &ctx, at);
    assert_eq!(app.view.wire, Some(a));
    let id = app.lib.style.unwrap();
    open_definitions(&mut app, &ctx);
    let page = definition_table(&app);
    assert_eq!(
        page.active, id,
        "the active wire should select the existing definition"
    );
}

#[test]
fn changing_only_the_pattern_keeps_the_inherited_speed_in_the_draft() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    choose_wire(&mut app, &ctx, "10GbE");
    wire_details(&mut app, &ctx);
    click_label(&mut app, &ctx, "破線", left_diagram);
    let proposal = app.proposed_link(a, b, PathMode::Orthogonal);
    assert_eq!(proposal.style.dashed, Some(true));
    open_definitions(&mut app, &ctx);
    let page = definition_table(&app);
    assert_eq!(page.additions[0].attribute("speed"), Some("10GbE"));
}

#[test]
fn drawing_a_lan_after_a_physical_search_result_uses_the_typed_vlan() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let mut link = Link::new(a, b);
    link.attrs.insert("speed".into(), "50GbE".into());
    assert!(app.exec(Command::AddLink { link }));
    app.switch_mode(&ctx, Mode::Logical);
    app.lib.query = "50GbE".into();
    click_label(&mut app, &ctx, "50GbE", left_diagram);
    assert!(app.manual_wire() && app.lib.wire.physical);
    click_label(&mut app, &ctx, "×", left_diagram);
    click_label(&mut app, &ctx, "LANを描く", left_diagram);
    type_network_input(&mut app, &ctx, "VLAN ID", "509");
    assert_eq!(app.lib.wire.fields["vlan"], "509");
    let map = app.view.map.unwrap();
    click(&mut app, &ctx, map.point(pt(26, 21)));
    let lan = app.sheet().shapes.last().unwrap();
    assert_eq!(lan.kind, Kind::Segment);
    assert_eq!(lan.attrs.get("vlan").map(String::as_str), Some("509"));
}

#[test]
fn registering_a_breakout_preserves_its_input_and_output_styles() {
    let (mut app, ctx, _) = wire_fixture();
    let cable = Breakout::new(pt(30, 20), Side::Bottom, 2, "50GbE", "25GbE").unwrap();
    let id = cable.id;
    assert!(app.exec(Command::AddBreakout { cable }));
    let styles = |app: &App| {
        let scene = render::render(app.sheet(), app.edit().doc());
        scene
            .items
            .iter()
            .find(|i| i.id == id)
            .unwrap()
            .parts
            .iter()
            .filter(|p| matches!(p.name.as_str(), "分岐元" | "分岐先 1"))
            .map(|p| {
                (
                    p.name.clone(),
                    p.style.stroke.clone(),
                    p.style.width,
                    p.style.dashed.unwrap_or(false),
                )
            })
            .collect::<Vec<_>>()
    };
    let original = styles(&app);
    assert!(!original.is_empty());
    let before = app.edit().snapshot();
    open_definitions(&mut app, &ctx);
    let sample = &definition_table(&app).used[0].draft.style;
    assert_eq!(sample.stroke.as_deref(), Some("#2563EB"));
    assert_eq!(sample.width, Some(3));
    click_label(&mut app, &ctx, "50GbE", |p| p.x > 300.);
    click_label(&mut app, &ctx, "文書に登録", |p| p.x > 300.);
    apply_definition_edits(&mut app, &ctx);
    assert!(app.sheet().breakouts[0].preset.is_some());
    assert_eq!(styles(&app), original);
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn ordinary_wire_and_breakout_with_different_styles_have_separate_usage_rows() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let mut link = Link::new(a, b);
    link.attrs.insert("speed".into(), "50GbE".into());
    let cable = Breakout::new(pt(30, 20), Side::Bottom, 2, "50GbE", "25GbE").unwrap();
    let id = cable.id;
    assert!(app.batch(vec![
        Command::AddLink { link },
        Command::AddBreakout { cable }
    ]));
    open_definitions(&mut app, &ctx);
    let rows = &definition_table(&app).used;
    assert_eq!(rows.len(), 2);
    assert!(
        rows.iter()
            .any(|r| r.ids == [id] && r.draft.style.width == Some(3))
    );
    escape(&mut app, &ctx);
    app.objects(vec![id], None);
    assert_eq!(app.current_style().stroke.as_deref(), Some("#2563EB"));
    assert_eq!(app.current_style().width, Some(3));
}

#[test]
fn registered_breakout_fields_show_defaults_allow_overrides_and_reset() {
    let (mut app, ctx, _) = wire_fixture();
    let mut cable = Breakout::new(pt(30, 20), Side::Bottom, 2, "50GbE", "25GbE").unwrap();
    cable.attrs.insert("medium".into(), "AOC".into());
    let id = cable.id;
    assert!(app.exec(Command::AddBreakout { cable }));
    app.objects(vec![id], None);
    let right = |p: Pos2| p.x > 1100.;
    let before = labels_in(&mut app, &ctx, right);
    for s in ["50GbE", "25GbE", "AOC"] {
        assert!(before.iter().any(|q| q == s));
    }
    open_definitions(&mut app, &ctx);
    click_label(&mut app, &ctx, "50GbE", |p| p.x > 300.);
    click_label(&mut app, &ctx, "文書に登録", |p| p.x > 300.);
    apply_definition_edits(&mut app, &ctx);
    assert!(app.sheet().breakouts[0].preset.is_some());
    app.objects(vec![id], None);
    let after = labels_in(&mut app, &ctx, right);
    assert!(after.iter().any(|s| s == "分岐元"));
    for s in ["50GbE", "25GbE", "AOC"] {
        assert!(after.iter().any(|q| q == s), "missing {s}");
    }
    let registered = app.edit().snapshot();
    for speed in ["100GbE", "50GbE"] {
        let at = label_position(&mut app, &ctx, "分岐元", right);
        click(&mut app, &ctx, at + vec2(85., 0.));
        draw_ui(
            &mut app,
            &ctx,
            vec![
                pressed(eg::Key::A, eg::Modifiers::COMMAND),
                eg::Event::Text(speed.into()),
                pressed(eg::Key::Enter, Default::default()),
            ],
        );
        let cable = &app.sheet().breakouts[0];
        assert_eq!(
            app.edit().doc().attributes(cable.preset, &cable.attrs)["speed"],
            speed
        );
        assert_eq!(app.edit().doc().presets, registered.presets);
    }
    assert_eq!(app.edit().snapshot(), registered);
}

fn check_registration_preserves_format(relation: Relation) {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    let mut wire = Link::new(a, b);
    wire.relation = relation;
    let label = if relation == Relation::Network {
        app.switch_mode(&ctx, Mode::Logical);
        wire.attrs.insert("network".into(), "管理用".into());
        "管理用"
    } else {
        wire.attrs.insert("speed".into(), "50GbE".into());
        "50GbE"
    };
    let p = Preset {
        id: Id::new_v4(),
        category: Category::Format,
        name: "青太破線".into(),
        style: Style {
            stroke: Some("#123456".into()),
            width: Some(5),
            dashed: Some(true),
            ..Default::default()
        },
        ..Default::default()
    };
    wire.preset = Some(p.id);
    assert!(app.exec(Command::AddPreset { preset: p.clone() }));
    assert!(app.exec(Command::AddLink { link: wire }));
    let old = app.sheet().links[0].display_style(app.edit().doc());
    assert_eq!(old.width, Some(5));
    open_definitions(&mut app, &ctx);
    click_label(&mut app, &ctx, label, |p| p.x > 300.);
    click_label(&mut app, &ctx, "文書に登録", |p| p.x > 300.);
    apply_definition_edits(&mut app, &ctx);
    let new = app.sheet().links[0].display_style(app.edit().doc());
    assert_eq!(new, old);
}

#[test]
fn logical_registration_preserves_a_format_only_definition() {
    check_registration_preserves_format(Relation::Network);
}

#[test]
fn physical_registration_preserves_a_format_only_definition() {
    check_registration_preserves_format(Relation::Physical);
}

#[test]
fn changing_only_the_pattern_keeps_the_inherited_vlan_in_the_draft() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let p = Preset {
        id: Id::new_v4(),
        category: Category::Network,
        name: "管理用".into(),
        attrs: [("vlan".into(), "450".into())].into(),
        ..Default::default()
    };
    assert!(app.exec(Command::AddPreset { preset: p.clone() }));
    app.start_connection(p.id);
    let (at, _) = wire_points(&app, &a, &b);
    click(&mut app, &ctx, at);
    assert_eq!(app.view.wire, Some(a));
    wire_details(&mut app, &ctx);
    click_label(&mut app, &ctx, "破線", left_diagram);
    open_definitions(&mut app, &ctx);
    let t = definition_table(&app);
    assert_eq!(t.additions[0].style.dashed, Some(true));
    assert_eq!(t.additions[0].attribute("vlan"), Some("450"));
    assert_eq!(t.additions[0].name, "管理用");
}

#[test]
fn wiring_from_a_named_alias_focuses_it_among_identical_lines() {
    let (mut app, ctx, _) = wire_fixture();
    let mut preset = app
        .edit()
        .doc()
        .presets
        .iter()
        .find(|p| p.name == "10GbE")
        .unwrap()
        .clone();
    preset.name = "社内用".into();
    preset.id = Id::new_v4();
    let id = preset.id;
    assert!(app.exec(Command::AddPreset { preset }));
    app.start_connection(id);
    open_definitions(&mut app, &ctx);
    assert_eq!(definition_table(&app).active, id);
}

#[test]
fn editing_a_breakout_input_pattern_keeps_the_output_style() {
    for (pattern, register) in [("太線", false), ("破線", false), ("破線", true)] {
        let (mut app, ctx, _) = wire_fixture();
        let cable = Breakout::new(pt(30, 20), Side::Bottom, 2, "50GbE", "25GbE").unwrap();
        assert!(app.exec(Command::AddBreakout { cable }));
        let before = app.edit().snapshot();
        let styles = |app: &App| app.sheet().breakouts[0].display_styles(app.edit().doc());
        let (_, old) = styles(&app);
        open_definitions(&mut app, &ctx);
        click_label(&mut app, &ctx, "50GbE", |p| p.x > 300.);
        edit_used_pattern(&mut app, &ctx, pattern);
        definition_table_mut(&mut app).used[0].draft.style.stroke = Some("#123456".into());
        if register {
            click_label(&mut app, &ctx, "文書に登録", |p| p.x > 300.);
        }
        apply_definition_edits(&mut app, &ctx);
        let (input, output) = styles(&app);
        assert_eq!(input.stroke.as_deref(), Some("#123456"));
        assert_eq!(input.dashed.unwrap_or(false), pattern == "破線");
        assert_eq!(input.width.unwrap() >= 4, pattern == "太線");
        assert_eq!(output.width, old.width);
        assert_eq!(output.stroke, old.stroke);
        assert_eq!(output.dashed.unwrap_or(false), old.dashed.unwrap_or(false));
        app.history(false);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn a_selected_breakout_opens_physical_definitions_even_on_the_logical_tab() {
    let (mut app, ctx, _) = wire_fixture();
    let cable = Breakout::new(pt(30, 20), Side::Bottom, 2, "50GbE", "25GbE").unwrap();
    let id = cable.id;
    assert!(app.exec(Command::AddBreakout { cable }));
    app.switch_mode(&ctx, Mode::Logical);
    app.objects(vec![id], None);
    draw_ui(&mut app, &ctx, vec![]);
    open_definitions(&mut app, &ctx);
    assert_eq!(definition_table(&app).category, Category::Physical);
}

#[test]
fn deleting_the_active_definition_in_the_wizard_keeps_the_wire_as_a_local_setting() {
    let (mut app, ctx, [a, b, ..]) = wire_fixture();
    choose_wire(&mut app, &ctx, "10GbE");
    let preset = app.wire_definition().unwrap().clone();
    let before = app.edit().snapshot();
    let (at, _) = wire_points(&app, &a, &b);
    click(&mut app, &ctx, at);
    assert_eq!(app.view.wire, Some(a.clone()));
    open_definitions(&mut app, &ctx);
    click_label(&mut app, &ctx, "削除", |p| p.x > 300.);
    apply_definition_edits(&mut app, &ctx);
    assert_eq!(app.view.wire.as_ref(), Some(&a));
    assert!(app.lib.style.is_none() && app.edit().doc().preset(preset.id).is_err());
    draw_ui(&mut app, &ctx, vec![]);
    let (_, end) = wire_points(&app, &a, &b);
    click(&mut app, &ctx, end);
    let link = &app.sheet().links[0];
    assert_eq!((&link.start, &link.end), (&a, &b));
    assert_eq!(link.relation, Relation::Physical);
    assert_eq!(link.preset, None);
    assert_eq!(link.attrs["speed"], "10GbE");
    assert_eq!(link.style.stroke, preset.preview_style().stroke);
    app.history(false);
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn registering_a_wire_accepts_fullwidth_vlan_digits_from_the_sidebar() {
    let (mut app, ctx, _) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    type_network_input(&mut app, &ctx, "VLAN ID", "３１７");
    open_definitions(&mut app, &ctx);
    let before = app.edit().doc().presets.len();
    click_label(&mut app, &ctx, "登録", |p| p.x > 300.);
    assert_eq!(app.edit().doc().presets.len(), before + 1);
    assert_eq!(
        app.edit().doc().presets.last().unwrap().attrs["vlan"],
        "317"
    );
}

#[test]
fn the_wizard_matches_a_vlan_with_leading_zeroes_to_its_saved_row() {
    let (mut app, ctx, _) = wire_fixture();
    app.switch_mode(&ctx, Mode::Logical);
    let p = Preset {
        id: Id::new_v4(),
        category: Category::Network,
        name: "VLAN 317".into(),
        attrs: [("vlan".into(), "317".into())].into(),
        ..Default::default()
    };
    let id = p.id;
    assert!(app.exec(Command::AddPreset { preset: p }));
    click_label(&mut app, &ctx, "線を引く", left_diagram);
    type_network_input(&mut app, &ctx, "VLAN ID", "0317");
    open_definitions(&mut app, &ctx);
    let active = definition_table(&app).active;
    assert_eq!(active, id);
}

#[test]
fn retyping_the_same_vlan_in_the_inspector_keeps_a_local_subnet_and_history() {
    for saved in [false, true] {
        let (mut app, ctx, [a, b, ..]) = wire_fixture();
        app.switch_mode(&ctx, Mode::Logical);
        let mut wire = Link::new(a, b);
        wire.relation = Relation::Network;
        wire.attrs.insert("subnet".into(), "192.0.2.0/24".into());
        if saved {
            let mut preset = net_fixture::network("保守");
            preset.attrs = [
                ("vlan".into(), "317".into()),
                ("subnet".into(), "198.51.100.0/24".into()),
            ]
            .into();
            wire.preset = Some(preset.id);
            assert!(app.exec(Command::AddPreset { preset }));
        } else {
            wire.attrs.insert("vlan".into(), "317".into());
        }
        let target = wire.id;
        assert!(app.exec(Command::AddLink { link: wire }));
        app.objects(vec![target], None);
        let before = app.edit().snapshot();
        let serial = app.edit().serial();
        let value = label_position(&mut app, &ctx, "VLAN ID", |p| p.x > 1150.);
        click(&mut app, &ctx, value + vec2(78., 0.));
        draw_ui(
            &mut app,
            &ctx,
            vec![
                pressed(eg::Key::A, eg::Modifiers::COMMAND),
                eg::Event::Text("０３１７".into()),
                pressed(eg::Key::Enter, Default::default()),
            ],
        );
        draw_ui(&mut app, &ctx, vec![]);
        assert_eq!(
            app.sheet().link(target).unwrap().attrs["subnet"],
            "192.0.2.0/24"
        );
        assert_eq!(app.edit().serial(), serial);
        assert_eq!(app.edit().snapshot(), before);
        assert!(!ctx.wants_keyboard_input());
        let next = pt(24, 16);
        let pos = app.view.map.unwrap().point(next);
        click(&mut app, &ctx, pos);
        assert_eq!(app.cursor, next);
    }
}

#[test]
fn retyping_the_same_vlan_in_the_sidebar_keeps_the_subnet_on_the_next_wire() {
    for parts in [
        &["０３１７"][..],
        &["0", "3", "1", "7"][..],
        &["3", "1", "8"][..],
    ] {
        let (mut app, ctx, [a, b, c, d]) = wire_fixture();
        app.switch_mode(&ctx, Mode::Logical);
        let mut wire = Link::new(a, b);
        wire.relation = Relation::Network;
        wire.attrs = [
            ("vlan".into(), "317".into()),
            ("subnet".into(), "192.0.2.0/24".into()),
        ]
        .into();
        assert!(app.exec(Command::AddLink { link: wire }));
        wire_menu(&mut app, &ctx);
        click_label(&mut app, &ctx, "192.0.2.0/24", |p| p.x < 240.);
        wire_details(&mut app, &ctx);
        let at = label_position(&mut app, &ctx, "VLAN ID", left_diagram);
        click(&mut app, &ctx, at + vec2(65., 0.));
        draw_ui(
            &mut app,
            &ctx,
            vec![pressed(eg::Key::A, eg::Modifiers::COMMAND)],
        );
        for part in parts {
            draw_ui(&mut app, &ctx, vec![eg::Event::Text((*part).into())]);
        }
        draw_ui(
            &mut app,
            &ctx,
            vec![pressed(eg::Key::Enter, Default::default())],
        );
        let (from, to) = wire_points(&app, &c, &d);
        click(&mut app, &ctx, from);
        click(&mut app, &ctx, to);
        let next = &app.sheet().links[1];
        if parts == ["3", "1", "8"] {
            assert_eq!(next.attrs["vlan"], "318");
            assert!(!next.attrs.contains_key("subnet"));
        } else {
            assert_eq!(next.attrs["vlan"], "317");
            assert_eq!(next.attrs["subnet"], "192.0.2.0/24");
        }
    }
}
