//! Synthetic NetCAD port table copied from ibisOffice 0.8.14 on macOS.
//! Its plain text has 12 columns, a literal line break and a final LF.
pub fn clipboard() -> (String, &'static str) {
    let text = [
        ["ポート対応表", "", ""],
        ["番号", "接続先", "VLAN"],
        ["0012", "西棟", "100"],
        ["0013", "管理\n東棟", ""],
        ["", "", ""],
        ["0014", "予備", "=1+1"],
    ]
    .map(|row| {
        row.into_iter()
            .flat_map(|v| [v, "", "", ""])
            .collect::<Vec<_>>()
            .join("\t")
    })
    .join("\n");
    (text + "\n", include_str!("ibis-office.html"))
}
