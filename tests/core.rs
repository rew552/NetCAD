use netcad::{command::Command::*, *};

#[test]
fn new_document_is_immediately_editable_and_last_sheet_is_replaced() {
    let mut edit = Editor::new();
    assert_eq!(edit.doc().sheets.len(), 1);
    let first = edit.sheet().id;
    edit.apply(&[
        SetCell {
            at: pt(1, 2),
            text: "機器名".into(),
        },
        DeleteSheet {
            id: first,
            confirm: true,
        },
    ])
    .unwrap();
    assert_ne!(edit.sheet().id, first);
    assert_eq!(edit.doc().sheets.len(), 1);
    assert!(edit.sheet().cells.is_empty());
    assert!(edit.undo());
    assert_eq!(edit.sheet().id, first);
    assert!(edit.redo());
    assert!(edit.sheet().cells.is_empty());
}

#[test]
fn transaction_rolls_back_duplicate_ids_bad_geometry_and_missing_targets() {
    let mut e = Editor::new();
    let before = e.doc().clone();
    let a = Shape::new(Kind::Rectangle, "設計", rect(3, 4, 6, 2));
    let add = AddShape { shape: a.clone() };
    assert!(e.apply(&[add.clone(), add.clone()]).is_err());
    assert!(
        e.apply(&[
            add.clone(),
            SetCell {
                at: pt(-1, 0),
                text: "X".into()
            }
        ])
        .is_err()
    );
    assert!(
        e.apply(&[
            add.clone(),
            Move {
                ids: vec![Id::new_v4()],
                delta: pt(1, 0)
            }
        ])
        .is_err()
    );
    assert_eq!(e.doc(), &before);
    assert!(!e.undo());
    e.apply(&[
        add,
        Move {
            ids: vec![a.id],
            delta: pt(1, 2),
        },
    ])
    .unwrap();
    assert_eq!(e.sheet().shapes[0].bounds, rect(4, 6, 6, 2));
    assert!(e.undo());
    assert_eq!(e.doc(), &before);
    assert!(e.redo());
    assert_eq!(e.sheet().shapes[0].id, a.id);
}

#[test]
fn duplicate_and_move_sheet_and_lock() {
    let mut e = Editor::new();
    let shape = Shape::new(Kind::Ellipse, "A", rect(1, 1, 3, 4));
    let original = e.sheet().id;
    e.apply(&[
        AddShape {
            shape: shape.clone(),
        },
        SetLocked {
            ids: vec![shape.id],
            value: true,
        },
    ])
    .unwrap();
    assert!(
        e.apply(&[Move {
            ids: vec![shape.id],
            delta: pt(2, 3)
        }])
        .is_err()
    );
    assert!(
        e.apply(&[Delete {
            ids: vec![shape.id],
            confirm: true
        }])
        .is_err()
    );
    e.apply(&[DuplicateSheet { id: original }]).unwrap();
    let second = e.sheet().id;
    assert_ne!(second, original);
    assert_ne!(e.sheet().shapes[0].id, shape.id);
    assert_eq!(e.sheet().order[0], e.sheet().shapes[0].id);
    e.apply(&[
        RenameSheet {
            id: second,
            name: "作業用".into(),
        },
        ReorderSheet {
            id: second,
            index: 0,
        },
    ])
    .unwrap();
    assert_eq!(e.doc().sheets[0].name, "作業用");
    e.apply(&[SelectSheet { id: original }]).unwrap();
    assert_eq!(e.sheet().shapes[0].id, shape.id);
}

#[test]
fn no_mutation_on_invalid_style_or_oversized_input() {
    let mut e = Editor::new();
    let mut a = Shape::new(Kind::Rectangle, "装置", rect(0, 0, 1, 1));
    a.style.stroke = Some("red\" onclick=\"alert()".into());
    assert!(e.apply(&[AddShape { shape: a }]).is_err());
    assert!(
        e.apply(&[SetCell {
            at: pt(0, 0),
            text: "x".repeat(100_000)
        }])
        .is_err()
    );
    assert!(e.sheet().cells.is_empty());
    assert!(e.sheet().shapes.is_empty());
}
