# ビルドと検証

すべてリポジトリ直下から実行する。初回は依存関係を取得する。通常の作図・編集・エクスポートには開発用ツールも外部接続も不要。

## Rust

Rust 2024のプロジェクト。検証環境はRust / Cargo 1.100.1、macOS 27.3 arm64、Apple M6。MacではCommand Line Tools、WindowsのMSVCを使う場合はC++用ビルドツールとWindows SDKが必要。日本語の表示にはOSの日本語フォントを使用する。

```sh
cargo fetch --locked
cargo fmt --check
cargo clippy --locked --offline --all-targets --all-features -- -D warnings
cargo test --locked --offline --all-targets --all-features
cargo test --locked --offline --all-targets --no-default-features
cargo test --locked --offline --release --no-default-features --test scale -- --test-threads=1 --nocapture
cargo build --locked --offline --release --bins
cargo run --locked --offline --release --bin netcad
```

`--no-default-features` では画面ライブラリを使わずにコア、保存・出力、CLI、MCPのテストができる。通常版は `desktop` を使用。ウィンドウの起動確認は別に行う。Mac では次のコマンドで 208 場面を描画し、初回 UI 処理、スクロール、移動、改名、ズームを含む更新間隔を測定できる。出力ディレクトリには**まだ存在しない名前**を指定する。

```sh
NETCAD_TEST_OUTPUT=target/ui-check cargo run --locked --offline --release --features ui-test --bin netcad
```

画面 114～121 ではトランクと VRF・SVI、配線の待機中と入力中、定義の登録を確認する。122 は許可 VLAN 10 件、123～127 は 5 マス間隔の SVI と独立した枠、128～130 はスイッチと LUN の情報、部品の候補。131～133 は小画面の罫線メニューとホームのフォント選択を確認する。134～135 は同じポートを下面と右面に追加する前の外形と警告を比較する。136～140 はホームのテンプレートと VLAN の複数登録、141～148 は貼り付け形式、VLAN と速度の管理、サイズ選択、コピー通知、外部の表を確認する。149～151 は最小画面のセル右クリックメニュー、機器選択時の貼り付け案内、塗りつぶしの「その他の色」を確認する。152～155 は配線上の速度と VLAN を一括で隠した物理図・論理図、配線選択中の右ペインと最小幅の表示を確認する。156～159 は最小幅で物理・論理の配線欄と右上の「NW定義」から開く各タブ、160～161 は参照中の定義の変更と新規行の確認、162～165 は候補と配線中の表示、166～170 は空の表、タブ切り替えと両タブの登録確認を検証する。171～174 は Excel のシート選択、欠番があるポート行のプレビュー、個別の接続規格の確認、連続配線での仮線取消を検証する。175 はシートに戻ったときの選択と位置、176 は暫定経路の枝と端点の印、177 は文書内の定義の使用数とシート名、178～179 は物理配線の入力候補の検索と展開、180 は個別のケーブル番号と備考を確認する。181～184 は大規模な図の更新を測る。比較用の `trunk*.ncad` も出力する。

185～186 は [ibisOffice でコピーした架空のポート表](../tests/fixtures/ibis-office.html)と[対応する文字列](../tests/fixtures/excel.rs)を Mac の試験専用ペーストボードに置く。通常貼り付けと取り消し、形式の選択、書式付き貼り付けを確認し、`Excel-Paste.ncad` を保存して再読込し、`Excel-Paste.xlsx` を出力する。HTML の字句解析は画面版のみで html5gum 0.9.2（MIT）を使用する。

187～193 はホームの初期表示、論理テンプレートの製品選択、部品集、物理と論理の「種類で探す」からの移動、テンプレートのプレビュー、900 × 600 の部品集の製品選択を確認する。194～195 は汎用で「運用・開発」「拠点・設備」への移動、196～197 は 900 × 600 のアイコンで `MPLS`、標準幅の機器で `VPN GW` を検索したときの候補を確認する。198～203 はアイコン集、AWS と Azure の切り替え、オブジェクトストレージの横断検索、NSX と全角の OCI を確認する。204～207 は 900 × 600 の Catalyst、Nexus のスパインとリーフを置いた図、NetApp の製品ファミリー、Windows の検索を確認する。205 では Fabric.ncad を再読込し、Fabric.xlsx も出力する。

