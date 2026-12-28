use super::*;

const TSV: &str = "ポート\t\t一覧\n0012\t\"管理\n西\"\t=1+1\n";
const HTML: &str = r##"<html><head><style><!--
td {color:windowtext; font-family:"Yu Gothic", sans-serif; font-size:12pt; vertical-align:bottom}
.xl65 {background:#065A83; color:white; font-weight:700; text-align:center; border:.5pt solid #002040;}
.xl66 {white-space:normal; border-bottom:1.5pt solid #387283}
--></style></head>
<body><table><col span=3><tr><td class=xl65 colspan=2>ポート</td><td class=xl65><a href='https://invalid.example/'>一覧</a></td></tr>
<tr><td style='mso-number-format:"0000"'>12</td><td class=xl66>管理<br>西</td>
<td x:fmla="=1+1">2</td></tr></table></body></html>"##;

fn table(app: &mut App) {
    app.clipboard.table = Some((TSV.into(), HTML.as_bytes().to_vec()));
}

#[test]
fn external_paste_preserves_destination_by_default_and_offers_three_choices_on_request() {
    let (mut app, ctx) = blank();
    let at = pt(2, 3);
    let shape = Shape::new(Kind::Device, "機器", rect(2, 3, 5, 3));
    assert!(app.exec(Command::AddShape { shape }));
    assert!(app.exec(Command::AddLink {
        link: Link::new(Endpoint::free(2, 9), Endpoint::free(8, 9)),
    }));
    // Older documents may contain compact legends. A cell-only paste must
    // not run the automatic sizing pass for objects elsewhere in the sheet.
    let mut doc = app.edit().doc().clone();
    let legend = Shape::new(Kind::Legend, "凡例", rect(10, 10, 1, 1));
    doc.sheets[0].order.push(legend.id);
    doc.sheets[0].shapes.push(legend);
    app.ws.editor = Editor::from_document(doc).unwrap();
    app.cell(at, false);
    assert!(app.set_text("元の文字".into()));
    app.format(Style {
        italic: Some(true),
        ..Default::default()
    });
    assert!(app.exec(Command::SetCell {
        at: pt(3, 3),
        text: "隣を残す".into()
    }));
    let before = app.edit().snapshot();
    table(&mut app);
    draw_ui(&mut app, &ctx, vec![Event::Paste(TSV.to_owned())]);
    assert!(app.dialog.is_none());
    assert_eq!(app.sheet().cell(at).unwrap().style.italic, Some(true));
    assert_eq!(app.sheet().cell(at).unwrap().text, "ポート");
    assert!(app.sheet().merges.is_empty());
    press(&mut app, &ctx, Z, M::CTRL);
    assert_eq!(app.edit().snapshot(), before);

    for choice in [Escape, V, T, A] {
        app.cell(at, false);
        table(&mut app);
        press(&mut app, &ctx, F10, M::SHIFT);
        click_label(&mut app, &ctx, "形式を選択して貼り付け…", |_| true);
        let modal = |p: Pos2| p.x > 350. && p.y > 140.;
        for label in [
            "貼り付け先　C4:E5",
            "元の書式を保持  (A)",
            "文字のみ  (V)",
            "書式のみ  (T)",
            "一部を省略します（リンク先）。",
        ] {
            label_position(&mut app, &ctx, label, modal);
        }
        // The preview is a snapshot of both formats. A subsequent copy must not replace it.
        app.clipboard.table = None;
        press(&mut app, &ctx, choice, M::NONE);
        if choice == Escape {
            assert_eq!(app.edit().snapshot(), before);
            continue;
        }
        press(&mut app, &ctx, Enter, M::NONE);
        assert!(app.dialog.is_none());
        assert_eq!(app.sheet().shapes, before.sheets[0].shapes);
        assert_eq!(app.sheet().links, before.sheets[0].links);
        let cell = app.sheet().cell(at).unwrap();
        if choice == T {
            assert_eq!(cell.text, "元の文字");
            assert_eq!(app.sheet().cell(pt(3, 3)).unwrap().text, "隣を残す");
            assert!(app.sheet().cell(pt(2, 4)).is_none_or(|c| c.text.is_empty()));
        } else {
            assert_eq!(cell.text, "ポート");
            assert_eq!(app.sheet().cell(pt(2, 4)).unwrap().text, "0012");
            assert_eq!(app.sheet().cell(pt(3, 4)).unwrap().text, "管理\n西");
            assert_eq!(app.sheet().cell(pt(4, 4)).unwrap().text, "=1+1");
        }
        assert_eq!(
            app.sheet().merges,
            if choice == A {
                vec![rect(2, 3, 2, 1)]
            } else {
                vec![]
            }
        );
        if choice == V {
            assert_eq!(cell.style.italic, Some(true));
            assert_eq!(cell.style.fill, None);
        } else {
            assert_eq!(cell.style.italic, None);
            assert_eq!(cell.style.fill.as_deref(), Some("#065A83"));
            assert_eq!(cell.style.borders, Some(13));
            assert_eq!(app.sheet().cell(pt(3, 3)).unwrap().style.borders, Some(7));
        }
        let saved = app.edit().snapshot();
        press(&mut app, &ctx, Z, M::CTRL);
        assert_eq!(app.edit().snapshot(), before);
        app.history(true);
        assert_eq!(app.edit().snapshot(), saved);
        app.history(false);
    }
}

#[test]
fn external_paste_rejects_a_merge_in_the_last_column_without_changing_the_first() {
    let (mut app, ctx) = blank();
    let at = pt(2, 3);
    app.cell(at, false);
    app.set_text("変更前".into());
    assert!(app.exec(Command::Merge {
        range: rect(4, 3, 1, 2),
        confirm: false
    }));
    let before = app.edit().snapshot();
    table(&mut app);
    app.choose_paste(&ctx, Some(TSV.into()));
    for choice in [A, V, T] {
        press(&mut app, &ctx, choice, M::NONE);
        press(&mut app, &ctx, Enter, M::NONE);
        assert_eq!(app.edit().snapshot(), before);
        assert!(matches!(app.dialog, Some(Dialog::Paste(..))));
    }
    press(&mut app, &ctx, Escape, M::NONE);
    assert!(app.dialog.is_none());
}

#[test]
fn invalid_last_cell_rolls_back_the_entire_formatted_paste() {
    let (mut app, ctx) = blank();
    app.set_text("変更前".into());
    let before = app.edit().snapshot();
    app.clipboard.table = Some((TSV.replace("=1+1", "\u{1}"), HTML.as_bytes().to_vec()));
    app.choose_paste(&ctx, None);
    press(&mut app, &ctx, A, M::NONE);
    press(&mut app, &ctx, Enter, M::NONE);
    assert_eq!(app.edit().snapshot(), before);
    assert!(app.sheet().merges.is_empty());
    // A failed command must not add an undo entry.
    app.history(false);
    assert!(app.sheet().cells.is_empty());
}

#[test]
fn external_paste_bad_html_keeps_plain_paste_and_never_uses_stale_styles() {
    let (mut app, ctx) = blank();
    for (plain, html) in [
        ("違う", HTML),
        (
            TSV,
            "<table><tr><td style='color:red'>一部</td></tr></table>",
        ),
        (TSV, "not html"),
    ] {
        app.cell(pt(2, 3), false);
        app.format(Style {
            italic: Some(true),
            ..Default::default()
        });
        app.clipboard.table = Some((plain.into(), html.as_bytes().to_vec()));
        app.choose_paste(&ctx, Some(TSV.into()));
        press(&mut app, &ctx, T, M::NONE);
        assert!(matches!(
            app.dialog,
            Some(Dialog::Paste(PasteKind::Text, _))
        ));
        press(&mut app, &ctx, Enter, M::NONE);
        let cell = app.sheet().cell(pt(2, 3)).unwrap();
        assert_eq!(cell.text, "ポート");
        assert_eq!(cell.style.italic, Some(true));
        assert!(app.sheet().merges.is_empty());
        app.history(false);
    }
}

#[test]
fn ibisoffice_unquoted_line_breaks_and_tabs_remain_in_the_same_cell_for_every_paste() {
    // ibisOffice 0.8.14 puts the raw strings on the text clipboard, with a
    // newline even after the last row. The HTML disambiguates cell breaks.
    let text = "番号\t\t接続先\n0012\t\t管理\n東棟\n0013\t\t西\t予備\n";
    let html = r#"<meta name=Generator content="ibisOffice"><table>
        <tr><td colspan=2 bgcolor=#065a83>番号</td><td>接続先</td></tr>
        <tr><td colspan=2>0012</td><td>管理<br>東棟</td></tr>
        <tr><td colspan=2>0013</td><td>西	予備</td></tr></table>"#;
    for choice in [None, Some(A), Some(V), Some(T)] {
        let (mut app, ctx) = blank();
        app.clipboard.table = Some((text.to_owned(), html.as_bytes().to_vec()));
        app.cell(pt(1, 1), false);
        app.set_text("上書き前".into());
        let before = app.edit().snapshot();
        if let Some(key) = choice {
            app.choose_paste(&ctx, None);
            label_position(&mut app, &ctx, "貼り付け先　B2:D4", |_| true);
            press(&mut app, &ctx, key, M::NONE);
            press(&mut app, &ctx, Enter, M::NONE);
        } else {
            draw_ui(&mut app, &ctx, vec![Event::Paste(text.into())]);
        }
        assert_eq!(app.selection.range(), Some(rect(1, 1, 3, 3)));
        let first = app.sheet().cell(pt(1, 1)).unwrap();
        assert_eq!(first.style.fill.is_some(), matches!(choice, Some(A | T)));
        if choice == Some(T) {
            assert_eq!(first.text, "上書き前");
            assert!(app.sheet().cell(pt(3, 2)).is_none());
        } else {
            assert_eq!(app.sheet().cell(pt(1, 2)).unwrap().text, "0012");
            assert_eq!(app.sheet().cell(pt(3, 2)).unwrap().text, "管理\n東棟");
            assert_eq!(app.sheet().cell(pt(3, 3)).unwrap().text, "西\t予備");
        }
        app.history(false);
        assert_eq!(app.edit().snapshot(), before);
    }
}

#[test]
fn quick_option_paste_uses_the_v_release_when_all_modifiers_are_up_by_the_next_frame() {
    let (mut app, ctx) = blank();
    table(&mut app);
    let before = app.edit().snapshot();
    draw_ui(
        &mut app,
        &ctx,
        vec![
            Event::Paste(TSV.into()),
            Event::Key {
                key: V,
                physical_key: Some(V),
                pressed: false,
                repeat: false,
                modifiers: M::COMMAND | M::ALT,
            },
        ],
    );
    assert!(matches!(
        app.dialog,
        Some(Dialog::Paste(PasteKind::All, Some(_)))
    ));
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn single_blank_cell_can_transfer_format_without_clearing_its_destination() {
    let (mut app, ctx) = blank();
    app.set_text("識別子".into());
    let before = app.edit().snapshot();
    app.clipboard.table = Some((
        String::new(),
        b"<table><tr><td bgcolor=#B7E1CD></td></tr></table>".to_vec(),
    ));
    app.choose_paste(&ctx, None);
    draw_ui(&mut app, &ctx, vec![]);
    click_label(&mut app, &ctx, "書式のみ  (T)", |_| true);
    click_label(&mut app, &ctx, "貼り付け", |p| p.x > 400. && p.y > 300.);
    let cell = app.sheet().cell(pt(0, 0)).unwrap();
    assert_eq!(cell.text, "識別子");
    assert_eq!(cell.style.fill.as_deref(), Some("#B7E1CD"));
    app.history(false);
    assert_eq!(before, app.edit().snapshot());
}
