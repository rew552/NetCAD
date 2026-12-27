//! A hand-authored fictional installation, constructed exclusively with public commands.
use crate::{command::Command::*, *};

/// Original physical palette used by the example drawings and older files.
/// Blank documents never load these definitions or reserve these colors.
pub fn example_document() -> Document {
    let mut out = vec![];
    let mut push = |name: &str, stroke: &str, attrs: &[(&str, &str)]| {
        out.push(Preset {
            id: Id::new_v4(),
            category: Category::Physical,
            name: name.to_string(),
            attrs: attrs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            style: Style {
                stroke: Some(stroke.into()),
                width: Some(2),
                dashed: Some(false),
                ..Default::default()
            },
            hidden: false,
        });
    };
    for (name, color) in [
        ("1GbE", "#475569"),
        ("10GbE", "#1771AB"),
        ("25GbE", "#07856E"),
        ("40GbE", "#C1650A"),
        ("100GbE", "#7F4CAD"),
        ("200GbE", "#AA215C"),
        ("400GbE", "#AF502E"),
        ("800GbE", "#33722C"),
        ("FC", "#075985"),
        ("IB", "#6B7280"),
    ] {
        push(name, color, &[("speed", name)]);
    }
    for (name, speed, medium, standard, color) in [
        ("SAS A", "12 Gbit/s", "SAS", "SAS-3", "#087985"),
        ("SAS B", "12 Gbit/s", "SAS", "SAS-3", "#8153A5"),
        ("1G BASE-T", "1GbE", "銅線", "1000BASE-T", "#475569"),
        ("1G SX", "1GbE", "MMF", "1000BASE-SX", "#A94209"),
        ("1G LX", "1GbE", "SMF", "1000BASE-LX", "#A04879"),
        ("10G DAC", "10GbE", "DAC", "", "#087479"),
        ("10G SR", "10GbE", "MMF", "10GBASE-SR", "#007875"),
        ("10G LR", "10GbE", "SMF", "10GBASE-LR", "#3367BF"),
        ("25G DAC", "25GbE", "DAC", "", "#7052A3"),
        ("100G AOC", "100GbE", "AOC", "", "#184F7B"),
    ] {
        push(
            name,
            color,
            &[("speed", speed), ("medium", medium), ("standard", standard)],
        );
    }
    Document {
        presets: out,
        ..Default::default()
    }
}

fn heading(e: &mut Editor, title: &str, subtitle: &str) -> Result<()> {
    let mut ops = vec![];
    for (y, h, s, bg, fg, size) in [
        (1, 2, title, "#16334D", "#FFFFFF", 21),
        (3, 1, subtitle, "#E8F3F7", "#244D63", 13),
    ] {
        let range = rect(1, y, 44, h);
        ops.extend([
            Merge {
                range,
                confirm: false,
            },
            SetCell {
                at: range.origin(),
                text: format!("   {s}"),
            },
            FormatCells {
                range,
                style: Style {
                    color: Some(fg.into()),
                    fill: Some(bg.into()),
                    size: Some(size),
                    bold: Some(y == 1),
                    ..Default::default()
                },
            },
        ]);
    }
    e.apply(&ops)
}
fn preset(e: &Editor, name: &str) -> Id {
    e.doc().presets.iter().find(|p| p.name == name).unwrap().id
}
fn device(name: &str, x: i32, y: i32, w: i32) -> Shape {
    let mut s = Shape::new(Kind::Device, name, rect(x, y, w, 2));
    s.style.stroke = Some("#285777".into());
    s
}
fn ports(s: &mut Shape, side: Side, n: u16, prefix: &str) {
    let row = s.ports.len() as u32 + 1;
    for i in 1..=n {
        s.ports.push(Port {
            id: Id::new_v4(),
            name: format!("{prefix}{i}"),
            side,
            row,
            ..Default::default()
        });
    }
}
fn port(s: &Shape, i: usize) -> Endpoint {
    Endpoint::Port {
        shape: s.id,
        port: s.ports[i].id,
    }
}
fn attach(s: &Shape, side: Side, i: i32) -> Endpoint {
    Endpoint::Anchor {
        shape: s.id,
        side,
        offset: i,
    }
}
fn add_legend(e: &mut Editor, at: Point) -> Result<()> {
    let mut shape = Shape::new(Kind::Legend, "凡例", rect(at.x, at.y, 44, 1));
    shape.entries = e.doc().legend_candidates(e.sheet(), &[]);
    shape.vertical = true;
    shape.style.stroke = Some("#ACC1CA".into());
    e.apply(&[AddShape { shape }])
}

