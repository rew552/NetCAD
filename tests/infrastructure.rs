//! End-to-end edits of the drawings in the gallery and the bundled example workbook.
use netcad::{Command::*, Relation::*, *};
use std::sync::OnceLock;

fn original() -> &'static Document {
    static DOC: OnceLock<Document> = OnceLock::new();
    DOC.get_or_init(|| sample::infrastructure().unwrap())
}

fn on(index: usize) -> Editor {
    let mut e = Editor::from_document(original().clone()).unwrap();
    e.apply(&[SelectSheet {
        id: e.doc().sheets[index].id,
    }])
    .unwrap();
    e
}

fn named(s: &Sheet, name: &str) -> Id {
    s.shapes.iter().find(|a| a.name == name).unwrap().id
}

fn rename(e: &mut Editor, id: Id, name: &str) {
    let mut shape = e.sheet().shape(id).unwrap().clone();
    shape.name = name.into();
    e.apply(&[UpdateShape { shape }]).unwrap();
}

fn check_file(e: &Editor) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("構成.ncad");
    storage::Lease::acquire(&path)
        .unwrap()
        .save(e.doc(), None)
        .unwrap();
    let (d, _) = storage::read(&path).unwrap();
    assert_eq!(&d, e.doc());
    assert!(export::xlsx(&d).unwrap().bytes.starts_with(b"PK"));
}

#[test]
fn workbook_is_self_contained_and_has_no_provisional_paths() {
    let d = original();
    assert_eq!(d.sheets.len(), sample::EXAMPLES.len());
    assert_eq!(d.sheets[0].name, "冗長ネットワーク");
    for (i, s) in d.sheets.iter().enumerate() {
        for route in s
            .links
            .iter()
            .map(|l| &l.route)
            .chain(s.breakouts.iter().flat_map(|b| b.ends().map(|e| &e.route)))
        {
            assert!(
                !route.unresolved && route.points.len() > 1,
                "{} {route:?}",
                s.name
            );
        }
        let svg = String::from_utf8(export::generate(d, i, "svg").unwrap().bytes).unwrap();
        assert!(svg.contains("<svg") && svg.contains(&s.shapes[0].name));
        assert!(s.shapes.iter().any(|s| s.kind == Kind::Legend));
    }
    check_file(&on(0));
}

#[test]
fn local_uplinks_and_shared_resources_are_independent() {
    let mut e = on(1);
    // The two host proxies and their uplinks are local. The distributed PG is shared.
    let a = named(e.sheet(), "dvUplink1");
    let shared = named(e.sheet(), "dPG-基幹");
    let links = e.sheet().links.clone();
    rename(&mut e, a, "割当 A");
    assert_ne!(named(e.sheet(), "dvUplink1"), a);
    rename(&mut e, shared, "dPG-新");
    let count = |s: &Sheet| {
        s.links
            .iter()
            .filter(|l| l.relation == Network && l.end.owner() == Some(shared))
            .count()
    };
    assert_eq!(count(e.sheet()), 2);
    assert_eq!(links, e.sheet().links);
    let id = links
        .iter()
        .find(|l| l.end.owner() == Some(shared))
        .unwrap()
        .id;
    e.apply(&[Delete {
        ids: vec![id],
        confirm: false,
    }])
    .unwrap();
    assert_eq!(count(e.sheet()), 1);
    assert_eq!(e.sheet().shape(shared).unwrap().name, "dPG-新");
    check_file(&e);
}

