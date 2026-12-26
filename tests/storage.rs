use netcad::{command::Command::*, storage::*, *};
use std::fs;
use tempfile::tempdir;

#[test]
fn disk_round_trip_is_stable_even_after_atomic_replacement() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("構成図.ncad");
    let mut edit = Editor::new();
    edit.apply(&[
        SetCell {
            at: pt(30, 31),
            text: "=1+1".into(),
        },
        SetCell {
            at: pt(1, 3),
            text: "日本語".into(),
        },
    ])
    .unwrap();
    let mut lease = Lease::acquire(&path).unwrap();
    let revision = lease.save(edit.doc(), None).unwrap();
    let first = fs::read(&path).unwrap();
    assert!(String::from_utf8_lossy(&first).starts_with("{\n  \"schemaVersion\": 2,"));
    let (reopened, rev) = read(&path).unwrap();
    assert_eq!(reopened, *edit.doc());
    assert_eq!(revision, rev);
    assert_eq!(lease.save(&reopened, Some(&revision)).unwrap(), revision);
    assert_eq!(fs::read(&path).unwrap(), first);
    assert_eq!(
        Lease::acquire(&dir.path().join("./構成図.ncad"))
            .unwrap_err()
            .code,
        "locked"
    );
    drop(lease);
    assert!(Lease::acquire(&path).is_ok());
}

#[test]
fn protect_external_edits_and_bad_inputs() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("a.ncad");
    let mut guard = Lease::acquire(&path).unwrap();
    let original = Document::default();
    let rev = guard.save(&original, None).unwrap();
    assert_eq!(guard.save(&original, None).unwrap_err().code, "conflict");
    let mut future = serde_json::to_value(&original).unwrap();
    future["schemaVersion"] = 42.into();
    let bytes = serde_json::to_vec(&future).unwrap();
    fs::write(&path, &bytes).unwrap();
    assert_eq!(read(&path).unwrap_err().code, "unsupported_version");
    assert_eq!(
        guard.save(&original, Some(&rev)).unwrap_err().code,
        "conflict"
    );
    assert_eq!(fs::read(&path).unwrap(), bytes);
    future["schemaVersion"] = SCHEMA_VERSION.into();
    future["sheets"][0]["unknownField"] = true.into();
    assert!(decode(&serde_json::to_vec(&future).unwrap()).is_err());
    assert!(decode(b"{").is_err());
    let mut bad = original.clone();
    bad.sheets.clear();
    assert!(guard.save(&bad, Some(&hash(&bytes))).is_err());
    assert_eq!(fs::read(&path).unwrap(), bytes);
}

#[test]
fn recovery_is_separate_and_protected() {
    let dir = tempdir().unwrap();
    let mut e = Editor::new();
    let mut recovery = Recovery::create(dir.path()).unwrap();
    assert!(recoverable(dir.path()).unwrap().is_empty());
    e.apply(&[SetCell {
        at: pt(7, 9),
        text: "復旧テスト".into(),
    }])
    .unwrap();
    recovery.write(e.doc()).unwrap();
    assert!(
        recoverable(dir.path()).unwrap().is_empty(),
        "do not offer another running editor's work"
    );
    drop(recovery);
    let found = recoverable(dir.path()).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(&read(&found[0]).unwrap().0, e.doc());
}

