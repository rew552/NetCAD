# NetCAD

**Excelより速く、迷わず、綺麗にネットワーク構成図を描く。**

NetCADは日本語のネットワーク構成図エディターです。方眼の上で表と図形を一緒に編集し、機器・ポート名・線・凡例を受け取った人が修正できるXLSXを作成します。作図・保存・出力はローカルで完結し、Office、アカウント、ネット接続は不要です。

**[NetCAD v0.1.0](https://github.com/rew552/NetCAD/releases/tag/v0.1.0)**　[Windows x64 用 ZIP](https://github.com/rew552/NetCAD/releases/download/v0.1.0/NetCAD-0.1.0-windows-x64.zip) · [Appleシリコン搭載Mac用 DMG](https://github.com/rew552/NetCAD/releases/download/v0.1.0/NetCAD-0.1.0-macos-arm64.dmg) · [Mac用 ZIP](https://github.com/rew552/NetCAD/releases/download/v0.1.0/NetCAD-0.1.0-macos-arm64.zip)

![NetCADで物理構成図のコアスイッチを選択した画面。右側で各面のポートを設定できます。](Docs/media/editor.png)

**初回リリースの検証範囲**　Appleシリコン搭載Macで作図・保存・復旧・出力を確認しました。Windows版はクロスビルド済みです。Windows 11での起動・日本語IME・高DPI表示、Windows版Excelで開いたときの修復警告の有無と再編集は[実機での確認](Docs/windows-check.md)が残っています。Windows版は未署名、Mac版はアドホック署名のみで未公証です。OSや組織の設定によっては起動できない場合があります。

## 最初の図を描く

1. WindowsではZIPを展開して `NetCAD\netcad.exe` を起動します。Appleシリコン搭載MacではDMGを開き、中の `NetCAD.app` を起動します。Mac用ZIPを使う場合は展開して `NetCAD/NetCAD.app` を開きます。
2. 「ファイル」→「サンプルを開く」で物理構成、論理構成、作業メモの3シートを試せます。白紙から始めるときは上部の「物理構成図」を選びます。
3. 「機器」を選んで方眼をクリックし、F2で名前を変更します。右の「ポート」で「＋ 追加」を押し、面・接頭辞・開始番号・個数を指定します。もう1台を配置し、片方のポートからもう片方へドラッグして配線します。
4. セルに文字を入力したり、Excelから表を貼り付けたりできます。文字の確定はEnter、セル内改行はAlt+Enter、取り消しはCtrl+Z。F1で操作ガイドを開けます。
5. Ctrl+S（MacではCommand+S）で編集用の **.ncad** を保存します。DMGは読み取り専用のため、保存先はディスクイメージの外を選びます。「Excel 出力」で全シートのXLSX、「ファイル」から表示中シートのPNG・SVGを出力できます。

[同梱する操作ガイド](Docs/portable.txt)には保存・復旧とサンプルの説明があります。

## できること

- **図と表**　ラフ、論理構成図、物理構成図、表の切り替え。セル結合・罫線・書式、範囲のコピー・移動・展開、行列の挿入・削除、整列、検索・置換。
- **配線**　四面のポート、直交・直線配線、障害物の回避と手動調整、LAG、チーミング、ブレークアウト。機器の移動に接続先が追従します。
- **論理構成**　セグメント、VLANのトランクタグ、文書内のスタイル定義、図から作る凡例。機器・配線の属性を一覧から検索できます。
- **外部操作**　[CLI・MCP](Docs/cli.md)から保存済み図面の確認・編集・出力ができます。[サンプルJSON](examples/commands.json)で2台の機器を接続できます。

## Excelとのやり取り

出力例をダウンロードできます。 [物理構成・論理構成・作業メモ](https://github.com/rew552/NetCAD/releases/download/v0.1.0/NetCAD.xlsx) · [四面配置・48ポート・分岐配線](https://github.com/rew552/NetCAD/releases/download/v0.1.0/Port-Test.xlsx)

グリッドはExcelのセル、機器とポートはグループ内の図形と文字、配線はコネクタ・線分として出力します。複雑な配線は線分に分かれるため、Excelで機器を移動した後に経路の調整が必要な場合があります。利用者が追加したSVGはXLSXではPNGに変換します。

Excelからの貼り付けはタブ区切りの文字列に対応します。数式に見える値も文字列です。任意の既存ブックの読み込み、数式の計算、Excelで行った変更の逆取り込みは対象外です。編集を続けるときは .ncad を使ってください。

## ソースから実行

Rustと各OSのネイティブ開発環境を用意します。動作確認に使ったRustは1.100.1です。

```sh
cargo run --locked --bin netcad
cargo test --locked --all-targets --all-features
cargo run --locked --bin netcad-cli -- --help
```

- [ビルド・テスト・ZIPとDMGの作成](Docs/development.md)
- [仕様書索引](Docs/README.md)と[製品概要](Docs/01-product.md)
- [実装上の判断記録](Docs/decisions.md)と[技術構成](Docs/15-architecture.md)
- [検証結果・未検証の項目](Docs/18-testing.md#開発時の検証記録)
- [開発エージェント向けルール](AGENTS.md)

## ライセンス

Apache License 2.0 (Apache-2.0)。詳細は [LICENSE](LICENSE) および [第17章](Docs/17-nonfunctional.md) を参照してください。第三者の依存・素材については個別のライセンスに従います。
