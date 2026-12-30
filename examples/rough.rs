//! Editable diagrams and an index of each icon library. See Docs/diagram-sources.md.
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
            .ok_or_else(|| Error::invalid(format!("アイコンが見つかりません（{key}）")))?;
        e.apply(&[PlacePart {
            part: Box::new(part.clone()),
            at: Some(pt(1 + column * 8, 5 + row * 8)),
            parent: None,
        }])?;
        let mut shape = e.sheet().shapes.last().unwrap().clone();
        shape.name = label.to_owned();
        // The examples use short captions and align the symbols on an 8-cell grid.
        shape.bounds.w = 6;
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
    let bundled = parts::Bundled::load()?;
    let lib = bundled.all;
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
    draw(
        &mut e,
        &lib,
        "AWS の Web 配信",
        &[
            ("pc", "ブラウザー", 0, 0),
            ("aws:cdn", "CloudFront", 1, 0),
            ("aws:l7", "ALB", 2, 0),
            ("aws:instance", "Amazon EC2", 3, 0),
            ("aws:sql", "Amazon RDS", 4, 0),
            ("aws:dns", "Route 53", 0, 1),
            ("aws:object", "Amazon S3", 1, 1),
        ],
        &[(0, 1), (1, 2), (2, 3), (3, 4), (0, 5), (1, 6)],
    )?;
    draw(
        &mut e,
        &lib,
        "Azure のハブとスポーク",
        &[
            ("site", "拠点", 0, 0),
            ("azure:dedicated", "ExpressRoute", 1, 0),
            ("azure:vnet", "ハブ VNet", 2, 0),
            ("azure:peer", "VNet ピアリング", 3, 0),
            ("azure:vnet", "スポーク VNet", 4, 0),
            ("azure:endpoint", "Private Endpoint", 4, 1),
            ("azure:object", "Blob Storage", 3, 1),
        ],
        &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6)],
    )?;
    draw(
        &mut e,
        &lib,
        "Google Cloud の VPC 接続",
        &[
            ("users", "利用者", 0, 0),
            ("gcp:l7", "外部 ALB", 1, 0),
            ("gcp:runtime", "Cloud Run", 2, 0),
            ("gcp:vnet", "VPC", 3, 0),
            ("gcp:instance", "Compute Engine", 4, 0),
            ("gcp:cache", "Memorystore", 3, 1),
        ],
        &[(0, 1), (1, 2), (2, 3), (3, 4), (3, 5)],
    )?;
    draw(
        &mut e,
        &lib,
        "Oracle Cloud の閉域接続",
        &[
            ("datacenter", "データセンター", 0, 0),
            ("oci:dedicated", "FastConnect", 1, 0),
            ("oci:transit", "DRG", 2, 0),
            ("oci:vnet", "VCN", 3, 0),
            ("oci:subnet", "サブネット", 4, 0),
            ("oci:instance", "OCI Compute", 4, 1),
        ],
        &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5)],
    )?;
    draw(
        &mut e,
        &lib,
        "VMware NSX の階層ルーティング",
        &[
            ("router", "上流ルーター", 0, 0),
            ("vmware:nsx-tier0", "NSX Tier-0", 1, 0),
            ("vmware:nsx-tier1", "NSX Tier-1", 2, 0),
            ("vmware:vnet", "NSX Segment", 3, 0),
            ("vmware:vm", "Web VM 1", 4, 0),
            ("vmware:vm", "Web VM 2", 3, 1),
        ],
        &[(0, 1), (1, 2), (2, 3), (3, 4), (3, 5)],
    )?;
    let standard: Vec<_> = lib.parts[..bundled.generic_count]
        .iter()
        .filter(|p| !p.is_template() && p.uses == [parts::DiagramUse::Rough])
        .collect();
    index(&mut e, "標準アイコン", &standard)?;
    for pack in &bundled.icons {
        let items: Vec<_> = pack
            .members
            .iter()
            .map(|&id| lib.get(id).unwrap())
            .collect();
        index(&mut e, pack.name, &items)?;
    }
    Ok(e.doc().clone())
}

// Preserve the palette order. A category heading spans the same columns
// as the icons below it, including when longer service names need more room.
fn index(e: &mut Editor, title: &str, items: &[&parts::Part]) -> Result<()> {
    let mut commands = vec![AddSheet { name: title.into() }];
    let step = items
        .iter()
        .map(|p| p.drawing.shapes[0].bounds.w + 2)
        .max()
        .unwrap_or(7)
        .max(8);
    let cols = (60 / step).clamp(4, 6);
    let mut row = 1;
    for category in items.chunk_by(|a, b| a.category == b.category) {
        let first = &category[0];
        let range = rect(1, row, cols * step, 2);
        commands.extend([
            Merge {
                range,
                confirm: false,
            },
            SetCell {
                at: range.origin(),
                text: format!("   {title}　／　{}", first.category),
            },
            FormatCells {
                range,
                style: Style {
                    fill: first.drawing.shapes[0].style.stroke.clone(),
                    color: Some("#FFFFFF".into()),
                    size: Some(17),
                    bold: Some(true),
                    ..Default::default()
                },
            },
        ]);
        row += 3;
        for (i, &p) in category.iter().enumerate() {
            let offset = (step - p.drawing.shapes[0].bounds.w) / 2;
            commands.push(PlacePart {
                part: Box::new(p.clone()),
                at: Some(pt(
                    1 + (i as i32 % cols) * step + offset,
                    row + (i as i32 / cols) * 6,
                )),
                parent: None,
            });
        }
        row += category.len().div_ceil(cols as usize) as i32 * 6;
    }
    e.apply(&commands)?;
    Ok(())
}

#[test]
fn example_diagrams_use_the_same_icons_as_the_nine_libraries() {
    let doc = diagrams().unwrap();
    let examples = [
        (5, 4),
        (8, 8),
        (8, 7),
        (7, 6),
        (7, 6),
        (7, 6),
        (6, 5),
        (6, 5),
        (6, 5),
    ];
    let (drawings, catalogs) = doc.sheets.split_at(examples.len());
    assert_eq!(catalogs.len(), 9);
    assert_eq!(catalogs[0].name, "標準アイコン");
    assert_eq!(catalogs[0].shapes.len(), 136);
    let mut icons = std::collections::HashMap::new();
    for sheet in catalogs {
        assert!(sheet.links.is_empty());
        for (i, s) in sheet.shapes.iter().enumerate() {
            assert!(icons.insert(s.part.unwrap(), &s.icon).is_none());
            assert!(
                !sheet.shapes[..i]
                    .iter()
                    .any(|t| s.bounds.intersects(t.bounds)),
                "{}",
                s.name
            );
        }
    }
    assert_eq!(icons.len(), 469);
    for (sheet, (count, wires)) in drawings.iter().zip(examples) {
        assert_eq!((sheet.shapes.len(), sheet.links.len()), (count, wires));
        for shape in &sheet.shapes {
            assert_eq!(icons[&shape.part.unwrap()], &shape.icon);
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
