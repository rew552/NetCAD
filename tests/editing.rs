use netcad::{command::Command::*, *};

fn put(x: i32, y: i32, text: &str) -> Command {
    SetCell {
        at: pt(x, y),
        text: text.into(),
    }
}
fn add(s: &Shape) -> Command {
    AddShape { shape: s.clone() }
}

#[test]
fn tsv_is_literal_and_atomic_on_merge_conflict() {
    let mut e = Editor::new();
    let text = "\"line\n1\"\t=1+1\r\n日本語\t\"a\t\"\"b\"\"\"";
    e.apply(&[PasteTsv {
        at: pt(3, 2),
        text: text.into(),
    }])
    .unwrap();
    assert_eq!(e.sheet().cell(pt(3, 2)).unwrap().text, "line\n1");
    assert_eq!(e.sheet().cell(pt(4, 3)).unwrap().text, "a\t\"b\"");
    assert_eq!(e.sheet().cell(pt(4, 2)).unwrap().text, "=1+1");
    assert_eq!(
        netcad::tsv::parse(&e.sheet().tsv(rect(3, 2, 2, 2)).unwrap()).unwrap(),
        netcad::tsv::parse(text).unwrap()
    );
    let range = rect(3, 2, 2, 2);
    let saved = e.doc().clone();
    assert_eq!(
        e.apply(&[Merge {
            range,
            confirm: false
        }])
        .unwrap_err()
        .code,
        "confirmation_required"
    );
    e.apply(&[Merge {
        range,
        confirm: true,
    }])
    .unwrap();
    assert_eq!(e.sheet().cells.len(), 1);
    assert!(
        e.apply(&[PasteTsv {
            at: pt(2, 2),
            text: "a\tb".into()
        }])
        .is_err()
    );
    assert!(e.sheet().cell(pt(2, 2)).is_none());
    e.undo();
    assert_eq!(&saved, e.doc());
    assert!(netcad::tsv::parse("\"unfinished").is_err());
}

#[test]
fn delete_keeps_style_and_row_edits_shrink_merges_and_keep_anchors() {
    let mut e = Editor::new();
    let area = rect(2, 3, 3, 2);
    let region = Shape::new(Kind::Region, "既設", rect(0, 0, 12, 10));
    let device = Shape::new(Kind::Device, "SW1", rect(2, 2, 6, 2));
    e.apply(&[
        put(2, 3, "タイトル"),
        Merge {
            range: area,
            confirm: false,
        },
        FormatCells {
            range: area,
            style: Style {
                bold: Some(true),
                ..Default::default()
            },
        },
        Borders {
            range: area,
            mode: Border::Outline,
        },
        add(&region),
        add(&device),
    ])
    .unwrap();
    let base = e.doc().clone();
    e.apply(&[ClearCells {
        range: area,
        formats: false,
    }])
    .unwrap();
    let cell = e.sheet().cell(pt(2, 3)).unwrap();
    assert!(cell.text.is_empty());
    assert_eq!(cell.style.bold, Some(true));
    assert_eq!(cell.style.borders, Some(9));
    e.undo();
    e.apply(&[Space {
        axis: Axis::Row,
        at: 4,
        count: 3,
        confirm: false,
    }])
    .unwrap();
    assert_eq!(e.sheet().merges, [rect(2, 3, 3, 5)]);
    assert_eq!(e.sheet().shape(region.id).unwrap().bounds.h, 13);
    assert_eq!(e.sheet().shape(device.id).unwrap().bounds, device.bounds);
    let del = Space {
        axis: Axis::Row,
        at: 3,
        count: -2,
        confirm: false,
    };
    assert_eq!(e.apply(&[del]).unwrap_err().code, "confirmation_required");
    e.apply(&[Space {
        axis: Axis::Row,
        at: 3,
        count: -2,
        confirm: true,
    }])
    .unwrap();
    assert_eq!(e.sheet().shape(device.id).unwrap().bounds, device.bounds);
    assert_eq!(e.sheet().merges, [rect(2, 3, 3, 3)]);
    assert_eq!(e.sheet().cell(pt(2, 3)).unwrap().text, "タイトル");
    e.undo();
    e.undo();
    assert_eq!(e.doc(), &base);
}

