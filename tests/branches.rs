#[path = "fixtures/network.rs"]
mod fixture;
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
fn locked_cross_wires_stop_the_whole_move_including_indirect_followers() {
    let mut e = Editor::new();
    let mut ids = vec![];
    for x in [7, 15] {
        let l = Link::new(Endpoint::free(x, 7), Endpoint::free(x, 18));
        ids.push(l.id);
        e.apply(&[AddLink { link: l }]).unwrap();
    }
    let mut bridges = vec![];
    for y in [10, 14] {
        let across = Link::new(
            e.sheet().links[0].tap_at(pt(7, y)).unwrap(),
            e.sheet().links[1].tap_at(pt(15, y)).unwrap(),
        );
        bridges.push(across.id);
        e.apply(&[AddLink { link: across }]).unwrap();
    }
    let tap = |i: usize, x| {
        e.sheet()
            .link(bridges[i])
            .unwrap()
            .tap_at(pt(x, 10 + 4 * i as i32))
            .unwrap()
    };
    let nested = Link::new(tap(0, 11), tap(1, 11));
    let mut fan = Breakout::new(pt(12, 12), Side::Bottom, 2, "100G", "25G").unwrap();
    fan.input.end = tap(0, 12);
    fan.outputs[0].end = tap(1, 11);
    fan.outputs[1].end = tap(1, 13);
    let locks = [bridges[0], nested.id, fan.id];
    e.apply(&[AddLink { link: nested }, AddBreakout { cable: fan }])
        .unwrap();
    let before = e.snapshot();
    let move_both = || Move {
        ids: ids.clone(),
        delta: pt(2, 3),
    };
    for id in locks {
        e.apply(&[SetLocked {
            ids: vec![id],
            value: true,
        }])
        .unwrap();
        let locked = e.snapshot();
        let serial = e.serial();
        assert!(e.apply(&[move_both()]).is_err());
        assert_eq!(e.snapshot(), locked);
        assert_eq!(e.serial(), serial);
        assert!(e.undo());
        assert_eq!(e.snapshot(), before);
    }
    e.apply(&[move_both()]).unwrap();
    assert_eq!(
        e.sheet().link(bridges[0]).unwrap().route.points,
        [pt(9, 13), pt(17, 13)]
    );
    assert_eq!(e.sheet().breakouts[0].junction, pt(14, 15));
    assert!(e.undo());
    assert_eq!(e.snapshot(), before);
}

#[test]
fn moving_a_parallel_run_keeps_taps_on_that_run_not_the_nearest_one() {
    let mut e = Editor::new();
    let mut wire = Link::new(Endpoint::free(2, 2), Endpoint::free(20, 45));
    let path = |y| vec![pt(18, 2), pt(18, 10), pt(2, 10), pt(2, y), pt(20, y)];
    let id = wire.id;
    wire.route.via = path(15);
    e.apply(&[AddLink { link: wire }]).unwrap();
    for (y, dest) in [(2, 0), (15, 38)] {
        let tap = e.sheet().link(id).unwrap().tap_at(pt(9, y)).unwrap();
        e.apply(&[AddLink {
            link: Link::new(tap, Endpoint::free(9, dest)),
        }])
        .unwrap();
    }
    e.apply(&[SetPath {
        id,
        mode: PathMode::Orthogonal,
        via: path(30),
    }])
    .unwrap();
    assert_eq!(e.sheet().links[1].route.points[0], pt(9, 2));
    assert_eq!(e.sheet().links[2].route.points[0], pt(9, 30));
}