[画面試験](../src/ui/smoke.rs)は白紙と合成例だけを使用し、実図面や他アプリの画面を読み取らない。Mac では専用のペーストボードで同じ文字の再コピーと書式の保持も確認する。図種ごとの初期表示と編集時の画面は [4 モードの画面](editor-check.md#4-モードの画面)で確認できる。`NETCAD_TEST_OUTPUT` を設定していないと通常起動になる。配布物にこの試験機能は含まれない。

## 基本図形の見本

```sh
NETCAD_TEST_OUTPUT=target/shapes cargo test --locked --offline --no-default-features --test export every_gallery
```

空の出力先に追加図形 181 点を並べた `gallery.ncad`、`gallery.png`、`gallery.xlsx` を生成する。輪郭の曲線処理には従来から推移的に含まれていた kurbo 0.11.3（Apache-2.0 OR MIT）を直接使う。同梱のライセンス通知で確認できる。XLSX は下記の Open XML 検査と[実機確認](windows-check.md)を分ける。

## XLSXと描画の再現

[独立検証](../probes/README.md)は技術比較用。本体から試料を再生成するには次の手順を使用する。生成先は新しいディレクトリにする。

```sh
cargo run --locked --offline --no-default-features --example draw -- target/normal-check
cargo run --locked --offline --no-default-features --example acceptance -- target/ports-check
cargo run --locked --offline --no-default-features --example infrastructure -- target/infra-check
cargo run --locked --offline --no-default-features --example rough -- target/rough-check
NETCAD_TEST_OUTPUT=target/symbols cargo test --locked --offline --no-default-features --test export -- symbols_are_distinct vendor_
```

汎用の `rough` は [9 構成と 9 つのアイコン一覧](rough-icons.md)を 18 シートの `Rough.ncad` に保存し、読み直して同じ内容であることを検査する。`Rough.xlsx` と各シートの PNG・SVG も生成する。`symbols_are_distinct` と `vendor_symbols` は白黒で 16、22、24、32、94 px の見本を出力する。

通常例と四面・48ポートの検証例が、それぞれ編集用 .ncad、XLSX、シート別PNGで作られる。通常例にはSVGも含む。追加の14シート作例には Infrastructure.ncad、Infrastructure.xlsx、Modules.ncadlib、各シートのPNGとSVGが含まれる。Templates.ncad と Templates.xlsx には汎用の構成テンプレート全 18 種が 1 シートずつ入る。作例とテンプレートの PNG・SVG を開き、[図の狙い](parts.md)と照合する。次のオプション検査は.NET 10 SDK、Microsoft Open XML SDK 3.3.0、[ibisOffice 0.8.13](https://github.com/ibisjp/ibis-office/tree/v0.8.13) を使用した。ibisOfficeは実行ファイルの場所を指定する。

```sh
dotnet restore tests/validate/Validate.csproj --locked-mode
dotnet build tests/validate/Validate.csproj --no-restore -warnaserror
validator=tests/validate/bin/Debug/net10.0/Validate.dll
ibis=/Applications/ibisOffice.app/Contents/MacOS/ibisOffice
dotnet "$validator" target/normal-check/NetCAD.xlsx target/ports-check/Port-Test.xlsx target/infra-check/Infrastructure.xlsx target/infra-check/Templates.xlsx target/rough-check/Rough.xlsx
dotnet "$validator" --edit-sample target/infra-check/Infrastructure.xlsx target/infra-check/Edited.xlsx
python3 tests/ibis_roundtrip.py target/normal-check/NetCAD.xlsx --binary "$ibis" --validator "$validator"
python3 tests/ibis_roundtrip.py target/ports-check/Port-Test.xlsx --binary "$ibis" --validator "$validator"
python3 tests/ibis_roundtrip.py target/rough-check/Rough.xlsx --binary "$ibis" --validator "$validator"
python3 tests/ibis_roundtrip.py --paste target/ui-check/Excel-Paste.xlsx --binary "$ibis" --validator "$validator"
```

`--edit-sample` は Open XML SDK で「増設・分岐」の本体と内部のカード、ポート、凡例、配線ラベルを編集し、別ファイルに保存して再読込する。Windows 版 Excel の動作確認は [実機手順](windows-check.md) を使う。

[再保存試験](../tests/ibis_roundtrip.py)は合成例専用。試料のコピーを一時ディレクトリに作り、ibisOfficeのローカルMCPをそのディレクトリに限定する。機器グループの移動、文字・塗り・線・セル編集、再保存と座標照合を行う。Rough.xlsx ではすべてのアイコンの図柄を 1 か所ずつ塗り替え、再保存後もグループ、絵の経路、接続が保たれることを確認する。外部の表用の `--paste` は Mac 版 ibisOffice 0.8.14 で F4 を編集し、保存・再読込後の値、書式、結合と数式の有無を調べる。[#6 の受け入れ範囲](18-testing.md#外部の表の書式の取り込み)と[製品全体の Windows 版 Excel の検証](windows-check.md)を区別する。

## 外部操作

[CLIとMCP](cli.md)で同じ[コマンド例](../examples/commands.json)を使用する。Python 3.12の仮想環境に `mcp==1.30.0` と `jsonschema==4.26.0` を用意すると、公式クライアントで初期化、スキーマ検査、ツール7種の実行を確認できる。

```sh
python tests/mcp_client.py target/release/netcad-cli
```

## 配布用ZIP

[パッケージ作成](../scripts/package.py)はPython 3.9以降の標準ライブラリ、Rustのリリースビルド、OSのリソース作成ツールを使用する。Cargoの依存関係を取得してから実行する。ホストOSでは次のように作成する。WindowsのMSVC環境では `rc.exe` を使える開発用シェルを使用する。

```sh
python3 scripts/package.py
```

Windows x64のクロスビルドではLLVM-MinGW 20261215の `bin` をPATHに追加した。Rustターゲットが必要。Macで実行した設定は次のとおり。

```sh
rustup target add x86_64-pc-windows-gnullvm
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang
export CC_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang
export AR_x86_64_pc_windows_gnullvm=llvm-ar
python3 scripts/package.py --target x86_64-pc-windows-gnullvm
```

`dist` にZIPとSHA-256を作成する。テスト用の実行ファイルとの入れ替わりを避けるため、配布用バイナリは専用の出力先（既定で `target/portable`）から取得する。Mac版はアドホック署名、Windows版は署名なし。検証用であり公開用署名・公証は実施しない。WindowsのMSVCビルドは未検証。

同梱の製品別部品集を追加するときは、エクスポートした単独で読み込める `.ncadlib` を [resources/libraries](../resources/libraries) に置く。ファイル名の `_` を空白に置き換えたものが表示名になる。[ビルド処理](../build.rs)で実行ファイルに取り込み、ZIP には同じファイルを `samples/libraries/` に収録する。共通部品の ID が一致するときは内容も一致させる。`cargo test --locked --test parts` で依存する定義・同一 ID の不一致・単独取込・再取込・配置を確認する。利用者による通常の部品追加には再ビルド不要。

[第三者通知](../scripts/notices.py)はターゲットごとの実行時依存、使用素材、Rust標準ライブラリ、該当する場合はMinGWランタイムの帰属・文面を収集する。[ZIP検査](../tests/verify_package.py)はチェックサム、アーキテクチャ、GUI・コンソール種別、アイコン、試料、ライセンス、ローカルパスの混入を確認する。Pythonはアサーションを有効にして使う。

```sh
python3 tests/verify_package.py dist/NetCAD-0.5.0-windows-x64.zip dist/NetCAD-0.5.0-macos-arm64.zip
```

## Mac用の読み取り専用DMG

macOS 27.3では検査済みのMac用ZIPから次の手順で作成した。作業用フォルダーは同期対象外の一時領域を使う。新しいファイル名で実行する。DMGにはZIPの中の `NetCAD` フォルダーの内容を展開した状態で収録する。同梱ガイドのZIP展開は不要。

```sh
(
  set -e
  work=$(mktemp -d /private/tmp/netcad-dmg.XXXXXXXX)
  base=NetCAD-0.5.0-macos-arm64
  image="$PWD/dist/$base.dmg"
  test ! -e "$image"
  (cd dist && shasum -a 256 -c "$base.zip.sha256")
  unzip -q "dist/$base.zip" -d "$work"
  codesign --verify --strict "$work/NetCAD/NetCAD.app"
  codesign --verify --strict "$work/NetCAD/netcad-cli"
  diskutil image create from --format UDZO --volumeName 'NetCAD 0.5.0' "$work/NetCAD" "$image"
  mkdir "$work/mounted"
  diskutil image attach --readOnly --nobrowse --mountPoint "$work/mounted" "$image"
  trap 'diskutil eject "$work/mounted"' EXIT
  codesign --verify --strict "$work/mounted/NetCAD.app"
  codesign --verify --strict "$work/mounted/netcad-cli"
  (cd dist && shasum -a 256 "$base.dmg" > "$base.dmg.sha256")
)
```

アプリとCLIのアドホック署名を検査する。開発者IDによる署名、Appleの公証や別の端末での実行許可はこの手順では確認できない。

[0.2.0の検証記録](verification-0.2.0.md)と[以前の試験](18-testing.md#開発時の検証記録)を分けて参照する。
