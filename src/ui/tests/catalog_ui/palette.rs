use super::*;
use std::collections::HashSet;

#[test]
fn rough_groups_can_be_opened_from_the_menu_or_heading_and_placed() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.switch_mode(&ctx, Mode::Rough);
    let groups = app.catalog.equipment_groups(&app.catalog.all, Mode::Rough);
    assert_eq!(
        groups
            .iter()
            .map(|(name, rows)| (*name, rows.len()))
            .collect::<Vec<_>>(),
        [
            ("利用者・端末", 8),
            ("ネットワーク", 40),
            ("認証・セキュリティ", 15),
            ("サーバー・仮想化", 10),
            ("ストレージ", 13),
            ("アプリ・データ", 25),
            ("運用・開発", 13),
            ("拠点・設備", 12),
        ]
    );
    assert_eq!(
        groups
            .iter()
            .flat_map(|(_, ps)| ps.iter().map(|p| p.id()))
            .collect::<HashSet<_>>()
            .len(),
        136
    );
    label_position(&mut app, &ctx, "端末", left_diagram);
    label_position(&mut app, &ctx, "スイッチ", left_diagram);
    click_label(&mut app, &ctx, "種類で探す", left_diagram);
    click_label(&mut app, &ctx, "運用・開発", |p| p.x < 460.);
    label_position(&mut app, &ctx, "ログ管理", left_diagram);
    click_label(&mut app, &ctx, "運用・開発", left_diagram);
    // Let the closing animation finish before checking the clipped rows.
    for _ in 0..12 {
        draw_ui(&mut app, &ctx, vec![]);
    }
    assert!(!left_text(&mut app, &ctx).iter().any(|t| t == "ログ管理"));
    click_label(&mut app, &ctx, "運用・開発", left_diagram);
    click_label(&mut app, &ctx, "監視", left_diagram);
    let at = app.view.map.unwrap().point(pt(3, 3));
    click(&mut app, &ctx, at);
    assert_eq!(app.sheet().shapes[0].icon, "monitoring");
    app.history(false);
    assert!(app.sheet().empty());
}

#[test]
fn rough_search_and_old_favorites_keep_their_icon_ids() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.switch_mode(&ctx, Mode::Rough);
    let saved = "ff3f9638-67cd-5b43-8806-315b174af122";
    app.prefs.favorites.push(format!("part/{saved}"));
    click_label(&mut app, &ctx, "★", left_diagram);
    let at = label_position(&mut app, &ctx, "スイッチ", left_diagram);
    let to = app.view.map.unwrap().point(pt(2, 2));
    drag_between(&mut app, &ctx, at, to);
    assert_eq!(app.sheet().shapes[0].part.unwrap().to_string(), saved);
    click_label(&mut app, &ctx, "図形・機器・配線を検索", left_diagram);
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("ＷＬＣ".into())]);
    click_label(&mut app, &ctx, "無線コントローラー", left_diagram);
    let at = app.view.map.unwrap().point(pt(13, 2));
    click(&mut app, &ctx, at);
    assert_eq!(app.sheet().shapes[1].icon, "wlc");
    assert_eq!(app.sheet().shapes[0].icon, "switch");
}