#[test]
fn widening_a_closed_wire_keeps_its_tap_on_the_moved_edge() {
    let mut e = Editor::new();
    let mut wire = Link::new(Endpoint::free(3, 4), Endpoint::free(3, 4));
    let id = wire.id;
    let path = |x| vec![pt(x, 4), pt(x, 12), pt(3, 12)];
    wire.route.via = path(13);
    e.apply(&[AddLink { link: wire }]).unwrap();
    let tap = e.sheet().link(id).unwrap().tap_at(pt(13, 6)).unwrap();
    let branch = Link::new(tap, Endpoint::free(25, 6));
    let child = branch.id;
    e.apply(&[AddLink { link: branch }]).unwrap();
    let before = e.snapshot();
    e.apply(&[SetPath {
        id,
        mode: PathMode::Orthogonal,
        via: path(21),
    }])
    .unwrap();
    assert_eq!(
        e.sheet().link(child).unwrap().route.points,
        [pt(21, 6), pt(25, 6)]
    );
    assert!(e.undo());
    assert_eq!(e.snapshot(), before);
}

#[test]
fn reversing_a_bent_wire_preserves_the_actual_path_and_taps() {
    for (end, via) in [
        (pt(19, 14), vec![]),
        (pt(19, 14), vec![pt(6, 4), pt(6, 2), pt(19, 2)]),
        (pt(3, 4), vec![pt(13, 4), pt(13, 12), pt(3, 12)]),
        (pt(3, 4), vec![pt(13, 12)]),
    ] {
        let mut e = Editor::new();
        let mut wire = Link::new(Endpoint::free(3, 4), Endpoint::Free { at: end });
        wire.arrow = true;
        wire.route.via = via;
        let id = wire.id;
        e.apply(&[AddLink { link: wire }]).unwrap();
        let mut wire = e.sheet().link(id).unwrap().clone();
        let tap = wire.tap_at(pt(9, 4)).unwrap();
        e.apply(&[AddLink {
            link: Link::new(tap, Endpoint::free(9, 18)),
        }])
        .unwrap();
        let before = e.snapshot();
        let branch = e.sheet().links[1].route.clone();
        std::mem::swap(&mut wire.start, &mut wire.end);
        wire.route.via.reverse();
        wire.route.points.reverse();
        let expected = wire.route.clone();
        // Only the reversed points distinguish a loop with a single
        // waypoint. Other reversals work even if a client omits the path.
        if wire.route.via.len() != 1 {
            wire.route.points.clear();
        }
        e.apply(&[UpdateLink { link: wire }]).unwrap();
        assert_eq!(e.sheet().link(id).unwrap().route, expected);
        assert_eq!(e.sheet().links[1].route, branch);
        let after = e.snapshot();
        assert!(e.undo());
        assert_eq!(e.snapshot(), before);
        assert!(e.redo());
        assert_eq!(e.snapshot(), after);
    }
}

#[test]
fn grid_edits_distinguish_diagonal_taps_at_and_just_before_the_inserted_cells() {
    for axis in [Axis::Column, Axis::Row] {
        let mut e = Editor::new();
        let mut link = Link::new(Endpoint::free(4, 4), Endpoint::free(7, 7));
        link.mode = PathMode::Straight;
        e.apply(&[AddLink { link }]).unwrap();
        let parent = &e.sheet().links[0];
        let before = parent.tap_near(4.9998, 4.9998).unwrap();
        let on = parent.tap_at(pt(5, 5)).unwrap();
        e.apply(&[
            AddLink {
                link: Link::new(before, Endpoint::free(2, 9)),
            },
            AddLink {
                link: Link::new(on, Endpoint::free(5, 12)),
            },
        ])
        .unwrap();
        let original = e.snapshot();
        e.apply(&[Space {
            axis,
            at: 5,
            count: 8,
            confirm: false,
        }])
        .unwrap();
        let sheet = e.sheet();
        let (x, y) = if axis == Axis::Column {
            (13, 5)
        } else {
            (5, 13)
        };
        let parent = &sheet.links[0];
        assert_eq!(
            sheet.links[1].start,
            parent.tap_near(4.9998, 4.9998).unwrap()
        );
        assert_eq!(sheet.links[2].start, parent.tap_at(pt(x, y)).unwrap());
        assert!(e.undo());
        assert_eq!(e.snapshot(), original);
    }
}