#[test]
fn copy_and_cut_mixed_range_and_repeat_serial() {
    let mut e = Editor::new();
    let a = Shape::new(Kind::Rectangle, "Rack-009", rect(2, 2, 4, 3));
    let b = Shape::new(Kind::Rectangle, "端末", rect(7, 3, 5, 3));
    e.apply(&[put(1, 1, "192.168.0.9"), add(&a), add(&b)])
        .unwrap();
    let first = e.sheet().id;
    let selection = Selection::cells(rect(1, 1, 8, 6));
    let data = e.sheet().copy(&selection).unwrap();
    assert_eq!(data.content.shapes.len(), 1);
    e.apply(&[Paste {
        data: Box::new(data.clone()),
        to: pt(1, 10),
    }])
    .unwrap();
    assert_ne!(e.sheet().shapes[2].id, a.id);
    assert_eq!(e.sheet().shapes[2].bounds, rect(2, 11, 4, 3));
    e.undo();
    e.apply(&[Cut {
        source: first,
        selection: selection.clone(),
        to: pt(40, 40),
        confirm: false,
    }])
    .unwrap();
    assert_eq!(e.sheet().shape(a.id).unwrap().bounds, rect(41, 41, 4, 3));
    assert!(e.sheet().cell(pt(1, 1)).is_none());
    e.undo();
    e.apply(&[Repeat {
        selection: selection.clone(),
        axis: Axis::Row,
        count: 2,
        gap: 1,
        number: true,
    }])
    .unwrap();
    assert_eq!(e.sheet().shapes[2].name, "Rack-010");
    assert_eq!(e.sheet().shapes[3].name, "Rack-011");
    assert_eq!(e.sheet().cell(pt(1, 15)).unwrap().text, "192.168.0.9");
    e.undo();
    e.apply(&[
        AddSheet {
            name: "移動先".into(),
        },
        Cut {
            source: first,
            selection,
            to: pt(2, 2),
            confirm: false,
        },
    ])
    .unwrap();
    assert_ne!(e.sheet().shapes[0].id, a.id);
    assert!(e.doc().sheets[0].shape(a.id).is_err());
    e.undo();
    assert_eq!(e.sheet().id, first);
}

#[test]
fn arrange_and_replace_only_explicit_selection() {
    let mut e = Editor::new();
    let objects: Vec<_> = [(2, 3), (9, 2), (22, 7)]
        .into_iter()
        .map(|(x, y)| Shape::new(Kind::Rectangle, "SW", rect(x, y, 4, 2)))
        .collect();
    e.apply(&objects.iter().map(add).collect::<Vec<_>>())
        .unwrap();
    let ids: Vec<_> = e.sheet().order.clone();
    e.apply(&[
        Arrange {
            ids: ids.clone(),
            action: Layout::Top,
        },
        Arrange {
            ids: ids.clone(),
            action: Layout::DistributeX,
        },
        GroupObjects {
            ids: ids[..2].to_vec(),
        },
    ])
    .unwrap();
    assert_eq!(e.sheet().shapes[1].bounds, rect(12, 2, 4, 2));
    assert_eq!(e.sheet().expand_groups(&ids[1..2]).len(), 2);
    e.apply(&[Replace {
        selection: Selection::objects(ids[..2].to_vec()),
        from: "SW".into(),
        to: "RT".into(),
    }])
    .unwrap();
    assert_eq!(e.sheet().shapes[1].name, "RT");
    assert_eq!(e.sheet().shapes[2].name, "SW");
    e.undo();
    e.undo();
    assert_eq!(e.sheet().shapes, objects);
}

#[test]
fn invalid_clipboard_content_is_rejected_before_any_translation_or_repair() {
    let mut e = Editor::new();
    let device = Shape::new(Kind::Device, "SW", rect(2, 3, 6, 2));
    e.apply(&[add(&device), put(15, 17, "保護")]).unwrap();
    let data = e
        .sheet()
        .copy(&Selection::cells(rect(1, 1, 10, 8)))
        .unwrap();
    let before = e.snapshot();
    let mut outside = data.clone();
    outside.content.shapes[0].bounds.x = -1;
    let mut omitted = data.clone();
    omitted.with_cells = false;
    omitted.content.cells.push(Cell {
        at: pt(1, 1),
        text: "欠落".into(),
        ..Cell::default()
    });
    let mut broken = data.clone();
    let l = Link::new(Endpoint::free(1, 1), Endpoint::free(3, 3));
    broken.content.order.push(l.id);
    broken.content.links.push(l);
    for bad in [outside, omitted, broken] {
        assert!(
            e.apply(&[Paste {
                data: Box::new(bad),
                to: pt(15, 17)
            }])
            .is_err()
        );
        assert_eq!(e.snapshot(), before);
    }
}

