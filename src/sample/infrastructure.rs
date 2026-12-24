//! Fictional examples, assembled from the same portable definitions as the palette.
//! These are editable diagrams, not equipment configuration or cabling rules.
use super::*;
use Relation::{Network, Physical};
use Side::*;
use parts::Library;

struct Example {
    e: Editor,
    lib: Library,
}
fn face(shape: Id, side: Side, offset: i32) -> Endpoint {
    Endpoint::Anchor {
        shape,
        side,
        offset,
    }
}
impl Example {
    fn sheet(&self) -> &Sheet {
        self.e.sheet()
    }
    fn bar(&mut self, r: Rect, text: &str, color: &str, ink: &str, size: u8) -> Result<()> {
        self.e.apply(&[
            Merge {
                range: r,
                confirm: false,
            },
            SetCell {
                at: r.origin(),
                text: format!("   {text}"),
            },
            FormatCells {
                range: r,
                style: Style {
                    bold: Some(true),
                    size: Some(size),
                    fill: Some(color.into()),
                    color: Some(ink.into()),
                    ..Default::default()
                },
            },
        ])
    }
    fn start(&mut self, name: &str, title: &str, description: &str, width: i32) -> Result<()> {
        let first = self.e.doc().sheets.len() == 1 && self.sheet().empty();
        self.e.apply(&[if first {
            RenameSheet {
                id: self.sheet().id,
                name: name.into(),
            }
        } else {
            AddSheet { name: name.into() }
        }])?;
        let n = self.e.doc().sheets.len();
        self.bar(
            rect(1, 1, 4, 2),
            &format!("{n:02}"),
            "#087D80",
            "#FFFFFF",
            20,
        )?;
        self.bar(rect(5, 1, width - 4, 2), title, "#183651", "#FFFFFF", 21)?;
        self.bar(rect(1, 3, width, 1), description, "#E9F2F6", "#34556B", 13)
    }
    fn place(&mut self, key: &str, parent: Option<Id>, at: Point, name: &str) -> Result<Id> {
        let p = self
            .lib
            .parts
            .iter()
            .find(|p| p.aliases.first().is_some_and(|s| s == key))
            .ok_or_else(|| Error::invalid(format!("標準部品がありません。{key}")))?;
        let first = self.sheet().shapes.len();
        self.e.apply(&[PlacePart {
            part: Box::new(p.clone()),
            at: Some(at),
            parent,
        }])?;
        let id = self.sheet().shapes[first].id;
        if !name.is_empty() {
            self.rename(id, name)?;
        }
        Ok(id)
    }
    fn put(&mut self, key: &str, x: i32, y: i32, name: &str) -> Result<Id> {
        self.place(key, None, pt(x, y), name)
    }
    fn inside(&mut self, parent: Id, key: &str, x: i32, y: i32, name: &str) -> Result<Id> {
        self.place(key, Some(parent), pt(x, y), name)
    }
    fn rename(&mut self, id: Id, text: &str) -> Result<()> {
        let mut shape = self.sheet().shape(id)?.clone();
        shape.name = text.into();
        self.e.apply(&[UpdateShape { shape }])
    }
    fn size(&mut self, id: Id, w: i32, h: i32) -> Result<()> {
        let bounds = Rect {
            w,
            h,
            ..self.sheet().shape(id)?.bounds
        };
        self.e.apply(&[Resize { id, bounds }])
    }
    fn child(&self, id: Id, name: &str) -> Result<Id> {
        self.sheet()
            .children(id)
            .find(|p| p.name == name)
            .map(|p| p.id)
            .ok_or_else(|| Error::invalid(format!("内部部品がありません。{name}")))
    }
    fn port(&self, id: Id, port: usize) -> Result<Endpoint> {
        let p = self
            .sheet()
            .shape(id)?
            .ports
            .get(port)
            .ok_or_else(|| Error::invalid("サンプルのポート番号が不正です"))?;
        Ok(Endpoint::Port {
            shape: id,
            port: p.id,
        })
    }
    fn wire(
        &mut self,
        a: Endpoint,
        b: Endpoint,
        relation: Relation,
        name: &str,
        profile: &str,
    ) -> Result<Id> {
        let mut l = Link::new(a, b);
        l.name = name.into();
        l.relation = relation;
        if !profile.is_empty() {
            l.preset = Some(preset(&self.e, profile));
        }
        let id = l.id;
        self.e.apply(&[AddLink { link: l }])?;
        Ok(id)
    }
    fn cable(&mut self, a: (Id, usize), b: (Id, usize), name: &str, profile: &str) -> Result<Id> {
        self.wire(
            self.port(a.0, a.1)?,
            self.port(b.0, b.1)?,
            Physical,
            name,
            profile,
        )
    }
    fn legend(&mut self, x: i32, y: i32, w: i32) -> Result<()> {
        let mut shape = Shape::new(Kind::Legend, "凡例", rect(x, y, w, 1));
        shape.entries = self.e.doc().legend_candidates(self.sheet(), &[]);
        shape.vertical = true;
        shape.style.stroke = Some("#ADC5D2".into());
        self.e.apply(&[AddShape { shape }])
    }
    fn vsphere(&mut self) -> Result<()> {
        self.start(
            "仮想基盤",
            "vSphere    分散スイッチとホスト別の割当",
            "実線は各 VM の接続先と vmnic の割当。破線は vDS への参加。ホスト内の通信はプロキシスイッチが処理し、外部への転送時に uplink を利用。",
            72,
        )?;
        self.put("vds_pair", 3, 6, "")?;
        self.legend(1, 42, 72)
    }
    fn network(&mut self) -> Result<()> {
        self.start(
            "冗長ネットワーク",
            "ネットワーク    冗長ファイアウォールと負荷分散",
            "上段のスイッチから FW までの二重化、HA 用接続、業務サービスの経路を分けて表示。",
            58,
        )?;
        let a = self.put("firewall", 6, 20, "FW-A")?;
        let b = self.put("firewall", 40, 20, "FW-B")?;
        let mut ports = self.sheet().shape(b)?.ports.clone();
        ports[4].side = Left;
        self.e.apply(&[SetPorts {
            shape: b,
            ports,
            confirm: false,
        }])?;
        self.cable((a, 4), (b, 4), "HA", "")?;
        for (i, fw) in [a, b].into_iter().enumerate() {
            let x = 6 + i as i32 * 34;
            let sw = self.put("switch", x, 6, &format!("Core-0{}", i + 1))?;
            let mut members = vec![];
            for n in 0..2 {
                let id = self.cable((sw, n), (fw, n), "", "10G SR")?;
                members.push(id);
                let mut link = self.sheet().link(id)?.clone();
                link.trunk = vec![preset(&self.e, "業務系"), preset(&self.e, "管理系")];
                self.e.apply(&[UpdateLink { link }])?;
            }
            let lag = Shape::automatic_bundle(Kind::Lag, format!("LAG {}", i + 1), members);
            self.e.apply(&[AddShape { shape: lag }])?;
        }
        let lb = self.put("lb", 23, 34, "LB-01")?;
        for (i, fw) in [a, b].into_iter().enumerate() {
            self.wire(
                self.port(fw, 2)?,
                face(lb, if i == 0 { Left } else { Right }, 4),
                Network,
                "業務系",
                "",
            )?;
            let server = self.put("server", 7 + 29 * i as i32, 47, &format!("WEB-0{}", i + 1))?;
            self.wire(
                self.port(lb, i + 1)?,
                face(server, Top, 7),
                Network,
                "HTTPS",
                "",
            )?;
        }
        self.legend(1, 54, 58)
    }
    fn expansion(&mut self) -> Result<()> {
        self.start(
            "増設・分岐",
            "物理配線    増設カードとブレークアウト",
            "シャーシ内の増設カードは個別に選択可能。下段は 48 ポート機器。",
            54,
        )?;
        let chassis = self.put("chassis", 3, 6, "Modular SW-01")?;
        self.size(chassis, 50, 10)?;
        let a = self.inside(chassis, "linecard", 5, 10, "Slot 1")?;
        let b = self.inside(chassis, "linecard", 31, 10, "Slot 2")?;
        let target = self.put("switch48", 4, 27, "Access SW-01")?;
        self.cable((a, 0), (target, 0), "10 GbE", "10G SR")?;
        let mut cable = Breakout::new(pt(36, 20), Bottom, 4, "100G", "25G")?;
        cable.input.end = self.port(b, 2)?;
        for (i, leg) in cable.outputs.iter_mut().enumerate() {
            leg.end = self.port(target, 14 + i)?;
        }
        self.e.apply(&[AddBreakout { cable }])?;
        self.legend(1, 38, 54)
    }
    fn rack(&mut self) -> Result<()> {
        self.start(
            "ラックと設備",
            "サーバー設備    NIC・HBA・電源の接続",
            "装着先はラックと筐体の内側、接続先はポート間の配線で表示。",
            62,
        )?;
        let rack = self.put("rack", 3, 6, "Rack A")?;
        self.size(rack, 58, 18)?;
        let sv = self.inside(rack, "server_io", 5, 10, "AP-01")?;
        let nic = self.child(sv, "NIC 1")?;
        let hba = self.child(sv, "FC HBA")?;
        let psu = self.child(sv, "PSU")?;
        let panel = self.put("patch", 6, 32, "Patch 01")?;
        let fc = self.put("fc", 24, 32, "FC-SW-01")?;
        let pdu = self.put("pdu", 42, 32, "PDU A")?;
        for i in 0..2 {
            self.cable((nic, i), (panel, i + 1), "", "10G SR")?;
            self.cable((hba, i), (fc, i + 1), "", "FC")?;
            self.cable((psu, i), (pdu, i + 1), "", "")?;
        }
        self.legend(1, 43, 62)
    }
    fn cloud(&mut self) -> Result<()> {
        self.start(
            "クラウド",
            "クラウド    サブネットとサービスの接続",
            "論理接続のみを表示。物理ポートの指定は不要。",
            54,
        )?;
        self.put("subnets", 3, 6, "")?;
        self.legend(1, 38, 54)
    }
    fn hyperv(&mut self) -> Result<()> {
        self.start("Hyper-V","Hyper-V    仮想スイッチの接続範囲",
            "独立した 3 台の例。外部は管理 OS 共有と SET を使用。内部とプライベートは物理 NIC に接続しません。", 89)?;
        for (i, (part, caption)) in [
            ("hv_ext", "外部　／　物理ネットワークへ"),
            ("hv_int", "内部　／　VM 同士と管理 OS"),
            ("hv_priv", "プライベート　／　VM 同士のみ"),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 3 + 29 * i as i32;
            self.bar(rect(x, 6, 27, 2), caption, "#DDEEF4", "#153F63", 16)?;
            self.put(part, x, 9, &format!("HV-0{}", i + 1))?;
        }
        self.legend(1, 34, 89)
    }
    fn ontap(&mut self) -> Result<()> {
        self.start("ONTAP","ONTAP    LIF のホームと現在位置",
            "同じブロードキャストドメインの例。lif01 は Node-02 へ移行済み。SVM 所属とホームは維持。上流スイッチとクラスターネットワークは省略。", 64)?;
        self.put("cluster_pair", 3, 6, "")?;
        self.legend(1, 44, 64)
    }
    fn storage(&mut self) -> Result<()> {
        self.start("NAS 利用","ONTAP    NFS の公開パスと SMB の共有",
            "実線で接続先のデータ LIF、破線でマウント元・共有元を表示。fs01 は SMB サーバー名。認証、スイッチ、予備経路を省略。", 80)?;
        self.put("ontap_nas", 3, 6, "")?;
        self.legend(1, 36, 80)
    }
    fn san(&mut self) -> Result<()> {
        self.start("SAN 利用","ONTAP    iSCSI・FC の接続と LUN マッピング",
            "各ホストの代表パスを 1 本ずつ抜粋。接続先、igroup に登録した識別子、利用する LUN を表示。冗長経路、ゾーニングとマルチパス設定は省略。",80)?;
        self.put("ontap_san", 3, 6, "")?;
        self.legend(1, 41, 80)
    }
    fn sas(&mut self) -> Result<()> {
        self.start(
            "SAS とシェルフ",
            "FAS8700 HA    DS224C 3 段と IOM12 の SAS 配線",
            "0a は先頭棚、0d は末尾棚の反対系統へ。棚間は各 IOM の 3 → 1。速度は 1 レーン当たり。",
            54,
        )?;
        self.bar(
            rect(1, 4, 54, 1),
            "SAS-3 部分のみ。クラスタ、HA インターコネクト、データ・管理ネットワーク、電源は省略。",
            "#E9F2F6",
            "#34556B",
            13,
        )?;
        self.put("fas_stack", 4, 7, "")?;
        self.legend(1, 69, 54)
    }
}