#[test]
fn redundant_firewalls_have_independent_upstreams_and_only_the_declared_ha_link() {
    let mut e = on(0);
    let sheet = e.sheet();
    for name in ["FW-A", "FW-B"] {
        let id = named(sheet, name);
        let mut upstream = sheet
            .links
            .iter()
            .filter(|l| l.end.owner() == Some(id) && l.name != "HA")
            .map(|l| sheet.shape(l.start.owner().unwrap()).unwrap().name.as_str())
            .collect::<Vec<_>>();
        upstream.sort_unstable();
        assert_eq!(upstream, ["Core-A", "Core-B"]);
    }
    assert_eq!(sheet.links.iter().filter(|l| l.name == "HA").count(), 1);
    assert!(sheet.links.iter().all(|l| l.relation == Physical
        && l.trunk.is_empty()
        && l.start.port_id().is_some()
        && l.end.port_id().is_some()));
    assert!(sheet.shapes.iter().all(|s| !s.kind.is_bundle()));
    let b = named(sheet, "FW-B");
    let keep = sheet
        .links
        .iter()
        .find(|l| l.end.owner() == Some(b))
        .unwrap()
        .clone();
    let a = named(sheet, "FW-A");
    let mut ports = sheet.shape(a).unwrap().ports.clone();
    ports[0].name = "A1".into();
    e.apply(&[SetPorts {
        shape: a,
        ports,
        confirm: false,
    }])
    .unwrap();
    assert_eq!(e.sheet().link(keep.id).unwrap(), &keep);
    check_file(&e);
}

#[test]
fn member_links_retain_trunks_and_waypoints_when_peer_port_changes() {
    let mut e = Editor::from_document(sample::example_sheet("trunk").unwrap()).unwrap();
    let lag = e
        .sheet()
        .shapes
        .iter()
        .find(|s| s.kind == Kind::Lag)
        .unwrap();
    assert_eq!(lag.members.len(), 2);
    let ids = lag.members.clone();
    let mut peers = std::collections::HashSet::new();
    for &id in &ids {
        let l = e.sheet().link(id).unwrap();
        peers.insert((l.start.owner(), l.end.owner()));
        assert_eq!(
            l.trunk
                .iter()
                .map(|k| e.doc().preset(*k).unwrap().attrs["vlan"].as_str())
                .collect::<Vec<_>>(),
            ["10", "20"]
        );
    }
    assert_eq!(peers.len(), 1);
    let first = e.sheet().link(ids[0]).unwrap().clone();
    let p = first.route.points[0];
    e.apply(&[SetPath {
        id: first.id,
        mode: PathMode::Orthogonal,
        via: vec![pt(p.x, p.y + 2)],
    }])
    .unwrap();
    let keep = e.sheet().link(first.id).unwrap().clone();
    let owner = first.start.owner().unwrap();
    let mut ports = e.sheet().shape(owner).unwrap().ports.clone();
    let other = e.sheet().link(ids[1]).unwrap().start.port_id().unwrap();
    ports.iter_mut().find(|p| p.id == other).unwrap().name = "P2".into();
    e.apply(&[SetPorts {
        shape: owner,
        ports,
        confirm: false,
    }])
    .unwrap();
    assert_eq!(e.sheet().link(first.id).unwrap(), &keep);
    check_file(&e);
}

#[test]
fn moving_two_cards_preserves_their_port_ids_and_feeds_a_48_port_device() {
    let mut e = on(2);
    let root = named(e.sheet(), "Modular SW-01");
    let a = named(e.sheet(), "Slot 1");
    let b = named(e.sheet(), "Slot 2");
    let sw = named(e.sheet(), "Access SW-01");
    let orig = e.sheet().shape(sw).unwrap().clone();
    assert_eq!(orig.ports.len(), 48);
    e.apply(&[
        Move {
            ids: vec![b],
            delta: pt(0, 1),
        },
        Arrange {
            ids: vec![a, b],
            action: Layout::Top,
        },
    ])
    .unwrap();
    rename(&mut e, a, "LAN 01");
    let before = e.snapshot();
    e.apply(&[Move {
        ids: vec![root],
        delta: pt(1, 1),
    }])
    .unwrap();
    assert_eq!(&orig, e.sheet().shape(sw).unwrap());
    for id in [a, b] {
        let new = e.sheet().shape(id).unwrap();
        let old = before.sheets[2].shape(id).unwrap();
        assert_eq!(new.bounds, old.bounds.shifted(pt(1, 1)));
        assert_eq!(new.ports, old.ports);
    }
    assert_eq!(e.sheet().breakouts[0].input.end.owner(), Some(b));
    assert_eq!(e.sheet().breakouts[0].outputs.len(), 4);
    assert!(e.undo());
    assert_eq!(e.snapshot(), before);
    let mut ports = e.sheet().shape(a).unwrap().ports.clone();
    ports.remove(0);
    let delete = |confirm| SetPorts {
        shape: a,
        ports: ports.clone(),
        confirm,
    };
    assert_eq!(
        e.apply(&[delete(false)]).unwrap_err().code,
        "confirmation_required"
    );
    e.apply(&[delete(true)]).unwrap();
    assert!(matches!(e.sheet().links[0].start, Endpoint::Free { .. }));
    assert!(e.undo());
    assert_eq!(e.snapshot(), before);
    check_file(&e);
}