#[test]
fn cutting_one_side_across_sheets_needs_confirmation_and_restores_all_ids_on_undo() {
    let mut e = Editor::new();
    let d = Shape::new(Kind::Device, "ルータ", rect(4, 3, 6, 2));
    let line = Link::new(d.anchor_at(pt(10, 4)), Endpoint::free(14, 4));
    let src = e.sheet().id;
    e.apply(&[
        add(&d),
        AddLink { link: line.clone() },
        put(4, 6, "主系"),
        AddSheet {
            name: "別紙".into(),
        },
    ])
    .unwrap();
    let before = e.snapshot();
    let cut = |confirm| Cut {
        source: src,
        selection: Selection::cells(rect(4, 3, 6, 5)),
        to: pt(1, 2),
        confirm,
    };
    assert_eq!(
        e.apply(&[cut(false)]).unwrap_err().code,
        "confirmation_required"
    );
    assert_eq!(e.snapshot(), before);
    e.apply(&[cut(true)]).unwrap();
    assert!(e.sheet().links.is_empty());
    assert_eq!(e.doc().sheets[0].links[0].start, Endpoint::free(10, 4));
    assert_eq!(e.sheet().cell(pt(1, 5)).unwrap().text, "主系");
    assert!(e.undo());
    assert_eq!(e.snapshot(), before);
}

#[test]
fn shrinking_a_blank_merge_preserves_surviving_style_and_does_not_prompt_for_retained_values() {
    let mut e = Editor::new();
    let area = rect(1, 3, 2, 3);
    let style = Style {
        fill: Some("#66BBCC".into()),
        ..Default::default()
    };
    let remove = Space {
        axis: Axis::Row,
        at: 3,
        count: -1,
        confirm: false,
    };
    e.apply(&[
        Merge {
            range: area,
            confirm: false,
        },
        FormatCells {
            range: rect(1, 4, 1, 1),
            style: style.clone(),
        },
    ])
    .unwrap();
    e.apply(std::slice::from_ref(&remove)).unwrap();
    assert_eq!(e.sheet().cell(pt(1, 3)).map(|c| &c.style), Some(&style));
    e.undo();
    e.apply(&[
        ClearCells {
            range: area,
            formats: true,
        },
        put(1, 3, "残る"),
    ])
    .unwrap();
    e.apply(&[remove]).unwrap();
    assert_eq!(e.sheet().cell(pt(1, 3)).unwrap().text, "残る");
}

#[test]
fn row_and_column_operations_refuse_to_displace_a_locked_cable() {
    let mut e = Editor::new();
    let l = Link::new(Endpoint::free(2, 4), Endpoint::free(14, 4));
    e.apply(&[
        AddLink { link: l.clone() },
        SetLocked {
            ids: vec![l.id],
            value: true,
        },
    ])
    .unwrap();
    let before = e.snapshot();
    for axis in Axis::ALL {
        assert!(
            e.apply(&[Space {
                axis: *axis,
                at: 1,
                count: 2,
                confirm: true
            }])
            .is_err()
        );
        assert_eq!(e.snapshot(), before);
    }
}

#[test]
fn tsv_preserves_blank_rows_at_the_end_of_a_single_column() {
    let mut e = Editor::new();
    e.apply(&[put(1, 1, "会議室\n増設")]).unwrap();
    for height in 1..=4 {
        for x in 1..=2 {
            let text = e.sheet().tsv(rect(x, 1, 1, height)).unwrap();
            let rows = tsv::parse(&text).unwrap();
            assert_eq!(rows.len(), height as usize);
            assert_eq!(rows[0][0], if x == 1 { "会議室\n増設" } else { "" });
            assert!(rows.iter().skip(1).all(|r| r == &[""]));
            assert!(!text.is_empty());
        }
    }
    assert_eq!(tsv::parse("外部\r\n").unwrap(), vec![vec!["外部"]]);
}
