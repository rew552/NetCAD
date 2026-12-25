use netcad::{Command::*, *};

fn wired() -> (Editor, Id, Id) {
    let mut e = Editor::new();
    let trunk = Link::new(Endpoint::free(4, 10), Endpoint::free(24, 10));
    let id = trunk.id;
    e.apply(&[AddLink { link: trunk }]).unwrap();
    let tap = e.sheet().link(id).unwrap().tap_at(pt(9, 10)).unwrap();
    let branch = Link::new(tap, Endpoint::free(9, 21));
    let child = branch.id;
    e.apply(&[AddLink { link: branch }]).unwrap();
    (e, id, child)
}

#[test]
fn branch_tracks_translation_reversal_bends_and_undo_across_save() {
    let (mut e, trunk, branch) = wired();
    let at = |e: &Editor| e.sheet().link(branch).unwrap().route.points[0];
    assert_eq!(at(&e), pt(9, 10));
    let before = e.snapshot();
    e.apply(&[Move {
        ids: vec![trunk],
        delta: pt(2, 3),
    }])
    .unwrap();
    assert_eq!(at(&e), pt(11, 13));
    let mut link = e.sheet().link(trunk).unwrap().clone();
    std::mem::swap(&mut link.start, &mut link.end);
    e.apply(&[UpdateLink { link }]).unwrap();
    assert_eq!(at(&e), pt(11, 13));
    e.apply(&[SetPath {
        id: trunk,
        mode: PathMode::Orthogonal,
        via: vec![pt(26, 9), pt(6, 9)],
    }])
    .unwrap();
    assert_eq!(at(&e).y, 9);
    assert_eq!(
        e.sheet()
            .resolve(&e.sheet().link(branch).unwrap().start)
            .unwrap()
            .0,
        at(&e)
    );
    assert_eq!(
        storage::decode(&storage::encode(e.doc()).unwrap()).unwrap(),
        *e.doc()
    );
    assert!(e.undo() && e.undo() && e.undo());
    assert_eq!(*before, *e.doc());
}

#[test]
fn branch_dependency_order_is_independent_of_layer_and_cycles_fail_atomically() {
    let (mut e, trunk, branch) = wired();
    let tap = e.sheet().link(branch).unwrap().tap_at(pt(9, 17)).unwrap();
    let mut oldest = e.sheet().link(trunk).unwrap().clone();
    oldest.end = tap;
    let before = e.snapshot();
    assert!(e.apply(&[UpdateLink { link: oldest }]).is_err());
    assert_eq!(e.doc(), before.as_ref());
    let mut doc = e.doc().clone();
    doc.sheets[0].links.reverse();
    let mut e = Editor::from_document(doc).unwrap();
    e.apply(&[Move {
        ids: vec![trunk],
        delta: pt(0, 3),
    }])
    .unwrap();
    assert_eq!(e.sheet().link(branch).unwrap().route.points[0], pt(9, 13));
}

#[test]
fn deleting_a_parent_requires_confirmation_and_preserves_the_branch() {
    let (mut e, trunk, branch) = wired();
    let delete = |confirm| Delete {
        ids: vec![trunk],
        confirm,
    };
    assert!(e.apply(&[delete(false)]).is_err());
    e.apply(&[delete(true)]).unwrap();
    assert_eq!(e.sheet().link(branch).unwrap().start, Endpoint::free(9, 10));
    assert!(e.undo());
    e.apply(&[SetLocked {
        ids: vec![branch],
        value: true,
    }])
    .unwrap();
    let before = e.snapshot();
    assert!(e.apply(&[delete(true)]).is_err());
    assert!(
        e.apply(&[Move {
            ids: vec![trunk],
            delta: pt(1, 1)
        }])
        .is_err()
    );
    assert_eq!(*before, *e.doc());
}