#[test]
fn saved_assemblies_keep_their_favorite_when_stock_icon_aliases_change() {
    let dir = tempdir().unwrap();
    let (app, _) = isolated(dir.path());
    let icon = |alias: &str| {
        app.catalog
            .all
            .parts
            .iter()
            .find(|p| p.aliases.first().is_some_and(|a| a == alias))
            .unwrap()
            .id()
    };
    let cloud = icon("icon-cloud");
    let server = icon("icon-server");
    let mut old = app.catalog.all.subset(&[cloud, server]).unwrap();
    for p in &mut old.parts {
        p.aliases.truncate(2);
        p.aliases.push("アイコン".into());
        if p.id() == cloud {
            p.category = "利用者・拠点".into();
        }
    }
    let mut editor = Editor::new();
    for (i, p) in old.parts.iter().enumerate() {
        editor
            .apply(&[Command::PlacePart {
                part: Box::new(p.clone()),
                at: Some(pt(2 + i as i32 * 10, 2)),
                parent: None,
            }])
            .unwrap();
    }
    let ids = editor
        .sheet()
        .shapes
        .iter()
        .map(|s| s.id)
        .collect::<Vec<_>>();
    let custom =
        parts::Part::capture(editor.doc(), editor.sheet().id, &ids, "拠点の接続", "自作").unwrap();
    let favorite = custom.id();
    old.parts.push(custom);
    let path = app.local.parts_path().unwrap();
    storage::Lease::acquire(&path)
        .unwrap()
        .save_library(&old, None)
        .unwrap();
    let (mut reopened, ctx) = isolated(dir.path());
    assert!(reopened.catalog.all.get(favorite).is_some());
    reopened
        .apply_library(&LibraryAction::Import(old.clone()))
        .unwrap();
    assert_eq!(
        reopened.catalog.all.parts.len(),
        app.catalog.all.parts.len() + 1
    );
    reopened.switch_mode(&ctx, Mode::Rough);
    reopened.prefs.favorites.push(format!("part/{favorite}"));
    click_label(&mut reopened, &ctx, "★", left_diagram);
    click_label(&mut reopened, &ctx, "拠点の接続", left_diagram);
    let at = reopened.view.map.unwrap().point(pt(3, 3));
    click(&mut reopened, &ctx, at);
    assert_eq!(reopened.sheet().shapes.len(), 2);
    for id in [cloud, server] {
        assert!(reopened.sheet().shapes.iter().any(|s| s.part == Some(id)));
    }
    assert_eq!(Collection::read(&path).unwrap(), old);
}

#[test]
fn vendor_packs_import_once_and_personal_terms_survive() {
    let dir = tempdir().unwrap();
    let (mut app, _) = isolated(dir.path());
    let mut old = Collection::default();
    for (_, data) in parts::ICON_LIBRARIES {
        old.parts.extend(Collection::decode(data).unwrap().parts);
    }
    app.apply_library(&LibraryAction::Import(old.clone()))
        .unwrap();
    assert_eq!(app.catalog.all.parts.len(), app.catalog.standard);
    for p in &mut old.parts {
        p.aliases.push("個人用の別名".into());
    }
    app.apply_library(&LibraryAction::Import(old.clone()))
        .unwrap();
    let (reopened, _) = isolated(dir.path());
    let copies = &reopened.catalog.all.parts[reopened.catalog.standard..];
    assert_eq!(copies.len(), old.parts.len());
    for (p, original) in copies.iter().zip(old.parts) {
        assert_eq!(p.aliases, original.aliases);
        assert_ne!(p.id(), original.id());
    }
}

#[test]
fn importing_personal_icon_aliases_or_artwork_preserves_both_versions() {
    let dir = tempdir().unwrap();
    let (mut app, _) = isolated(dir.path());
    let original = app
        .catalog
        .generic()
        .iter()
        .find(|p| p.name() == "クラウド" && p.uses == [parts::DiagramUse::Rough])
        .unwrap()
        .clone();
    for change_alias in [true, false] {
        let mut lib = app.catalog.all.subset(&[original.id()]).unwrap();
        let edited = &mut lib.parts[0];
        if change_alias {
            edited.aliases.push("自社クラウド".into());
        } else {
            edited.drawing.shapes[0].icon = "site".into();
        }
        let action = LibraryAction::Import(lib);
        app.apply_library(&action).unwrap();
        app.apply_library(&action).unwrap();
    }
    let (app, _) = isolated(dir.path());
    assert_eq!(app.catalog.all.get(original.id()), Some(&original));
    let copies = &app.catalog.all.parts[app.catalog.standard..];
    assert_eq!(copies.len(), 2);
    assert!(copies.iter().any(|p| p.matches("自社クラウド")));
    assert!(copies.iter().any(|p| p.drawing.shapes[0].icon == "site"));
}