#[test]
fn server_ownership_and_cabling_can_be_changed_independently() {
    let mut e = on(3);
    let a = named(e.sheet(), "NIC 1");
    let old = e.sheet().links.clone();
    let server = named(e.sheet(), "AP-01");
    let supplies = e
        .sheet()
        .children(server)
        .filter(|s| s.name.starts_with("PSU-"))
        .collect::<Vec<_>>();
    assert_eq!(supplies.len(), 2);
    for psu in supplies {
        let other = old
            .iter()
            .find(|l| l.start.owner() == Some(psu.id))
            .unwrap()
            .end
            .owner()
            .unwrap();
        assert_eq!(
            e.sheet().shape(other).unwrap().name,
            psu.name.replace("PSU", "PDU")
        );
    }
    e.apply(&[SetParent {
        id: a,
        parent: None,
    }])
    .unwrap();
    assert_eq!(e.sheet().links, old);
    let mut link = old[0].clone();
    let panel = e.sheet().shape(named(e.sheet(), "Patch 01")).unwrap();
    link.end = Endpoint::Port {
        shape: panel.id,
        port: panel.ports[0].id,
    };
    e.apply(&[UpdateLink { link }]).unwrap();
    assert_eq!(e.sheet().shape(a).unwrap().parent, None);
    assert_eq!(e.sheet().links[1..], old[1..]);
    check_file(&e);
}

#[test]
fn cloud_and_hyperv_do_not_require_physical_ports_for_logical_connections() {
    let mut e = on(4);
    let app = named(e.sheet(), "App-01");
    let subnet = named(e.sheet(), "10.20.1.0/24");
    assert_eq!(e.sheet().shape(app).unwrap().parent, Some(subnet));
    assert!(e.sheet().links.iter().all(|l| l.relation == Network
        && l.start.port_id().is_none()
        && l.end.port_id().is_none()));
    rename(&mut e, subnet, "10.20.5.0/24");
    check_file(&e);
    let mut e = on(5);
    let ext = named(e.sheet(), "vSwitch 外部");
    let team = named(e.sheet(), "SET");
    for switch in ["vSwitch 内部", "vSwitch Private"] {
        let id = named(e.sheet(), switch);
        assert!(
            e.sheet()
                .links
                .iter()
                .all(|l| l.start.owner() != Some(id) || l.end.owner() != Some(team))
        );
    }
    assert_eq!(e.sheet().shape(team).unwrap().parent, Some(ext));
    assert_eq!(
        e.sheet()
            .links
            .iter()
            .filter(|l| l.end.owner() == Some(team))
            .count(),
        2
    );
    for guest in e
        .sheet()
        .shapes
        .iter()
        .filter(|s| s.name.starts_with("VM-"))
    {
        assert!(e.sheet().children(guest.id).any(|s| s.name == "vNIC0"));
    }
    rename(&mut e, team, "SET-01");
    check_file(&e);
}