#[test]
fn branch_copy_remaps_parent_and_only_real_junctions_have_a_mark() {
    let (mut e, trunk, branch) = wired();
    e.apply(&[AddLink {
        link: Link::new(Endpoint::free(18, 3), Endpoint::free(18, 16)),
    }])
    .unwrap();
    let scene = render::render(e.sheet(), e.doc());
    assert_eq!(
        scene
            .items
            .iter()
            .flat_map(|i| &i.parts)
            .filter(|p| p.name == "接続点")
            .count(),
        1
    );
    e.apply(&[Copy {
        selection: Selection::objects(vec![trunk, branch]),
        to: pt(32, 8),
    }])
    .unwrap();
    assert_eq!(e.sheet().links.len(), 5);
    let copies = &e.sheet().links[3..];
    assert_eq!(copies[1].start.tap_link(), Some(copies[0].id));
    assert_eq!(copies[1].route.points[0], pt(37, 8));
    e.apply(&[DuplicateSheet { id: e.sheet().id }]).unwrap();
    assert_eq!(
        e.sheet().links[1].start.tap_link(),
        Some(e.sheet().links[0].id)
    );
}

#[test]
fn unstyled_branch_preserves_an_unambiguous_network_and_vlan_only() {
    let mut e = Editor::new();
    let network = e
        .doc()
        .presets
        .iter()
        .find(|p| p.name == "管理系")
        .unwrap()
        .id;
    let mut taps = vec![];
    for (y, vlan) in [(3, "100"), (20, "200")] {
        let mut l = Link::new(Endpoint::free(3, y), Endpoint::free(20, y));
        let id = l.id;
        l.relation = Relation::Network;
        l.preset = Some(network);
        l.attrs.insert("vlan".into(), vlan.into());
        l.attrs.insert("notes".into(), "コピー不要".into());
        e.apply(&[AddLink { link: l }]).unwrap();
        taps.push(e.sheet().link(id).unwrap().tap_at(pt(7, y)).unwrap());
    }
    let mut branch = Link::new(taps[0].clone(), Endpoint::free(7, 12));
    branch.relation = Relation::Network;
    e.apply(&[AddLink { link: branch }]).unwrap();
    let b = e.sheet().links.last().unwrap();
    assert_eq!(b.preset, Some(network));
    assert_eq!(b.attrs, [("vlan".into(), "100".into())].into());
    let mut across = Link::new(taps[0].clone(), taps[1].clone());
    across.relation = Relation::Network;
    e.apply(&[AddLink {
        link: across.clone(),
    }])
    .unwrap();
    assert_eq!(e.sheet().links.last().unwrap().preset, None);
    assert!(e.sheet().links.last().unwrap().attrs.is_empty());
    across.id = Id::new_v4();
    across.preset = Some(network);
    across.attrs.insert("vlan".into(), "300".into());
    e.apply(&[AddLink { link: across }]).unwrap();
    assert_eq!(e.sheet().links.last().unwrap().attrs["vlan"], "300");
}

#[test]
fn a_hand_entered_endpoint_must_agree_before_inheriting_a_definition() {
    let mut e = Editor::new();
    let p = e
        .doc()
        .presets
        .iter()
        .find(|p| p.name == "管理系")
        .unwrap()
        .id;
    let mut top = Link::new(Endpoint::free(3, 3), Endpoint::free(22, 3));
    top.relation = Relation::Network;
    top.preset = Some(p);
    top.attrs = [
        ("vlan".into(), "100".into()),
        ("subnet".into(), "192.0.2.0/24".into()),
    ]
    .into();
    let mut bottom = Link::new(Endpoint::free(3, 15), Endpoint::free(22, 15));
    bottom.relation = Relation::Network;
    bottom.attrs = top.attrs.clone();
    bottom.attrs.insert("network".into(), "管理系".into());
    e.apply(&[
        AddLink { link: top },
        AddLink {
            link: bottom.clone(),
        },
    ])
    .unwrap();
    let a = e.sheet().links[0].tap_at(pt(7, 3)).unwrap();
    let b = e.sheet().links[1].tap_at(pt(7, 15)).unwrap();
    for (key, value) in [
        ("vlan", "200"),
        ("subnet", "198.51.100.0/24"),
        ("network", "業務系"),
        ("vlan", ""),
        ("notes", "注記"),
    ] {
        let mut local = bottom.clone();
        local.attrs.insert(key.into(), value.into());
        e.apply(&[UpdateLink { link: local }]).unwrap();
        for (start, end) in [(&a, &b), (&b, &a)] {
            let mut bridge = Link::new(start.clone(), end.clone());
            bridge.relation = Relation::Network;
            e.apply(&[AddLink { link: bridge }]).unwrap();
            let result = e.sheet().links.last().unwrap();
            if key == "notes" {
                assert_eq!(result.preset, Some(p));
                assert_eq!(result.attrs, e.sheet().links[0].attrs);
            } else {
                assert_eq!(result.preset, None, "{key}");
                assert!(result.attrs.is_empty());
            }
        }
    }
}

