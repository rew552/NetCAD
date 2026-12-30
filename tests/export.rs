use netcad::{command::Command::*, export::*, render::*, *};
use std::{
    collections::HashSet,
    io::{Cursor, Read},
};
use zip::ZipArchive;
fn part(zip: &mut ZipArchive<Cursor<Vec<u8>>>, path: &str) -> String {
    let mut xml = String::new();
    zip.by_name(path).unwrap().read_to_string(&mut xml).unwrap();
    xml
}
fn count(doc: &roxmltree::Document, tag: &str) -> usize {
    doc.descendants()
        .filter(|n| n.tag_name().name() == tag)
        .count()
}

#[test]
fn vlan_keys_follow_the_definition_across_reordering_removal_and_export() {
    let mut editor = Editor::from_document(netcad::sample::example_document()).unwrap();
    let physical = editor
        .doc()
        .presets
        .iter()
        .find(|p| p.name == "SAS A")
        .unwrap()
        .clone();
    let mut trunk = Link::new(Endpoint::free(3, 15), Endpoint::free(43, 15));
    trunk.show_trunk_vlans = true;
    // Deliberately collide on the first four decimal suffix digits.
    for (n, y) in [(11234, 3), (21234, 9)] {
        let id = Id::from_u128(n);
        let preset = Preset {
            id,
            category: Category::Network,
            name: "同名拠点".into(),
            attrs: [("vlan".into(), "10".into())].into(),
            ..Default::default()
        };
        let mut link = Link::new(Endpoint::free(3, y), Endpoint::free(43, y));
        link.preset = Some(id);
        link.relation = Relation::Network;
        trunk.trunk.push(id);
        editor
            .apply(&[AddPreset { preset }, AddLink { link }])
            .unwrap();
    }
    let long = Preset {
        id: Id::from_u128(32345),
        category: Category::Network,
        name: "東京本社の管理ネットワーク共通".into(),
        ..Default::default()
    };
    editor
        .apply(&[
            AddPreset {
                preset: long.clone(),
            },
            AddLink {
                link: trunk.clone(),
            },
        ])
        .unwrap();
    let mut legend = Shape::new(Kind::Legend, "凡例", rect(3, 20, 1, 1));
    legend.entries = editor.doc().legend_candidates(editor.sheet(), &[]);
    editor.apply(&[AddShape { shape: legend }]).unwrap();
    let labels = |doc: &Document| {
        [trunk.trunk[0], trunk.trunk[1], long.id]
            .map(|id| doc.preset_title(doc.preset(id).unwrap()))
    };
    let original = labels(editor.doc());
    let before = svg(&render(editor.sheet(), editor.doc()), editor.doc()).unwrap();
    editor.apply(&[DeletePreset { id: physical.id }]).unwrap();
    assert_eq!(labels(editor.doc()), original);
    editor.apply(&[AddPreset { preset: physical }]).unwrap();
    let mut doc = storage::decode(&storage::encode(editor.doc()).unwrap()).unwrap();
    doc.presets.reverse();
    assert_eq!(labels(&doc), original);
    assert_ne!(original[0], original[1]);
    let sheet = &doc.sheets[0];
    assert_eq!(svg(&render(sheet, &doc), &doc).unwrap(), before);
    let mut zip = ZipArchive::new(Cursor::new(xlsx(&doc).unwrap().bytes)).unwrap();
    let xml = part(&mut zip, "xl/drawings/drawing1.xml");
    for (i, title) in original[..2].iter().enumerate() {
        let key = title.split_whitespace().last().unwrap();
        assert!(key.starts_with('#'));
        assert!(link_label(&doc, &sheet.links[i]).contains(key));
        assert!(trunk_members(&doc, &trunk).contains(key));
        assert!(
            sheet.shapes[0]
                .entries
                .iter()
                .any(|e| doc.entry_info(e).0.contains(key))
        );
        assert!(before.contains(key) && xml.contains(key));
    }
    assert!(original[2].contains('#'));
}

#[test]
fn a_lan_and_a_drop_with_different_definitions_identify_the_same_vlan_number() {
    for (thin, width) in [(true, 28), (false, 28), (false, 4)] {
        let mut e = Editor::new();
        let [a, b] = [1415, 9265].map(Id::from_u128);
        for id in [a, b] {
            let preset = Preset {
                id,
                category: Category::Network,
                name: "管理".into(),
                attrs: [("vlan".into(), "10".into())].into(),
                ..Default::default()
            };
            e.apply(&[AddPreset { preset }]).unwrap();
        }
        let mut lan = Shape::new(Kind::Segment, "", rect(3, 3, width, 2));
        lan.thin = thin;
        lan.show_details = true;
        lan.preset = Some(a);
        let x = lan.bounds.x + width / 2;
        let mut branch = Link::new(lan.anchor_at(pt(x, 5)), Endpoint::free(x, 18));
        branch.relation = Relation::Network;
        branch.preset = Some(b);
        e.apply(&[
            AddShape { shape: lan.clone() },
            AddLink {
                link: branch.clone(),
            },
        ])
        .unwrap();
        let scene = render(e.sheet(), e.doc());
        let image = svg(&scene, e.doc()).unwrap();
        let mut zip = ZipArchive::new(Cursor::new(xlsx(e.doc()).unwrap().bytes)).unwrap();
        let xml = part(&mut zip, "xl/drawings/drawing1.xml");
        for (id, key) in [(lan.id, "#1415"), (branch.id, "#9265")] {
            let item = scene.items.iter().find(|i| i.id == id).unwrap();
            if id == lan.id && width == 4 {
                assert_eq!(e.sheet().shape(id).unwrap().bounds, lan.bounds);
                assert!(item.parts.iter().any(|p| p.name == "引き出し線"));
            }
            assert!(
                item.parts
                    .iter()
                    .any(|p| matches!(&p.geom, Geometry::Text { text, .. } if text.contains(key))),
                "missing {key}, thin={thin}, width={width}"
            );
            assert!(image.contains(key) && xml.contains(key));
        }
    }
}

#[test]
fn excel_connectors_use_only_real_sites_of_the_target_geometry() {
    let mut e = Editor::new();
    for (index, auto) in [
        Some(AutoShape::Heart),
        Some(AutoShape::Triangle),
        Some(AutoShape::Diamond),
        Some(AutoShape::Snip1Rect),
        Some(AutoShape::Can),
        None,
    ]
    .into_iter()
    .enumerate()
    {
        let y = 1 + index as i32 * 14;
        let kind = if auto.is_some() {
            Kind::AutoShape
        } else {
            Kind::Ellipse
        };
        let mut s = Shape::new(kind, "", rect(3, y, 8, 8));
        s.auto_shape = auto;
        let anchor = |side| Endpoint::Anchor {
            shape: s.id,
            side,
            offset: 4,
        };
        let right = Link::new(anchor(Side::Right), Endpoint::free(17, y + 4));
        let bottom = Link::new(Endpoint::free(7, y + 12), anchor(Side::Bottom));
        e.apply(&[
            AddShape { shape: s },
            AddLink { link: right },
            AddLink { link: bottom },
        ])
        .unwrap();
    }
    let mut zip = ZipArchive::new(Cursor::new(xlsx(e.doc()).unwrap().bytes)).unwrap();
    let xml = part(&mut zip, "xl/drawings/drawing1.xml");
    let d = roxmltree::Document::parse(&xml).unwrap();
    let sites = |tag: &str| {
        d.descendants()
            .filter(|e| e.has_tag_name(tag))
            .map(|c| {
                let owner = d
                    .descendants()
                    .find(|n| n.has_tag_name("cNvPr") && n.attribute("id") == c.attribute("id"))
                    .unwrap();
                let body = owner.parent().unwrap().parent().unwrap();
                let kind = body
                    .descendants()
                    .find(|n| n.has_tag_name("prstGeom"))
                    .unwrap()
                    .attribute("prst")
                    .unwrap();
                (kind, c.attribute("idx").unwrap())
            })
            .collect::<Vec<_>>()
    };
    // Heart has no site on the right. Its connector still has coordinates.
    assert_eq!(count(&d, "cxnSp"), 12);
    assert_eq!(
        sites("stCxn"),
        [
            ("triangle", "5"),
            ("diamond", "3"),
            ("snip1Rect", "0"),
            ("can", "4"),
            ("ellipse", "6"),
        ]
    );
    assert_eq!(
        sites("endCxn"),
        [
            ("heart", "1"),
            ("triangle", "3"),
            ("diamond", "2"),
            ("snip1Rect", "1"),
            ("can", "3"),
            ("ellipse", "4")
        ]
    );
}

#[test]
fn excel_attaches_diagonal_wires_at_the_outline_in_both_directions() {
    let mut e = Editor::new();
    let triangle = |x, y| {
        let mut shape = Shape::new(Kind::AutoShape, "", rect(x, y, 10, 10));
        shape.auto_shape = Some(AutoShape::Triangle);
        shape
    };
    let a = triangle(4, 4);
    let b = triangle(24, 14);
    let start = a.anchor_at(pt(14, 9));
    let end = b.anchor_at(pt(24, 19));
    e.apply(&[AddShape { shape: a }, AddShape { shape: b }])
        .unwrap();
    for (from, to) in [(start.clone(), end.clone()), (end, start)] {
        let mut link = Link::new(from, to);
        link.mode = PathMode::Straight;
        e.apply(&[AddLink { link }]).unwrap();
    }
    let mut zip = ZipArchive::new(Cursor::new(xlsx(e.doc()).unwrap().bytes)).unwrap();
    let xml = part(&mut zip, "xl/drawings/drawing1.xml");
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let mut sites = Vec::new();
    for connector in doc.descendants().filter(|n| n.has_tag_name("cxnSp")) {
        let find = |tag: &str| connector.descendants().find(|n| n.has_tag_name(tag));
        for tag in ["stCxn", "endCxn"] {
            let Some(site) = find(tag) else { continue };
            let x = find("off")
                .unwrap()
                .attribute("x")
                .unwrap()
                .parse::<i64>()
                .unwrap();
            let width = find("ext")
                .unwrap()
                .attribute("cx")
                .unwrap()
                .parse::<i64>()
                .unwrap();
            let reversed = find("xfrm").unwrap().attribute("flipH") == Some("1");
            let at_right = (tag == "endCxn") != reversed;
            let tip = if at_right { x + width } else { x };
            // Triangle sides meet the wire at x=11.5 and x=26.5 cells.
            let index = site.attribute("idx").unwrap();
            let expected = match index {
                "5" => 23,
                "1" => 53,
                _ => panic!("unexpected triangle site {index}"),
            };
            assert_eq!(tip * 2, expected * 228_600);
            sites.push((tag, index));
        }
    }
    sites.sort();
    assert_eq!(
        sites,
        [
            ("endCxn", "1"),
            ("endCxn", "5"),
            ("stCxn", "1"),
            ("stCxn", "5")
        ]
    );
}

