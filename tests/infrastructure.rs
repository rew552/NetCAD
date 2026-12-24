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
    assert_eq!(d.sheets.len(), 9);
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
fn local_port_groups_and_shared_resources_are_independent() {
    let mut e = on(1);
    let a = named(e.sheet(), "PG-業務");
    let shared = named(e.sheet(), "dPG-基幹");
    let links = e.sheet().links.clone();
    rename(&mut e, a, "PG-新");
    assert_ne!(named(e.sheet(), "PG-業務"), a);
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
fn changing_only_one_side_of_the_firewall_preserves_the_other_vlan_trunk_and_waypoints() {
    let mut e = on(0);
    let b = named(e.sheet(), "FW-B");
    let l = e
        .sheet()
        .links
        .iter()
        .find(|l| l.end.owner() == Some(b) && l.trunk.len() == 2)
        .unwrap();
    let id = l.id;
    let p = l.route.points[0];
    e.apply(&[SetPath {
        id,
        mode: PathMode::Orthogonal,
        via: vec![pt(p.x, p.y + 2)],
    }])
    .unwrap();
    let keep = e.sheet().link(id).unwrap().clone();
    let a = named(e.sheet(), "FW-A");
    let mut ports = e.sheet().shape(a).unwrap().ports.clone();
    ports[0].name = "A1".into();
    e.apply(&[SetPorts {
        shape: a,
        ports,
        confirm: false,
    }])
    .unwrap();
    assert_eq!(e.sheet().link(id).unwrap(), &keep);
    assert_eq!(
        e.sheet()
            .shapes
            .iter()
            .filter(|s| s.kind == Kind::Lag && s.members.len() == 2)
            .count(),
        2
    );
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
    assert_eq!(e.sheet().children(server).count(), 3);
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
    assert!(
        e.sheet()
            .links
            .iter()
            .any(|l| l.start.owner() == Some(ext) && l.end.owner() == Some(team))
    );
    rename(&mut e, team, "SET-01");
    check_file(&e);
}

#[test]
fn switching_a_lif_home_port_keeps_the_svm_and_storage_access() {
    let mut e = on(6);
    let lif = named(e.sheet(), "lif01");
    let svm = named(e.sheet(), "SVM-01");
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
    assert_eq!(e.doc().sheets[7], original().sheets[7]);
    check_file(&e);
    let mut e = on(7);
    for protocol in ["NFS", "SMB", "iSCSI", "FC"] {
        assert!(
            e.sheet()
                .links
                .iter()
                .any(|l| l.relation == Network && l.name == protocol)
        );
    }
    let names = e.sheet().links.clone();
    rename(&mut e, named(&original().sheets[7], "LUN 01"), "LUN 03");
    assert_eq!(names, e.sheet().links);
    assert_eq!(
        names
            .iter()
            .filter(|l| l.relation == Storage && l.name == "利用")
            .count(),
        4
    );
    check_file(&e);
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
    assert_eq!(side(e.sheet()).len(), 2);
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
