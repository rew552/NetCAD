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
fn standard_is_an_ordinary_portable_library() {
    let lib = Library::standard().unwrap();
    assert_eq!(lib, Library::decode(&lib.encode().unwrap()).unwrap());
    assert!(named(&lib, "VMkernel NIC").matches("vsphere VMK0"));
    assert_eq!(
        named(&lib, "48ポートスイッチ").drawing.shapes[0]
            .ports
            .len(),
        48
    );
    for p in &lib.parts {
        let mut e = Editor::new();
        let id = place(&mut e, p, pt(2, 3), None);
        assert_eq!(e.sheet().shape(id).unwrap().part, Some(p.id()));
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
fn candidate_insertion_in_a_switch_preserves_lower_components_and_connections() {
    let lib = Library::standard().unwrap();
    let mut e = Editor::new();
    let root = place(&mut e, named(&lib, "標準スイッチ構成"), pt(4, 6), None);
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
        assert_eq!(e.sheet().links.len(), 2);
        assert!(e.undo());
        assert_eq!(e.snapshot(), prior);
        assert!(e.redo());
    }
    assert_eq!(e.sheet().children(vs).count(), 5);
}

#[test]
fn shared_destinations_survive_rename_move_detach_and_regular_copy() {
    use Command::*;
    let lib = Library::standard().unwrap();
    let mut e = Editor::new();
    let host = named(&lib, "標準スイッチ構成");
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
    assert_eq!(e.sheet().links.len(), n + 2);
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
    assert_eq!(e.sheet().links.len(), n + 3);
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
fn custom_svg_and_definitions_remain_embedded_even_after_id_collisions() {
    use Command::*;
    let mut source = Document::default();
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
    let lib = Library::standard().unwrap();
    for (name, guests, physical, management, team, links) in [
        ("外部スイッチ構成", 1, 2, 1, 1, 5),
        ("内部スイッチ構成", 1, 0, 1, 0, 2),
        ("プライベート構成", 2, 0, 0, 0, 2),
    ] {
        let template = named(&lib, name);
        assert!(template.matches("Hyper-V 構成"));
        let mut e = Editor::new();
        let host = place(&mut e, template, pt(0, 0), None);
        let count = |prefix: &str| {
            e.sheet()
                .children(host)
                .filter(|s| s.name.starts_with(prefix))
                .count()
        };
        assert_eq!(count("VM-"), guests);
        assert_eq!(count("pNIC"), physical);
        assert_eq!(count("管理 OS"), management);
        assert_eq!(count("SET"), team);
        assert_eq!(e.sheet().links.len(), links);
        for l in &e.sheet().links {
            assert!(!l.route.unresolved);
            assert_eq!(l.relation, Relation::Network);
            for end in [&l.start, &l.end] {
                assert_eq!(
                    e.sheet().shape(end.owner().unwrap()).unwrap().parent,
                    Some(host)
                );
            }
        }
        let copy = storage::decode(&storage::encode(e.doc()).unwrap()).unwrap();
        assert_eq!(&copy, e.doc());
        assert!(export::xlsx(&copy).is_ok());
    }
}
