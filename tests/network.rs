#[path = "fixtures/network.rs"]
mod fixture;
use netcad::{command::Command::*, geometry::*, *};

#[test]
fn assigning_a_definition_is_scoped_atomic_and_preserves_line_details() {
    let mut e = Editor::new();
    let p = Preset {
        id: Id::new_v4(),
        category: Category::Physical,
        name: "専用線".into(),
        attrs: Attributes::from([("speed".into(), "40GbE".into())]),
        style: render::stroke("#662233", 3),
        ..Default::default()
    };
    let mut a = Link::new(Endpoint::free(2, 2), Endpoint::free(10, 2));
    a.name = "配線 A".into();
    a.attrs = [
        ("start_interface", "eth0"),
        ("end_ip", "192.0.2.1"),
        ("cable_number", "A01"),
        ("notes", "注記"),
        ("vlan", "101"),
    ]
    .map(|(k, v)| (k.into(), v.into()))
    .into();
    a.style.width = Some(6);
    a.route.via = vec![pt(4, 5)];
    let mut b = Breakout::new(pt(20, 30), Side::Bottom, 4, "100G", "25G").unwrap();
    b.output_style.dashed = Some(true);
    let mut other = Link::new(Endpoint::free(4, 22), Endpoint::free(12, 22));
    other.preset = Some(p.id);
    let mut logical = Link::new(Endpoint::free(2, 7), Endpoint::free(10, 7));
    logical.relation = Relation::Network;
    e.apply(&[
        AddPreset { preset: p.clone() },
        link(&a),
        AddBreakout { cable: b.clone() },
        link(&other),
        link(&logical),
    ])
    .unwrap();
    let original = e.snapshot();
    let assign = |ids, preset| AssignDefinition {
        ids,
        preset,
        confirm: false,
    };
    assert!(
        e.apply(&[assign(vec![a.id, logical.id], Some(p.id))])
            .is_err()
    );
    assert_eq!(e.snapshot(), original);
    e.apply(&[assign(vec![a.id, b.id], Some(p.id))]).unwrap();
    let mut expected = original.sheets[0].link(a.id).unwrap().clone();
    expected.preset = Some(p.id);
    assert_eq!(*e.sheet().link(a.id).unwrap(), expected);
    let mut expected_b = original.sheets[0].cable(b.id).unwrap().clone();
    expected_b.preset = Some(p.id);
    expected_b.attrs.remove("speed");
    assert_eq!(*e.sheet().cable(b.id).unwrap(), expected_b);
    assert_eq!(
        e.sheet().link(other.id).unwrap(),
        original.sheets[0].link(other.id).unwrap()
    );
    let saved = e.snapshot();
    assert_eq!(
        storage::decode(&storage::encode(e.doc()).unwrap()).unwrap(),
        *saved
    );
    assert!(e.undo());
    assert_eq!(e.snapshot(), original);
    assert!(e.redo());
    e.apply(&[assign(vec![a.id, b.id], None)]).unwrap();
    expected.preset = None;
    assert_eq!(*e.sheet().link(a.id).unwrap(), expected);
    assert!(e.sheet().cable(b.id).unwrap().preset.is_none());
    assert_eq!(e.sheet().link(other.id).unwrap().preset, Some(p.id));
    assert!(e.undo());
    assert_eq!(e.snapshot(), saved);
}

#[test]
fn a_directly_entered_standard_is_only_replaced_after_confirmation() {
    let mut e = Editor::new();
    let p = Preset {
        id: Id::new_v4(),
        category: Category::Physical,
        name: "光".into(),
        attrs: Attributes::from([("medium".into(), "SMF".into())]),
        ..Default::default()
    };
    let mut a = Link::new(Endpoint::free(2, 2), Endpoint::free(5, 2));
    a.attrs.insert("standard".into(), "旧規格".into());
    let mut b = Breakout::new(pt(20, 30), Side::Bottom, 4, "100G", "25G").unwrap();
    b.attrs.insert("standard".into(), "分岐の規格".into());
    e.apply(&[link(&a), AddBreakout { cable: b.clone() }])
        .unwrap();
    let before = e.snapshot();
    let apply = |ids, confirm| {
        [
            AddPreset { preset: p.clone() },
            AssignDefinition {
                ids,
                preset: Some(p.id),
                confirm,
            },
        ]
    };
    let single = e.apply(&apply(vec![a.id], false)).unwrap_err();
    assert_eq!(single.code, "confirmation_required");
    assert!(single.message.contains("旧規格") && !single.message.contains("分岐の規格"));
    assert_eq!(e.snapshot(), before);
    let error = e.apply(&apply(vec![a.id, b.id], false)).unwrap_err();
    assert_eq!(error.code, "confirmation_required");
    for detail in ["2 件", "旧規格", "分岐の規格"] {
        assert!(error.message.contains(detail), "{}", error.message);
    }
    assert_eq!(e.snapshot(), before);
    e.apply(&apply(vec![a.id, b.id], true)).unwrap();
    assert!(!e.sheet().link(a.id).unwrap().attrs.contains_key("standard"));
    assert!(
        !e.sheet()
            .cable(b.id)
            .unwrap()
            .attrs
            .contains_key("standard")
    );
    assert!(e.undo());
    assert_eq!(e.snapshot(), before);
}

#[test]
fn bulk_confirmation_counts_only_replacements_and_lists_distinct_standards() {
    let mut e = Editor::new();
    let preset = Preset {
        id: Id::new_v4(),
        category: Category::Physical,
        name: "光".into(),
        ..Default::default()
    };
    let target = preset.id;
    e.apply(&[AddPreset { preset }]).unwrap();
    let mut ids = Vec::new();
    for (y, standard) in (1..).zip(["A", "A", "B", "C", "D", "E", "F", "維持"]) {
        let mut wire = Link::new(Endpoint::free(1, y), Endpoint::free(5, y));
        wire.attrs.insert("standard".into(), standard.into());
        wire.preset = (standard == "維持").then_some(target);
        ids.push(wire.id);
        e.apply(&[link(&wire)]).unwrap();
    }
    let before = e.snapshot();
    let err = e
        .apply(&[AssignDefinition {
            ids,
            preset: Some(target),
            confirm: false,
        }])
        .unwrap_err();
    assert_eq!(err.code, "confirmation_required");
    assert!(err.message.contains("7 件"));
    assert!(err.message.contains("A、B、C、D、E"));
    assert!(err.message.contains("ほか 1 種類"));
    assert!(!err.message.contains("維持"));
    assert_eq!(e.snapshot(), before);
}

#[test]
fn assigning_a_definition_to_a_short_lan_band_fits_its_details_in_one_edit() {
    let mut e = Editor::new();
    let mut network = fixture::network("管理");
    network.attrs = [
        ("vlan".into(), "310".into()),
        ("subnet".into(), "192.0.2.0/24".into()),
    ]
    .into();
    let mut lan = Shape::new(Kind::Segment, "", rect(1, 5, 2, 1));
    lan.thin = false;
    lan.show_details = true;
    let mut wire = Link::new(Endpoint::free(2, 1), lan.anchor_at(pt(2, 5)));
    wire.relation = Relation::Network;
    e.apply(&[
        AddPreset {
            preset: network.clone(),
        },
        add(&lan),
        link(&wire),
    ])
    .unwrap();
    let before = e.snapshot();
    for ids in [vec![lan.id], vec![wire.id, lan.id]] {
        e.apply(&[AssignDefinition {
            ids,
            preset: Some(network.id),
            confirm: false,
        }])
        .unwrap();
        let band = e.sheet().shape(lan.id).unwrap();
        assert_eq!(band.preset, Some(network.id));
        assert!(band.bounds.w > lan.bounds.w);
        let link = e.sheet().link(wire.id).unwrap();
        assert_eq!(link.end, wire.end);
        assert_eq!(link.route, before.sheets[0].link(wire.id).unwrap().route);
        e.doc().validate().unwrap();
        assert!(e.undo());
        assert_eq!(e.snapshot(), before);
    }
}

#[test]
fn assigning_a_lan_and_wire_keeps_local_styles_live_and_counts_the_legend_and_trunk() {
    let mut e = Editor::new();
    let mut network = fixture::network("開発");
    network.attrs.insert("vlan".into(), "311".into());
    network.style = render::stroke("#112233", 2);
    let mut lan = Shape::new(Kind::Segment, "共通", rect(1, 5, 18, 1));
    lan.thin = true;
    let mut wire = Link::new(Endpoint::free(2, 2), Endpoint::free(12, 2));
    wire.relation = Relation::Network;
    wire.style.width = Some(5);
    wire.attrs.insert("vlan".into(), "220".into());
    wire.attrs.insert("subnet".into(), "192.0.2.0/24".into());
    let mut trunk = Link::new(Endpoint::free(3, 12), Endpoint::free(15, 12));
    trunk.relation = Relation::Network;
    trunk.trunk = vec![network.id];
    e.apply(&[
        AddPreset {
            preset: network.clone(),
        },
        add(&lan),
        link(&wire),
        link(&trunk),
    ])
    .unwrap();
    let original = e.snapshot();
    let assign = |ids| AssignDefinition {
        ids,
        preset: Some(network.id),
        confirm: false,
    };
    assert!(e.apply(&[assign(vec![wire.id, trunk.id])]).is_err());
    assert_eq!(e.snapshot(), original);
    e.apply(&[assign(vec![wire.id, lan.id])]).unwrap();
    let w = e.sheet().link(wire.id).unwrap();
    assert!(w.attrs.is_empty());
    assert_eq!(w.display_style(e.doc()).width, Some(5));
    assert_eq!(
        e.sheet()
            .shape(lan.id)
            .unwrap()
            .display_style(e.doc())
            .width,
        Some(4)
    );
    let mut legend = Shape::new(Kind::Legend, "凡例", rect(22, 3, 14, 12));
    legend.entries = e.doc().legend_candidates(e.sheet(), &[wire.id]);
    assert_eq!(legend.entries.len(), 1);
    e.apply(&[add(&legend)]).unwrap();
    assert_eq!(
        e.sheet()
            .definition_references()
            .filter(|id| *id == network.id)
            .count(),
        4
    );
    // The legacy command hides a referenced definition. It must never delete it.
    let before_delete = e.snapshot();
    e.apply(&[DeletePreset { id: network.id }]).unwrap();
    assert!(e.doc().preset(network.id).unwrap().hidden);
    assert_eq!(e.doc().sheets, before_delete.sheets);
    assert!(e.undo());
    assert_eq!(e.snapshot(), before_delete);
    network.style = render::stroke("#224466", 3);
    network.style.dashed = Some(true);
    e.apply(&[UpdatePreset {
        preset: network.clone(),
        confirm: true,
    }])
    .unwrap();
    let style = e.sheet().link(wire.id).unwrap().display_style(e.doc());
    assert_eq!(style.width, Some(5));
    assert_eq!(style.dashed, Some(true));
    assert_eq!(style.stroke, network.style.stroke);
    assert_eq!(
        e.sheet()
            .shape(lan.id)
            .unwrap()
            .display_style(e.doc())
            .width,
        Some(4)
    );
    assert_eq!(
        storage::decode(&storage::encode(e.doc()).unwrap()).unwrap(),
        *e.doc()
    );
    for _ in 0..3 {
        assert!(e.undo());
    }
    assert_eq!(e.snapshot(), original);
}

fn dev(name: &str, x: i32, y: i32) -> Shape {
    Shape::new(Kind::Device, name, rect(x, y, 1, 1))
}
fn add(s: &Shape) -> Command {
    AddShape { shape: s.clone() }
}
fn row(id: Id, side: Side, count: u16) -> Command {
    AddPorts {
        shape: id,
        side,
        prefix: "GE".into(),
        start: "1".into(),
        count,
    }
}
fn port(s: &Shape, i: usize) -> Endpoint {
    Endpoint::Port {
        shape: s.id,
        port: s.ports[i].id,
    }
}
fn link(l: &Link) -> Command {
    AddLink { link: l.clone() }
}
fn check_orthogonal(ps: &[Point]) {
    assert!(
        ps.windows(2)
            .all(|pair| pair[0].x == pair[1].x || pair[0].y == pair[1].y)
    );
}

#[test]
fn editing_speed_or_medium_suppresses_only_an_inherited_standard() {
    for (key, value) in [("speed", "25GbE"), ("medium", "SMF")] {
        let mut e = Editor::from_document(netcad::sample::example_document()).unwrap();
        let preset = e
            .doc()
            .presets
            .iter()
            .find(|p| p.name == "10G SR")
            .unwrap()
            .clone();
        let mut wire = Link::new(Endpoint::free(1, 1), Endpoint::free(14, 1));
        wire.relation = Relation::Physical;
        wire.preset = Some(preset.id);
        let mut peer = Link::new(Endpoint::free(1, 6), Endpoint::free(14, 6));
        peer.relation = Relation::Physical;
        peer.preset = Some(preset.id);
        e.apply(&[link(&wire), link(&peer)]).unwrap();
        let before = e.snapshot();
        let mut edit = e.sheet().link(wire.id).unwrap().clone();
        edit.attrs.insert(key.into(), value.into());
        e.apply(&[UpdateLink { link: edit }]).unwrap();
        let saved = storage::decode(&storage::encode(e.doc()).unwrap()).unwrap();
        let sheet = &saved.sheets[0];
        let changed = sheet.link(wire.id).unwrap();
        assert_eq!(
            saved.attributes(changed.preset, &changed.attrs)["standard"],
            ""
        );
        assert_eq!(saved.preset(preset.id).unwrap(), &preset);
        assert_eq!(
            sheet.link(peer.id).unwrap(),
            before.sheets[0].link(peer.id).unwrap()
        );
        let entries = saved.legend_candidates(sheet, &[wire.id]);
        let legend = saved.entry_info(&entries[0]).0;
        assert!(
            legend.contains(value) && !legend.contains("10GBASE-SR"),
            "{legend}"
        );
        let mut restore = changed.clone();
        restore.attrs.remove(key);
        e.apply(&[UpdateLink { link: restore }]).unwrap();
        assert_eq!(e.snapshot(), before);
        assert!(e.undo());
        assert_eq!(e.doc(), &saved);
        assert!(e.undo());
        assert_eq!(e.snapshot(), before);
    }
}

#[test]
fn explicit_wire_copy_keeps_path_and_style_but_only_reconnects_included_targets() {
    let mut e = Editor::new();
    let registered = fixture::register(&mut e, "管理系");
    let a = dev("SW-01", 5, 2);
    let b = dev("SW-02", 16, 23);
    e.apply(&[
        add(&a),
        add(&b),
        row(a.id, Side::Bottom, 2),
        row(b.id, Side::Top, 2),
    ])
    .unwrap();
    let mut wire = Link::new(
        port(e.sheet().shape(a.id).unwrap(), 1),
        port(e.sheet().shape(b.id).unwrap(), 0),
    );
    wire.name = "ストレージ系".into();
    wire.relation = Relation::Network;
    wire.preset = Some(registered);
    wire.attrs.insert("vlan".into(), "100".into());
    wire.arrow = true;
    wire.route.via = vec![pt(8, 15), pt(17, 15)];
    e.apply(&[link(&wire)]).unwrap();
    let original = e.sheet().link(wire.id).unwrap().clone();
    let before = e.snapshot();
    for include_source in [false, true] {
        let ids = if include_source {
            vec![a.id, wire.id]
        } else {
            vec![wire.id]
        };
        let data = e.sheet().copy(&Selection::objects(ids)).unwrap();
        let delta = pt(32, 1);
        let to = data.area.origin().shifted(delta);
        e.apply(&[Paste {
            data: Box::new(data),
            to,
        }])
        .unwrap();
        assert_eq!(e.sheet().link(wire.id).unwrap(), &original);
        let copy = &e.sheet().links[1];
        assert_ne!(copy.id, wire.id);
        let mut expected = original.clone();
        expected.id = copy.id;
        for p in expected
            .route
            .points
            .iter_mut()
            .chain(&mut expected.route.via)
        {
            *p = p.shifted(delta);
        }
        expected.start = if include_source {
            port(&e.sheet().shapes[2], 1)
        } else {
            Endpoint::Free {
                at: expected.route.points[0],
            }
        };
        expected.end = Endpoint::Free {
            at: *expected.route.points.last().unwrap(),
        };
        assert_eq!(copy, &expected);
        assert!(e.undo());
        assert_eq!(e.snapshot(), before);
    }
    // Copying just the device or a cell area must never pull in a dangling cable.
    for selection in [
        Selection::objects(vec![a.id]),
        Selection::cells(rect(0, 0, 13, 18)),
    ] {
        assert!(e.sheet().copy(&selection).unwrap().content.links.is_empty());
    }
}

#[test]
fn moving_a_cut_wire_only_disconnects_outside_targets_after_confirmation() {
    let mut e = Editor::new();
    let s = dev("SW-01", 1, 1);
    e.apply(&[add(&s), row(s.id, Side::Bottom, 2)]).unwrap();
    let l = Link::new(
        port(e.sheet().shape(s.id).unwrap(), 0),
        Endpoint::free(2, 20),
    );
    e.apply(&[link(&l)]).unwrap();
    let before = e.snapshot();
    let source = e.sheet().id;
    let cut = |confirm| Cut {
        source,
        selection: Selection::objects(vec![l.id]),
        to: pt(12, 7),
        confirm,
    };
    assert_eq!(
        e.apply(&[cut(false)]).unwrap_err().code,
        "confirmation_required"
    );
    assert_eq!(before, e.snapshot());
    e.apply(&[cut(true)]).unwrap();
    assert_eq!(e.sheet().link(l.id).unwrap().start, Endpoint::free(12, 7));
    assert!(e.undo());
    assert_eq!(before, e.snapshot());
}

#[test]
fn copying_breakouts_and_branches_keeps_selected_taps_and_detaches_the_rest() {
    let mut e = Editor::new();
    let parent = Link::new(Endpoint::free(2, 4), Endpoint::free(32, 4));
    e.apply(&[link(&parent)]).unwrap();
    let mut fan = Breakout::new(pt(10, 12), Side::Bottom, 2, "100G", "25G").unwrap();
    fan.input.end = e.sheet().links[0].tap_at(pt(10, 4)).unwrap();
    let child = Link::new(
        e.sheet().links[0].tap_at(pt(26, 4)).unwrap(),
        Endpoint::free(26, 18),
    );
    fan.outputs[1].end = Endpoint::free(16, 17);
    let id = fan.id;
    e.apply(&[link(&child), AddBreakout { cable: fan }])
        .unwrap();
    for include_parent in [false, true] {
        let ids = if include_parent {
            vec![parent.id, child.id, id]
        } else {
            vec![child.id, id]
        };
        let selection = Selection::objects(ids);
        let to = e
            .sheet()
            .selection_rect(&selection)
            .unwrap()
            .origin()
            .shifted(pt(40, 5));
        e.apply(&[Copy { selection, to }]).unwrap();
        let new = &e.sheet().breakouts[1];
        assert_eq!(new.junction, pt(50, 17));
        assert_ne!(new.input.id, e.sheet().breakouts[0].input.id);
        let branch = e.sheet().links.last().unwrap();
        for (end, x) in [(&new.input.end, 50), (&branch.start, 66)] {
            assert_eq!(e.sheet().resolve(end).unwrap().0, pt(x, 9));
            assert_eq!(
                end.tap_link(),
                include_parent.then(|| e.sheet().links[2].id)
            );
        }
        e.doc().validate().unwrap();
        assert!(e.undo());
    }
}

#[test]
fn widening_both_chassis_keeps_the_wire_at_the_stationary_ports() {
    let mut e = Editor::new();
    let mut a = Shape::new(Kind::Device, "A", rect(5, 2, 18, 10));
    let mut b = Shape::new(Kind::Device, "B", rect(5, 24, 18, 10));
    a.container = true;
    b.container = true;
    e.apply(&[
        add(&a),
        add(&b),
        row(a.id, Side::Bottom, 4),
        row(b.id, Side::Top, 4),
    ])
    .unwrap();
    let [start, end] = [a.id, b.id].map(|id| port(e.sheet().shape(id).unwrap(), 2));
    let l = Link::new(start, end);
    e.apply(&[link(&l)]).unwrap();
    let wire = e.sheet().link(l.id).unwrap().clone();
    let col = wire.route.points[0].x;
    for count in [1, -1] {
        e.apply(&[Space {
            axis: Axis::Column,
            at: col,
            count,
            confirm: false,
        }])
        .unwrap();
        assert_eq!(e.sheet().link(l.id).unwrap().route, wire.route);
    }
}