#[test]
fn rough_picker_search_is_local_and_changes_only_the_device_symbol() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    let mut s = Shape::new(Kind::Device, "境界ルーター", rect(3, 4, 15, 7));
    s.icon = "router".into();
    assert!(app.exec(Command::AddShape { shape: s.clone() }));
    app.objects(vec![s.id], None);
    let right = |p: Pos2| p.x > 1100. && p.y > 94.;
    click_label(&mut app, &ctx, "アイコン", right);
    click_label(&mut app, &ctx, "ルーター", right);
    click_label(&mut app, &ctx, "アイコンを検索", right);
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("ＶＰＮ　ＧＷ".into())]);
    click_label(&mut app, &ctx, "VPN ゲートウェイ", right);
    s.icon = "vpn".into();
    assert_eq!(app.sheet().shape(s.id).unwrap(), &s);
    assert!(app.lib.query.is_empty());
    assert!(!eg::Popup::is_any_open(&ctx));
    click_label(&mut app, &ctx, "VPN ゲートウェイ", right);
    label_position(&mut app, &ctx, "利用者", right);
    click_label(&mut app, &ctx, "アイコン集", right);
    draw_ui(
        &mut app,
        &ctx,
        vec![eg::Event::Text("ブイエムウェア".into())],
    );
    click_label(&mut app, &ctx, "VMware", right);
    label_position(&mut app, &ctx, "アイコンを検索", right);
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("Ｔ０".into())]);
    click_label(&mut app, &ctx, "NSX Tier-0", right);
    s.icon = "vmware:nsx-tier0".into();
    assert_eq!(app.sheet().shape(s.id).unwrap(), &s);
    app.history(false);
    s.icon = "vpn".into();
    assert_eq!(app.sheet().shape(s.id).unwrap(), &s);
    click_label(&mut app, &ctx, "VPN ゲートウェイ", right);
    label_position(&mut app, &ctx, "すべて", right);
    label_position(&mut app, &ctx, "利用者", right);
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Escape, Default::default())],
    );
    app.history(false);
    assert_eq!(app.sheet().shape(s.id).unwrap().icon, "router");
}

#[test]
fn a_saved_logical_part_still_drags_from_favorites_and_product_search_stays_local() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    let svi = app
        .catalog
        .generic()
        .iter()
        .find(|p| p.name() == "VLAN インターフェース")
        .unwrap()
        .id();
    assert_eq!(
        app.catalog.source(app.catalog.all.get(svi).unwrap()),
        "標準"
    );
    app.prefs.favorites.push(format!("part/{svi}"));
    app.switch_mode(&ctx, Mode::Physical);
    click_label(&mut app, &ctx, "★", left_diagram);
    let at = label_position(&mut app, &ctx, "VLAN インターフェース", left_diagram);
    let to = app.view.map.unwrap().point(pt(4, 4));
    drag_between(&mut app, &ctx, at, to);
    assert_eq!(app.sheet().shapes[0].part, Some(svi));
    app.history(false);
    app.switch_mode(&ctx, Mode::Table);
    click_label(&mut app, &ctx, "部品集", left_diagram);
    click_label(&mut app, &ctx, "製品", left_diagram);
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("unknown".into())]);
    label_position(&mut app, &ctx, "該当する製品がありません", |p| p.x < 360.);
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Escape, Default::default())],
    );
    label_position(&mut app, &ctx, "Hyper-V ホスト", left_diagram);
    assert!(!eg::Popup::is_any_open(&ctx));
    assert_eq!(app.lib.home.components.product, ProductFilter::All);
    assert!(app.lib.query.is_empty() && app.sheet().empty());
}

