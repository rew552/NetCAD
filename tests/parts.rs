use netcad::{
    parts::{Library, Part},
    *,
};
fn named<'a>(lib: &'a Library, name: &str) -> &'a Part {
    lib.parts.iter().find(|p| p.name() == name).unwrap()
}

fn place(e: &mut Editor, part: &Part, at: Point, parent: Option<Id>) -> Id {
    let start = e.sheet().shapes.len();
    e.apply(&[Command::PlacePart {
        part: Box::new(part.clone()),
        at: parent.is_none().then_some(at),
        parent,
    }])
    .unwrap();
    e.sheet().shapes[start].id
}

#[test]
fn cloud_and_vendor_symbols_are_editable_parts_with_searchable_roles() {
    let lib = parts::Bundled::load().unwrap().all;
    for (query, name) in [
        ("クラウド 仮想ネットワーク", "仮想ネットワーク"),
        ("専用接続 アイコン", "専用接続"),
        ("ＡＷＳ　オブジェクトストレージ", "Amazon S3"),
        ("Azure オブジェクトストレージ", "Blob Storage"),
        ("Google Cloud コンテナ GKE", "GKE"),
        ("OCI FastConnect", "FastConnect"),
        ("AWS VNet", "Amazon VPC"),
        ("VMware Manager", "vCenter Server"),
        ("Azure Directory", "Entra Domain Services"),
        ("OCI Files", "File Storage"),
        ("Azure L4 AppGW", "Application Gateway"),
        ("OCI L4 HTTP", "Load Balancer"),
        ("OCI L3 NLB", "Network Load Balancer"),
        ("VMware NSX T0", "NSX Tier-0"),
        ("Microsoft Entra 認証", "Entra ID"),
        ("Cisco 認証", "Cisco ISE"),
        ("NetApp レプリケーション", "SnapMirror"),
    ] {
        let part = lib
            .parts
            .iter()
            .find(|p| p.name() == name && p.uses == [parts::DiagramUse::Rough] && p.matches(query))
            .unwrap_or_else(|| panic!("missing {name} for {query}"));
        assert_eq!(part.uses, [parts::DiagramUse::Rough]);
        assert!(!part.is_template() && part.additions.is_empty());
        let mut e = Editor::new();
        let id = place(&mut e, part, pt(2, 2), None);
        let shape = e.sheet().shape(id).unwrap();
        assert_eq!(shape.name, name);
        assert_eq!(shape.kind, Kind::Icon);
        assert!(shape.ports.is_empty() && shape.asset.is_none());
        assert!(e.sheet().links.is_empty());
        assert!(e.undo());
        assert!(e.sheet().empty());
    }
}

#[test]
fn product_families_group_switches_without_model_or_topology_variants() {
    let bundled = parts::Bundled::load().unwrap();
    let icons = &bundled.all.parts[bundled.generic_count..];
    let find = |q: &str| {
        icons
            .iter()
            .filter(|p| p.uses == [parts::DiagramUse::Rough] && !p.is_template() && p.matches(q))
            .map(|p| p.drawing.shapes[0].icon.as_str())
            .collect::<Vec<_>>()
    };
    for (q, key) in [
        ("Catalyst アクセススイッチ", "cisco:catalyst-switch"),
        ("Cisco コアスイッチ", "cisco:catalyst-switch"),
        ("Catalyst StackWise", "cisco:stackwise"),
        ("Cisco スタック", "cisco:stackwise"),
        ("Nexus Spine", "cisco:nexus-switch"),
        ("Nexus ボーダーリーフ", "cisco:nexus-switch"),
        ("ISR ルーター", "cisco:isr"),
        ("ASR ルーター", "cisco:asr"),
        ("NCS ルーター", "cisco:ncs-router"),
        ("Meraki MR", "cisco:meraki-ap"),
        ("Meraki 無線AP", "cisco:meraki-ap"),
        ("Cisco ACI", "cisco:fabric"),
        ("Cisco MDS", "cisco:mds"),
        ("NetApp FAS", "netapp:fas"),
        ("NetApp ASA", "netapp:asa"),
        ("Windows クライアント", "ms:windows-client"),
        ("ＡＷＳ エススリー", "aws:object"),
    ] {
        assert_eq!(find(q), [key], "{q}");
    }
    for q in [
        "Cisco Catalyst 9300",
        "Ｃ９５００",
        "Nexus 9000",
        "Cisco N9K",
        "Cisco 管理・ソフトウェア",
    ] {
        assert!(find(q).is_empty(), "{q}");
    }
    let cisco = bundled.icons.iter().find(|p| p.name == "Cisco").unwrap();
    for &id in &cisco.members {
        let p = bundled.all.get(id).unwrap();
        assert!(!p.name().chars().any(|c| c.is_ascii_digit()));
        assert_eq!(p.name(), p.drawing.shapes[0].name);
        match p.drawing.shapes[0].icon.as_str() {
            "cisco:stackwise" => assert_eq!(p.category, "Catalyst"),
            "cisco:fabric" => assert_eq!(p.category, "ACI"),
            "cisco:manager" | "cisco:sdwan-manager" => assert_eq!(p.category, "ネットワーク管理"),
            _ => {}
        }
    }
    assert_eq!(cisco.members.len(), 27);
    assert_eq!(
        bundled
            .icons
            .iter()
            .find(|p| p.name == "NetApp")
            .unwrap()
            .members
            .len(),
        23
    );
}

#[test]
fn vendor_role_search_distinguishes_services_from_devices() {
    let lib = parts::Bundled::load().unwrap().all;
    for (key, role, unrelated) in [
        (
            "aws:storage-gateway",
            "ハイブリッドストレージ",
            "ストレージ制御装置",
        ),
        ("aws:account", "AWS アカウント", "プロジェクト"),
        ("azure:subscription", "サブスクリプション", "テナント"),
        ("gcp:project", "プロジェクト", "subscription"),
        ("gcp:cloud-router", "BGP 経路交換", "ルートテーブル"),
        ("ms:intune", "デバイス管理", "スマートフォン"),
        ("ms:onedrive", "ファイル同期", "object"),
        ("azure:iot-hub", "メッセージ", "センサー"),
        ("oci:service-gateway", "サービスゲートウェイ", "endpoint"),
        ("netapp:svm", "SVM", "サーバー"),
        ("netapp:local-tier", "ディスク集合", "ディスクシェルフ"),
        ("netapp:fabricpool", "階層化", "object"),
        (
            "cisco:secure-client",
            "VPN クライアント",
            "VPN ゲートウェイ",
        ),
        ("cisco:sdwan-manager", "集中管理", "ルーター"),
        ("vmware:nsx-tier1", "T1 論理ルーター", "ルートテーブル"),
        ("vmware:port-group", "ポートグループ", "subnet"),
        ("vmware:vds", "分散仮想スイッチ", "fabric"),
        ("vmware:vmkernel", "vmk ホスト仮想NIC", "物理NIC"),
    ] {
        let p = lib
            .parts
            .iter()
            .find(|p| {
                p.aliases
                    .first()
                    .is_some_and(|a| a.strip_prefix("icon-") == Some(key))
            })
            .unwrap();
        assert!(p.matches(role), "{key} missing {role}");
        assert!(!p.matches(unrelated), "{key} matched {unrelated}");
        assert!(p.matches(key) && p.matches(&format!("icon-{key}")));
        assert!(p.matches(&format!("ＩＣＯＮ {role}")));
        assert!(!p.matches(&format!("{key} {unrelated}")));
    }
}

#[test]
fn rough_roles_are_searchable_and_place_only_a_single_editable_icon() {
    let lib = Library::standard().unwrap();
    let mut e = Editor::new();
    for (i, (key, queries)) in [
        ("site", ["支店", "branch", "office"]),
        ("datacenter", ["データセンタ", "data center", "DC"]),
        ("internet", ["公衆網", "Internet", "インターネット"]),
        ("private-wan", ["閉域網", "private WAN", "MPLS"]),
        ("vpn", ["仮想専用網", "VPN gateway", "VPN GW"]),
        ("wlc", ["無線制御", "wireless LAN controller", "WLC"]),
        ("auth", ["認証", "authentication", "RADIUS"]),
        ("dns", ["名前解決", "domain name system", "DNS"]),
        ("proxy", ["リバースプロキシ", "reverse proxy", "プロキシ"]),
        ("monitoring", ["監視", "monitoring", "NMS"]),
        ("backup", ["バックアップ", "backup", "復元"]),
        ("server", ["DHCP", "web server", "Webサーバー"]),
        ("switch", ["スイッチ", "switch", "SW"]),
        ("firewall", ["ファイアウォール", "firewall", "FW"]),
        ("ap", ["アクセスポイント", "access point", "AP"]),
        ("cloud", ["クラウド", "cloud", "利用者・拠点"]),
    ]
    .into_iter()
    .enumerate()
    {
        let alias = format!("icon-{key}");
        let part = lib
            .parts
            .iter()
            .find(|p| p.aliases.first() == Some(&alias))
            .unwrap_or_else(|| panic!("missing {alias}"));
        for q in queries {
            assert!(part.matches(&format!("アイコン {q}")), "{key} / {q}");
        }
        if key == "wlc" {
            assert!(part.matches("無線LANコントローラー"));
            assert!(part.matches("アイコン ＷＬＣ"));
        }
        assert_eq!(part.uses, [parts::DiagramUse::Rough]);
        assert!(!part.is_template() && part.additions.is_empty());
        let id = place(
            &mut e,
            part,
            pt(2 + 8 * (i % 4) as i32, 2 + 7 * (i / 4) as i32),
            None,
        );
        let s = e.sheet().shape(id).unwrap();
        assert_eq!(
            (s.kind, s.icon.as_str(), s.part),
            (Kind::Icon, key, Some(part.id()))
        );
        assert!(s.ports.is_empty() && s.asset.is_none());
        assert_eq!(e.sheet().shapes.len(), i + 1);
    }
    assert!(e.sheet().links.is_empty());
    assert_eq!(
        storage::decode(&storage::encode(e.doc()).unwrap()).unwrap(),
        *e.doc()
    );
}

#[test]
fn compact_cards_match_port_pitch_face_out_and_fill_a_row_before_growing_the_host() {
    let lib = Library::standard().unwrap();
    for bottom in [true, false] {
        let mut e = Editor::new();
        let mut host = Shape::new(Kind::Device, "SV-01", rect(2, 4, 16, 11));
        host.container = true;
        host.heading_bottom = bottom;
        let id = host.id;
        e.apply(&[Command::AddShape {
            shape: host.clone(),
        }])
        .unwrap();
        let y = host.content_area().y + 1;
        for (i, name) in ["NIC", "HBA", "NIC"].into_iter().enumerate() {
            let p = named(&lib, name);
            let card = place(&mut e, p, Point::default(), Some(id));
            let s = e.sheet().shape(card).unwrap();
            assert_eq!(s.bounds, rect(3 + 5 * i as i32, y, 4, 5));
            assert_eq!(s.name, ["NIC 1", "HBA 1", "NIC 2"][i]);
            assert_eq!(s.bounds.w, s.ports.len() as i32 * 2);
            let face = if bottom { Side::Top } else { Side::Bottom };
            assert!(s.port_layout().iter().all(|p| p.side == face));
            assert_eq!(e.sheet().shape(id).unwrap().bounds, host.bounds);
        }
        let before = e.snapshot();
        let next = place(&mut e, named(&lib, "NIC"), Point::default(), Some(id));
        assert_eq!(e.sheet().shape(next).unwrap().bounds, rect(3, y + 6, 4, 5));
        assert!(
            e.sheet()
                .shape(id)
                .unwrap()
                .content_area()
                .encloses(e.sheet().shape(next).unwrap().bounds)
        );
        assert!(e.undo());
        assert_eq!(e.snapshot(), before);
    }
}