#[test]
fn switching_a_lif_home_port_keeps_the_svm_and_storage_access() {
    let mut e = on(6);
    let lif = named(e.sheet(), "lif01");
    let svm = named(e.sheet(), "SVM-01");
    let binding = |sheet: &Sheet, name: &str| {
        let link = sheet
            .links
            .iter()
            .find(|l| l.start.owner() == Some(lif) && l.name == name)
            .unwrap();
        let port = sheet.shape(link.end.owner().unwrap()).unwrap();
        assert_eq!(port.name, "a0a-100");
        assert_eq!(port.attrs["vlan"], "100");
        sheet.shape(port.parent.unwrap()).unwrap().name.clone()
    };
    assert_eq!(binding(e.sheet(), "ホーム"), "Node-01");
    assert_eq!(binding(e.sheet(), "現在"), "Node-02");
    assert_eq!(
        e.sheet()
            .links
            .iter()
            .filter(|l| l.start.owner() == Some(lif))
            .count(),
        2
    );
    let mut link = e
        .sheet()
        .links
        .iter()
        .find(|l| l.start.owner() == Some(lif))
        .unwrap()
        .clone();
    let vlan = e
        .sheet()
        .shapes
        .iter()
        .find(|s| s.name == "a0a-100" && Some(s.id) != link.end.owner())
        .unwrap();
    let target = vlan.id;
    let key = link.id;
    link.end = vlan.anchor_at(pt(44, 16));
    e.apply(&[UpdateLink { link }]).unwrap();
    assert_eq!(e.sheet().link(key).unwrap().end.owner(), Some(target));
    assert_eq!(e.sheet().shape(lif).unwrap().parent, Some(svm));
    assert_eq!(binding(e.sheet(), "ホーム"), "Node-02");
    assert_eq!(binding(e.sheet(), "現在"), "Node-02");
    assert_eq!(e.doc().sheets[7], original().sheets[7]);
    check_file(&e);
    for (key, protocols) in [("storage", ["NFS", "SMB"]), ("san", ["iSCSI", "FC"])] {
        let mut e = Editor::from_document(sample::example_sheet(key).unwrap()).unwrap();
        for protocol in protocols {
            let link = e
                .sheet()
                .links
                .iter()
                .find(|l| l.relation == Network && l.name == protocol)
                .unwrap();
            let end = e.sheet().shape(link.end.owner().unwrap()).unwrap();
            let svm = e.sheet().shape(end.parent.unwrap()).unwrap();
            assert!(svm.name.starts_with("SVM-"));
            assert!(end.name.contains("LIF"));
            let use_link = e
                .sheet()
                .links
                .iter()
                .find(|l| {
                    l.relation == Storage
                        && l.name == "利用"
                        && l.attrs.get("protocol").is_some_and(|v| v == protocol)
                })
                .unwrap();
            let target = e.sheet().shape(use_link.end.owner().unwrap()).unwrap();
            let volume = e.sheet().shape(target.parent.unwrap()).unwrap();
            assert_eq!(volume.parent, Some(svm.id));
            assert!(volume.name.starts_with("vol_"));
            assert_eq!(
                e.sheet()
                    .shape(use_link.start.owner().unwrap())
                    .unwrap()
                    .parent,
                e.sheet().shape(link.start.owner().unwrap()).unwrap().parent
            );
            if key == "san" {
                assert!(target.name.starts_with("LUN"));
                assert!(target.attrs["path"].starts_with("/vol/"));
                let mapped = e
                    .sheet()
                    .links
                    .iter()
                    .find(|l| {
                        l.relation == Storage
                            && l.name == "割当"
                            && l.end.owner() == Some(target.id)
                    })
                    .unwrap();
                let group = e.sheet().shape(mapped.start.owner().unwrap()).unwrap();
                assert_eq!(group.parent, Some(svm.id));
                assert!(group.name.starts_with("igroup"));
                assert!(group.attrs["role"].contains(if protocol == "FC" {
                    "WWPN"
                } else {
                    "IQN"
                }));
            } else {
                assert!(target.attrs["path"].starts_with('/'));
                if protocol == "SMB" {
                    assert_eq!(target.name, "Share-01");
                } else {
                    assert_eq!(target.attrs["path"], "/web");
                    assert!(target.attrs.contains_key("policy"));
                }
            }
        }
        let names = e.sheet().links.clone();
        let item = named(e.sheet(), if key == "san" { "LUN 01" } else { "Share-01" });
        rename(&mut e, item, "変更後");
        assert_eq!(names, e.sheet().links);
        assert_eq!(
            names
                .iter()
                .filter(|l| l.relation == Storage && l.name == "利用")
                .count(),
            2
        );
        check_file(&e);
    }
}