#[test]
fn an_attached_branch_does_not_bend_a_straight_run_between_stationary_ports() {
    for axis in [Axis::Column, Axis::Row] {
        let mut e = Editor::new();
        let (a, b, start, end, tap, free) = if axis == Axis::Column {
            (
                rect(4, 2, 16, 5),
                rect(4, 22, 16, 5),
                Side::Bottom,
                Side::Top,
                pt(9, 13),
                Endpoint::free(2, 13),
            )
        } else {
            (
                rect(2, 4, 5, 16),
                rect(22, 4, 5, 16),
                Side::Right,
                Side::Left,
                pt(13, 9),
                Endpoint::free(13, 2),
            )
        };
        let a = Shape::new(Kind::Device, "SW-A", a);
        let b = Shape::new(Kind::Device, "SW-B", b);
        e.apply(&[add(&a), add(&b), row(a.id, start, 8), row(b.id, end, 8)])
            .unwrap();
        let [start, end] = [a.id, b.id].map(|id| port(e.sheet().shape(id).unwrap(), 2));
        let trunk = Link::new(start, end);
        e.apply(&[link(&trunk)]).unwrap();
        let join = e.sheet().link(trunk.id).unwrap().tap_at(tap).unwrap();
        let branch = Link::new(join, free);
        e.apply(&[
            link(&branch),
            SetCell {
                at: pt(33, 33),
                text: "欄外".into(),
            },
        ])
        .unwrap();
        let before = e.snapshot();
        assert_eq!(e.sheet().links[0].route.points.len(), 2);
        assert_eq!(e.sheet().links[1].route.points[0], tap);
        for count in [1, -1] {
            e.apply(&[Space {
                axis,
                at: if axis == Axis::Column { tap.x } else { tap.y },
                count,
                confirm: false,
            }])
            .unwrap();
            assert_eq!(e.sheet().links, before.sheets[0].links);
        }
        assert!(e.undo() && e.undo());
        assert_eq!(e.snapshot(), before);
    }
}

#[test]
fn a_card_connection_and_a_breakout_avoid_new_chassis_ports_and_undo_together() {
    let mut e = Editor::new();
    let mut chassis = Shape::new(Kind::Device, "SW-A", rect(5, 2, 20, 13));
    chassis.container = true;
    let mut card = Shape::new(Kind::Device, "Card 1", rect(7, 5, 8, 5));
    card.parent = Some(chassis.id);
    let other = Shape::new(Kind::Device, "SW-B", rect(7, 22, 16, 5));
    e.apply(&[
        add(&chassis),
        add(&card),
        add(&other),
        row(card.id, Side::Bottom, 4),
        row(other.id, Side::Top, 8),
    ])
    .unwrap();
    let [a, b] = [card.id, other.id].map(|id| port(e.sheet().shape(id).unwrap(), 1));
    let l = Link::new(a, b);
    let mut cable = Breakout::new(pt(26, 13), Side::Right, 2, "100G", "50G").unwrap();
    cable.input.end = Endpoint::free(1, 13);
    e.apply(&[
        link(&l),
        AddBreakout {
            cable: cable.clone(),
        },
    ])
    .unwrap();
    let before = e.snapshot();
    let wire = e.sheet().link(l.id).unwrap();
    assert_eq!(wire.route.points, [pt(10, 10), pt(10, 22)]);
    let input = &e.sheet().cable(cable.id).unwrap().input.route;
    assert_eq!(input.points.len(), 2);
    e.apply(&[row(chassis.id, Side::Bottom, 6)]).unwrap();
    let ports = e.sheet().shape(chassis.id).unwrap().port_layout();
    let wire = e.sheet().link(l.id).unwrap();
    assert_eq!((&wire.start, &wire.end), (&l.start, &l.end));
    let leg = &e.sheet().cable(cable.id).unwrap().input;
    assert_eq!(leg.end, cable.input.end);
    for route in [&wire.route, &leg.route] {
        assert!(!route.unresolved);
        assert!(
            ports
                .iter()
                .all(|p| !routing::hits(&route.points, p.bounds)),
            "{route:?}"
        );
    }
    let after = e.snapshot();
    assert!(e.undo());
    assert_eq!(e.snapshot(), before);
    assert!(e.redo());
    assert_eq!(
        storage::decode(&storage::encode(e.doc()).unwrap()).unwrap(),
        *after
    );
}

#[test]
fn a_tap_slides_along_a_fixed_port_to_port_run_during_column_edits() {
    let mut e = Editor::new();
    let a = Shape::new(Kind::Device, "A", rect(4, 2, 30, 5));
    let b = Shape::new(Kind::Device, "B", rect(4, 24, 30, 5));
    e.apply(&[
        add(&a),
        add(&b),
        row(a.id, Side::Bottom, 14),
        row(b.id, Side::Top, 14),
    ])
    .unwrap();
    let wire = Link::new(
        port(e.sheet().shape(a.id).unwrap(), 0),
        port(e.sheet().shape(b.id).unwrap(), 13),
    );
    e.apply(&[link(&wire)]).unwrap();
    let parent = e.sheet().link(wire.id).unwrap();
    let y = parent
        .route
        .points
        .windows(2)
        .find(|w| w[0].y == w[1].y)
        .unwrap()[0]
        .y;
    let end = if y < 15 { 11 } else { 20 };
    let branch = Link::new(parent.tap_at(pt(16, y)).unwrap(), Endpoint::free(16, end));
    e.apply(&[link(&branch)]).unwrap();
    let before = e.snapshot();
    for (count, x) in [(3, 19), (-3, 16)] {
        e.apply(&[Space {
            axis: Axis::Column,
            at: 13,
            count,
            confirm: false,
        }])
        .unwrap();
        assert_eq!(e.sheet().links[0], before.sheets[0].links[0]);
        assert_eq!(
            e.sheet().link(branch.id).unwrap().route.points,
            [pt(x, y), pt(x, end)]
        );
    }
    assert_eq!(e.snapshot(), before);
    // A second branch with a stationary far port keeps the shared join
    // from sliding away from that port.
    let c = Shape::new(Kind::Device, "C", rect(5, 13, 12, 5));
    e.apply(&[
        add(&c),
        row(c.id, if y < 15 { Side::Top } else { Side::Bottom }, 6),
    ])
    .unwrap();
    let held = Link::new(
        branch.start.clone(),
        port(e.sheet().shape(c.id).unwrap(), 5),
    );
    e.apply(&[link(&held)]).unwrap();
    assert_eq!(e.sheet().link(branch.id).unwrap().route.points.len(), 2);
    e.apply(&[Space {
        axis: Axis::Column,
        at: 13,
        count: 3,
        confirm: false,
    }])
    .unwrap();
    for l in &e.sheet().links[1..] {
        assert_eq!(l.start, branch.start);
    }
}

#[test]
fn taps_at_or_beyond_a_fixed_bend_survive_grid_round_trips() {
    for axis in [Axis::Column, Axis::Row] {
        let mut e = Editor::new();
        let point = |x, y| {
            if axis == Axis::Column {
                pt(x, y)
            } else {
                pt(y, x)
            }
        };
        let (a, b, start, end) = if axis == Axis::Column {
            (
                rect(4, 2, 16, 5),
                rect(4, 25, 16, 5),
                Side::Bottom,
                Side::Top,
            )
        } else {
            (
                rect(2, 4, 5, 16),
                rect(25, 4, 5, 16),
                Side::Right,
                Side::Left,
            )
        };
        let a = Shape::new(Kind::Device, "A", a);
        let b = Shape::new(Kind::Device, "B", b);
        e.apply(&[add(&a), add(&b), row(a.id, start, 8), row(b.id, end, 8)])
            .unwrap();
        for (i, j) in [(2, 0), (0, 2)] {
            let wire = Link::new(
                port(e.sheet().shape(a.id).unwrap(), i),
                port(e.sheet().shape(b.id).unwrap(), j),
            );
            e.apply(&[link(&wire)]).unwrap();
            let parent = e.sheet().link(wire.id).unwrap();
            let cross = parent
                .route
                .points
                .windows(2)
                .find_map(|w| {
                    let at = if axis == Axis::Column { w[0].y } else { w[0].x };
                    (Rect::between(w[0], w[1]).contains(point(7, at))).then_some(at)
                })
                .unwrap();
            let far = if cross < 15 { 15 } else { 12 };
            let tap = parent.tap_at(point(7, cross)).unwrap();
            let free = Endpoint::Free { at: point(7, far) };
            let branch = if i == 0 {
                Link::new(free, tap)
            } else {
                Link::new(tap, free)
            };
            e.apply(&[link(&branch)]).unwrap();
            let before = e.snapshot();
            let edit = |count| Space {
                axis,
                at: 5,
                count,
                confirm: false,
            };
            for n in [1, 2, 3, 4, 8] {
                e.apply(&[edit(n)]).unwrap();
                assert_eq!(e.sheet().links[0], before.sheets[0].links[0]);
                if n <= 2 {
                    assert_eq!(e.sheet().links[1].route.points.len(), 2);
                } else {
                    // The drop no longer fits, but should leave the junction
                    // perpendicularly instead of covering the parent.
                    let mut corners = e.sheet().links[1].route.points.clone();
                    if i == 0 {
                        corners.reverse();
                    }
                    assert_eq!(corners[0], point(7, cross));
                    assert_eq!(corners[1], point(7, far));
                }
                e.apply(&[edit(-n)]).unwrap();
                assert_eq!(e.sheet().links, before.sheets[0].links, "{axis:?} {i} {n}");
                assert!(e.undo() && e.undo());
                assert_eq!(e.snapshot(), before);
            }
            assert!(e.undo() && e.undo());
        }
    }
}

#[test]
fn grid_edits_do_not_straighten_an_existing_elbow_by_moving_its_join() {
    for (offset, at) in [(4, 24), (4, 12), (14, 12)] {
        let mut e = Editor::new();
        let a = Shape::new(Kind::Device, "A", rect(4, 2, 30, 5));
        let b = Shape::new(Kind::Device, "B", rect(offset, 24, 30, 5));
        e.apply(&[
            add(&a),
            add(&b),
            row(a.id, Side::Bottom, 14),
            row(b.id, Side::Top, 14),
        ])
        .unwrap();
        let parent = Link::new(
            port(e.sheet().shape(a.id).unwrap(), 0),
            port(e.sheet().shape(b.id).unwrap(), 13),
        );
        e.apply(&[link(&parent)]).unwrap();
        let parent = e.sheet().link(parent.id).unwrap();
        let y = parent.route.points[1].y;
        let join = parent.tap_at(pt(16, y)).unwrap();
        let far = Endpoint::free(25, if y < 15 { 20 } else { 10 });
        for branch in [Link::new(join.clone(), far.clone()), Link::new(far, join)] {
            e.apply(&[link(&branch)]).unwrap();
            let before = e.snapshot();
            assert_eq!(before.sheets[0].links[1].route.points.len(), 3);
            for count in [1, -1] {
                e.apply(&[Space {
                    axis: Axis::Column,
                    at,
                    count,
                    confirm: false,
                }])
                .unwrap();
            }
            assert_eq!(e.sheet().links, before.sheets[0].links, "{offset} {at}");
            assert!(e.undo() && e.undo() && e.undo());
        }
    }
}

#[test]
fn a_tapped_bend_can_close_and_reopen_when_one_switch_moves() {
    let mut e = Editor::new();
    let a = Shape::new(Kind::Device, "A", rect(4, 2, 16, 5));
    let b = Shape::new(Kind::Device, "B", rect(14, 25, 16, 5));
    e.apply(&[
        add(&a),
        add(&b),
        row(a.id, Side::Bottom, 8),
        row(b.id, Side::Top, 8),
    ])
    .unwrap();
    let source = port(e.sheet().shape(a.id).unwrap(), 6);
    let dest = port(e.sheet().shape(b.id).unwrap(), 0);
    for (from, to) in [(source.clone(), dest.clone()), (dest, source)] {
        let wire = Link::new(from, to);
        e.apply(&[link(&wire)]).unwrap();
        let parent = e.sheet().link(wire.id).unwrap();
        let y = parent.route.points[1].y;
        let join = parent.tap_at(pt(16, y)).unwrap();
        let far = Endpoint::free(16, 15);
        for branch in [Link::new(join.clone(), far.clone()), Link::new(far, join)] {
            e.apply(&[link(&branch)]).unwrap();
            let before = e.snapshot();
            for n in [2, 3, 4, 8] {
                for count in [n, -n] {
                    e.apply(&[Space {
                        axis: Axis::Column,
                        at: 5,
                        count,
                        confirm: false,
                    }])
                    .unwrap();
                    assert!(e.sheet().links.iter().all(|l| !l.route.unresolved));
                }
                assert_eq!(e.sheet().links, before.sheets[0].links, "{n}");
                assert!(e.undo() && e.undo());
                assert_eq!(e.snapshot(), before);
            }
            assert!(e.undo());
        }
        assert!(e.undo());
    }
}

#[test]
fn internal_wires_shifted_by_ports_or_headings_avoid_stationary_devices() {
    let mut e = Editor::new();
    let mut host = Shape::new(Kind::Device, "SW-A", rect(2, 2, 32, 10));
    let mut preset = Preset {
        id: Id::new_v4(),
        name: "機器".into(),
        category: Category::Format,
        ..Default::default()
    };
    host.preset = Some(preset.id);
    host.container = true;
    let mut a = Shape::new(Kind::Device, "A", rect(4, 5, 4, 5));
    let mut b = Shape::new(Kind::Device, "B", rect(26, 5, 4, 5));
    a.parent = Some(host.id);
    b.parent = Some(host.id);
    let other = Shape::new(Kind::Device, "SW-C", rect(13, 12, 6, 3));
    e.apply(&[
        AddPreset {
            preset: preset.clone(),
        },
        add(&host),
        add(&a),
        add(&b),
        add(&other),
        row(a.id, Side::Bottom, 2),
        row(b.id, Side::Bottom, 2),
    ])
    .unwrap();
    let wire = Link::new(
        port(e.sheet().shape(a.id).unwrap(), 0),
        port(e.sheet().shape(b.id).unwrap(), 0),
    );
    e.apply(&[link(&wire)]).unwrap();
    let before = e.snapshot();
    assert!(!routing::hits(
        &e.sheet().link(wire.id).unwrap().route.points,
        other.bounds
    ));
    preset.style.size = Some(64);
    for change in [
        row(host.id, Side::Top, 3),
        FormatObjects {
            ids: vec![host.id],
            style: preset.style.clone(),
        },
        UpdatePreset {
            preset,
            confirm: true,
        },
    ] {
        e.apply(&[change]).unwrap();
        let moved = e.sheet().link(wire.id).unwrap();
        assert_eq!((&moved.start, &moved.end), (&wire.start, &wire.end));
        assert_ne!(moved.route.points, before.sheets[0].links[0].route.points);
        assert!(!moved.route.unresolved);
        assert!(!routing::hits(&moved.route.points, other.bounds));
        assert!(e.undo());
        assert_eq!(e.snapshot(), before);
    }
}

#[test]
fn adding_chassis_ports_reroutes_crossing_wires_but_keeps_open_lanes() {
    let mut e = Editor::new();
    let mut sw = Shape::new(Kind::Device, "SW", rect(5, 2, 18, 13));
    sw.container = true;
    let mut card = Shape::new(Kind::Device, "Card", rect(6, 6, 7, 3));
    card.parent = Some(sw.id);
    let crossing = Link::new(Endpoint::free(1, 13), Endpoint::free(26, 13));
    let lane = Link::new(Endpoint::free(1, 10), Endpoint::free(26, 10));
    e.apply(&[add(&sw), add(&card), link(&crossing), link(&lane)])
        .unwrap();
    let before = e.snapshot();
    assert_eq!(e.sheet().link(crossing.id).unwrap().route.points.len(), 2);
    e.apply(&[row(sw.id, Side::Bottom, 6)]).unwrap();
    let ports = e.sheet().shape(sw.id).unwrap().port_layout();
    let path = &e.sheet().link(crossing.id).unwrap().route;
    assert!(!path.unresolved);
    assert!(
        ports.iter().all(|p| !routing::hits(&path.points, p.bounds)),
        "{path:?}"
    );
    assert_eq!(
        e.sheet().link(lane.id).unwrap(),
        before.sheets[0].link(lane.id).unwrap()
    );
    let new = Link::new(Endpoint::free(1, 14), Endpoint::free(26, 14));
    let direct = Link::new(
        port(e.sheet().shape(sw.id).unwrap(), 1),
        Endpoint::free(8, 21),
    );
    e.apply(&[link(&new), link(&direct)]).unwrap();
    let path = &e.sheet().link(new.id).unwrap().route;
    assert!(!path.unresolved && ports.iter().all(|p| !routing::hits(&path.points, p.bounds)));
    assert!(!e.sheet().link(direct.id).unwrap().route.unresolved);
    assert_eq!(e.sheet().link(direct.id).unwrap().route.points.len(), 2);
    assert!(e.undo() && e.undo());
    assert_eq!(e.snapshot(), before);
}

#[test]
fn port_layout_four_faces_and_no_automatic_shrink() {
    let mut e = Editor::new();
    let s = dev("SW", 4, 6);
    e.apply(&[
        add(&s),
        row(s.id, Side::Top, 6),
        row(s.id, Side::Bottom, 6),
        row(s.id, Side::Left, 1),
        row(s.id, Side::Right, 1),
    ])
    .unwrap();
    let live = e.sheet().shape(s.id).unwrap();
    assert_eq!(live.bounds, rect(4, 6, 12, 8));
    let a = live.port_layout();
    assert_eq!(a[0].bounds, rect(4, 6, 2, 3));
    assert_eq!(a[1].point, pt(7, 6));
    assert_eq!(a[0].angle, -90);
    assert_eq!(a[12].angle, 0);
    assert_eq!(a[12].bounds, rect(4, 9, 3, 2));
    assert_eq!(a[13].point, pt(16, 10));
    let mut ports = live.ports.clone();
    let original = ports.clone();
    ports[0].name = "Ethernet1/0/123".into();
    ports[0].transceiver = "SFP28".into();
    ports[0].show_transceiver = true;
    e.apply(&[SetPorts {
        shape: s.id,
        ports,
        confirm: false,
    }])
    .unwrap();
    let large = e.sheet().shape(s.id).unwrap();
    let bounds = large.bounds;
    let depths = large.depths;
    assert!(depths[0] > 3);
    assert_eq!(
        large.port_layout()[0].bounds.h,
        large.port_layout()[1].bounds.h
    );
    e.apply(&[SetPorts {
        shape: s.id,
        ports: original.clone(),
        confirm: false,
    }])
    .unwrap();
    let short = e.sheet().shape(s.id).unwrap();
    assert_eq!(short.bounds, bounds);
    assert_eq!(short.depths, depths);
    assert_eq!(short.ports[0].id, original[0].id);
    e.apply(&[Resize {
        id: s.id,
        bounds: rect(4, 6, 1, 1),
    }])
    .unwrap();
    assert_eq!(e.sheet().shape(s.id).unwrap().bounds, rect(4, 6, 12, 8));
    assert_eq!(
        port_series("Gi", "1/0/09", 3).unwrap(),
        ["Gi1/0/09", "Gi1/0/10", "Gi1/0/11"]
    );
    assert!(port_series("GE", "A", 3).is_err());
}

#[test]
fn forty_eight_ports_two_cell_spacing_and_stable_references() {
    let mut e = Editor::new();
    let d = dev("SW1", 3, 9);
    e.apply(&[add(&d), row(d.id, Side::Top, 48)]).unwrap();
    let s = e.sheet().shape(d.id).unwrap();
    assert_eq!(s.bounds.w, 96);
    let layout = s.port_layout();
    assert!(
        layout
            .windows(2)
            .all(|p| p[1].point.x == p[0].point.x + 2 && p[0].bounds.right() == p[1].bounds.x)
    );
    let l = Link::new(port(s, 3), Endpoint::free(15, 3));
    let mut ports = s.ports.clone();
    ports[3].side = Side::Bottom;
    e.apply(&[
        link(&l),
        SetPorts {
            shape: d.id,
            ports: ports.clone(),
            confirm: false,
        },
    ])
    .unwrap();
    let last = e.sheet().link(l.id).unwrap().route.points[0];
    assert_eq!(last, pt(4, e.sheet().shapes[0].bounds.bottom()));
    ports.remove(3);
    assert_eq!(
        e.apply(&[SetPorts {
            shape: d.id,
            ports: ports.clone(),
            confirm: false
        }])
        .unwrap_err()
        .code,
        "confirmation_required"
    );
    let before = e.doc().clone();
    e.apply(&[SetPorts {
        shape: d.id,
        ports,
        confirm: true,
    }])
    .unwrap();
    assert_eq!(
        e.sheet().link(l.id).unwrap().start,
        Endpoint::Free { at: last }
    );
    e.undo();
    assert_eq!(e.doc(), &before);
}

#[test]
fn facing_anchors_one_cell_apart_share_a_single_segment() {
    for (bounds, side, from, to) in [
        (rect(10, 5, 4, 4), Side::Right, pt(9, 7), pt(10, 7)),
        (rect(5, 10, 4, 4), Side::Bottom, pt(7, 9), pt(7, 10)),
    ] {
        let mut e = Editor::new();
        let a = Shape::new(Kind::Device, "A", rect(5, 5, 4, 4));
        let b = Shape::new(Kind::Device, "B", bounds);
        let wire = Link::new(
            Endpoint::Anchor {
                shape: a.id,
                side,
                offset: 2,
            },
            Endpoint::Anchor {
                shape: b.id,
                side: side.opposite(),
                offset: 2,
            },
        );
        e.apply(&[add(&a), add(&b), link(&wire)]).unwrap();
        let route = &e.sheet().link(wire.id).unwrap().route;
        assert_eq!(route.points, [from, to]);
        assert!(!route.unresolved);
        let obstacle = Shape::new(Kind::Rectangle, "X", rect(6, 6, 5, 5));
        e.apply(&[add(&obstacle)]).unwrap();
        assert!(e.sheet().link(wire.id).unwrap().route.unresolved);
        assert!(e.undo());
        e.apply(&[SetPath {
            id: wire.id,
            mode: PathMode::Orthogonal,
            via: vec![pt(14, 16)],
        }])
        .unwrap();
        let route = &e.sheet().link(wire.id).unwrap().route;
        assert!(route.unresolved);
        assert!(route.points.contains(&pt(14, 16)));
    }
}