#[test]
fn grid_edits_transform_taps_on_either_side_and_round_trip() {
    for axis in [Axis::Column, Axis::Row] {
        let point = |a, b| {
            if axis == Axis::Column {
                pt(a, b)
            } else {
                pt(b, a)
            }
        };
        let free = |a, b| Endpoint::Free { at: point(a, b) };
        for (at, count, expected) in [(7, 8, 17), (9, 8, 17), (18, 8, 9), (5, -2, 7), (13, -4, 9)] {
            let mut e = Editor::new();
            let trunk = Link::new(free(4, 10), free(24, 10));
            e.apply(&[AddLink { link: trunk }]).unwrap();
            let tap = e.sheet().links[0].tap_at(point(9, 10)).unwrap();
            let wire = Link::new(tap.clone(), free(9, 21));
            let mut fan = Breakout::new(
                point(9, 16),
                if axis == Axis::Column {
                    Side::Bottom
                } else {
                    Side::Right
                },
                2,
                "100G",
                "25G",
            )
            .unwrap();
            fan.input.end = tap;
            e.apply(&[AddLink { link: wire }, AddBreakout { cable: fan }])
                .unwrap();
            let before = e.snapshot();
            let edit = |count| Space {
                axis,
                at,
                count,
                confirm: false,
            };
            e.apply(&[edit(count)]).unwrap();
            let at = point(expected, 10);
            assert_eq!(e.sheet().links[1].route.points, [at, point(expected, 21)]);
            assert_eq!(
                e.sheet()
                    .resolve(&e.sheet().breakouts[0].input.end)
                    .unwrap()
                    .0,
                at
            );
            assert_eq!(
                storage::decode(&storage::encode(e.doc()).unwrap()).unwrap(),
                *e.doc()
            );
            e.apply(&[edit(-count)]).unwrap();
            assert_eq!(e.sheet().links, before.sheets[0].links);
            assert!(e.undo() && e.undo());
            assert_eq!(e.snapshot(), before);
        }
    }
}