#[test]
fn device_additions_survive_save_and_undo_from_both_palettes() {
    for (mode, category, device, addition) in [
        (
            Mode::Logical,
            "ネットワーク機器",
            "L3 スイッチ",
            "VLAN インターフェース",
        ),
        (Mode::Logical, "ネットワーク機器", "L3 スイッチ", "VRF"),
        (Mode::Physical, "サーバー", "サーバー", "HBA"),
    ] {
        let dir = tempdir().unwrap();
        let (mut app, ctx) = isolated(dir.path());
        app.switch_mode(&ctx, mode);
        click_label(&mut app, &ctx, "種類で探す", left_diagram);
        click_label(&mut app, &ctx, category, |p| p.x < 420.);
        click_label(&mut app, &ctx, device, left_diagram);
        let at = app.view.map.unwrap().point(pt(2, 2));
        click(&mut app, &ctx, at);
        let host = app.single().unwrap();
        let before = app.edit().snapshot();
        let inspector = |p: Pos2| p.x > 850. && p.y > 100.;
        click_label(&mut app, &ctx, "部品を追加", inspector);
        click_label(&mut app, &ctx, addition, inspector);
        let child = app.sheet().children(host).next().unwrap();
        assert_eq!(
            app.catalog.all.get(child.part.unwrap()).unwrap().name(),
            addition
        );
        let path = dir.path().join("構成.ncad");
        app.ws.save_as(&path, None).unwrap();
        assert_eq!(&storage::read(&path).unwrap().0, app.edit().doc());
        app.history(false);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn product_search_preserves_diagram_counts_and_recovers_from_an_empty_filter() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.switch_mode(&ctx, Mode::Table);
    select_home_diagram(&mut app, &ctx, "論理");
    click_label(&mut app, &ctx, "製品", left_diagram);
    for count in ["18 件", "7 件", "6 件", "3 件", "2 件"] {
        label_position(&mut app, &ctx, count, |p| p.x < 310.);
    }
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("hyperv".into())]);
    assert!(app.lib.query.is_empty());
    assert_eq!(app.lib.product_query, "hyperv");
    assert!(
        !labels_in(&mut app, &ctx, left_diagram)
            .iter()
            .any(|l| l == "ONTAP")
    );
    let row = label_position(&mut app, &ctx, "6 件", |p| p.x < 310.);
    click_label(&mut app, &ctx, "Hyper-V", |p| {
        p.x < 310. && (p.y - row.y).abs() < 2.
    });
    let product = ProductFilter::Product("Microsoft Hyper-V");
    assert_eq!(app.lib.home.templates.product, product);
    click_label(&mut app, &ctx, "製品", left_diagram);
    assert!(app.lib.product_query.is_empty());
    click_label(&mut app, &ctx, "すべて", |p| p.x < 310. && p.y > 320.);
    assert_eq!(app.lib.home.templates.product, ProductFilter::All);
    assert_eq!(app.lib.home.diagram, Some(parts::DiagramUse::Logical));
    label_position(&mut app, &ctx, "L3 スイッチと VLAN", left_diagram);
    click_label(&mut app, &ctx, "製品", left_diagram);
    let row = label_position(&mut app, &ctx, "6 件", |p| p.x < 310.);
    click_label(&mut app, &ctx, "Hyper-V", |p| {
        p.x < 310. && (p.y - row.y).abs() < 2.
    });
    assert_eq!(
        app.lib.home.templates.product, product,
        "reopening the picker before changing the diagram"
    );
    select_home_diagram(&mut app, &ctx, "物理");
    assert_eq!(app.lib.home.templates.product, product);
    click_label(&mut app, &ctx, "製品を「すべて」に戻す", left_diagram);
    click_label(&mut app, &ctx, "製品", left_diagram);
    label_position(&mut app, &ctx, "10 件", |p| p.x < 310.);
    click_label(&mut app, &ctx, "ONTAP", |p| p.x < 310.);
    click_label(&mut app, &ctx, "FAS8700 と DS224C 3 段", left_diagram);
    assert!(matches!(app.tool, Tool::Part(_)));
    assert!(app.sheet().empty());
}

