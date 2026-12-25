use netcad::{Command::*, *};

fn chassis() -> (Editor, Id, Id, Id) {
    let mut e = Editor::new();
    let mut sw = Shape::new(Kind::Device, "SW-01", rect(3, 3, 20, 4));
    sw.container = true;
    let mut card = Shape::new(Kind::Device, "Slot 1", rect(4, 6, 16, 2));
    card.parent = Some(sw.id);
    let mut other = card.clone();
    other.id = Id::new_v4();
    other.bounds.y += 9;
    other.name = "Slot 2".into();
    let (parent, a, b) = (sw.id, card.id, other.id);
    e.apply(&[
        AddShape { shape: sw },
        AddShape { shape: card },
        AddShape { shape: other },
        AddPorts {
            shape: a,
            side: Side::Bottom,
            prefix: "Eth".into(),
            start: "1".into(),
            count: 8,
        },
        AddPorts {
            shape: b,
            side: Side::Top,
            prefix: "Eth".into(),
            start: "1".into(),
            count: 8,
        },
    ])
    .unwrap();
    let endpoint = |id| Endpoint::Port {
        shape: id,
        port: e.sheet().shape(id).unwrap().ports[0].id,
    };
    e.apply(&[AddLink {
        link: Link::new(endpoint(a), endpoint(b)),
    }])
    .unwrap();
    (e, parent, a, b)
}

#[test]
fn composite_moves_copies_and_round_trips_without_library() {
    let (mut e, parent, a, b) = chassis();
    assert!(!e.sheet().links[0].route.unresolved);
    let mut card = e.sheet().shape(a).unwrap().clone();
    card.name = "LAN と管理".into();
    e.apply(&[UpdateShape { shape: card }]).unwrap();
    assert_eq!(e.sheet().shape(b).unwrap().name, "Slot 2");
    let old = e.snapshot();
    let delta = pt(2, 4);
    e.apply(&[Move {
        ids: vec![parent, a],
        delta,
    }])
    .unwrap();
    for s in &old.sheets[0].shapes {
        assert_eq!(
            e.sheet().shape(s.id).unwrap().bounds,
            s.bounds.shifted(delta)
        );
    }
    assert!(e.undo());
    assert_eq!(&*old, e.doc());
    e.apply(&[Copy {
        selection: Selection::objects(vec![parent]),
        to: pt(35, 3),
    }])
    .unwrap();
    let copied = e.sheet();
    assert_eq!((copied.shapes.len(), copied.links.len()), (6, 2));
    let new_id = copied.shapes[3].id;
    assert_ne!(new_id, parent);
    for s in &copied.shapes[4..] {
        assert_eq!(s.parent, Some(new_id));
    }
    assert_eq!(copied.links[1].start.owner(), Some(copied.shapes[4].id));
    let bytes = storage::encode(e.doc()).unwrap();
    assert_eq!(storage::decode(&bytes).unwrap(), *e.doc());
    let id = e.sheet().id;
    e.apply(&[DuplicateSheet { id }]).unwrap();
    assert_ne!(e.sheet().id, id);
    assert_eq!(e.sheet().shapes[1].parent, Some(e.sheet().shapes[0].id));
    e.apply(&[Delete {
        ids: vec![e.sheet().shapes[0].id],
        confirm: true,
    }])
    .unwrap();
    assert_eq!(e.sheet().shapes.len(), 3);
    assert_eq!(e.sheet().links.len(), 1);
    assert!(e.undo());
    assert_eq!(e.sheet().links.len(), 2);
}

#[test]
fn child_copy_detaches_only_when_parent_is_outside_selection() {
    let (mut e, parent, a, _) = chassis();
    let fragment = e.sheet().copy(&Selection::objects(vec![a])).unwrap();
    assert_eq!(fragment.content.shapes.len(), 1);
    assert_eq!(fragment.content.shapes[0].parent, None);
    assert!(fragment.content.links.is_empty());
    let saved = e.snapshot();
    assert!(
        e.apply(&[SetParent {
            id: parent,
            parent: Some(a)
        }])
        .is_err()
    );
    assert!(
        e.apply(&[SetParent {
            id: a,
            parent: Some(Id::new_v4())
        }])
        .is_err()
    );
    assert_eq!(&*saved, e.doc());
    e.apply(&[SetLocked {
        ids: vec![a],
        value: true,
    }])
    .unwrap();
    assert!(
        e.apply(&[Move {
            ids: vec![parent],
            delta: pt(1, 0)
        }])
        .is_err()
    );
    assert!(
        e.apply(&[Delete {
            ids: vec![parent],
            confirm: true
        }])
        .is_err()
    );
}

