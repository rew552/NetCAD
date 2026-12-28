use super::*;
use std::collections::HashMap;

// A spreadsheet can copy only the anchor's style for a merged cell
// (ibisOffice 0.8.14). Mirror a far edge there only if all its segments
// match. Keep the perimeter cells too, for display and later unmerging.
pub(super) fn merged_anchors(sheet: &Sheet) -> HashMap<Point, Style> {
    let mut result = HashMap::new();
    for &r in &sheet.merges {
        let Some(anchor) = sheet.cell(r.origin()) else {
            continue;
        };
        let style = &anchor.style;
        let matching = |at, bit| {
            sheet.cell(at).is_some_and(|c| {
                c.style.borders.unwrap_or(0) & bit != 0
                    && c.style.stroke == style.stroke
                    && c.style.width == style.width
                    && c.style.dashed == style.dashed
            })
        };
        let original = style.borders.unwrap_or(0);
        let mut mask = original;
        if r.w > 1 && mask & 2 == 0 && (r.y..r.bottom()).all(|y| matching(pt(r.last().x, y), 2)) {
            mask |= 2;
        }
        if r.h > 1 && mask & 4 == 0 && (r.x..r.right()).all(|x| matching(pt(x, r.last().y), 4)) {
            mask |= 4;
        }
        if mask != original {
            result.insert(
                anchor.at,
                Style {
                    borders: Some(mask),
                    ..style.clone()
                },
            );
        }
    }
    result
}

#[derive(Default)]
pub(super) struct Table {
    ids: HashMap<Style, usize>,
    list: Vec<Style>,
}
fn rgb(col: &str) -> &str {
    col.strip_prefix('#').unwrap_or("172F48")
}
impl Table {
    pub fn index(&mut self, s: &Style) -> Result<usize> {
        if let Some(i) = self.ids.get(s) {
            return Ok(*i);
        }
        // One record is reserved for the built-in Normal style.
        ensure!(
            self.list.len() + 1 < 65_490,
            "Excelで使用できるセル書式は標準を含め65,490種類までです"
        );
        self.list.push(s.clone());
        let i = self.list.len();
        self.ids.insert(s.clone(), i);
        Ok(i)
    }
    pub fn xml(&self) -> Result<String> {
        let mut fonts =
            vec![r#"<font><sz val="11"/><name val="Calibri"/><family val="2"/></font>"#.to_owned()];
        let mut fills = vec![
            r#"<fill><patternFill patternType="none"/></fill>"#.to_owned(),
            r#"<fill><patternFill patternType="gray125"/></fill>"#.to_owned(),
        ];
        let mut borders = vec!["<border/>".to_owned()];
        let mut xfs =
            vec![r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>"#.to_owned()];
        for style in &self.list {
            let mut font = String::from("<font>");
            for (tag, yes) in [
                ("b", style.bold),
                ("i", style.italic),
                ("strike", style.strike),
                ("u", style.underline),
            ] {
                if yes == Some(true) {
                    write!(font, "<{tag}/>").unwrap();
                }
            }
            write!(
                font,
                r#"<sz val="{}"/><color rgb="FF{}"/><name val="{}"/></font>"#,
                f32::from(style.size.unwrap_or(14)) * 0.75,
                rgb(style.color.as_deref().unwrap_or(render::INK)),
                xml(style.font.as_deref().unwrap_or(render::FONT))
            )
            .unwrap();
            let font_id = intern(&mut fonts, font, 512, "フォント")?;
            let fill = if let Some(bg) = style.fill.as_ref().filter(|x| *x != "none") {
                intern(
                    &mut fills,
                    format!(
                        r#"<fill><patternFill patternType="solid"><fgColor rgb="FF{}"/><bgColor indexed="64"/></patternFill></fill>"#,
                        rgb(bg)
                    ),
                    256,
                    "塗り",
                )?
            } else {
                0
            };
            let mask = style.borders.unwrap_or(0);
            let border = if mask == 0 || style.stroke.as_deref() == Some("none") {
                0
            } else {
                let kind = if style.dashed.unwrap_or(false) {
                    "dashed"
                } else if style.width.unwrap_or(1) > 1 {
                    "medium"
                } else {
                    "thin"
                };
                let color = rgb(style.stroke.as_deref().unwrap_or(render::BORDER));
                let mut b = String::from("<border>");
                for (side, bit) in [("left", 8), ("right", 2), ("top", 1), ("bottom", 4)] {
                    if mask & bit != 0 {
                        write!(
                            b,
                            r#"<{side} style="{kind}"><color rgb="FF{color}"/></{side}>"#
                        )
                        .unwrap();
                    }
                }
                intern(&mut borders, b + "</border>", 256, "罫線")?
            };
            let align = match style.align.unwrap_or_default() {
                Align::Left => "left",
                Align::Center => "center",
                Align::Right => "right",
            };
            let vert = match style.vertical.unwrap_or_default() {
                Vertical::Middle => "center",
                Vertical::Top => "top",
                Vertical::Bottom => "bottom",
            };
            xfs.push(format!(r#"<xf numFmtId="49" fontId="{font_id}" fillId="{fill}" borderId="{border}" xfId="0" applyNumberFormat="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="{align}" vertical="{vert}" wrapText="{}"/></xf>"#,u8::from(style.wrap.unwrap_or_default())));
        }
        let mut xml = format!(r#"<styleSheet xmlns="{SHEET}">"#);
        for (tag, list) in [
            ("fonts", fonts),
            ("fills", fills),
            ("borders", borders),
            ("cellStyleXfs", vec![xfs[0].clone()]),
            ("cellXfs", xfs),
        ] {
            write!(
                xml,
                r#"<{tag} count="{}">{}</{tag}>"#,
                list.len(),
                list.join("")
            )
            .unwrap();
        }
        Ok(
            xml + r#"<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>"#
        )
    }
}
fn intern(list: &mut Vec<String>, s: String, limit: usize, kind: &str) -> Result<usize> {
    if let Some(i) = list.iter().position(|item| item == &s) {
        return Ok(i);
    }
    ensure!(
        list.len() < limit,
        "Excel用のセルの{kind}は標準書式を含めてブック全体で{limit}種類までです。書式を統一してください"
    );
    list.push(s);
    Ok(list.len() - 1)
}