#[test]
fn home_lists_keep_independent_scroll_positions_when_switching_or_placing() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.switch_mode(&ctx, Mode::Table);
    let scroll_down = |app: &mut App| {
        for _ in 0..8 {
            draw_ui(
                app,
                &ctx,
                vec![
                    eg::Event::PointerMoved(pos2(98., 480.)),
                    eg::Event::MouseWheel {
                        unit: eg::MouseWheelUnit::Point,
                        delta: vec2(0., -450.),
                        modifiers: Default::default(),
                    },
                ],
            );
        }
        for _ in 0..18 {
            draw_ui(app, &ctx, vec![]);
        }
    };
    scroll_down(&mut app);
    let last = label_position(&mut app, &ctx, "分散スイッチ構成", left_diagram);
    click(&mut app, &ctx, last);
    click_label(&mut app, &ctx, "部品集", left_diagram);
    let host = label_position(&mut app, &ctx, "Hyper-V ホスト", left_diagram);
    let labels = labels_in(&mut app, &ctx, left_diagram);
    assert!(!labels.iter().any(|t| t == "1P"));
    assert!(labels.iter().any(|t| t == "Hyper-V・vSphere"));
    click(&mut app, &ctx, host);
    let at = app.view.map.unwrap().point(pt(2, 2));
    click(&mut app, &ctx, at);
    assert!(!app.sheet().empty());
    assert_eq!(
        host,
        label_position(&mut app, &ctx, "Hyper-V ホスト", left_diagram)
    );
    click_label(&mut app, &ctx, "構成テンプレート", left_diagram);
    assert_eq!(
        last,
        label_position(&mut app, &ctx, "分散スイッチ構成", left_diagram)
    );
    assert_eq!(app.tool, Tool::Select);
    app.history(false);
    assert!(app.sheet().empty());
}

#[test]
fn equipment_has_every_eligible_id_once_in_display_order() {
    let catalog = Catalog::default();
    for (mode, expected) in [
        (
            Mode::Physical,
            &[
                ("ネットワーク機器", 8),
                ("回線・無線", 3),
                ("サーバー", 3),
                ("端末", 2),
                ("ストレージ機器", 4),
                ("NIC・HBA・増設カード", 5),
                ("SAS 部品", 3),
                ("ラック・電源", 5),
            ][..],
        ),
        (
            Mode::Logical,
            &[
                ("ネットワーク機器", 5),
                ("論理 IF・VRF", 4),
                ("回線・無線", 2),
                ("サーバー・端末", 2),
                ("仮想化", 4),
                ("ストレージ接続", 3),
                ("ボリューム・共有", 5),
                ("DB・バックアップ", 3),
                ("クラウド", 5),
            ][..],
        ),
    ] {
        let groups = catalog.equipment_groups(&catalog.all, mode);
        let counts: Vec<_> = groups
            .iter()
            .map(|(name, items)| (*name, items.len()))
            .collect();
        assert_eq!(counts, expected);
        let ids: HashSet<_> = groups
            .iter()
            .flat_map(|(_, items)| items.iter().map(|p| p.id()))
            .collect();
        let eligible: HashSet<_> = catalog
            .generic()
            .iter()
            .filter(|p| !p.is_template() && p.uses.iter().any(|&u| Mode::from(u) == mode))
            .map(|p| p.id())
            .collect();
        assert_eq!(ids.len(), 33);
        assert_eq!(ids, eligible);
        let names = |i: usize| groups[i].1.iter().map(|p| p.name()).collect::<Vec<_>>();
        if mode == Mode::Physical {
            assert_eq!(
                &names(0)[..3],
                ["スイッチ", "24ポートスイッチ", "48ポートスイッチ"]
            );
            assert!(names(2).contains(&"NIC・HBA 搭載サーバー"));
            assert_eq!(&names(5)[..3], ["NIC", "4ポート NIC", "HBA"]);
        } else {
            assert_eq!(
                names(1),
                ["VLAN インターフェース", "VRF", "ホスト NIC", "仮想 NIC"]
            );
        }
    }
}