#[test]
fn a_grid_edit_can_lengthen_only_the_far_end_of_a_trunk_with_a_locked_branch() {
    let (mut e, _, branch) = wired();
    e.apply(&[SetLocked {
        ids: vec![branch],
        value: true,
    }])
    .unwrap();
    let before = e.snapshot();
    let insert = |at| Space {
        axis: Axis::Column,
        at,
        count: 8,
        confirm: false,
    };
    assert!(e.apply(&[insert(7)]).is_err());
    assert_eq!(e.snapshot(), before);
    e.apply(&[insert(18)]).unwrap();
    assert_eq!(
        e.sheet().link(branch).unwrap().route.points,
        [pt(9, 10), pt(9, 21)]
    );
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
    let registered = fixture::register(&mut e, "管理系");
    let network = registered;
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
    let registered = fixture::register(&mut e, "管理系");
    let p = registered;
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
                    Geometry::Line { b, .. }
                        if p.style.markers(false)[1].kind == MarkerKind::Arrow =>
                    {
                        Some(b)
                    }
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

#[test]
fn adding_a_device_preserves_the_branch_column_on_the_new_horizontal_section() {
    let mut e = Editor::new();
    let wire = Link::new(Endpoint::free(4, 10), Endpoint::free(54, 10));
    let id = wire.id;
    e.apply(&[AddLink { link: wire }]).unwrap();
    let tap = e.sheet().link(id).unwrap().tap_at(pt(36, 10)).unwrap();
    let branch = Link::new(tap, Endpoint::free(36, 24));
    let child = branch.id;
    e.apply(&[AddLink { link: branch }]).unwrap();
    let before = e.snapshot();
    e.apply(&[AddShape {
        shape: Shape::new(Kind::Device, "SW", rect(10, 6, 12, 8)),
    }])
    .unwrap();
    let route = &e.sheet().link(child).unwrap().route.points;
    assert_eq!(route[0].x, 36);
    assert_ne!(route[0].y, 10);
    assert_eq!(route.len(), 2);
    assert!(e.undo());
    assert_eq!(e.doc(), &*before);
}

#[test]
fn port_growth_does_not_drag_a_branch_along_the_shorter_wire() {
    let mut e = Editor::new();
    let host = Shape::new(Kind::Device, "A", rect(2, 4, 6, 6));
    let id = host.id;
    let wire = Link::new(
        Endpoint::Anchor {
            shape: id,
            side: Side::Right,
            offset: 3,
        },
        Endpoint::free(64, 7),
    );
    let main = wire.id;
    e.apply(&[AddShape { shape: host }, AddLink { link: wire }])
        .unwrap();
    let tap = e.sheet().link(main).unwrap().tap_at(pt(36, 7)).unwrap();
    let branch = Link::new(tap, Endpoint::free(36, 24));
    let child = branch.id;
    e.apply(&[AddLink { link: branch }]).unwrap();
    e.apply(&[AddPorts {
        shape: id,
        side: Side::Top,
        prefix: "".into(),
        start: "01".into(),
        count: 10,
    }])
    .unwrap();
    assert_eq!(e.sheet().link(main).unwrap().route.points[0], pt(22, 7));
    assert_eq!(
        e.sheet().link(child).unwrap().route.points,
        [pt(36, 7), pt(36, 24)]
    );
    let ports = e.sheet().shape(id).unwrap().ports.clone();
    assert!(e.undo());
    e.apply(&[
        SetLocked {
            ids: vec![child],
            value: true,
        },
        SetPorts {
            shape: id,
            ports,
            confirm: false,
        },
    ])
    .unwrap();
    assert_eq!(
        e.sheet().link(child).unwrap().route.points,
        [pt(36, 7), pt(36, 24)]
    );
}

#[test]
fn a_grid_edit_preserves_which_run_owns_a_tap_at_a_self_crossing() {
    for count in [1, -1] {
        let mut e = Editor::new();
        let path = |x, y| vec![pt(10, 5), pt(10, 15), pt(4, 15), pt(4, y), pt(x, y)];
        let mut parent = Link::new(Endpoint::free(2, 5), Endpoint::free(16, 19));
        parent.route.via = path(16, 10);
        let id = parent.id;
        // Both runs cross (10,10). The horizontal run reaches it after 35 of 50 units.
        let child = Link::new(
            Endpoint::Tap {
                link: id,
                position: 700_000_000,
            },
            Endpoint::free(10, 2),
        );
        e.apply(&[AddLink { link: parent }, AddLink { link: child }])
            .unwrap();
        assert_eq!(e.sheet().links[1].route.points[0], pt(10, 10));
        let before = e.snapshot();
        e.apply(&[
            Space {
                axis: Axis::Column,
                at: 12,
                count,
                confirm: false,
            },
            SetPath {
                id,
                mode: PathMode::Orthogonal,
                via: path(16 + count, 11),
            },
        ])
        .unwrap();
        assert_eq!(e.sheet().links[1].route.points[0], pt(10, 11));
        assert!(e.undo());
        assert_eq!(e.snapshot(), before);
    }
}

#[test]
fn a_tapped_drop_returns_to_one_connector_after_a_lan_stretches_and_shrinks() {
    let mut e = Editor::new();
    let sw = Shape::new(Kind::Device, "SW", rect(5, 17, 12, 4));
    let mut lan = Shape::new(Kind::Segment, "LAN", rect(5, 13, 38, 1));
    lan.thin = true;
    let at = |shape| Endpoint::Anchor {
        shape,
        side: Side::Top,
        offset: 6,
    };
    let mut wire = Link::new(at(sw.id), at(lan.id));
    wire.relation = Relation::Network;
    e.apply(&[
        AddShape { shape: sw },
        AddShape { shape: lan },
        AddLink { link: wire },
    ])
    .unwrap();
    let tap = e.sheet().links[0].tap_at(pt(11, 15)).unwrap();
    e.apply(&[AddLink {
        link: Link::new(tap, Endpoint::free(1, 15)),
    }])
    .unwrap();
    let before = e.snapshot();
    for count in [1, -1] {
        e.apply(&[Space {
            axis: Axis::Column,
            at: 11,
            count,
            confirm: false,
        }])
        .unwrap();
    }
    assert_eq!(e.sheet().links[0].route.points, [pt(11, 17), pt(11, 13)]);
    assert_eq!(e.sheet().links[1].start, before.sheets[0].links[1].start);
    assert_eq!(e.sheet().links[1].route.points[0], pt(11, 15));
}

#[test]
fn grid_edits_shift_only_the_affected_anchors_along_a_shared_lan() {
    for vertical in [false, true] {
        let mut e = Editor::new();
        let (axis, side, bounds) = if vertical {
            (Axis::Row, Side::Left, rect(10, 1, 2, 22))
        } else {
            (Axis::Column, Side::Top, rect(1, 10, 22, 2))
        };
        let mut lan = Shape::new(Kind::Segment, "LAN", bounds);
        lan.vertical = vertical;
        let anchor = |offset| Endpoint::Anchor {
            shape: lan.id,
            side,
            offset,
        };
        let branch = |n| {
            Link::new(
                if vertical {
                    Endpoint::free(2, n)
                } else {
                    Endpoint::free(n, 2)
                },
                anchor(n - 1),
            )
        };
        e.apply(&[
            AddShape { shape: lan.clone() },
            AddLink { link: branch(6) },
            AddLink { link: branch(15) },
        ])
        .unwrap();
        let before = e.snapshot();
        let edit = |count| Space {
            axis,
            at: 8,
            count,
            confirm: false,
        };
        e.apply(&[edit(3)]).unwrap();
        assert_eq!(e.sheet().links[0].end, anchor(5));
        assert_eq!(e.sheet().links[1].end, anchor(17));
        assert_eq!(e.sheet().links[1].route.points.len(), 2);
        e.apply(&[edit(-3)]).unwrap();
        assert_eq!(before, e.snapshot());
    }
}

#[test]
fn choosing_a_stroke_is_independent_from_inheriting_the_lan_and_its_addresses() {
    let mut e = Editor::new();
    let registered = fixture::register(&mut e, "管理系");
    let mut lan = Shape::new(Kind::Segment, "", rect(1, 3, 20, 1));
    lan.thin = true;
    lan.preset = Some(registered);
    lan.attrs = [
        ("vlan".into(), "110".into()),
        ("subnet".into(), "192.0.2.0/24".into()),
    ]
    .into();
    lan.style.stroke = Some("#7741BD".into());
    lan.style.width = Some(9);
    e.apply(&[AddShape { shape: lan.clone() }]).unwrap();
    for (x, stroke) in [(3, None), (9, Some("#CC3737"))] {
        let mut link = Link::new(lan.anchor_at(pt(x, 3)), Endpoint::free(x, 14));
        link.relation = Relation::Network;
        link.style.stroke = stroke.map(str::to_owned);
        e.apply(&[AddLink { link }]).unwrap();
        let branch = e.sheet().links.last().unwrap();
        assert_eq!(branch.preset, lan.preset);
        assert_eq!(branch.attrs, lan.attrs);
        assert_eq!(
            branch.style.stroke.as_deref(),
            Some(stroke.unwrap_or("#7741BD"))
        );
        assert_eq!(branch.style.width, None);
    }
    let tap = e.sheet().links[1].tap_at(pt(9, 7)).unwrap();
    let mut extra = Link::new(tap, Endpoint::free(13, 7));
    extra.relation = Relation::Network;
    e.apply(&[AddLink { link: extra }]).unwrap();
    let branch = e.sheet().links.last().unwrap();
    assert_eq!(branch.preset, lan.preset);
    assert_eq!(branch.style.stroke.as_deref(), Some("#CC3737"));
    assert_eq!(branch.attrs, lan.attrs);
}
