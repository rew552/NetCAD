//! A clipboard table is a bounded style overlay on the TSV, never a source
//! of cell values. No DOM, URL resolution, script or formula interpretation.
use html5gum::{DefaultEmitter, StartTag, Token, Tokenizer};
use netcad::*;
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

mod css;
#[cfg(test)]
mod tests;

pub(super) const MAX_HTML: usize = 2 * 1024 * 1024;
const MISMATCH: &str = "文字と書式の範囲が一致しないため、書式を使えません。";
const INVALID: &str = "表の書式を読み取れませんでした。";

pub(in crate::ui) struct Table {
    pub data: Fragment,
    pub omitted: String,
}

fn decode(raw: &[u8]) -> Result<Cow<'_, str>> {
    ensure!(raw.len() <= MAX_HTML, "書式データが 2 MiB を超えています。");
    if let [a, b, rest @ ..] = raw
        && matches!((*a, *b), (0xff, 0xfe) | (0xfe, 0xff))
    {
        let (pairs, tail) = rest.as_chunks::<2>();
        ensure!(tail.is_empty(), "{INVALID}");
        let decode_unit = if *a == 0xff {
            u16::from_le_bytes
        } else {
            u16::from_be_bytes
        };
        let units = pairs.iter().copied().map(decode_unit).collect::<Vec<_>>();
        return String::from_utf16(&units)
            .map(Cow::Owned)
            .map_err(|_| Error::invalid(INVALID));
    }
    // GlobalSize may include padding after the CF_HTML terminator.
    let bytes = raw.split(|b| *b == 0).next().unwrap_or_default();
    std::str::from_utf8(bytes)
        .map(Cow::Borrowed)
        .map_err(|_| Error::invalid(INVALID))
}

// Keep the context for Excel's class definitions. CF_HTML uses byte offsets
// from the beginning of the header, not UTF-16 units or character positions.
fn context(input: &str) -> Option<(&str, Range<usize>)> {
    if !input.starts_with("Version:") {
        return Some((input, 0..input.len()));
    }
    let header = input.split_once('<')?.0;
    let field = |key: &str| {
        header
            .split(['\r', '\n'])
            .find_map(|line| line.strip_prefix(key))
            .map(str::trim)
    };
    let first = field("StartFragment:")?.parse::<usize>().ok()?;
    let last = field("EndFragment:")?.parse::<usize>().ok()?;
    let (start, end) = match (field("StartHTML:")?, field("EndHTML:")?) {
        ("-1", "-1") => (first, last),
        (s, e) => (s.parse::<usize>().ok()?, e.parse::<usize>().ok()?),
    };
    if start > first || first >= last || last > end || input.get(first..last).is_none() {
        return None;
    }
    Some((input.get(start..end)?, first - start..last - start))
}

fn attr<'a>(tag: &'a StartTag<usize>, name: &[u8]) -> Option<&'a str> {
    std::str::from_utf8(tag.attributes.get(name)?).ok()
}

fn span(tag: &StartTag<usize>, name: &[u8], remaining: usize) -> Result<usize> {
    let n = attr(tag, name)
        .unwrap_or("1")
        .trim()
        .parse::<usize>()
        .unwrap_or(0);
    ensure!(n > 0 && n <= remaining, "{MISMATCH}");
    Ok(n)
}

const MAX_GRID: usize = 16_384;

#[derive(Default)]
struct Grid {
    // Row-major. Covered positions have no independent value.
    slots: BTreeMap<(usize, usize), (Option<String>, Style)>,
    width: usize,
    row: usize,
    col: usize,
    merges: Vec<Rect>,
}

impl Grid {
    fn insert(&mut self, tag: &StartTag<usize>, value: String, style: Style) -> Result<()> {
        let y = self.row;
        while self.slots.contains_key(&(y, self.col)) {
            self.col += 1;
        }
        let x = self.col;
        let cols = span(tag, b"colspan", MAX_GRID - x)?;
        let rows = span(tag, b"rowspan", MAX_GRID - y)?;
        self.width = self.width.max(x + cols);
        ensure!(
            self.width * (y + rows) <= MAX_GRID,
            "書式の取り込みは 16,384 セルまでです。"
        );
        if cols > 1 || rows > 1 {
            ensure!(
                self.merges.len() < 256,
                "取り込める結合範囲は 256 件までです。"
            );
            self.merges
                .push(rect(x as i32, y as i32, cols as i32, rows as i32));
        }
        let mut value = Some(value);
        for j in y..y + rows {
            for i in x..x + cols {
                let mut style = style.clone();
                // Merged outlines live on perimeter cells in NetCAD and XLSX.
                if let Some(mask) = style.borders {
                    let edge = u8::from(j == y)
                        | (u8::from(i + 1 == x + cols) << 1)
                        | (u8::from(j + 1 == y + rows) << 2)
                        | (u8::from(i == x) << 3);
                    style.borders = Some(mask & edge);
                }
                ensure!(
                    self.slots.insert((j, i), (value.take(), style)).is_none(),
                    "{MISMATCH}"
                );
            }
        }
        self.col += cols;
        Ok(())
    }

    // ibisOffice 0.8.14 writes tabs and newlines *inside* fields without
    // quoting them. Only supply the missing quotes if every byte, including
    // the unoccupied positions of merges, matches the complete plain text.
    fn recover_boundaries(&self, text: &mut String) {
        let mut plain = String::new();
        let mut quoted = String::new();
        for (&(_, x), (value, _)) in &self.slots {
            let value = value.as_deref().unwrap_or("");
            let sep = if x + 1 == self.width { '\n' } else { '\t' };
            plain.push_str(value);
            plain.push(sep);
            quoted.push_str(&tsv::quote(value));
            quoted.push(sep);
        }
        if plain == *text && quoted.len() <= tsv::MAX_BYTES {
            *text = quoted;
        }
    }