#[test]
fn templates_cross_product_boundaries_and_shared_components_count_once() {
    use ProductFilter::*;
    use parts::DiagramUse::*;
    let catalog = Catalog::default();
    let hyper = Product("Microsoft Hyper-V");
    let ontap = Product("NetApp ONTAP");
    let vsphere = Product("VMware vSphere");
    for (diagram, expected) in [
        (
            None,
            vec![
                (All, 30),
                (Standard, 18),
                (hyper, 6),
                (ontap, 4),
                (vsphere, 2),
            ],
        ),
        (Some(Rough), vec![(All, 2), (Standard, 2)]),
        (Some(Physical), vec![(All, 10), (Standard, 9), (ontap, 1)]),
        (
            Some(Logical),
            vec![
                (All, 18),
                (Standard, 7),
                (hyper, 6),
                (ontap, 3),
                (vsphere, 2),
            ],
        ),
    ] {
        let groups = catalog.home_groups(&catalog.all, HomeSection::Templates, diagram);
        let counts: Vec<_> = groups
            .iter()
            .map(|(origin, rows)| (*origin, rows.len()))
            .collect();
        assert_eq!(counts, expected);
        assert!(groups[0].1.iter().all(|p| p.is_template()));
    }
    let groups = catalog.home_groups(&catalog.all, HomeSection::Components, Some(Physical));
    let counts: Vec<_> = groups
        .iter()
        .map(|(origin, rows)| (*origin, rows.len()))
        .collect();
    assert_eq!(counts, [(All, 46), (hyper, 10), (ontap, 23), (vsphere, 15)]);
    let ids: HashSet<_> = groups[0].1.iter().map(|p| p.id()).collect();
    assert_eq!(ids.len(), 46);
    assert!(groups[0].1.iter().all(|p| !p.is_template()));
    for name in ["仮想マシン", "仮想 NIC"] {
        let part = catalog
            .generic()
            .iter()
            .find(|p| p.name() == name && p.uses.contains(&Logical))
            .unwrap();
        assert!(ids.contains(&part.id()));
        assert!(groups[1].1.contains(&part) && groups[3].1.contains(&part));
    }
}

#[test]
fn logical_interfaces_are_reachable_outside_the_device_group_and_survive_a_search() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.switch_mode(&ctx, Mode::Logical);
    let labels = labels_in(&mut app, &ctx, left_diagram);
    assert!(labels.iter().any(|l| l == "ネットワーク機器"), "{labels:?}");
    click_label(&mut app, &ctx, "種類で探す", left_diagram);
    click_label(&mut app, &ctx, "論理 IF・VRF", |p| p.x < 450.);
    let svi = label_position(&mut app, &ctx, "VLAN インターフェース", left_diagram);
    let vrf = label_position(&mut app, &ctx, "VRF", left_diagram);
    assert!(svi.y < vrf.y);
    for (at, role) in [(svi, LogicalRole::Interface), (vrf, LogicalRole::Vrf)] {
        click(&mut app, &ctx, at);
        let point = app.view.map.unwrap().point(pt(2, 2));
        click(&mut app, &ctx, point);
        assert_eq!(app.sheet().shapes[0].logical_role, Some(role));
        app.history(false);
        assert!(app.sheet().empty());
    }
    click(&mut app, &ctx, svi);
    assert!(
        matches!(app.tool, Tool::Part(id) if app.catalog.all.get(id).unwrap().name() == "VLAN インターフェース")
    );
    app.lib.query = "VRF".into();
    click_label(&mut app, &ctx, "VRF", left_diagram);
    assert!(matches!(app.tool, Tool::Part(id) if app.catalog.all.get(id).unwrap().name() == "VRF"));
    app.lib.query.clear();
    click_label(&mut app, &ctx, "機器を置く", left_diagram);
    assert!(
        !labels_in(&mut app, &ctx, left_diagram)
            .iter()
            .any(|l| l == "VRF")
    );
    click_label(&mut app, &ctx, "機器を置く", left_diagram);
    label_position(&mut app, &ctx, "VRF", left_diagram);
    app.switch_mode(&ctx, Mode::Physical);
    label_position(&mut app, &ctx, "24ポートスイッチ", left_diagram);
    assert!(app.sheet().empty());
}

#[test]
fn equipment_search_matches_new_and_original_classifications_and_aliases_once() {
    let catalog = Catalog::default();
    for (query, name) in [
        ("論理 IF・VRF", "VRF"),
        ("ネットワーク", "VRF"),
        ("SVI", "VLAN インターフェース"),
        ("VLANIF", "VLAN インターフェース"),
        ("NIC・HBA・増設カード", "4ポート NIC"),
        ("サーバー", "HBA"),
        ("ストレージ機器", "ディスクシェルフ"),
        ("ディスクシェルフ・SAS", "ディスクシェルフ"),
        ("ボリューム・共有 LUN", "LUN"),
    ] {
        let id = catalog
            .generic()
            .iter()
            .find(|p| p.name() == name)
            .unwrap()
            .id();
        let hits = catalog.search(&catalog.all, query);
        assert_eq!(
            hits.iter().filter(|(p, _)| p.id() == id).count(),
            1,
            "{query}"
        );
    }
}