#[test]
fn new_card_uses_the_empty_slot_without_covering_a_cable_or_moving_existing_equipment() {
    let lib = Library::standard().unwrap();
    let mut e = Editor::new();
    let mut host = Shape::new(Kind::Device, "SV-01", rect(2, 3, 16, 9));
    host.container = true;
    let id = host.id;
    let mut fixed = Shape::new(Kind::Device, "予約", rect(12, 6, 5, 5));
    fixed.parent = Some(id);
    let wire = Link::new(Endpoint::free(5, 6), Endpoint::free(5, 15));
    e.apply(&[
        Command::AddShape {
            shape: host.clone(),
        },
        Command::AddShape {
            shape: fixed.clone(),
        },
        Command::AddLink { link: wire },
    ])
    .unwrap();
    let links = e.sheet().links.clone();
    let card = place(&mut e, named(&lib, "NIC"), Point::default(), Some(id));
    let part = e.sheet().shape(card).unwrap();
    assert_eq!(part.bounds.y, 6);
    assert!(part.bounds.x > 5 && part.bounds.right() < 12);
    assert_eq!(e.sheet().shape(fixed.id).unwrap(), &fixed);
    assert_eq!(e.sheet().links, links);
    assert_eq!(e.sheet().shape(id).unwrap().bounds, host.bounds);
    let mut ps = part.ports.clone();
    let old = ps[0].id;
    ps[0].name = "Ethernet1/2/123".to_owned();
    e.apply(&[Command::SetPorts {
        shape: card,
        ports: ps,
        confirm: false,
    }])
    .unwrap();
    let s = e.sheet().shape(card).unwrap();
    assert!(s.bounds.h > 5);
    assert_eq!(s.ports[0].id, old);
}

#[test]
fn a_card_can_make_room_next_to_a_wire_that_runs_through_the_entire_slot() {
    let lib = Library::standard().unwrap();
    let mut e = Editor::new();
    let mut host = Shape::new(Kind::Device, "SV-01", rect(2, 3, 6, 9));
    host.container = true;
    let id = host.id;
    e.apply(&[
        Command::AddShape { shape: host },
        Command::AddLink {
            link: Link::new(Endpoint::free(4, 6), Endpoint::free(4, 70)),
        },
    ])
    .unwrap();
    assert_eq!(e.sheet().links[0].route.points[0], pt(4, 6));
    let card = place(&mut e, named(&lib, "NIC"), Point::default(), Some(id));
    assert_eq!(e.sheet().shape(card).unwrap().bounds, rect(5, 6, 4, 5));
    assert_eq!(e.sheet().shape(id).unwrap().bounds, rect(2, 3, 8, 9));
}

#[test]
fn server_card_template_and_individual_modules_have_matching_compact_dimensions() {
    let lib = Library::standard().unwrap();
    let p = named(&lib, "NIC・HBA 搭載サーバー");
    let root = &p.drawing.shapes[0];
    for (s, name) in
        p.drawing.shapes[1..]
            .iter()
            .zip(["NIC", "HBA", "電源ユニット", "電源ユニット"])
    {
        let q = named(&lib, name);
        assert_eq!(s.bounds.w, q.bounds().w);
        assert_eq!(s.bounds.h, q.bounds().h);
        assert_eq!(s.bounds.w, s.min_size(None).x);
        assert!(root.content_area().encloses(s.bounds));
    }
    assert_eq!(p.bounds().w, 22);
}

#[test]
fn port_modules_fit_in_templates_as_well_as_standalone() {
    let lib = parts::Bundled::load().unwrap().all;
    for (key, expected) in [
        ("vmnic", 1),
        ("pnic", 1),
        ("esxi_std", 2),
        ("san_pair", 4),
        ("dual_power", 2),
        ("iom12", 1),
        ("ds224c", 2),
        ("fas_stack", 6),
    ] {
        let part = lib.parts.iter().find(|p| p.aliases[0] == key).unwrap();
        let mut e = Editor::new();
        place(&mut e, part, pt(3, 3), None);
        for sheet in [&part.drawing, e.sheet()] {
            let mut count = 0;
            for s in &sheet.shapes {
                if !s.ports.is_empty() && (s.parent.is_some() || sheet.shapes.len() == 1) {
                    assert_eq!(s.bounds.w, s.min_size(None).x, "{key} {}", s.name);
                    if let Some(parent) = s.parent {
                        assert!(
                            sheet
                                .shape(parent)
                                .unwrap()
                                .content_area()
                                .encloses(s.bounds)
                        );
                    }
                    count += 1;
                }
            }
            assert_eq!(count, expected, "{key}");
            for link in &sheet.links {
                assert_eq!(
                    link.route.points.first(),
                    Some(&sheet.resolve(&link.start).unwrap().0)
                );
                assert_eq!(
                    link.route.points.last(),
                    Some(&sheet.resolve(&link.end).unwrap().0)
                );
                assert!(!link.route.unresolved);
                if key == "dual_power"
                    || key == "san_pair"
                        && link.route.points.first().unwrap().x
                            == link.route.points.last().unwrap().x
                {
                    assert_eq!(link.route.points.len(), 2, "{key} {:?}", link.route.points);
                }
            }
        }
    }
}

#[test]
fn generic_diagrams_have_matching_ports_embedded_parts_and_addition_choices() {
    use parts::DiagramUse::{Logical, Physical};
    let lib = Library::standard().unwrap();
    for p in &lib.parts {
        if p.uses.contains(&Logical) {
            assert!(
                p.drawing.shapes.iter().all(|s| s.ports.is_empty()),
                "{}",
                p.name()
            );
        }
        if p.uses.contains(&Physical) {
            assert!(
                p.drawing
                    .shapes
                    .iter()
                    .flat_map(|s| &s.ports)
                    .all(|port| port.name != "VIP"),
                "{}",
                p.name()
            );
        }
        for id in p
            .additions
            .iter()
            .copied()
            .chain(p.drawing.shapes.iter().filter_map(|s| s.part))
        {
            let referenced = lib.get(id).unwrap();
            for mode in &p.uses {
                assert!(
                    referenced.uses.contains(mode),
                    "{} ({mode:?}) -> {}",
                    p.name(),
                    referenced.name()
                );
            }
        }
    }
}

#[test]
fn common_physical_and_logical_devices_have_editable_interfaces() {
    let lib = Library::standard().unwrap();
    for (name, ports) in [
        ("4ポート NIC", &["p1", "p2", "p3", "p4"][..]),
        ("回線終端装置（ONU）", &["光", "UNI"][..]),
        ("IP 電話", &["SW", "PC"][..]),
        ("仮想化ホスト（物理）", &["p1", "p2", "p1", "p2"][..]),
        (
            "IP ストレージ",
            &["LAN1", "LAN2", "MGMT", "LAN1", "LAN2", "MGMT"][..],
        ),
    ] {
        let part = named(&lib, name);
        let mut e = Editor::new();
        let root = place(&mut e, part, pt(1, 1), None);
        let shapes = &e.sheet().shapes;
        assert_eq!(
            shapes
                .iter()
                .flat_map(|s| &s.ports)
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>(),
            ports
        );
        for child in &shapes[1..] {
            assert_eq!(child.parent, Some(root));
            assert!(shapes[0].content_area().encloses(child.bounds));
        }
        assert!(e.undo() && e.sheet().empty());
    }
    let lb = named(&lib, "ロードバランサー（論理）");
    let mut e = Editor::new();
    let root = place(&mut e, lb, pt(2, 2), None);
    assert_eq!(e.sheet().children(root).count(), 2);
    let link = &e.sheet().links[0];
    assert_eq!(link.relation, Relation::Network);
    assert_eq!(link.start.target_id(), Some(child(e.sheet(), root, "VIP")));
    assert_eq!(
        link.end.target_id(),
        Some(child(e.sheet(), root, "サーバープール"))
    );
    assert_eq!(
        named(&lib, "無線 LAN（SSID）").drawing.shapes[0].kind,
        Kind::Segment
    );
    let vrf = named(&lib, "VRF");
    assert_eq!(
        lib.get(vrf.additions[0]).unwrap().name(),
        "VLAN インターフェース"
    );
}

#[test]
fn all_bundled_parts_can_be_placed_and_saved_independently() {
    let lib = parts::Bundled::load().unwrap().all;
    assert_eq!(lib, Library::decode(&lib.encode().unwrap()).unwrap());
    assert!(named(&lib, "VMkernel NIC").matches("vsphere VMK0"));
    assert_eq!(
        named(&lib, "48ポートスイッチ").drawing.shapes[0]
            .ports
            .len(),
        48
    );
    for p in &lib.parts {
        assert_eq!(p.bounds().w % 2, 0, "default width of {}", p.name());
        let mut e = Editor::new();
        let id = place(&mut e, p, pt(2, 3), None);
        assert_eq!(
            e.sheet().shape(id).unwrap().part,
            Some(p.drawing.shapes[0].part.unwrap_or_else(|| p.id()))
        );
        assert_ne!(id, p.drawing.shapes[0].id);
        assert_eq!(e.sheet().shapes.len(), p.drawing.shapes.len());
        assert_eq!(
            *e.doc(),
            storage::decode(&storage::encode(e.doc()).unwrap()).unwrap()
        );
    }
}

#[test]
fn handoff_includes_referenced_candidates_but_not_customer_context() {
    let lib = Library::standard().unwrap();
    let mut e = Editor::new();
    let sw = place(&mut e, named(&lib, "モジュール式スイッチ"), pt(3, 3), None);
    let other = place(&mut e, named(&lib, "ルーター"), pt(43, 3), None);
    let mut shape = e.sheet().shape(other).unwrap().clone();
    shape.attrs.insert("notes".into(), "元案件の情報".into());
    e.apply(&[
        Command::UpdateShape { shape },
        Command::AddLink {
            link: Link::new(
                e.sheet().shape(sw).unwrap().anchor_at(pt(21, 4)),
                e.sheet().shape(other).unwrap().anchor_at(pt(43, 4)),
            ),
        },
    ])
    .unwrap();
    let mut custom = Part::capture(e.doc(), e.sheet().id, &[sw], "自社スイッチ", "拠点").unwrap();
    let card = named(&lib, "8ポート増設カード");
    custom.additions.push(card.id());
    let mut store = lib.clone();
    store.parts.push(custom.clone());
    let bytes = store.subset(&[custom.id()]).unwrap().encode().unwrap();
    assert!(!std::str::from_utf8(&bytes).unwrap().contains("元案件"));
    let received = Library::decode(&bytes).unwrap();
    assert_eq!(received.parts.len(), 2);
    let mut new = Editor::new();
    let root = received.get(custom.id()).unwrap();
    let parent = place(&mut new, root, pt(3, 3), None);
    assert!(new.sheet().links.is_empty());
    let p = received.get(root.additions[0]).unwrap();
    let a = place(&mut new, p, pt(0, 0), Some(parent));
    let b = place(&mut new, p, pt(0, 0), Some(parent));
    let (first, second) = (new.sheet().shape(a).unwrap(), new.sheet().shape(b).unwrap());
    assert!(!first.bounds.intersects(second.bounds));
    assert_ne!(first.ports[0].id, second.ports[0].id);
    assert!(
        new.sheet()
            .shape(parent)
            .unwrap()
            .bounds
            .encloses(second.bounds)
    );
    assert!(new.undo());
    assert_eq!(new.sheet().children(parent).count(), 1);
    assert!(new.redo());
    let part = Part::capture(new.doc(), new.sheet().id, &[parent], "構成一式", "複合機器").unwrap();
    drop(received);
    let mut receiver = Editor::new();
    let id = place(&mut receiver, &part, pt(4, 4), None);
    assert_eq!(receiver.sheet().children(id).count(), 2);
    assert!(export::xlsx(receiver.doc()).is_ok());
}