#[test]
fn sas_port_retarget_leaves_other_path_intact() {
    let mut e = on(8);
    let before = e.snapshot();
    let side = |s: &Sheet| {
        s.links
            .iter()
            .filter(|l| l.name == "SAS B")
            .cloned()
            .collect::<Vec<_>>()
    };
    let mut a = e.sheet().links[0].clone();
    assert_eq!(a.name, "SAS A");
    assert_eq!(a.relation, Physical);
    let c = e.sheet().shape(a.start.owner().unwrap()).unwrap();
    a.start = Endpoint::Port {
        shape: c.id,
        port: c.ports[1].id,
    };
    let id = a.id;
    let end = a.start.clone();
    e.apply(&[UpdateLink { link: a }]).unwrap();
    assert_eq!(e.sheet().link(id).unwrap().start, end);
    assert_eq!(side(e.sheet()), side(&before.sheets[8]));
    assert_eq!(side(e.sheet()).len(), 4);
    assert_eq!(e.sheet().links[2..], before.sheets[8].links[2..]);
    check_file(&e);
    assert!(e.undo());
    assert_eq!(e.snapshot(), before);
}

#[test]
fn same_examples_open_alone_and_in_the_workbook() {
    let doc = original();
    assert_eq!(doc.sheets.len(), sample::EXAMPLES.len());
    for (info, sheet) in sample::EXAMPLES.iter().zip(&doc.sheets) {
        let single = sample::example_sheet(info.key).unwrap();
        let only = &single.sheets[0];
        assert_eq!(single.sheets.len(), 1);
        assert_eq!(only.name, sheet.name);
        assert_eq!(only.shapes.len(), sheet.shapes.len());
        assert_eq!(only.links.len(), sheet.links.len());
        assert!(!only.empty());
        assert!(storage::encode(&single).is_ok());
    }
    assert!(sample::example_sheet("invalid").is_err());
}