#[test]
fn external_content_in_svg_is_rejected() {
    let mut e = Editor::new();
    for xml in [
        r#"<script/>"#,
        r#"<image href="file:///tmp/picture.png"/>"#,
        r#"<g fill="url(https://invalid)"/>"#,
        r#"<g onclick="bad()"/>"#,
    ] {
        let asset = Asset {
            id: Id::new_v4(),
            name: "icon".into(),
            svg: format!(r#"<svg xmlns="http://www.w3.org/2000/svg">{xml}</svg>"#),
        };
        assert!(e.apply(&[AddAsset { asset }]).is_err());
    }
    assert!(e.doc().assets.is_empty());
}

#[cfg(unix)]
#[test]
fn aliases_do_not_bypass_writer_lock() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("a.ncad");
    let mut lease = Lease::acquire(&path).unwrap();
    lease.save(&Document::default(), None).unwrap();
    let alias = tmp.path().join("alias.ncad");
    std::os::unix::fs::symlink(&path, &alias).unwrap();
    assert_eq!(Lease::acquire(&alias).unwrap_err().code, "locked");
    let another = tmp.path().join("other.ncad");
    fs::hard_link(&path, &another).unwrap();
    assert!(Lease::acquire(&another).is_err());
}

#[cfg(unix)]
#[test]
fn exports_never_follow_a_symlink_to_another_file() {
    let dir = tempdir().unwrap();
    let original = dir.path().join("原本.txt");
    fs::write(&original, "keep").unwrap();
    let alias = dir.path().join("result.xlsx");
    std::os::unix::fs::symlink(&original, &alias).unwrap();
    assert!(write_output(&alias, b"workbook").is_err());
    assert_eq!(fs::read(&original).unwrap(), b"keep");
}

#[test]
fn ordinary_close_and_snapshot_dismissal_retire_private_locks() {
    let dir = tempdir().unwrap();
    let doc = Document::default();
    let mut backup = Recovery::create(dir.path()).unwrap();
    backup.write(&doc).unwrap();
    backup.clear().unwrap();
    drop(backup);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);

    let mut backup = Recovery::create(dir.path()).unwrap();
    backup.write(&doc).unwrap();
    drop(backup);
    let path = recoverable(dir.path()).unwrap().pop().unwrap();
    let revision = revision(&path).unwrap().unwrap();
    dismiss_snapshot(dir.path(), &path, &revision).unwrap();
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn over_budget_repeat_or_sheet_copy_cannot_leave_unsaveable_edits_or_damage_history() {
    let mut e = Editor::new();
    let pair = "図".repeat(32_000);
    let lines = PasteTsv {
        at: pt(0, 0),
        text: format!("{pair}\n{pair}"),
    };
    e.apply(&[lines]).unwrap();
    e.mark_saved();
    let original = e.snapshot();
    let repeat = |count| Repeat {
        selection: Selection::cells(rect(0, 0, 1, 2)),
        axis: Axis::Row,
        count,
        gap: 0,
        number: false,
    };
    let error = e.apply(&[repeat(180)]).expect_err("repeat exceeds 32 MiB");
    assert!(error.message.contains("32 MiB"));
    assert_eq!(e.snapshot(), original);
    assert!(!e.dirty() && !e.can_redo());
    e.apply(&[repeat(90)]).unwrap();
    let expanded = e.snapshot();
    assert!(encode(&expanded).is_ok());
    let serial = e.serial();
    let error = e
        .apply(&[
            SetCell {
                at: pt(4, 4),
                text: "変更".into(),
            },
            DuplicateSheet { id: e.sheet().id },
        ])
        .expect_err("copy exceeds 32 MiB");
    assert!(error.message.contains("32 MiB"));
    assert_eq!(e.serial(), serial);
    assert_eq!(e.snapshot(), expanded);
    assert!(e.undo() && !e.dirty());
    assert_eq!(e.snapshot(), original);
    assert!(e.redo());
    assert_eq!(e.snapshot(), expanded);
}

