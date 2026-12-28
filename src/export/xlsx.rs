//! Write a new workbook. Cells remain spreadsheet cells and diagrams remain native objects.
mod drawing;
mod sites;
mod styles;
use super::{Output, xml};
use crate::{render::render, *};
use std::{
    collections::HashSet,
    fmt::Write as _,
    io::{Cursor, Write},
};
use zip::{ZipWriter, write::SimpleFileOptions};
const BASE: &str = "http://schemas.openxmlformats.org";
const SHEET: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const CT: &str = "application/vnd.openxmlformats-officedocument";
const NS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
struct Package(ZipWriter<Cursor<Vec<u8>>>);
impl Package {
    fn add(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        self.0.start_file(
            path,
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
        )?;
        self.0.write_all(bytes)?;
        Ok(())
    }
    fn xml(&mut self, path: &str, value: &str) -> Result<()> {
        self.add(path, format!("{NS}{value}").as_bytes())
    }
    fn rels(&mut self, path: &str, rels: &[(&str, String)]) -> Result<()> {
        let mut body = format!(r#"<Relationships xmlns="{BASE}/package/2006/relationships">"#);
        for (i, (kind, target)) in rels.iter().enumerate() {
            write!(
                body,
                r#"<Relationship Id="rId{}" Type="{REL}/{kind}" Target="{}"/>"#,
                i + 1,
                xml(target)
            )
            .unwrap();
        }
        self.xml(path, &(body + "</Relationships>"))
    }
}

fn truncate_utf16(s: &str, max: usize) -> String {
    let mut len = 0;
    s.chars()
        .take_while(|c| {
            len += c.len_utf16();
            len <= max
        })
        .collect()
}
fn sheet_name(raw: &str, used: &mut HashSet<String>) -> String {
    let name = raw
        .trim()
        .trim_matches('\'')
        .replace(['[', ']', ':', '*', '?', '/', '\\', '\t'], "_");
    let base = if name.trim().is_empty() {
        "Sheet"
    } else {
        &name
    };
    for i in 1.. {
        let suffix = if i == 1 {
            String::new()
        } else {
            format!(" ({i})")
        };
        let stem = truncate_utf16(base, 31 - suffix.len());
        let final_name = format!("{}{suffix}", stem.trim_end_matches('\''));
        if !final_name.eq_ignore_ascii_case("history") && used.insert(final_name.to_lowercase()) {
            return final_name;
        }
    }
    unreachable!()
}
/// Excel decodes _xHHHH_ even when it came from literal user input.
fn cell_text(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.char_indices() {
        let b = &s.as_bytes()[i..];
        if c == '_'
            && b.len() >= 7
            && matches!(b[1], b'x' | b'X')
            && b[2..6].iter().all(u8::is_ascii_hexdigit)
            && b[6] == b'_'
        {
            out.push_str("_x005F_");
        } else {
            out.push(c);
        }
    }
    xml(&out)
}
fn area(r: Rect) -> String {
    let from = cell_name(r.origin());
    let to = cell_name(r.last());
    if from == to {
        from
    } else {
        format!("{from}:{to}")
    }
}
fn worksheet(
    sheet: &Sheet,
    styles: &mut styles::Table,
    has_drawing: bool,
    bounds: render::Frame,
) -> Result<String> {
    let used = sheet.used_cells();
    let cols = (bounds.right() / geometry::PITCH).ceil() as i32;
    let cols = cols.max(used.map_or(1, Rect::right)).max(1);
    ensure!(
        cols <= COLS && bounds.bottom() <= ROWS as f32 * geometry::PITCH,
        "「{}」の描画範囲がExcelの上限を超えています",
        sheet.name
    );
    let mut out = format!(r#"<worksheet xmlns="{SHEET}" xmlns:r="{REL}">"#);
    if let Some(used) = used {
        write!(out, r#"<dimension ref="{}"/>"#, area(used)).unwrap();
    }
    // The drawing may span many blank rows. Make the custom grid apply to
    // those gaps as well, without materializing the individual rows.
    write!(out,r#"<sheetViews><sheetView showGridLines="0" workbookViewId="0"/></sheetViews><sheetFormatPr defaultColWidth="3.42578125" defaultRowHeight="18" customHeight="1"/><cols><col min="1" max="{cols}" width="3.42578125" customWidth="1"/></cols><sheetData>"#).unwrap();
    let mut row = 0;
    let merged_anchors = styles::merged_anchors(sheet);
    for c in &sheet.cells {
        if row != c.at.y + 1 {
            if row != 0 {
                out.push_str("</row>");
            }
            row = c.at.y + 1;
            // Readers can auto-fit rows containing large text even when the
            // worksheet has a default height. Pin only the rows we emit.
            write!(out, r#"<row r="{row}" ht="18" customHeight="1">"#).unwrap();
        }
        let name = cell_name(c.at);
        ensure!(
            c.text.bytes().filter(|b| *b == b'\n').count() <= 253,
            "「{}」の {name} の改行がExcelの上限（253個）を超えています。複数のセルに分けてください",
            sheet.name
        );
        let style = styles.index(merged_anchors.get(&c.at).unwrap_or(&c.style))?;
        if c.text.is_empty() {
            write!(out, r#"<c r="{name}" s="{style}"/>"#).unwrap();
        } else {
            write!(out,r#"<c r="{name}" s="{style}" t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#,cell_text(&c.text)).unwrap();
        }
    }
    if row != 0 {
        out.push_str("</row>");
    }
    out.push_str("</sheetData>");
    if !sheet.merges.is_empty() {
        write!(out, r#"<mergeCells count="{}">"#, sheet.merges.len()).unwrap();
        for r in &sheet.merges {
            write!(out, r#"<mergeCell ref="{}"/>"#, area(*r)).unwrap();
        }
        out.push_str("</mergeCells>");
    }
    if has_drawing {
        out.push_str(r#"<drawing r:id="rId1"/>"#);
    }
    Ok(out + "</worksheet>")
}
pub fn xlsx(doc: &Document) -> Result<Output> {
    workbook(doc, &doc.sheets.iter().collect::<Vec<_>>())
}

/// Select before generating any XML, drawings, media, styles or warnings.
/// Never silently broaden a stale or empty selection to the whole document.
pub fn xlsx_sheets(doc: &Document, ids: &[Id]) -> Result<Output> {
    ensure!(!ids.is_empty(), "出力するシートを選んでください。");
    let selected: HashSet<_> = ids.iter().collect();
    let sheets: Vec<_> = doc
        .sheets
        .iter()
        .filter(|s| selected.contains(&s.id))
        .collect();
    ensure!(
        sheets.len() == ids.len(),
        "シートが存在しないか、重複しています"
    );
    workbook(doc, &sheets)
}

fn workbook(doc: &Document, sheets: &[&Sheet]) -> Result<Output> {
    doc.validate()?;
    let mut package = Package(ZipWriter::new(Cursor::new(Vec::new())));
    package.rels(
        "_rels/.rels",
        &[("officeDocument", "xl/workbook.xml".into())],
    )?;
    let mut types = format!(
        r#"<Types xmlns="{BASE}/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Override PartName="/xl/workbook.xml" ContentType="{CT}.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="{CT}.spreadsheetml.styles+xml"/>"#
    );
    let mut book = format!(
        r#"<workbook xmlns="{SHEET}" xmlns:r="{REL}"><bookViews><workbookView activeTab="0"/></bookViews><sheets>"#
    );
    let mut rels = vec![];
    let mut names = HashSet::new();
    let mut styles = styles::Table::default();
    let mut warnings = vec![];
    let mut parts = 0usize;
    for (idx, sheet) in sheets.iter().enumerate() {
        let n = idx + 1;
        let name = sheet_name(&sheet.name, &mut names);
        if name != sheet.name {
            warnings.push(format!(
                "シート「{}」を「{name}」として出力しました",
                sheet.name
            ));
        }
        write!(
            book,
            r#"<sheet name="{}" sheetId="{n}" r:id="rId{n}"/>"#,
            xml(&name)
        )
        .unwrap();
        let target = format!("worksheets/sheet{n}.xml");
        write!(
            types,
            r#"<Override PartName="/xl/{target}" ContentType="{CT}.spreadsheetml.worksheet+xml"/>"#
        )
        .unwrap();
        let scene = render(sheet, doc);
        ensure!(
            scene.bounds.x >= 0. && scene.bounds.y >= 0.,
            "「{}」の描画が原点の外にはみ出しています",
            name
        );
        let has_drawing = scene.items.iter().any(|x| !x.parts.is_empty());
        package.xml(
            &format!("xl/{target}"),
            &worksheet(sheet, &mut styles, has_drawing, scene.bounds)?,
        )?;
        rels.push(("worksheet", target));
        if has_drawing {
            parts += scene
                .items
                .iter()
                .map(|item| item.parts.len() + 1)
                .sum::<usize>();
            ensure!(
                parts <= 150_000,
                "図形数が出力上限を超えました。シートを分けてください"
            );
            write!(types,r#"<Override PartName="/xl/drawings/drawing{n}.xml" ContentType="{CT}.drawing+xml"/>"#).unwrap();
            package.rels(
                &format!("xl/worksheets/_rels/sheet{n}.xml.rels"),
                &[("drawing", format!("../drawings/drawing{n}.xml"))],
            )?;
            drawing::write(&mut package, n, doc, sheet, &scene)?;
        }
        if scene.items.iter().any(|i| i.unresolved) {
            warnings.push(format!("「{name}」には暫定経路があります"));
        }
    }
    if sheets
        .iter()
        .any(|s| s.links.iter().any(|l| l.route.points.len() > 2) || !s.breakouts.is_empty())
    {
        warnings.push(
            "複雑な配線は編集可能な線分に分けています。Excelで移動するときは経路も調整してください"
                .into(),
        );
    }
    rels.push(("styles", "styles.xml".into()));
    package.rels("xl/_rels/workbook.xml.rels", &rels)?;
    package.xml("xl/workbook.xml", &(book + "</sheets></workbook>"))?;
    package.xml("xl/styles.xml", &styles.xml()?)?;
    package.xml("[Content_Types].xml", &(types + "</Types>"))?;
    Ok(Output {
        bytes: package.0.finish()?.into_inner(),
        warnings,
    })
}