    fn with_text(self, text: &str, omitted: BTreeSet<&'static str>) -> Result<Box<Table>> {
        let rows = tsv::parse(text)?;
        ensure!(
            self.row == rows.len() && rows.iter().all(|r| r.len() == self.width),
            "{MISMATCH}"
        );
        let mut sheet = Sheet::new("表");
        sheet.merges = self.merges;
        let mut styled = false;
        for (((y, x), (value, style)), text) in
            self.slots.into_iter().zip(rows.into_iter().flatten())
        {
            ensure!(value.is_some() || text.is_empty(), "{MISMATCH}");
            let has_style = style != Style::default();
            styled |= has_style;
            if has_style || !text.is_empty() {
                sheet.cells.push(Cell {
                    at: pt(x as i32, y as i32),
                    style,
                    text,
                });
            }
        }
        ensure!(styled, "取り込めるセル書式がありません。");
        Ok(Box::new(Table {
            data: Fragment {
                area: rect(0, 0, self.width as i32, self.row as i32),
                with_cells: true,
                content: sheet,
            },
            omitted: omitted.into_iter().collect::<Vec<_>>().join("、"),
        }))
    }
}

pub(super) fn parse(raw: &[u8], text: &mut String, styles: bool) -> Result<Option<Box<Table>>> {
    let decoded = decode(raw)?;
    let (html, fragment) = context(&decoded).ok_or_else(|| Error::invalid(INVALID))?;
    if !styles && !html.contains("ibisOffice") {
        return Ok(None);
    }
    let mut emitter = DefaultEmitter::<usize>::new_with_span();
    // Script and style contents must not introduce table tags.
    emitter.naively_switch_states(true);
    let mut rules = css::Rules::default();
    let mut omitted = BTreeSet::new();
    let mut grid = Grid::default();
    let (mut in_table, mut done, mut in_row, mut in_css, mut ibis) =
        (false, false, false, false, false);
    let mut cell = None;
    let mut value = String::new();
    for token in Tokenizer::new_with_emitter(html, emitter) {
        match token.map_err(|_| Error::invalid(INVALID))? {
            Token::StartTag(tag) => match tag.name.as_slice() {
                b"meta"
                    if !in_table
                        && attr(&tag, b"name")
                            .is_some_and(|n| n.eq_ignore_ascii_case("generator"))
                        && attr(&tag, b"content") == Some("ibisOffice") =>
                {
                    ibis = true
                }
                b"style" if !in_table && !done => in_css = true,
                b"table" => {
                    ensure!(
                        !in_table && !done,
                        "複数の表や入れ子の表の書式は使えません。"
                    );
                    in_table = true;
                }
                b"tr" if fragment.contains(&tag.span.start) => {
                    ensure!(in_table && !in_row && grid.row < MAX_GRID, "{MISMATCH}");
                    in_row = true;
                    grid.col = 0;
                }
                b"td" | b"th" if fragment.contains(&tag.span.start) => {
                    ensure!(in_row && cell.is_none(), "{MISMATCH}");
                    cell = Some(tag);
                }
                b"br" if cell.is_some() && ibis => value.push('\n'),
                b"a" if cell.is_some() && attr(&tag, b"href").is_some() => {
                    omitted.insert("リンク先");
                }
                b"img" | b"object" | b"svg" => {
                    omitted.insert("画像・図形");
                }
                b"font" | b"b" | b"u" | b"i" | b"strong" | b"span" if cell.is_some() => {
                    omitted.insert("文字単位の装飾");
                }
                _ => {}
            },
            Token::String(s) if in_css && styles => {
                rules.add(std::str::from_utf8(&s).map_err(|_| Error::invalid(INVALID))?)?
            }
            Token::String(s) if cell.is_some() && ibis => {
                value.push_str(std::str::from_utf8(&s).map_err(|_| Error::invalid(INVALID))?)
            }
            Token::EndTag(tag) => match tag.name.as_slice() {
                b"style" => in_css = false,
                b"td" | b"th" if in_row => {
                    let start = cell.take().ok_or_else(|| Error::invalid(MISMATCH))?;
                    ensure!(start.name == tag.name, "{MISMATCH}");
                    let style = if styles {
                        rules.cell(&start, &mut omitted)?
                    } else {
                        Style::default()
                    };
                    grid.insert(&start, std::mem::take(&mut value), style)?;
                }
                b"tr" if in_row => {
                    ensure!(cell.is_none(), "{MISMATCH}");
                    grid.row += 1;
                    in_row = false;
                }
                b"table" => {
                    ensure!(in_table && !in_row, "{MISMATCH}");
                    in_table = false;
                    done = true;
                }
                _ => {}
            },
            _ => {}
        }
    }
    ensure!(done && !in_table && !in_css, "{INVALID}");
    ensure!(
        grid.width > 0
            && grid.slots.len() == grid.width * grid.row
            && grid.slots.keys().all(|&(y, _)| y < grid.row),
        "{MISMATCH}"
    );
    if ibis {
        grid.recover_boundaries(text);
    }
    if styles {
        grid.with_text(text, omitted).map(Some)
    } else {
        Ok(None)
    }
}