#[test]
fn imports_are_idempotent_and_keep_the_correct_version_of_each_dependency() {
    let lib = Library::standard().unwrap();
    let original = named(&lib, "モジュール式スイッチ");
    let mut changed = lib.subset(&[original.id()]).unwrap();
    let card = changed
        .parts
        .iter_mut()
        .find(|p| p.id() == original.additions[0])
        .unwrap();
    card.drawing.shapes[0].name = "スロットA".into();
    let merged = lib.merged(&changed).unwrap();
    assert_eq!(merged.parts.len(), lib.parts.len() + 2);
    assert_eq!(merged, merged.merged(&changed).unwrap());
    let imported = merged
        .parts
        .iter()
        .find(|p| p.name() == original.name() && p.id() != original.id())
        .unwrap();
    assert_eq!(
        merged.get(imported.additions[0]).unwrap().drawing.shapes[0].name,
        "スロットA"
    );
    assert_eq!(
        merged.get(original.additions[0]).unwrap().drawing.shapes[0].name,
        "Slot 1"
    );
    let mut broken = changed.clone();
    broken.parts.pop();
    assert!(lib.merged(&broken).is_err());
    let mut broken = changed.clone();
    broken.parts[0].drawing.shapes[0].asset = Some(Id::new_v4());
    assert!(lib.merged(&broken).is_err());
    let mut broken = changed.clone();
    broken.version += 1;
    assert!(lib.merged(&broken).is_err());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("parts.ncadlib");
    let lease = storage::Lease::acquire(&path).unwrap();
    let rev = lease.save_library(&lib, None).unwrap();
    assert!(lease.save_library(&broken, Some(&rev)).is_err());
    assert_eq!(Library::read(&path).unwrap(), lib);
    std::fs::write(&path, b"{").unwrap();
    assert!(lease.save_library(&merged, Some(&rev)).is_err());
    assert_eq!(std::fs::read(path).unwrap(), b"{");
}

#[test]
fn an_automatic_lag_avoids_a_region_title_without_moving_its_wires() {
    let lib = Library::standard().unwrap();
    let mut e = Editor::new();
    place(
        &mut e,
        named(&lib, "LAG と 802.1Q トランク"),
        pt(5, 5),
        None,
    );
    let before = e.snapshot();
    let lag = before.sheets[0]
        .shapes
        .iter()
        .find(|s| s.kind == Kind::Lag)
        .unwrap();
    assert!(!lag.manual_bundle);
    let title = Shape::new(Kind::Region, "A", rect(12, 17, 4, 6));
    assert!(lag.bounds.intersects(title.bounds));
    e.apply(&[Command::AddShape {
        shape: title.clone(),
    }])
    .unwrap();
    let moved = e.sheet().shape(lag.id).unwrap();
    assert!(!moved.bounds.intersects(title.bounds));
    assert!(!moved.manual_bundle);
    assert_eq!(moved.members, lag.members);
    assert_eq!(e.sheet().links, before.sheets[0].links);
    assert!(e.undo());
    assert_eq!(e.snapshot(), before);
}

#[test]
fn editing_columns_inside_the_switch_keeps_stationary_lag_members_straight() {
    let lib = parts::Bundled::load().unwrap().all;
    let mut e = Editor::new();
    place(
        &mut e,
        named(&lib, "LAG と 802.1Q トランク"),
        pt(5, 5),
        None,
    );
    let before = e.snapshot();
    for count in [-2, 2] {
        e.apply(&[Command::Space {
            axis: Axis::Column,
            at: 6,
            count,
            confirm: false,
        }])
        .unwrap();
        let old = &before.sheets[0];
        assert_eq!(e.sheet().links, old.links);
        let lag = old.shapes.iter().find(|s| s.kind == Kind::Lag).unwrap();
        assert_eq!(e.sheet().shape(lag.id).unwrap().bounds, lag.bounds);
        if e.snapshot() != before {
            assert!(e.undo());
            assert_eq!(e.snapshot(), before);
        }
    }
}

#[test]
fn inserting_rows_at_one_stack_port_keeps_the_two_return_paths_in_their_lanes() {
    let lib = Library::standard().unwrap();
    let mut e = Editor::new();
    place(&mut e, named(&lib, "スイッチスタック"), pt(5, 5), None);
    let tap = e.sheet().links[0].tap_at(pt(9, 16)).unwrap();
    e.apply(&[Command::AddLink {
        link: Link::new(tap, Endpoint::free(2, 16)),
    }])
    .unwrap();
    let old = e.sheet().links.clone();
    let row = old[0].route.points[0].y;
    for count in [2, -2] {
        e.apply(&[Command::Space {
            axis: Axis::Row,
            at: row,
            count,
            confirm: false,
        }])
        .unwrap();
        // The branch follows the original bend, even as its position as a
        // fraction of the cable length changes.
        assert_eq!(
            e.sheet().links.last().unwrap().route.points[0],
            pt(9, 16 + count.max(0))
        );
        for l in &old {
            let mut expected = l.route.clone();
            if count > 0 {
                for p in &mut expected.points {
                    if p.y > row {
                        p.y += count;
                    }
                }
            }
            assert_eq!(e.sheet().link(l.id).unwrap().route, expected);
        }
    }
}

#[test]
fn restoring_a_lan_attachment_removes_the_temporary_dogleg() {
    let lib = Library::standard().unwrap();
    let mut e = Editor::new();
    place(&mut e, named(&lib, "L3 スイッチと VLAN"), pt(5, 5), None);
    let old = e.sheet().links[0].clone();
    for count in [2, -2] {
        e.apply(&[Command::Space {
            axis: Axis::Column,
            at: old.route.points[0].x,
            count,
            confirm: false,
        }])
        .unwrap();
        let line = e.sheet().link(old.id).unwrap();
        if count > 0 {
            assert_eq!(line.route.points.len(), 4);
        } else {
            assert_eq!(line, &old);
        }
    }
}

#[test]
fn removing_a_column_gap_does_not_leave_a_fold_at_the_storage_anchor() {
    let lib = parts::Bundled::load().unwrap().all;
    let mut e = Editor::new();
    place(&mut e, named(&lib, "SAN の LUN 利用"), pt(5, 5), None);
    let before = e.snapshot();
    for count in [2, -2] {
        e.apply(&[Command::Space {
            axis: Axis::Column,
            at: 40,
            count,
            confirm: false,
        }])
        .unwrap();
        assert!(e.sheet().links.iter().all(|l| !l.route.unresolved));
    }
    for l in &before.sheets[0].links {
        assert_eq!(e.sheet().link(l.id).unwrap().route, l.route);
    }
}

#[test]
fn growing_the_switch_away_from_its_anchor_does_not_bend_the_guest_wire() {
    let lib = parts::Bundled::load().unwrap().all;
    let mut e = Editor::new();
    place(&mut e, named(&lib, "外部（管理共有＋SET）"), pt(5, 5), None);
    let [old, lead] = ["vNIC0", "管理 OS vNIC"].map(|name| {
        let sheet = e.sheet();
        let nic = sheet.shapes.iter().find(|s| s.name == name).unwrap();
        sheet
            .links
            .iter()
            .find(|l| l.start.owner() == Some(nic.id))
            .unwrap()
            .clone()
    });
    for count in [2, -2] {
        e.apply(&[Command::Space {
            axis: Axis::Column,
            at: 11,
            count,
            confirm: false,
        }])
        .unwrap();
        assert_eq!(e.sheet().link(old.id).unwrap().route, old.route);
        let path = &e.sheet().link(lead.id).unwrap().route.points;
        if count > 0 {
            // The vNIC moved two columns to the right, while the switch
            // grew on the right. Turn in the gap and approach once.
            let [a, b] = [lead.route.points[0], lead.route.points[1]];
            assert_eq!(
                path,
                &[
                    a.shifted(pt(2, 0)),
                    a.shifted(pt(2, 1)),
                    a.shifted(pt(0, 1)),
                    b
                ]
            );
        } else {
            assert_eq!(path, &lead.route.points);
        }
    }
}

#[test]
fn candidate_insertion_in_a_switch_preserves_lower_components_and_connections() {
    let lib = parts::Bundled::load().unwrap().all;
    let mut e = Editor::new();
    let root = place(&mut e, named(&lib, "ESXi 内部ネットワーク"), pt(4, 6), None);
    let vs = e
        .sheet()
        .children(root)
        .find(|s| s.name == "vSwitch0")
        .unwrap()
        .id;
    let pg = named(&lib, "ポートグループ");
    for _ in 0..4 {
        let prior = e.snapshot();
        place(&mut e, pg, pt(0, 0), Some(vs));
        let children: Vec<_> = e.sheet().children(root).collect();
        for (i, c) in children.iter().enumerate() {
            assert!(children[..i].iter().all(|p| !p.bounds.intersects(c.bounds)));
        }
        assert_eq!(e.sheet().links.len(), 4);
        for wire in &e.sheet().links {
            assert!(!wire.route.unresolved, "{:?}", wire.route);
        }
        assert!(e.undo());
        assert_eq!(e.snapshot(), prior);
        assert!(e.redo());
    }
    assert_eq!(e.sheet().children(vs).count(), 6);
}

#[test]
fn shared_destinations_survive_rename_move_detach_and_regular_copy() {
    use Command::*;
    let lib = parts::Bundled::load().unwrap().all;
    let mut e = Editor::new();
    let host = named(&lib, "ESXi 内部ネットワーク");
    let a = place(&mut e, host, pt(2, 2), None);
    let b = place(&mut e, host, pt(40, 2), None);
    let vds = place(&mut e, named(&lib, "分散スイッチ vDS"), pt(10, 35), None);
    let pg = place(
        &mut e,
        named(&lib, "分散ポートグループ"),
        pt(0, 0),
        Some(vds),
    );
    let ds = place(&mut e, named(&lib, "共有データストア"), pt(45, 35), None);
    let sw = place(&mut e, named(&lib, "スイッチ"), pt(76, 4), None);
    let mut using = vec![];
    for (index, id) in [a, b].into_iter().enumerate() {
        for (dest, relation, offset) in [(pg, Relation::Network, 4), (ds, Relation::Storage, 8)] {
            let mut l = Link::new(
                Endpoint::Anchor {
                    shape: id,
                    side: Side::Bottom,
                    offset,
                },
                Endpoint::Anchor {
                    shape: dest,
                    side: Side::Top,
                    offset: (index + 1) as i32 * 3,
                },
            );
            l.relation = relation;
            using.push(l.id);
            e.apply(&[AddLink { link: l }]).unwrap();
        }
        let nic = e.sheet().children(id).find(|s| s.name == "vmnic0").unwrap();
        let link = Link::new(
            Endpoint::Port {
                shape: nic.id,
                port: nic.ports[0].id,
            },
            Endpoint::Port {
                shape: sw,
                port: e.sheet().shape(sw).unwrap().ports[index].id,
            },
        );
        e.apply(&[AddLink { link }]).unwrap();
    }
    let local: Vec<_> = e
        .sheet()
        .shapes
        .iter()
        .filter(|s| s.name == "PG-業務")
        .cloned()
        .collect();
    assert_eq!(local.len(), 2);
    let mut edit = local[0].clone();
    edit.name = "PG-基幹".into();
    e.apply(&[UpdateShape { shape: edit }]).unwrap();
    assert_eq!(*e.sheet().shape(local[1].id).unwrap(), local[1]);
    let mut shared = e.sheet().shape(pg).unwrap().clone();
    shared.name = "dPG-基幹".into();
    e.apply(&[UpdateShape { shape: shared }]).unwrap();
    assert_eq!(
        e.sheet()
            .links
            .iter()
            .filter(|l| l.end.owner() == Some(pg))
            .count(),
        2
    );
    let prior = e.snapshot();
    e.apply(&[Delete {
        ids: vec![using[0]],
        confirm: false,
    }])
    .unwrap();
    assert!(e.sheet().shape(pg).is_ok() && e.sheet().link(using[2]).is_ok());
    e.undo();
    assert_eq!(e.snapshot(), prior);
    e.apply(&[Move {
        ids: vec![a],
        delta: pt(1, 1),
    }])
    .unwrap();
    assert_eq!(e.sheet().link(using[1]).unwrap().end.owner(), Some(ds));
    assert_eq!(e.sheet().links.len(), prior.sheets[0].links.len());
    let old = e.snapshot();
    let n = e.sheet().links.len();
    e.apply(&[Copy {
        selection: Selection::objects(vec![a]),
        to: pt(2, 55),
    }])
    .unwrap();
    assert_eq!(e.sheet().links.len(), n + host.drawing.links.len());
    assert!(
        e.sheet().links[n..]
            .iter()
            .all(|l| l.end.owner() != Some(ds)
                && l.end.owner() != Some(pg)
                && l.end.owner() != Some(sw))
    );
    e.undo();
    e.apply(&[Copy {
        selection: Selection::objects(vec![a, ds]),
        to: pt(3, 65),
    }])
    .unwrap();
    assert_eq!(e.sheet().links.len(), n + host.drawing.links.len() + 1);
    let dup = e.sheet().links[n..]
        .iter()
        .find(|l| l.relation == Relation::Storage)
        .unwrap();
    assert_ne!(dup.start.owner(), Some(a));
    assert_ne!(dup.end.owner(), Some(ds));
    e.undo();
    assert_eq!(e.snapshot(), old);
    let error = e
        .apply(&[Delete {
            ids: vec![ds],
            confirm: false,
        }])
        .unwrap_err();
    assert_eq!(error.code, "confirmation_required");
    assert!(error.message.contains('2'));
    assert_eq!(e.snapshot(), old);
    e.apply(&[Delete {
        ids: vec![ds],
        confirm: true,
    }])
    .unwrap();
    assert!(
        e.sheet()
            .links
            .iter()
            .all(|l| l.relation != Relation::Storage)
    );
    e.undo();
    assert_eq!(e.snapshot(), old);
    e.apply(&[AddSheet {
        name: "別構成".into(),
    }])
    .unwrap();
    let same = place(&mut e, named(&lib, "共有データストア"), pt(46, 35), None);
    let from = old.sheets[0].copy(&Selection::objects(vec![a])).unwrap();
    e.apply(&[Paste {
        data: Box::new(from),
        to: pt(4, 6),
    }])
    .unwrap();
    assert!(e.sheet().links.iter().all(|l| l.end.owner() != Some(same)));
    assert_eq!(
        storage::decode(&storage::encode(e.doc()).unwrap()).unwrap(),
        *e.doc()
    );
}

