//! Fixed inputs only. A control and a DrawingML workbook for checking reader behavior.
use netcad_probes::Block;
use std::{fs, io::Write, path::PathBuf};
use zip::{ZipWriter, write::SimpleFileOptions};
type Box4 = (i32, i32, i32, i32);
const UNIT: i32 = 228600;
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const SHEET: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";

fn relationships(items: &[(&str, &str)]) -> String {
    let mut s = String::from(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    );
    for (i, (kind, target)) in items.iter().enumerate() {
        s.push_str(&format!(
            r#"<Relationship Id="rId{}" Type="{REL}/{kind}" Target="{target}"/>"#,
            i + 1
        ));
    }
    s + "</Relationships>"
}

fn anchor((x, y, w, h): Box4, content: String) -> String {
    let marker = |tag: &str, i, j| {
        format!(
            "<xdr:{tag}><xdr:col>{i}</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>{j}</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:{tag}>"
        )
    };
    format!(
        "<xdr:twoCellAnchor>{}{}{content}<xdr:clientData/></xdr:twoCellAnchor>",
        marker("from", x, y),
        marker("to", x + w, y + h)
    )
}
fn coords((x, y, w, h): Box4) -> String {
    format!(
        r#"<a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/>"#,
        x * UNIT,
        y * UNIT,
        w * UNIT,
        h * UNIT
    )
}
fn shape(id: i32, b: Box4, text: &str, color: &str, port: bool) -> String {
    let t = if port { r#" rot="-5400000""# } else { "" };
    let fill = if color.is_empty() {
        "<a:noFill/>".into()
    } else {
        format!(r#"<a:solidFill><a:srgbClr val="{color}"/></a:solidFill>"#)
    };
    let line = if port {
        "<a:noFill/>"
    } else {
        r#"<a:solidFill><a:srgbClr val="225477"/></a:solidFill>"#
    };
    format!(
        r#"<xdr:sp><xdr:nvSpPr><xdr:cNvPr id="{id}" name="S{id}"/><xdr:cNvSpPr/></xdr:nvSpPr><xdr:spPr><a:xfrm>{}</a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{fill}<a:ln w="12700">{line}</a:ln></xdr:spPr><xdr:txBody><a:bodyPr{t} anchor="ctr" wrap="none" lIns="0" tIns="0" rIns="0" bIns="0"/><a:lstStyle/><a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="ja-JP" sz="950"><a:solidFill><a:srgbClr val="1A3547"/></a:solidFill><a:latin typeface="Yu Gothic"/><a:ea typeface="Yu Gothic"/></a:rPr><a:t>{text}</a:t></a:r></a:p></xdr:txBody></xdr:sp>"#,
        coords(b)
    )
}
fn line(id: i32, b: Box4) -> String {
    format!(
        r#"<xdr:cxnSp><xdr:nvCxnSpPr><xdr:cNvPr id="{id}" name="L{id}"/><xdr:cNvCxnSpPr/></xdr:nvCxnSpPr><xdr:spPr><a:xfrm>{}</a:xfrm><a:prstGeom prst="line"><a:avLst/></a:prstGeom><a:ln w="15875"><a:solidFill><a:srgbClr val="225477"/></a:solidFill></a:ln></xdr:spPr></xdr:cxnSp>"#,
        coords(b)
    )
}

fn drawing(blocks: &[Block]) -> String {
    let mut s = String::from(
        r#"<xdr:wsDr xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
    );
    for (n, b) in [
        (13, 8, 0, 2),
        (3, 10, 10, 0),
        (3, 10, 0, 3),
        (15, 8, 0, 5),
        (17, 8, 0, 3),
        (17, 11, 10, 0),
        (27, 11, 0, 2),
        (5, 8, 2, 2),
    ]
    .into_iter()
    .enumerate()
    {
        s += &anchor(b, line(n as i32 + 1, b));
    }
    for (n, block) in blocks.iter().enumerate() {
        let id = 100 + n as i32 * 100;
        let b = (block.x, block.y, 8, 5);
        let dy = if n == 0 { 2 } else { 0 };
        let mut children = shape(id + 1, (0, 0, 8, 5), "", "E1F2FF", false);
        children += &shape(
            id + 2,
            (0, if n == 0 { 0 } else { 3 }, 8, 2),
            &block.name,
            "F1F9FF",
            false,
        );
        for j in 0..4 {
            children += &shape(
                id + 3 + j,
                (2 * j, dy, 2, 3),
                &format!("GE{}", j + 1),
                "",
                true,
            );
            if j > 0 {
                children += &line(id + 10 + j, (2 * j, dy, 0, 3));
            }
        }
        s += &anchor(
            b,
            format!(
                r#"<xdr:grpSp><xdr:nvGrpSpPr><xdr:cNvPr id="{id}" name="{}"/><xdr:cNvGrpSpPr/></xdr:nvGrpSpPr><xdr:grpSpPr><a:xfrm>{}<a:chOff x="0" y="0"/><a:chExt cx="{}" cy="{}"/></a:xfrm></xdr:grpSpPr>{children}</xdr:grpSp>"#,
                block.name,
                coords(b),
                8 * UNIT,
                5 * UNIT
            ),
        );
    }
    for (id, b, text, fill) in [
        (9, (18, 9, 3, 1), "VLAN 10", "A1DDFF"),
        (10, (12, 9, 4, 2), "LAG", ""),
        (11, (23, 4, 8, 2), "凡例  業務系", "A1DDFF"),
    ] {
        s += &anchor(b, shape(id, b, text, fill, false));
    }
    s + "</xdr:wsDr>"
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = PathBuf::from(std::env::args().nth(1).expect("output folder"));
    fs::create_dir_all(&path)?;
    let mut blocks = vec![];
    for (x, y, name) in [
        (12, 3, "集約スイッチ"),
        (2, 13, "サーバー 1"),
        (14, 13, "サーバー 2"),
        (26, 13, "ストレージ"),
    ] {
        blocks.push(Block {
            x,
            y,
            name: name.into(),
        });
    }
    let undo = blocks.clone();
    blocks[0].drop_at(480., 220.);
    assert_ne!(blocks, undo);
    blocks = undo;
    let bytes = serde_json::to_vec_pretty(&blocks)?;
    fs::write(path.join("blocks.json"), &bytes)?;
    let loaded: Vec<Block> = serde_json::from_slice(&fs::read(path.join("blocks.json"))?)?;
    assert_eq!(serde_json::to_vec_pretty(&loaded)?, bytes);
    for (kind, full) in [("cells", false), ("drawing", true)] {
        let mut zip = ZipWriter::new(fs::File::create(path.join(format!("{kind}.xlsx")))?);
        let mut part = |name: &str, xml: &str| -> zip::result::ZipResult<()> {
            zip.start_file(
                name,
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
            )?;
            write!(zip, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>{xml}")?;
            Ok(())
        };
        let extra = if full {
            r#"<Override PartName="/xl/drawings/drawing1.xml" ContentType="application/vnd.openxmlformats-officedocument.drawing+xml"/>"#
        } else {
            ""
        };
        part(
            "[Content_Types].xml",
            &format!(
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/worksheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>{extra}</Types>"#
            ),
        )?;
        part(
            "_rels/.rels",
            &relationships(&[("officeDocument", "xl/workbook.xml")]),
        )?;
        part(
            "xl/workbook.xml",
            &format!(
                r#"<workbook xmlns="{SHEET}" xmlns:r="{REL}"><sheets><sheet name="構成" sheetId="1" r:id="rId1"/><sheet name="表" sheetId="2" r:id="rId2"/></sheets></workbook>"#
            ),
        )?;
        part(
            "xl/_rels/workbook.xml.rels",
            &relationships(&[
                ("worksheet", "worksheets/sheet1.xml"),
                ("worksheet", "worksheets/sheet2.xml"),
                ("styles", "styles.xml"),
            ]),
        )?;
        part(
            "xl/styles.xml",
            &format!(
                r#"<styleSheet xmlns="{SHEET}"><fonts count="1"><font><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="2"><border/><border><left style="thin"/><right style="thin"/><top style="thin"/><bottom style="thin"/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="0" fillId="0" borderId="1" xfId="0" applyBorder="1"/></cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>"#
            ),
        )?;
        for n in 1..=2 {
            let rel = if full && n == 1 {
                r#"<drawing r:id="rId1"/>"#
            } else {
                ""
            };
            part(
                &format!("xl/worksheets/sheet{n}.xml"),
                &format!(
                    r#"<worksheet xmlns="{SHEET}" xmlns:r="{REL}"><sheetFormatPr defaultRowHeight="18"/><cols><col min="1" max="34" width="3.42578125" customWidth="1"/></cols><sheetData><row r="1"><c r="A1" s="1" t="inlineStr"><is><t>日本語の機器構成</t></is></c><c r="L1" t="inlineStr"><is><t>=1+1</t></is></c></row></sheetData><mergeCells count="1"><mergeCell ref="A1:H1"/></mergeCells>{rel}</worksheet>"#
                ),
            )?;
        }
        if full {
            part(
                "xl/worksheets/_rels/sheet1.xml.rels",
                &relationships(&[("drawing", "../drawings/drawing1.xml")]),
            )?;
            part("xl/drawings/drawing1.xml", &drawing(&loaded))?;
        }
        zip.finish()?;
    }
    Ok(())
}