#[test]
fn home_has_two_peer_lists_and_moves_shape_counts_to_the_preview() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.switch_mode(&ctx, Mode::Table);
    let labels = labels_in(&mut app, &ctx, left_diagram);
    assert!(labels.iter().any(|l| l == "部品集"), "{labels:?}");
    let heading = label_position(&mut app, &ctx, "構成テンプレート", left_diagram);
    let parts = label_position(&mut app, &ctx, "部品集", left_diagram);
    assert!((heading.y - parts.y).abs() < 2.);
    assert!(
        !labels
            .iter()
            .any(|l| matches!(l.as_str(), "まとめて置く" | "個別に置く"))
    );
    select_home_diagram(&mut app, &ctx, "論理");
    let labels = labels_in(&mut app, &ctx, left_diagram);
    assert!(labels.iter().any(|s| s == "L3 スイッチと VLAN"));
    let at = label_position(&mut app, &ctx, "L3 スイッチと VLAN", left_diagram);
    ctx.style_mut(|style| style.interaction.tooltip_delay = 0.);
    // egui suppresses hover hints if the last pointer movement was within 100 ms of a click.
    for _ in 0..8 {
        draw_ui(&mut app, &ctx, vec![]);
    }
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(at)]);
    assert!((0..15).any(|_| {
        labels_in(&mut app, &ctx, |_| true)
            .iter()
            .any(|s| s == "8 図形    6 接続")
    }));
    label_position(&mut app, &ctx, "標準    ·    論理構成図", |_| true);
    assert!(!labels.iter().any(|s| s.ends_with('点')), "{labels:?}");
    click_label(&mut app, &ctx, "製品", left_diagram);
    click_label(&mut app, &ctx, "Hyper-V", |p| p.x < 340.);
    click_label(&mut app, &ctx, "外部（管理共有＋SET）", left_diagram);
    let template = app.tool;
    assert!(matches!(template, Tool::Part(id) if app.catalog.all.get(id).unwrap().is_template()));
    click_label(&mut app, &ctx, "部品集", left_diagram);
    assert!(!matches!(app.tool, Tool::Part(_)));
    click_label(&mut app, &ctx, "製品", left_diagram);
    click_label(&mut app, &ctx, "ONTAP", |p| p.x < 340.);
    click_label(&mut app, &ctx, "ONTAP クラスター", left_diagram);
    let component = app.tool;
    assert!(matches!(component, Tool::Part(id) if !app.catalog.all.get(id).unwrap().is_template()));
    click_label(&mut app, &ctx, "構成テンプレート", left_diagram);
    label_position(&mut app, &ctx, "外部（管理共有＋SET）", left_diagram);
    assert!(
        !labels_in(&mut app, &ctx, left_diagram)
            .iter()
            .any(|l| l == "L3 スイッチと VLAN")
    );
    assert_eq!(app.tool, Tool::Select);
    assert_eq!(
        template,
        Tool::Part(app.lib.home.templates.selected.unwrap())
    );
    assert_eq!(
        component,
        Tool::Part(app.lib.home.components.selected.unwrap())
    );
    click_label(&mut app, &ctx, "部品集", left_diagram);
    label_position(&mut app, &ctx, "ONTAP クラスター", left_diagram);
    assert!(app.sheet().empty());
}

