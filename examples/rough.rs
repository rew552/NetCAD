//! Four small diagrams drawn only with the standard icons. See Docs/diagram-sources.md.
use netcad::{command::Command::*, *};
use std::path::PathBuf;

fn draw(
    e: &mut Editor,
    lib: &parts::Library,
    title: &str,
    nodes: &[(&str, &str, i32, i32)],
    links: &[(usize, usize)],
) -> Result<()> {
    let name = title.to_owned();
    let sheet = if e.sheet().shapes.is_empty() {
        RenameSheet {
            id: e.sheet().id,
            name,
        }
    } else {
        AddSheet { name }
    };
    let band = rect(1, 1, 38, 2);
    e.apply(&[
        sheet,
        Merge {
            range: band,
            confirm: false,
        },
        SetCell {
            at: band.origin(),
            text: format!("   {title}"),
        },
        FormatCells {
            range: band,
            style: Style {
                color: Some("#FFFFFF".into()),
                fill: Some("#16334D".into()),
                size: Some(20),
                bold: Some(true),
                ..Default::default()
            },
        },
    ])?;
    for &(key, label, column, row) in nodes {
        let alias = format!("icon-{key}");
        let part = lib
            .parts
            .iter()
            .find(|p| p.aliases.first() == Some(&alias))
            .ok_or_else(|| Error::invalid(format!("標準アイコンが見つかりません（{key}）")))?;
        e.apply(&[PlacePart {
            part: Box::new(part.clone()),
            at: Some(pt(1 + column * 8, 5 + row * 8)),
            parent: None,
        }])?;
        let mut shape = e.sheet().shapes.last().unwrap().clone();
        shape.name = label.to_owned();
        e.apply(&[UpdateShape { shape }])?;
    }
    for &(a, b) in links {
        let shapes = &e.sheet().shapes;
        let (from, to) = (&shapes[a], &shapes[b]);
        let mut link = Link::new(
            from.anchor_towards(to.bounds.center()),
            to.anchor_towards(from.bounds.center()),
        );
        link.relation = Relation::Network;
        e.apply(&[AddLink { link }])?;
    }
    ensure!(
        e.sheet().links.iter().all(|l| !l.route.unresolved),
        "{title} の接続を確認してください"
    );
    Ok(())
}
fn diagrams() -> Result<Document> {
    let mut e = Editor::new();
    let lib = parts::Library::standard()?;
    draw(
        &mut e,
        &lib,
        "社内 LAN と無線認証",
        &[
            ("pc", "無線端末", 0, 0),
            ("ap", "無線 AP", 1, 0),
            ("switch", "スイッチ", 2, 0),
            ("auth", "認証（RADIUS）", 4, 0),
            ("wlc", "無線制御（WLC）", 2, 1),
        ],
        &[(0, 1), (1, 2), (2, 3), (2, 4)],
    )?;
    draw(
        &mut e,
        &lib,
        "拠点間接続と VPN の予備経路",
        &[
            ("site", "拠点", 0, 0),
            ("router", "拠点ルーター", 1, 0),
            ("private-wan", "閉域網", 2, 0),
            ("router", "接続ルーター", 3, 0),
            ("cloud", "クラウド", 4, 0),
            ("vpn", "拠点 VPN GW", 1, 1),
            ("internet", "インターネット", 2, 1),
            ("vpn", "対向 VPN GW", 3, 1),
        ],
        &[
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 4),
            (1, 5),
            (5, 6),
            (6, 7),
            (7, 3),
        ],
    )?;
    draw(
        &mut e,
        &lib,
        "Web 公開と名前解決",
        &[
            ("pc", "ブラウザー", 0, 0),
            ("internet", "インターネット", 1, 0),
            ("proxy", "リバースプロキシ", 2, 0),
            ("firewall", "FW", 3, 0),
            ("lb", "負荷分散", 4, 0),
            ("dns", "DNS", 0, 1),
            ("vm", "Web VM", 4, 1),
            ("database", "データベース", 3, 1),
        ],
        &[(0, 1), (1, 2), (2, 3), (3, 4), (0, 5), (4, 6), (6, 7)],
    )?;
    draw(
        &mut e,
        &lib,
        "データセンターからクラウドへのバックアップ",
        &[
            ("datacenter", "データセンター", 0, 0),
            ("hypervisor", "仮想化ホスト", 1, 0),
            ("backup", "バックアップ", 2, 0),
            ("storage", "ローカル保管", 3, 0),
            ("cloud", "クラウド保管", 4, 0),
            ("vm", "仮想マシン", 1, 1),
            ("monitoring", "監視", 4, 1),
        ],
        &[(0, 1), (1, 2), (2, 3), (3, 4), (1, 5), (4, 6)],
    )?;
    e.apply(&[AddSheet {
        name: "標準アイコン".into(),
    }])?;
    let icons: Vec<_> = lib
        .parts
        .iter()
        .filter(|p| !p.is_template() && p.uses.contains(&parts::DiagramUse::Rough))
        .enumerate()
        .map(|(i, p)| PlacePart {
            part: Box::new(p.clone()),
            at: Some(pt(1 + (i % 6) as i32 * 8, 1 + (i / 6) as i32 * 6)),
            parent: None,
        })
        .collect();
    e.apply(&icons)?;
    Ok(e.doc().clone())
}

#[test]
fn the_four_diagrams_use_the_icons_on_the_last_sheet() {
    let doc = diagrams().unwrap();
    assert_eq!(doc.sheets.len(), 5);
    let all = &doc.sheets[4];
    assert_eq!(all.shapes.len(), 36);
    assert!(all.links.is_empty());
    for (sheet, (icons, wires)) in doc.sheets.iter().zip([(5, 4), (8, 8), (8, 7), (7, 6)]) {
        assert_eq!((sheet.shapes.len(), sheet.links.len()), (icons, wires));
        for shape in &sheet.shapes {
            assert!(
                shape.part.is_some()
                    && all
                        .shapes
                        .iter()
                        .any(|s| s.part == shape.part && s.icon == shape.icon)
            );
        }
    }
}

fn main() -> Result<()> {
    let dir = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .expect("新しい出力先を指定してください"),
    );
    std::fs::create_dir(&dir)?;
    let doc = diagrams()?;
    let file = dir.join("Rough.ncad");
    storage::Lease::acquire(&file)?.save(&doc, None)?;
    let (saved, _) = storage::read(&file)?;
    ensure!(doc == saved, "再読込で図が変わりました");
    for (i, sheet) in saved.sheets.iter().enumerate() {
        println!(
            "{}  {} 記号  {} 接続",
            sheet.name,
            sheet.shapes.len(),
            sheet.links.len()
        );
        for kind in ["svg", "png"] {
            export::write(&dir.join(format!("rough-{}.{kind}", i + 1)), &saved, i)?;
        }
    }
    ensure!(
        export::write(&dir.join("Rough.xlsx"), &saved, 0)?.is_empty(),
        "Excel 出力に警告があります"
    );
    Ok(())
}
