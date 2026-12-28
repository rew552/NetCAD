//! Spreadsheet text clipboard, including quoted newlines and doubled quotes.
use crate::*;
pub const MAX_BYTES: usize = 8 * 1024 * 1024;

pub fn parse(input: &str) -> Result<Vec<Vec<String>>> {
    ensure!(
        input.len() <= MAX_BYTES,
        "貼り付けデータは8 MiB以下にしてください"
    );
    let mut chars = input.chars().peekable();
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let (mut quoted, mut after_quote, mut cells) = (false, false, 0usize);
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    quoted = false;
                    after_quote = true;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        if matches!(c, '\t' | '\r' | '\n') {
            row.push(std::mem::take(&mut field));
            after_quote = false;
            cells += 1;
            ensure!(cells <= MAX_CELLS, "貼り付け範囲が大きすぎます");
            if c != '\t' {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                rows.push(std::mem::take(&mut row));
            }
        } else {
            ensure!(!after_quote, "TSV の引用符の後に不正な文字があります");
            if c == '"' && field.is_empty() {
                quoted = true;
            } else {
                field.push(c);
            }
        }
    }
    ensure!(!quoted, "TSV の引用符が閉じていません");
    if rows.is_empty() || !row.is_empty() || !field.is_empty() || after_quote {
        row.push(field);
        rows.push(row);
    }
    let w = rows.iter().map(Vec::len).max().unwrap_or(0);
    ensure!(
        w <= COLS as usize && w * rows.len() <= MAX_CELLS,
        "貼り付け範囲が大きすぎます"
    );
    Ok(rows)
}
pub fn quote(s: &str) -> String {
    if s.contains(['\n', '\r', '\t', '"']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_owned()
    }
}
impl Sheet {
    pub fn tsv(&self, range: Rect) -> Result<String> {
        let _ = range.cells()?;
        let mut output = String::new();
        for y in range.y..range.bottom() {
            if y > range.y {
                output.push_str("\r\n");
            }
            for x in range.x..range.right() {
                if x > range.x {
                    output.push('\t');
                }
                if let Some(cell) = self.cell(pt(x, y)) {
                    output.push_str(&quote(&cell.text));
                }
            }
        }
        // Spreadsheet readers treat a trailing newline as a row terminator.
        // Terminate a final empty field too, including a single blank cell.
        if range.w == 1 && (output.is_empty() || output.ends_with("\r\n")) {
            output.push_str("\r\n");
        }
        Ok(output)
    }
}
