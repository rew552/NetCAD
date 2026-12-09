# NetCAD プロトタイプ

Windows 版 Chrome でこのフォルダーの **index.html** を直接開く。アカウント、サーバー、パッケージのインストールは不要。PoC の実施順序と判定は[第18章](../Docs/18-testing.md#今回の-poc-結果)を参照。

## 作図、保存、再読込、XLSX 出力

1. **サンプル**を押すと、スイッチ 1 台、サーバー 2 台、ストレージ 1 台、ポート、配線、凡例とセル文字を持つ合成図面が開く。**新規**で空のシートから始められる。
2. 空のセルを選び、機器の種類を選択して**選択セルに追加**を押す。機器中央をドラッグして移動し、**元に戻す**と**やり直す**を試す。機器やポート、凡例、セルはダブルクリックまたは F2 で編集できる。
3. **配線**で始点と終点のポートを選ぶ。ポート区画から別のポート区画へドラッグしても配線できる。空の交点は自由端点になる。直交配線の線を選択して**経由点**を押すと、グリッド上の 1 点を手動指定できる。橙色の線は障害物回避または引き出しに失敗した暫定経路を示す。
4. **保存**で UTF-8 JSON の .ncad をダウンロードする。**開く**でダウンロードしたファイルを選び、配置と配線を確認する。
5. **XLSX 出力**で Excel 用ファイルをダウンロードする。Windows 版 Excel での確認は下記の手順に従う。

空のセルからドラッグすると矩形範囲を選択できる。Ctrl+C／Ctrl+V でセルを TSV としてコピーできる。同じページ内の貼り付けでは、範囲に完全に含まれる機器と内部配線もコピーされる。**セル結合**または**行・列**で変更し、Undo で元に戻せる。

画面と XLSX は同じ描画モデルから位置、寸法、文字、接続経路を受け取る。保存先の選択や上書きの扱いはブラウザーに従う。PoC の保存形式は単一シートの試験スキーマで、製品のスキーマには未採用。ブラウザーのダウンロードを利用しているため、第14章の原子的な上書きと復旧は別途検証が必要。

## P01 の再現手順

Windows x64 の開発端末に Rust と MSVC のビルド環境を用意する。バージョン、機能解決、輸入 DLL を記録する。以下は Visual Studio Developer PowerShell でこのフォルダーから実行する。

```powershell
rustc -Vv
cargo -V
cargo fmt --manifest-path p01/Cargo.toml --check
cargo tree --manifest-path p01/Cargo.toml -e features
cargo build --manifest-path p01/Cargo.toml --release --target x86_64-pc-windows-msvc
dumpbin /DEPENDENTS p01/target/x86_64-pc-windows-msvc/release/netcad-p01.exe
```

- 機器の枠をドラッグしてグリッド吸着を確認する。機器上の入力欄で日本語の候補表示、未確定文字、確定・取消、別アプリとのコピー・貼り付けを試す。
- 開発端末からクリーンな Windows 11 x64 に EXE をコピーし、一般ユーザーでネットワークを切断した状態で起動する。単体で不足する場合は、配布条件を確認した依存 DLL を含むフォルダーで再試験する。
- 表示スケール 100% と 150% 以上それぞれで、初回／再起動から初描画までの時間とドラッグ応答を記録する。ウィンドウの移動・サイズ変更、GPU 制約下と VDI は環境別に記録する。
- 検証候補は GPUI 0.2.2 と入力部品の gpui-component 0.5.1。GPUI の直接依存で既定機能を無効化している。部品経由の有効機能と配布条件は解決済みの依存ツリーで確認する。[GPUI パッケージ](https://docs.rs/crate/gpui/0.2.2) · [gpui-component パッケージ](https://docs.rs/crate/gpui-component/0.5.1)

## P03 と P05 の Excel 検証

PowerShell でこのフォルダーから実行する。生成物は output に書き込む。

```powershell
node p03.js output
.\check-xlsx.ps1 output\p03-native.xlsx
.\check-xlsx.ps1 output\p03-cells.xlsx -CellsOnly

# オプションの Rust ZIP パッケージング経路
cargo fmt --manifest-path p03-rust/Cargo.toml --check
cargo run --manifest-path p03-rust/Cargo.toml -- output/parts output/p03-rust.xlsx
.\check-xlsx.ps1 output\p03-rust.xlsx

node --test model.test.js
node browser-test.js "$env:ProgramFiles\Google\Chrome\Application\chrome.exe" output\browser
.\check-xlsx.ps1 output\browser\netcad-poc.xlsx -Sheets 1 -MinimumGroups 5
```

ブラウザーテストには Node.js 24 と Chrome が必要。毎回空の出力フォルダーを指定する。Chrome の一時プロファイルを起動し、画面のボタン、マウス操作、キーボード入力とファイル入力を使う。XLSX、再保存後の NCAD、画面キャプチャを生成する。

- **p03-cells.xlsx** はセル、結合、罫線だけを持つ対照。**p03-native.xlsx** は同じセルに、2 グループの機器、個別編集できるポート文字と共有境界、直線・直交の配線、LAG の囲み、VLAN タグと凡例を追加した例。
- Node.js の経路はシート XML、DrawingML と ZIP を生成する。Rust CLI は同じ構造の生成済みパーツを別の ZIP 実装で包む比較用。Rust のみでの DrawingML 生成、既存セル用ライブラリとの比較は未実施。
- アンカーは A1 を原点とする twoCellAnchor。1 セル相当は 24 CSS px、22.86 万 EMU、行高 18 pt、列幅 3.43 を暫定値とした。日本語フォントは Yu Gothic、グループ配下の座標はグループ原点を基準とする。リンクを機器の背面に置く。直線比較ケースのみ機器グループ内の接続 ID を設定し、直交経路は線分単位のコネクタに分解する。[TwoCellAnchor](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.drawing.spreadsheet.twocellanchor?view=openxml-3.0.1)

Windows 版 Excel で以下を実施して、Excel のバージョン、修復警告、成功・失敗、必要なら画面を記録する。

1. p03-native.xlsx と画面から出力した netcad-poc.xlsx を開き、修復警告の有無、グリッド寸法、上下面の回転文字、文字切れと描画順を確認する。p03-cells.xlsx も開き、結合と罫線を比較する。
2. 機器をグループ単位で動かし、ポート区画と文字が追従することを確認する。グループ内の機器名・ポート名・境界線の書式を個別に編集する。
3. 直線コネクタと分割した直交線を移動、色変更する。機器移動時の接続追従を比較する。接続 ID のあるケースは p03-native.xlsx の斜めのコネクタ。
4. セル、LAG の枠、VLAN タグ、凡例を編集し、別名保存して閉じ、開き直す。セルの =1+1 が文字列として残ることを確認する。画面からの出力では、その図面に含まれる要素で同じ確認を行う。

## 検証範囲

- キャンバスは 40×28 セル。行列操作で上限を超える編集は拒否する。範囲コピーは同じページ内の操作を対象とする。セル内改行は TSV で運べる。画像・外部参照は扱わない。
- 上下左右に配置できるポートと手動経由点付きの直交経路、障害物回避の探索を小規模に検証する。LAG の見た目は P03 の合成 XLSX に含む。リンクへの意味的な LAG 所属・リサイズと、1:4／1:8 のブレークアウト、並列線の間隔確保、48 ポート級、100 機器・200 リンクの性能評価は今後の P04 検証に残る。
- Excel 内での連動・文字表示の制約はアプリ実機で確認する。XML 構文とパッケージの検査結果は[第18章](../Docs/18-testing.md#今回の-poc-結果)に記録した。