#[test]
fn captured_parts_reserve_exact_preset_ids_before_matching_equivalent_vlans() {
    let mut source = Document::default();
    let mut a = Preset {
        id: Id::new_v4(),
        category: Category::Network,
        name: "拠点 LAN".into(),
        ..Default::default()
    };
    a.attrs.insert("vlan".into(), "20".into());
    let b = Preset {
        id: Id::new_v4(),
        ..a.clone()
    };
    let c = Preset {
        id: Id::new_v4(),
        ..a.clone()
    };
    source.presets = vec![a.clone(), b.clone(), c.clone()];
    let mut e = Editor::from_document(source).unwrap();
    let mut lan = Shape::new(Kind::Segment, "LAN", rect(4, 3, 12, 3));
    lan.preset = Some(b.id);
    let mut lan2 = Shape::new(Kind::Segment, "LAN 2", rect(4, 9, 12, 3));
    lan2.preset = Some(c.id);
    e.apply(&[
        Command::AddShape { shape: lan.clone() },
        Command::AddShape {
            shape: lan2.clone(),
        },
    ])
    .unwrap();
    let single = Part::capture(e.doc(), e.sheet().id, &[lan.id], "単体", "自作").unwrap();
    let pasted = place(&mut e, &single, pt(25, 3), None);
    assert_eq!(e.sheet().shape(pasted).unwrap().preset, Some(b.id));
    let pair = Part::capture(e.doc(), e.sheet().id, &[lan.id, lan2.id], "2 拠点", "自作").unwrap();
    let destination = Document {
        presets: vec![c.clone(), a.clone()],
        ..Default::default()
    };
    let mut e = Editor::from_document(destination).unwrap();
    place(&mut e, &pair, pt(1, 1), None);
    let saved = storage::decode(&storage::encode(e.doc()).unwrap()).unwrap();
    assert_eq!(saved.presets, vec![c.clone(), a.clone()]);
    assert_eq!(saved.sheets[0].shapes[0].preset, Some(a.id));
    assert_eq!(saved.sheets[0].shapes[1].preset, Some(c.id));
}

