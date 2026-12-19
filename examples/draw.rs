//! Generate original test artifacts in a new, isolated directory.
use netcad::*;
use std::path::PathBuf;
fn main() -> Result<()> {
    let dir = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or_else(|| Error::invalid("出力ディレクトリを指定してください"))?,
    );
    std::fs::create_dir(&dir)?;
    let doc = sample::example()?;
    storage::Lease::acquire(&dir.join("NetCAD.ncad"))?.save(&doc, None)?;
    for i in 0..doc.sheets.len() {
        for kind in ["svg", "png"] {
            export::write(&dir.join(format!("sheet-{}.{kind}", i + 1)), &doc, i)?;
        }
    }
    for msg in export::write(&dir.join("NetCAD.xlsx"), &doc, 0)? {
        println!("{msg}");
    }
    Ok(())
}