#[test]
fn shared_vds_host_mapping() {
    let mut e = on(1);
    let dpg = named(e.sheet(), "dPG-基幹");
    let vds = named(e.sheet(), "vDS-01");
    let a = named(e.sheet(), "ESXi-01");
    let b = named(e.sheet(), "ESXi-02");
    let hosts = [a, b];
    let members = e
        .sheet()
        .links
        .iter()
        .filter(|l| l.end.owner() == Some(dpg))
        .collect::<Vec<_>>();
    assert_eq!(members.len(), 2);
    for l in &members {
        let nic = e.sheet().shape(l.start.owner().unwrap()).unwrap();
        assert_eq!(
            nic.name, "vNIC0",
            "VM NICs, not host outlines, join distributed port groups"
        );
        let vm = e.sheet().shape(nic.parent.unwrap()).unwrap();
        assert!(hosts.contains(&vm.parent.unwrap()));
        assert_eq!(l.relation, Network);
    }
    assert_eq!(e.sheet().shape(dpg).unwrap().parent, Some(vds));
    assert!(e.sheet().links.iter().all(|l| l.relation == Network
        && !hosts.contains(&l.start.owner().unwrap())
        && !hosts.contains(&l.end.owner().unwrap())));
    let host_links = |s: &Sheet, id| {
        let children = s.with_contents(&[id]);
        s.links
            .iter()
            .filter(|l| l.start.owner().is_some_and(|id| children.contains(&id)))
            .cloned()
            .collect::<Vec<_>>()
    };
    let legend = e
        .sheet()
        .shapes
        .iter()
        .find(|s| s.kind == Kind::Legend)
        .unwrap();
    for role in ["VM のポート接続", "vDS への参加", "物理 NIC の割当"] {
        assert!(
            legend.entries.iter().any(|e| e.description == role),
            "{role}"
        );
    }
    let host_a_before = host_links(e.sheet(), a);
    for host in hosts {
        let wires = host_links(e.sheet(), host);
        let member = wires.iter().find(|l| l.end.owner() == Some(vds)).unwrap();
        let proxy = e.sheet().shape(member.start.owner().unwrap()).unwrap();
        assert_eq!(proxy.parent, Some(host));
        for i in 0..2 {
            let uplink = e
                .sheet()
                .children(proxy.id)
                .find(|c| c.name == format!("dvUplink{}", i + 1))
                .unwrap();
            let map = wires
                .iter()
                .find(|l| l.start.owner() == Some(uplink.id))
                .unwrap();
            let pnic = e.sheet().shape(map.end.owner().unwrap()).unwrap();
            assert_eq!(pnic.name, format!("vmnic{i}"));
            assert_eq!(pnic.parent, Some(host));
        }
    }
    let mut new = Shape::new(Kind::Device, "vmnic2", rect(70, 39, 9, 3));
    new.parent = Some(b);
    e.apply(&[AddShape { shape: new.clone() }]).unwrap();
    let mut wire = host_links(e.sheet(), b)
        .into_iter()
        .find(|l| e.sheet().shape(l.start.owner().unwrap()).unwrap().name == "dvUplink1")
        .unwrap();
    let key = wire.id;
    wire.end = new.anchor_at(new.bounds.origin());
    e.apply(&[UpdateLink { link: wire }]).unwrap();
    assert_eq!(e.sheet().link(key).unwrap().end.owner(), Some(new.id));
    assert_eq!(host_links(e.sheet(), a), host_a_before);
    check_file(&e);
    assert!(e.undo());
    assert!(e.undo());
    assert_eq!(e.sheet(), &original().sheets[1]);
}

#[test]
fn fas8700_ds224c_multipath_ha_uses_both_ends_and_separate_iom_domains() {
    let e = on(8);
    let s = e.sheet();
    let mut endpoints = std::collections::HashSet::new();
    let mut cables = std::collections::HashSet::new();
    for l in &s.links {
        assert_eq!(l.relation, Physical);
        let attrs = e.doc().attributes(l.preset, &l.attrs);
        assert_eq!(attrs["standard"], "SAS-3");
        assert_eq!(
            render::link_label(e.doc(), l),
            format!("{}  12 Gbit/s", l.name)
        );
        assert_eq!(attrs["medium"], "SAS");
        assert_eq!(attrs["speed"], "12 Gbit/s");
        let mut endpoint = |ep: &Endpoint| {
            let shape = s.shape(ep.owner().unwrap()).unwrap();
            let port = shape
                .ports
                .iter()
                .find(|p| Some(p.id) == ep.port_id())
                .unwrap();
            assert!(endpoints.insert(port.id));
            let parent = shape
                .parent
                .map(|id| format!("{}/", s.shape(id).unwrap().name))
                .unwrap_or_default();
            format!("{}{}/{}", parent, shape.name, port.name)
        };
        cables.insert(format!("{} - {}", endpoint(&l.start), endpoint(&l.end)));
    }
    assert_eq!(cables.len(), 8);
    for (a, b) in [("A", "B"), ("B", "A")] {
        assert!(cables.contains(&format!("FAS8700-{a}/0a - DS224C-01/IOM {a}/1")));
        assert!(cables.contains(&format!("FAS8700-{a}/0d - DS224C-03/IOM {b}/3")));
        for n in 1..=2 {
            assert!(cables.contains(&format!(
                "DS224C-0{n}/IOM {a}/3 - DS224C-0{}/IOM {a}/1",
                n + 1
            )));
        }
    }
}

