mod vector;
mod xlsx;
use crate::{render::render, *};
use std::path::Path;
pub use vector::{png, raster, svg};
pub use xlsx::{xlsx, xlsx_sheets};

#[derive(Debug)]
pub struct Output {
    pub bytes: Vec<u8>,
    pub warnings: Vec<String>,
}

pub fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
        .replace('\r', "&#13;")
}
pub fn generate(doc: &Document, index: usize, kind: &str) -> Result<Output> {
    doc.validate()?;
    if kind == "xlsx" {
        return xlsx(doc);
    }
    let sheet = doc
        .sheets
        .get(index)
        .ok_or_else(|| Error::invalid("出力するシートが存在しません"))?;
    let scene = render(sheet, doc);
    let bytes = match kind {
        "svg" => svg(&scene, doc)?.into_bytes(),
        "png" => png(&scene, doc)?,
        _ => return Err(Error::invalid("出力形式は xlsx / svg / png のいずれかです")),
    };
    let mut warnings = vec![];
    if scene.items.iter().any(|i| i.unresolved) {
        warnings.push("暫定経路を含みます。元の図で配線を確認してください".into());
    }
    Ok(Output { bytes, warnings })
}
pub fn write(path: &Path, doc: &Document, index: usize) -> Result<Vec<String>> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let output = generate(doc, index, &ext)?;
    storage::write_output(path, &output.bytes)?;
    Ok(output.warnings)
}