#[test]
fn custom_svg_and_definitions_remain_embedded_even_after_id_collisions() {
    use Command::*;
    let mut source = netcad::sample::example_document();
    let mut item = Shape::new(Kind::Device, "実験機", rect(3, 2, 14, 2));
    let asset=Asset{id:Id::new_v4(),name:"自作".into(),svg:r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><rect width="16" height="12" x="1" y="1"/></svg>"#.into()};
    item.asset = Some(asset.id);
    item.preset = Some(source.presets[0].id);
    source.assets.push(asset);
    let mut e = Editor::from_document(source.clone()).unwrap();
    let id = item.id;
    e.apply(&[AddShape { shape: item }]).unwrap();
    let part = Part::capture(e.doc(), e.sheet().id, &[id], "本体", "自作").unwrap();
    assert_eq!((part.assets.len(), part.presets.len()), (1, 1));
    source.assets[0].svg = source.assets[0].svg.replace("16", "15");
    source.presets[0].name = "別設定".into();
    let mut dest = Editor::from_document(source.clone()).unwrap();
    let key = place(&mut dest, &part, pt(1, 1), None);
    let dupe = place(&mut dest, &part, pt(1, 7), None);
    let s = dest.sheet().shape(key).unwrap();
    assert_eq!(
        (dest.doc().assets.len(), dest.doc().presets.len()),
        (2, source.presets.len() + 1)
    );
    assert_ne!(s.asset, Some(source.assets[0].id));
    assert_ne!(s.preset, Some(source.presets[0].id));
    assert_eq!(s.asset, dest.sheet().shape(dupe).unwrap().asset);
    assert!(export::xlsx(dest.doc()).is_ok());
    assert_eq!(
        *dest.doc(),
        storage::decode(&storage::encode(dest.doc()).unwrap()).unwrap()
    );
}

#[test]
fn hyperv_templates_separate_external_internal_and_private_connections() {
    let lib = parts::Bundled::load().unwrap().all;
    for (name, guests, physical, management, embedded, switch) in [
        ("外部（管理共有＋SET）", 1, 2, 1, true, "vSwitch 外部"),
        ("外部（管理共有）", 1, 1, 1, false, "vSwitch 外部"),
        ("外部（VM 専用＋SET）", 1, 2, 0, true, "vSwitch 外部"),
        ("外部（VM 専用）", 1, 1, 0, false, "vSwitch 外部"),
        ("内部スイッチ構成", 1, 0, 1, false, "vSwitch 内部"),
        ("プライベート構成", 2, 0, 0, false, "vSwitch Private"),
    ] {
        let template = named(&lib, name);
        assert!(template.matches("Hyper-V 構成"));
        let mut e = Editor::new();
        let host = place(&mut e, template, pt(0, 0), None);
        let sheet = e.sheet();
        let sw = child(sheet, host, switch);
        let vms = sheet
            .children(host)
            .filter(|s| s.name.starts_with("VM-"))
            .collect::<Vec<_>>();
        assert_eq!(vms.len(), guests);
        let set: Vec<_> = sheet.shapes.iter().filter(|s| s.name == "SET").collect();
        assert_eq!(set.len(), usize::from(embedded));
        let mut source = sw;
        if embedded {
            assert_eq!(
                set[0].parent,
                Some(sw),
                "SET must be embedded in the switch"
            );
            source = set[0].id;
        }
        for vm in vms {
            let nic = child(sheet, vm.id, "vNIC0");
            network_path(sheet, nic, sw);
            assert!(
                sheet
                    .links
                    .iter()
                    .all(|l| l.start.owner() != Some(vm.id) && l.end.owner() != Some(vm.id))
            );
        }
        for (prefix, count, origin) in [("pNIC", physical, source), ("管理 OS", management, sw)] {
            let ports = sheet
                .children(host)
                .filter(|s| s.name.starts_with(prefix))
                .collect::<Vec<_>>();
            assert_eq!(ports.len(), count);
            for p in ports {
                network_path(sheet, p.id, origin);
            }
        }
        assert_eq!(sheet.links.len(), guests + physical + management);
        assert!(
            sheet
                .links
                .iter()
                .all(|l| !l.route.unresolved && l.relation == Relation::Network)
        );
        let copy = storage::decode(&storage::encode(e.doc()).unwrap()).unwrap();
        assert_eq!(&copy, e.doc());
        assert!(export::xlsx(&copy).is_ok());
    }
}

#[test]
fn standard_stands_alone_and_each_product_library_is_portable() {
    let base = Library::standard().unwrap();
    assert_eq!(base, Library::decode(&base.encode().unwrap()).unwrap());
    for name in [
        "仮想マシン",
        "仮想 NIC",
        "共有データストア",
        "FC スイッチ",
        "ディスクシェルフ",
    ] {
        named(&base, name);
    }
    for name in [
        "VMkernel NIC",
        "ESXi 内部ネットワーク",
        "SET チーム",
        "VMFS データストア",
        "SVM",
        "LIF",
    ] {
        assert!(!base.parts.iter().any(|p| p.name() == name), "{name}");
    }
    let mut combined = base.clone();
    for (title, bytes) in parts::PRODUCT_LIBRARIES.iter().chain(parts::ICON_LIBRARIES) {
        let pack = Library::decode(bytes).unwrap();
        let independent = Library::default().merged(&pack).unwrap();
        assert_eq!(independent, pack);
        assert!(!independent.parts.is_empty());
        for part in &pack.parts {
            if let Some(shared) = combined.get(part.id()) {
                assert_eq!(
                    shared, part,
                    "{title} duplicates an incompatible definition"
                );
            }
        }
        combined = combined.merged(&pack).unwrap();
        assert_eq!(combined.merged(&pack).unwrap(), combined);
        for part in &pack.parts {
            assert_eq!(Some(part), combined.get(part.id()));
        }
    }
    // Manual imports above follow filenames. The palette lists clouds first.
    let mut bundled = parts::Bundled::load().unwrap().all;
    combined.parts.sort_by_key(Part::id);
    bundled.parts.sort_by_key(Part::id);
    assert_eq!(combined, bundled);
}

#[test]
fn generic_topologies_keep_real_endpoints_and_distinct_connection_types() {
    let library = Library::standard().unwrap();
    for (name, physical, network, storage) in [
        ("冗長ネットワーク", 5, 0, 0),
        ("冗長ファイアウォール", 2, 0, 0),
        ("LAG と 802.1Q トランク", 2, 0, 0),
        ("2サブネット構成", 0, 5, 0),
        ("拠点間 VPN", 0, 3, 0),
        ("拠点の回線と LAN", 4, 0, 0),
        ("スイッチスタック", 2, 0, 0),
        ("サーバーと ToR", 4, 0, 0),
        ("無線 LAN と PoE", 3, 0, 0),
        ("負荷分散と DB", 0, 5, 0),
        ("サーバークラスター", 0, 1, 2),
        ("仮想化ホストと VM", 0, 3, 0),
        ("SAN 二重化", 6, 0, 0),
        ("SAN の LUN 利用", 0, 4, 1),
        ("ファイル共有", 0, 0, 2),
        ("バックアップと遠隔複製", 0, 3, 0),
        ("電源 A・B 二系統", 4, 0, 0),
    ] {
        let p = named(&library, name);
        assert!(p.is_template() && p.matches("構成 テンプレート"));
        let mut e = Editor::new();
        let original = e.snapshot();
        place(&mut e, p, pt(0, 0), None);
        let sheet = e.sheet();
        let count = |rel| sheet.links.iter().filter(|l| l.relation == rel).count();
        assert_eq!(
            (
                count(Relation::Physical),
                count(Relation::Network),
                count(Relation::Storage)
            ),
            (physical, network, storage),
            "{name}"
        );
        let mut used = std::collections::HashSet::new();
        for l in &sheet.links {
            assert!(!l.route.unresolved && l.route.points.len() >= 2, "{name}");
            for (end, point) in [
                (&l.start, l.route.points.first()),
                (&l.end, l.route.points.last()),
            ] {
                assert!(end.owner().is_some());
                assert_eq!(Some(&sheet.resolve(end).unwrap().0), point, "{name}");
                if l.relation == Relation::Physical {
                    assert!(used.insert(end.port_id().unwrap()), "{name}");
                }
            }
            if name == "SAN の LUN 利用" && l.relation == Relation::Storage {
                assert_eq!(sheet.shape(l.end.owner().unwrap()).unwrap().name, "LUN 01");
            }
        }
        let placed = e.snapshot();
        assert!(e.undo());
        assert_eq!(e.snapshot(), original);
        assert!(e.redo());
        assert_eq!(e.snapshot(), placed);
        assert!(export::xlsx(e.doc()).unwrap().bytes.starts_with(b"PK"));
    }
}

#[test]
fn registered_topology_keeps_each_devices_own_addition_candidates() {
    let mut lib = Library::standard().unwrap();
    let mut source = Editor::new();
    place(
        &mut source,
        named(&lib, "サーバークラスター"),
        pt(3, 4),
        None,
    );
    let roots = source
        .sheet()
        .shapes
        .iter()
        .filter(|s| s.parent.is_none())
        .map(|s| s.id)
        .collect::<Vec<_>>();
    let part = Part::capture(
        source.doc(),
        source.sheet().id,
        &roots,
        "支店システム",
        "マイ構成",
    )
    .unwrap();
    let id = part.id();
    lib.parts.push(part);
    let shared = lib.subset(&[id]).unwrap();
    let imported = Library::decode(&shared.encode().unwrap()).unwrap();
    let mut dst = Editor::new();
    place(&mut dst, imported.get(id).unwrap(), pt(6, 4), None);
    let (host, storage) = (&dst.sheet().shapes[0], &dst.sheet().shapes[2]);
    let choices = |s: &Shape| {
        imported
            .get(s.part.unwrap())
            .unwrap()
            .additions
            .iter()
            .map(|id| imported.get(*id).unwrap().name())
            .collect::<Vec<_>>()
    };
    assert!(choices(host).contains(&"ホスト NIC"));
    assert!(choices(storage).contains(&"LUN"));
    assert!(!choices(storage).contains(&"ホスト NIC"));
    assert_eq!(dst.sheet().links.len(), 3);
    assert_eq!(dst.sheet().children(storage.id).count(), 1);
}

#[test]
fn assembled_devices_are_not_topology_templates() {
    let lib = Library::standard().unwrap();
    for name in ["ディスクシェルフ", "NIC・HBA 搭載サーバー"] {
        let part = named(&lib, name);
        assert!(
            part.drawing.shapes.len() > 1 && !part.is_template(),
            "{name}"
        );
    }
    assert!(named(&lib, "冗長ネットワーク").is_template());
}

#[test]
fn optional_diagram_hints_survive_portable_library_import() {
    let lib = Library::standard().unwrap();
    let base = named(&lib, "ディスクシェルフ");
    let mut plain = serde_json::to_value(base).unwrap();
    plain.as_object_mut().unwrap().remove("uses");
    plain.as_object_mut().unwrap().remove("template");
    let p: netcad::parts::Part = serde_json::from_value(plain.clone()).unwrap();
    assert!(p.uses.is_empty() && !p.is_template());
    let mut improved = p.clone();
    improved.uses = vec![parts::DiagramUse::Physical];
    let old = Library {
        parts: vec![p.clone()],
        ..Default::default()
    };
    let mut both = old.clone();
    for p in &mut both.parts {
        p.additions.clear();
        for s in &mut p.drawing.shapes {
            s.part = None;
        }
    }
    let mut new = both.clone();
    new.parts[0].uses = improved.uses;
    let merged = both.merged(&new).unwrap();
    assert_ne!(merged.parts[0].id(), merged.parts[1].id());
    assert!(merged.parts[0].uses.is_empty());
    plain["uses"] = serde_json::json!(["logical", "logical"]);
    let invalid: netcad::parts::Part = serde_json::from_value(plain).unwrap();
    assert!(invalid.validate().is_err());
}

fn child(sheet: &Sheet, parent: Id, name: &str) -> Id {
    sheet
        .children(parent)
        .find(|s| s.name == name)
        .unwrap_or_else(|| {
            panic!(
                "{name} is absent from {}",
                sheet.shape(parent).unwrap().name
            )
        })
        .id
}

fn network_path(sheet: &Sheet, from: Id, to: Id) {
    assert!(
        sheet.links.iter().any(|l| l.relation == Relation::Network
            && !l.route.unresolved
            && l.start.owner() == Some(from)
            && l.end.owner() == Some(to)),
        "missing {} to {}",
        sheet.shape(from).unwrap().name,
        sheet.shape(to).unwrap().name
    );
}

#[test]
fn esxi_internal_paths() {
    let library = parts::Bundled::load().unwrap().all;
    let host = library
        .parts
        .iter()
        .find(|p| p.aliases.first().is_some_and(|k| k == "esxi_std"))
        .unwrap();
    let mut e = Editor::new();
    let mut groups = vec![];
    for x in [2, 45] {
        let id = place(&mut e, host, pt(x, 2), None);
        let s = e.sheet();
        let guest = child(s, id, "VM-01");
        let vnic = child(s, guest, "vNIC0");
        let vs = child(s, id, "vSwitch0");
        let pg = child(s, vs, "PG-業務");
        let mgmt = child(s, vs, "PG-管理");
        assert_eq!(s.shape(pg).unwrap().attrs["vlan"], "20");
        assert_eq!(s.shape(mgmt).unwrap().attrs["vlan"], "10");
        assert!(s.shape(pg).unwrap().show_details && s.shape(mgmt).unwrap().show_details);
        groups.push(pg);
        network_path(s, vnic, pg);
        network_path(s, child(s, id, "vmk0"), mgmt);
        for name in ["vmnic0", "vmnic1"] {
            let uplink = child(s, id, name);
            network_path(s, uplink, vs);
            assert_eq!(s.shape(uplink).unwrap().ports.len(), 1);
        }
        assert!(!s.links.iter().any(|l| l.relation == Relation::Physical));
    }
    assert_ne!(groups[0], groups[1]);
    assert_eq!(host.name(), "ESXi 内部ネットワーク");
    assert_eq!(named(&library, "ESXi ホスト").drawing.shapes.len(), 1);
    assert_eq!(
        storage::decode(&storage::encode(e.doc()).unwrap()).unwrap(),
        *e.doc()
    );
}

fn connected(part: &Part, parent: Id, source: Id, target: Id) -> Command {
    serde_json::from_value(serde_json::json!({"op":"place_part_connected","part":part,"parent":parent,"source":source,"target":target})).unwrap()
}

#[test]
fn adding_a_second_guest_never_allocates_the_next_ip_address() {
    let lib = parts::Bundled::load().unwrap().all;
    let mut e = Editor::new();
    let host = place(&mut e, named(&lib, "ESXi 内部ネットワーク"), pt(1, 2), None);
    let mut guest = named(&lib, "VM と仮想 NIC").clone();
    for address in [
        "192.0.2.10",
        "2001:db8::10",
        "192.0.2.10/24",
        "2001:db8::10/64",
    ] {
        let root = guest
            .drawing
            .shapes
            .iter_mut()
            .find(|s| s.parent.is_none())
            .unwrap();
        root.name = address.into();
        root.fit(None);
        for _ in 0..2 {
            let id = place(&mut e, &guest, pt(0, 0), Some(host));
            assert_eq!(e.sheet().shape(id).unwrap().name, address);
        }
    }
}

#[test]
fn additions_use_free_columns_before_growing_the_enclosure_into_other_devices() {
    let lib = parts::Bundled::load().unwrap().all;
    for (diagram, host, name, times) in [
        ("分散スイッチ構成", "vDS-01", "分散ポートグループ", 2),
        ("SAN の LUN 利用", "DB-01", "ホスト NIC", 3),
    ] {
        let mut e = Editor::new();
        place(&mut e, named(&lib, diagram), pt(5, 5), None);
        let id = e.sheet().shapes.iter().find(|s| s.name == host).unwrap().id;
        for _ in 0..times {
            place(&mut e, named(&lib, name), Point::default(), Some(id));
        }
        let bounds = e.sheet().shape(id).unwrap().bounds;
        for other in &e.sheet().shapes {
            if other.id != id && other.kind == Kind::Device && other.parent.is_none() {
                assert!(!bounds.intersects(other.bounds), "{host} / {}", other.name);
            }
        }
        assert!(e.sheet().links.iter().all(|l| !l.route.unresolved));
    }
}

#[test]
fn automatic_additions_leave_the_existing_wires_clear_in_every_bundled_drawing() {
    let lib = parts::Bundled::load().unwrap().all;
    let mut blocked = Vec::new();
    for drawing in &lib.parts {
        let mut e = Editor::new();
        place(&mut e, drawing, pt(5, 5), None);
        let before = e.snapshot();
        let sheet = &before.sheets[0];
        for host in sheet.shapes.iter().filter(|s| s.kind == Kind::Device) {
            let Some(parent) = host.part.and_then(|id| lib.get(id)) else {
                continue;
            };
            for part in parent.additions.iter().map(|&id| lib.get(id).unwrap()) {
                if part.attachment_root().is_none() {
                    continue;
                }
                place(&mut e, part, Point::default(), Some(host.id));
                let after = e.sheet();
                let overlaps = after.shapes.iter().enumerate().any(|(i, a)| {
                    a.kind == Kind::Device
                        && after.shapes[..i].iter().any(|b| {
                            b.kind == Kind::Device
                                && a.parent == b.parent
                                && a.bounds.intersects(b.bounds)
                                && !sheet
                                    .shape(a.id)
                                    .ok()
                                    .zip(sheet.shape(b.id).ok())
                                    .is_some_and(|(a, b)| a.bounds.intersects(b.bounds))
                        })
                });
                for old in &sheet.links {
                    let wire = after.link(old.id).unwrap();
                    assert_eq!(wire.start, old.start);
                    assert_eq!(wire.end, old.end);
                }
                if overlaps
                    || after.links.iter().any(|l| l.route.unresolved)
                    || after
                        .breakouts
                        .iter()
                        .flat_map(Breakout::ends)
                        .any(|l| l.route.unresolved)
                {
                    blocked.push((drawing.name(), host.name.clone(), part.name()));
                }
                assert!(e.undo());
                assert_eq!(e.snapshot(), before);
            }
        }
    }
    assert!(blocked.is_empty(), "{blocked:#?}");
}

#[test]
fn every_bundled_connection_choice_routes_without_new_warnings() {
    let lib = parts::Bundled::load().unwrap().all;
    let mut checked = 0;
    for part in &lib.parts {
        let mut e = Editor::new();
        place(&mut e, part, pt(3, 3), None);
        let sheet = e.sheet().clone();
        for owner in &sheet.shapes {
            let Some(parent) = owner.part.and_then(|id| lib.get(id)) else {
                continue;
            };
            for child in parent.additions.iter().map(|&id| lib.get(id).unwrap()) {
                let Some(hint) = &child.connection else {
                    continue;
                };
                for target in hint.candidates(&sheet, owner.id) {
                    // A subsequent VM must leave room for the previous wire's exit.
                    for step in 1..=5 {
                        let before = e.snapshot();
                        e.apply(&[connected(child, owner.id, hint.source, target.id)])
                            .unwrap();
                        let added = e.sheet().links.last().unwrap();
                        assert_eq!(added.end.owner(), Some(target.id));
                        assert_eq!(added.relation, hint.relation);
                        if target.parent == Some(owner.id) {
                            let frame = e.sheet().shape(owner.id).unwrap().bounds;
                            assert!(
                                added.route.points.iter().all(|p| {
                                    frame.x < p.x
                                        && p.x < frame.right()
                                        && frame.y < p.y
                                        && p.y < frame.bottom()
                                }),
                                "{} → {} follows the host outline: {:?}",
                                part.name(),
                                target.name,
                                added.route.points
                            );
                        }
                        for l in e.sheet().links.iter().filter(|l| l.route.unresolved) {
                            assert!(
                                sheet.link(l.id).is_ok_and(|old| old.route.unresolved),
                                "{} / {} + {} → {}, addition {step}",
                                part.name(),
                                owner.name,
                                child.name(),
                                target.name
                            );
                        }
                        for old in &before.sheets[0].links {
                            let current = e.sheet().link(old.id).unwrap();
                            assert_eq!(current.start, old.start);
                            assert_eq!(current.end, old.end);
                            assert_eq!(current.route.via, old.route.via);
                            assert_eq!(current.route.points, old.route.points);
                        }
                    }
                    for _ in 0..5 {
                        assert!(e.undo());
                    }
                    assert_eq!(e.sheet(), &sheet);
                    checked += 1;
                }
            }
        }
    }
    assert!(checked >= 15);
}

#[test]
fn a_new_hyper_v_wire_stays_inside_the_host_when_grid_search_runs_out_of_budget() {
    let lib = parts::Bundled::load().unwrap().all;
    let mut e = Editor::new();
    let host = place(&mut e, named(&lib, "外部（管理共有）"), pt(3, 3), None);
    let switch = child(e.sheet(), host, "vSwitch 外部");
    let guest = named(&lib, "VM と Hyper-V 仮想 NIC");
    let add = connected(
        guest,
        host,
        guest.connection.as_ref().unwrap().source,
        switch,
    );
    for _ in 0..4 {
        e.apply(std::slice::from_ref(&add)).unwrap();
    }
    // Stretch the gap between guest rows beyond the 8,192 grid steps.
    // This forces the same search failure as a timeout without relying on load.
    let lower_row = e.sheet().children(host).map(|s| s.bounds.y).max().unwrap();
    e.apply(&[Command::Space {
        axis: Axis::Row,
        at: lower_row,
        count: 10_000,
        confirm: false,
    }])
    .unwrap();
    let before = e.snapshot();
    e.apply(&[add]).unwrap();
    let sheet = e.sheet();
    let frame = sheet.shape(host).unwrap().bounds;
    assert_eq!(sheet.links.len(), before.sheets[0].links.len() + 1);
    let wire = sheet.links.last().unwrap();
    assert_eq!(wire.end.owner(), Some(switch));
    let nic = sheet.shape(wire.start.owner().unwrap()).unwrap();
    assert!(nic.bounds.y - sheet.shape(switch).unwrap().bounds.bottom() > 8192);
    assert!(!wire.route.unresolved);
    assert!(
        wire.route.points.iter().all(|p| {
            frame.x < p.x && p.x < frame.right() && frame.y < p.y && p.y < frame.bottom()
        }),
        "wire follows the host outline: {:?}",
        wire.route.points
    );
    assert!(sheet.links.starts_with(&before.sheets[0].links));
    assert!(e.undo());
    assert_eq!(e.snapshot(), before);
}

#[test]
fn connecting_guests_below_a_switch_keeps_the_wire_off_the_vm_title() {
    let lib = parts::Bundled::load().unwrap().all;
    let guest = named(&lib, "VM と仮想 NIC");
    let mut e = Editor::new();
    let host = place(&mut e, named(&lib, "ESXi 内部ネットワーク"), pt(5, 5), None);
    let pg = child(e.sheet(), child(e.sheet(), host, "vSwitch0"), "PG-業務");
    let add = connected(guest, host, guest.connection.as_ref().unwrap().source, pg);
    // VM-02 fits above the switch. VM-03 has to connect from below it.
    for _ in 0..2 {
        let before = e.sheet().links.clone();
        e.apply(std::slice::from_ref(&add)).unwrap();
        let s = e.sheet();
        assert!(s.links.starts_with(&before));
        let wire = s.links.last().unwrap();
        assert_eq!(wire.end.owner(), Some(pg));
        assert!(!wire.route.unresolved);
        let nic = s.shape(wire.start.owner().unwrap()).unwrap();
        let title = s.shape(nic.parent.unwrap()).unwrap().heading_box();
        for pair in wire.route.points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            assert!(
                a.y != title.bottom()
                    || b.y != title.bottom()
                    || a.x.min(b.x) >= title.right()
                    || a.x.max(b.x) <= title.x,
                "{:?} follows {title:?}",
                wire.route
            );
        }
    }
}