pub struct ExampleInfo {
    pub key: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub usage: parts::DiagramUse,
    build: fn(&mut Example) -> Result<()>,
}

impl ExampleInfo {
    const fn new(
        key: &'static str,
        title: &'static str,
        description: &'static str,
        usage: parts::DiagramUse,
        build: fn(&mut Example) -> Result<()>,
    ) -> Self {
        Self {
            key,
            title,
            description,
            usage,
            build,
        }
    }
}

use parts::DiagramUse as Use;
pub const EXAMPLES: &[ExampleInfo] = &[
    ExampleInfo::new(
        "network",
        "冗長ネットワーク",
        "上流スイッチからファイアウォールまでの配線と HA 接続。",
        Use::Physical,
        Example::network,
    ),
    ExampleInfo::new(
        "vsphere",
        "vSphere 仮想基盤",
        "2 台で共有する分散ポートグループと、ホスト別の物理 NIC 割当。",
        Use::Logical,
        Example::vsphere,
    ),
    ExampleInfo::new(
        "expansion",
        "増設と分岐",
        "増設カードから 48 ポートの機器へ。ブレークアウトの分岐と接続先を確認。",
        Use::Physical,
        Example::expansion,
    ),
    ExampleInfo::new(
        "rack",
        "ラックと設備",
        "ラック内のサーバー、NIC、HBA と電源の接続先。",
        Use::Physical,
        Example::rack,
    ),
    ExampleInfo::new(
        "cloud",
        "クラウド",
        "サブネットごとのサービスと通信経路。",
        Use::Logical,
        Example::cloud,
    ),
    ExampleInfo::new(
        "hyperv",
        "Hyper-V",
        "外部・内部・プライベートの各仮想スイッチから接続できる範囲。",
        Use::Logical,
        Example::hyperv,
    ),
    ExampleInfo::new(
        "ontap",
        "ONTAP",
        "SVM に所属する LIF とノード側ポートの対応。",
        Use::Logical,
        Example::ontap,
    ),
    ExampleInfo::new(
        "storage",
        "NAS 利用",
        "NFS と SMB の公開パス・データ LIF・利用先を区別。",
        Use::Logical,
        Example::storage,
    ),
    ExampleInfo::new(
        "sas",
        "SAS とシェルフ",
        "コントローラーから IOM A と IOM B へ。棚間の SAS 配線を追えます。",
        Use::Physical,
        Example::sas,
    ),
    ExampleInfo::new(
        "san",
        "SAN 利用",
        "iSCSI・FC の接続先と igroup ごとの LUN マッピング。",
        Use::Logical,
        Example::san,
    ),
];

pub fn example_info(key: &str) -> Result<&'static ExampleInfo> {
    EXAMPLES
        .iter()
        .find(|e| e.key == key)
        .ok_or_else(|| Error::invalid("作例が見つかりません"))
}

fn build_examples(examples: &[ExampleInfo]) -> Result<Document> {
    let mut demo = Example {
        e: Editor::new(),
        lib: parts::Bundled::load()?.all,
    };
    for example in examples {
        (example.build)(&mut demo)?;
    }
    let first = demo.e.doc().sheets[0].id;
    demo.e.apply(&[SelectSheet { id: first }])?;
    Ok(demo.e.doc().clone())
}

/// Build just the requested drawing, with its own IDs and definitions.
pub fn example_sheet(key: &str) -> Result<Document> {
    build_examples(std::slice::from_ref(example_info(key)?))
}

pub fn infrastructure() -> Result<Document> {
    build_examples(EXAMPLES)
}
