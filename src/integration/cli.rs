use super::*;
use std::{
    ffi::OsString,
    io::{self, Read, Write},
    process::ExitCode,
};

const USAGE: &str = "NetCAD 0.1.0
  netcad [図面.ncad]
  netcad-cli new|sample 図面.ncad
  netcad-cli inspect 図面.ncad [--summary]
  netcad-cli search 図面.ncad 検索語
  netcad-cli apply 図面.ncad --revision SHA256 コマンド.json|-
  netcad-cli export 図面.ncad 出力.xlsx|出力.svg|出力.png [--sheet 番号]
  netcad-cli schema
  netcad-cli mcp --root 作業フォルダー
シート番号は1から。XLSXは全シート。新規作成・出力先には未使用の名前を指定してください。";

pub fn run(args: Vec<OsString>) -> ExitCode {
    let stdout = io::stdout();
    let mut out = stdout.lock();
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        let _ = writeln!(out, "{USAGE}");
        return ExitCode::SUCCESS;
    }
    let result = dispatch(&args, &mut out);
    let (response, code) = match result {
        Ok(Some(v)) => (v, ExitCode::SUCCESS),
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => (json!({"error":e}), ExitCode::FAILURE),
    };
    if serde_json::to_writer(&mut out, &response).is_err() || writeln!(out).is_err() {
        return ExitCode::FAILURE;
    }
    code
}
fn dispatch(args: &[OsString], out: &mut impl Write) -> Result<Option<Value>> {
    let arg = |i: usize| {
        args[i]
            .to_str()
            .ok_or_else(|| Error::invalid("引数の文字コードが不正です"))
    };
    let path = |i: usize| Path::new(&args[i]);
    let output = match (arg(0)?, args.len()) {
        ("--version", 1) => json!({"name":"NetCAD","version":env!("CARGO_PKG_VERSION")}),
        ("schema", 1) => schema(),
        ("mcp", 3) if args[1] == "--root" => {
            mcp::serve(path(2), io::stdin().lock(), out)?;
            return Ok(None);
        }
        ("new" | "sample", 2) => create(path(1), args[0] == "sample")?,
        ("inspect", 2) => inspect(path(1), false)?,
        ("inspect", 3) if args[2] == "--summary" => inspect(path(1), true)?,
        ("search", 3) => find(path(1), arg(2)?)?,
        ("apply", 5) if args[2] == "--revision" => {
            let bytes = if args[4] == "-" {
                let mut bytes = vec![];
                io::stdin()
                    .take(MAX_DOCUMENT as u64 + 1)
                    .read_to_end(&mut bytes)?;
                ensure!(bytes.len() <= MAX_DOCUMENT, "入力が大きすぎます");
                bytes
            } else {
                storage::bounded_read(path(4), MAX_DOCUMENT)?
            };
            let commands: Vec<Command> = serde_json::from_slice(&bytes)?;
            apply(path(1), arg(3)?, &commands)?
        }
        ("export", 3) => export_file(path(1), path(2), 1)?,
        ("export", 5) if args[3] == "--sheet" => export_file(
            path(1),
            path(2),
            arg(4)?
                .parse()
                .map_err(|_| Error::invalid("シート番号が不正です"))?,
        )?,
        _ => return Err(Error::new("usage", USAGE)),
    };
    Ok(Some(output))
}
