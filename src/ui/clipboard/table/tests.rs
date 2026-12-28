use super::*;

fn import(html: impl AsRef<[u8]>, text: &str) -> Result<Box<Table>> {
    parse(html.as_ref(), &mut text.to_owned(), true)?.ok_or_else(|| Error::invalid("no table"))
}

// CF_HTML offsets count bytes. In particular, the CSS lives outside the fragment.
fn windows(html: &str, fragment: &str) -> Vec<u8> {
    let header = |a, b, c, d| {
        format!(
            "Version:1.0\r\nStartHTML:{a:010}\r\nEndHTML:{b:010}\r\nStartFragment:{c:010}\r\nEndFragment:{d:010}\r\n"
        )
    };
    let start = header(0, 0, 0, 0).len();
    let first = start + html.find(fragment).unwrap();
    format!(
        "{}{html}\0",
        header(start, start + html.len(), first, first + fragment.len())
    )
    .into_bytes()
}

#[test]
fn cf_html_styles_use_utf8_offsets_and_preserve_tsv_literals() {
    let row = r#"<TR><TD class=xl65 style='color:rgb(255, 255, 255)' x:fmla="=2+2">4</TD><td bgcolor=#cceeff></td></TR>"#;
    let html = format!(
        r#"<html><head><title>日本語</title>
<style><!--td {{font-family:"Yu Gothic",sans-serif; font-size:12.0pt; color:red; vertical-align:bottom}}
.xl65 {{background:#285; font-weight:700; font-style:italic; text-decoration:underline line-through; white-space:normal; border:.5pt solid windowtext;}}
td.xl65 {{border-top:none; text-align:center}}
--></style></head><body><table><col span=2><!--StartFragment-->{row}<!--EndFragment--></table></body></html>"#
    );
    let table = import(windows(&html, row), "=2+2\t\r\n").unwrap();
    let cell = &table.data.content.cells[0];
    assert_eq!(cell.text, "=2+2");
    assert_eq!(
        cell.style,
        Style {
            font: Some("Yu Gothic".into()),
            size: Some(16),
            color: Some("#FFFFFF".into()),
            fill: Some("#228855".into()),
            bold: Some(true),
            italic: Some(true),
            underline: Some(true),
            strike: Some(true),
            wrap: Some(true),
            align: Some(Align::Center),
            vertical: Some(Vertical::Bottom),
            borders: Some(14),
            stroke: Some("#000000".into()),
            width: Some(1),
            dashed: Some(false),
            ..Default::default()
        }
    );
    assert_eq!(table.data.content.cells[1].text, "");
    assert_eq!(
        table.data.content.cells[1].style.fill.as_deref(),
        Some("#CCEEFF")
    );
    let mut broken = windows(&html, row);
    let at = html_header(&broken, "StartFragment:");
    broken[at..at + 10].copy_from_slice(b"9999999999");
    assert!(import(broken, "A\tB").is_err());
    assert!(import(windows(&html, "日本語"), "A\tB").is_err());
}

fn html_header(bytes: &[u8], key: &str) -> usize {
    std::str::from_utf8(bytes).unwrap().find(key).unwrap() + key.len()
}

#[test]
fn pasted_css_does_not_interpret_number_formats_or_urls_as_cell_properties() {
    let row = r#"<tr><td class=xl65 style='background:url("data:,x;color:red;"); /* old;color:green; */ font-weight:bold'>001</td></tr>"#;
    let html = format!(
        "<style>.xl65 {{color:blue;mso-number-format:\"00;background:yellow;@\"}}</style>\r\n<table>\r\n{row}\r\n</table>"
    );
    for bytes in [
        windows(&html, row),
        std::iter::once(0xfeff)
            .chain(html.encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect(),
    ] {
        let t = import(bytes, "001").unwrap();
        let style = &t.data.content.cells[0].style;
        assert_eq!(style.color.as_deref(), Some("#0000FF"));
        assert_eq!(style.fill, None);
        assert_eq!(style.bold, Some(true));
        assert!(t.omitted.contains("塗り"));
    }
}

#[test]
fn paste_table_rejects_excessive_expansion_and_overlapping_merges() {
    for rows in [
        "<tr><td colspan=129 rowspan=128 bgcolor=red></td></tr>".to_owned(),
        format!("<tr>{}</tr>", "<td colspan=2 bgcolor=red></td>".repeat(257)),
        "<tr><td></td><td rowspan=2></td></tr><tr><td colspan=2 bgcolor=red></td></tr>".to_owned(),
    ] {
        let mut text = "A\t\n\t\n".to_owned();
        assert!(parse(format!("<table>{rows}</table>").as_bytes(), &mut text, true).is_err());
        assert_eq!(text, "A\t\n\t\n");
    }
}

#[test]
fn ibisoffice_boundaries_require_a_full_match_with_the_plain_text() {
    let html = "<meta name=Generator content=ibisOffice><table><tr><td bgcolor=blue>甲<br>乙</td></tr></table>";
    for styles in [true, false] {
        let mut text = "甲\n別の値\n".to_owned();
        let res = parse(html.as_bytes(), &mut text, styles);
        assert!(!matches!(res, Ok(Some(_))));
        assert_eq!(text, "甲\n別の値\n");
    }
}

#[test]
fn class_order_in_markup_does_not_override_stylesheet_order_or_specificity() {
    let html = r#"<style>.a {color:red;font-weight:bold} .b {color:blue} .a {font-style:italic}
        td.strong {color:green} .low {color:red}</style>
        <table><tr><td class="b a">1</td><td class="a b">2</td>
        <td class="strong low">3</td><td class="b a" style="color:red">4</td></tr></table>"#;
    let table = import(html, "1\t2\t3\t4").unwrap();
    let style = |x| &table.data.content.cell(pt(x, 0)).unwrap().style;
    assert_eq!(style(0), style(1));
    assert_eq!(style(0).color.as_deref(), Some("#0000FF"));
    assert_eq!((style(0).bold, style(0).italic), (Some(true), Some(true)));
    assert_eq!(style(2).color.as_deref(), Some("#008000"));
    assert_eq!(style(3).color.as_deref(), Some("#FF0000"));
    let repeated = ".a { color:red }".repeat(2049);
    assert!(import(format!("<style>{repeated}</style>{html}"), "1\t2\t3\t4").is_err());
}

#[test]
fn unsupported_border_overrides_do_not_leave_a_misleading_uniform_border() {
    let html = r#"<table><tr><td style="border:1px solid blue; border-right-color:red; color:blue">1</td></tr></table>"#;
    let table = import(html, "1").unwrap();
    let cell = table.data.content.cell(pt(0, 0)).unwrap();
    assert!(table.omitted.contains("罫線"));
    assert_eq!(cell.style.borders, None);
    assert_eq!(cell.style.color.as_deref(), Some("#0000FF"));
}

#[test]
fn paste_table_carries_merged_edges_and_skips_conflicting_borders() {
    let html = r#"<table><tr><td rowspan=2 style="border:1.5pt dashed blue; background-color:#fff">01</td>
    <td style="color:red; border:1px solid blue; border-right:1px solid red">02</td></tr>
    <tr><td align=right valign=top>03</td></tr></table>"#;
    let table = import(html, "01\t02\n\t03").unwrap();
    let sheet = &table.data.content;
    assert_eq!(sheet.merges, [rect(0, 0, 1, 2)]);
    assert_eq!(sheet.cell(pt(0, 0)).unwrap().style.borders, Some(11));
    let last = &sheet.cell(pt(0, 1)).unwrap().style;
    assert_eq!(
        (last.borders, last.width, last.dashed),
        (Some(14), Some(2), Some(true))
    );
    assert_eq!(sheet.cell(pt(1, 0)).unwrap().style.borders, None);
    assert!(table.omitted.contains("罫線"));
    assert_eq!(
        sheet.cell(pt(1, 1)).unwrap().style.vertical,
        Some(Vertical::Top)
    );
    assert_eq!(
        sheet.cell(pt(1, 1)).unwrap().style.align,
        Some(Align::Right)
    );
    assert!(import(html, "01\t02\n隠さない\t03").is_err());
}

#[test]
fn paste_table_ignores_executable_content_and_rejects_misaligned_or_excessive_input() {
    let html = r#"<script>"<table><tr><td bgcolor=red>BAD</td></tr></table>"</script>
    <link rel=stylesheet href="https://invalid.example/x"><table><tr><td style='background:url(file:///private);color:#123456'>
    <img src="https://invalid.example/x"><a href='other'>ignored</a></td></tr></table>"#;
    let table = import(html, "0012").unwrap();
    let cell = &table.data.content.cells[0];
    assert_eq!(cell.text, "0012");
    assert_eq!(cell.style.color.as_deref(), Some("#123456"));
    assert_eq!(cell.style.fill, None);
    assert!(table.omitted.contains("画像・図形"));
    assert!(table.omitted.contains("リンク先"));
    for bad in [
        "<td style='color:red'>",
        "<td colspan=2147483647 bgcolor=red></td>",
        "<td colspan=0 bgcolor=red></td>",
        "<td rowspan=-1 bgcolor=red></td>",
        "<td><table><tr><td bgcolor=red></td></tr></table></td>",
        "<td>no format</td>",
        "<td style='border:double #000;background:url(x)'></td>",
    ] {
        assert!(
            import(format!("<table><tr>{bad}</tr></table>"), "文字").is_err(),
            "{bad}"
        );
    }
    assert!(import(format!("{html}{html}"), "文字").is_err());
    assert!(import(html, "1\t2").is_err());
    assert!(import([0xff, 0xfe, 0x42], "A").is_err());
    assert!(import(format!("{}{html}", " ".repeat(MAX_HTML)), "A").is_err());
    assert!(
        import(
            format!("<style>{}</style>{html}", " ".repeat(128 * 1024 + 1)),
            "A"
        )
        .is_err()
    );
    assert!(import(html, &"x\n".repeat(16_385)).is_err());
}