#[test]
fn adding_guests_to_a_distributed_switch_keeps_the_available_excel_site() {
    let lib = parts::Bundled::load().unwrap().all;
    let guest = named(&lib, "VM と仮想 NIC");
    let mut e = Editor::new();
    place(&mut e, named(&lib, "分散スイッチ構成"), pt(5, 5), None);
    let host = e
        .sheet()
        .shapes
        .iter()
        .find(|s| s.name == "ESXi-01")
        .unwrap()
        .id;
    let hint = guest.connection.as_ref().unwrap();
    let target = hint.candidates(e.sheet(), host)[0].id;
    let add = connected(guest, host, hint.source, target);
    let before = e.sheet().links.len();
    for _ in 0..2 {
        e.apply(std::slice::from_ref(&add)).unwrap();
    }
    let bounds = e.sheet().shape(target).unwrap().bounds;
    let wires = &e.sheet().links[before..];
    assert_eq!(wires.len(), 2);
    assert!(
        wires
            .iter()
            .all(|l| l.end.owner() == Some(target) && !l.route.unresolved)
    );
    assert!(wires.iter().any(|l| matches!(
        l.end, Endpoint::Anchor { side, offset, .. } if offset * 2 == side.length(bounds)
    )));
}

#[test]
fn adjacent_guests_reach_the_same_switch_in_separate_lanes() {
    let lib = parts::Bundled::load().unwrap().all;
    let guest = named(&lib, "VM と Hyper-V 仮想 NIC");
    let hint = guest.connection.as_ref().unwrap();
    // The SET layout has two lanes between the physical adapters.
    for (name, count) in [
        ("内部スイッチ構成", 4),
        ("プライベート構成", 4),
        ("外部（管理共有＋SET）", 2),
    ] {
        let mut e = Editor::new();
        let host = place(&mut e, named(&lib, name), pt(2, 2), None);
        let target = hint.candidates(e.sheet(), host)[0].id;
        let add = connected(guest, host, hint.source, target);
        e.apply(std::slice::from_ref(&add)).unwrap();
        let first = e.sheet().links.last().unwrap().clone();
        e.apply(std::slice::from_ref(&add)).unwrap();
        assert_eq!(e.sheet().link(first.id).unwrap(), &first);
        let left = &first.route.points;
        let right = &e.sheet().links.last().unwrap().route.points;
        // With centred even-width adapters a straight run is possible.
        // Off-centre pairs can still need one bend, never a detour.
        assert!(
            [left, right].iter().all(|p| (2..=3).contains(&p.len())),
            "{name}: {left:?} / {right:?}"
        );
        assert!(
            left.iter().map(|p| p.x).max() < right.iter().map(|p| p.x).min(),
            "{name}: {left:?} / {right:?}"
        );
        for _ in 2..count {
            e.apply(std::slice::from_ref(&add)).unwrap();
        }
        assert_separate_wires(e.sheet(), name);
    }
}

#[test]
fn add_vm_to_selected_pg_is_atomic() {
    let bytes = include_bytes!("../resources/libraries/VMware_vSphere.ncadlib");
    let direct = Library::decode(bytes).unwrap();
    for lib in [
        direct.clone(),
        Library::default().merged(&direct).unwrap(),
        parts::Bundled::load().unwrap().all,
    ] {
        let host = named(&lib, "ESXi 内部ネットワーク");
        let guest = named(&lib, "VM と仮想 NIC");
        let source = guest
            .drawing
            .shapes
            .iter()
            .find(|s| s.name == "vNIC0")
            .unwrap()
            .id;
        let mut e = Editor::new();
        let parent = place(&mut e, host, pt(1, 2), None);
        let other = place(&mut e, host, pt(45, 2), None);
        let vs = child(e.sheet(), parent, "vSwitch0");
        let pg = child(e.sheet(), vs, "PG-業務");
        let pg2 = child(e.sheet(), child(e.sheet(), other, "vSwitch0"), "PG-業務");
        let before = e.snapshot();
        let cmd = connected(guest, parent, source, pg);
        e.apply(std::slice::from_ref(&cmd)).unwrap();
        let s = e.sheet();
        let vm = child(s, parent, "VM-02");
        let from = child(s, vm, "vNIC0");
        assert_ne!(from, source);
        assert!(
            !s.children(parent)
                .any(|t| t.id != vm && s.shape(vm).unwrap().bounds.intersects(t.bounds))
        );
        assert_eq!(s.links.len(), before.sheets[0].links.len() + 1);
        network_path(s, from, pg);
        // Both guest NICs and the management interface face their groups.
        // A detour around the switch title used to merge on the host outline.
        let mut lanes = std::collections::HashSet::new();
        for wire in s.links.iter().filter(|l| {
            l.end
                .owner()
                .is_some_and(|id| s.shape(id).unwrap().parent == Some(vs))
        }) {
            assert_eq!(wire.route.points.len(), 2, "{:?}", wire.route.points);
            assert_eq!(wire.route.points[0].x, wire.route.points[1].x);
            assert!(lanes.insert(wire.route.points[0].x));
        }
        assert_eq!(lanes.len(), 3);
        assert!(
            s.shape(vm).unwrap().bounds.right()
                < s.shape(child(s, parent, "vmk0")).unwrap().bounds.x
        );
        let after = e.snapshot();
        assert!(e.undo());
        assert_eq!(e.snapshot(), before);
        for bad in [
            connected(guest, parent, source, pg2),
            connected(guest, parent, source, Id::new_v4()),
            connected(guest, parent, Id::new_v4(), pg),
        ] {
            assert!(e.apply(&[bad]).is_err());
            assert_eq!(e.snapshot(), before);
            assert!(e.can_redo());
        }
        assert!(e.redo());
        assert_eq!(e.snapshot(), after);
        assert!(e.undo());
        e.apply(&[Command::Delete {
            ids: vec![pg],
            confirm: true,
        }])
        .unwrap();
        let deleted = e.snapshot();
        assert!(e.apply(&[cmd]).is_err());
        assert_eq!(e.snapshot(), deleted);
        let mut at_limit = Editor::new();
        let id = place(&mut at_limit, host, pt(1, ROWS - host.bounds().h), None);
        let pg = child(
            at_limit.sheet(),
            child(at_limit.sheet(), id, "vSwitch0"),
            "PG-業務",
        );
        let cmd = connected(guest, id, source, pg);
        let mut failed = false;
        for _ in 0..5 {
            let before = at_limit.snapshot();
            if at_limit.apply(std::slice::from_ref(&cmd)).is_err() {
                assert_eq!(at_limit.snapshot(), before);
                failed = true;
                break;
            }
        }
        assert!(failed, "cannot grow table past its last row");
    }
}