#[test]
fn unrelated_shapes_can_go_behind_and_in_front_of_an_assembly() {
    let mut e = Editor::new();
    let mut host = Shape::new(Kind::Device, "ESXi-01", rect(2, 2, 20, 20));
    host.container = true;
    let mut child = Shape::new(Kind::Device, "vmnic0", rect(3, 8, 8, 2));
    child.parent = Some(host.id);
    let mut cover = Shape::new(Kind::Rectangle, "", rect(2, 2, 20, 2));
    cover.style.fill = Some("#FFFFFF".into());
    let (owner, nic, tag) = (host.id, child.id, cover.id);
    e.apply(&[
        AddShape { shape: host },
        AddShape { shape: child },
        AddShape { shape: cover },
    ])
    .unwrap();
    let check = |e: &Editor, order: [Id; 3]| {
        let scene = render(e.sheet(), e.doc());
        assert_eq!(
            scene.items.iter().map(|item| item.id).collect::<Vec<_>>(),
            order
        );
        let mut zip = ZipArchive::new(Cursor::new(xlsx(e.doc()).unwrap().bytes)).unwrap();
        let xml = part(&mut zip, "xl/drawings/drawing1.xml");
        let drawing = roxmltree::Document::parse(&xml).unwrap();
        let roots: Vec<_> = drawing
            .descendants()
            .filter(|n| n.has_tag_name("twoCellAnchor"))
            .map(|n| {
                n.descendants()
                    .find(|p| p.has_tag_name("cNvPr"))
                    .unwrap()
                    .attribute("name")
                    .unwrap()
            })
            .collect();
        assert_eq!(roots.len(), 2);
        assert_eq!(roots[0].starts_with("ESXi-01 "), order[0] == owner);
    };
    check(&e, [owner, nic, tag]);
    for (action, order) in [
        (Layout::Backward, [tag, owner, nic]),
        (Layout::Forward, [owner, nic, tag]),
    ] {
        e.apply(&[Arrange {
            ids: vec![tag],
            action,
        }])
        .unwrap();
        check(&e, order);
    }
    e.apply(&[Arrange {
        ids: vec![tag],
        action: Layout::Back,
    }])
    .unwrap();
    check(&e, [tag, owner, nic]);
    e.apply(&[Arrange {
        ids: vec![tag],
        action: Layout::Front,
    }])
    .unwrap();
    check(&e, [owner, nic, tag]);
    assert!(e.undo());
    check(&e, [tag, owner, nic]);
}

#[test]
fn native_groups_port_rotation_connections_and_spreadsheet_cells() {
    let d = sample::example().unwrap();
    let out = xlsx(&d).unwrap();
    let mut z = ZipArchive::new(Cursor::new(out.bytes)).unwrap();
    let paths: Vec<_> = z.file_names().map(str::to_string).collect();
    for path in paths
        .iter()
        .filter(|p| p.ends_with(".xml") || p.ends_with(".rels"))
    {
        let contents = part(&mut z, path);
        roxmltree::Document::parse(&contents).unwrap_or_else(|err| panic!("{path} {err}"));
        assert!(!contents.contains("TargetMode=\"External\""));
    }
    let main = part(&mut z, "xl/workbook.xml");
    assert_eq!(
        count(&roxmltree::Document::parse(&main).unwrap(), "sheet"),
        3
    );
    let sheet = part(&mut z, "xl/worksheets/sheet1.xml");
    assert!(
        sheet.contains("mergeCell ")
            && sheet.contains("inlineStr")
            && sheet.contains("defaultRowHeight=\"18\"")
    );
    for i in 1..=3 {
        let raw = part(&mut z, &format!("xl/worksheets/sheet{i}.xml"));
        let xml = roxmltree::Document::parse(&raw).unwrap();
        for row in xml.descendants().filter(|n| n.has_tag_name("row")) {
            assert_eq!(
                row.attribute("ht"),
                Some("18"),
                "text must not grow row {:?}",
                row.attribute("r")
            );
            assert_eq!(row.attribute("customHeight"), Some("1"));
        }
    }
    let drawing = part(&mut z, "xl/drawings/drawing1.xml");
    let xml = roxmltree::Document::parse(&drawing).unwrap();
    assert!(count(&xml, "grpSp") >= 5);
    assert!(count(&xml, "cxnSp") >= 4);
    assert!(drawing.contains("-5400000"));
    assert!(drawing.contains("GE1") && drawing.contains("凡例"));
    assert_eq!(count(&xml, "pic"), 0);
    let mut ids = HashSet::new();
    for n in xml.descendants().filter(|n| n.tag_name().name() == "cNvPr") {
        assert!(ids.insert(n.attribute("id").unwrap()));
    }
    let logical = part(&mut z, "xl/drawings/drawing2.xml");
    assert!(logical.contains("VLAN") && logical.contains("トランク"));
    assert!(count(&xml, "stCxn") >= 8 && count(&xml, "endCxn") >= 8);
}

#[test]
fn bent_connection_exports_as_editable_segments_with_notice() {
    let mut e = Editor::new();
    e.apply(&[AddLink {
        link: Link::new(
            Endpoint::Free { at: pt(3, 4) },
            Endpoint::Free { at: pt(14, 18) },
        ),
    }])
    .unwrap();
    let out = xlsx(e.doc()).unwrap();
    let mut z = ZipArchive::new(Cursor::new(out.bytes)).unwrap();
    let drawing = part(&mut z, "xl/drawings/drawing1.xml");
    assert!(count(&roxmltree::Document::parse(&drawing).unwrap(), "cxnSp") >= 2);
    assert!(out.warnings.iter().any(|s| s.contains("線分")));
}

#[test]
fn worksheet_names_are_safe_and_formula_like_values_stay_strings() {
    let mut e = Editor::new();
    let name = "シート:検証/サンプル_LONG_ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let r = rect(8, 4, 8, 1);
    e.apply(&[
        RenameSheet {
            id: e.sheet().id,
            name: name.into(),
        },
        SetCell {
            at: r.origin(),
            text: "=1+1 <&> _x0041_".into(),
        },
        Merge {
            range: r,
            confirm: false,
        },
        Borders {
            range: r,
            mode: Border::All,
        },
        AddSheet {
            name: name.replace(':', "*"),
        },
    ])
    .unwrap();
    let out = xlsx(e.doc()).unwrap();
    assert!(out.warnings.len() >= 2);
    let mut z = ZipArchive::new(Cursor::new(out.bytes)).unwrap();
    let xml = part(&mut z, "xl/workbook.xml");
    let book = roxmltree::Document::parse(&xml).unwrap();
    let names: Vec<_> = book
        .descendants()
        .filter(|n| n.tag_name().name() == "sheet")
        .map(|s| s.attribute("name").unwrap())
        .collect();
    assert_ne!(names[0], names[1]);
    assert!(
        names
            .iter()
            .all(|s| s.encode_utf16().count() <= 31 && !s.contains([':', '*', '/']))
    );
    let sheet = part(&mut z, "xl/worksheets/sheet1.xml");
    assert!(!sheet.contains("<f>") && sheet.contains("=1+1 &lt;&amp;&gt; _x005F_x0041_"));
    assert!(sheet.contains("I5:P5") && !sheet.contains("r=\"A1\""));
    assert!(!sheet.contains("<drawing"));
}

#[test]
fn scene_is_shared_and_cells_overflow_only_to_unoccupied_neighbours() {
    let mut e = Editor::new();
    e.apply(&[
        SetCell {
            at: pt(0, 0),
            text: "ABCDE 12345 テスト".into(),
        },
        SetCell {
            at: pt(3, 0),
            text: "次".into(),
        },
    ])
    .unwrap();
    let scene = render(e.sheet(), e.doc());
    let text = scene
        .cells
        .iter()
        .find(|p| matches!(&p.geom,Geometry::Text{text,..} if text.starts_with("AB")))
        .unwrap();
    assert_eq!(text.frame.w, 72.);
    let doc = sample::example().unwrap();
    let scene = render(&doc.sheets[0], &doc);
    let svg = svg(&scene, &doc).unwrap();
    roxmltree::Document::parse(&svg).unwrap();
    assert!(svg.contains("rotate(-90") && svg.contains("GE1") && svg.contains("凡例"));
    assert!(!svg.contains("gridPattern"));
    let png = png(&scene, &doc).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let img = resvg::tiny_skia::Pixmap::decode_png(&png).unwrap();
    assert!(img.width() > 650 && img.height() > 380);
    assert!(img.data().as_chunks::<4>().0.iter().any(|p| p[0] < 90));
}

#[test]
fn selected_excel_sheets_reject_stale_ids_and_leave_private_media_out() {
    let mut e = Editor::new();
    let asset = Asset {
        id: Id::new_v4(),
        name: "社内用".into(),
        svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4"/></svg>"#.into(),
    };
    let mut icon = Shape::new(Kind::Icon, "社内限定", rect(1, 1, 3, 3));
    icon.asset = Some(asset.id);
    let first = e.sheet().id;
    e.apply(&[
        AddAsset { asset },
        AddShape { shape: icon },
        AddSheet {
            name: "共有用".into(),
        },
    ])
    .unwrap();
    let second = e.sheet().id;
    for ids in [vec![], vec![second, second], vec![second, Id::new_v4()]] {
        assert!(xlsx_sheets(e.doc(), &ids).is_err());
    }
    let all = xlsx(e.doc()).unwrap();
    let both = xlsx_sheets(e.doc(), &[second, first]).unwrap();
    assert_eq!(both.bytes, all.bytes);
    assert_eq!(both.warnings, all.warnings);
    let all = ZipArchive::new(Cursor::new(all.bytes)).unwrap();
    assert!(all.file_names().any(|n| n.starts_with("xl/media/")));
    let selected = xlsx_sheets(e.doc(), &[second]).unwrap();
    let mut zip = ZipArchive::new(Cursor::new(selected.bytes)).unwrap();
    assert!(part(&mut zip, "xl/workbook.xml").contains("共有用"));
    assert!(
        !zip.file_names()
            .any(|n| n.starts_with("xl/media/") || n.starts_with("xl/drawings/"))
    );
    assert_eq!(e.sheet().id, second);
}

#[test]
fn svg_asset_stays_inside_document_and_is_only_a_picture_in_excel() {
    let mut e = Editor::new();
    let asset=Asset{id:Id::new_v4(),name:"test".into(),svg:r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><circle cx="10" cy="10" r="8" fill="navy"/></svg>"#.into()};
    let mut s = Shape::new(Kind::Icon, "アイコン", rect(5, 5, 4, 5));
    s.asset = Some(asset.id);
    e.apply(&[AddAsset { asset }, AddShape { shape: s }])
        .unwrap();
    let mut z = ZipArchive::new(Cursor::new(xlsx(e.doc()).unwrap().bytes)).unwrap();
    let dr = part(&mut z, "xl/drawings/drawing1.xml");
    assert!(dr.contains("<xdr:pic>") && dr.contains("アイコン"));
    assert!(z.file_names().any(|n| n.starts_with("xl/media/")));
    let loaded = storage::decode(&storage::encode(e.doc()).unwrap()).unwrap();
    let scene = render(&loaded.sheets[0], &loaded);
    let image = png(&scene, &loaded).unwrap();
    let pix = resvg::tiny_skia::Pixmap::decode_png(&image).unwrap();
    assert!(
        pix.data()
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[0] == 0 && p[1] == 0 && p[2] == 128)
    );
}