#[test]
fn parallel_drag_keeps_the_cross_wire_straight_even_after_reconnecting_and_reversing() {
    let mut e = Editor::new();
    for x in [7, 15] {
        let wire = Link::new(Endpoint::free(x, 7), Endpoint::free(x, 18));
        e.apply(&[AddLink { link: wire }]).unwrap();
    }
    let left = e.sheet().links[0].id;
    let a = e.sheet().links[0].tap_at(pt(7, 10)).unwrap();
    let b = e.sheet().links[1].tap_at(pt(15, 10)).unwrap();
    let branch = Link::new(a, b);
    let id = branch.id;
    e.apply(&[AddLink { link: branch }]).unwrap();
    let before = e.snapshot();
    let check = |e: &Editor| {
        assert_eq!(
            e.sheet().link(id).unwrap().route.points,
            [pt(10, 10), pt(15, 10)]
        )
    };
    e.apply(&[SetPath {
        id: left,
        mode: PathMode::Orthogonal,
        via: vec![pt(7, 8), pt(10, 8), pt(10, 17), pt(7, 17)],
    }])
    .unwrap();
    check(&e);
    let mut primary = e.sheet().link(left).unwrap().clone();
    primary.end = Endpoint::free(9, 18);
    primary.route.via[3] = pt(9, 17);
    e.apply(&[UpdateLink { link: primary }]).unwrap();
    check(&e);
    let mut primary = e.sheet().link(left).unwrap().clone();
    std::mem::swap(&mut primary.start, &mut primary.end);
    primary.route.via.reverse();
    e.apply(&[UpdateLink { link: primary }]).unwrap();
    check(&e);
    assert_eq!(
        *e.doc(),
        storage::decode(&storage::encode(e.doc()).unwrap()).unwrap()
    );
    assert!(e.undo() && e.undo() && e.undo());
    assert_eq!(e.doc(), before.as_ref());
}

#[test]
fn wire_meets_the_visible_outline_on_every_side_and_keeps_the_arrow_on_it() {
    use netcad::{geometry::PITCH, render::Geometry};
    for (kind, depth) in [
        (Kind::AutoShape, 0.25f32),
        (Kind::Ellipse, 0.5 - 3f32.sqrt() / 4.),
    ] {
        let mut e = Editor::new();
        let mut s = Shape::new(kind, "", rect(10, 10, 12, 8));
        if kind == Kind::AutoShape {
            s.auto_shape = Some(AutoShape::Diamond);
        }
        let id = s.id;
        e.apply(&[AddShape { shape: s }]).unwrap();
        for (side, at, offset, x, y) in [
            (Side::Top, (13, 4), 3, 13., 10. + depth * 8.),
            (Side::Bottom, (19, 24), 9, 19., 18. - depth * 8.),
            (Side::Left, (3, 16), 6, 10. + depth * 12., 16.),
            (Side::Right, (28, 12), 2, 22. - depth * 12., 12.),
        ] {
            let mut link = Link::new(
                Endpoint::free(at.0, at.1),
                Endpoint::Anchor {
                    shape: id,
                    side,
                    offset,
                },
            );
            link.arrow = true;
            let wire = link.id;
            e.apply(&[AddLink { link }]).unwrap();
            let scene = render::render(e.sheet(), e.doc());
            let item = scene.items.iter().find(|i| i.id == wire).unwrap();
            let tips: Vec<_> = item
                .parts
                .iter()
                .filter_map(|p| match p.geom {
                    Geometry::Line { b, arrow: true, .. } => Some(b),
                    _ => None,
                })
                .collect();
            assert_eq!(tips.len(), 1);
            let actual = tips[0];
            assert!(
                (actual.0 - x * PITCH).abs() < 0.01 && (actual.1 - y * PITCH).abs() < 0.01,
                "{kind:?} {side:?}: {actual:?}, expected {x} {y} cells"
            );
            assert!(item.parts.iter().all(|p| p.name != "接続点"));
        }
    }
}