#[test]
fn connection_hints_remain_portable_when_user_parts_conflict() {
    let lib = parts::Bundled::load().unwrap().all;
    let guest = named(&lib, "VM と仮想 NIC");
    let pack = lib.subset(&[guest.id()]).unwrap();
    let pg = named(&pack, "ポートグループ");
    let mut incoming = pack.clone();
    incoming
        .parts
        .iter_mut()
        .find(|p| p.id() == pg.id())
        .unwrap()
        .drawing
        .name = "別拠点の PG".into();
    let merged = pack.merged(&incoming).unwrap();
    let extra = merged
        .parts
        .iter()
        .find(|p| p.name() == guest.name() && p.id() != guest.id())
        .unwrap();
    let hint = extra.connection.as_ref().unwrap();
    assert_eq!(
        hint.targets,
        [
            named(&merged, "別拠点の PG").id(),
            named(&merged, "分散ポートグループ").id()
        ]
    );
    assert_eq!(
        hint.shared_via,
        [named(&merged, "ホストプロキシスイッチ").id()]
    );
    assert_eq!(extra.drawing.shape(hint.source).unwrap().name, "vNIC0");
    assert_eq!(merged.merged(&incoming).unwrap(), merged);
    let mut bad = pack.clone();
    bad.parts.retain(|p| p.id() != pg.id());
    assert!(bad.validate().is_err());
    let mut invalid = guest.clone();
    invalid.connection.as_mut().unwrap().source = Id::new_v4();
    assert!(invalid.validate().is_err());
}

#[test]
fn shared_vds_candidates_are_scoped_by_a_real_membership_and_survive_custom_pack_roundtrip() {
    let lib = Library::decode(include_bytes!(
        "../resources/libraries/VMware_vSphere.ncadlib"
    ))
    .unwrap();
    let pair = named(&lib, "分散スイッチ構成");
    let portable = lib.subset(&[pair.id()]).unwrap();
    let lib = Library::decode(&portable.encode().unwrap()).unwrap();
    let guest = named(&lib, "VM と仮想 NIC");
    let hint = guest.connection.as_ref().unwrap();
    let mut e = Editor::new();
    for x in [1, 85] {
        place(&mut e, pair, pt(x, 1), None);
    }
    let hosts = e
        .sheet()
        .shapes
        .iter()
        .filter(|s| s.name.starts_with("ESXi-"))
        .map(|s| s.id)
        .collect::<Vec<_>>();
    let groups = e
        .sheet()
        .shapes
        .iter()
        .filter(|s| s.name == "dPG-基幹")
        .map(|s| s.id)
        .collect::<Vec<_>>();
    assert_eq!((hosts.len(), groups.len()), (4, 2));
    let targets = |s: &Sheet, i: usize| {
        hint.candidates(s, hosts[i])
            .iter()
            .map(|s| s.id)
            .collect::<Vec<_>>()
    };
    for i in 0..4 {
        assert_eq!(targets(e.sheet(), i), [groups[i / 2]]);
    }
    let attach = |index| Command::PlacePartConnected {
        part: Box::new(guest.clone()),
        source: hint.source,
        parent: hosts[0],
        target: groups[index],
    };
    let before = e.snapshot();
    assert!(e.apply(&[attach(1)]).is_err());
    assert_eq!(e.snapshot(), before);
    e.apply(&[attach(0)]).unwrap();
    assert_eq!(e.sheet().links.last().unwrap().end.owner(), Some(groups[0]));
    assert!(!e.sheet().links.last().unwrap().route.unresolved);
    assert!(e.undo());
    let vds = e.sheet().shape(groups[0]).unwrap().parent;
    let membership = e
        .sheet()
        .links
        .iter()
        .find(|l| {
            l.end.owner() == vds
                && e.sheet().shape(l.start.owner().unwrap()).unwrap().parent == Some(hosts[0])
        })
        .unwrap()
        .id;
    e.apply(&[Command::Delete {
        ids: vec![membership],
        confirm: false,
    }])
    .unwrap();
    assert!(targets(e.sheet(), 0).is_empty());
    assert_eq!(targets(e.sheet(), 1), [groups[0]]);
    assert!(e.undo());
    assert_eq!(e.snapshot(), before);
}

#[test]
fn copying_or_cutting_just_the_enclosures_preserves_the_outer_sas_runs_at_sheet_edges() {
    let lib = parts::Bundled::load().unwrap().all;
    let mut e = Editor::new();
    let part = named(&lib, "FAS8700 と DS224C 3 段");
    place(&mut e, part, pt(5, 5), None);
    let roots = Selection::objects(
        e.sheet()
            .shapes
            .iter()
            .filter(|s| s.parent.is_none())
            .map(|s| s.id)
            .collect(),
    );
    let all = Selection::objects(e.sheet().order.clone());
    e.apply(&[Command::AddSheet {
        name: "別構成".into(),
    }])
    .unwrap();
    let before = e.snapshot();
    let source = &before.sheets[0];
    for selection in [roots, all] {
        let data = source.copy(&selection).unwrap();
        assert_eq!(data.area.origin(), pt(5, 5));
        assert_eq!(source.selection_rect(&selection).unwrap(), data.area);
        for to in [pt(0, 0), pt(COLS - part.bounds().w, ROWS - part.bounds().h)] {
            for op in [
                Command::Paste {
                    data: Box::new(data.clone()),
                    to,
                },
                Command::Cut {
                    source: source.id,
                    selection: selection.clone(),
                    to,
                    confirm: false,
                },
            ] {
                let cut = matches!(op, Command::Cut { .. });
                e.apply(&[op]).unwrap();
                assert_eq!(e.doc().sheets[0].links.is_empty(), cut);
                assert_eq!(e.sheet().links.len(), 8);
                let delta = to.delta(pt(5, 5));
                for (a, b) in source.links.iter().zip(&e.sheet().links) {
                    assert!(!b.route.unresolved);
                    assert_eq!(
                        a.route
                            .points
                            .iter()
                            .map(|p| p.shifted(delta))
                            .collect::<Vec<_>>(),
                        b.route.points
                    );
                    for (old, new) in [(&a.start, &b.start), (&a.end, &b.end)] {
                        assert!(new.port_id().is_some());
                        assert_eq!(
                            source.resolve(old).unwrap().0.shifted(delta),
                            e.sheet().resolve(new).unwrap().0
                        );
                    }
                }
                let saved = storage::decode(&storage::encode(e.doc()).unwrap()).unwrap();
                assert_eq!(e.doc(), &saved);
                assert!(e.undo());
                assert_eq!(e.snapshot(), before);
            }
        }
    }
}

#[test]
fn bundled_sas_extent_includes_the_outer_cable_and_places_at_the_origin() {
    let lib = Library::decode(include_bytes!(
        "../resources/libraries/NetApp_ONTAP.ncadlib"
    ))
    .unwrap();
    let stack = named(&lib, "FAS8700 と DS224C 3 段");
    let extent = stack.bounds();
    for l in &stack.drawing.links {
        assert!(
            l.route.points.iter().all(|&p| extent.covers(p)),
            "{extent:?} {:?}",
            l.route
        );
    }
    let mut e = Editor::new();
    place(&mut e, stack, pt(0, 0), None);
    assert!(e.sheet().links.iter().all(|l| !l.route.unresolved));
}

#[test]
fn examples_convey_declared_purpose() {
    use netcad::parts::DiagramUse::*;
    let lib = parts::Bundled::load().unwrap().all;
    for p in &lib.parts {
        assert!(!p.uses.is_empty(), "{}", p.name());
        if !p.is_template() {
            continue;
        }
        assert_eq!(p.uses.len(), 1, "{}", p.name());
        let s = &p.drawing;
        assert!(!s.links.is_empty(), "{}", p.name());
        for l in &s.links {
            assert!(
                l.start.owner().is_some() && l.end.owner().is_some(),
                "{}",
                p.name()
            );
            assert!(!l.route.unresolved, "{}", p.name());
            match p.uses[0] {
                Physical => {
                    assert_eq!(l.relation, Relation::Physical, "{}", p.name());
                    assert!(
                        l.start.port_id().is_some() && l.end.port_id().is_some(),
                        "{}",
                        p.name()
                    );
                    let attrs = p.document().attributes(l.preset, &l.attrs);
                    assert!(
                        attrs.contains_key("medium") || attrs.contains_key("standard"),
                        "{}: {}",
                        p.name(),
                        l.name
                    );
                }
                Logical => {
                    assert_ne!(l.relation, Relation::Physical, "{}", p.name());
                    assert!(
                        l.start.port_id().is_none() && l.end.port_id().is_none(),
                        "{}",
                        p.name()
                    );
                }
                Rough => {
                    assert!(l.arrow && !l.name.is_empty(), "{}", p.name());
                    assert!(
                        s.shapes
                            .iter()
                            .all(|s| matches!(s.kind, Kind::Icon | Kind::Region | Kind::Text))
                    );
                }
            }
        }
    }
    let stack = &named(&lib, "スイッチスタック").drawing;
    for line in &stack.links {
        let port = |e: &Endpoint| {
            stack
                .shape(e.owner().unwrap())
                .unwrap()
                .ports
                .iter()
                .find(|p| Some(p.id) == e.port_id())
                .unwrap()
                .name
                .as_str()
        };
        assert_ne!(port(&line.start), port(&line.end));
    }
    let san = &named(&lib, "SAN 二重化").drawing;
    assert!(san.shapes.iter().all(|s| !s.name.contains("LUN")));
    for fabric in ["Fabric A", "Fabric B"] {
        let id = san.shapes.iter().find(|s| s.name == fabric).unwrap().id;
        let mut paths = san
            .links
            .iter()
            .filter(|l| l.start.owner() == Some(id))
            .map(|l| san.shape(l.end.owner().unwrap()).unwrap().name.as_str())
            .collect::<Vec<_>>();
        paths.sort();
        assert_eq!(paths, ["CTL-A", "CTL-B"]);
    }
    let fs = &named(&lib, "ファイル共有").drawing;
    let nfs = fs
        .shapes
        .iter()
        .find(|s| s.attrs.get("protocol").is_some_and(|v| v == "NFS"))
        .unwrap();
    assert_eq!(nfs.attrs["path"], "/project");
}

