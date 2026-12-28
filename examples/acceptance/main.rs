//! Synthetic workbook for editing checks on the target Office installation.
use netcad::{command::Command::*, *};
use std::path::PathBuf;

fn heading(e: &mut Editor, title: &str, w: i32) -> Result<()> {
    let range = rect(1, 1, w, 2);
    e.apply(&[
        Merge {
            range,
            confirm: false,
        },
        SetCell {
            at: range.origin(),
            text: format!("   {title}"),
        },
        FormatCells {
            range,
            style: Style {
                size: Some(20),
                bold: Some(true),
                color: Some("#FFFFFF".into()),
                fill: Some("#17445B".into()),
                ..Default::default()
            },
        },
    ])
}
fn device(name: &str, x: i32, y: i32, sides: &[(Side, u16, &str)]) -> Shape {
    let mut s = Shape::new(Kind::Device, name, rect(x, y, 1, 1));
    for (i, &(side, count, prefix)) in sides.iter().enumerate() {
        for n in 1..=count {
            s.ports.push(Port {
                id: Id::new_v4(),
                name: format!("{prefix}{n:02}"),
                side,
                row: i as u32 + 1,
                ..Default::default()
            });
        }
    }
    s
}
fn connect(s: &Shape, i: usize) -> Endpoint {
    Endpoint::Port {
        shape: s.id,
        port: s.ports[i].id,
    }
}
fn verification() -> Result<Document> {
    let mut e = Editor::from_document(netcad::sample::example_document()).unwrap();
    e.apply(&[RenameSheet {
        id: e.sheet().id,
        name: "四面と分岐".into(),
    }])?;
    heading(&mut e, "01    四面の混在ポートと 100G → 4 × 25G", 46)?;
    let mut core = device(
        "集約 SW",
        17,
        6,
        &[
            (Side::Top, 6, "GE"),
            (Side::Bottom, 6, "TE"),
            (Side::Left, 1, "QS"),
            (Side::Right, 1, "QS"),
        ],
    );
    core.ports[0].name = "予備 01".into();
    core.ports[12].name = "西".into();
    core.ports[13].name = "東".into();
    let mut cable = Breakout::new(pt(24, 18), Side::Bottom, 4, "100G", "25G")?;
    cable.input.end = connect(&core, 9);
    cable.name = "分岐 A".into();
    cable.style.stroke = Some("#6349AA".into());
    cable.output_style.stroke = Some("#087F80".into());
    e.apply(&[AddShape {
        shape: core.clone(),
    }])?;
    for (leg, (x, name)) in
        cable
            .outputs
            .iter_mut()
            .zip([(5, "北棟"), (17, "西棟"), (29, "東棟"), (41, "南棟")])
    {
        let mut client = device(name, x - 1, 23, &[(Side::Top, 2, "GE")]);
        client.icon = "server".into();
        leg.end = connect(&client, 0);
        e.apply(&[AddShape { shape: client }])?;
    }
    e.apply(&[AddBreakout { cable }])?;
    for (idx, at) in [(12, pt(5, 10)), (13, pt(42, 10))] {
        let mut l = Link::new(connect(&core, idx), Endpoint::Free { at });
        l.preset = Some(e.doc().presets[1].id);
        e.apply(&[AddLink { link: l }])?;
    }
    let mut legend = Shape::new(Kind::Legend, "凡例", rect(1, 30, 46, 1));
    legend.entries = e.doc().legend_candidates(e.sheet(), &[]);
    legend.vertical = true;
    e.apply(&[AddShape { shape: legend }])?;
    e.apply(&[AddSheet {
        name: "48ポート".into(),
    }])?;
    heading(&mut e, "02    48 ポートと長い名称  ／  400G → 8 × 50G", 96)?;
    let mut large = device("東館  収容スイッチ", 1, 5, &[(Side::Bottom, 48, "GE")]);
    large.ports[0].name = "東京事業所・上位接続 01".into();
    large.ports[1].name = "Ethernet1/0/02".into();
    large.ports[47].transceiver = "SFP28-SR".into();
    large.ports[47].show_transceiver = true;
    let mut fan = Breakout::new(pt(48, 21), Side::Bottom, 8, "400G", "50G")?;
    fan.input.end = connect(&large, 23);
    fan.name = "分岐 B".into();
    e.apply(&[AddShape { shape: large }])?;
    for (i, leg) in fan.outputs.iter_mut().enumerate() {
        let c = device(
            &format!("端末 {:02}", i + 1),
            4 + i as i32 * 12,
            27,
            &[(Side::Top, 1, "NIC")],
        );
        leg.end = connect(&c, 0);
        e.apply(&[AddShape { shape: c }])?;
    }
    e.apply(&[
        AddBreakout { cable: fan },
        AddSheet {
            name: "文字列".into(),
        },
    ])?;
    heading(&mut e, "03    文字列と改行", 46)?;
    for (i, (header, value)) in [
        ("式に見える値", "=1+1"),
        ("リンク風の文字列", "=[帳票.xlsx]Sheet1!A1"),
        ("行の区切り", "東館\n接続先 01"),
        ("ポート番号", "00001"),
        ("エスケープ", "_x0041_ & <確認>"),
    ]
    .iter()
    .enumerate()
    {
        for (x, w, text) in [(1, 12, *header), (13, 34, *value)] {
            let range = rect(x, 5 + i as i32 * 2, w, 2);
            e.apply(&[
                Merge {
                    range,
                    confirm: false,
                },
                SetCell {
                    at: range.origin(),
                    text: text.into(),
                },
                FormatCells {
                    range,
                    style: Style {
                        fill: Some(if x == 1 { "#E5F1F4" } else { "#FFFFFF" }.into()),
                        wrap: Some(true),
                        ..Default::default()
                    },
                },
                Borders {
                    range,
                    mode: Border::Outline,
                },
            ])?;
        }
    }
    Ok(e.doc().clone())
}
fn main() -> Result<()> {
    let folder = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or_else(|| Error::invalid("出力先を指定してください"))?,
    );
    std::fs::create_dir(&folder)?;
    let doc = verification()?;
    storage::Lease::acquire(&folder.join("Port-Test.ncad"))?.save(&doc, None)?;
    for message in export::write(&folder.join("Port-Test.xlsx"), &doc, 0)? {
        println!("{message}");
    }
    for (i, sheet) in doc.sheets.iter().enumerate() {
        export::write(&folder.join(format!("sheet-{}.png", i + 1)), &doc, i)?;
        println!(
            "{}　{} 図形　{} 配線　{} ケーブル",
            sheet.name,
            sheet.shapes.len(),
            sheet.links.len(),
            sheet.breakouts.len()
        );
    }
    Ok(())
}
#[test]
fn compatibility_workbook_has_no_provisional_paths() {
    let doc = verification().unwrap();
    let device = &doc.sheets[0].shapes[0];
    assert_eq!(device.bounds, rect(17, 6, 12, 8));
    assert_eq!(doc.sheets[1].shapes[0].ports.len(), 48);
    for s in &doc.sheets {
        assert!(
            render::render(s, &doc)
                .items
                .iter()
                .all(|item| !item.unresolved)
        );
    }
    assert!(export::xlsx(&doc).is_ok());
}
