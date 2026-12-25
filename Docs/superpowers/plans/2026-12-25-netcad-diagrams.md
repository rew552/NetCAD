# NetCAD の画面デザイン・図種・内部ネットワーク・配線表現の改善計画

> **実装担当者へ**　着手の依頼が届いた後に superpowers:executing-plans を使い、下の各課題のチェック欄に沿って進める。進捗と検証結果は実装に合わせて更新する。

**目標**　図面を広く使え、今の道具と編集対象を見失わない画面にする。別の担当者が、説明図から処理の順、物理図から両端の配線、論理図から VM の所属と経路を読み取り、同じ図を修正できるようにする。

**設計**　上部のモードで左側の道具と新規操作の初期値を変える。既存図面の見え方は保存したデータから決める。所属・物理線・論理線・利用先には既存の `Shape.parent`、`Link.relation`、`Endpoint` を使い、標準と自作の部品集は同じ読込経路を保つ。

**技術基盤**　Rust 2024、eframe / egui、JSON、UUID、描画用の `Scene` と DrawingML。基準は [ee51959](https://github.com/rew552/NetCAD/commit/ee5195993a67421253ad104513bace5851d2f7fa)。確認した対象は macOS arm64 の開発版。

**仕様**　[製品原則](../../01-product.md)・[画面](../../02-ui.md)・[キャンバス](../../03-canvas.md)・[論理](../../08-logical.md)・[物理](../../10-physical.md)・[パレット](../../11-palette.md)・[出力](../../13-export.md)・[言語と表示](../../17-nonfunctional.md)。画面の土台は修正版 A を採用。操作名と配置は担当章と [判断記録](../../decisions.md) に反映した。

## 共通条件

- 右での編集、セルと機器の併用、Excel 準拠のキー、任意の混在、未確定値、オフライン動作を維持。切替だけで既存線を変換せず、切替時に図を生成・非表示にせず、シート間同期もしない。
- 1 回で取り消したい操作は `Editor::apply` にまとめて渡す。失敗時は部分更新しない。外部の接続をコピーで勝手に増やさず、移動では端点 ID を保持。GUI・CLI・MCP の共通コマンドを使う。
- 今回は見本の前提と構造を検査する。利用者の図面に機種ごとの構成制限や設計判定を追加しない。VLAN、LAG、管理系の値は例示であり、運用上必須の値にしない。
- v1 図面の変換は対象外。図面 2、部品集 1 に対して追加項目の省略時、旧ビルドによる未知フィールド拒否、同一 ID かつ内容が異なる再取込を確認。保存契約を破る場合は変更前にバージョン方針を記録する。
- 検証には合成例だけを使い、個人の図面・設定を読み込まない。試験用の作業コピーは別のビルド先にする。

## レビューで外せない境界

1. 別のシートに未保存編集がある状態で作例を開いて閉じる。元のパス・ロック・復旧先・選択・Undo と編集中の文字を保つ。課題 1。
2. 左の定義 → 始点 → 終点だけで、VLAN 20 の論理接続と 10 GbE の物理配線を引ける。直前の線や選択中の機器は変わらない。切替時に検索語、未確定の線、物理プリセットが論理タブの次操作に残らない。課題 2。
3. 同じ表示名の PG が別ホストにある。ローカルの変更と共有 dPG の変更で波及先が異なる。課題 4・7。
4. 交差する 2 線、離れた 2 線、無関係な線を挟む 2 線、同色同番号の別 VLAN が重なる。課題 5・6。
5. 日本語・数字・回転ポートの文字、細い線、小型アイコンが縮小・白黒・Excel 再保存で識別できる。課題 3・8・9。
6. 現在の図種・シート、選択中の線、次に引く線、入力中の欄を、画面の広さや色に頼らず区別できる。実装前の画面案、課題 2・3・4・9。

## まず合意する作図例

同じ業務システムを 3 枚の独立したシートにする。次は比較用の架空データ。自動的な相互変換はしない。

| 読み手の問い | 図に載せるもの | この例で省くもの |
|---|---|---|
| 処理はどこを通るか | ラフ。利用者 → 入口 → Web → DB。システム境界、向き、必要な通信名 | ポート番号、NIC の本数、速度 |
| 何をどこへつなぐか | 物理。ESXi-01 の vmnic0 → ToR-A の Ethernet1/1、vmnic1 → ToR-B の Ethernet1/1。各 10 GbE、DAC を明記 | VM の所属、LUN の利用線。独立 ToR への 2 本を LAG と仮定しない |
| VM と管理のネットワークはどこか | 論理。業務 VM の vNIC → PG-業務（VLAN 20）、ホストの vmk0 → PG-管理（VLAN 10）。どちらも標準 vSwitch0 配下。上流へ出る候補、L3 の境界、ゲートウェイを明記 | シャーシ全ポート、パッチ盤、物理線の施工詳細 |

参照した [物理・論理の同一構成の作例](https://www.n-study.com/internetworking-overview/network-diagram/) と [Azure の概要図](https://learn.microsoft.com/en-us/azure/architecture/web-apps/app-service/architectures/basic-web-app) から、機器数と線の本数を図種間で無理にそろえない方針を採る。

## 実装前　アプリ全体のビジュアルデザイン

**採用した方針**　A 案のコンパクトなツールバーと左右ペインを使い、中央の作図領域を広く取る。左で選び、中央で描き、右で編集する。図面の白地、Excel のキー操作、図種とシートの独立性を保つ。以下の操作名と配置は修正案。

| 現行の入口 | A 案の修正案 | 操作の対象 |
|---|---|---|
| ファイル | 「新規」「開く」「保存」「Excel 出力」を上部に表示。各ボタンの横の矢印から作例・復旧、名前を付けて保存、PNG・SVG 出力を選ぶ | 文書。未保存・読取専用の表示とショートカットを保つ |
| 部品 | 左に「基本図形」「配線を引く」「機器を置く」「構成テンプレート」を直接表示。製品名や略称からも探せる | これから追加する要素。論理モードでは「論理線を引く」から VLAN を選ぶ |
| 書式 | 左の候補に「定義を登録・編集」を添える。通常の文字装飾はツールバー、選んだ線の速度・線種などは右で編集 | 繰り返し使う設定と、選択対象だけに適用する値を分ける |
| 一覧 | ツールバーの「シート内を検索」（⌘F / Ctrl+F）で左に検索結果を開く | 現在のシート。空欄で機器・配線・ポートなどを一覧表示し、行を選ぶと図上の対象と右の編集欄が連動 |

**登録してから使う例**　「業務、VLAN 20、192.0.2.0/24、破線」や「ストレージ用、25 GbE、DAC、実線」をこの文書に保存。登録しただけで既存の図面や現在の選択を変更しない。以後は候補を押し、始点と終点を指定すればよい。セグメントの名前・VLAN・サブネットはネットワーク定義として再利用する。複数機器を接続する帯は「共通 LAN（セグメント）」で配置する。

**使った後の変更**　右での個別変更は選択対象に限る。「別名で登録」は独立した定義を作る。使用中の定義自体を更新するときだけ参照シートと変更先を示し、明示的な確定後に参照先と凡例へ反映する。個別に指定した値は保つ。配線を引くたびの確認や、同じ値の線をまとめて変更する処理は設けない。

**参考にした操作**　[draw.io の検索処理](https://github.com/jgraph/drawio/blob/dev/src/main/webapp/js/grapheditor/Sidebar.js#L3228-L3277) と [選択に連動する設定欄](https://github.com/jgraph/drawio/blob/dev/src/main/webapp/js/grapheditor/Format.js#L400-L468) を参考に、配置候補とシート内の検索先を明示する。[yEd のパレット](https://yed.yworks.com/support/manual/palette.html) では線の作成と選択済み要素への適用が別操作。[GNS3 のポート選択](https://github.com/GNS3/gns3-gui/blob/master/gns3/graphics_view.py#L399-L438) から、始点を指定して終点を選ぶ間の仮線表示を取り入れる。[Visio の継承と個別指定](https://learn.microsoft.com/ja-jp/office/client-developer/visio/about-formulas) は NetCAD の既存の参照規則との比較に使う。各製品の固有のジェスチャーや接続制限は持ち込まない。

- [x] **画面の土台を選ぶ**　同じ物理配線図を使って A 案と B 案の操作見本を比較し、A 案を選択。図面の広さを保ちながら、操作名が必要な箇所を見直す。
- [x] **[現行版との比較](../../editor-check.md)**　同じ倍率・表示位置・選択で「10 GbE で vmnic0 から ToR-A へ配線」「選択した 1 本だけ速度を変更」「Esc で配線中止」「登録済みの配線を元に別の設定を保存」「シート内の ESXi-02 を探す」を試す。見える行列数、操作数、スクロール、誤適用を記録。初見の利用者評価は操作見本の動作確認と分ける。
- [x] **[画面見本](../../editor-check.md#4-モードの画面)**　採用理由と、ラフ・物理・論理・表の各画面を残す。現行 `src/ui/mod.rs` の初期値 1440×900 と最小値 900×600（論理ピクセル）で、空の状態と実際に編集する密度の両方を比べる。狭幅で省く操作名、まとめる低頻度操作、長い名称・数値の確認方法を示す。
- [x] **[共通の見本](../../editor-check.md#共通の操作状態)**　背景、文字、境界、選択、フォーカス、警告、エラーの色と役割を決める。見出し・本文・数値・補足の書体、太さ、行高、余白、枠、角、アイコンの寸法と線幅、クリックできる範囲を実寸で示す。ボタン、タブ、検索、一覧行、入力欄、メニューについて通常、ホバー、押下、選択、キーボードフォーカス、無効、エラーを該当する範囲で並べる。

| 適用箇所 | 画面で読み取れること | 確認に使う場面 |
|---|---|---|
| 上部、シート見出し、ステータスバー | 図種・道具・シート・倍率が別々に分かる | 横幅変更、長いシート名、複数シート |
| 左の作図ツール、上部の「シート内を検索」 | 新しく置く候補とシート上の既存の対象を見分けられる | 空欄、該当なし、同じ名前の機器、登録した VLAN 20、配線の検索 |
| 方眼、行列見出し、機器、配線 | セル範囲、選択済みの線、接続候補、仮線が区別できる | 既存線の上から別の配線を開始、配線の交差、IME 変換中 |
| 右のプロパティ | 名称・値・単位が対応し、どの対象を編集中か分かる | 選択なし、機器、実ポート、既存線、複数選択、読取専用 |
| メニュー、作例・部品管理、設定・確認ダイアログ、通知 | 対象、次の操作、取消方法が分かる | ポート追加、作例プレビュー、入力エラー、保存失敗、復旧 |

**実装に渡すもの**　比較結果、採用案の画面見本、共通の見本、上表の画面ごとの確認箇所。図面の VLAN や速度の色と、アプリの選択や警告の色を独立させる。図面の書式と座標を UI の外観変更で書き換えない。第 1 段階の作例画面から共通の見本を使い、第 2 段階で既存画面へ適用する。

## 工程と検証方法

試験名、関数名、引数は提案。既存の名前を変えること自体は目的にしない。各課題で先に試験を追加し、狙った失敗を確認してから実装する。全ての `cargo` はリポジトリ直下。以下の確認コマンドは実装時に実行する。

### 段階 1　作例を安全に試せるようにする

#### Task 1 — 1 枚のプレビューと独立した編集

対象は `src/sample.rs`、`src/sample/infrastructure.rs`、`src/main.rs`、`src/ui/{mod,files,bar,library,workspace,state,dialogs}.rs`、`src/ui/tests/catalog_ui.rs`、`tests/infrastructure.rs`。選択画面は `src/ui/dialogs/examples.rs` にまとめる。

- [x] `preview_preserves_workspace` を追加。`assert_eq!(app.edit().snapshot(), before)` と、選択・倍率・パス・復旧先・編集中の文字・取り消し可否を比較。`single_example_is_untitled` は `assert_eq!(copy.editor.doc().sheets.len(), 1)`、`assert!(copy.path.is_none())`。既存の「作例を開く」で 9 枚を期待する UI 試験は見本の選択経由に直し、SAS の端点確認は残す。
- [x] `cargo test --locked --bin netcad preview_preserves_workspace` で現行の文書切替を検出。編集中のウィンドウに対して `Next::Infrastructure` を実行しない。
- [x] `sample::example_sheet(key: &str) -> Result<Document>` を用意。選択された作例だけを新しい文書に構築し、全作例ブックは同じ構築関数を再利用。「開く」の横の矢印 →「作例を見る」に図種・読みどころ・実図の縮小表示を出す。Esc は閉じるだけ。テンプレート配置は既存の `PlacePart` に残す。
- [x] `open_example_window(key: &str) -> Result<()>` は同じ実行ファイルに既知の作例キーだけを渡す方式を先に試す。保存先なしの別ウィンドウで開き、親の復旧データを消さない。起動失敗時は元の図面を保ったまま理由を表示する。作例を開くために一時ファイルを原本扱いしない。
- [x] 上の 2 試験と `cargo test --locked --test infrastructure` を通す。白紙、保存済み、未保存、読取専用、別窓失敗を確認。Mac 実機で親の編集を続けられることを確認して独立コミット。

### 段階 2　画面全体のデザインを統一し、左から配線できるようにする

#### Task 2 — 用途に合わせて道具を出す

対象は `src/parts.rs`、`src/ui/{library,catalog,actions,bar,menus,state,workspace,keys}.rs`、`src/ui/canvas/input.rs`、`src/ui/{properties,properties/links,dialogs,dialogs/network}.rs`、`src/ui/tests/{catalog_ui,shortcuts}.rs`、`tests/{parts,network}.rs`、`resources/standard.ncadlib`、`resources/libraries/*.ncadlib`。

現行の `ee51959` で左の「書式」を使い、隔離した画面操作テストで確認した。空白セルを選んで「10GbE」を押すとポート間のドラッグはできるが、始点と終点を順にクリックするには上部「接続」が必要。「VLAN 20」を設定した定義も通常の「接続」では物理配線になる。直後に別の定義を押すと、選択中の線だけが変更され、次の線には前の定義が残る。`preset_section` と `connect` の両方を扱う。

- [x] `toolsets_follow_mode_without_editing`、`mode_does_not_leak_presets` を追加。`assert_eq!(app.edit().snapshot(), before)`、`assert_eq!(link.relation, Relation::Network)`、`assert!(link.preset.is_none())` を物理プリセット選択後の論理接続で確認。`cargo test --locked --bin netcad mode_` で従来の物理固定を検出。
- [x] 部品に任意の `uses: Vec<DiagramUse>`（`Rough / Physical / Logical`）と `template: bool` を提案。未分類の自作部品も検索とマイ部品から使える。機器組み立てと構成例を `shapes.len() > 1` だけで判定しない。同じ ID の依存部品は各ファイルで同じ内容にする。
- [x] `drawing_preset_starts_link` を追加し `cargo test --locked --bin netcad drawing_preset` で現状の失敗を確認。空白セル・機器・直前の線を選んだ各状態で、「配線を引く」「論理線を引く」または作図ツールの検索結果から候補を押す。上部や右側を操作せずに 2 点クリックとポート間ドラッグで確定し、両端の ID、`link.preset`、`link.relation`、実効属性を照合。「VLAN 20」は論理接続で VLAN ID 20、「10GbE」は物理配線で速度 10GbE、媒体は未指定。「業務系」だけなら VLAN 番号は空欄。
- [x] 左のネットワーク定義・物理リンクを押したら、選択状態によらず連続配線を開始。カーソル付近に種類・定義名を表示し、始点以降は仮線を示す。既存の機器や線には自動適用しない。既存線への適用は右で明示し、速度と VLAN を併記できる状態を保つ。共通書式、定義自体の編集、図形への明示適用を配線開始にしない。
- [x] 「新しく登録」「別名で登録」は `AddPreset`、既存定義の変更は `UpdatePreset` に分ける。左の候補を選ぶ操作、登録・編集の確定、右の個別変更をそれぞれ試験する。参照する 2 シート、凡例、個別指定、同じ値の別定義を用意し、更新・取消・Undo・保存再読込を確認。`cargo test --locked --offline --no-default-features --test network` を再実行。
- [x] 旧タブの表示に依存する `Panel::Styles`、`Panel::Objects` の遷移を点検。検索は空欄から開け、選択後は閉じても対象を保つ。作図用の検索語とシート検索を分け、従来の置換、Alt+F10、F6、IME、Esc、共通書式の登録・適用を保つ。SVG 追加、復旧、ガイド、終了など旧メニューから移す操作の到達経路も確認。
- [x] `primary_tools(mode: Mode) -> Vec<Tool>` と `default_link(mode: Mode, port_drag: bool) -> Option<Relation>` を UI 側に置く。明示した種類・定義を優先して `connect_as` に渡す。指定がない場合のみ実ポート起点のドラッグは物理、LAN 帯への通常接続は論理。通常の初期値はラフが `Kind::Arrow`、物理が `Physical`、論理が `Network`、表ではセルを優先。端点からの定義継承で明示した値を変更しない。
- [x] `drawing_preset_preserves_selection_targets` で 10GbE に続いて 25GbE を引き、1 本目と両端の機器は不変、Undo 1 回で 2 本目だけが消えることを確認。[D68](../../decisions.md) により、確定後は同じ定義で次の始点を待つ。Esc、別ツール・モード・シートへの切替で仮線と定義の選択を解除。キャンセルで図面・Undo 履歴が変わらず、次の機器や線にも定義が残らないことを検査する。
- [x] 基本図形の固定列、図種に合う道具、対応テンプレートの順にする。「セグメント」は「共通 LAN（セグメント）」とし、3 台が同じ帯へつながる例を添える。検索時は用途を優先しつつ `vmk`、`ESXi`、`Hyper-V` などの全体検索と製品別の直接配置を保つ。
- [x] 常設の管理行を外す。右クリックで「マイ部品に保存」、折りたたんだ「マイ部品」から「部品を取り込む」、管理画面のみで「選択した部品をファイルに保存」。製品ごとの一括書き出し導線は外す。自作の受け渡し、依存部品、重複 ID、取消、破損時の原本保護を維持する。
- [x] `cargo test --locked --bin netcad catalog_ui` と `cargo test --locked --test parts` を通す。3 タブの共通図形の座標、表の初期表示、IME 中の切替、右パネルの優先項目、見本を閉じた後のフォーカスを比べて独立コミット。

#### Task 3 — アプリ全体に共通の見た目を適用し、日本語と数字をそろえる

対象は `src/ui/{mod,theme,widgets,bar,library,properties,menus,dialogs}.rs`、`src/ui/properties/forms.rs`、`src/ui/canvas/{paint,overlay,inline}.rs`、`src/geometry.rs`、`src/render.rs`、`src/export/vector.rs`、`src/export/xlsx/drawing.rs`、`src/ui/{smoke,tests}.rs`、`tests/export.rs`。

- [x] `visual_states_at_window_sizes` を追加。`cargo test --locked --bin netcad visual_states` で各サイズの表示範囲とクリック位置を確認し、変更前の画面を保存。既存の `draw_ui` の描画サイズを試験ごとに指定できるようにし、左右パネルが切り替わる幅の前後でも、選択位置・フォーカス・有効な操作が失われないことを検査する。
- [x] `theme.rs` の色と文字設定、`widgets.rs` のボタンやタブを基点に共通の見本を反映する。ツールバー、左右の見出し・入力行、シート、ステータスバー、メニュー、ダイアログ、通知の順に適用。操作アイコンと機器記号の用途を分け、ウィンドウ幅を狭めたときのアイコンだけの操作に名前を示す。OS 標準のファイル選択は既存の動作を保つ。
- [x] 既存の VLAN 20 の線を選択して「10GbE」を押す。左の選択印とカーソル横の「物理配線 10GbE」、右の既存線の情報、端点の印を白黒でも照合。仮線と文字が接続先を隠さず、Esc または確定で一時表示が消え、図面の保存データと出力に混入しないことを確認する。

- [x] `mixed_script_labels` の比較行を「ポート 12」「VLAN 100 業務」「10 GbE」「vmnic0」「IOM B」「漢字Ａ1」に固定。通常・太字・回転・編集前後のフォント、ベースライン、行高、字面の中心、欠けを記録。現状は通常 UI で日本語がフォールバックになる。これだけで原因と決めない。
- [x] `cargo test --locked --test export mixed_script_labels` で行矩形とクリップの失敗を確認。画面固有のずれは同じ倍率の撮影で再現し、再現できない項目を合格にしない。
- [x] 既存 `fonts()` の選択順と太さ、共通の `text_lines`、入力欄の高さを一緒に見直す。日本語と英数字を同じ書体で描ける場合を優先し、代替時はフォント指標で補正。固定の数字だけの上下移動は避ける。ツールバー・左右欄・シートタブの余白、ホバー、フォーカスも合わせる。
- [x] 上記試験を再実行。標準幅と狭幅で共通の見本と実装を並べ、余白・見出し・選択表示・フォーカスを照合。図面ズーム 100％・150％で字切れやクリックずれがなく、セル・機器・回転ポートの編集確定時に行が跳ねないことを比較して独立コミット。

### 段階 3　最初の Mac 試作で画面デザインと ESXi の編集を確かめる

#### Task 4 — 仮想マシンを接続先付きで追加する

対象は `resources/libraries/VMware_vSphere.ncadlib`、`src/parts.rs`、`src/command/{mod,copy,structure}.rs`、`src/ui/catalog.rs`、`src/ui/properties/structure.rs`、`src/integration.rs`、`tests/{parts,structure,integration}.rs`、`src/ui/tests/catalog_ui.rs`。

- [x] `esxi_internal_paths` で上の標準構成を 2 回配置する。同名 PG の ID は `assert_ne!(pg_a, pg_b)`。VM の vNIC とホストの vmk0 の親、接続先、各 PG の VLAN、vmnic0/1 の割り当てを照合。`cargo test --locked --test parts esxi_internal_paths` で現在の VM 不在を検出。
- [x] 空の「ESXi ホスト」は単体として残し、検索最上位の「ESXi 内部ネットワーク」を VM・vNIC・VMkernel NIC・2 PG・vSwitch0・物理 NIC 付きで一括配置できるようにする。vNIC の親は VM、PG の親は vSwitch、vmk0 と vmnic はホスト所属。関係を枠の近さや線名で判定しない。
- [x] 「VM を追加」は vNIC を含む組み立て済み部品と接続先候補を表示。既存の `PlacePart` は貼付時に ID を振り直すので、同じ操作内で新 vNIC を参照できるようにする。`Command::PlacePartConnected { part: Box<parts::Part>, parent: Id, source: Id, target: Id }` を追加する案。`source` は定義内の vNIC、`target` は既存 PG。貼付時の新旧 ID 対応を再利用し、実在する端点を接続する。接続先未定の場合は既存の `PlacePart` のみ。部品名で分岐しない。
- [x] `add_vm_to_selected_pg_is_atomic` は 1 回の Undo 後に `assert_eq!(editor.doc(), &before)`。選択した PG が既に削除済み、ロック中、容量不足なら元の文書を保つ。GUI、CLI、MCP の結果と単体の部品集を取り込んだ場合を照合する。
- [x] `cargo test --locked --test parts --test structure --test integration`、`cargo test --locked --bin netcad catalog_ui` を通す。最初の Mac 試作で、白紙→配置→VM 追加→接続先を変更→Undo→保存再読込を確認して独立コミット。
- [x] 現行版・採用した画面案・Mac 試作を同じ図、倍率、選択で並べる。新規配線と既存線の編集で操作数、迷った箇所、誤操作を再比較し、画面案と違う点を記録する。**画面の読みやすさと内部ネットワークの手数を評価してから、製品別の横展開に進む。**

### 段階 4　線に意味を表示し、離れた線を正しく扱う

#### Task 5 — 速度、VLAN、トランクを読めるようにする

対象は `src/palette.rs`、`src/render.rs`、`src/render/shapes.rs`、`src/ui/{menus,dialogs}.rs`、`src/ui/dialogs/network.rs`、`src/ui/properties/links.rs`、`tests/{network,export}.rs`、`Docs/{08-logical,10-physical,12-legend}.md`。

- [x] `link_label_includes_meaning` は `assert!(label.contains("10 GbE"))`、`assert!(label.contains("VLAN 10, 20"))`。表示名しかない線には値を補完しない。同色・同番号で別定義の VLAN は区別する。`cargo test --locked --test network link_label` で無文字のタグを検出。
- [x] `link_label(doc: &Document, link: &Link) -> String` で実効属性と `trunk` の参照先から短い表示を作る。個別の名前・上書きを保持し、`show_details` の全備考連結と分ける。速度と VLAN を併記でき、論理線に物理情報を捏造しない。利用関係にはプロトコルと対象名を優先。
- [x] 「トランクを設定」は 1 本の接続について VLAN 定義を選択・変更・解除する。選択前後のラベルを比較できるようにする。グループを作らない。長い一覧は連続範囲または図上の対応記号と完全な凡例で提示し、同一 VLAN 番号でも違う定義をまとめない。
- [x] 長い直線区間から候補を探し、機器・他ラベル・交点を避ける。余白が足りないときは短い記号と引き出しを使う。凡例未配置で対応情報を消さない。`cargo test --locked --test network --test export` と白黒出力で検査して独立コミット。

#### Task 6 — LAG とチーミングの所属を配置に合わせて示す

対象は `src/ui/{menus,dialogs}.rs`、`src/ui/properties/links.rs`、`src/model.rs`、`src/command/{network,objects}.rs`、`src/render.rs`、`src/render/shapes.rs`、`src/ui/canvas/{input,overlay}.rs`、`src/sample/infrastructure.rs`、`tests/{network,export}.rs`。

- [x] `bundle_marks_follow_members` に平行、直交、遠距離、短い共通部、他線の割込みを与える。`x=4,40`、`y=3〜15` の縦線では `assert_eq!(labels.len(), 2)`、中央に囲み 0、`assert_eq!(routes_after, routes_before)`。`cargo test --locked --test network bundle_marks` で現在の 5×2 セル中央配置を検出。
- [x] `Shape.members` を所属の正本とし、`bundle_marks(sheet: &Sheet, group: &Shape) -> Vec<Frame>` の候補を画面・当たり判定・出力で共有する。全メンバーが近接して並走し、他線や機器がない短い区間だけ小さな囲み。それ以外は各線に同じグループ名を置く。表示を増やしてもグループ ID は 1 個。作例の固定座標も廃止する。
- [x] 自動位置と利用者による手動位置を区別する。再配線時に自動位置だけ再計算。いずれのラベルからでも全所属線を強調し、同じ右欄で追加・解除する。所属が 2 本未満になったら解除し、残った線は保つ。LAG 参加でトランク、LACP、合計帯域を自動確定しない。
- [x] `cargo test --locked --test network --test export`。手動経由点、削除→Undo、複数所属、保存再読込、同じ図を出力したときの所属とラベルを確認して独立コミット。

### 段階 5　製品別部品・見本・アイコンを見直す

#### Task 7 — 共有構造と製品ごとの差を守る

対象は `resources/libraries/{VMware_vSphere,Microsoft_Hyper-V,NetApp_ONTAP}.ncadlib`、`src/sample/infrastructure.rs`、`src/ui/properties/{structure,links}.rs`、`tests/{parts,infrastructure}.rs`、`src/ui/tests/catalog_ui.rs`。

- [x] `shared_vds_host_mapping` は 2 ホストから同じ dPG を参照し、片側の vmnic 割当変更後も `assert_eq!(host_a_after, host_a_before)`。共有先の改名、片側だけの切断を照合。`cargo test --locked --test infrastructure shared_vds` でホストの外枠に直接つながる現状を検出。
- [x] [vDS](https://developer.broadcom.com/xapis/vsphere-web-services-api/latest/vim.DistributedVirtualSwitch.html) は共有構造とホスト別の uplink 割当を区別する。管理用 vCenter を通信経路に描かない。VM が同一ホスト内で通信するだけの場合、必ず外部を通る線にしない。
- [x] [Hyper-V](https://learn.microsoft.com/ja-jp/windows-server/virtualization/hyper-v/plan/plan-hyper-v-networking-in-windows-server) の vNIC を VM 所属にする。外部は管理 OS の共有・SET の有無を分ける。内部は VM と管理 OS、プライベートは VM のみ。各見本で物理 uplink と管理側の有無を検査する。
- [x] [ONTAP](https://docs.netapp.com/us-en/ontap/networking/networking_components_of_a_cluster_overview.html) の NAS LIF は SVM 所属、ホームと現在のノード・ポートを別々に示す。VLAN、ifgrp、物理ポート、NFS/SMB の共有、FC/iSCSI の利用関係を用途に応じ分ける。[SAS 棚の配線](https://docs.netapp.com/ja-jp/ontap-systems/sas3/install-cabling-rules.html) では機種・IOM・ポート番号と省略範囲を添える。
- [x] `cargo test --locked --test parts --test infrastructure` と GUI 試験を再実行。重複名・同梱部品の単独取込・独立した自作部品でも製品別コードを足さず同じ操作ができることを確認して独立コミット。

#### Task 8 — 見本の全数検査と記号の更新

対象は `resources/standard.ncadlib`、`resources/libraries/*.ncadlib`、`src/render/icons.rs`、`src/ui/library.rs`、`src/sample/infrastructure.rs`、`examples/infrastructure.rs`、`tests/{parts,infrastructure,export}.rs`、`Docs/{06-shapes,parts}.md`。

- [x] `examples_convey_declared_purpose` で用途・機器・親子関係・端点・値・例外を照合。`symbol` から輪郭を取り出し、同じ大きさと色で `assert_ne!(physical_outline, virtual_outline)` を確認。`cargo test --locked --test parts --test infrastructure` で未分類、名前だけの速度・VLAN、混在例を検出。
- [x] 現行の 21 構成・9 作例を一つずつ確認。VPN と SAN は物理／論理に分割。サーバーや棚は組立機器、負荷分散とバックアップは概要へ。スタックの配線、ラックの電源系統、HA と上流の冗長性、NFS の公開名とパスを検証。機種条件や省略範囲を説明できない箇所は完成見本に含めない。
- [x] 物理スイッチのポート列、仮想スイッチの分岐、ホスト内の VM、ストレージ筐体と棚のベイ、論理ボリューム・LUN・データストアの記号を見分けられるようにする。一覧と作図と出力で共用し、白黒・縮小時は名称も併用。外部ベンダーの素材を流用しない。
- [x] 上記試験と `cargo test --locked --test export` を通す。各例について第三者が説明・配線・経路の該当する問いに答えられることを確認。分割後の件数だけをテストの合否にしない。見本とアイコンは個別にレビューしてコミット。

### 段階 6　出力と実際の作業で判定する

#### Task 9 — 端末ごとの受け入れ

対象は `src/ui/smoke.rs`、`tests/{scale,export}.rs`、`tests/validate/ExcelCheck.cs`、`tests/verify_package.py`、`scripts/package.py`、`Docs/{13-export,18-testing,windows-check,development}.md`。重複する試験条件と配布時の件数は全作例生成元と整合させる。

- [x] `export_preserves_visible_identifiers` で `assert!(visible_labels.is_subset(&exported_labels))` 相当を構造化データで検査。PNG は描画結果、SVG と XLSX は文字・線・グループも確認する。色だけで意味が消える現行例を先に記録する。
- [x] [既存の検証手順](../../development.md)で次を通し、失敗と無視を記録。負荷試験は 100 台・200 リンクと作例集で再測定し、文字やラベルの再配置による回帰を確認する。

```sh
cargo fmt --check
cargo clippy --locked --offline --all-targets --all-features -- -D warnings
cargo test --locked --offline --all-targets --all-features
cargo test --locked --offline --all-targets --no-default-features
cargo test --locked --offline --release --no-default-features --test scale -- --test-threads=1 --nocapture
NETCAD_TEST_OUTPUT=target/diagram-review-01 cargo run --locked --offline --release --features ui-test --bin netcad
```

- [x] 画面試験の出力先は未作成名にする。実装前の表を使い、4 モード、狭幅、後から追加した機器・配線・ダイアログまで共通の見本と突き合わせる。ウィンドウの寸法、OS の表示倍率、図面ズームを区別して記録する。画面だけに出す選択枠・仮線は出力と保存再読込後の図面に含めない。
- [x] [Mac の操作比較](../../editor-check.md#実際の操作)で 3 図の作成、VM 追加、遠い 2 線の LAG 変更、作例の試用を行い、手数、時間、迷った箇所と誤接続を現行版と同条件で記録。操作ツールの時間と初見の人の作業時間は区別する。
- [ ] 初見の利用者の作業時間と誤読率は別途計測する。初見の別担当者には図だけで両端、VLAN、LAG、業務と管理の違いを答えてもらい、誤読箇所を修正する。
- [x] [実機確認](../../windows-check.md)に沿って Windows の DPI・日本語 IME、Excel の警告、文字位置、回転、線・ラベルの個別編集、保存再読込を判定。XML 検査と実機合否を分ける。端末がなければ未検証と明記する。テスト済みの Mac 試作と記録をまとめて最終レビューに回す。

[実施結果](../../verification-editor.md)　全 6 段階の実装と Mac 実機の確認を実施。最終確認で見つかった問題を修正し、通常版・最適化版で各 255 件の試験が成功した。出力の構造検査と第三者による図だけの読解（AI）を別々に記録。Windows 実機、デスクトップ Excel、初見の人による評価は未検証。
