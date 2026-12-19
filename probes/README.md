# 独立検証

本体はこのフォルダを参照しない。各手順はリポジトリ直下から実行する。図面は試験用の固定値だけを使用する。

```sh
cargo build --locked --manifest-path probes/gpui/Cargo.toml --features gpui/runtime_shaders
cargo run --locked --manifest-path probes/Cargo.toml --features window --bin window
cargo test --locked --manifest-path probes/Cargo.toml --features window
cargo run --locked --manifest-path probes/Cargo.toml --bin workbook -- target/check
python3 probes/check.py target/check
dotnet restore tests/validate --locked-mode
dotnet run --no-restore --project tests/validate -- target/check/cells.xlsx target/check/drawing.xlsx
python3 tests/ibis_roundtrip.py target/check/drawing.xlsx --binary /Applications/ibisOffice.app/Contents/MacOS/ibisOffice
```

1. GPUIは最小画面。macOSでXcodeのMetalコンパイラがない場合は上記の実行時コンパイルを使用する。
2. 比較画面で入力欄と日本語、回転文字、方眼のクリックとドラッグを確認する。環境変数 NETCAD_PROBE_ONCE で初期描画後に終了する。
3. workbookはセルのみと図形付きの2ファイルを生成。前者で文字列、罫線と結合、後者で線・機器・ポートとグループを確認する。Open XML SDK検査は.NET 10を使用。ibisOffice検査は一時ディレクトリ内の複製で線・セルを編集し、別名保存後の全図形の座標を比較する。いずれも製品の実行には不要。
4. 実機での判定は[第18章](../Docs/18-testing.md)を参照する。固定図のエクスポートは製品のルーティングや統合編集の試験を兼ねない。