#[test]
fn adjacent_port_bands_share_each_boundary_exactly_once() {
    let mut s = Shape::new(Kind::Device, "四面", rect(2, 2, 12, 8));
    for side in [Side::Top, Side::Bottom, Side::Left, Side::Right] {
        for i in 1..=2 {
            s.ports.push(Port {
                id: Id::new_v4(),
                side,
                row: side as u32 + 1,
                name: format!("P{i}"),
                ..Default::default()
            });
        }
    }
    let mut e = Editor::new();
    e.apply(&[AddShape { shape: s }]).unwrap();
    let d = render(e.sheet(), e.doc());
    let mut pixels = HashSet::new();
    for p in d.items[0].parts.iter().filter(|p| p.name == "ポート境界") {
        let r = p.frame;
        let hor = r.h == 0.;
        for i in 0..(r.w + r.h) as i32 {
            let x = r.x as i32 + if hor { i } else { 0 };
            let y = r.y as i32 + if hor { 0 } else { i };
            assert!(
                pixels.insert((x, y, hor)),
                "shared edge drawn twice at {x},{y}"
            );
        }
    }
}

#[test]
fn breakout_junction_connections_and_text_are_editable_inside_one_group() {
    let mut e = Editor::from_document(netcad::sample::example_document()).unwrap();
    let mut b = Breakout::new(pt(10, 10), Side::Bottom, 4, "100G", "25G").unwrap();
    b.name = "北棟への分岐 01".into();
    b.preset = Some(e.doc().presets[1].id);
    let shape = Shape::new(Kind::Device, "集約", rect(7, 1, 6, 2));
    b.input.end = shape.anchor_at(pt(10, 3));
    let id = b.id;
    e.apply(&[AddShape { shape }, AddBreakout { cable: b }])
        .unwrap();
    let out = xlsx(e.doc()).unwrap();
    let mut z = ZipArchive::new(Cursor::new(out.bytes)).unwrap();
    let drawing = part(&mut z, "xl/drawings/drawing1.xml");
    let xml = roxmltree::Document::parse(&drawing).unwrap();
    let grp = xml
        .descendants()
        .find(|n| {
            n.tag_name().name() == "grpSp"
                && n.descendants().any(|q| q.text() == Some("北棟への分岐 01"))
        })
        .unwrap();
    let count_of = |name: &str| {
        grp.descendants()
            .filter(|n| n.tag_name().name() == name)
            .count()
    };
    let b = e.sheet().cable(id).unwrap();
    assert_eq!(
        count_of("cxnSp"),
        b.ends()
            .map(|leg| leg.route.points.len() - 1)
            .sum::<usize>()
    );
    assert!(grp.descendants().any(|n| {
        n.attribute("name")
            .is_some_and(|s| s.starts_with("分岐部 "))
    }));
    assert!(grp.descendants().all(|n| n.tag_name().name() != "pic"));
    assert!(out.warnings.iter().any(|s| s.contains("線分")));
}

#[test]
fn port_pitch_and_mixed_script_rotation_survive_a_dense_sheet() {
    let mut e = Editor::new();
    let mut s = Shape::new(Kind::Device, "管理 SW-48", rect(4, 8, 1, 1));
    s.style.wrap = Some(true);
    s.style.vertical = Some(Vertical::Top);
    let names = ["東京 上位 01", "倉庫側 02", "Te1/0/3", "予備 04"];
    for (index, side) in Side::ALL.iter().enumerate() {
        for n in 0..if *side == Side::Bottom { 48 } else { 1 } {
            s.ports.push(Port {
                id: Id::new_v4(),
                name: if n == 0 {
                    names[index].into()
                } else {
                    format!("GE-{:02}", n + 1)
                },
                side: *side,
                row: index as u32 + 1,
                ..Default::default()
            });
        }
    }
    e.apply(&[AddShape { shape: s }]).unwrap();
    let mut z = ZipArchive::new(Cursor::new(xlsx(e.doc()).unwrap().bytes)).unwrap();
    let text = part(&mut z, "xl/drawings/drawing1.xml");
    let doc = roxmltree::Document::parse(&text).unwrap();
    assert_eq!(count(&doc, "pic"), 0);
    assert_eq!(count(&doc, "grpSp"), 1);
    let mut seen = 0;
    for sp in doc.descendants().filter(|n| n.tag_name().name() == "sp") {
        if sp.descendants().any(|n| {
            n.attribute("name")
                .is_some_and(|v| v.starts_with("ポート名 "))
        }) {
            let find = |tag: &str| {
                sp.descendants()
                    .find(|n| n.tag_name().name() == tag)
                    .unwrap()
            };
            let port = &e.sheet().shapes[0].ports[seen];
            assert_eq!(find("bodyPr").attribute("wrap"), Some("none"));
            assert_eq!(find("bodyPr").attribute("anchor"), Some("ctr"));
            seen += 1;
            let horizontal = port.side.horizontal();
            assert_eq!(
                find("bodyPr").attribute("rot"),
                Some(if horizontal { "-5400000" } else { "0" })
            );
            assert_eq!(
                find("ext").attribute(if horizontal { "cx" } else { "cy" }),
                Some("457200")
            );
            assert_eq!(find("t").text(), Some(port.name.as_str()));
        }
    }
    assert_eq!(seen, 51);
}

#[test]
fn editable_arrows_keep_their_direction_and_exact_zero_height_or_width_in_excel() {
    let mut e = Editor::new();
    for b in [pt(3, 8), pt(8, 5)] {
        let mut shape = Shape::new(Kind::Arrow, "", rect(0, 0, 1, 1));
        shape.set_line(pt(8, 8), b);
        e.apply(&[AddShape { shape }]).unwrap();
    }
    let mut z = ZipArchive::new(Cursor::new(xlsx(e.doc()).unwrap().bytes)).unwrap();
    let xml = part(&mut z, "xl/drawings/drawing1.xml");
    let d = roxmltree::Document::parse(&xml).unwrap();
    assert_eq!(count(&d, "tailEnd"), 2);
    let flips: Vec<_> = d
        .descendants()
        .filter(|n| n.has_tag_name("xfrm"))
        .map(|n| {
            let ext = n.children().find(|n| n.has_tag_name("ext")).unwrap();
            (
                n.attribute("flipH").unwrap(),
                n.attribute("flipV").unwrap(),
                ext.attribute("cx").unwrap(),
                ext.attribute("cy").unwrap(),
            )
        })
        .collect();
    assert_eq!(
        flips,
        [("1", "0", "1143000", "0"), ("0", "1", "0", "685800")]
    );
}

#[test]
fn xlsx_limits_preserve_the_original_value_and_existing_destination() {
    let mut e = Editor::new();
    let cell = pt(2, 3);
    let mut value = "行\n".repeat(253);
    e.apply(&[SetCell {
        at: cell,
        text: value.clone(),
    }])
    .unwrap();
    xlsx(e.doc()).unwrap();
    value.push('\n');
    e.apply(&[SetCell {
        at: cell,
        text: value.clone(),
    }])
    .unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("原本.xlsx");
    std::fs::write(&path, b"original").unwrap();
    let error = write(&path, e.doc(), 0).unwrap_err();
    assert!(error.message.contains("C4") && error.message.contains("253"));
    assert_eq!(std::fs::read(&path).unwrap(), b"original");
    assert_eq!(e.sheet().cell(cell).unwrap().text, value);
    assert!(svg(&render(e.sheet(), e.doc()), e.doc()).is_ok());
}

#[test]
fn xlsx_limits_count_distinct_fonts_fills_and_borders_across_sheets() {
    for (kind, count) in [("フォント", 511), ("塗り", 254), ("罫線", 255)] {
        let item = |i: i32| {
            let mut style = Style::default();
            let color = Some(format!("#{i:06X}"));
            match kind {
                "フォント" => style.color = color,
                "塗り" => style.fill = color,
                _ => {
                    style.stroke = color;
                    style.borders = Some(15);
                }
            }
            Cell {
                at: pt(i, 0),
                text: "表".into(),
                style,
            }
        };
        let mut d = Document::default();
        d.sheets[0].cells = (0..count).map(item).collect();
        let mut second = Document::default().sheets.remove(0);
        second.name = "追加".into();
        second.cells.push(item(0));
        d.sheets.push(second);
        assert!(xlsx(&d).is_ok(), "{kind}");
        d.sheets[1].cells.push(item(count));
        let Err(e) = xlsx(&d) else {
            panic!("missing {kind} limit")
        };
        assert!(e.message.contains(kind), "{e}");
    }
}
#[test]
fn disabling_the_device_stroke_cannot_hide_port_boundaries() {
    let mut e = Editor::new();
    let mut sw = Shape::new(Kind::Device, "SW", rect(3, 3, 6, 5));
    sw.style.stroke = Some("none".into());
    let id = sw.id;
    e.apply(&[
        AddShape { shape: sw },
        AddPorts {
            shape: id,
            side: Side::Top,
            prefix: "GE".into(),
            start: "1".into(),
            count: 3,
        },
    ])
    .unwrap();
    let scene = render(e.sheet(), e.doc());
    let edges: Vec<_> = scene.items[0]
        .parts
        .iter()
        .filter(|p| p.name == "ポート境界" || p.name == "機器枠")
        .collect();
    assert!(edges.len() >= 4);
    for p in edges {
        assert!(
            p.style.stroke.as_ref().is_some_and(|s| s.starts_with('#')),
            "{p:?}"
        );
    }
    assert_eq!(
        e.sheet().shape(id).unwrap().style.stroke.as_deref(),
        Some("none")
    );
}