#[test]
fn business_examples_answer_different_questions_and_keep_independent_documents() {
    let mut seen = std::collections::HashSet::new();
    for key in ["architecture", "wiring", "routing"] {
        let d = sample::example_sheet(key).unwrap();
        let s = &d.sheets[0];
        assert!(s.order.iter().all(|id| seen.insert(*id)));
        let matches = |a: &str, b: &str| {
            s.links
                .iter()
                .find(|l| {
                    s.shape(l.start.owner().unwrap()).unwrap().name == a
                        && s.shape(l.end.owner().unwrap()).unwrap().name == b
                })
                .unwrap()
        };
        match key {
            "architecture" => {
                assert!(s.shapes.iter().any(|s| s.kind == Kind::Region));
                assert!(s.shapes.iter().all(|s| s.ports.is_empty()));
                for (src, dst) in [("利用者", "入口"), ("入口", "Web-01"), ("Web-01", "DB-01")]
                {
                    assert!(matches(src, dst).arrow);
                }
            }
            "wiring" => {
                assert!(s.shapes.iter().all(|s| !s.kind.is_bundle()));
                for (i, sw) in ["ToR-A", "ToR-B"].into_iter().enumerate() {
                    let l = matches("ESXi-01", sw);
                    assert_eq!(l.relation, Physical);
                    let attrs = d.attributes(l.preset, &l.attrs);
                    assert_eq!(attrs["medium"], "DAC");
                    assert!(attrs["speed"].replace(' ', "").starts_with("10G"));
                    let port = |ep: &Endpoint| {
                        s.shape(ep.owner().unwrap())
                            .unwrap()
                            .ports
                            .iter()
                            .find(|p| Some(p.id) == ep.port_id())
                            .unwrap()
                            .name
                            .clone()
                    };
                    assert_eq!(port(&l.start), format!("vmnic{i}"));
                    assert_eq!(port(&l.end), "Ethernet1/1");
                }
            }
            _ => {
                let mgmt = matches("vmk0", "PG-管理");
                assert!(
                    s.cells
                        .iter()
                        .any(|c| c.text.contains("vSwitch0 共通") && c.text.contains("優先順位"))
                );
                for nic in ["vmnic0", "vmnic1"] {
                    let uplink = matches(nic, "vSwitch0");
                    assert_eq!(uplink.attrs["role"], "共通アップリンク候補");
                    assert!(!uplink.attrs.contains_key("vlan"));
                    assert_ne!(
                        uplink.display_style(&d).stroke,
                        mgmt.display_style(&d).stroke
                    );
                }
                assert_eq!(
                    s.shape(mgmt.end.owner().unwrap()).unwrap().attrs["vlan"],
                    "10"
                );
                for vm in ["Web-01", "DB-01"] {
                    let vnic = s
                        .children(named(s, vm))
                        .find(|s| s.name == "vNIC0")
                        .unwrap();
                    let l = s
                        .links
                        .iter()
                        .find(|l| l.start.owner() == Some(vnic.id))
                        .unwrap();
                    assert_eq!(l.end.owner(), Some(named(s, "PG-業務")));
                }
                assert_eq!(s.shape(named(s, "PG-業務")).unwrap().attrs["vlan"], "20");
                for ip in ["10.10.0.1/24", "10.20.0.1/24"] {
                    assert!(
                        s.shapes
                            .iter()
                            .any(|s| s.attrs.get("ip").is_some_and(|v| v == ip))
                    );
                }
                assert!(s.links.iter().all(|l| l.relation == Network));
            }
        }
    }
}