#[test]
fn obstacles_waypoints_unrelated_paths_parallel_and_boundary() {
    let mut e = Editor::new();
    let (a, b) = (dev("a", 2, 8), dev("b", 28, 8));
    let obstacle = Shape::new(Kind::Rectangle, "X", rect(14, 7, 6, 6));
    e.apply(&[
        add(&a),
        add(&b),
        add(&obstacle),
        row(a.id, Side::Right, 1),
        row(b.id, Side::Left, 1),
    ])
    .unwrap();
    let l = Link::new(port(&e.sheet().shapes[0], 0), port(&e.sheet().shapes[1], 0));
    let other = Link::new(Endpoint::free(10, 35), Endpoint::free(17, 39));
    let parallel = Link::new(l.start.clone(), l.end.clone());
    e.apply(&[link(&l), link(&other), link(&parallel)]).unwrap();
    let route = &e.sheet().link(l.id).unwrap().route;
    check_orthogonal(&route.points);
    assert!(route.points[1].x > route.points[0].x);
    assert!(!route.unresolved);
    assert!(!netcad::routing::hits(&route.points, obstacle.bounds));
    assert_ne!(
        route.points,
        e.sheet().link(parallel.id).unwrap().route.points
    );
    let keep = e.sheet().link(other.id).unwrap().clone();
    e.apply(&[
        SetPath {
            id: l.id,
            mode: PathMode::Orthogonal,
            via: vec![pt(13, 3)],
        },
        Move {
            ids: vec![b.id],
            delta: pt(5, 2),
        },
    ])
    .unwrap();
    let live = e.sheet().link(l.id).unwrap();
    assert!(live.route.points.contains(&pt(13, 3)));
    assert_eq!(live.route.via, [pt(13, 3)]);
    assert_eq!(e.sheet().link(other.id).unwrap(), &keep);
    assert_eq!(
        storage::decode(&storage::encode(e.doc()).unwrap()).unwrap(),
        *e.doc()
    );
    let mut broken = e.doc().clone();
    broken.sheets[0].links[0].route.points[0] = pt(0, 0);
    assert!(broken.validate().is_err());
    e.apply(&[SetPath {
        id: l.id,
        mode: PathMode::Straight,
        via: vec![],
    }])
    .unwrap();
    assert_eq!(e.sheet().link(l.id).unwrap().route.points.len(), 2);
    let top = dev("境界", 0, 0);
    e.apply(&[add(&top), row(top.id, Side::Top, 1)]).unwrap();
    let pending = Link::new(
        port(e.sheet().shape(top.id).unwrap(), 0),
        Endpoint::free(23, 6),
    );
    e.apply(&[link(&pending)]).unwrap();
    let r = &e.sheet().link(pending.id).unwrap().route;
    assert!(r.unresolved && r.points.iter().all(|p| p.inside()));
}

#[test]
fn copying_groups_remaps_only_internal_connections_and_moving_both_translates_waypoints() {
    let mut e = Editor::new();
    let a = dev("a", 2, 2);
    let b = dev("b", 2, 18);
    e.apply(&[
        add(&a),
        add(&b),
        row(a.id, Side::Bottom, 2),
        row(b.id, Side::Top, 2),
    ])
    .unwrap();
    let mut inside = Link::new(port(&e.sheet().shapes[0], 0), port(&e.sheet().shapes[1], 1));
    inside.route.via = vec![pt(12, 11)];
    let outer = Link::new(inside.start.clone(), Endpoint::free(45, 4));
    e.apply(&[
        link(&inside),
        link(&outer),
        GroupObjects {
            ids: vec![a.id, b.id],
        },
    ])
    .unwrap();
    let cur = e.sheet().id;
    let range = Selection::cells(rect(1, 1, 14, 24));
    e.apply(&[Copy {
        selection: range,
        to: pt(16, 1),
    }])
    .unwrap();
    assert_eq!(e.sheet().links.len(), 3);
    assert_eq!(e.sheet().groups.len(), 2);
    let new = &e.sheet().links[2];
    assert_ne!(new.start.owner(), Some(a.id));
    assert_ne!(new.start.port_id(), inside.start.port_id());
    assert_eq!(new.route.via, [pt(27, 11)]);
    e.apply(&[Move {
        ids: vec![a.id, b.id],
        delta: pt(2, 1),
    }])
    .unwrap();
    assert_eq!(e.sheet().link(inside.id).unwrap().route.via, [pt(14, 12)]);
    e.apply(&[DuplicateSheet { id: cur }]).unwrap();
    e.doc().validate().unwrap();
    assert_ne!(e.sheet().links[0].start.port_id(), inside.start.port_id());
}

#[test]
fn segment_inheritance_and_shrink_and_no_overwrite_on_rewire() {
    let mut e = Editor::new();
    let mut a = Shape::new(Kind::Segment, "業務", rect(5, 6, 15, 2));
    let mut b = Shape::new(Kind::Segment, "管理", rect(5, 20, 15, 2));
    a.preset = Some(fixture::register(&mut e, "業務系"));
    b.preset = Some(fixture::register(&mut e, "管理系"));
    let start = Endpoint::Anchor {
        shape: a.id,
        side: Side::Bottom,
        offset: 14,
    };
    let end = Endpoint::Anchor {
        shape: b.id,
        side: Side::Top,
        offset: 0,
    };
    let l = Link::new(start.clone(), Endpoint::free(33, 15));
    let conflict = Link::new(start, end.clone());
    e.apply(&[add(&a), add(&b), link(&l), link(&conflict)])
        .unwrap();
    assert_eq!(e.sheet().link(l.id).unwrap().preset, a.preset);
    assert_eq!(e.sheet().link(conflict.id).unwrap().preset, None);
    let mut updated = e.sheet().link(l.id).unwrap().clone();
    updated.end = end;
    e.apply(&[
        UpdateLink { link: updated },
        Resize {
            id: a.id,
            bounds: rect(5, 6, 8, 2),
        },
    ])
    .unwrap();
    assert_eq!(e.sheet().link(l.id).unwrap().preset, a.preset);
    assert_eq!(e.sheet().link(l.id).unwrap().route.points[0], pt(13, 8));
    e.apply(&[Space {
        axis: Axis::Column,
        at: 7,
        count: 3,
        confirm: false,
    }])
    .unwrap();
    assert_eq!(e.sheet().shape(a.id).unwrap().bounds, rect(5, 6, 11, 2));
    e.doc().validate().unwrap();
}

#[test]
fn palette_and_legend_track_identity_style_and_user_notes() {
    let mut e = Editor::new();
    let mut p = fixture::network("業務系");
    p.id = Id::new_v4();
    p.name = "社内 VLAN".into();
    p.attrs.insert("vlan".into(), "20".into());
    let mut q = p.clone();
    q.id = Id::new_v4();
    q.name = "部署 VLAN".into();
    let mut a = Link::new(Endpoint::free(3, 2), Endpoint::free(9, 2));
    a.preset = Some(p.id);
    let mut b = Link::new(Endpoint::free(3, 5), Endpoint::free(9, 5));
    b.preset = Some(p.id);
    b.style.stroke = Some("#256399".into());
    b.trunk = vec![p.id, q.id, q.id];
    e.apply(&[
        AddPreset { preset: p.clone() },
        AddPreset { preset: q.clone() },
        link(&a),
        link(&b),
    ])
    .unwrap();
    assert_eq!(e.sheet().links[1].trunk, vec![p.id, q.id]);
    let mut items = e.doc().legend_candidates(e.sheet(), &[]);
    assert_eq!(items.len(), 3);
    let idx = items
        .iter()
        .position(|i| i.preset == Some(p.id) && i.style.stroke.is_none())
        .unwrap();
    items[idx].description = "固定メモ".into();
    let mut legend = Shape::new(Kind::Legend, "凡例", rect(2, 10, 1, 1));
    legend.entries = items;
    e.apply(&[add(&legend), DuplicateSheet { id: e.sheet().id }])
        .unwrap();
    assert_eq!(e.doc().references(p.id).len(), 2);
    p.style.stroke = Some("#BE3221".into());
    p.attrs.insert("vlan".into(), "30".into());
    let before = e.snapshot();
    let err = e
        .apply(&[UpdatePreset {
            preset: p.clone(),
            confirm: false,
        }])
        .unwrap_err();
    assert_eq!(err.code, "confirmation_required");
    assert!(
        err.message.contains("社内 VLAN") && err.message.contains("30"),
        "{}",
        err.message
    );
    assert_eq!(e.snapshot(), before);
    e.apply(&[
        UpdatePreset {
            preset: p.clone(),
            confirm: true,
        },
        DeletePreset { id: p.id },
    ])
    .unwrap();
    assert!(e.doc().preset(p.id).unwrap().hidden);
    for sheet in &e.doc().sheets {
        let legend = &sheet.shapes[0];
        assert!(legend.bounds.w >= 5 && legend.bounds.h >= 4);
        let (label, style) = e.doc().entry_info(&legend.entries[idx]);
        assert!(label.contains("30") && label.contains("固定メモ"));
        assert_eq!(style.stroke, p.style.stroke);
        assert_eq!(
            e.doc()
                .style(sheet.links[1].preset, &sheet.links[1].style)
                .stroke,
            b.style.stroke
        );
    }
    assert_eq!(e.doc().preset(q.id).unwrap(), &q);
    assert_eq!(
        storage::decode(&storage::encode(e.doc()).unwrap()).unwrap(),
        *e.doc()
    );
    e.undo();
    assert_eq!(e.snapshot(), before);
    assert!(!e.doc().preset(p.id).unwrap().hidden);
}

#[test]
fn logical_legend_retains_only_explicit_overrides_across_definition_edits() {
    for relation in [Relation::Network, Relation::Storage] {
        let mut e = Editor::new();
        let registered = fixture::network("業務系");
        e.apply(&[AddPreset {
            preset: registered.clone(),
        }])
        .unwrap();
        let mut p = registered;
        let mut a = Link::new(Endpoint::free(3, 2), Endpoint::free(12, 2));
        a.relation = relation;
        a.preset = Some(p.id);
        let mut b = Link::new(Endpoint::free(3, 5), Endpoint::free(12, 5));
        b.relation = relation;
        b.preset = Some(p.id);
        b.style.stroke = Some("#5D697E".into());
        b.style.dashed = Some(false);
        e.apply(&[link(&a), link(&b)]).unwrap();
        let mut legend = Shape::new(Kind::Legend, "凡例", rect(2, 9, 1, 1));
        legend.entries = e.doc().legend_candidates(e.sheet(), &[]);
        assert_eq!(legend.entries.len(), 2);
        legend.entries[0].description = "メモ".into();
        e.apply(&[add(&legend)]).unwrap();
        for style in [
            Style {
                stroke: Some("#AB1122".into()),
                dashed: Some(true),
                width: Some(4),
                ..Default::default()
            },
            Style::default(),
        ] {
            p.style = style;
            e.apply(&[UpdatePreset {
                preset: p.clone(),
                confirm: true,
            }])
            .unwrap();
            let doc = storage::decode(&storage::encode(e.doc()).unwrap()).unwrap();
            let sheet = &doc.sheets[0];
            let entries = &sheet.shape(legend.id).unwrap().entries;
            assert_eq!(entries[0].description, "メモ");
            for (item, wire) in entries.iter().zip(&sheet.links) {
                let actual = wire.display_style(&doc);
                assert_eq!(doc.entry_info(item).1, actual);
                let sample = render::legend_sample(&doc, item, render::frame(0., 0., 46., 12.));
                assert_eq!(sample[0].style, actual);
                assert_eq!(item.style, wire.style);
            }
            let mut merged = entries.clone();
            doc.append_legend(&mut merged, sheet, &[]);
            assert_eq!(&merged, entries);
        }
    }
}

#[test]
fn lag_membership_and_independent_bounds() {
    let mut e = Editor::new();
    let a = Link::new(Endpoint::free(3, 2), Endpoint::free(78, 44));
    let b = Link::new(Endpoint::free(8, 2), Endpoint::free(78, 66));
    let mut g = Shape::bundle(Kind::Lag, "LAG1", vec![a.id, b.id], pt(21, 22));
    e.apply(&[link(&a), link(&b), add(&g)]).unwrap();
    let keep = e.sheet().links.clone();
    let frame = Selection::objects(vec![g.id]);
    assert_eq!(
        e.sheet().selection_rect(&frame).unwrap(),
        e.sheet().shape(g.id).unwrap().bounds
    );
    assert!(e.sheet().copy(&frame).is_err());
    assert!(g.bounds.w < 10);
    e.apply(&[
        Move {
            ids: vec![g.id],
            delta: pt(5, 3),
        },
        Resize {
            id: g.id,
            bounds: rect(2, 2, 7, 3),
        },
    ])
    .unwrap();
    assert_eq!(e.sheet().links, keep);
    g.kind = Kind::Team;
    g.id = Id::new_v4();
    e.apply(&[
        add(&g),
        Delete {
            ids: vec![a.id],
            confirm: false,
        },
    ])
    .unwrap();
    assert!(e.sheet().shapes.is_empty());
    assert_eq!(e.sheet().links.len(), 1);
    e.undo();
    assert_eq!(e.sheet().shapes.len(), 1);
}

#[test]
fn deleting_multiple_devices_preserves_unselected_external_cables() {
    let mut e = Editor::new();
    let a = Shape::new(Kind::Device, "A", rect(3, 2, 12, 3));
    let b = Shape::new(Kind::Device, "B", rect(3, 25, 12, 3));
    let mut host = Shape::new(Kind::Device, "C", rect(35, 2, 18, 22));
    host.container = true;
    let mut card = Shape::new(Kind::Device, "card", rect(37, 6, 12, 3));
    card.parent = Some(host.id);
    let mut nic = Shape::new(Kind::Device, "nic", rect(37, 17, 12, 3));
    nic.parent = Some(host.id);
    let external = Link::new(a.anchor_at(pt(5, 5)), b.anchor_at(pt(5, 25)));
    let internal = Link::new(card.anchor_at(pt(40, 9)), nic.anchor_at(pt(40, 17)));
    let mut fan = Breakout::new(pt(12, 15), Side::Bottom, 4, "100G", "25G").unwrap();
    fan.input.end = a.anchor_at(pt(12, 5));
    for (i, leg) in fan.outputs.iter_mut().enumerate() {
        leg.end = b.anchor_at(pt(8 + i as i32, 25));
    }
    e.apply(&[
        add(&a),
        add(&b),
        add(&host),
        add(&card),
        add(&nic),
        link(&external),
        link(&internal),
        AddBreakout { cable: fan.clone() },
    ])
    .unwrap();
    let before = e.snapshot();
    for ids in [vec![a.id, b.id], vec![a.id, b.id, host.id]] {
        let err = e
            .apply(&[Delete {
                ids: ids.clone(),
                confirm: false,
            }])
            .unwrap_err();
        assert_eq!(err.code, "confirmation_required");
        assert!(err.message.contains('7'));
        assert_eq!(e.snapshot(), before);
        e.apply(&[Delete { ids, confirm: true }]).unwrap();
        let wire = e.sheet().link(external.id).unwrap();
        assert!(wire.start.owner().is_none() && wire.end.owner().is_none());
        assert!(
            e.sheet()
                .cable(fan.id)
                .unwrap()
                .ends()
                .all(|leg| leg.end.owner().is_none())
        );
        assert_eq!(
            e.sheet().link(internal.id).is_ok(),
            e.sheet().shape(host.id).is_ok()
        );
        assert!(e.undo());
        assert_eq!(e.snapshot(), before);
    }
    e.apply(&[Delete {
        ids: vec![host.id, card.id],
        confirm: false,
    }])
    .unwrap();
    assert!(e.sheet().link(internal.id).is_err());
    assert!(e.sheet().link(external.id).is_ok());
}

#[test]
fn breakout_count_keeps_ids_and_confirms_connected_removal() {
    let mut e = Editor::new();
    let s = dev("host", 8, 40);
    let mut b = Breakout::new(pt(25, 18), Side::Bottom, 4, "100G", "25G").unwrap();
    b.outputs[3].end = Endpoint::Anchor {
        shape: s.id,
        side: Side::Top,
        offset: 3,
    };
    e.apply(&[add(&s), AddBreakout { cable: b.clone() }])
        .unwrap();
    let input = b.input.id;
    let before = e.sheet().cable(b.id).unwrap().clone();
    let mut c = before.clone();
    c.set_count(8).unwrap();
    e.apply(&[UpdateBreakout {
        cable: c.clone(),
        confirm: false,
    }])
    .unwrap();
    assert_eq!(
        e.sheet().cable(b.id).unwrap().outputs[..4],
        before.outputs[..]
    );
    e.apply(&[Move {
        ids: vec![s.id],
        delta: pt(3, 5),
    }])
    .unwrap();
    assert_eq!(
        e.sheet().cable(b.id).unwrap().outputs[3].route.points[0],
        pt(14, 45)
    );
    c.set_count(2).unwrap();
    assert_eq!(
        e.apply(&[UpdateBreakout {
            cable: c.clone(),
            confirm: false
        }])
        .unwrap_err()
        .code,
        "confirmation_required"
    );
    e.apply(&[UpdateBreakout {
        cable: c,
        confirm: true,
    }])
    .unwrap();
    assert_eq!(e.sheet().cable(b.id).unwrap().input.id, input);
    e.undo();
    assert_eq!(e.sheet().cable(b.id).unwrap().outputs.len(), 8);
    e.apply(&[Delete {
        ids: vec![s.id],
        confirm: true,
    }])
    .unwrap();
    assert_eq!(
        e.sheet().cable(b.id).unwrap().outputs[3].end,
        Endpoint::free(14, 45)
    );
}