#[test]
fn every_icon_pack_respects_the_same_narrow_panel_width() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.switch_mode(&ctx, Mode::Rough);
    let mut widths = vec![];
    for (source, _) in app.catalog.icon_sources() {
        app.lib.icon_pack = match source {
            ProductFilter::Product(name) => Some(name),
            _ => None,
        };
        for _ in 0..4 {
            draw_ui_size(&mut app, &ctx, vec2(900., 600.), vec![]);
        }
        widths.push((source.name(), app.view.map.unwrap().point(pt(0, 0)).x));
    }
    assert!(
        widths.iter().all(|(_, x)| (*x - widths[0].1).abs() < 1.),
        "{widths:?}"
    );
}

#[test]
fn cisco_menu_is_grouped_and_stackwise_places_a_single_stack() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.switch_mode(&ctx, Mode::Rough);
    click_label(&mut app, &ctx, "アイコン集", left_diagram);
    let mut last = 0.;
    for label in [
        "クラウド",
        "AWS",
        "Microsoft Azure",
        "Google Cloud",
        "Oracle Cloud (OCI)",
        "製品別",
        "Cisco",
        "Microsoft",
        "NetApp",
        "VMware",
    ] {
        let at = label_position(&mut app, &ctx, label, |p| p.x < 480.);
        assert!(at.y > last, "{label}");
        last = at.y;
    }
    click_label(&mut app, &ctx, "Cisco", |p| p.x < 480.);
    let top = label_position(&mut app, &ctx, "Catalyst", left_diagram);
    let stack = label_position(&mut app, &ctx, "StackWise（スタック）", left_diagram);
    let next = label_position(&mut app, &ctx, "Nexus", left_diagram);
    assert!(top.y < stack.y && stack.y < next.y);
    assert!(!app.view.inspector_open);
    click(&mut app, &ctx, stack);
    let pos = app.view.map.unwrap().point(pt(2, 2));
    click(&mut app, &ctx, pos);
    let shape = &app.sheet().shapes[0];
    assert_eq!(shape.icon, "cisco:stackwise");
    assert_eq!(shape.name, "StackWise（スタック）");
    assert!(shape.ports.is_empty() && app.sheet().links.is_empty());
    app.history(false);
    assert!(app.sheet().empty());
}

#[test]
fn vendor_icons_can_be_placed_and_swapped_without_changing_the_part() {
    let dir = tempdir().unwrap();
    let (mut app, ctx) = isolated(dir.path());
    app.switch_mode(&ctx, Mode::Rough);
    click_label(&mut app, &ctx, "アイコン集", left_diagram);
    click_label(&mut app, &ctx, "AWS", left_diagram);
    click_label(&mut app, &ctx, "種類で探す", left_diagram);
    click_label(&mut app, &ctx, "VPC・サブネット", |p| p.x < 460.);
    click_label(&mut app, &ctx, "Amazon VPC", left_diagram);
    let at = app.view.map.unwrap().point(pt(4, 4));
    click(&mut app, &ctx, at);
    let original = app.sheet().shapes[0].clone();
    assert_eq!(original.icon, "aws:vnet");
    let right = |p: Pos2| p.x > 1100.;
    click_label(&mut app, &ctx, "Amazon VPC", right);
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("Ｂｌｏｂ".into())]);
    click_label(&mut app, &ctx, "アイコン集", right);
    label_position(&mut app, &ctx, "アイコン集を検索", right);
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("ａｚｕｒｅ".into())]);
    click_label(&mut app, &ctx, "Microsoft Azure", right);
    label_position(&mut app, &ctx, "Microsoft Azure", right);
    label_position(&mut app, &ctx, "Ｂｌｏｂ", right);
    click_label(&mut app, &ctx, "Blob Storage", right);
    let mut expected = original.clone();
    expected.icon = "azure:object".into();
    assert_eq!(app.sheet().shapes[0], expected);
    app.history(false);
    assert_eq!(app.sheet().shapes[0], original);
    label_position(&mut app, &ctx, "AWS", left_diagram);
    click_label(&mut app, &ctx, "アイコン集", left_diagram);
    draw_ui(&mut app, &ctx, vec![eg::Event::Text("ＧＣＰ".into())]);
    click_label(&mut app, &ctx, "Google Cloud", left_diagram);
    label_position(&mut app, &ctx, "Google Cloud", left_diagram);
    assert_eq!(app.sheet().shapes[0], original);
}