pub fn example() -> Result<Document> {
    let mut e = Editor::from_document(example_document())?;
    e.apply(&[RenameSheet {
        id: e.sheet().id,
        name: "物理構成".into(),
    }])?;
    heading(
        &mut e,
        "本社ネットワーク　／　物理構成図",
        "01    サーバールーム        •        コアスイッチと機器の接続",
    )?;
    let mut ops = vec![];
    let mut switches = vec![];
    for (i, x) in [3, 25].into_iter().enumerate() {
        let mut s = device(&format!("コア SW-0{}", i + 1), x, 6, 14);
        ports(&mut s, Side::Bottom, 7, "TE");
        ports(
            &mut s,
            if i == 0 { Side::Right } else { Side::Left },
            1,
            "QS",
        );
        s.icon = "switch".into();
        ops.push(AddShape { shape: s.clone() });
        switches.push(s);
    }
    let mut peer = Link::new(port(&switches[0], 7), port(&switches[1], 7));
    peer.preset = Some(preset(&e, "100GbE"));
    peer.name = "Peer".into();
    ops.push(AddLink { link: peer });
    for (i, (x, name)) in [
        (3, "WEB-01"),
        (13, "APP-01"),
        (25, "DB-01"),
        (35, "STORAGE"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut s = device(name, x, 17, 8);
        s.icon = if i == 3 { "storage" } else { "server" }.into();
        s.attrs.insert(
            "role".into(),
            ["Web", "アプリケーション", "データベース", "共有ストレージ"][i].into(),
        );
        ports(&mut s, Side::Top, 2, "GE");
        ops.push(AddShape { shape: s.clone() });
        let mut ids = vec![];
        for j in 0..2 {
            let mut link = Link::new(port(&switches[i / 2], (i % 2) * 5 + j), port(&s, j));
            link.preset = Some(preset(&e, if i < 2 { "10GbE" } else { "25GbE" }));
            ids.push(link.id);
            ops.push(AddLink { link });
        }
        if i == 0 || i == 3 {
            let mut g = Shape::automatic_bundle(
                if i == 0 { Kind::Lag } else { Kind::Team },
                if i == 0 { "LAG 1" } else { "Team A" },
                ids,
            );
            g.style.stroke = Some("#658098".into());
            ops.push(AddShape { shape: g });
        }
    }
    e.apply(&ops)?;
    add_legend(&mut e, pt(1, 24))?;
    e.apply(&[AddSheet {
        name: "論理構成".into(),
    }])?;
    heading(
        &mut e,
        "本社ネットワーク　／　論理構成図",
        "02    セグメント        •        ネットワーク定義と VLAN",
    )?;
    let mut networks = vec![];
    for (name, vlan, subnet, color) in [
        ("業務系", "10", "192.0.2.0/24", "#2563EB"),
        ("管理系", "20", "198.51.100.0/24", "#16803D"),
    ] {
        let preset = Preset {
            id: Id::new_v4(),
            category: Category::Network,
            name: name.into(),
            attrs: [
                ("vlan".into(), vlan.into()),
                ("subnet".into(), subnet.into()),
            ]
            .into(),
            style: Style {
                dashed: Some(false),
                ..render::stroke(color, 2)
            },
            ..Default::default()
        };
        networks.push(preset.id);
        e.apply(&[AddPreset { preset }])?;
    }
    let mut top = Shape::new(Kind::Segment, "業務ネットワーク", rect(3, 6, 40, 2));
    top.preset = Some(networks[0]);
    let mut bottom = Shape::new(Kind::Segment, "管理ネットワーク", rect(3, 19, 40, 2));
    bottom.preset = Some(networks[1]);
    let mut a = device("コア SW-01", 6, 12, 10);
    a.icon = "switch".into();
    let mut b = device("コア SW-02", 30, 12, 10);
    b.icon = "switch".into();
    let mut ops = vec![&top, &bottom, &a, &b]
        .into_iter()
        .map(|s| AddShape { shape: s.clone() })
        .collect::<Vec<_>>();
    for (d, i) in [(&a, 8), (&b, 32)] {
        for (start, end) in [
            (attach(&top, Side::Bottom, i), attach(d, Side::Top, 5)),
            (attach(d, Side::Bottom, 5), attach(&bottom, Side::Top, i)),
        ] {
            let mut link = Link::new(start, end);
            link.relation = Relation::Network;
            ops.push(AddLink { link });
        }
    }
    let mut l = Link::new(attach(&a, Side::Right, 1), attach(&b, Side::Left, 1));
    l.relation = Relation::Network;
    l.trunk = networks;
    ops.push(AddLink { link: l });
    e.apply(&ops)?;
    add_legend(&mut e, pt(1, 23))?;
    e.apply(&[AddSheet {
        name: "作業メモ".into(),
    }])?;
    heading(
        &mut e,
        "作業メモ　／　変更履歴",
        "03    記入例        •        表のセルは自由に編集できます",
    )?;
    let mut rows = vec![];
    for (n, texts) in [
        ["版", "対象", "変更内容", "確認"],
        ["1.0", "物理構成", "コアスイッチの接続を記入", "済"],
        ["1.1", "論理構成", "管理系の VLAN を追記", "作業中"],
        ["1.2", "全体", "レビュー用ファイルを出力", "未着手"],
    ]
    .iter()
    .enumerate()
    {
        for (j, (x, w)) in [(1, 5), (6, 10), (16, 22), (38, 7)]
            .iter()
            .copied()
            .enumerate()
        {
            let r = rect(x, 6 + 2 * n as i32, w, 2);
            let s = Style {
                bold: Some(n == 0),
                color: Some(if n == 0 { "#FFFFFF" } else { "#1F3957" }.into()),
                fill: Some(
                    if n == 0 {
                        "#186D76"
                    } else if n % 2 == 0 {
                        "#F2F7F8"
                    } else {
                        "#FFFFFF"
                    }
                    .into(),
                ),
                align: Some(if j == 2 { Align::Left } else { Align::Center }),
                ..Default::default()
            };
            rows.extend([
                Merge {
                    range: r,
                    confirm: false,
                },
                SetCell {
                    at: r.origin(),
                    text: texts[j].into(),
                },
                FormatCells { range: r, style: s },
                Borders {
                    range: r,
                    mode: Border::Outline,
                },
            ]);
        }
    }
    e.apply(&rows)?;
    Ok(e.doc().clone())
}

mod infrastructure;
pub use infrastructure::{EXAMPLES, ExampleInfo, example_info, example_sheet, infrastructure};