#[test]
fn user_icons_keep_the_same_square_viewport_in_the_canvas_and_excel() {
    let mut e = Editor::new();
    let asset=Asset{id:Id::new_v4(),name:"丸印".into(),svg:r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><circle cx="10" cy="10" r="8" fill="navy"/></svg>"#.into()};
    let mut wide = Shape::new(Kind::Icon, "", rect(5, 5, 8, 2));
    let mut tall = Shape::new(Kind::Icon, "縦長", rect(15, 5, 3, 8));
    for s in [&mut wide, &mut tall] {
        s.asset = Some(asset.id);
    }
    e.apply(&[
        AddAsset { asset },
        AddShape { shape: wide },
        AddShape { shape: tall },
    ])
    .unwrap();
    let scene = render(e.sheet(), e.doc());
    let icons: Vec<_> = scene
        .items
        .iter()
        .flat_map(|i| &i.parts)
        .filter(|p| matches!(p.geom, Geometry::Asset(_)))
        .map(|p| p.frame)
        .collect();
    assert_eq!(icons.len(), 2);
    assert_eq!(icons[0].mid(), (216., 144.));
    assert_eq!(icons[0].w, 46.);
    assert_eq!(icons[1].w, 70.);
    for r in &icons {
        assert_eq!(r.w, r.h);
    }
    let mut z = ZipArchive::new(Cursor::new(xlsx(e.doc()).unwrap().bytes)).unwrap();
    let xml = part(&mut z, "xl/drawings/drawing1.xml");
    let drawing = roxmltree::Document::parse(&xml).unwrap();
    assert_eq!(count(&drawing, "pic"), 2);
    for pic in drawing.descendants().filter(|n| n.has_tag_name("pic")) {
        let ext = pic.descendants().find(|n| n.has_tag_name("ext")).unwrap();
        assert_eq!(ext.attribute("cx"), ext.attribute("cy"));
    }
}

#[test]
fn wide_network_labels_fit_both_the_port_and_device_without_clipping() {
    let mut edit = Editor::new();
    let mut cmds = Vec::new();
    for (i, label) in [
        "MGMT-STORAGE-SW01",
        "MGMT-WWW-PRIMARY",
        "WWWWWWWWWWWWWW-2",
        "100G QSFP28 CWDM4",
        "東棟 MGMT-SW01",
    ]
    .iter()
    .enumerate()
    {
        let mut sw = Shape::new(Kind::Device, *label, rect(2, i as i32 * 20 + 2, 6, 2));
        for (row, side) in [Side::Left, Side::Top].into_iter().enumerate() {
            sw.ports.push(Port {
                id: Id::new_v4(),
                name: label.to_string(),
                side,
                row: row as u32 + 1,
                ..Default::default()
            });
        }
        cmds.push(AddShape { shape: sw });
    }
    edit.apply(&cmds).unwrap();
    let widest = edit.sheet().shapes[2].depths[0];
    let scene = render(edit.sheet(), edit.doc());
    let normal = svg(&scene, edit.doc()).unwrap();
    // Keep the compositor's clip layer in both rasters. Dropping it entirely
    // changes antialiasing even when a glyph is well inside its text frame.
    let parsed = roxmltree::Document::parse(&normal).unwrap();
    let mut reference = normal.clone();
    for clip in parsed
        .descendants()
        .filter(|n| n.has_tag_name("clipPath"))
        .rev()
    {
        let area = clip.first_element_child().unwrap().range();
        reference.replace_range(area, r#"<rect x="0" y="0" width="4096" height="4096"/>"#);
    }
    assert_ne!(normal, reference);
    let clipped = raster(&normal, None).unwrap();
    let unclipped = raster(&reference, None).unwrap();
    let lost = clipped
        .pixels()
        .iter()
        .zip(unclipped.pixels())
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(
        lost, 0,
        "unclipped reference differs from PNG for device and port labels"
    );
    assert!(widest >= 9, "14 wide capitals plus a suffix and padding");
}

#[test]
fn invisible_cell_borders_are_invisible_in_excel() {
    let mut edit = Editor::new();
    let range = rect(1, 1, 2, 1);
    edit.apply(&[FormatCells {
        range,
        style: Style {
            stroke: Some("none".into()),
            borders: Some(15),
            ..Default::default()
        },
    }])
    .unwrap();
    let mut z = ZipArchive::new(Cursor::new(xlsx(edit.doc()).unwrap().bytes)).unwrap();
    let xml = part(&mut z, "xl/styles.xml");
    let styles = roxmltree::Document::parse(&xml).unwrap();
    assert_eq!(count(&styles, "border"), 1);
    assert!(
        styles
            .descendants()
            .filter(|n| n.has_tag_name("xf"))
            .all(|node| node.attribute("borderId") == Some("0"))
    );
}
#[test]
fn sparse_worksheets_set_a_fixed_pitch_for_empty_rows_and_columns() {
    let mut e = Editor::new();
    e.apply(&[
        SetCell {
            at: pt(10, ROWS - 1),
            text: "端".into(),
        },
        AddSheet {
            name: "空白".into(),
        },
    ])
    .unwrap();
    let mut z = ZipArchive::new(Cursor::new(xlsx(e.doc()).unwrap().bytes)).unwrap();
    for (index, rows) in [(1, 1), (2, 0)] {
        let raw = part(&mut z, &format!("xl/worksheets/sheet{index}.xml"));
        let doc = roxmltree::Document::parse(&raw).unwrap();
        assert_eq!(count(&doc, "row"), rows);
        let grid = doc
            .descendants()
            .find(|n| n.has_tag_name("sheetFormatPr"))
            .unwrap();
        assert_eq!(grid.attribute("customHeight"), Some("1"));
        let pt: f32 = grid.attribute("defaultRowHeight").unwrap().parse().unwrap();
        assert_eq!(pt * 96. / 72., geometry::PITCH);
        let col = doc.descendants().find(|n| n.has_tag_name("col")).unwrap();
        assert_eq!(col.attribute("customWidth"), Some("1"));
        assert_eq!(col.attribute("width"), grid.attribute("defaultColWidth"));
        let width: f32 = col.attribute("width").unwrap().parse().unwrap();
        // Excel's Normal style uses Calibri 11 pt with a 7px maximum digit at 96dpi.
        let pixels = ((256. * width + (128_f32 / 7.).trunc()) * 7. / 256.).trunc();
        assert_eq!(pixels, geometry::PITCH);
    }
}

#[test]
fn strikeout_survives_native_cell_and_shape_text_in_excel_and_svg() {
    let mut e = Editor::new();
    let style = Style {
        strike: Some(true),
        underline: Some(true),
        ..Default::default()
    };
    let mut shape = Shape::new(Kind::Device, "撤去予定", rect(2, 3, 14, 4));
    shape.style = style.clone();
    e.apply(&[
        SetCell {
            at: pt(2, 2),
            text: "旧機器".into(),
        },
        FormatCells {
            range: rect(2, 2, 1, 1),
            style,
        },
        AddShape { shape },
    ])
    .unwrap();
    let mut zip = ZipArchive::new(Cursor::new(xlsx(e.doc()).unwrap().bytes)).unwrap();
    let body = part(&mut zip, "xl/drawings/drawing1.xml");
    let styles = part(&mut zip, "xl/styles.xml");
    assert!(body.contains("strike=\"sngStrike\"") && body.contains("撤去予定"));
    assert!(styles.contains("<strike/>") && styles.contains("<u/>"));
    let svg = String::from_utf8(generate(e.doc(), 0, "svg").unwrap().bytes).unwrap();
    assert_eq!(svg.matches("underline line-through").count(), 2);
    assert!(generate(e.doc(), 0, "png").unwrap().bytes.len() > 100);
}

#[test]
fn mixed_script_labels_fit_normal_bold_and_rotated_text_frames() {
    let mut e = Editor::new();
    let mut ops = Vec::new();
    for (i, label) in [
        "ポート 12",
        "VLAN 100 業務",
        "10 GbE",
        "vmnic0",
        "IOM B",
        "漢字Ａ1",
    ]
    .into_iter()
    .enumerate()
    {
        let mut d = Shape::new(Kind::Device, label, rect(1, 1 + 14 * i as i32, 14, 7));
        d.style.bold = Some(i % 2 == 0);
        d.ports.push(Port {
            id: Id::new_v4(),
            name: label.into(),
            side: Side::Top,
            row: 1,
            ..Default::default()
        });
        ops.push(AddShape { shape: d });
    }
    e.apply(&ops).unwrap();
    let scene = render(e.sheet(), e.doc());
    let mut rotated = 0;
    for item in &scene.items {
        for p in &item.parts {
            let Geometry::Text { text, angle } = &p.geom else {
                continue;
            };
            let area = p.frame.text_area(*angle);
            if *angle != 0 {
                rotated += 1;
            }
            let lines = text_lines(text, &p.style, area);
            assert_eq!(lines.len(), 1);
            assert_eq!(lines[0].1, area.mid().1);
            assert!(geometry::text_width(text, p.style.size.unwrap_or(14)) <= area.w);
        }
    }
    assert_eq!(rotated, 6);
    let s = svg(&scene, e.doc()).unwrap();
    let mut open = s.clone();
    for clip in roxmltree::Document::parse(&s)
        .unwrap()
        .descendants()
        .filter(|n| n.has_tag_name("clipPath"))
        .rev()
    {
        open.replace_range(
            clip.first_element_child().unwrap().range(),
            r#"<rect x="0" y="0" width="4096" height="4096"/>"#,
        );
    }
    assert!(
        raster(&s, None).unwrap().pixels() == raster(&open, None).unwrap().pixels(),
        "clipped glyphs"
    );
    let mut z = ZipArchive::new(Cursor::new(xlsx(e.doc()).unwrap().bytes)).unwrap();
    let drawing = part(&mut z, "xl/drawings/drawing1.xml");
    let xml = roxmltree::Document::parse(&drawing).unwrap();
    for style in xml.descendants().filter(|n| n.tag_name().name() == "rPr") {
        let fonts: Vec<_> = style
            .children()
            .filter_map(|n| n.attribute("typeface"))
            .collect();
        assert_eq!(fonts, vec![FONT, FONT]);
    }
    // On a single row, keep the full line box when there is only room for a partial margin.
    let row = Frame::from(rect(1, 1, 12, 1));
    for vertical in [Vertical::Top, Vertical::Bottom] {
        let st = Style {
            vertical: Some(vertical),
            size: Some(19),
            ..Default::default()
        };
        let (_, centre, _) = text_lines("漢字Ａ1", &st, row).pop().unwrap();
        let half = 19. * 1.22 / 2.;
        assert!(
            centre - half >= row.y - 0.001 && centre + half <= row.bottom() + 0.001,
            "{vertical:?} {centre}"
        );
    }
}

#[test]
fn black_and_white_links_keep_their_meaning_as_editable_text() {
    let mut e = Editor::new();
    let mut wire = Link::new(Endpoint::free(2, 4), Endpoint::free(36, 4));
    wire.attrs = [
        ("medium".into(), "DAC".into()),
        ("speed".into(), "10GbE".into()),
    ]
    .into();
    wire.style.stroke = Some("#000000".into());
    wire.style.color = Some("#000000".into());
    for v in ["10", "20"] {
        let p = Preset {
            id: Id::new_v4(),
            category: Category::Network,
            name: format!("net-{v}"),
            attrs: [("vlan".into(), v.to_owned())].into(),
            style: wire.style.clone(),
            ..Default::default()
        };
        wire.trunk.push(p.id);
        e.apply(&[AddPreset { preset: p }]).unwrap();
    }
    e.apply(&[AddLink { link: wire }]).unwrap();
    let scene = render(e.sheet(), e.doc());
    let svg = svg(&scene, e.doc()).unwrap();
    let mut zip = ZipArchive::new(Cursor::new(xlsx(e.doc()).unwrap().bytes)).unwrap();
    let drawing = part(&mut zip, "xl/drawings/drawing1.xml");
    let image = resvg::tiny_skia::Pixmap::decode_png(&png(&scene, e.doc()).unwrap()).unwrap();
    assert!(
        image
            .pixels()
            .iter()
            .all(|p| p.red() == p.green() && p.green() == p.blue())
    );
    // Black text extends well off the single horizontal cable.
    assert!(
        image
            .pixels()
            .chunks(image.width() as usize)
            .filter(|row| row.iter().any(|p| p.red() < 80))
            .count()
            > 7
    );
    for content in [svg.as_str(), &drawing] {
        for label in ["10 GbE", "DAC", "トランク", "VLAN 10, 20"] {
            assert!(content.contains(label), "{label}");
        }
    }
    assert_eq!(
        count(&roxmltree::Document::parse(&drawing).unwrap(), "pic"),
        0
    );
}

#[test]
fn distant_bundle_exports_as_one_editable_group_with_two_marks() {
    let mut e = Editor::new();
    let mut members = vec![];
    for x in [5, 36] {
        let link = Link::new(Endpoint::free(x, 3), Endpoint::free(x, 18));
        members.push(link.id);
        e.apply(&[AddLink { link }]).unwrap();
    }
    let name = "LAG-23";
    let shape = Shape::automatic_bundle(Kind::Lag, name, members);
    e.apply(&[AddShape { shape }]).unwrap();
    let scene = render(e.sheet(), e.doc());
    let raw = svg(&scene, e.doc()).unwrap();
    let xml = roxmltree::Document::parse(&raw).unwrap();
    assert_eq!(
        xml.descendants()
            .filter(|n| n.has_tag_name("text") && n.text() == Some(name))
            .count(),
        2
    );
    let mut z = ZipArchive::new(Cursor::new(xlsx(e.doc()).unwrap().bytes)).unwrap();
    let raw = part(&mut z, "xl/drawings/drawing1.xml");
    let xml = roxmltree::Document::parse(&raw).unwrap();
    let labels: Vec<_> = xml
        .descendants()
        .filter(|n| n.has_tag_name("t") && n.text() == Some(name))
        .collect();
    assert_eq!(labels.len(), 2);
    let groups: HashSet<_> = labels
        .iter()
        .map(|n| {
            n.ancestors()
                .find(|a| a.has_tag_name("grpSp"))
                .unwrap()
                .id()
        })
        .collect();
    assert_eq!(groups.len(), 1);
}

#[test]
fn rough_icon_artwork_does_not_create_spurious_cables_in_excel() {
    let lib = parts::Library::standard().unwrap();
    let mut edit = Editor::new();
    for (i, part) in lib
        .parts
        .iter()
        .filter(|p| !p.is_template() && p.drawing.shapes[0].kind == Kind::Icon)
        .enumerate()
    {
        edit.apply(&[PlacePart {
            part: Box::new(part.clone()),
            at: Some(pt(1 + (i % 12) as i32 * 8, 1 + (i / 12) as i32 * 6)),
            parent: None,
        }])
        .unwrap();
    }
    let doc = storage::decode(&storage::encode(edit.doc()).unwrap()).unwrap();
    assert_eq!(&doc, edit.doc());
    let sheet = &doc.sheets[0];
    assert_eq!(sheet.shapes.len(), 136);
    assert!(sheet.links.is_empty());
    let data = xlsx(&doc).unwrap();
    assert!(data.warnings.is_empty());
    let mut z = ZipArchive::new(Cursor::new(data.bytes)).unwrap();
    let scene = render(sheet, &doc);
    compare_drawing(&scene, &doc, &mut z, 1);
    assert_eq!(
        png(&scene, &doc).unwrap(),
        png(&render(edit.sheet(), edit.doc()), edit.doc()).unwrap()
    );
    let raw = part(&mut z, "xl/drawings/drawing1.xml");
    let xml = roxmltree::Document::parse(&raw).unwrap();
    assert_eq!(count(&xml, "cxnSp"), 0, "the sheet contains no cables");
    assert_eq!(count(&xml, "pic"), 0, "keep the symbols editable");
    assert_eq!(count(&xml, "grpSp"), sheet.shapes.len());
    for (shape, group) in sheet
        .shapes
        .iter()
        .zip(xml.descendants().filter(|n| n.tag_name().name() == "grpSp"))
    {
        assert!(
            group
                .descendants()
                .any(|n| n.tag_name().name() == "t" && n.text() == Some(&shape.name))
        );
        assert!(
            group
                .descendants()
                .any(|n| n.tag_name().name() == "custGeom"),
            "{}",
            shape.name
        );
    }
}

#[test]
fn symbols_are_distinct_without_color_at_palette_and_drawing_size() {
    let lib = parts::Library::standard().unwrap();
    let mut symbols = vec![];
    for part in lib
        .parts
        .iter()
        .filter(|p| !p.is_template() && p.uses.contains(&parts::DiagramUse::Rough))
    {
        let icon = &part.drawing.shapes[0];
        assert_eq!(icon.kind, Kind::Icon);
        assert_eq!((icon.bounds.w, icon.bounds.h), (6, 5), "{}", part.name());
        assert_eq!(icon.name, part.name());
        symbols.push(icon.icon.as_str());
    }
    for key in [
        "router",
        "firewall",
        "rack",
        "patch",
        "ups",
        "pdu",
        "cloud",
        "switch",
        "vswitch",
        "lb",
        "server",
        "hypervisor",
        "pc",
        "vm",
        "storage",
        "shelf",
        "database",
        "volume",
        "lun",
        "datastore",
        "share",
        "users",
        "onu",
        "phone",
        "ap",
        "site",
        "datacenter",
        "internet",
        "private-wan",
        "vpn",
        "wlc",
        "auth",
        "dns",
        "proxy",
        "monitoring",
        "backup",
    ] {
        assert!(symbols.contains(&key), "missing {key}");
    }
    check_symbols(&symbols, "symbols", true);
}

// Compare the actual contours inside the frame, ignoring tint, size and offset.
fn symbol_outlines(key: &str) -> Vec<Vec<&'static [netcad::autoshape::Vertex]>> {
    symbol(key, frame(0., 0., 24., 24.), "#111111")
        .into_iter()
        .map(|p| {
            let Geometry::Symbol(art) = p.geom else {
                panic!("expected editable symbol")
            };
            art.contours
                .iter()
                .map(|c| c.points.as_slice())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>()
}

#[test]
fn vendor_symbols_keep_their_role_and_frame_at_small_sizes() {
    let lib = parts::Bundled::load().unwrap();
    let mut symbols = vec![];
    for pack in &lib.icons {
        for id in &pack.members {
            let p = lib.all.get(*id).unwrap();
            let icon = &p.drawing.shapes[0];
            let (prefix, role) = icon.icon.split_once(':').unwrap();
            let actual = symbol_outlines(&icon.icon);
            // No vendor suffix may accidentally hit the unknown-symbol fallback.
            if role != "server" {
                assert!(
                    !actual.ends_with(&symbol_outlines("server")),
                    "missing artwork for {}",
                    icon.icon
                );
            }
            // A device has its own external silhouette. All remaining symbols
            // must share their pack's plate, including any accent layers.
            let reference = symbol_outlines(&format!("{prefix}:switch"));
            let plate = reference
                .strip_suffix(symbol_outlines("switch").as_slice())
                .unwrap();
            assert!(!plate.is_empty());
            if matches!(
                icon.icon.as_str(),
                "ms:windows-client"
                    | "ms:windows-server"
                    | "cisco:catalyst-switch"
                    | "cisco:stackwise"
                    | "cisco:catalyst-router"
                    | "cisco:catalyst-wlc"
                    | "cisco:nexus-switch"
                    | "cisco:nexus-vswitch"
                    | "cisco:asr"
                    | "cisco:isr"
                    | "cisco:ncs"
                    | "cisco:ncs-router"
                    | "cisco:mds"
                    | "cisco:fi"
                    | "cisco:meraki-ap"
                    | "netapp:asa"
                    | "netapp:aff"
                    | "netapp:fas"
                    | "netapp:e"
                    | "netapp:ef"
                    | "netapp:storagegrid"
            ) {
                assert!(
                    actual.len() >= 2 && !actual.starts_with(plate),
                    "missing device outline for {}",
                    icon.icon
                );
            } else {
                assert!(
                    actual.len() > plate.len() && actual.starts_with(plate),
                    "missing frame for {}",
                    icon.icon
                );
            }
            symbols.push(icon.icon.as_str());
        }
    }
    assert_eq!(symbols.len(), 333);
    check_symbols(&symbols, "vendors", false);
}

#[test]
fn product_pictograms_distinguish_specialized_and_shared_roles() {
    for (key, generic) in [
        ("aws:storage-gateway", "array"),
        ("aws:account", "account"),
        ("azure:subscription", "account"),
        ("azure:iot-hub", "iot"),
        ("gcp:project", "account"),
        ("gcp:cloud-router", "route"),
        ("cisco:sdwan-manager", "sdwan"),
        ("cisco:secure-client", "vpn"),
        ("ms:intune", "mobile"),
        ("ms:onedrive", "object"),
        ("netapp:svm", "server"),
        ("netapp:local-tier", "storage"),
        ("netapp:fabricpool", "object"),
        ("oci:service-gateway", "endpoint"),
        ("vmware:vds", "fabric"),
        ("vmware:port-group", "subnet"),
        ("vmware:vmkernel", "nic"),
        ("vmware:nsx-tier1", "route"),
        ("vmware:nsx-tier0", "router"),
        ("vmware:nsx-edge", "edge"),
        ("ms:failover-cluster", "cluster"),
        ("aws:global-accelerator", "global"),
        ("azure:traffic-manager", "global"),
        ("azure:storage-account", "storage"),
        ("cisco:nexus-switch", "leaf"),
        ("cisco:meraki-security", "edge"),
        ("netapp:port", "nic"),
        ("netapp:lif", "vnic"),
        ("azure:app-gateway", "l7"),
        ("oci:lb", "l7"),
        ("oci:nlb", "l4"),
    ] {
        assert!(
            !symbol_outlines(key).ends_with(&symbol_outlines(generic)),
            "{key}"
        );
    }
    assert!(symbol_outlines("azure:vm").ends_with(&symbol_outlines("vm")));
    assert!(symbol_outlines("aws:route").ends_with(&symbol_outlines("route")));
    assert!(symbol_outlines("aws:object").ends_with(&symbol_outlines("object")));
    assert!(symbol_outlines("aws:l7").ends_with(&symbol_outlines("l7")));
    assert!(symbol_outlines("azure:l4").ends_with(&symbol_outlines("l4")));
    assert_eq!(
        symbol_outlines("oci:lb")[1..],
        symbol_outlines("azure:app-gateway")[2..]
    );
}

#[test]
fn stock_palettes_and_custom_recolouring_work_at_all_icon_sizes() {
    let lib = parts::Bundled::load().unwrap();
    for pack in &lib.icons {
        for &id in &pack.members {
            let icon = &lib.all.get(id).unwrap().drawing.shapes[0];
            let stroke = icon.style.stroke.as_deref().unwrap();
            let (base, accent) = match pack.name {
                "AWS" => ("#191C21", Some("#FF9900")),
                "NetApp" => ("#191C21", None),
                "Oracle Cloud" => ("#C74634", None),
                "Microsoft Azure" => ("#0078D4", Some("#55CBFA")),
                "Google Cloud" => ("#1A62C5", Some("#188038")),
                "VMware" => ("#00697D", Some("#60A934")),
                "Cisco" => ("#005073", None),
                "Microsoft" if icon.icon == "ms:windows-client" => ("#005FB8", Some("#38A5F1")),
                "Microsoft" if icon.icon == "ms:windows-server" => ("#004987", Some("#005FB8")),
                "Microsoft" => (stroke, None),
                _ => panic!("unreviewed palette for {}", pack.name),
            };
            assert_eq!(stroke, base);
            for size in [16., 22., 24., 32., 94.] {
                let r = frame(0., 0., size, size);
                let layers = symbol(&icon.icon, r, stroke);
                let has = |color: &str| {
                    layers
                        .iter()
                        .any(|p| p.style.fill.as_deref() == Some(color))
                };
                assert!(has(base) && accent.is_none_or(has), "{}", icon.icon);
                let custom = symbol(&icon.icon, r, "#112233");
                let allowed = [
                    "#112233".to_string(),
                    "#FFFFFF".to_string(),
                    tint("#112233", 0.6),
                    tint("#112233", 0.2),
                ];
                assert_eq!(custom.len(), layers.len());
                for (original, changed) in layers.iter().zip(custom) {
                    assert_eq!(original.frame, changed.frame);
                    assert!(
                        allowed.contains(changed.style.fill.as_ref().unwrap()),
                        "{}",
                        icon.icon
                    );
                }
            }
        }
    }
}

#[test]
fn vendor_captions_fit_their_initial_bounds() {
    let catalog = parts::Bundled::load().unwrap();
    let mut too_wide = vec![];
    for p in catalog.all.parts.iter().skip(catalog.generic_count) {
        if p.uses != [parts::DiagramUse::Rough] || p.is_template() {
            continue;
        }
        let s = &p.drawing.shapes[0];
        if geometry::text_width(&s.name, s.style.size.unwrap_or(14)) + 6.
            > s.bounds.w as f32 * geometry::PITCH
        {
            too_wide.push(s.name.as_str());
        }
    }
    assert!(too_wide.is_empty(), "labels outside icon: {too_wide:?}");
}

fn check_symbols(symbols: &[&str], file: &str, independent_roles: bool) {
    let doc = Document::default();
    for size in [16., 22., 24., 32., 94.] {
        if let Some(dir) = std::env::var_os("NETCAD_TEST_OUTPUT") {
            let dir = std::path::Path::new(&dir);
            std::fs::create_dir_all(dir).unwrap();
            let step = size + 12.;
            let mut sheet = Scene {
                cells: Vec::new(),
                items: Vec::new(),
                bounds: frame(
                    0.,
                    0.,
                    step * 12. - 12.,
                    step * symbols.len().div_ceil(12) as f32 - 12.,
                ),
            };
            for (i, &key) in symbols.iter().enumerate() {
                let r = frame((i % 12) as f32 * step, (i / 12) as f32 * step, size, size);
                sheet.cells.extend(symbol(key, r, "#111111"));
            }
            std::fs::write(
                dir.join(format!("{file}-{size}.png")),
                png(&sheet, &doc).unwrap(),
            )
            .unwrap();
        }
        let mut seen: Vec<(&str, Vec<bool>)> = vec![];
        let mut masks = std::collections::HashMap::new();
        for &key in symbols {
            let bounds = frame(0., 0., size, size);
            let parts = symbol(key, bounds, "#111111");
            assert!(!parts.is_empty());
            for p in &parts {
                assert!(
                    p.frame.x >= 0.
                        && p.frame.y >= 0.
                        && p.frame.right() <= size
                        && p.frame.bottom() <= size,
                    "{key} {:?}",
                    p.frame
                );
                assert!(matches!(p.geom, Geometry::Symbol(_)));
            }
            // Compare actual silhouettes, without names or colours. Different
            // paths can otherwise produce identical icons at palette size.
            let scene = Scene {
                cells: parts,
                items: vec![],
                bounds,
            };
            let pixels = raster(&svg(&scene, &doc).unwrap(), None).unwrap();
            let mask: Vec<_> = pixels.pixels().iter().map(|p| p.red() < 160).collect();
            let ink = mask.iter().filter(|v| **v).count();
            assert!(
                ink as f32 > size * size * 0.12,
                "illegible {key} at {size}px"
            );
            if !independent_roles {
                assert!(
                    (ink as f32) < size * size * 0.92,
                    "blank plate {key} at {size}px"
                );
                if let Some(other) = masks.insert(mask, key) {
                    panic!("{key} and {other} have the same silhouette at {size}px");
                }
                continue;
            }
            for (other, prior) in &seen {
                let diff = mask.iter().zip(prior).filter(|(a, b)| a != b).count();
                assert!(
                    diff as f32 > size * size * 0.07,
                    "{key} and {other} at {size}px differ by only {diff} pixels"
                );
            }
            seen.push((key, mask));
        }
    }
}

#[test]
fn palette_device_and_export_use_the_same_editable_symbols() {
    let catalog = parts::Bundled::load().unwrap().all;
    let mut e = Editor::new();
    for (idx, (alias, icon)) in [
        ("switch", "switch"),
        ("bridge", "vswitch"),
        ("server", "server"),
        ("hypervisor", "hypervisor"),
        ("storage", "storage"),
        ("shelf", "shelf"),
        ("db", "database"),
        ("volume", "volume"),
        ("lun", "lun"),
        ("datastore", "datastore"),
    ]
    .into_iter()
    .enumerate()
    {
        let item = catalog
            .parts
            .iter()
            .find(|p| p.aliases[0] == alias)
            .unwrap();
        assert_eq!(item.drawing.shapes[0].icon, icon, "{alias}");
        assert!(catalog.parts.iter().any(|p|p.drawing.shapes[0].kind==Kind::Icon && p.drawing.shapes[0].icon==icon));
        e.apply(&[PlacePart {
            part: Box::new(item.clone()),
            at: Some(pt(2, 2 + idx as i32 * 16)),
            parent: None,
        }])
        .unwrap();
    }
    // Each standalone symbol can also be chosen on a device, even if no
    // shipped piece of equipment uses it by default.
    for (i, p) in catalog
        .parts
        .iter()
        .filter(|p| !p.is_template() && p.uses == [parts::DiagramUse::Rough])
        .enumerate()
    {
        let mut shape = Shape::new(
            Kind::Device,
            p.name(),
            rect(80 + (i % 6) as i32 * 16, 2 + (i / 6) as i32 * 8, 14, 6),
        );
        shape.icon.clone_from(&p.drawing.shapes[0].icon);
        e.apply(&[AddShape { shape }]).unwrap();
    }
    for p in &catalog.parts {
        for shape in &p.drawing.shapes {
            if let Some(parent) = shape.part.and_then(|id| catalog.get(id)) {
                match parent.aliases[0].as_str() {
                    "vds" | "vswitch" | "bridge" | "proxy" | "private" | "internal"
                    | "external" => {
                        assert_eq!(shape.icon, "vswitch", "{}: {}", p.name(), shape.name)
                    }
                    "esxi" | "hyperv" | "hypervisor" => {
                        assert_eq!(shape.icon, "hypervisor", "{}: {}", p.name(), shape.name)
                    }
                    _ => {}
                }
            }
        }
    }
    let scene = render(e.sheet(), e.doc());
    for s in e.sheet().shapes.iter().filter(|s| s.parent.is_none()) {
        let item = scene.items.iter().find(|i| i.id == s.id).unwrap();
        assert_eq!(
            item.parts.iter().filter(|v| v.name == s.icon).count(),
            symbol(&s.icon, frame(0., 0., 32., 32.), "#000000").len()
        );
    }
    let mut z = ZipArchive::new(Cursor::new(xlsx(e.doc()).unwrap().bytes)).unwrap();
    let raw = part(&mut z, "xl/drawings/drawing1.xml");
    let xml = roxmltree::Document::parse(&raw).unwrap();
    assert_eq!(count(&xml, "pic"), 0);
    assert!(count(&xml, "sp") > 50);
}

#[test]
fn export_preserves_visible_identifiers() {
    // Equal line styles must still yield distinguishable, editable labels.
    let mut editor = Editor::new();
    for (y, relation, key, value) in [
        (2, Relation::Physical, "speed", "10GbE"),
        (5, Relation::Physical, "speed", "25GbE"),
        (8, Relation::Network, "vlan", "20"),
        (11, Relation::Network, "vlan", "10"),
    ] {
        let mut link = Link::new(Endpoint::free(2, y), Endpoint::free(32, y));
        link.relation = relation;
        link.style.stroke = Some("#000000".into());
        link.style.dashed = Some(false);
        link.attrs.insert(key.into(), value.into());
        editor.apply(&[AddLink { link }]).unwrap();
    }
    let doc = editor.doc();
    let scene = render(editor.sheet(), doc);
    let frames: Vec<_> = scene
        .items
        .iter()
        .flat_map(|i| &i.parts)
        .filter_map(|p| match &p.geom {
            Geometry::Text { text, .. } => Some((text.as_str(), p.frame)),
            _ => None,
        })
        .collect();
    let labels: HashSet<_> = frames.iter().map(|(t, _)| *t).collect();
    assert_eq!(
        labels,
        HashSet::from(["10 GbE", "25 GbE", "VLAN 10", "VLAN 20"])
    );
    compare_drawing(
        &scene,
        doc,
        &mut ZipArchive::new(Cursor::new(xlsx(doc).unwrap().bytes)).unwrap(),
        1,
    );
    // Verify that each label actually contributes ink to its own PNG rectangle.
    let decode = |s: &Scene| resvg::tiny_skia::Pixmap::decode_png(&png(s, doc).unwrap()).unwrap();
    let image = decode(&scene);
    let mut hidden = scene.clone();
    for i in &mut hidden.items {
        i.parts.retain(|p| !matches!(p.geom, Geometry::Text { .. }));
    }
    let background = decode(&hidden);
    let origin = scene.bounds.grow(24.);
    for (name, r) in frames {
        let mut changed = 0;
        for y in (r.y - origin.y) as u32..(r.bottom() - origin.y) as u32 {
            for x in (r.x - origin.x) as u32..(r.right() - origin.x) as u32 {
                changed += usize::from(image.pixel(x, y) != background.pixel(x, y));
            }
        }
        assert!(changed >= 20, "invisible PNG label {name}");
    }
}

fn compare_drawing(scene: &Scene, doc: &Document, zip: &mut ZipArchive<Cursor<Vec<u8>>>, n: usize) {
    let vector = svg(scene, doc).unwrap();
    let image = roxmltree::Document::parse(&vector).unwrap();
    let drawing = part(zip, &format!("xl/drawings/drawing{n}.xml"));
    let sheet = roxmltree::Document::parse(&drawing).unwrap();
    let mut lines = 0;
    let mut layers = 0;
    let mut arrows = 0;
    let mut labels = Vec::new();
    for item in &scene.items {
        let id = format!("obj-{}", item.id);
        let group = image
            .descendants()
            .find(|node| node.attribute("id") == Some(&id))
            .unwrap();
        let mut texts = Vec::new();
        let mut paths = 0;
        for p in &item.parts {
            match &p.geom {
                Geometry::Symbol(_) => {
                    layers += 1;
                    paths += 1;
                }
                Geometry::Line { .. } => {
                    let arrow = p.style.markers(false)[1].kind == MarkerKind::Arrow;
                    lines += 1;
                    arrows += usize::from(arrow);
                    paths += 1 + usize::from(arrow);
                }
                Geometry::Text { text, angle } => {
                    labels.extend(text.lines().filter(|v| !v.is_empty()));
                    texts.extend(
                        text_lines(text, &p.style, p.frame.text_area(*angle))
                            .into_iter()
                            .map(|(_, _, s)| s)
                            .filter(|s| !s.is_empty()),
                    );
                }
                _ => {}
            }
        }
        let elements = group.descendants().filter(|q| q.is_element());
        let shown: Vec<_> = elements
            .clone()
            .filter(|q| q.has_tag_name("text"))
            .filter_map(|q| q.text())
            .collect();
        assert_eq!(shown, texts, "SVG sheet {n}, {}", item.name);
        assert_eq!(
            elements.filter(|q| q.has_tag_name("path")).count(),
            paths,
            "SVG sheet {n}, {}",
            item.name
        );
    }
    let mut printed: Vec<_> = sheet
        .descendants()
        .filter(|q| q.tag_name().name() == "t")
        .filter_map(|q| q.text())
        .collect();
    printed.sort_unstable();
    labels.sort_unstable();
    assert_eq!(printed, labels, "XLSX sheet {n}");
    assert_eq!(
        count(&sheet, "grpSp"),
        scene
            .items
            .iter()
            .filter(|i| i.group && i.parts.len() > 1)
            .count()
    );
    assert_eq!(count(&sheet, "cxnSp"), lines);
    assert_eq!(count(&sheet, "custGeom"), layers);
    assert_eq!(count(&sheet, "tailEnd"), arrows);
    assert_eq!(count(&sheet, "pic"), 0);
}

#[test]
fn sheet_link_labels_round_trip_without_changing_individual_wires_or_exports_on_other_sheets() {
    let mut e = Editor::new();
    let mut physical = Link::new(Endpoint::free(2, 4), Endpoint::free(38, 4));
    physical.name = "Uplink".into();
    physical.attrs = [
        ("speed".into(), "25GbE".into()),
        ("medium".into(), "DAC".into()),
    ]
    .into();
    let mut logical = Link::new(Endpoint::free(2, 9), Endpoint::free(38, 9));
    logical.relation = Relation::Network;
    logical.network_label = Some(NetworkLabel::Both);
    logical.attrs = [
        ("vlan".into(), "215".into()),
        ("subnet".into(), "192.0.2.0/24".into()),
        ("start_ip".into(), ".254".into()),
    ]
    .into();
    let mut quiet = Link::new(Endpoint::free(2, 14), Endpoint::free(38, 14));
    quiet.attrs.insert("speed".into(), "40GbE".into());
    quiet.hide_summary = true;
    e.apply(&[
        AddLink { link: physical },
        AddLink { link: logical },
        AddLink { link: quiet },
    ])
    .unwrap();
    let original = e.sheet().clone();
    let hide = serde_json::from_str(r#"{"op":"set_link_labels","visible":false}"#).unwrap();
    e.apply(&[hide]).unwrap();
    assert_eq!(e.sheet().links, original.links);
    assert!(e.undo());
    assert_eq!(e.sheet(), &original);
    assert!(e.redo());
    e.apply(&[DuplicateSheet { id: original.id }]).unwrap();
    let picture = |e: &Editor| png(&render(e.sheet(), e.doc()), e.doc()).unwrap();
    let hidden = picture(&e);
    e.apply(&[SetLinkLabels { visible: true }]).unwrap();
    assert_ne!(picture(&e), hidden);
    let doc = storage::decode(&storage::encode(e.doc()).unwrap()).unwrap();
    let mut zip = ZipArchive::new(Cursor::new(xlsx(&doc).unwrap().bytes)).unwrap();
    for (i, sheet) in doc.sheets.iter().enumerate() {
        let scene = render(sheet, &doc);
        compare_drawing(&scene, &doc, &mut zip, i + 1);
        let image = svg(&scene, &doc).unwrap();
        for text in ["25 GbE", "DAC", "VLAN 215", "192.0.2.0/24"] {
            assert_eq!(image.contains(text), i == 1, "{text} on sheet {i}");
        }
        assert!(image.contains("Uplink") && image.contains(".254"));
        assert!(!image.contains("40 GbE"));
        assert_eq!(png(&scene, &doc).unwrap() == hidden, i == 0);
    }
    let mut reference = original;
    for link in &mut reference.links {
        link.hide_summary = true;
    }
    assert_eq!(png(&render(&reference, &doc), &doc).unwrap(), hidden);
}

#[test]
fn logical_endpoints_and_the_legend_stay_editable_in_excel_and_match_the_svg() {
    let mut e = Editor::new();
    let a = Shape::new(Kind::Device, "L3 SW-01", rect(2, 2, 12, 4));
    let b = Shape::new(Kind::Device, "SW-01", rect(2, 9, 12, 4));
    let mut link = Link::new(a.anchor_at(pt(8, 6)), b.anchor_at(pt(8, 9)));
    link.relation = Relation::Network;
    link.attrs = [
        ("network".into(), "業務系".into()),
        ("vlan".into(), "100".into()),
        ("subnet".into(), "198.51.100.0/24".into()),
        ("start_interface".into(), "Vlan100".into()),
        ("start_ip".into(), ".254".into()),
        ("end_ip".into(), ".2".into()),
    ]
    .into();
    e.apply(&[
        AddShape { shape: a },
        AddShape { shape: b },
        AddLink { link },
    ])
    .unwrap();
    let mut shape = Shape::new(Kind::Legend, "凡例", rect(17, 3, 1, 1));
    shape.entries = e.doc().legend_candidates(e.sheet(), &[]);
    e.apply(&[AddShape { shape }]).unwrap();
    let doc = storage::decode(&storage::encode(e.doc()).unwrap()).unwrap();
    let mut zip = ZipArchive::new(Cursor::new(xlsx(&doc).unwrap().bytes)).unwrap();
    let scene = render(&doc.sheets[0], &doc);
    compare_drawing(&scene, &doc, &mut zip, 1);
    let drawing = part(&mut zip, "xl/drawings/drawing1.xml");
    let xml = roxmltree::Document::parse(&drawing).unwrap();
    let labels: Vec<_> = xml
        .descendants()
        .filter(|n| n.has_tag_name("t"))
        .filter_map(|n| n.text())
        .collect();
    for text in [
        "Vlan100  .254",
        ".2",
        "業務系",
        "100",
        "198.51.100.0/24",
        "IPセグメント",
    ] {
        assert_eq!(
            labels.iter().filter(|&&v| v == text).count(),
            1,
            "{labels:?}"
        );
    }
    assert_eq!(labels.iter().filter(|v| v.contains("業務系")).count(), 1);
}

#[test]
fn all_infrastructure_sheets_export_editable_objects_and_labels() {
    let doc = sample::infrastructure().unwrap();
    let mut zip = ZipArchive::new(Cursor::new(xlsx(&doc).unwrap().bytes)).unwrap();
    for (i, s) in doc.sheets.iter().enumerate() {
        compare_drawing(&render(s, &doc), &doc, &mut zip, i + 1);
    }
}

#[test]
fn every_gallery_shape_has_distinct_editable_excel_geometry_and_vector_output() {
    let mut e = Editor::new();
    let mut ids = HashSet::new();
    assert!(AutoShape::ALL.len() >= 160);
    let mut commands = vec![];
    for (i, &auto) in AutoShape::ALL.iter().enumerate() {
        assert!(ids.insert(auto.office()));
        assert!(!auto.name().is_empty());
        let mut s = Shape::new(
            Kind::AutoShape,
            "",
            rect((i % 14) as i32 * 7 + 1, (i / 14) as i32 * 5 + 1, 5, 3),
        );
        s.auto_shape = Some(auto);
        s.style.fill = Some("#E2F4FB".into());
        commands.push(AddShape { shape: s });
    }
    e.apply(&commands).unwrap();
    let d = e.doc();
    assert_eq!(storage::decode(&storage::encode(d).unwrap()).unwrap(), *d);
    let scene = render(e.sheet(), d);
    let image = svg(&scene, d).unwrap();
    assert!(!image.contains("NaN") && image.matches("<path").count() >= ids.len());
    let pixmap = raster(&image, None).unwrap();
    assert!(pixmap.width() > 1000);
    let workbook = xlsx(d).unwrap().bytes;
    if let Some(dir) = std::env::var_os("NETCAD_TEST_OUTPUT") {
        let path = std::path::Path::new(&dir);
        std::fs::create_dir_all(path).unwrap();
        std::fs::write(path.join("gallery.ncad"), storage::encode(d).unwrap()).unwrap();
        std::fs::write(path.join("gallery.xlsx"), &workbook).unwrap();
        pixmap.save_png(path.join("gallery.png")).unwrap();
    }
    let mut zip = ZipArchive::new(Cursor::new(workbook)).unwrap();
    let raw = part(&mut zip, "xl/drawings/drawing1.xml");
    let xml = roxmltree::Document::parse(&raw).unwrap();
    assert_eq!(count(&xml, "pic"), 0);
    let actual: HashSet<_> = xml
        .descendants()
        .filter(|n| n.tag_name().name() == "prstGeom")
        .filter_map(|n| n.attribute("prst"))
        .collect();
    assert_eq!(actual, ids);
    let mut bad = e.sheet().shapes[0].clone();
    bad.auto_shape = None;
    assert!(e.apply(&[UpdateShape { shape: bad }]).is_err());
}

#[test]
fn independent_line_ends_follow_the_first_and_last_segment_through_save_undo_and_export() {
    let mut e = Editor::new();
    let mut link = Link::new(Endpoint::free(18, 13), Endpoint::free(3, 4));
    let id = link.id;
    link.arrow = true;
    e.apply(&[AddLink { link }]).unwrap();
    let patch: Style = serde_json::from_value(serde_json::json!({
        "start_marker": {"kind":"circle", "size":"small"},
        "end_marker": {"kind":"arrow", "size":"large"}
    }))
    .unwrap();
    e.apply(&[FormatObjects {
        ids: vec![id],
        style: patch,
    }])
    .unwrap();
    let doc = storage::decode(&storage::encode(e.doc()).unwrap()).unwrap();
    assert_eq!(&doc, e.doc());
    let mut z = ZipArchive::new(Cursor::new(xlsx(&doc).unwrap().bytes)).unwrap();
    let xml = part(&mut z, "xl/drawings/drawing1.xml");
    let d = roxmltree::Document::parse(&xml).unwrap();
    let lines: Vec<_> = d
        .descendants()
        .filter(|n| n.has_tag_name("cxnSp"))
        .collect();
    assert!(lines.len() >= 2);
    for (tag, kind, size, wire) in [
        ("headEnd", "oval", "sm", lines[0]),
        ("tailEnd", "triangle", "lg", *lines.last().unwrap()),
    ] {
        assert_eq!(count(&d, tag), 1, "{xml}");
        let end = wire.descendants().find(|n| n.has_tag_name(tag)).unwrap();
        assert_eq!(end.attribute("type"), Some(kind));
        for dim in ["w", "len"] {
            assert_eq!(end.attribute(dim), Some(size));
        }
    }
    let drawing = svg(&render(&doc.sheets[0], &doc), &doc).unwrap();
    let vector = roxmltree::Document::parse(&drawing).unwrap();
    assert_eq!(count(&vector, "circle"), 1);
    assert_eq!(count(&vector, "path"), lines.len() + 1);
    let circle = vector
        .descendants()
        .find(|n| n.has_tag_name("circle"))
        .unwrap();
    assert_eq!(circle.attribute("cx"), Some("432"));
    assert_eq!(circle.attribute("cy"), Some("312"));
    assert!(e.undo());
    assert!(e.sheet().link(id).unwrap().style == Style::default());
    assert!(e.redo());
    assert_eq!(&doc, e.doc());
}

#[test]
fn plain_shapes_and_arrow_shapes_can_override_either_end_independently() {
    let mut e = Editor::new();
    for (kind, y) in [(Kind::Line, 3), (Kind::Arrow, 6)] {
        let mut shape = Shape::new(kind, "", rect(0, 0, 1, 1));
        shape.set_line(pt(8, y), pt(2, y));
        shape.style = serde_json::from_value(serde_json::json!({
            "start_marker":{"kind":"arrow"},
            "end_marker":{"kind":"none"}
        }))
        .unwrap();
        e.apply(&[AddShape { shape }]).unwrap();
    }
    let mut z = ZipArchive::new(Cursor::new(xlsx(e.doc()).unwrap().bytes)).unwrap();
    let xml = part(&mut z, "xl/drawings/drawing1.xml");
    let d = roxmltree::Document::parse(&xml).unwrap();
    assert_eq!(count(&d, "headEnd"), 2);
    assert_eq!(count(&d, "tailEnd"), 0);
}

#[test]
fn circles_touch_device_outlines_without_disappearing_behind_the_device() {
    let mut edit = Editor::new();
    let left = Shape::new(Kind::Device, "L", rect(2, 2, 8, 4));
    let right = Shape::new(Kind::Device, "R", rect(20, 2, 8, 4));
    let mut wire = Link::new(
        Endpoint::Anchor {
            shape: left.id,
            side: Side::Right,
            offset: 2,
        },
        Endpoint::Anchor {
            shape: right.id,
            side: Side::Left,
            offset: 2,
        },
    );
    let marker = LineMarker {
        kind: MarkerKind::Circle,
        size: MarkerSize::Large,
    };
    wire.style.start_marker = Some(marker);
    wire.style.end_marker = Some(marker);
    let wid = wire.id;
    edit.apply(&[
        AddShape { shape: left },
        AddShape { shape: right },
        AddLink { link: wire },
    ])
    .unwrap();
    let scene = render(edit.sheet(), edit.doc());
    let vector = svg(&scene, edit.doc()).unwrap();
    let d = roxmltree::Document::parse(&vector).unwrap();
    let circles: Vec<_> = d
        .descendants()
        .filter(|n| n.has_tag_name("circle"))
        .collect();
    assert_eq!(circles.len(), 2);
    for (circle, x, side) in [(circles[0], 240., -1.), (circles[1], 480., 1.)] {
        let attr = |name: &str| circle.attribute(name).unwrap().parse::<f32>().unwrap();
        assert!((attr("cx") + side * attr("r") - x).abs() < 0.01, "{vector}");
        assert_eq!(attr("cy"), 96.);
    }
    assert_eq!(
        edit.sheet().link(wid).unwrap().route.points,
        [pt(10, 4), pt(20, 4)]
    );
    let mut z = ZipArchive::new(Cursor::new(xlsx(edit.doc()).unwrap().bytes)).unwrap();
    let xml = part(&mut z, "xl/drawings/drawing1.xml");
    let d = roxmltree::Document::parse(&xml).unwrap();
    assert_eq!(count(&d, "headEnd"), 1);
    assert_eq!(count(&d, "tailEnd"), 1);
}

#[test]
fn ten_allowed_vlans_stay_off_the_overview_and_travel_with_the_excel_wire() {
    let mut e = Editor::new();
    let mut l = Link::new(Endpoint::free(6, 3), Endpoint::free(6, 18));
    l.relation = Relation::Network;
    l.attrs.insert("vlan".into(), "99".into());
    let mut ops = vec![];
    for vlan in [300, 200, 10, 30, 80, 12, 11, 4094, 100, 402] {
        let p = Preset {
            id: Id::new_v4(),
            category: Category::Network,
            name: format!("VLAN {vlan}"),
            attrs: [("vlan".into(), vlan.to_string())].into(),
            ..Default::default()
        };
        l.trunk.push(p.id);
        ops.push(AddPreset { preset: p });
    }
    ops.push(AddLink { link: l.clone() });
    e.apply(&ops).unwrap();
    let doc = e.doc();
    let scene = render(e.sheet(), doc);
    let values = "VLAN 10–12, 30, 80, 100, 200, 300, 402, 4094";
    let visible = scene.items[0]
        .parts
        .iter()
        .filter_map(|p| match &p.geom {
            Geometry::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(visible, ["トランク"]);
    assert_eq!(doc.legend_candidates(e.sheet(), &[]).len(), 10);
    assert!(link_description(doc, &l).contains(values));
    let source = svg(&scene, doc).unwrap();
    let xml = roxmltree::Document::parse(&source).unwrap();
    assert!(
        xml.descendants()
            .any(|n| n.has_tag_name("title") && n.text().unwrap_or("").contains(values))
    );
    let mut zip = ZipArchive::new(Cursor::new(xlsx(doc).unwrap().bytes)).unwrap();
    let drawing = part(&mut zip, "xl/drawings/drawing1.xml");
    let xml = roxmltree::Document::parse(&drawing).unwrap();
    assert!(xml.descendants().any(|n| n.has_tag_name("cNvPr")
        && n.attribute("descr").unwrap_or("").contains(values)
        && n.ancestors().any(|a| a.has_tag_name("cxnSp"))));
    assert_eq!(
        xml.descendants()
            .filter(|n| n.has_tag_name("t"))
            .filter_map(|n| n.text())
            .collect::<Vec<_>>(),
        ["トランク"]
    );
}

#[test]
fn a_trunk_frame_leaves_two_editable_excel_wires_and_their_actual_ports_independent() {
    let mut e = Editor::new();
    let mut ends = Vec::new();
    for (name, y, side) in [("SW-A", 2, Side::Bottom), ("SW-B", 17, Side::Top)] {
        let shape = Shape::new(Kind::Device, name, rect(3, y, 4, 2));
        let id = shape.id;
        e.apply(&[
            AddShape { shape },
            AddPorts {
                shape: id,
                side,
                prefix: "p".into(),
                start: "1".into(),
                count: 2,
            },
        ])
        .unwrap();
        let shape = e.sheet().shape(id).unwrap();
        ends.push(
            shape
                .ports
                .iter()
                .map(|p| Endpoint::Port {
                    shape: id,
                    port: p.id,
                })
                .collect::<Vec<_>>(),
        );
    }
    for (i, vlan) in ["100", "200"].into_iter().enumerate() {
        let mut link = Link::new(ends[0][i].clone(), ends[1][i].clone());
        link.relation = Relation::Network;
        link.attrs.insert("vlan".into(), vlan.into());
        e.apply(&[AddLink { link }]).unwrap();
    }
    let original = e.sheet().links.clone();
    let mut before = ZipArchive::new(Cursor::new(xlsx(e.doc()).unwrap().bytes)).unwrap();
    let first = part(&mut before, "xl/drawings/drawing1.xml");
    let shape = Shape::new(Kind::Trunk, "トランク 1", rect(3, 10, 4, 2));
    e.apply(&[AddShape { shape }]).unwrap();
    let source = svg(&render(e.sheet(), e.doc()), e.doc()).unwrap();
    let xml = roxmltree::Document::parse(&source).unwrap();
    for name in ["トランク 1", "VLAN 100", "VLAN 200"] {
        assert!(
            xml.descendants()
                .any(|n| n.is_text() && n.text().is_some_and(|t| t.contains(name))),
            "{name}"
        );
    }
    let mut z = ZipArchive::new(Cursor::new(xlsx(e.doc()).unwrap().bytes)).unwrap();
    let drawing = part(&mut z, "xl/drawings/drawing1.xml");
    let x = roxmltree::Document::parse(&drawing).unwrap();
    assert_eq!(e.sheet().links, original);
    assert_eq!(
        count(&x, "cxnSp"),
        count(&roxmltree::Document::parse(&first).unwrap(), "cxnSp")
    );
    assert_eq!(count(&x, "stCxn"), 2);
    assert_eq!(count(&x, "endCxn"), 2);
    for label in ["トランク 1", "VLAN 100", "VLAN 200"] {
        assert_eq!(
            x.descendants()
                .filter(|n| n.has_tag_name("t") && n.text() == Some(label))
                .count(),
            1,
            "{label}"
        );
    }
    for tag in ["stCxn", "endCxn"] {
        let sites = x
            .descendants()
            .filter(|n| n.has_tag_name(tag))
            .map(|n| n.attribute("id").unwrap())
            .collect::<HashSet<_>>();
        assert_eq!(sites.len(), 2);
    }
    assert!(!drawing.contains("VLAN 100, 200"));
}

#[test]
fn xlsx_merged_anchor_carries_only_complete_matching_edges_for_spreadsheet_copy() {
    let mut doc = Document::default();
    let sheet = &mut doc.sheets[0];
    for x in [1, 4, 7] {
        let r = rect(x, 1, 2, 2);
        sheet.merges.push(r);
        for (i, at) in r.cells().unwrap().enumerate() {
            let mut style = Style {
                stroke: Some("#87AAC6".into()),
                borders: Some([9, 3, 12, 6][i]),
                ..Default::default()
            };
            if x == 4 && i == 3 {
                style.borders = Some(4);
            } // Missing lower right segment.
            if x == 7 && i == 2 {
                style.stroke = Some("#012345".into());
            }
            sheet.cells.push(Cell {
                at,
                style,
                ..Default::default()
            });
        }
    }
    sheet.cells.sort_by_key(|c| (c.at.y, c.at.x));
    let mut z = ZipArchive::new(Cursor::new(xlsx(&doc).unwrap().bytes)).unwrap();
    let sheet_xml = part(&mut z, "xl/worksheets/sheet1.xml");
    let styles_xml = part(&mut z, "xl/styles.xml");
    let sheet = roxmltree::Document::parse(&sheet_xml).unwrap();
    let styles = roxmltree::Document::parse(&styles_xml).unwrap();
    let entries = |name| {
        styles
            .descendants()
            .find(|n| n.has_tag_name(name))
            .unwrap()
            .children()
            .filter(|n| n.is_element())
    };
    let sides = |name| {
        let cell = sheet
            .descendants()
            .find(|n| n.attribute("r") == Some(name))
            .unwrap();
        let xf = entries("cellXfs")
            .nth(cell.attribute("s").unwrap().parse().unwrap())
            .unwrap();
        let border = entries("borders")
            .nth(xf.attribute("borderId").unwrap().parse().unwrap())
            .unwrap();
        border
            .children()
            .filter(|n| n.has_attribute("style"))
            .map(|n| n.tag_name().name())
            .collect::<Vec<_>>()
    };
    assert_eq!(sides("B2"), ["left", "right", "top", "bottom"]);
    assert_eq!(sides("C3"), ["right", "bottom"]);
    assert_eq!(sides("E2"), ["left", "top", "bottom"]);
    assert_eq!(sides("H2"), ["left", "right", "top"]);
    assert_eq!(doc.sheets[0].cell(pt(1, 1)).unwrap().style.borders, Some(9));
}