#[test]
fn previous_document_schema_is_not_accepted() {
    let mut v = serde_json::to_value(Document::default()).unwrap();
    assert_eq!(v["schemaVersion"], 2);
    v["schemaVersion"] = 1.into();
    assert_eq!(
        storage::decode(&serde_json::to_vec(&v).unwrap())
            .unwrap_err()
            .code,
        "unsupported_version"
    );
}

#[test]
fn xlsx_nests_port_cards_and_cable_inside_one_editable_device() {
    use std::io::{Cursor, Read};
    let (e, _, _, _) = chassis();
    let mut zip = zip::ZipArchive::new(Cursor::new(export::xlsx(e.doc()).unwrap().bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name("xl/drawings/drawing1.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    let drawing = roxmltree::Document::parse(&xml).unwrap();
    let count = |tag: &str| {
        drawing
            .descendants()
            .filter(|n| n.tag_name().name() == tag)
            .count()
    };
    assert_eq!(count("twoCellAnchor"), 1);
    assert_eq!(count("grpSp"), 3);
    assert_eq!(count("pic"), 0);
    assert_eq!(count("stCxn"), 1);
    assert_eq!(count("endCxn"), 1);
    assert!(xml.contains("Slot 2") && xml.contains("Eth8"));
}

#[test]
fn excel_groups_internal_taps_and_breakouts_but_leaves_external_branches_outside() {
    use std::io::{Cursor, Read};
    let (mut e, _, a, b) = chassis();
    let port = |e: &Editor, id, i: usize| Endpoint::Port {
        shape: id,
        port: e.sheet().shape(id).unwrap().ports[i].id,
    };
    let tap = e.sheet().links[0].tap_at(pt(5, 11)).unwrap();
    let branch = Link::new(tap.clone(), port(&e, b, 2));
    e.apply(&[AddLink { link: branch }]).unwrap();
    let nested = e.sheet().links[1].tap_at(pt(8, 11)).unwrap();
    let mut breakout = Breakout::new(pt(13, 12), Side::Right, 2, "100G", "25G").unwrap();
    breakout.input.end = nested.clone();
    breakout.outputs[0].end = port(&e, a, 6);
    breakout.outputs[1].end = port(&e, b, 6);
    e.apply(&[
        AddLink {
            link: Link::new(port(&e, a, 3), nested),
        },
        AddBreakout { cable: breakout },
    ])
    .unwrap();
    let check = |e: &Editor, external: bool| {
        let mut doc = e.doc().clone();
        doc.sheets[0].links.reverse();
        let mut zip = zip::ZipArchive::new(Cursor::new(export::xlsx(&doc).unwrap().bytes)).unwrap();
        let mut xml = String::new();
        zip.by_name("xl/drawings/drawing1.xml")
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        let drawing = roxmltree::Document::parse(&xml).unwrap();
        let anchors = drawing
            .descendants()
            .filter(|n| n.has_tag_name("twoCellAnchor"))
            .count();
        assert_eq!(anchors == 1, !external);
        let mut dots = [0, 0];
        for dot in drawing.descendants().filter(|n| {
            n.has_tag_name("cNvPr")
                && n.attribute("name")
                    .is_some_and(|name| name.starts_with("接続点 "))
        }) {
            let inside = dot.ancestors().any(|n| n.has_tag_name("grpSp"));
            dots[usize::from(inside)] += 1;
        }
        assert_eq!(dots, [usize::from(external), 3]);
    };
    check(&e, false);
    e.apply(&[AddLink {
        link: Link::new(tap, Endpoint::free(30, 11)),
    }])
    .unwrap();
    check(&e, true);
}

#[test]
fn headers_and_port_bands_grow_at_a1_without_overlapping_the_cards() {
    let (mut e, parent, a, b) = chassis();
    let mut root = e.sheet().shape(parent).unwrap().clone();
    root.bounds.x = 0;
    root.bounds.y = 0;
    root.show_details = true;
    e.apply(&[UpdateShape { shape: root }]).unwrap();
    assert_eq!(e.sheet().shape(a).unwrap().bounds.origin(), pt(1, 3));
    let before = e.snapshot();
    let preset = Preset {
        id: Id::new_v4(),
        name: "装置の説明".into(),
        category: Category::Format,
        style: Style {
            size: Some(24),
            ..Default::default()
        },
        attrs: [
            ("role".into(), "東日本".into()),
            ("model".into(), "集約\nネットワーク".into()),
        ]
        .into(),
        ..Default::default()
    };
    e.apply(&[
        AddPreset {
            preset: preset.clone(),
        },
        ApplyPreset {
            ids: vec![parent],
            preset: preset.id,
        },
        AddPorts {
            shape: parent,
            side: Side::Left,
            prefix: "管理".into(),
            start: "1".into(),
            count: 1,
        },
    ])
    .unwrap();
    let root = e.sheet().shape(parent).unwrap();
    assert_eq!(root.bounds.origin(), pt(0, 0));
    assert!(root.title_rows.unwrap() > 3);
    for child in [a, b] {
        let c = e.sheet().shape(child).unwrap();
        assert!(root.content_area().encloses(c.bounds));
    }
    assert_eq!(
        e.sheet().shape(b).unwrap().bounds.y - e.sheet().shape(a).unwrap().bounds.y,
        9
    );
    assert_eq!(
        storage::decode(&storage::encode(e.doc()).unwrap()).unwrap(),
        *e.doc()
    );
    assert!(e.undo());
    assert_eq!(before, e.snapshot());
}

#[test]
fn locked_cable_rejects_port_removal_reordering_and_indirect_moves_atomically() {
    let (mut e, parent, a, _) = chassis();
    let id = e.sheet().links[0].id;
    e.apply(&[SetLocked {
        ids: vec![id],
        value: true,
    }])
    .unwrap();
    let before = e.snapshot();
    let mut ports = e.sheet().shape(a).unwrap().ports.clone();
    ports.swap(0, 1);
    let mut root = e.sheet().shape(parent).unwrap().clone();
    root.bounds.x += 1;
    for op in [
        SetPorts {
            shape: a,
            ports: ports.clone(),
            confirm: true,
        },
        SetPorts {
            shape: a,
            ports: vec![],
            confirm: true,
        },
        UpdateShape { shape: root },
        Move {
            ids: vec![parent],
            delta: pt(0, 1),
        },
        Delete {
            ids: vec![a],
            confirm: true,
        },
    ] {
        assert!(e.apply(&[op]).unwrap_err().to_string().contains("ロック"));
        assert_eq!(e.snapshot(), before);
    }
    e.apply(&[SetLocked {
        ids: vec![id],
        value: false,
    }])
    .unwrap();
    let old = e.snapshot();
    let remove = |confirm| SetPorts {
        shape: a,
        ports: ports[2..].to_vec(),
        confirm,
    };
    let warning = e.apply(&[remove(false)]).unwrap_err();
    assert!(warning.to_string().contains("Eth1"));
    assert_eq!(e.snapshot(), old);
    e.apply(&[remove(true)]).unwrap();
    assert!(matches!(
        e.sheet().link(id).unwrap().start,
        Endpoint::Free { .. }
    ));
    assert!(e.undo());
    assert_eq!(e.snapshot(), old);
}

#[test]
fn dragging_past_the_host_header_keeps_contents_and_wiring_together() {
    let (mut e, parent, a, b) = chassis();
    e.apply(&[Move {
        ids: vec![parent],
        delta: pt(0, 40),
    }])
    .unwrap();
    let old = e.snapshot();
    let initial = old.sheets[0].shape(parent).unwrap();
    let header = initial.heading_box();
    let shape = e
        .sheet()
        .resize_container(initial, pt(initial.bounds.right(), 16), None);
    assert_eq!(shape.heading_box(), header);
    assert_eq!(shape.content_area().bottom(), header.y);
    assert_eq!(shape.resize_handle(), pt(initial.bounds.right(), 16));
    e.apply(&[UpdateShape { shape }]).unwrap();
    let new = e.sheet().shape(parent).unwrap();
    assert!(new.heading_bottom);
    let delta = new
        .content_area()
        .origin()
        .delta(initial.content_area().origin());
    for id in [a, b] {
        let bounds = e.sheet().shape(id).unwrap().bounds;
        assert!(new.content_area().encloses(bounds));
        assert_eq!(
            bounds,
            old.sheets[0].shape(id).unwrap().bounds.shifted(delta)
        );
    }
    assert_eq!(
        e.sheet().links[0].route.points,
        old.sheets[0].links[0]
            .route
            .points
            .iter()
            .map(|p| p.shifted(delta))
            .collect::<Vec<_>>()
    );
    let flipped = e.snapshot();
    let shape = e
        .sheet()
        .resize_container(new, pt(initial.bounds.right(), 12), None);
    e.apply(&[UpdateShape { shape }]).unwrap();
    assert_eq!(
        e.sheet().shape(a).unwrap(),
        flipped.sheets[0].shape(a).unwrap()
    );
    assert!(e.undo());
    assert_eq!(
        *flipped,
        storage::decode(&storage::encode(&flipped).unwrap()).unwrap()
    );
    let shape =
        e.sheet()
            .resize_container(e.sheet().shape(parent).unwrap(), initial.bounds.end(), None);
    e.apply(&[UpdateShape { shape }]).unwrap();
    assert_eq!(e.sheet().shape(parent).unwrap(), initial);
    assert_eq!(e.sheet().shape(a).unwrap(), old.sheets[0].shape(a).unwrap());
    assert!(e.undo());
    assert!(e.undo());
    assert_eq!(*e.doc(), *old);
}

#[test]
fn flipping_at_the_sheet_edge_respects_port_bands_and_locked_contents() {
    let (mut e, parent, _, b) = chassis();
    e.apply(&[AddPorts {
        shape: parent,
        side: Side::Bottom,
        prefix: "p".into(),
        start: "1".into(),
        count: 2,
    }])
    .unwrap();
    let prev = e.sheet().shape(parent).unwrap();
    let other = e.sheet().resize_container(prev, pt(7, 0), None);
    assert_eq!(other.bounds.y, 0);
    assert!(other.heading_bottom);
    e.apply(&[UpdateShape { shape: other }]).unwrap();
    let new = e.sheet().shape(parent).unwrap();
    assert_eq!(new.heading_box().bottom(), new.port_layout()[0].bounds.y);
    assert!(
        new.content_area()
            .encloses(e.sheet().shape(b).unwrap().bounds)
    );
    let mut flipped_back = new.clone();
    flipped_back.heading_bottom = false;
    e.apply(&[SetLocked {
        ids: vec![b],
        value: true,
    }])
    .unwrap();
    let snapshot = e.snapshot();
    assert!(
        e.apply(&[UpdateShape {
            shape: flipped_back
        }])
        .is_err()
    );
    assert_eq!(*snapshot, *e.doc());
}

#[test]
fn dragging_an_empty_host_through_its_heading_at_row_one_keeps_the_interior_visible() {
    let mut e = Editor::new();
    let mut host = Shape::new(Kind::Device, "Host-01", rect(2, 0, 19, 6));
    host.container = true;
    let id = host.id;
    e.apply(&[AddShape { shape: host }]).unwrap();
    let s = e.sheet().shape(id).unwrap();
    let next = e.sheet().resize_container(s, pt(s.bounds.right(), 0), None);
    assert!(next.heading_bottom);
    assert_eq!(next.content_area().h, s.content_area().h);
    assert_eq!(next.bounds.y, 0);
    e.apply(&[UpdateShape { shape: next }]).unwrap();
    assert_eq!(e.sheet().shape(id).unwrap().heading_box().y, 4);
}

#[test]
fn internal_branches_follow_copy_part_capture_and_delete_with_their_enclosure() {
    let (mut e, host, _, last) = chassis();
    let main = &e.sheet().links[0];
    let tap = main.tap_at(pt(5, 11)).unwrap();
    let port = Endpoint::Port {
        shape: last,
        port: e.sheet().shape(last).unwrap().ports[2].id,
    };
    let child = Link::new(tap, port);
    let branch = child.id;
    e.apply(&[AddLink { link: child }]).unwrap();
    let part =
        parts::Part::capture(e.doc(), e.sheet().id, &[host], "試験シャーシ", "検証").unwrap();
    assert_eq!(part.drawing.links.len(), 2);
    assert_eq!(
        part.drawing.links[1].start.tap_link(),
        Some(part.drawing.links[0].id)
    );
    e.apply(&[PlacePart {
        part: Box::new(part),
        at: Some(pt(37, 1)),
        parent: None,
    }])
    .unwrap();
    assert_eq!(
        e.sheet().links[3].start.tap_link(),
        Some(e.sheet().links[2].id)
    );
    e.apply(&[Delete {
        ids: vec![host],
        confirm: false,
    }])
    .unwrap();
    assert!(e.sheet().link(branch).is_err());
    assert_eq!(e.sheet().links.len(), 2);
    assert_eq!(
        e.sheet().links[1].start.tap_link(),
        Some(e.sheet().links[0].id)
    );
    assert!(e.undo());
    assert!(e.sheet().link(branch).is_ok());
}

#[test]
fn short_flip_on_a_populated_host_keeps_the_handle_and_can_be_reversed_in_place() {
    let (mut e, id, a, _) = chassis();
    let old = e.sheet().shape(id).unwrap().clone();
    let child = e.sheet().shape(a).unwrap().clone();
    let at = pt(old.bounds.right(), old.bounds.y - 1);
    let next = e.sheet().resize_container(&old, at, None);
    assert!(next.heading_bottom);
    assert_eq!(next.resize_handle(), at);
    assert_eq!(next.bounds.h, old.bounds.h);
    e.apply(&[UpdateShape { shape: next }]).unwrap();
    let current = e.sheet().shape(id).unwrap();
    let restored = e.sheet().resize_container(current, old.bounds.end(), None);
    assert_eq!(restored, old);
    e.apply(&[UpdateShape { shape: restored }]).unwrap();
    assert_eq!(e.sheet().shape(a).unwrap(), &child);
}

#[test]
fn resize_with_a_fixed_lower_heading_keeps_the_existing_contents_in_place() {
    let mut e = Editor::new();
    let mut host = Shape::new(Kind::Device, "Host", rect(5, 10, 20, 16));
    host.container = true;
    host.heading_bottom = true;
    let id = host.id;
    let mut nic = Shape::new(Kind::Device, "NIC", rect(8, 15, 8, 2));
    nic.parent = Some(id);
    let child = nic.id;
    e.apply(&[AddShape { shape: host }, AddShape { shape: nic }])
        .unwrap();
    let s = e.sheet();
    let next = s.resize_container(s.shape(id).unwrap(), pt(25, 5), None);
    let bounds = next.bounds;
    assert_eq!(bounds, rect(5, 5, 20, 21));
    e.apply(&[UpdateShape { shape: next }]).unwrap();
    let expected = e.snapshot();
    assert!(e.undo());
    e.apply(&[Resize { id, bounds }]).unwrap();
    assert_eq!(e.sheet().shape(child).unwrap().bounds, rect(8, 15, 8, 2));
    assert_eq!(e.doc(), &*expected);
    e.apply(&[
        SetLocked {
            ids: vec![child],
            value: true,
        },
        Resize {
            id,
            bounds: rect(5, 10, 20, 16),
        },
    ])
    .unwrap();
    assert_eq!(e.sheet().shape(child).unwrap().bounds, rect(8, 15, 8, 2));
    assert!(
        e.apply(&[Resize {
            id,
            bounds: rect(5, 11, 20, 16)
        }])
        .is_err()
    );
}
