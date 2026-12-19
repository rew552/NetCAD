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