#[test]
fn preset_details_and_font_grow_connected_devices_on_all_sheets_without_losing_local_values() {
    let mut e = Editor::new();
    let mut p = fixture::network("業務系");
    e.apply(&[AddPreset { preset: p.clone() }]).unwrap();
    let mut d = dev("SW", 3, 4);
    d.show_details = true;
    d.attrs.insert("model".into(), "専用".into());
    let mut segment = Shape::new(Kind::Segment, "本社", rect(2, 35, 10, 1));
    segment.show_details = true;
    e.apply(&[
        add(&d),
        add(&segment),
        ApplyPreset {
            ids: vec![d.id, segment.id],
            preset: p.id,
        },
        AddPorts {
            shape: d.id,
            side: Side::Bottom,
            prefix: "Ethernet".into(),
            start: "1/1".into(),
            count: 2,
        },
    ])
    .unwrap();
    let shape = e.sheet().shape(d.id).unwrap();
    let depth = shape.depths[1];
    let l = Link::new(port(shape, 0), Endpoint::free(4, 25));
    e.apply(&[link(&l), DuplicateSheet { id: e.sheet().id }])
        .unwrap();
    let original = e.snapshot();
    p.attrs.insert("model".into(), "共通".into());
    p.attrs.insert("vlan".into(), "987".into());
    p.attrs.insert("subnet".into(), "10.2.3.0/24".into());
    p.style.size = Some(24);
    e.apply(&[UpdatePreset {
        preset: p.clone(),
        confirm: true,
    }])
    .unwrap();
    for sheet in &e.doc().sheets {
        let dev = &sheet.shapes[0];
        assert!(dev.depths[1] > depth);
        assert_eq!(dev.bounds.origin(), pt(3, 4));
        assert!(dev.center_box().h >= 5);
        assert_eq!(sheet.links[0].route.points[0], dev.port_layout()[0].point);
        let scene = render::render(sheet, e.doc());
        for s in &sheet.shapes {
            let labels = scene
                .items
                .iter()
                .find(|item| item.id == s.id)
                .unwrap()
                .parts
                .iter()
                .filter_map(|piece| {
                    if let render::Geometry::Text { text, .. } = &piece.geom {
                        Some(text.as_str())
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
                .join(" ");
            assert!(
                labels.contains("VLAN 987") && labels.contains("10.2.3.0/24"),
                "{labels}"
            );
            if s.kind == Kind::Device {
                assert!(labels.contains("専用") && !labels.contains("共通"));
            }
        }
    }
    assert!(e.undo());
    assert_eq!(original, e.snapshot());
}

#[test]
fn multiline_legend_and_large_title_use_their_effective_style() {
    let mut e = Editor::new();
    let mut p = fixture::network("業務系");
    e.apply(&[AddPreset { preset: p.clone() }]).unwrap();
    p.style.size = Some(28);
    let mut s = Shape::new(Kind::Legend, "配線の説明", rect(12, 4, 1, 1));
    s.preset = Some(p.id);
    s.entries.push(Entry {
        description: "予備回線\n北棟の新フロア".into(),
        ..Default::default()
    });
    e.apply(&[
        UpdatePreset {
            preset: p,
            confirm: false,
        },
        add(&s),
    ])
    .unwrap();
    let scene = render::render(e.sheet(), e.doc());
    let item = &scene.items[0];
    let pieces = item
        .parts
        .iter()
        .filter(|part| matches!(part.geom, render::Geometry::Text { .. }))
        .collect::<Vec<_>>();
    let title = pieces[0];
    let desc = pieces[1];
    assert!(title.frame.h >= 35. && title.frame.bottom() <= desc.frame.y);
    assert!(desc.frame.h >= 70. && desc.frame.w >= text_width("北棟の新フロア", 28));
    assert!(desc.frame.bottom() <= item.bounds.bottom());
}

fn exits(path: &[Point], side: Side) -> bool {
    let start = path[path.len() - 1];
    let normal = side.normal();
    path.iter().rev().find(|p| **p != start).is_some_and(|p| {
        let d = p.delta(start);
        pt(d.x.signum(), d.y.signum()) == normal
    })
}
#[test]
fn breakout_uses_its_direction_and_separates_near_and_far_branches() {
    let mut e = Editor::new();
    let b = Breakout::new(pt(20, 10), Side::Bottom, 8, "400G", "50G").unwrap();
    e.apply(&[AddBreakout { cable: b.clone() }]).unwrap();
    let before = e.sheet().cable(b.id).unwrap().clone();
    assert!(exits(&before.input.route.points, Side::Top));
    let mut levels = vec![];
    for leg in &before.outputs {
        let ps = &leg.route.points;
        assert!(exits(ps, Side::Bottom), "{ps:?}");
        assert!(ps.windows(2).all(|w| w[0].y >= w[1].y));
        assert!(!leg.route.unresolved && leg.route.via.is_empty());
        levels.push(ps[ps.len() - 2].y);
    }
    assert_eq!(levels, [11, 12, 13, 14, 14, 13, 12, 11]);
    let mut changed = before.clone();
    changed.direction = Side::Right;
    e.apply(&[UpdateBreakout {
        cable: changed,
        confirm: false,
    }])
    .unwrap();
    let after = e.sheet().cable(b.id).unwrap();
    for (prev, next) in before.ends().zip(after.ends()) {
        assert_eq!(prev.id, next.id);
        assert_eq!(prev.end, next.end);
        assert!(exits(
            &next.route.points,
            if next.id == after.input.id {
                Side::Left
            } else {
                Side::Right
            }
        ));
    }
    assert!(e.undo());
    assert_eq!(e.sheet().cable(b.id).unwrap(), &before);
}

#[test]
fn deleting_a_row_reestablishes_outward_port_exit_and_keeps_shifted_waypoint() {
    let mut e = Editor::new();
    let sw = dev("SW", 3, 3);
    e.apply(&[add(&sw), row(sw.id, Side::Bottom, 1)]).unwrap();
    let endpoint = port(&e.sheet().shapes[0], 0);
    let start = e.sheet().resolve(&endpoint).unwrap().0;
    let mut l = Link::new(endpoint, Endpoint::free(start.x + 9, start.y + 6));
    l.route.via.push(start.shifted(pt(7, 1)));
    e.apply(&[link(&l)]).unwrap();
    let saved = e.snapshot();
    e.apply(&[Space {
        axis: Axis::Row,
        at: start.y,
        count: -1,
        confirm: false,
    }])
    .unwrap();
    let route = &e.sheet().link(l.id).unwrap().route;
    assert!(!route.unresolved);
    assert_eq!(route.via, [start.shifted(pt(7, 0))]);
    assert!(route.points.contains(&route.via[0]));
    assert_eq!(route.points[0], start);
    assert!(
        route.points[1].x == start.x && route.points[1].y > start.y,
        "{:?}",
        route.points
    );
    e.undo();
    assert_eq!(e.snapshot(), saved);
}

#[test]
fn moving_and_copying_a_complete_path_rechecks_existing_obstacles_locally() {
    let mut e = Editor::new();
    let obstacle = Shape::new(Kind::Rectangle, "別の機器", rect(8, 10, 4, 4));
    let l = Link::new(Endpoint::free(2, 3), Endpoint::free(20, 3));
    let fixed = Link::new(Endpoint::free(2, 20), Endpoint::free(20, 20));
    e.apply(&[add(&obstacle), link(&l), link(&fixed)]).unwrap();
    let unrelated = e.sheet().link(fixed.id).unwrap().clone();
    e.apply(&[Move {
        ids: vec![l.id],
        delta: pt(0, 9),
    }])
    .unwrap();
    let moved = &e.sheet().link(l.id).unwrap().route;
    assert!(
        !moved.unresolved && !routing::hits(&moved.points, obstacle.bounds),
        "{:?}",
        moved
    );
    assert_eq!(e.sheet().link(fixed.id).unwrap(), &unrelated);
    e.undo();
    e.apply(&[Copy {
        selection: Selection::Objects { ids: vec![l.id] },
        to: pt(2, 12),
    }])
    .unwrap();
    let copy = &e.sheet().links.last().unwrap().route;
    assert!(!copy.unresolved && !routing::hits(&copy.points, obstacle.bounds));
    assert_eq!(e.sheet().link(fixed.id).unwrap(), &unrelated);
}

#[test]
fn persisted_routes_must_follow_their_constraints_in_order_and_leave_ports_outwards() {
    let mut e = Editor::new();
    let sw = dev("SW", 4, 4);
    e.apply(&[add(&sw), row(sw.id, Side::Bottom, 1)]).unwrap();
    let endpoint = port(&e.sheet().shapes[0], 0);
    let p = e.sheet().resolve(&endpoint).unwrap().0;
    let q = p.shifted(pt(10, 5));
    let mut l = Link::new(endpoint, Endpoint::Free { at: q });
    l.route.via = vec![p.shifted(pt(0, 2)), p.shifted(pt(4, 2))];
    e.apply(&[link(&l)]).unwrap();
    let mut invalid = e.doc().clone();
    invalid.sheets[0].links[0].route.via.reverse();
    assert!(invalid.validate().is_err(), "out of order via");
    for reverse in [false, true] {
        let l = &mut invalid.sheets[0].links[0];
        l.route.via.clear();
        l.route.points = vec![p, pt(q.x, p.y), q];
        if reverse {
            std::mem::swap(&mut l.start, &mut l.end);
            l.route.points.reverse();
        }
        assert!(invalid.validate().is_err(), "port direction");
    }
    invalid.sheets[0].links[0].route.unresolved = true;
    invalid.validate().unwrap();
}

#[test]
fn legends_distinguish_default_regions_links_and_both_ends_of_each_breakout() {
    let mut e = Editor::new();
    let area = Shape::new(Kind::Region, "検証エリア", rect(1, 1, 30, 18));
    let l = Link::new(Endpoint::free(2, 3), Endpoint::free(5, 3));
    let mut a = Breakout::new(pt(10, 10), Side::Right, 4, "100G", "25G").unwrap();
    a.output_style.stroke = Some("#BA1122".into());
    let mut b = Breakout::new(pt(10, 25), Side::Right, 4, "100G", "25G").unwrap();
    b.output_style.stroke = Some("#12BBAA".into());
    e.apply(&[
        add(&area),
        link(&l),
        AddBreakout { cable: a },
        AddBreakout { cable: b },
    ])
    .unwrap();
    let mut legend = Shape::new(Kind::Legend, "凡例", rect(2, 35, 1, 1));
    legend.entries = e.doc().legend_candidates(e.sheet(), &[]);
    assert_eq!(legend.entries.len(), 4);
    e.apply(&[add(&legend)]).unwrap();
    let doc = storage::decode(&storage::encode(e.doc()).unwrap()).unwrap();
    let scene = render::render(&doc.sheets[0], &doc);
    let parts = &scene
        .items
        .iter()
        .find(|i| i.id == legend.id)
        .unwrap()
        .parts;
    for color in ["#42617D", "#BA1122", "#12BBAA", "#2563EB"] {
        assert!(
            parts
                .iter()
                .any(|p| p.style.stroke.as_deref() == Some(color)),
            "missing {color}"
        );
    }
    assert!(
        parts
            .iter()
            .any(|p| matches!(p.geom, render::Geometry::Box) && p.style.dashed == Some(true))
    );
}
#[test]
fn manual_resize_reclaims_port_depth_only_on_the_shortened_axis() {
    let mut edit = Editor::new();
    let sw = dev("SW", 12, 4);
    edit.apply(&[
        add(&sw),
        row(sw.id, Side::Top, 1),
        row(sw.id, Side::Left, 1),
    ])
    .unwrap();
    let ports = edit.sheet().shape(sw.id).unwrap().ports.clone();
    let mut long = ports.clone();
    for p in &mut long {
        p.name = "長い名前のテスト用のポート甲".into();
    }
    edit.apply(&[
        SetPorts {
            shape: sw.id,
            ports: long,
            confirm: false,
        },
        SetPorts {
            shape: sw.id,
            ports,
            confirm: false,
        },
    ])
    .unwrap();
    let device = edit.sheet().shape(sw.id).unwrap();
    let original = device.bounds;
    let old_depth = device.depths;
    assert!(old_depth[0] > 3 && old_depth[2] > 3);
    let cable = Link::new(port(device, 1), Endpoint::free(3, 20));
    edit.apply(&[link(&cable)]).unwrap();
    let old_link = edit.sheet().link(cable.id).unwrap().clone();
    let resize = |w, h| Resize {
        id: sw.id,
        bounds: Rect { w, h, ..original },
    };
    edit.apply(&[resize(original.w + 1, original.h)]).unwrap();
    assert_eq!(edit.sheet().shape(sw.id).unwrap().depths, old_depth);
    assert_eq!(edit.sheet().link(cable.id).unwrap(), &old_link);
    edit.apply(&[resize(1, original.h)]).unwrap();
    let narrow = edit.sheet().shape(sw.id).unwrap();
    assert_eq!(narrow.depths, [old_depth[0], 0, 3, 0]);
    assert_eq!(edit.sheet().link(cable.id).unwrap(), &old_link);
    edit.undo();
    edit.apply(&[resize(original.w + 1, 1)]).unwrap();
    let short = edit.sheet().shape(sw.id).unwrap();
    assert_eq!(short.depths, [3, 0, old_depth[2], 0]);
    let after = edit.sheet().link(cable.id).unwrap();
    assert_eq!(after.route.points[0], short.port_layout()[1].point);
    assert_ne!(after.route.points[0], old_link.route.points[0]);
    edit.undo();
    assert_eq!(edit.sheet().link(cable.id).unwrap(), &old_link);
}

#[test]
fn moving_or_deleting_a_blocker_retries_only_affected_unresolved_routes() {
    let mut edit = Editor::new();
    let block = Shape::new(Kind::Rectangle, "障害物", rect(6, 9, 3, 3));
    let cable = Link::new(Endpoint::free(1, 10), Endpoint::free(20, 10));
    let elsewhere = Link::new(Endpoint::free(1, 6), Endpoint::free(20, 6));
    edit.apply(&[
        add(&block),
        link(&cable),
        link(&elsewhere),
        SetPath {
            id: cable.id,
            mode: PathMode::Orthogonal,
            via: vec![pt(7, 10)],
        },
    ])
    .unwrap();
    let before = edit.snapshot();
    assert!(edit.sheet().link(cable.id).unwrap().route.unresolved);
    for op in [
        Move {
            ids: vec![block.id],
            delta: pt(0, 10),
        },
        Delete {
            ids: vec![block.id],
            confirm: true,
        },
    ] {
        edit.apply(&[op]).unwrap();
        let route = &edit.sheet().link(cable.id).unwrap().route;
        assert!(!route.unresolved);
        assert_eq!(route.via, [pt(7, 10)]);
        assert!(route.points.contains(&pt(7, 10)));
        assert_eq!(
            edit.sheet().link(elsewhere.id).unwrap(),
            before.sheets[0].link(elsewhere.id).unwrap()
        );
        edit.undo();
        assert_eq!(edit.doc(), before.as_ref());
    }
}

#[test]
fn trunk_labels_distinguish_same_color_networks_across_links_and_follow_edits() {
    let mut edit = Editor::new();
    let network = |vlan: &str, color: &str| {
        let mut p = Preset {
            id: Id::new_v4(),
            category: Category::Network,
            name: "管理".into(),
            ..Default::default()
        };
        p.attrs.insert("vlan".into(), vlan.into());
        p.style.stroke = Some(color.into());
        p
    };
    let a = network("10", "#FFEEFF");
    let mut b = network("20", "#ffeeff");
    let mut first = Link::new(Endpoint::free(2, 4), Endpoint::free(30, 4));
    first.trunk = vec![a.id];
    first.show_trunk_vlans = true;
    let mut second = Link::new(Endpoint::free(2, 9), Endpoint::free(30, 9));
    second.trunk = vec![b.id];
    second.show_trunk_vlans = true;
    edit.apply(&[
        AddPreset { preset: a.clone() },
        AddPreset { preset: b.clone() },
        link(&first),
        link(&second),
        DeletePreset { id: a.id },
    ])
    .unwrap();
    let mut legend = Shape::new(Kind::Legend, "凡例", rect(2, 14, 1, 1));
    legend.entries = edit.doc().legend_candidates(edit.sheet(), &[]);
    edit.apply(&[add(&legend)]).unwrap();
    let labels = |e: &Editor, id: Id| {
        let scene = render::render(e.sheet(), e.doc());
        scene
            .items
            .iter()
            .find(|item| item.id == id)
            .unwrap()
            .parts
            .iter()
            .filter_map(|p| match &p.geom {
                render::Geometry::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    for (id, vlan) in [(first.id, "10"), (second.id, "20")] {
        let current = labels(&edit, id);
        assert!(current.iter().any(|s| s.contains(vlan)), "{current:?}");
        assert!(labels(&edit, legend.id).iter().any(|s| s.contains(vlan)));
    }
    b.attrs.insert("vlan".into(), "10".into());
    edit.apply(&[UpdatePreset {
        preset: b.clone(),
        confirm: true,
    }])
    .unwrap();
    let p = labels(&edit, first.id);
    let q = labels(&edit, second.id);
    let desc = labels(&edit, legend.id);
    assert_ne!(p, q);
    for tag in [&p[0], &q[0]] {
        assert!(tag.contains("VLAN 10"), "{tag}");
        let key = tag.split_whitespace().last().unwrap();
        assert!(
            desc.iter().any(|line| line.contains(key)),
            "{key:?} {desc:?}"
        );
    }
    b.style.stroke = Some("#51B8A5".into());
    edit.apply(&[UpdatePreset {
        preset: b,
        confirm: true,
    }])
    .unwrap();
    // Changing color must not erase the two different printed identities.
    assert_eq!(p, labels(&edit, first.id));
    assert_eq!(q, labels(&edit, second.id));
}

#[test]
fn explicit_straight_section_beats_overlap_cost_and_flags_blockers() {
    let mut edit = Editor::new();
    let line = Link::new(Endpoint::free(0, 1), Endpoint::free(16, 1));
    let parallel = Link::new(Endpoint::free(0, 2), Endpoint::free(16, 2));
    let via = vec![pt(0, 2), pt(16, 2)];
    edit.apply(&[
        link(&line),
        link(&parallel),
        SetPath {
            id: line.id,
            mode: PathMode::Orthogonal,
            via: via.clone(),
        },
    ])
    .unwrap();
    let expected = [pt(0, 1), pt(0, 2), pt(16, 2), pt(16, 1)];
    let route = &edit.sheet().link(line.id).unwrap().route;
    assert_eq!(route.points, expected);
    assert!(!route.unresolved);
    let block = Shape::new(Kind::Rectangle, "X", rect(6, 1, 3, 2));
    edit.apply(&[add(&block)]).unwrap();
    let waiting = &edit.sheet().link(line.id).unwrap().route;
    assert_eq!(waiting.via, via);
    assert!(waiting.unresolved);
    assert_eq!(waiting.points, expected);
    edit.apply(&[Move {
        ids: vec![block.id],
        delta: pt(0, 7),
    }])
    .unwrap();
    assert_eq!(edit.sheet().link(line.id).unwrap().route.points, expected);
    assert!(!edit.sheet().link(line.id).unwrap().route.unresolved);
    edit.undo();
    assert!(edit.sheet().link(line.id).unwrap().route.unresolved);
}

#[test]
fn an_explicit_link_definition_takes_priority_and_an_unchanged_save_needs_no_confirmation() {
    let mut e = Editor::from_document(netcad::sample::example_document()).unwrap();
    let mut segment = Shape::new(Kind::Segment, "業務", rect(5, 6, 15, 2));
    segment.preset = Some(fixture::register(&mut e, "業務系"));
    let preset = e
        .doc()
        .presets
        .iter()
        .find(|p| p.name == "10GbE")
        .unwrap()
        .clone();
    let mut wire = Link::new(segment.anchor_at(pt(5, 7)), Endpoint::free(2, 7));
    wire.preset = Some(preset.id);
    e.apply(&[add(&segment), link(&wire)]).unwrap();
    assert_eq!(e.sheet().link(wire.id).unwrap().preset, Some(preset.id));
    let before = e.snapshot();
    e.apply(&[UpdatePreset {
        preset,
        confirm: false,
    }])
    .unwrap();
    assert_eq!(e.snapshot(), before);
    assert!(e.undo());
    assert!(e.sheet().empty());
}

fn link_text(scene: &render::Scene, id: Id) -> String {
    scene
        .items
        .iter()
        .find(|i| i.id == id)
        .unwrap()
        .parts
        .iter()
        .filter_map(|p| match &p.geom {
            render::Geometry::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" ")
}
fn numbered_vlan(v: u16) -> Preset {
    Preset {
        id: Id::new_v4(),
        name: format!("系統 {v}"),
        category: Category::Network,
        attrs: [("vlan".into(), v.to_string())].into(),
        ..Default::default()
    }
}

#[test]
fn trunk_overview_stays_beside_the_wire_and_details_use_only_explicitly_allowed_vlans() {
    let mut e = Editor::new();
    let a = Shape::new(Kind::Device, "SW", rect(2, 2, 14, 4));
    let b = Shape::new(Kind::Device, "L3", rect(2, 10, 16, 4));
    let p = numbered_vlan(100);
    let q = numbered_vlan(200);
    let mut l = Link::new(a.anchor_at(pt(9, 6)), b.anchor_at(pt(9, 10)));
    l.relation = Relation::Network;
    l.preset = Some(p.id);
    l.trunk = vec![q.id];
    e.apply(&[
        add(&a),
        add(&b),
        AddPreset { preset: p.clone() },
        AddPreset { preset: q },
        link(&l),
    ])
    .unwrap();
    for include_base in [false, true] {
        if include_base {
            l.trunk.push(p.id);
            e.apply(&[UpdateLink { link: l.clone() }]).unwrap();
        }
        let title = "トランク";
        assert_eq!(render::link_label(e.doc(), &l), title);
        let allowed = if include_base {
            "VLAN 100, 200"
        } else {
            "VLAN 200"
        };
        assert_eq!(render::trunk_members(e.doc(), &l), allowed);
        assert_eq!(
            render::link_description(e.doc(), &l),
            format!("トランク {allowed}")
        );
        let scene = render::render(e.sheet(), e.doc());
        assert_eq!(link_text(&scene, l.id).replace('\n', " "), title);
        let item = scene.items.iter().find(|i| i.id == l.id).unwrap();
        let label = item
            .parts
            .iter()
            .find(|p| p.name == "配線ラベル")
            .unwrap()
            .frame;
        let x = item.parts[0].frame.x;
        assert!(label.x > x || label.x + label.w < x, "{label:?} at {x:?}");
        assert_eq!(
            e.doc().legend_candidates(e.sheet(), &[l.id]).len(),
            l.trunk.len()
        );
    }
    l.show_trunk_vlans = true;
    l.attrs.insert("vlan".into(), "201".into());
    l.name = "予備".into();
    e.apply(&[UpdateLink { link: l.clone() }]).unwrap();
    assert_eq!(
        render::link_label(e.doc(), &l),
        "予備  トランク VLAN 100, 200"
    );
    l.trunk.clear();
    assert_eq!(render::link_label(e.doc(), &l), "予備  VLAN 201");
}

#[test]
fn link_label_includes_meaning() {
    let mut e = Editor::from_document(netcad::sample::example_document()).unwrap();
    let mut l = Link::new(Endpoint::free(1, 5), Endpoint::free(32, 5));
    l.name = "東棟".into();
    l.preset = Some(
        e.doc()
            .presets
            .iter()
            .find(|p| p.name == "10GbE")
            .unwrap()
            .id,
    );
    l.attrs = [
        ("medium".into(), "DAC".into()),
        ("notes".into(), "長い備考".into()),
    ]
    .into();
    let (a, b) = (numbered_vlan(10), numbered_vlan(20));
    l.show_trunk_vlans = true;
    l.trunk = vec![a.id, b.id];
    e.apply(&[AddPreset { preset: a }, AddPreset { preset: b }, link(&l)])
        .unwrap();
    let title = link_text(&render::render(e.sheet(), e.doc()), l.id);
    assert!(
        title.contains("10 GbE") && title.contains("DAC") && title.contains("東棟"),
        "{title}"
    );
    assert!(
        title.contains("VLAN 10, 20") && title.contains("トランク"),
        "{title}"
    );
    assert!(!title.contains("長い備考"));
    l.attrs.insert("speed".into(), "25GbE".into());
    l.show_details = true;
    e.apply(&[UpdateLink { link: l.clone() }]).unwrap();
    let t = link_text(&render::render(e.sheet(), e.doc()), l.id);
    assert!(t.contains("25 GbE") && !t.contains("10 GbE") && t.contains("長い備考"));
    let mut plain = Link::new(Endpoint::free(1, 8), Endpoint::free(32, 8));
    plain.relation = Relation::Network;
    plain.name = "管理".into();
    e.apply(&[link(&plain)]).unwrap();
    assert_eq!(
        link_text(&render::render(e.sheet(), e.doc()), plain.id),
        "管理"
    );
}

#[test]
fn link_label_avoids_intersections_objects_and_previous_text() {
    use render::*;
    let mut e = Editor::new();
    let mut l = Link::new(Endpoint::free(1, 5), Endpoint::free(33, 5));
    l.attrs.insert("speed".into(), "10GbE".into());
    let mut v = Link::new(Endpoint::free(17, 1), Endpoint::free(17, 13));
    v.attrs.insert("vlan".into(), "20".into());
    v.relation = Relation::Network;
    let mut tiny = Link::new(Endpoint::free(3, 9), Endpoint::free(4, 9));
    tiny.name = "短い配線でも名称を省略しない".into();
    let obstacle = Shape::new(Kind::Rectangle, "障害物", rect(5, 7, 12, 4));
    e.apply(&[add(&obstacle), link(&l), link(&v), link(&tiny)])
        .unwrap();
    let doc = e.snapshot();
    let scene = render(e.sheet(), e.doc());
    let mut seen = vec![
        Frame::from(obstacle.bounds),
        frame(17. * 24. - 3., 5. * 24. - 3., 6., 6.),
    ];
    for i in scene.items.iter().filter(|i| i.id != obstacle.id) {
        for p in i
            .parts
            .iter()
            .filter(|p| matches!(p.geom, Geometry::Text { .. }))
        {
            let a = p.frame;
            assert!(a.x >= 0. && a.y >= 0.);
            assert!(
                seen.iter().all(|b| a.right() <= b.x
                    || b.right() <= a.x
                    || a.bottom() <= b.y
                    || b.bottom() <= a.y),
                "{a:?}  {seen:?}"
            );
            seen.push(a);
        }
    }
    assert!(seen.len() >= 5);
    assert!(link_text(&scene, tiny.id).contains(&tiny.name));
    assert!(
        scene
            .items
            .iter()
            .find(|i| i.id == tiny.id)
            .unwrap()
            .parts
            .iter()
            .any(|p| p.name == "引き出し線")
    );
    assert_eq!(e.snapshot(), doc);
}

#[test]
fn link_label_ranges_do_not_merge_duplicate_vlans_and_keep_system_names_in_the_legend() {
    let mut e = Editor::new();
    let mut l = Link::new(Endpoint::free(1, 6), Endpoint::free(21, 6));
    l.show_trunk_vlans = true;
    let mut ops = vec![];
    for n in [
        10, 11, 12, 13, 13, 20, 22, 24, 26, 28, 30, 32, 34, 36, 38, 40, 42,
    ] {
        let preset = numbered_vlan(n);
        l.trunk.push(preset.id);
        ops.push(AddPreset { preset });
    }
    let name = Preset {
        id: Id::new_v4(),
        name: "開発用".into(),
        category: Category::Network,
        ..Default::default()
    };
    l.trunk.push(name.id);
    ops.push(AddPreset { preset: name });
    ops.push(link(&l));
    e.apply(&ops).unwrap();
    let title = render::link_label(e.doc(), &l);
    assert!(
        title.contains("VLAN 10–12, 13 #") && !title.contains("開発用"),
        "{title}"
    );
    let duplicates: Vec<_> = title
        .split(", ")
        .filter(|s| s.starts_with("13 #"))
        .collect();
    assert_eq!(duplicates.len(), 2);
    assert_ne!(duplicates[0], duplicates[1]);
    assert!(
        e.doc()
            .legend_candidates(e.sheet(), &[])
            .iter()
            .any(|row| e.doc().entry_info(row).0 == "開発用")
    );
    let scene = render::render(e.sheet(), e.doc());
    let parts = &scene.items[0].parts;
    // An unobstructed trunk has room for a folded caption alongside it.
    // The old numbered leader would repeat the key and break the wire.
    assert!(
        !parts
            .iter()
            .any(|p| matches!(p.name.as_str(), "引き出し線" | "対応記号"))
    );
    let label = parts.iter().find(|p| p.name == "配線ラベル").unwrap();
    let y = 6. * geometry::PITCH;
    assert!(label.frame.bottom() < y || label.frame.y > y);
    assert!(label.frame.w <= 240.);
    let printed = link_text(&scene, l.id);
    assert!(printed.contains('\n'));
    assert_eq!(
        printed.split_whitespace().collect::<Vec<_>>(),
        title.split_whitespace().collect::<Vec<_>>()
    );
    assert!(!printed.contains("[1]"));
    assert_eq!(e.sheet().links[0].trunk, l.trunk);
    let snapshot = e.snapshot();
    l.hide_summary = true;
    l.name = "搬送".into();
    e.apply(&[UpdateLink { link: l.clone() }]).unwrap();
    assert_eq!(link_text(&render::render(e.sheet(), e.doc()), l.id), "搬送");
    let again = storage::decode(&storage::encode(e.doc()).unwrap()).unwrap();
    assert_eq!(again, *e.doc());
    assert!(e.undo());
    assert_eq!(e.snapshot(), snapshot);
}

#[test]
fn link_label_storage_follows_target_rename_and_network_has_no_guessed_speed() {
    let mut e = Editor::new();
    fixture::register(&mut e, "業務系");
    let mut volume = dev("vol_data", 22, 1);
    let mut storage = Link::new(Endpoint::free(1, 2), volume.anchor_towards(pt(1, 2)));
    storage.relation = Relation::Storage;
    storage.attrs.insert("protocol".into(), "NFS".into());
    e.apply(&[add(&volume), link(&storage)]).unwrap();
    assert_eq!(render::link_label(e.doc(), &storage), "NFS  vol_data");
    volume.name = "vol_112".into();
    e.apply(&[UpdateShape { shape: volume }]).unwrap();
    assert_eq!(render::link_label(e.doc(), &storage), "NFS  vol_112");
    let mut logical = storage.clone();
    logical.relation = Relation::Network;
    logical.preset = e
        .doc()
        .presets
        .iter()
        .find(|p| p.name == "業務系")
        .map(|p| p.id);
    logical.attrs.clear();
    assert_eq!(render::link_label(e.doc(), &logical), "");
}

#[test]
fn logical_line_respects_the_registered_stroke_and_its_override() {
    let mut e = Editor::new();
    let mut p = numbered_vlan(20);
    p.style.dashed = Some(false);
    let mut l = Link::new(Endpoint::free(1, 2), Endpoint::free(14, 2));
    l.relation = Relation::Network;
    l.preset = Some(p.id);
    e.apply(&[AddPreset { preset: p }, link(&l)]).unwrap();
    assert_eq!(l.display_style(e.doc()).dashed, Some(false));
    l.style.dashed = Some(true);
    assert_eq!(l.display_style(e.doc()).dashed, Some(true));
}

#[test]
fn example_trunk_clear_keeps_the_logical_path_and_removes_the_derived_title() {
    let d = sample::example().unwrap();
    let sheet = &d.sheets[1];
    assert!(sheet.links.iter().all(|l| l.relation == Relation::Network));
    let mut trunk = sheet
        .links
        .iter()
        .find(|l| !l.trunk.is_empty())
        .unwrap()
        .clone();
    assert!(render::link_label(&d, &trunk).contains("トランク"));
    trunk.trunk.clear();
    assert!(!render::link_label(&d, &trunk).contains("トランク"));
}

#[test]
fn storage_labels_between_adjacent_ports_and_lag_stay_on_their_own_cables() {
    let mut e = Editor::new();
    let registered = fixture::register(&mut e, "ストレージ系");
    let a = dev("SW-01", 2, 1);
    let b = dev("SW-02", 2, 15);
    e.apply(&[
        add(&a),
        add(&b),
        row(a.id, Side::Bottom, 8),
        row(b.id, Side::Top, 8),
    ])
    .unwrap();
    let storage = registered;
    let mut group = Shape::new(Kind::Lag, "LAG 1", rect(3, 9, 4, 2));
    for i in 0..5 {
        let mut l = Link::new(
            port(e.sheet().shape(a.id).unwrap(), i),
            port(e.sheet().shape(b.id).unwrap(), i),
        );
        if i < 3 {
            group.members.push(l.id);
        } else {
            l.relation = Relation::Network;
            l.preset = Some(storage);
            l.attrs.insert("vlan".into(), "101".into());
        }
        e.apply(&[link(&l)]).unwrap();
    }
    e.apply(&[add(&group)]).unwrap();
    let scene = render::render(e.sheet(), e.doc());
    let mut labels = vec![];
    for l in &e.sheet().links[3..] {
        let item = scene.items.iter().find(|i| i.id == l.id).unwrap();
        assert_eq!(link_text(&scene, l.id), "VLAN 101");
        assert!(
            item.parts
                .iter()
                .all(|p| p.name != "引き出し線" && p.name != "対応記号")
        );
        let r = item
            .parts
            .iter()
            .find(|p| p.name == "配線ラベル")
            .unwrap()
            .frame;
        let x = l.route.points[0].x as f32 * PITCH;
        assert_eq!(r.mid().0, x);
        assert!(r.x > x - 2. * PITCH && r.right() < x + 2. * PITCH);
        assert!(r.y > 6. * PITCH && r.bottom() < 15. * PITCH);
        assert!(marks(&e, group.id).0.iter().all(|frame| !frame.overlaps(r)));
        labels.push(r);
    }
    assert!(!labels[0].overlaps(labels[1]));
}

#[test]
fn readable_labels_beside_parallel_wires_need_no_numbered_callout() {
    let mut e = Editor::new();
    for x in [5, 6] {
        let mut l = Link::new(Endpoint::free(x, 3), Endpoint::free(x, 12));
        l.attrs.insert("speed".into(), "100GbE".into());
        e.apply(&[link(&l)]).unwrap();
    }
    let scene = render::render(e.sheet(), e.doc());
    for item in &scene.items {
        assert_eq!(link_text(&scene, item.id), "100 GbE");
        assert!(item.parts.iter().all(|p| p.name != "引き出し線"));
    }
}

fn bundled_lines(paths: &[(Point, Point)], name: &str) -> (Editor, Id) {
    let mut e = Editor::new();
    let mut ids = vec![];
    for &(a, b) in paths {
        let mut l = Link::new(Endpoint::Free { at: a }, Endpoint::Free { at: b });
        l.mode = PathMode::Straight;
        e.apply(&[link(&l)]).unwrap();
        ids.push(l.id);
    }
    let mut group = Shape::new(Kind::Lag, name, rect(19, 8, 5, 2));
    group.members = ids[..2].to_vec();
    let before = e.sheet().links.clone();
    e.apply(&[add(&group)]).unwrap();
    assert_eq!(before, e.sheet().links, "grouping must not rewire");
    (e, group.id)
}
fn marks(e: &Editor, id: Id) -> (Vec<render::Frame>, Vec<render::Frame>) {
    let scene = render::render(e.sheet(), e.doc());
    let item = scene.items.iter().find(|item| item.id == id).unwrap();
    let mut labels = vec![];
    let mut boxes = vec![];
    for p in &item.parts {
        match &p.geom {
            render::Geometry::Text { text, .. } => {
                assert_eq!(text, &e.sheet().shape(id).unwrap().name);
                labels.push(p.frame);
            }
            render::Geometry::Round => boxes.push(p.frame),
            _ => {}
        }
    }
    (labels, boxes)
}
#[test]
fn bundle_labels_keep_the_identifying_line_inside_the_visible_frame() {
    let vertical = |x| (pt(x, 3), pt(x, 28));
    let horizontal = |y| (pt(3, y), pt(30, y));
    for paths in [
        [vertical(7), vertical(38)],
        [vertical(7), vertical(9)],
        [horizontal(7), horizontal(9)],
    ] {
        let name = "上流\nLAG\n25";
        let (mut e, id) = bundled_lines(&paths, name);
        let before = e.snapshot();
        let preset = Preset {
            id: Id::new_v4(),
            name: "提出用".into(),
            category: Category::Format,
            style: Style {
                size: Some(24),
                ..Default::default()
            },
            ..Default::default()
        };
        e.apply(&[
            AddPreset {
                preset: preset.clone(),
            },
            ApplyPreset {
                ids: vec![id],
                preset: preset.id,
            },
        ])
        .unwrap();
        let (tags, _) = marks(&e, id);
        assert!(!tags.is_empty());
        for frame in tags {
            let lines = render::text_lines(name, &preset.style, frame);
            assert_eq!(lines.last().unwrap().2, "25");
            assert!(
                lines
                    .iter()
                    .all(|(_, y, _)| *y - 12. >= frame.y && *y + 12. <= frame.bottom()),
                "identifier clipped {frame:?} {lines:?}"
            );
        }
        assert_eq!(e.sheet().links, before.sheets[0].links);
        assert!(e.undo());
        assert_eq!(e.snapshot(), before);
    }
}

#[test]
fn moving_a_bundle_label_with_an_annotation_only_pins_it_if_the_wires_stay() {
    let (mut e, id) = bundled_lines(&[(pt(8, 3), pt(8, 21)), (pt(10, 3), pt(10, 21))], "LAG-01");
    let text = Shape::new(Kind::Text, "A", rect(13, 9, 2, 1));
    e.apply(&[add(&text)]).unwrap();
    let before = e.snapshot();
    let delta = pt(0, 5);
    for with_wires in [false, true] {
        let mut ids = vec![id, text.id];
        if with_wires {
            ids.extend(&e.sheet().shape(id).unwrap().members);
        }
        e.apply(&[Move { ids, delta }]).unwrap();
        assert_eq!(e.sheet().shape(id).unwrap().manual_bundle, !with_wires);
        for key in [id, text.id] {
            let old = before.sheets[0].shape(key).unwrap();
            assert_eq!(
                e.sheet().shape(key).unwrap().bounds,
                old.bounds.shifted(delta)
            );
        }
        if !with_wires {
            assert_eq!(e.sheet().links, before.sheets[0].links);
        }
        assert!(e.undo());
        assert_eq!(e.snapshot(), before);
    }
}

#[test]
fn bundle_marks_follow_members() {
    let vertical = |x| (pt(x, 3), pt(x, 15));
    let horizontal = |y| (pt(3, y), pt(20, y));
    let a = vertical(4);
    for inputs in [
        vec![a, vertical(40)],
        vec![a, horizontal(8)],
        vec![a, (pt(6, 14), pt(6, 24))],
        vec![a, vertical(6), vertical(5)],
        vec![a, vertical(4)],
    ] {
        let (e, id) = bundled_lines(&inputs, "LAG 7");
        let (labels, boxes) = marks(&e, id);
        assert_eq!(labels.len(), 2, "{inputs:?}");
        assert!(boxes.is_empty());
        assert!(!labels[0].overlaps(labels[1]));
        if inputs[1] == vertical(40) {
            for (r, x) in labels.iter().zip([4., 40.]) {
                assert!((r.mid().0 - x * 24.).abs() <= 24.);
            }
        }
        assert!(
            e.sheet()
                .links
                .iter()
                .all(|l| l.trunk.is_empty() && l.attrs.is_empty())
        );
    }
    for inputs in [[a, vertical(6)], [horizontal(4), horizontal(6)]] {
        let (e, id) = bundled_lines(&inputs, "LAG 9");
        let (labels, boxes) = marks(&e, id);
        assert_eq!((labels.len(), boxes.len()), (1, 1));
        let b = boxes[0];
        assert!(b.w <= 6. * 24. && b.h <= 6. * 24.);
        if inputs[0] == a {
            assert!(b.x < 4. * 24. && b.right() > 6. * 24., "{b:?}");
        } else {
            assert!(b.y < 4. * 24. && b.bottom() > 6. * 24., "{b:?}");
        }
    }
}
#[test]
fn bundle_marks_avoid_equipment_and_follow_manual_routes_without_changing_them() {
    let (mut e, id) = bundled_lines(&[(pt(4, 3), pt(4, 15)), (pt(6, 3), pt(6, 15))], "LAG");
    let block = Shape::new(Kind::Rectangle, "装置", rect(5, 3, 1, 12));
    let (free, _) = marks(&e, id);
    assert_eq!(free.len(), 1);
    let first = e.sheet().links[0].id;
    let via = vec![pt(4, 4), pt(30, 4), pt(30, 14), pt(4, 14)];
    e.apply(&[SetPath {
        id: first,
        mode: PathMode::Orthogonal,
        via: via.clone(),
    }])
    .unwrap();
    let (m, b) = marks(&e, id);
    assert_eq!(m.len(), 2);
    assert!(b.is_empty());
    assert_eq!(e.sheet().links[0].route.via, via);
    let snapshot = e.snapshot();
    e.apply(&[Move {
        ids: vec![id],
        delta: pt(3, 1),
    }])
    .unwrap();
    let manual = marks(&e, id);
    assert_eq!(e.sheet().links, snapshot.sheets[0].links);
    e.apply(&[SetPath {
        id: first,
        mode: PathMode::Orthogonal,
        via: vec![],
    }])
    .unwrap();
    assert_eq!(marks(&e, id), manual);
    let saved = storage::decode(&storage::encode(e.doc()).unwrap()).unwrap();
    assert_eq!(marks(&Editor::from_document(saved).unwrap(), id), manual);
    assert!(e.undo());
    assert!(e.undo());
    assert_eq!(e.snapshot(), snapshot);
    assert!(e.undo());
    // A straight connector keeps the test obstruction in the enclosure even
    // though a routed cable would usually seek a different path.
    for i in 0..2 {
        let wire = e.sheet().links[i].id;
        e.apply(&[SetPath {
            id: wire,
            mode: PathMode::Straight,
            via: vec![],
        }])
        .unwrap();
    }
    e.apply(&[add(&block)]).unwrap();
    assert_eq!(marks(&e, id).0.len(), 2);
}

#[test]
fn bundle_marks_are_independent_across_groups_and_follow_updates_and_undo() {
    let mut e = Editor::new();
    let mut ids = vec![];
    for x in [6, 8, 28] {
        let l = Link::new(Endpoint::free(x, 2), Endpoint::free(x, 20));
        ids.push(l.id);
        e.apply(&[link(&l)]).unwrap();
    }
    let lag = Shape::automatic_bundle(Kind::Lag, "LAG 8", ids[0..2].to_vec());
    let team = Shape::automatic_bundle(Kind::Team, "Team A", ids[0..2].to_vec());
    e.apply(&[add(&lag), add(&team)]).unwrap();
    let first = marks(&e, lag.id).0;
    let second = marks(&e, team.id).0;
    assert_eq!((first.len(), second.len()), (1, 1));
    assert!(!first[0].overlaps(second[0]));
    let links = e.sheet().links.clone();
    let mut shape = e.sheet().shape(lag.id).unwrap().clone();
    shape.members.push(ids[2]);
    e.apply(&[UpdateShape { shape }]).unwrap();
    assert_eq!(marks(&e, lag.id).0.len(), 3);
    assert_eq!(e.sheet().links, links);
    let before = e.snapshot();
    e.apply(&[Delete {
        ids: vec![ids[0]],
        confirm: false,
    }])
    .unwrap();
    assert_eq!(e.sheet().shape(lag.id).unwrap().members, ids[1..]);
    assert!(e.sheet().shape(team.id).is_err());
    assert_eq!(e.sheet().links, links[1..]);
    assert!(e.undo());
    assert_eq!(e.snapshot(), before);
    let reopened =
        Editor::from_document(storage::decode(&storage::encode(e.doc()).unwrap()).unwrap())
            .unwrap();
    for id in [lag.id, team.id] {
        assert_eq!(marks(&reopened, id), marks(&e, id));
    }
}

#[test]
fn network_names_belong_in_the_legend_and_vlan_numbers_on_the_wire() {
    let mut edit = Editor::new();
    fixture::register(&mut edit, "管理系");
    let p = edit
        .doc()
        .presets
        .iter()
        .find(|p| p.name == "管理系")
        .unwrap()
        .clone();
    for (y, n) in [(2, "100"), (7, "200"), (12, "100")] {
        let mut l = Link::new(Endpoint::free(2, y), Endpoint::free(20, y));
        l.relation = Relation::Network;
        l.preset = Some(p.id);
        l.attrs.insert("vlan".into(), n.into());
        edit.apply(&[link(&l)]).unwrap();
        assert_eq!(render::link_label(edit.doc(), &l), format!("VLAN {n}"));
    }
    let entries = edit.doc().legend_candidates(edit.sheet(), &[]);
    assert_eq!(entries.len(), 2);
    let labels = entries
        .iter()
        .map(|e| edit.doc().entry_info(e).0)
        .collect::<Vec<_>>();
    assert_eq!(labels, ["管理系  VLAN 100", "管理系  VLAN 200"]);
    assert_eq!(edit.doc().preset(p.id).unwrap(), &p);
    let mut local = edit.sheet().links[0].clone();
    local.attrs.insert("network".into(), "監視".into());
    assert_eq!(render::link_label(edit.doc(), &local), "VLAN 100");
    local.preset = None;
    assert_eq!(render::link_label(edit.doc(), &local), "VLAN 100");
}

#[test]
fn a_vlan_only_name_is_never_printed_twice_or_kept_after_line_override() {
    let mut edit = Editor::from_document(netcad::sample::example_document()).unwrap();
    let mut p = numbered_vlan(100);
    p.name = "VLAN 100".into();
    let mut l = Link::new(Endpoint::free(2, 3), Endpoint::free(20, 3));
    l.relation = Relation::Network;
    l.preset = Some(p.id);
    edit.apply(&[AddPreset { preset: p }, link(&l)]).unwrap();
    for expected in ["VLAN 100", "VLAN 200"] {
        assert_eq!(render::link_label(edit.doc(), &l), expected);
        let entries = edit.doc().legend_candidates(edit.sheet(), &[]);
        assert_eq!(edit.doc().entry_info(&entries[0]).0, expected);
        l.attrs.insert("vlan".into(), "200".into());
        edit.apply(&[UpdateLink { link: l.clone() }]).unwrap();
    }
    let speed = edit
        .doc()
        .presets
        .iter()
        .find(|p| p.name == "10GbE")
        .unwrap()
        .id;
    edit.apply(&[ApplyPreset {
        ids: vec![l.id],
        preset: speed,
    }])
    .unwrap();
    let changed = edit.sheet().link(l.id).unwrap();
    assert_eq!(render::link_label(edit.doc(), changed), "VLAN 200");
    assert_eq!(
        render::link_description(edit.doc(), changed),
        "10 GbE  VLAN 200"
    );
    assert!(!changed.attrs.contains_key("network"));
    assert!(edit.undo());
    l.attrs.insert("vlan".into(), String::new());
    edit.apply(&[UpdateLink { link: l }]).unwrap();
    let mut entries = edit.doc().legend_candidates(edit.sheet(), &[]);
    assert_eq!(edit.doc().entry_info(&entries[0]).0, "VLAN 未指定");
    entries[0].hide_details = true;
    assert!(!edit.doc().entry_info(&entries[0]).0.contains("100"));
}

#[test]
fn same_system_definitions_can_be_chosen_by_vlan_and_then_by_key() {
    let mut edit = Editor::new();
    fixture::register(&mut edit, "管理系");
    for vlan in [100, 200, 200] {
        let mut preset = numbered_vlan(vlan);
        preset.name = "管理系".into();
        edit.apply(&[AddPreset { preset }]).unwrap();
    }
    let titles: Vec<_> = edit
        .doc()
        .presets
        .iter()
        .filter(|p| p.name == "管理系")
        .map(|p| edit.doc().preset_title(p))
        .collect();
    assert_eq!(&titles[..2], ["管理系  VLAN 未指定", "管理系  VLAN 100",]);
    assert!(titles[2].starts_with("管理系  VLAN 200 #"));
    assert!(titles[3].starts_with("管理系  VLAN 200 #"));
    assert_ne!(titles[2], titles[3]);
}

#[test]
fn changing_a_vlan_definition_keeps_generated_titles_and_labels_in_sync() {
    let mut e = Editor::new();
    let mut definition = numbered_vlan(100);
    definition.name = "VLAN 100".into();
    let mut wire = Link::new(Endpoint::free(1, 1), Endpoint::free(32, 1));
    wire.relation = Relation::Network;
    wire.preset = Some(definition.id);
    let mut lan = Shape::new(Kind::Segment, "", rect(1, 6, 32, 3));
    lan.preset = wire.preset;
    lan.show_details = true;
    e.apply(&[
        AddPreset {
            preset: definition.clone(),
        },
        link(&wire),
        add(&lan),
    ])
    .unwrap();
    let row = e.doc().legend_candidates(e.sheet(), &[wire.id]).remove(0);
    for (number, expected) in [
        ("200", "VLAN 200"),
        ("", "VLAN 未指定"),
        ("300", "VLAN 300"),
    ] {
        definition.attrs.clear();
        if !number.is_empty() {
            definition.attrs.insert("vlan".into(), number.into());
        }
        e.apply(&[UpdatePreset {
            preset: definition.clone(),
            confirm: true,
        }])
        .unwrap();
        let current = e.doc().preset(definition.id).unwrap();
        assert_eq!(e.doc().preset_title(current), expected);
        assert_eq!(
            lan.central_label(Some(current)),
            if number.is_empty() { "" } else { expected }
        );
        assert_eq!(e.doc().entry_info(&row).0, expected);
        assert_eq!(
            render::link_label(e.doc(), &wire),
            if number.is_empty() { "" } else { expected }
        );
    }
    definition.name = "管理系".into();
    definition.attrs.insert("vlan".into(), "400".into());
    e.apply(&[UpdatePreset {
        preset: definition,
        confirm: true,
    }])
    .unwrap();
    assert_eq!(render::link_label(e.doc(), &wire), "VLAN 400");
    assert!(e.undo());
    assert_eq!(render::link_label(e.doc(), &wire), "VLAN 300");
}

#[test]
fn physical_trunk_legend_tracks_the_definition_and_keeps_local_overrides() {
    let mut e = Editor::from_document(netcad::sample::example_document()).unwrap();
    let mut speed = e
        .doc()
        .presets
        .iter()
        .find(|p| p.name == "10GbE")
        .unwrap()
        .clone();
    for (y, trunk, custom) in [(2, false, false), (6, true, false), (10, true, true)] {
        let mut l = Link::new(Endpoint::free(1, y), Endpoint::free(12, y));
        l.preset = Some(speed.id);
        l.set_trunk(trunk);
        if custom {
            l.style.stroke = Some("#777777".into());
            l.style.width = Some(2);
        }
        e.apply(&[link(&l)]).unwrap();
    }
    let mut legend = Shape::new(Kind::Legend, "凡例", rect(1, 15, 24, 10));
    legend.entries = e.doc().legend_candidates(e.sheet(), &[]);
    assert_eq!(legend.entries.len(), 3);
    e.apply(&[add(&legend)]).unwrap();
    let saved = e.snapshot();
    speed.style.stroke = Some("#EE0000".into());
    speed.style.width = Some(8);
    speed.style.dashed = Some(true);
    e.apply(&[UpdatePreset {
        preset: speed,
        confirm: true,
    }])
    .unwrap();
    let reloaded = storage::decode(&storage::encode(e.doc()).unwrap()).unwrap();
    let sheet = &reloaded.sheets[0];
    let mut entries = sheet.shape(legend.id).unwrap().entries.clone();
    for (i, (color, width, dashed)) in [
        ("#EE0000", 8, true),
        ("#EE0000", 8, false),
        ("#777777", 4, false),
    ]
    .into_iter()
    .enumerate()
    {
        let style = reloaded.entry_info(&entries[i]).1;
        assert_eq!(style.stroke.as_deref(), Some(color));
        assert_eq!((style.width, style.dashed), (Some(width), Some(dashed)));
        assert_eq!(style, sheet.links[i].display_style(&reloaded));
    }
    reloaded.append_legend(&mut entries, sheet, &[]);
    assert_eq!(entries.len(), 3);
    assert!(e.undo());
    assert_eq!(e.snapshot(), saved);
    let mut same = e
        .doc()
        .presets
        .iter()
        .find(|p| p.name == "10GbE")
        .unwrap()
        .clone();
    same.style.width = Some(4);
    e.apply(&[UpdatePreset {
        preset: same,
        confirm: true,
    }])
    .unwrap();
    assert_eq!(
        e.doc().legend_candidates(e.sheet(), &[]).len(),
        3,
        "a trunk and a plain line with the same width are distinct"
    );
}

#[test]
fn a_logical_trunk_and_its_legend_ignore_the_inactive_vlans_color() {
    let mut e = Editor::new();
    let mut p = numbered_vlan(100);
    p.style.stroke = Some("#E10203".into());
    let mut wire = Link::new(Endpoint::free(3, 5), Endpoint::free(20, 5));
    wire.relation = Relation::Network;
    wire.preset = Some(p.id);
    wire.set_trunk(true);
    e.apply(&[AddPreset { preset: p.clone() }, link(&wire)])
        .unwrap();
    let mut key = Shape::new(Kind::Legend, "凡例", rect(2, 11, 24, 10));
    key.entries = e.doc().legend_candidates(e.sheet(), &[]);
    assert_eq!(key.entries.len(), 1);
    assert_eq!(key.entries[0].preset, None);
    e.apply(&[add(&key)]).unwrap();
    let before = wire.display_style(e.doc());
    p.style.stroke = Some("#0EE630".into());
    e.apply(&[UpdatePreset {
        preset: p.clone(),
        confirm: true,
    }])
    .unwrap();
    let entry = &e.sheet().shape(key.id).unwrap().entries[0];
    assert_eq!(
        e.doc().entry_info(entry),
        ("トランク".into(), before.clone())
    );
    assert_eq!(wire.display_style(e.doc()), before);
    wire.set_trunk(false);
    e.apply(&[UpdateLink { link: wire.clone() }]).unwrap();
    assert_eq!(
        e.sheet()
            .link(wire.id)
            .unwrap()
            .display_style(e.doc())
            .stroke,
        p.style.stroke
    );
}

#[test]
fn one_network_used_by_a_lan_trunk_and_logical_wire_has_one_legend_row() {
    let mut e = Editor::new();
    let registered = fixture::register(&mut e, "管理系");
    let id = registered;
    let mut lan = Shape::new(Kind::Segment, "", rect(1, 12, 22, 3));
    lan.preset = Some(id);
    let mut wire = Link::new(Endpoint::free(1, 2), Endpoint::free(23, 2));
    wire.relation = Relation::Network;
    wire.preset = Some(id);
    wire.attrs.insert("role".into(), "保守経路".into());
    let mut trunk = Link::new(Endpoint::free(1, 7), Endpoint::free(23, 7));
    trunk.trunk = vec![id];
    e.apply(&[add(&lan), link(&trunk), link(&wire)]).unwrap();
    for selected in [vec![], vec![trunk.id, wire.id], vec![lan.id, wire.id]] {
        let rows = e.doc().legend_candidates(e.sheet(), &selected);
        assert_eq!(rows.len(), 1);
        assert_eq!(e.doc().entry_info(&rows[0]).0, "管理系  保守経路");
        assert_eq!(
            rows[0].sample,
            Some(LegendSample::Link {
                relation: Relation::Network,
                trunk: false
            })
        );
    }
    let mut existing = e.doc().legend_candidates(e.sheet(), &[lan.id]);
    existing[0].description = "機器管理用".into();
    existing[0].hide_details = true;
    e.doc().append_legend(&mut existing, e.sheet(), &[wire.id]);
    assert_eq!(existing.len(), 1);
    assert_eq!(existing[0].description, "機器管理用");
    assert!(existing[0].hide_details);
    assert_eq!(
        existing[0].sample,
        Some(LegendSample::Link {
            relation: Relation::Network,
            trunk: false
        })
    );
}

#[test]
fn legend_distinguishes_relations_even_when_one_preset_masks_their_default_styles() {
    let mut e = Editor::new();
    let registered = fixture::network("ストレージ系");
    e.apply(&[AddPreset {
        preset: registered.clone(),
    }])
    .unwrap();
    let mut p = registered;
    let mut lan = Shape::new(Kind::Segment, "", rect(1, 12, 24, 3));
    lan.preset = Some(p.id);
    e.apply(&[add(&lan)]).unwrap();
    for (y, relation, role) in [
        (2, Relation::Network, "経路"),
        (6, Relation::Storage, "利用関係"),
        (10, Relation::Physical, "配線"),
    ] {
        let mut l = Link::new(Endpoint::free(1, y), Endpoint::free(25, y));
        l.preset = Some(p.id);
        l.relation = relation;
        l.attrs.insert("role".into(), role.into());
        e.apply(&[link(&l)]).unwrap();
    }
    let mut rows = e.doc().legend_candidates(e.sheet(), &[]);
    assert_eq!(
        rows.iter()
            .map(|e| e.description.as_str())
            .collect::<Vec<_>>(),
        ["経路", "利用関係", "配線"]
    );
    rows[0].description = "編集済み".into();
    e.doc().append_legend(&mut rows, e.sheet(), &[]);
    assert_eq!(rows.len(), 3);
    p.style = Style::default();
    e.apply(&[UpdatePreset {
        preset: p,
        confirm: true,
    }])
    .unwrap();
    assert_eq!(
        e.doc().entry_info(&rows[0]).1.stroke.as_deref(),
        Some("#176CAB")
    );
    assert_eq!(
        e.doc().entry_info(&rows[1]).1.stroke.as_deref(),
        Some("#7D4598")
    );
    assert_eq!(rows[0].description, "編集済み");
    for (row, wire) in rows.iter().zip(&e.sheet().links) {
        assert_eq!(e.doc().entry_info(row).1, wire.display_style(e.doc()));
    }
}

#[test]
fn unnamed_storage_destination_keeps_the_usage_label() {
    let mut e = Editor::new();
    let mut target = dev("LUN-01", 25, 3);
    let mut wire = Link::new(
        Endpoint::free(1, 3),
        Endpoint::Anchor {
            shape: target.id,
            side: Side::Left,
            offset: 0,
        },
    );
    wire.relation = Relation::Storage;
    e.apply(&[add(&target), link(&wire)]).unwrap();
    assert_eq!(render::link_label(e.doc(), &wire), "LUN-01");
    target.name.clear();
    e.apply(&[UpdateShape { shape: target }]).unwrap();
    assert_eq!(render::link_label(e.doc(), &wire), "利用");
    wire.attrs.insert("protocol".into(), "iSCSI".into());
    assert_eq!(render::link_label(e.doc(), &wire), "iSCSI");
    wire.hide_summary = true;
    assert_eq!(render::link_label(e.doc(), &wire), "");
}

#[test]
fn tapping_an_already_labelled_wire_does_not_repeat_the_vlan_but_keeps_the_device_address() {
    let mut e = Editor::new();
    let mut trunk = Link::new(Endpoint::free(3, 3), Endpoint::free(27, 3));
    trunk.relation = Relation::Network;
    trunk.attrs = [
        ("network".into(), "管理系".into()),
        ("vlan".into(), "100".into()),
        ("start_ip".into(), ".254".into()),
    ]
    .into();
    e.apply(&[link(&trunk)]).unwrap();
    let mut branch = Link::new(
        e.sheet().link(trunk.id).unwrap().tap_at(pt(15, 3)).unwrap(),
        Endpoint::free(15, 10),
    );
    branch.relation = Relation::Network;
    branch.attrs.insert("end_ip".into(), ".12".into());
    e.apply(&[link(&branch)]).unwrap();
    let scene = render::render(e.sheet(), e.doc());
    assert!(link_text(&scene, trunk.id).contains("VLAN 100"));
    assert_eq!(link_text(&scene, branch.id), ".12");
    let mut root = e.sheet().link(trunk.id).unwrap().clone();
    root.hide_summary = true;
    e.apply(&[UpdateLink { link: root }]).unwrap();
    assert!(link_text(&render::render(e.sheet(), e.doc()), branch.id).contains("VLAN 100"));
    assert_eq!(e.doc().legend_candidates(e.sheet(), &[]).len(), 1);
}

#[test]
fn the_segment_is_a_heavier_line_with_one_caption_clear_of_all_shared_drops() {
    for vertical in [false, true] {
        let mut e = Editor::new();
        let point = |x, y| if vertical { pt(y, x) } else { pt(x, y) };
        let mut lan = Shape::new(
            Kind::Segment,
            "",
            if vertical {
                rect(10, 2, 1, 30)
            } else {
                rect(2, 10, 30, 1)
            },
        );
        lan.thin = true;
        lan.vertical = vertical;
        lan.show_details = true;
        lan.preset = Some(fixture::register(&mut e, "業務系"));
        lan.attrs = [
            ("vlan".into(), "100".into()),
            ("subnet".into(), "198.51.100.0/24".into()),
        ]
        .into();
        e.apply(&[add(&lan)]).unwrap();
        // Include crossings. Only the connected drops should get a dot.
        for (x, y) in [(4, 2), (17, 2), (10, 18), (26, 18)] {
            let mut l = Link::new(
                Endpoint::Free { at: point(x, y) },
                lan.anchor_at(point(x, 10)),
            );
            l.relation = Relation::Network;
            e.apply(&[link(&l)]).unwrap();
        }
        let mut crossing = Link::new(
            Endpoint::Free { at: point(18, 3) },
            Endpoint::Free { at: point(18, 17) },
        );
        crossing.relation = Relation::Network;
        e.apply(&[link(&crossing)]).unwrap();
        let scene = render::render(e.sheet(), e.doc());
        let item = scene.items.iter().find(|i| i.id == lan.id).unwrap();
        let bus = item.parts.iter().find(|p| p.name == "セグメント").unwrap();
        assert!(bus.style.width.unwrap() >= 4);
        let notes: Vec<_> = scene
            .items
            .iter()
            .flat_map(|i| &i.parts)
            .filter(|p| matches!(p.geom, render::Geometry::Text { .. }))
            .collect();
        assert_eq!(notes.len(), 1);
        assert!(
            matches!(&notes[0].geom, render::Geometry::Text{text,..} if text.replace('\n',"  ")=="VLAN 100  198.51.100.0/24")
        );
        let text = notes[0].frame;
        let mut dots = vec![];
        for p in scene.items.iter().flat_map(|i| &i.parts) {
            if p.name == "接続点" {
                dots.push(p.frame.mid());
            }
            if matches!(p.geom, render::Geometry::Line { .. }) {
                assert!(!p.frame.grow(1.).overlaps(text), "{:?} {:?}", p.frame, text);
            }
        }
        assert_eq!(dots.len(), 4);
        for x in [4, 17, 10, 26] {
            let a = point(x, 10);
            assert!(dots.contains(&(a.x as f32 * PITCH, a.y as f32 * PITCH)));
        }
        assert_eq!(
            e.doc()
                .legend_candidates(e.sheet(), &[lan.id, e.sheet().links[0].id])
                .len(),
            1
        );
    }
}

#[test]
fn a_manual_subnet_line_gives_new_logical_branches_its_network_but_no_endpoint_notes() {
    let mut e = Editor::new();
    let mut lan = Shape::new(Kind::Segment, "", rect(1, 10, 18, 1));
    lan.thin = true;
    lan.show_details = true;
    lan.attrs = [
        ("network".into(), "運用".into()),
        ("vlan".into(), "222".into()),
        ("subnet".into(), "203.0.113.0/24".into()),
        ("notes".into(), "限定".into()),
    ]
    .into();
    let mut branch = Link::new(Endpoint::free(8, 3), lan.anchor_at(pt(8, 10)));
    branch.relation = Relation::Network;
    branch.attrs.insert("start_ip".into(), ".12".into());
    e.apply(&[add(&lan), link(&branch)]).unwrap();
    let saved = e.sheet().link(branch.id).unwrap();
    assert_eq!(saved.attrs.get("vlan"), lan.attrs.get("vlan"));
    assert_eq!(saved.attrs["subnet"], "203.0.113.0/24");
    assert_eq!(saved.attrs["start_ip"], ".12");
    assert!(!saved.attrs.contains_key("notes"));
    assert_eq!(e.doc().legend_candidates(e.sheet(), &[]).len(), 1);
}

#[test]
fn adding_a_subnet_after_wiring_keeps_one_caption_and_one_legend_mapping() {
    let mut e = Editor::new();
    let mut lan = Shape::new(Kind::Segment, "", rect(2, 14, 25, 1));
    lan.thin = true;
    lan.show_details = true;
    lan.attrs.insert("vlan".into(), "310".into());
    let mut branch = Link::new(Endpoint::free(15, 4), lan.anchor_at(pt(15, 14)));
    branch.relation = Relation::Network;
    branch.attrs.insert("start_ip".into(), ".254".into());
    e.apply(&[add(&lan), link(&branch)]).unwrap();
    let mut saved = e.sheet().link(branch.id).unwrap().clone();
    assert_eq!(saved.attrs["vlan"], "310");
    let base = lan.display_style(e.doc());
    assert_eq!(base.stroke, saved.display_style(e.doc()).stroke);
    assert_eq!(base.width, Some(4));
    assert!(!base.dashed.unwrap_or(false));
    for (k, v) in [("subnet", "192.0.2.0/24"), ("network", "管理系")] {
        lan.attrs.insert(k.into(), v.into());
        e.apply(&[UpdateShape { shape: lan.clone() }]).unwrap();
        let scene = render::render(e.sheet(), e.doc());
        assert_eq!(link_text(&scene, lan.id), "VLAN 310  192.0.2.0/24");
        assert_eq!(link_text(&scene, branch.id), ".254");
        assert_eq!(e.sheet().link(branch.id).unwrap(), &saved);
        for selected in [&[][..], &[branch.id][..]] {
            let rows = e.doc().legend_candidates(e.sheet(), selected);
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].attrs, lan.attrs);
        }
    }
    lan.show_details = false;
    e.apply(&[UpdateShape { shape: lan.clone() }]).unwrap();
    assert_eq!(e.doc().legend_candidates(e.sheet(), &[]).len(), 1);
    assert!(link_text(&render::render(e.sheet(), e.doc()), branch.id).contains("VLAN 310"));
    lan.show_details = true;
    e.apply(&[UpdateShape { shape: lan.clone() }]).unwrap();
    saved
        .attrs
        .insert("subnet".into(), "198.51.100.0/24".into());
    e.apply(&[UpdateLink { link: saved }]).unwrap();
    assert_eq!(e.doc().legend_candidates(e.sheet(), &[]).len(), 2);
    assert!(link_text(&render::render(e.sheet(), e.doc()), branch.id).contains("VLAN 310"));
}

#[test]
fn a_shared_lan_labels_the_subnet_once_and_the_legend_keeps_the_full_mapping() {
    let mut e = Editor::new();
    let mut preset = numbered_vlan(100);
    preset.name = "業務系".into();
    preset.attrs.insert("subnet".into(), "192.0.2.0/24".into());
    let mut lan = Shape::new(Kind::Segment, "", rect(2, 16, 32, 2));
    lan.preset = Some(preset.id);
    lan.show_details = true;
    let mut wire = Link::new(Endpoint::free(16, 3), lan.anchor_at(pt(16, 16)));
    wire.relation = Relation::Network;
    wire.preset = Some(preset.id);
    wire.show_details = true;
    e.apply(&[AddPreset { preset }, add(&lan), link(&wire)])
        .unwrap();
    let scene = render::render(e.sheet(), e.doc());
    assert_eq!(link_text(&scene, lan.id), "VLAN 100  192.0.2.0/24");
    assert_eq!(link_text(&scene, wire.id), "");
    let rows = e.doc().legend_candidates(e.sheet(), &[]);
    assert_eq!(rows.len(), 1);
    assert_eq!(
        e.doc().entry_info(&rows[0]).0,
        "業務系  VLAN 100  192.0.2.0/24"
    );
    let mut direct = wire.clone();
    direct.end = Endpoint::free(30, 3);
    direct.attrs.insert("network".into(), "管理系".into());
    direct
        .attrs
        .insert("role".into(), "監視ネットワーク".into());
    assert_eq!(render::link_label(e.doc(), &direct), "VLAN 100");
    assert!(render::link_description(e.doc(), &direct).contains("192.0.2.0/24"));
    direct.attrs.insert("vlan".into(), "".into());
    assert_eq!(render::link_label(e.doc(), &direct), "192.0.2.0/24");
    direct.attrs.remove("vlan");
    direct.network_label = Some(NetworkLabel::Subnet);
    assert_eq!(render::link_label(e.doc(), &direct), "192.0.2.0/24");
    direct.network_label = Some(NetworkLabel::Both);
    assert_eq!(
        render::link_label(e.doc(), &direct),
        "VLAN 100  192.0.2.0/24"
    );
    direct.hide_summary = true;
    direct.name = "専用線".into();
    assert_eq!(render::link_label(e.doc(), &direct), "専用線");
    assert!(render::link_description(e.doc(), &direct).contains("管理系"));
    wire.network_label = Some(NetworkLabel::Vlan);
    e.apply(&[UpdateLink { link: wire.clone() }]).unwrap();
    assert_eq!(
        link_text(&render::render(e.sheet(), e.doc()), wire.id),
        "VLAN 100"
    );
    wire.network_label = None;
    wire.attrs.insert("vlan".into(), "200".into());
    e.apply(&[UpdateLink { link: wire.clone() }]).unwrap();
    assert!(link_text(&render::render(e.sheet(), e.doc()), wire.id).contains("VLAN 200"));
    assert_eq!(e.doc().legend_candidates(e.sheet(), &[]).len(), 2);
}

#[test]
fn logical_interface_and_ip_follow_each_end_and_stay_out_of_the_legend() {
    let mut e = Editor::new();
    let top = Shape::new(Kind::Device, "GW-01", rect(7, 4, 14, 4));
    let bottom = Shape::new(Kind::Device, "L3 SW-01", rect(7, 11, 14, 4));
    let mut l = Link::new(top.anchor_at(pt(14, 8)), bottom.anchor_at(pt(14, 11)));
    l.relation = Relation::Network;
    l.show_details = true;
    l.attrs = [
        ("network".into(), "業務系".into()),
        ("vlan".into(), "100".into()),
        ("subnet".into(), "192.0.2.0/24".into()),
        ("start_interface".into(), "ge-0/0/0.100".into()),
        ("start_ip".into(), ".1".into()),
        ("end_interface".into(), "Vlan100".into()),
        ("end_ip".into(), ".254".into()),
    ]
    .into();
    e.apply(&[add(&top), add(&bottom), link(&l)]).unwrap();
    let get_texts = |e: &Editor| {
        let scene = render::render(e.sheet(), e.doc());
        let item = scene.items.iter().find(|i| i.id == l.id).unwrap();
        assert!(!item.parts.iter().any(|p| p.name == "引き出し線"));
        item.parts
            .iter()
            .filter_map(|p| match &p.geom {
                render::Geometry::Text { text, .. } => Some((text.clone(), p.frame)),
                _ => None,
            })
            .collect::<std::collections::HashMap<_, _>>()
    };
    let texts = get_texts(&e);
    assert_eq!(texts.len(), 3, "{texts:?}");
    let a = texts["ge-0/0/0.100  .1"];
    let b = texts["Vlan100  .254"];
    let vlan = texts["VLAN 100"];
    assert!(
        a.y > 8. * PITCH && a.bottom() < vlan.y && vlan.bottom() < b.y && b.bottom() < 11. * PITCH
    );
    for frame in [a, b] {
        assert!(frame.x > 14. * PITCH || frame.right() < 14. * PITCH);
    }
    let rows = e.doc().legend_candidates(e.sheet(), &[]);
    assert_eq!(rows.len(), 1);
    assert_eq!(
        e.doc().entry_info(&rows[0]).0,
        "業務系  VLAN 100  192.0.2.0/24"
    );
    let before = e.snapshot();
    let mut flipped = e.sheet().link(l.id).unwrap().clone();
    std::mem::swap(&mut flipped.start, &mut flipped.end);
    flipped.route.points.reverse();
    e.apply(&[UpdateLink { link: flipped }]).unwrap();
    let after = e.sheet().link(l.id).unwrap();
    assert_eq!(after.attrs["start_ip"], ".254");
    assert_eq!(after.attrs["end_interface"], "ge-0/0/0.100");
    let reversed = get_texts(&e);
    assert_eq!(reversed["Vlan100  .254"].mid(), b.mid());
    assert_eq!(reversed["ge-0/0/0.100  .1"].mid(), a.mid());
    assert_eq!(
        storage::decode(&storage::encode(e.doc()).unwrap()).unwrap(),
        *e.doc()
    );
    assert!(e.undo());
    assert_eq!(e.snapshot(), before);
}

#[test]
fn short_horizontal_links_keep_crowded_interface_labels_at_the_right_end_of_their_leader() {
    let mut e = Editor::new();
    let a = Shape::new(Kind::Device, "A", rect(3, 6, 8, 4));
    let b = Shape::new(Kind::Device, "B", rect(12, 6, 8, 4));
    let mut l = Link::new(a.anchor_at(pt(11, 8)), b.anchor_at(pt(12, 8)));
    l.relation = Relation::Network;
    l.hide_summary = true;
    l.attrs = [
        ("vlan".into(), "100".into()),
        ("start_ip".into(), "192.0.2.1".into()),
        ("end_ip".into(), "192.0.2.254".into()),
    ]
    .into();
    e.apply(&[add(&a), add(&b), link(&l)]).unwrap();
    let scene = render::render(e.sheet(), e.doc());
    let item = scene.items.iter().find(|i| i.id == l.id).unwrap();
    let mut notes = vec![];
    for p in &item.parts {
        if let render::Geometry::Text { text, .. } = &p.geom {
            assert_eq!(p.name, "論理インターフェース", "{text}");
            assert!(![&a, &b].iter().any(|s| p.frame.overlaps(s.bounds.into())));
            let at = item
                .parts
                .iter()
                .find_map(|q| match q.geom {
                    render::Geometry::Line { a, b, .. }
                        if q.name == "引き出し線" && b == p.frame.mid() =>
                    {
                        Some(a)
                    }
                    _ => None,
                })
                .unwrap();
            assert_eq!(at.1, 8. * PITCH);
            assert_eq!(at.0 < 11.5 * PITCH, text == "192.0.2.1");
            notes.push((text.as_str(), p.frame));
        }
    }
    assert_eq!(
        notes.iter().map(|n| n.0).collect::<Vec<_>>(),
        ["192.0.2.1", "192.0.2.254"]
    );
    assert!(!notes[0].1.overlaps(notes[1].1));
}

#[test]
fn vertical_network_legend_aligns_system_vlan_and_address_columns_and_keeps_descriptions() {
    let mut e = Editor::new();
    for (name, vlan, cidr, y) in [
        ("業務系", "100", "198.51.100.0/24", 1),
        ("拠点間バックアップ", "200", "2001:db8:100::/64", 6),
    ] {
        let mut wire = Link::new(Endpoint::free(1, y), Endpoint::free(28, y));
        wire.relation = Relation::Network;
        wire.attrs = [
            ("network".into(), name.into()),
            ("vlan".into(), vlan.into()),
            ("subnet".into(), cidr.into()),
        ]
        .into();
        e.apply(&[link(&wire)]).unwrap();
    }
    let mut legend = Shape::new(Kind::Legend, "凡例", rect(1, 10, 1, 1));
    legend.entries = e.doc().legend_candidates(e.sheet(), &[]);
    e.apply(&[add(&legend)]).unwrap();
    let legend = e.sheet().shape(legend.id).unwrap();
    let item = render::legend_item(e.doc(), legend);
    let labels = item
        .parts
        .iter()
        .filter_map(|p| match &p.geom {
            render::Geometry::Text { text, .. } => Some((text.as_str(), p.frame)),
            _ => None,
        })
        .collect::<std::collections::HashMap<_, _>>();
    let outer = render::Frame::from(legend.bounds);
    for group in [
        ["用途", "業務系", "拠点間バックアップ"],
        ["VLAN ID", "100", "200"],
        ["IPセグメント", "198.51.100.0/24", "2001:db8:100::/64"],
    ] {
        let mut prior = outer.y;
        for label in group {
            let r = labels[label];
            assert_eq!(r.x, labels[group[0]].x);
            assert!(r.y >= prior && r.bottom() <= outer.bottom() && r.right() <= outer.right());
            assert!(r.w >= text_width(label, 13));
            prior = r.bottom();
        }
    }
    let mut rows = legend.entries.clone();
    rows[1].description = "利用者の追記".into();
    for horizontal in [false, true] {
        let s = e.doc().with_legend_items(legend, rows.clone(), horizontal);
        assert!(render::legend_item(e.doc(), &s).parts.iter().any(
            |p| matches!(&p.geom,render::Geometry::Text{text,..} if text.contains("利用者の追記"))
        ));
    }
}

#[test]
fn cross_sheet_cut_warns_about_both_detached_ends_and_unselected_relations() {
    let mut e = Editor::new();
    let source = e.sheet().id;
    let a = Shape::new(Kind::Device, "APP", rect(3, 3, 12, 4));
    let b = Shape::new(Kind::Device, "NAS", rect(3, 17, 12, 4));
    e.apply(&[add(&a), add(&b)]).unwrap();
    for (n, relation) in [
        Relation::Physical,
        Relation::Network,
        Relation::Storage,
        Relation::Physical,
    ]
    .into_iter()
    .enumerate()
    {
        let x = 5 + 2 * n as i32;
        let mut l = Link::new(a.anchor_at(pt(x, 7)), b.anchor_at(pt(x, 17)));
        l.relation = relation;
        e.apply(&[link(&l)]).unwrap();
    }
    let selected = e.sheet().links[0].id;
    e.apply(&[AddSheet {
        name: "別紙".into(),
    }])
    .unwrap();
    let before = e.snapshot();
    let cut = |confirm| Cut {
        source,
        selection: Selection::objects(vec![a.id, selected]),
        to: pt(5, 5),
        confirm,
    };
    let err = e.apply(&[cut(false)]).unwrap_err();
    assert_eq!(err.code, "confirmation_required");
    assert_eq!(before, e.snapshot());
    let message = err.message;
    assert!(
        message.contains("端点を 1 個")
            && message.contains("論理接続・利用関係 2 件")
            && message.contains("未接続になる端点は 1 個"),
        "{message}"
    );
    e.apply(&[cut(true)]).unwrap();
    let remaining = &e.doc().sheets[0].links;
    assert_eq!(remaining.len(), 1);
    assert!(matches!(remaining[0].start, Endpoint::Free { .. }));
    assert_eq!(e.sheet().links.len(), 1);
    assert!(matches!(e.sheet().links[0].end, Endpoint::Free { .. }));
    assert!(e.undo());
    assert_eq!(before, e.snapshot());
}

#[test]
fn cross_sheet_cut_updates_the_remaining_automatic_bundle_before_its_next_move() {
    for kind in [Kind::Lag, Kind::Team] {
        let mut e = Editor::new();
        let source = e.sheet().id;
        let lines = [6, 28, 30].map(|x| Link::new(Endpoint::free(x, 2), Endpoint::free(x, 20)));
        let mark = Shape::automatic_bundle(kind, "LAG 8", lines.iter().map(|l| l.id).collect());
        e.apply(&[
            link(&lines[0]),
            link(&lines[1]),
            link(&lines[2]),
            add(&mark),
            AddSheet {
                name: "別紙".into(),
            },
        ])
        .unwrap();
        let before = e.snapshot();
        e.apply(&[
            Cut {
                source,
                selection: Selection::objects(vec![lines[0].id]),
                to: pt(5, 5),
                confirm: false,
            },
            SelectSheet { id: source },
        ])
        .unwrap();
        let frame = marks(&e, mark.id).1[0];
        let visible = pt(
            (frame.x / PITCH).round() as i32,
            (frame.y / PITCH).round() as i32,
        );
        assert_eq!(visible, pt(27, 10));
        e.apply(&[Move {
            ids: vec![mark.id],
            delta: pt(1, 0),
        }])
        .unwrap();
        assert_eq!(
            e.sheet().shape(mark.id).unwrap().bounds.origin(),
            pt(28, 10)
        );
        assert!(e.undo() && e.undo());
        assert_eq!(e.snapshot(), before);
    }
}

#[test]
fn sheet_edge_intersections_remain_copyable_without_extending_the_cell_range() {
    for (a, b) in [
        (pt(COLS - 14, 3), pt(COLS, 3)),
        (pt(6, ROWS - 14), pt(6, ROWS)),
        (pt(COLS, ROWS - 7), pt(COLS, ROWS)),
    ] {
        let mut e = Editor::new();
        let l = Link::new(Endpoint::Free { at: a }, Endpoint::Free { at: b });
        e.apply(&[link(&l)]).unwrap();
        let selection = Selection::objects(vec![l.id]);
        let data = e.sheet().copy(&selection).unwrap();
        assert!(data.area.valid() && data.area.covers(a) && data.area.covers(b));
        let dst = pt(2, 2);
        e.apply(&[Paste {
            data: Box::new(data),
            to: dst,
        }])
        .unwrap();
        let copy = &e.sheet().links[1];
        let start = copy.route.points[0];
        assert_eq!(copy.route.points.last().unwrap().delta(start), b.delta(a));
        assert!(e.undo());
        let before = e.snapshot();
        assert!(
            e.apply(&[Copy {
                selection,
                to: pt(COLS - 1, ROWS - 1)
            }])
            .is_err()
        );
        assert_eq!(before, e.snapshot());
    }
}

#[test]
fn a_blank_document_has_no_network_presets_and_examples_define_only_their_own() {
    let e = Editor::new();
    assert!(e.doc().presets.is_empty());
    assert!(Document::default().presets.is_empty());
    let example = netcad::sample::example().unwrap();
    let legacy = example
        .presets
        .iter()
        .filter(|p| p.category == Category::Physical)
        .collect::<Vec<_>>();
    assert_eq!(legacy.len(), 20);
    assert!(
        legacy
            .iter()
            .any(|p| p.name == "10G SR" && p.attribute("standard") == Some("10GBASE-SR"))
    );
    assert_eq!(
        storage::decode(&storage::encode(&example).unwrap()).unwrap(),
        example
    );
    let mut vlans = example
        .presets
        .iter()
        .filter(|p| p.category == Category::Network)
        .map(|p| (p.name.as_str(), p.attribute("vlan")))
        .collect::<Vec<_>>();
    vlans.sort();
    assert_eq!(vlans, [("業務系", Some("10")), ("管理系", Some("20"))]);
}

#[test]
fn a_wire_only_shows_the_active_layer_in_the_diagram_and_legend() {
    let mut e = Editor::new();
    let mut net = numbered_vlan(210);
    net.name = "検証".into();
    net.attrs.insert("subnet".into(), "192.0.2.0/24".into());
    let mut line = Link::new(Endpoint::free(1, 1), Endpoint::free(15, 1));
    line.preset = Some(net.id);
    line.attrs = [
        ("speed".into(), "25GbE".into()),
        ("medium".into(), "DAC".into()),
        ("standard".into(), "25GBASE-CR".into()),
    ]
    .into();
    e.apply(&[AddPreset { preset: net }, link(&line)]).unwrap();
    for (relation, label, legend) in [
        (Relation::Physical, "25 GbE  DAC", "25GbE  DAC  25GBASE-CR"),
        (Relation::Storage, "利用", "ストレージ利用"),
        (
            Relation::Network,
            "VLAN 210",
            "検証  VLAN 210  192.0.2.0/24",
        ),
        (Relation::Physical, "25 GbE  DAC", "25GbE  DAC  25GBASE-CR"),
    ] {
        line.relation = relation;
        e.apply(&[UpdateLink { link: line.clone() }]).unwrap();
        let current = e.sheet().link(line.id).unwrap();
        assert_eq!(render::link_label(e.doc(), current), label);
        let items = e.doc().legend_candidates(e.sheet(), &[]);
        assert_eq!(items.len(), 1);
        let (desc, style) = e.doc().entry_info(&items[0]);
        assert_eq!(desc, legend);
        assert_eq!(style, current.display_style(e.doc()));
        let inventory = render::link_description(e.doc(), current);
        assert!(
            inventory.contains("25 GbE") && inventory.contains("VLAN 210"),
            "{inventory}"
        );
        assert_eq!(current.preset, line.preset);
        assert_eq!(current.attrs, line.attrs);
    }
}

#[test]
fn storage_usage_hides_trunk_and_speed_but_keeps_them_for_switching_back() {
    let mut e = Editor::from_document(netcad::sample::example_document()).unwrap();
    let vlan = numbered_vlan(317);
    let mut wire = Link::new(Endpoint::free(3, 9), Endpoint::free(30, 9));
    wire.relation = Relation::Physical;
    wire.preset = Some(
        e.doc()
            .presets
            .iter()
            .find(|p| p.name == "10G DAC")
            .unwrap()
            .id,
    );
    wire.trunk = vec![vlan.id];
    wire.show_trunk_vlans = true;
    wire.attrs.insert("subnet".into(), "192.0.2.0/24".into());
    e.apply(&[AddPreset { preset: vlan }, link(&wire)]).unwrap();
    let old = render::link_label(e.doc(), &wire);
    assert!(old.contains("DAC") && old.contains("317"));
    let mut usage = wire.clone();
    usage.relation = Relation::Storage;
    usage.attrs.insert("protocol".into(), "NFS".into());
    usage.attrs.insert("path".into(), "/data".into());
    usage.show_details = true;
    e.apply(&[UpdateLink { link: usage }]).unwrap();
    let saved = storage::decode(&storage::encode(e.doc()).unwrap()).unwrap();
    let sheet = &saved.sheets[0];
    let usage = sheet.link(wire.id).unwrap();
    assert_eq!(render::link_label(&saved, usage), "NFS  /data");
    let scene = render::render(sheet, &saved);
    assert!(
        scene
            .items
            .iter()
            .find(|i| i.id == wire.id)
            .unwrap()
            .description
            .is_none()
    );
    assert_eq!(
        usage.display_style(&saved),
        Relation::Storage.line_style(Style::default())
    );
    let entries = saved.legend_candidates(sheet, &[]);
    assert_eq!(entries.len(), 1);
    assert_eq!(
        saved.entry_info(&entries[0]),
        ("ストレージ利用".into(), usage.display_style(&saved))
    );
    assert_eq!(usage.preset, wire.preset);
    assert_eq!(usage.trunk, wire.trunk);
    assert!(usage.show_trunk_vlans);
    let mut back = usage.clone();
    back.relation = Relation::Physical;
    assert_eq!(render::link_label(&saved, &back), old);
}

#[test]
fn storage_legend_distinguishes_roles_without_duplicating_edited_descriptions() {
    let mut e = Editor::new();
    for (y, role) in [(4, "マウント"), (8, "LUN の割当")] {
        let mut wire = Link::new(Endpoint::free(1, y), Endpoint::free(21, y));
        wire.relation = Relation::Storage;
        wire.attrs.insert("role".into(), role.into());
        e.apply(&[link(&wire)]).unwrap();
    }
    let mut rows = e.doc().legend_candidates(e.sheet(), &[]);
    assert_eq!(rows.len(), 2);
    rows[0].description = "編集済み".into();
    e.doc().append_legend(&mut rows, e.sheet(), &[]);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].description, "編集済み");
    assert_eq!(rows[1].description, "LUN の割当");
}

#[test]
fn a_trunk_is_visible_in_both_layers_without_revealing_inactive_fields() {
    let mut e = Editor::new();
    let p = numbered_vlan(320);
    let mut wire = Link::new(Endpoint::free(2, 3), Endpoint::free(31, 3));
    wire.trunk = vec![p.id];
    wire.attrs = [
        ("speed".into(), "25GbE".into()),
        ("medium".into(), "DAC".into()),
        ("vlan".into(), "310".into()),
        ("subnet".into(), "192.0.2.0/24".into()),
    ]
    .into();
    e.apply(&[AddPreset { preset: p }, link(&wire)]).unwrap();
    for (kind, expected) in [
        (Relation::Physical, "25 GbE  DAC  トランク"),
        (Relation::Network, "トランク"),
    ] {
        wire.relation = kind;
        e.apply(&[UpdateLink { link: wire.clone() }]).unwrap();
        let current = e.sheet().link(wire.id).unwrap();
        assert_eq!(render::link_label(e.doc(), current), expected);
        assert_eq!(current.attrs, wire.attrs);
        let items = e.doc().legend_candidates(e.sheet(), &[wire.id]);
        assert_eq!(items.len(), 1 + usize::from(kind == Relation::Physical));
        if kind == Relation::Physical {
            assert!(e.doc().entry_info(&items[0]).0.contains("DAC"));
        }
        let entry = items.last().unwrap();
        assert_eq!(entry.preset, Some(wire.trunk[0]));
        assert!(e.doc().entry_info(entry).0.contains("VLAN 320"));
    }
}

#[test]
fn the_same_network_uses_the_same_legend_symbol_before_and_after_registration() {
    let mut e = Editor::new();
    let mut wire = Link::new(Endpoint::free(2, 3), Endpoint::free(31, 3));
    let p = numbered_vlan(310);
    wire.relation = Relation::Network;
    wire.attrs = p.attrs.clone();
    wire.attrs.insert("network".into(), p.name.clone());
    e.apply(&[link(&wire)]).unwrap();
    let swatch = |e: &Editor| {
        let items = e.doc().legend_candidates(e.sheet(), &[wire.id]);
        assert_eq!(items.len(), 1);
        render::legend_sample(e.doc(), &items[0], render::frame(0., 0., 46., 12.))
    };
    let before = swatch(&e);
    wire.preset = Some(p.id);
    wire.attrs.clear();
    e.apply(&[AddPreset { preset: p }, UpdateLink { link: wire.clone() }])
        .unwrap();
    let after = swatch(&e);
    assert_eq!(before.len(), after.len());
    for (a, b) in before.iter().zip(&after) {
        assert_eq!(
            std::mem::discriminant(&a.geom),
            std::mem::discriminant(&b.geom)
        );
        assert_eq!(a.style, b.style);
    }
}

#[test]
fn parallel_move_slides_anchors_along_faces_with_taps_and_undo() {
    for mode in [PathMode::Orthogonal, PathMode::Straight] {
        let mut e = Editor::new();
        let a = Shape::new(Kind::Device, "A", rect(2, 2, 14, 4));
        let b = Shape::new(Kind::Device, "B", rect(6, 15, 14, 4));
        let mut wire = Link::new(a.anchor_at(pt(9, 6)), b.anchor_at(pt(9, 15)));
        wire.mode = mode;
        let id = wire.id;
        e.apply(&[add(&a), add(&b), link(&wire)]).unwrap();
        let tap = e.sheet().link(id).unwrap().tap_at(pt(9, 10)).unwrap();
        let branch = Link::new(tap, Endpoint::free(25, 10));
        e.apply(&[link(&branch)]).unwrap();
        let before = e.snapshot();
        let shift = Move {
            ids: vec![id],
            delta: pt(2, 0),
        };
        e.apply(&[shift]).unwrap();
        let moved = e.sheet().link(id).unwrap();
        assert_eq!(moved.start, a.anchor_at(pt(11, 6)));
        assert_eq!(moved.end, b.anchor_at(pt(11, 15)));
        assert_eq!(moved.route.points, [pt(11, 6), pt(11, 15)]);
        assert_eq!(moved.mode, mode);
        assert!(moved.route.via.is_empty() && !moved.route.unresolved);
        assert_eq!(
            e.sheet().link(branch.id).unwrap().route.points[0],
            pt(11, 10)
        );
        assert!(e.undo());
        assert_eq!(e.snapshot(), before);
    }
}

#[test]
fn parallel_move_offsets_the_middle_but_never_reassigns_numbered_ports() {
    let mut e = Editor::new();
    let a = dev("A", 5, 2);
    let b = dev("B", 5, 24);
    e.apply(&[
        add(&a),
        add(&b),
        row(a.id, Side::Bottom, 4),
        row(b.id, Side::Top, 4),
    ])
    .unwrap();
    let wire = Link::new(
        port(e.sheet().shape(a.id).unwrap(), 1),
        port(e.sheet().shape(b.id).unwrap(), 1),
    );
    e.apply(&[link(&wire)]).unwrap();
    let points = e.sheet().link(wire.id).unwrap().route.points.clone();
    assert_eq!(points.len(), 2);
    let x = points[0].x;
    for dx in [1, 1, -1, -1] {
        let i = e
            .sheet()
            .link(wire.id)
            .unwrap()
            .route
            .points
            .iter()
            .map(|p| p.x)
            .max()
            .unwrap()
            - x;
        e.apply(&[Move {
            ids: vec![wire.id],
            delta: pt(dx, 0),
        }])
        .unwrap();
        let moved = e.sheet().link(wire.id).unwrap();
        assert_eq!(moved.start, wire.start);
        assert_eq!(moved.end, wire.end);
        assert!(!moved.route.unresolved);
        assert_eq!(
            moved.route.points.iter().map(|p| p.x).max(),
            Some(x + i + dx)
        );
    }
    let moved = e.sheet().link(wire.id).unwrap();
    assert_eq!(moved.route.points, points);
    assert!(moved.route.via.is_empty());
}

#[test]
fn logical_palette_pattern_does_not_block_shared_lan_inheritance() {
    let mut e = Editor::new();
    let mut segment = Shape::new(Kind::Segment, "", rect(2, 2, 14, 1));
    segment.thin = true;
    segment.attrs.insert("vlan".into(), "220".into());
    segment.style.stroke = Some("#174673".into());
    segment.style.dashed = Some(true);
    let mut branch = Link::new(segment.anchor_at(pt(7, 2)), Endpoint::free(7, 15));
    branch.relation = Relation::Network;
    branch.style.dashed = Some(false);
    e.apply(&[add(&segment), link(&branch)]).unwrap();
    let placed = e.sheet().link(branch.id).unwrap();
    assert_eq!(placed.attrs["vlan"], "220");
    assert_eq!(placed.style.stroke, segment.style.stroke);
    assert_eq!(placed.style.dashed, Some(false));
}

#[test]
fn trunk_frame_never_implies_vlans_or_changes_existing_line_captions() {
    for vertical in [true, false] {
        let mut e = Editor::new();
        let mut commands = vec![];
        for n in 0..10 {
            let at = 4 + n * 3;
            let mut link = if vertical {
                Link::new(Endpoint::free(at, 1), Endpoint::free(at, 30))
            } else {
                Link::new(Endpoint::free(1, at), Endpoint::free(30, at))
            };
            link.relation = Relation::Network;
            link.attrs.insert("vlan".into(), format!("{}", n + 100));
            link.hide_summary = n % 2 == 0;
            commands.push(AddLink { link });
        }
        e.apply(&commands).unwrap();
        let original = e.sheet().links.clone();
        let before = e.doc().legend_candidates(e.sheet(), &[]);
        let frame = Shape::new(
            Kind::Trunk,
            "TRK-01",
            if vertical {
                rect(3, 12, 29, 2)
            } else {
                rect(12, 3, 2, 29)
            },
        );
        let id = frame.id;
        e.apply(&[add(&frame)]).unwrap();
        assert_eq!(e.sheet().links, original);
        assert_eq!(e.doc().legend_candidates(e.sheet(), &[]), before);
        assert!(e.doc().legend_candidates(e.sheet(), &[id]).is_empty());
        let scene = render::render(e.sheet(), e.doc());
        let item = scene.items.iter().find(|it| it.id == id).unwrap();
        assert_eq!(
            item.parts.iter().filter(|p| p.name == "トランク名").count(),
            1
        );
        let outline = item.parts.iter().find(|p| p.name == "トランク枠").unwrap();
        assert_eq!(outline.style.fill.as_deref(), Some("none"));
        assert_eq!(outline.style.dashed, Some(true));
        for l in &original {
            let it = scene.items.iter().find(|it| it.id == l.id).unwrap();
            assert_eq!(
                it.parts.iter().any(|p| p.name == "配線ラベル"),
                !l.hide_summary
            );
        }
    }
}

#[test]
fn trunk_caption_avoids_equipment_in_a_crowded_corner() {
    let mut e = Editor::new();
    let frame = Shape::new(Kind::Trunk, "TRK-01", rect(0, 0, 6, 2));
    let right = Shape::new(Kind::Device, "SW", rect(6, 0, 12, 2));
    let below = Shape::new(Kind::Device, "FW", rect(0, 2, 6, 4));
    e.apply(&[add(&right), add(&below), add(&frame)]).unwrap();
    let scene = render::render(e.sheet(), e.doc());
    let item = scene.items.iter().find(|it| it.id == frame.id).unwrap();
    let caption = item
        .parts
        .iter()
        .find(|p| p.name == "トランク名")
        .unwrap()
        .frame;
    assert!(caption.x >= 0. && caption.y >= 0.);
    for s in [&right, &below, &frame] {
        let r = render::Frame::from(s.bounds);
        assert!(
            caption.x >= r.right()
                || caption.y >= r.bottom()
                || r.x >= caption.right()
                || r.y >= caption.bottom()
        );
    }
}

#[test]
fn trunk_frame_refuses_members_and_preserves_the_wire() {
    let mut e = Editor::new();
    let mut link = Link::new(Endpoint::free(6, 3), Endpoint::free(6, 15));
    link.relation = Relation::Network;
    let id = link.id;
    e.apply(&[AddLink { link }]).unwrap();
    let before = e.snapshot();
    let mut frame = Shape::new(Kind::Trunk, "トランク", rect(5, 6, 4, 2));
    frame.members.push(id);
    assert!(e.apply(&[add(&frame)]).is_err());
    assert_eq!(e.snapshot(), before);
    frame.members.clear();
    e.apply(&[
        add(&frame),
        Move {
            ids: vec![frame.id],
            delta: pt(2, 1),
        },
    ])
    .unwrap();
    assert_eq!(e.sheet().links, before.sheets[0].links);
}

#[test]
fn pasted_network_lines_follow_the_target_sheet_without_forgetting_their_own_label() {
    let mut e = Editor::new();
    let mut wire = Link::new(Endpoint::free(2, 4), Endpoint::free(27, 4));
    wire.relation = Relation::Network;
    wire.attrs.insert("vlan".into(), "300".into());
    wire.network_label = Some(NetworkLabel::Vlan);
    let first = e.sheet().id;
    e.apply(&[link(&wire), SetLinkLabels { visible: false }])
        .unwrap();
    let fragment = e.sheet().copy(&Selection::objects(vec![wire.id])).unwrap();
    e.apply(&[
        AddSheet {
            name: "明細".into(),
        },
        Paste {
            data: Box::new(fragment),
            to: pt(1, 6),
        },
    ])
    .unwrap();
    let copy = e.sheet().links[0].id;
    assert_eq!(
        link_text(&render::render(e.sheet(), e.doc()), copy),
        "VLAN 300"
    );
    let back = e.sheet().copy(&Selection::objects(vec![copy])).unwrap();
    e.apply(&[
        SelectSheet { id: first },
        Paste {
            data: Box::new(back),
            to: pt(1, 10),
        },
    ])
    .unwrap();
    let hidden = render::render(e.sheet(), e.doc());
    assert_eq!(e.sheet().links.len(), 2);
    for l in &e.sheet().links {
        assert!(link_text(&hidden, l.id).is_empty());
        assert_eq!(l.network_label, Some(NetworkLabel::Vlan));
    }
    e.apply(&[SetLinkLabels { visible: true }]).unwrap();
    let restored = render::render(e.sheet(), e.doc());
    for l in &e.sheet().links {
        assert_eq!(link_text(&restored, l.id), "VLAN 300");
    }
}

#[test]
fn explicit_trunk_permissions_are_printed_once_with_physical_notes() {
    let mut e = Editor::new();
    let mut l = Link::new(Endpoint::free(9, 2), Endpoint::free(9, 9));
    let p = numbered_vlan(200);
    l.trunk = vec![p.id];
    l.show_trunk_vlans = true;
    l.show_details = true;
    l.attrs.insert("speed".into(), "10GbE".into());
    l.attrs.insert("notes".into(), "予備".into());
    e.apply(&[AddPreset { preset: p }, link(&l)]).unwrap();
    let scene = render::render(e.sheet(), e.doc());
    let caption = link_text(&scene, l.id);
    assert!(caption.contains("予備") && caption.contains("10 GbE"));
    assert_eq!(caption.matches("VLAN 200").count(), 1, "{caption}");
    let inventory = render::link_description(e.doc(), &l);
    let legend = e.doc().legend_candidates(e.sheet(), &[]);
    e.apply(&[SetLinkLabels { visible: false }]).unwrap();
    let hidden = link_text(&render::render(e.sheet(), e.doc()), l.id);
    assert!(
        hidden.contains("予備") && hidden.contains("トランク"),
        "{hidden}"
    );
    assert!(
        !hidden.contains("GbE") && !hidden.contains("200"),
        "{hidden}"
    );
    assert_eq!(render::link_description(e.doc(), &l), inventory);
    assert_eq!(e.doc().legend_candidates(e.sheet(), &[]), legend);
    assert!(e.undo());
    assert_eq!(
        link_text(&render::render(e.sheet(), e.doc()), l.id),
        caption
    );
}

#[test]
fn port_input_converts_only_full_width_digits_and_preserves_leading_zeroes() {
    assert_eq!(
        port_series("２５GE", "１/０/００９", 3).unwrap(),
        ["25GE1/0/009", "25GE1/0/010", "25GE1/0/011"]
    );
    assert_eq!(port_series("日本語", "Ａ０１", 1).unwrap(), ["日本語Ａ01"]);
    assert!(port_series("GE", "１８４４６７４４０７３７０９５５１６１５", 2).is_err());
}

#[test]
fn trunk_frame_is_a_standalone_shape_at_any_gap_and_never_tracks_a_wire() {
    let mut e = Editor::new();
    let mut ids = vec![];
    for (x, vlan) in [(5, 100), (10, 200), (17, 300)] {
        let mut link = Link::new(Endpoint::free(x, 4), Endpoint::free(x, 15));
        link.relation = Relation::Network;
        link.attrs.insert("vlan".into(), vlan.to_string());
        ids.push(link.id);
        e.apply(&[AddLink { link }]).unwrap();
    }
    let original = e.snapshot();
    let frame = Shape::new(Kind::Trunk, "トランク", rect(4, 8, 7, 2));
    let id = frame.id;
    e.apply(&[add(&frame)]).unwrap();
    assert_eq!(e.sheet().links, original.sheets[0].links);
    let standalone = e.sheet().copy(&Selection::objects(vec![id])).unwrap();
    assert_eq!(standalone.content.shapes.len(), 1);
    assert!(standalone.content.links.is_empty());
    assert!(
        e.sheet()
            .copy(&Selection::objects(ids.clone()))
            .unwrap()
            .content
            .shapes
            .is_empty()
    );
    let saved = e.snapshot();
    e.apply(&[
        Move {
            ids: vec![id],
            delta: pt(2, 1),
        },
        Resize {
            id,
            bounds: rect(6, 9, 15, 1),
        },
    ])
    .unwrap();
    assert_eq!(e.sheet().shape(id).unwrap().bounds, rect(6, 9, 15, 1));
    assert_eq!(e.sheet().links, original.sheets[0].links);
    assert!(e.undo());
    assert_eq!(e.snapshot(), saved);
    e.apply(&[Move {
        ids: vec![ids[0]],
        delta: pt(1, 0),
    }])
    .unwrap();
    e.apply(&[Delete {
        ids: ids.clone(),
        confirm: true,
    }])
    .unwrap();
    assert_eq!(e.sheet().shape(id).unwrap().bounds, frame.bounds);
    assert!(e.sheet().links.is_empty());
    for _ in 0..2 {
        assert!(e.undo());
    }
    e.apply(&[Delete {
        ids: vec![id],
        confirm: false,
    }])
    .unwrap();
    assert_eq!(e.sheet(), &original.sheets[0]);
    assert!(e.undo());
    assert_eq!(e.snapshot(), saved);
    assert_eq!(
        storage::decode(&storage::encode(&saved).unwrap()).unwrap(),
        *saved
    );
}

#[test]
fn physical_values_and_legend_survive_cable_edits_assignment_and_reload() {
    let mut e = Editor::new();
    let combined = Preset {
        id: Id::new_v4(),
        category: Category::Physical,
        name: "10GbE / MMF".into(),
        attrs: [
            ("speed".into(), "10GbE".into()),
            ("medium".into(), "MMF".into()),
        ]
        .into(),
        ..Default::default()
    };
    let second = Preset {
        id: Id::new_v4(),
        category: Category::Physical,
        name: "25GBASE-SR".into(),
        attrs: [("speed".into(), "25GBASE-SR".into())].into(),
        ..Default::default()
    };
    let mut ids = vec![];
    let mut commands = vec![
        AddPreset {
            preset: combined.clone(),
        },
        AddPreset {
            preset: second.clone(),
        },
    ];
    for (y, number) in [(2, "A-03"), (6, "A-05")] {
        let mut l = Link::new(Endpoint::free(2, y), Endpoint::free(25, y));
        l.attrs.insert("cable_number".into(), number.into());
        l.attrs.insert("notes".into(), format!("個別 {number}"));
        ids.push(l.id);
        commands.push(link(&l));
    }
    let mut cable = Breakout::new(pt(30, 20), Side::Right, 4, "", "25GbE").unwrap();
    cable.attrs.remove("speed");
    cable.attrs.insert("cable_number".into(), "B-04".into());
    cable.attrs.insert("notes".into(), "識別用".into());
    let cable_id = cable.id;
    ids.push(cable_id);
    commands.push(AddBreakout { cable });
    e.apply(&commands).unwrap();
    let original = e.snapshot();
    let assign = |preset| AssignDefinition {
        ids: ids.clone(),
        preset,
        confirm: false,
    };
    e.apply(&[assign(Some(combined.id))]).unwrap();
    let legend = e.doc().legend_candidates(e.sheet(), &ids[..2]);
    assert_eq!(legend.len(), 1);
    assert!(legend[0].attrs.is_empty());
    assert_eq!(e.doc().entry_info(&legend[0]).0, "10GbE / MMF");
    let summary = combined.summary();
    for key in ["10GbE", "MMF"] {
        assert_eq!(summary.matches(key).count(), 1);
    }
    let mut shape = Shape::new(Kind::Legend, "凡例", rect(4, 12, 18, 8));
    shape.entries = legend;
    e.apply(&[add(&shape)]).unwrap();
    for line in &e.sheet().links {
        assert_eq!(render::link_label(e.doc(), line), "10 GbE  MMF");
    }
    let before_reassign = e.snapshot();
    for next in [Some(second.id), None] {
        e.apply(&[assign(next)]).unwrap();
        let reopened = storage::decode(&storage::encode(e.doc()).unwrap()).unwrap();
        assert_eq!(reopened, *e.doc());
        for l in &reopened.sheets[0].links {
            assert_eq!(l.preset, next);
            assert_eq!(l.attrs, original.sheets[0].link(l.id).unwrap().attrs);
            assert_eq!(
                render::link_label(&reopened, l),
                if next.is_some() { "25GBASE-SR" } else { "" }
            );
        }
        let b = reopened.sheets[0].cable(cable_id).unwrap();
        assert_eq!(b.preset, next);
        assert_eq!(b.attrs, original.sheets[0].cable(cable_id).unwrap().attrs);
        assert_eq!(
            b.outputs,
            original.sheets[0].cable(cable_id).unwrap().outputs
        );
        assert_eq!(
            reopened.sheets[0].shape(shape.id).unwrap().entries,
            shape.entries
        );
        assert_eq!(reopened.presets, original.presets);
    }
    assert!(e.undo() && e.undo());
    assert_eq!(e.snapshot(), before_reassign);
}
