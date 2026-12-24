//! Produce editable demo files and one clean SVG and PNG per sheet.
use netcad::*;
use std::path::PathBuf;
fn main() -> Result<()> {
    let dir = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or_else(|| Error::invalid("新しい出力先を指定してください"))?,
    );
    std::fs::create_dir(&dir)?;
    let doc = sample::infrastructure()?;
    let drawing = dir.join("Infrastructure.ncad");
    storage::Lease::acquire(&drawing)?.save(&doc, None)?;
    let (read, _) = storage::read(&drawing)?;
    ensure!(doc == read, "再読込で構成が変わりました");
    for (i, s) in read.sheets.iter().enumerate() {
        println!(
            "{}  {} 機器・図形  {} 接続  {} 分岐",
            s.name,
            s.shapes.len(),
            s.links.len(),
            s.breakouts.len()
        );
        for l in s.links.iter().filter(|l| l.route.unresolved) {
            eprintln!(
                "暫定経路  {}  {:?}  {:?}",
                l.name, l.relation, l.route.points
            );
        }
        for kind in ["svg", "png"] {
            export::write(&dir.join(format!("sheet-{:02}.{kind}", i + 1)), &read, i)?;
        }
    }
    for msg in export::write(&dir.join("Infrastructure.xlsx"), &read, 0)? {
        println!("{msg}");
    }
    // Build two reusable custom assemblies through the same capture path as the UI.
    let mut library = parts::Library::standard()?;
    write_templates(&dir, &library)?;
    let expansion = &read.sheets[2];
    let chassis = expansion.shapes.iter().find(|s| s.container).unwrap();
    let mut switch = parts::Part::capture(
        &read,
        expansion.id,
        &[chassis.id],
        "増設カード付きスイッチ",
        "構成例",
    )?;
    switch.additions = library
        .get(chassis.part.unwrap())
        .unwrap()
        .additions
        .clone();
    switch.aliases = vec!["シャーシ".into(), "モジュール".into()];
    let sas = &read.sheets[8];
    let units = sas
        .shapes
        .iter()
        .filter(|s| s.kind == Kind::Device && s.parent.is_none())
        .map(|s| s.id)
        .collect::<Vec<_>>();
    let mut stack = parts::Part::capture(
        &read,
        sas.id,
        &units,
        "DS224C シェルフ 3 段と SAS 配線",
        "構成例",
    )?;
    stack.aliases = vec!["IOM".into(), "SAS".into()];
    library = parts::Bundled::load()?.all;
    let ids = [switch.id(), stack.id()];
    library.parts.extend([switch, stack]);
    let package = library.subset(&ids)?;
    storage::create_output(&dir.join("Modules.ncadlib"), &package.encode()?)?;
    let received = parts::Library::read(&dir.join("Modules.ncadlib"))?;
    ensure!(package == received, "部品集の再読込に失敗しました");
    Ok(())
}

// Build a browsable workbook using exactly the definitions offered by the
// generic template filter. Each sheet can be edited without any library files.
fn write_templates(dir: &std::path::Path, library: &parts::Library) -> Result<()> {
    let mut e = Editor::new();
    for (index, p) in library.parts.iter().filter(|p| p.is_template()).enumerate() {
        let name = p.name().to_owned();
        let sheet = if index == 0 {
            Command::RenameSheet {
                id: e.sheet().id,
                name,
            }
        } else {
            Command::AddSheet { name }
        };
        e.apply(&[
            sheet,
            Command::PlacePart {
                part: Box::new(p.clone()),
                at: Some(pt(2, 2)),
                parent: None,
            },
        ])?;
        ensure!(
            e.sheet().links.iter().all(|l| !l.route.unresolved),
            "{} の配線を確認してください",
            p.name()
        );
    }
    let file = dir.join("Templates.ncad");
    storage::Lease::acquire(&file)?.save(e.doc(), None)?;
    let (doc, _) = storage::read(&file)?;
    ensure!(e.doc() == &doc, "テンプレートの再読込に失敗しました");
    for (index, sheet) in doc.sheets.iter().enumerate() {
        println!("template-{:02}  {}", index + 1, sheet.name);
        for kind in ["svg", "png"] {
            export::write(
                &dir.join(format!("template-{:02}.{kind}", index + 1)),
                &doc,
                index,
            )?;
        }
    }
    export::write(&dir.join("Templates.xlsx"), &doc, 0)?;
    Ok(())
}