#[test]
fn svg_import_requires_drawable_local_geometry_and_accepts_xml_headers() {
    use netcad::assets::validate_svg;
    let start = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16">"#;
    let path = r#"<path d="M1 1 L8 14 L15 1Z"/>"#;
    for xml in [
        "",
        r#"<rect width="-4" height="5"/>"#,
        r#"<path d="bad data"/>"#,
    ] {
        assert!(
            validate_svg(&format!("{start}{xml}</svg>")).is_err(),
            "{xml}"
        );
    }
    let body = format!("{start}<!-- 外形 -->{path}</svg>");
    let valid = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{body}");
    validate_svg(&valid).unwrap();
    let large = format!("{start}{}{path}</svg>", " ".repeat(270 * 1024));
    validate_svg(&large).unwrap();
    assert!(validate_svg(&format!("{large}{}", " ".repeat(270 * 1024))).is_err());
    for prefix in [
        r#"<?xml-stylesheet type="text/css" href="style.css"?>"#,
        r#"<!DOCTYPE svg [<!ENTITY name "shape">]>"#,
    ] {
        assert!(validate_svg(&format!("{prefix}{start}{path}</svg>")).is_err());
    }
}
#[cfg(any(unix, windows))]
#[test]
fn hard_link_alias_cannot_acquire_a_writer_or_split_an_existing_document() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("原本.ncad");
    let alias = dir.path().join("複製.ncad");
    let mut lease = Lease::acquire(&path).unwrap();
    let doc = Document::default();
    let old = lease.save(&doc, None).unwrap();
    fs::hard_link(&path, &alias).unwrap();
    assert!(Lease::acquire(&alias).is_err());
    assert!(lease.save(&Document::default(), Some(&old)).is_err());
    assert_eq!(revision(&path).unwrap(), Some(old.clone()));
    assert_eq!(revision(&alias).unwrap(), Some(old));
}

#[test]
fn previous_test_drawings_open_with_independent_frames_and_plain_notes() {
    let mut e = Editor::new();
    let mut ids = vec![];
    for x in [5, 7] {
        let mut link = Link::new(Endpoint::free(x, 3), Endpoint::free(x, 13));
        link.relation = Relation::Network;
        ids.push(link.id);
        e.apply(&[AddLink { link }]).unwrap();
    }
    let allowed = Id::new_v4();
    e.apply(&[
        AddPreset {
            preset: Preset {
                id: allowed,
                name: "管理".into(),
                category: Category::Network,
                attrs: [("vlan".into(), "300".into())].into(),
                ..Default::default()
            },
        },
        AddShape {
            shape: Shape::new(Kind::Trunk, "TRK", rect(4, 7, 4, 2)),
        },
    ])
    .unwrap();
    let mut value = serde_json::to_value(e.doc()).unwrap();
    value["sheets"][0]["shapes"][0]["members"] = serde_json::json!(ids);
    value["sheets"][0]["shapes"][0]["extra_networks"] = serde_json::json!([allowed]);
    let decoded = decode(&serde_json::to_vec(&value).unwrap()).unwrap();
    let frame = &decoded.sheets[0].shapes[0];
    assert!(frame.members.is_empty());
    assert!(frame.attrs["notes"].contains("300"));
    assert!(frame.attrs["notes"].contains("管理"));
    assert_eq!(decoded.sheets[0].links, e.sheet().links);
    assert_eq!(decoded.presets, e.doc().presets);
    let bytes = encode(&decoded).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("extra_networks"));
    assert_eq!(decode(&bytes).unwrap(), decoded);
    // A portable library contains only definitions used inside the part.
    // Once its old additional VLAN is a note, it is no longer a dependency.
    let portable = serde_json::json!({
        "version": parts::Library::default().version,
        "parts": [{
            "category": "作例",
            "drawing": value["sheets"][0],
            "presets": [e.doc().preset(allowed).unwrap()],
        }],
    });
    let library = parts::Library::decode(&serde_json::to_vec(&portable).unwrap()).unwrap();
    let part = &library.parts[0];
    assert_eq!(part.drawing, decoded.sheets[0]);
    assert!(part.presets.is_empty());
    assert_eq!(
        parts::Library::decode(&library.encode().unwrap()).unwrap(),
        library
    );

    value["sheets"][0]["shapes"][0]["members"] = serde_json::json!([ids[0], ids[0]]);
    assert!(decode(&serde_json::to_vec(&value).unwrap()).is_err());
}