#[test]
fn logical_switch_template_shares_the_two_lans_with_their_branches_and_legend() {
    let lib = Library::standard().unwrap();
    let template = named(&lib, "L3 スイッチと VLAN");
    assert!(template.is_template() && template.matches("VLAN L2"));
    assert_eq!(template.uses, [parts::DiagramUse::Logical]);
    let mut e = Editor::new();
    place(&mut e, template, pt(3, 3), None);
    let lan = |s: &Shape| s.kind == Kind::Segment && s.thin && !s.vertical && s.show_details;
    assert_eq!(e.sheet().shapes.iter().filter(|s| lan(s)).count(), 2);
    let legend = e
        .sheet()
        .shapes
        .iter()
        .find(|s| s.kind == Kind::Legend)
        .unwrap();
    assert_eq!(legend.entries.len(), 2);
    assert_eq!(e.doc().legend_candidates(e.sheet(), &[]).len(), 2);
    for s in e.sheet().shapes.iter().filter(|s| lan(s)) {
        let id = s.preset.unwrap();
        assert!(legend.entries.iter().any(|r| r.preset == Some(id)));
        let drops: Vec<_> = e
            .sheet()
            .links
            .iter()
            .filter(|l| l.start.owner() == Some(s.id) || l.end.owner() == Some(s.id))
            .collect();
        assert_eq!(drops.len(), 3);
        assert!(
            drops
                .iter()
                .all(|l| l.preset == s.preset && l.route.points.len() == 2 && !l.route.unresolved)
        );
        assert_eq!(
            drops
                .iter()
                .filter(|l| l.interface_labels().iter().any(|a| a == ".254"))
                .count(),
            1
        );
    }
    let before = e.snapshot();
    let mut preset = e
        .doc()
        .preset(legend.entries[0].preset.unwrap())
        .unwrap()
        .clone();
    preset.attrs.insert("vlan".into(), "110".into());
    preset.attrs.insert("subnet".into(), "192.0.2.0/24".into());
    e.apply(&[Command::UpdatePreset {
        preset,
        confirm: true,
    }])
    .unwrap();
    let scene = render::render(e.sheet(), e.doc());
    let notes: Vec<_> = scene
        .items
        .iter()
        .flat_map(|i| &i.parts)
        .filter_map(|p| match &p.geom {
            render::Geometry::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(notes.iter().filter(|s| s.contains("VLAN 110")).count(), 1);
    assert_eq!(
        notes.iter().filter(|s| s.contains("192.0.2.0/24")).count(),
        2
    );
    assert!(
        !notes
            .iter()
            .any(|s| s.contains("VLAN 100") || s.contains("198.51.100.0/24"))
    );
    assert!(e.undo());
    assert_eq!(e.snapshot(), before);
}

#[test]
fn template_connections_are_individually_traceable() {
    let lib = parts::Bundled::load().unwrap().all;
    for p in lib.parts.iter().filter(|p| p.is_template()) {
        let mut e = Editor::new();
        place(&mut e, p, pt(2, 2), None);
        for sheet in [&p.drawing, e.sheet()] {
            assert_separate_wires(sheet, p.name());
        }
    }
}

fn assert_separate_wires(sheet: &Sheet, name: &str) {
    let mut spans = std::collections::HashMap::new();
    for (i, l) in sheet.links.iter().enumerate() {
        for v in l.route.points.windows(2) {
            let (a, b) = (v[0], v[1]);
            for (fixed, start, end, horizontal) in [(a.y, a.x, b.x, true), (a.x, a.y, b.y, false)] {
                if (horizontal && a.y != b.y) || (!horizontal && a.x != b.x) {
                    continue;
                }
                for at in start.min(end)..start.max(end) {
                    if let Some(j) = spans.insert((fixed, at, horizontal), i) {
                        assert_eq!(
                            i, j,
                            "{} connections {i} and {j} overlap, {a:?}–{b:?}",
                            name
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn part_capture_keeps_internal_connections_only_even_with_explicit_wires_and_branches() {
    let mut e = Editor::new();
    let a = Shape::new(Kind::Device, "APP", rect(3, 3, 12, 4));
    let b = Shape::new(Kind::Device, "NAS", rect(3, 17, 12, 4));
    let mut link = Link::new(a.anchor_at(pt(6, 7)), b.anchor_at(pt(6, 17)));
    link.relation = Relation::Network;
    link.attrs.insert("end_ip".into(), "192.0.2.88".into());
    link.attrs
        .insert("end_interface".into(), "NAS-LIF-01".into());
    e.apply(&[
        Command::AddShape { shape: a.clone() },
        Command::AddShape { shape: b.clone() },
        Command::AddLink { link: link.clone() },
    ])
    .unwrap();
    let tap = e.sheet().links[0].tap_at(pt(6, 12)).unwrap();
    let branch = Link::new(tap.clone(), a.anchor_at(pt(11, 7)));
    let mut fan = Breakout::new(pt(19, 12), Side::Bottom, 2, "100G", "25G").unwrap();
    fan.input.end = tap;
    e.apply(&[
        Command::AddLink {
            link: branch.clone(),
        },
        Command::AddBreakout { cable: fan.clone() },
    ])
    .unwrap();
    let capture = |ids: &[Id]| Part::capture(e.doc(), e.sheet().id, ids, "構成", "自作").unwrap();
    let single = capture(&[a.id, link.id, branch.id, fan.id]);
    assert!(single.drawing.links.is_empty() && single.drawing.breakouts.is_empty());
    let raw = String::from_utf8(storage::encode(&single.document()).unwrap()).unwrap();
    assert!(!raw.contains("192.0.2.88") && !raw.contains("NAS-LIF-01"));
    let pair = capture(&[a.id, b.id, link.id, branch.id, fan.id]);
    assert_eq!(pair.drawing.links.len(), 2);
    assert_eq!(pair.drawing.links[0].attrs, link.attrs);
    assert!(pair.drawing.breakouts.is_empty());
    assert_eq!(
        e.sheet()
            .copy(&Selection::objects(vec![link.id]))
            .unwrap()
            .content
            .links[0]
            .attrs,
        link.attrs
    );
}

#[test]
fn svi_and_vrf_are_compact_and_keep_their_addresses_and_wiring_when_regrouped() {
    let lib = Library::standard().unwrap();
    let mut e = Editor::new();
    let host = place(&mut e, named(&lib, "L3 スイッチ"), pt(2, 2), None);
    let vrf = place(&mut e, named(&lib, "VRF"), pt(0, 0), Some(host));
    let group = e.sheet().shape(vrf).unwrap();
    assert!(group.icon.is_empty());
    assert_eq!(group.heading_rows(), 1);
    assert_eq!(group.style.dashed, Some(true));
    assert!(e.sheet().children(vrf).next().is_none());
    let part = named(&lib, "VLAN インターフェース");
    let first = place(&mut e, part, pt(0, 0), Some(vrf));
    let second = place(&mut e, part, pt(0, 0), Some(host));
    let mut a = e.sheet().shape(first).unwrap().clone();
    assert!(a.attrs.is_empty());
    a.attrs.insert("vlan".into(), "4094".into());
    a.attrs.insert("ip".into(), ".254".into());
    e.apply(&[Command::UpdateShape { shape: a }]).unwrap();
    let a = e.sheet().shape(first).unwrap();
    assert_eq!((a.bounds.w, a.bounds.h), (4, 2));
    assert_eq!(a.central_label(None), "SVI 4094\n.254");
    let mut b = e.sheet().shape(second).unwrap().clone();
    b.attrs.insert("vlan".into(), "220".into());
    b.attrs.insert("ip".into(), ".253".into());
    let mut l = Link::new(b.anchor_towards(pt(24, 10)), Endpoint::free(24, 10));
    l.relation = Relation::Network;
    e.apply(&[
        Command::UpdateShape { shape: b },
        Command::AddLink { link: l.clone() },
    ])
    .unwrap();
    let before = e.snapshot();
    e.apply(&[Command::SetParent {
        id: second,
        parent: Some(vrf),
    }])
    .unwrap();
    let (a, b) = (
        e.sheet().shape(first).unwrap(),
        e.sheet().shape(second).unwrap(),
    );
    assert_eq!(a.bounds.y, b.bounds.y);
    assert!(a.bounds.right() < b.bounds.x);
    assert_eq!(b.parent, Some(vrf));
    assert_eq!(b.central_label(None), "SVI 220\n.253");
    assert_eq!(e.sheet().link(l.id).unwrap().start.owner(), Some(second));
    assert_eq!(
        *e.doc(),
        storage::decode(&storage::encode(e.doc()).unwrap()).unwrap()
    );
    assert!(e.undo());
    assert_eq!(e.snapshot(), before);
}

#[test]
fn a_long_svi_address_reserves_space_without_covering_its_neighbours() {
    let lib = Library::standard().unwrap();
    let mut e = Editor::new();
    let host = place(&mut e, named(&lib, "L3 スイッチ"), pt(2, 2), None);
    let vrf = place(&mut e, named(&lib, "VRF"), pt(0, 0), Some(host));
    let part = named(&lib, "VLAN インターフェース");
    let first = place(&mut e, part, pt(0, 0), Some(vrf));
    let second = place(&mut e, part, pt(0, 0), Some(vrf));
    let mut a = e.sheet().shape(first).unwrap().clone();
    assert_eq!(a.bounds.y, e.sheet().shape(second).unwrap().bounds.y);
    a.attrs.insert("ip".into(), "192.168.100.254/24".into());
    let before = e.snapshot();
    e.apply(&[Command::UpdateShape { shape: a }]).unwrap();
    let (a, b) = (
        e.sheet().shape(first).unwrap(),
        e.sheet().shape(second).unwrap(),
    );
    assert!(a.bounds.right() < b.bounds.x);
    assert!(
        e.sheet()
            .shape(vrf)
            .unwrap()
            .content_area()
            .encloses(b.bounds)
    );
    assert!(
        e.sheet()
            .shape(host)
            .unwrap()
            .content_area()
            .encloses(e.sheet().shape(vrf).unwrap().bounds)
    );
    assert!(e.undo());
    assert_eq!(e.snapshot(), before);
}

#[test]
fn capturing_a_frame_requires_explicit_selection_and_never_pulls_in_unselected_lines() {
    let mut e = Editor::new();
    let a = Shape::new(Kind::Device, "SW-A", rect(3, 3, 14, 4));
    let b = Shape::new(Kind::Device, "SW-B", rect(3, 17, 14, 4));
    e.apply(&[
        Command::AddShape { shape: a.clone() },
        Command::AddShape { shape: b.clone() },
    ])
    .unwrap();
    for (x, tag) in [(6, "100"), (8, "200")] {
        let mut link = Link::new(a.anchor_at(pt(x, 7)), b.anchor_at(pt(x, 17)));
        link.relation = Relation::Network;
        link.attrs.insert("vlan".into(), tag.into());
        link.attrs.insert("end_ip".into(), "192.0.2.88".into());
        e.apply(&[Command::AddLink { link }]).unwrap();
    }
    let shape = Shape::new(Kind::Trunk, "Trunk A-B", rect(5, 10, 4, 2));
    let id = shape.id;
    e.apply(&[Command::AddShape { shape }]).unwrap();
    let capture = |ids: &[Id]| Part::capture(e.doc(), e.sheet().id, ids, "自作", "検証");
    let single = capture(&[a.id, id]).unwrap();
    assert!(single.drawing.links.is_empty());
    assert!(single.presets.is_empty());
    assert_eq!(single.drawing.shapes.len(), 2);
    let frame_only = capture(&[id]).unwrap();
    assert!(frame_only.drawing.links.is_empty());
    assert_eq!(frame_only.drawing.shapes.len(), 1);
    for ids in [&[a.id, b.id][..], &[a.id, b.id, id][..]] {
        let pair = capture(ids).unwrap();
        assert_eq!(pair.drawing.links.len(), 2);
        assert!(pair.presets.is_empty());
        let mut other = Editor::new();
        place(&mut other, &pair, pt(23, 3), None);
        assert_eq!(
            other.sheet().shapes.iter().any(|s| s.kind == Kind::Trunk),
            ids.contains(&id)
        );
    }
}

#[test]
fn suggested_parts_have_a_single_root_and_roles_are_portable() {
    let lib = parts::Bundled::load().unwrap().all;
    for p in &lib.parts {
        if p.is_template() {
            assert!(p.attachment_root().is_none());
        }
        for id in &p.additions {
            let child = lib.get(*id).unwrap();
            assert!(
                child.attachment_root().is_some(),
                "{} -> {}",
                p.name(),
                child.name()
            );
        }
        for s in &p.drawing.shapes {
            if let Some(def) = s
                .part
                .and_then(|id| lib.get(id))
                .and_then(Part::attachment_root)
            {
                assert_eq!(s.component, def.component, "{} / {}", p.name(), s.name);
            }
        }
    }
    for (name, tag) in [
        ("NIC", ComponentKind::Hardware),
        ("仮想マシン", ComponentKind::Vm),
        ("VMkernel NIC", ComponentKind::Interface),
        ("内部仮想スイッチ", ComponentKind::Virtual),
        ("LUN", ComponentKind::Lun),
        ("NFS エクスポート", ComponentKind::Share),
    ] {
        let mut editor = Editor::new();
        let id = place(&mut editor, named(&lib, name), pt(0, 0), None);
        let mut object = editor.sheet().shape(id).unwrap().clone();
        object.name = "A".into();
        object.part = None;
        object.icon.clear();
        editor
            .apply(&[Command::UpdateShape { shape: object }])
            .unwrap();
        let saved = storage::decode(&storage::encode(editor.doc()).unwrap()).unwrap();
        assert_eq!(saved.sheets[0].shape(id).unwrap().component, Some(tag));
        let custom = Part::capture(&saved, saved.sheets[0].id, &[id], "A", "test").unwrap();
        assert_eq!(custom.attachment_root().unwrap().component, Some(tag));
    }
    let mut symbol = Shape::new(Kind::Rectangle, "A", rect(0, 0, 4, 4));
    symbol.component = Some(ComponentKind::Lun);
    assert!(
        Editor::new()
            .apply(&[Command::AddShape { shape: symbol }])
            .is_err()
    );
}
