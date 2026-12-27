# NetCAD

NetCAD は、方眼上にインフラ構成図と表を一緒に描ける日本語のデスクトップアプリです。機器の中にカードや仮想スイッチを追加し、共有先と物理配線を別々にたどれます。作図、保存、Excel・PNG・SVG 出力はすべてローカルで動作します。Office、アカウント、ネット接続は不要です。

**[NetCAD v0.5.0](https://github.com/rew552/NetCAD/releases/tag/v0.5.0)**　[Windows x64 用 ZIP](https://github.com/rew552/NetCAD/releases/download/v0.5.0/NetCAD-0.5.0-windows-x64.zip) · [Apple シリコン搭載 Mac 用 DMG](https://github.com/rew552/NetCAD/releases/download/v0.5.0/NetCAD-0.5.0-macos-arm64.dmg) · [Mac 用 ZIP](https://github.com/rew552/NetCAD/releases/download/v0.5.0/NetCAD-0.5.0-macos-arm64.zip)

> [!IMPORTANT]
> **v0.4.0 と図面を共有する場合**　「配線ラベル」をオフにしたシートがあると、v0.4.0 では図面を開けません。共有用のコピーは全シートで「配線ラベル」をオンにして保存してください。
>
> v0.5.0 は v0.4.0 と同じく、図面 `.ncad` の形式 3、部品集 `.ncadlib` の形式 2 を使用します。以前のテスト版を含め、旧形式の読み込み・変換・旧版向け保存には対応していません。[v0.1.0](https://github.com/rew552/NetCAD/releases/tag/v0.1.0) の図面を編集する場合は v0.1.0 をお使いください。

![物理構成図のコアスイッチを選択。左にポートごとの接続先と空き状況、右にポートの配置と編集操作](Docs/media/component-ports.png)

**Excel 出力の作例**　[インフラ構成図 14 シート](https://github.com/rew552/NetCAD/releases/download/v0.5.0/Infrastructure.xlsx) · [汎用テンプレート 18 種](https://github.com/rew552/NetCAD/releases/download/v0.5.0/Templates.xlsx) · [ポートと分岐配線](https://github.com/rew552/NetCAD/releases/download/v0.5.0/Port-Test.xlsx) · [物理・論理構成図と作業メモ](https://github.com/rew552/NetCAD/releases/download/v0.5.0/NetCAD.xlsx)

Mac 版はアドホック署名で未公証、Windows 版は未署名です。Windows 11 実機での起動・日本語入力・高 DPI 表示と、デスクトップ版 Excel での修復警告の有無や再編集は未検証です。[検証結果と実機での確認項目](Docs/18-testing.md#050-の確認状況)を参照してください。

## 最初の図を描く

1. ZIP を展開し、Windows では `NetCAD/netcad.exe`、Apple シリコン搭載 Mac では `NetCAD/NetCAD.app` を起動します。Mac の読み取り専用 DMG からも実行できます。
2. 上部の「オプション」→「作例を見る」で縮小図を確認し、1 枚だけ別ウィンドウで試せます。白紙から始めるなら「物理構成図」で左に `モジュール` と入力し、「モジュール式スイッチ」を方眼にドラッグします。
3. 機器を選ぶと、右に編集欄が開きます。[「部品を追加」](Docs/media/component-switch.png)で「8ポート増設カード」を選びます。同じメニューでタブの切り替えや、部品名・製品名での検索ができます。カードだけを編集するときはカード名、全体を移動するときは本体の見出しをつかみます。
4. 左の検索を消して別のスイッチを置きます。**左の「物理配線」で「線を引く」を選び、始点と終点を順にクリック**します。[速度・媒体を選択](Docs/media/physical-picker.png)から「10GbE」などを選ぶと、そのまま配線を始められます。同じ速度で続けるには次の 2 ポートを選びます。ポート間のドラッグも使えます。**配線中も、線をドラッグすると経路を調整、線の途中をクリックするとその位置に接続**できます。黒丸がついた接続点は元の線に追従します。Esc で配線を終了すると、最後の線の接続先、速度、媒体を右側で変更できます。共有ネットワークやデータストアは機器の「接続する」で指定します。
5. F2 で機器名やセルを編集します。[ホーム](Docs/media/table-empty.png)では左に基本図形・お気に入り・構成テンプレート、右にセルの編集欄が開きます。行と列の挿入・削除は右クリックまたは Ctrl+プラス / Ctrl+マイナスで行います。他のタブでは ⌘1 / Ctrl+1 で開けます。編集用の `.ncad` は ⌘S / Ctrl+S で保存します。[ファイル](Docs/media/file-menu.png) →「Excel に出力…」で XLSX を作成できます。開発版では全シート（初期値）、現在のシート、任意の複数シートから選べます。PNG と SVG は現在のシートが対象です。

**論理配線を描く**　「論理構成図」の左で「線を引く」を選びます。[左の入力欄](Docs/media/logical-tools.png)はすべて任意です。作図中の設定を再利用するには、[用途・VLANを選択](Docs/media/logical-picker.png)から選びます。例えば用途に「監視」だけ、VLAN ID に `310` だけ、または両方を入力できます。初期設定は実線です。[線の色](Docs/media/line-color.png)と実線・破線・太線を選べます。始点と終点をクリックするか、機器の間をドラッグします。未指定なら 1 本で終了します。どれか 1 つでも指定すると、同じ条件で続けて描けます。Esc か「線を引く」をもう一度押すと選択に戻ります。

**凡例を確認する**　右上の[凡例を挿入](Docs/media/legend-hover.png)にマウスを重ねると、現在のシートの見本が出ます。クリックして表示する行や並び方を選び、「配置場所を選ぶ」を押して図面に置きます。

**機器や配線をまとめて削除する**　上部の「オブジェクト選択」を選び、空白からドラッグして対象全体を囲みます。Backspace または Delete で削除できます。Esc で「セル選択」に戻ります。一度だけ囲む場合は Option（Windows は Alt）を押しながらドラッグします。

**位置を揃えてコピーする**　選択ツールで機器や線を ⌘ / Ctrl を押しながらドラッグします。Shift を加えると縦・横どちらかに揃います。線だけを ⌘C → ⌘V で貼り付けることもできます。元の配線はそのまま残り、コピー対象に含まれない接続先は複製した線から外れます。

**配線の設定を追加・編集する**　右上の [NW定義](Docs/media/definitions.png) を開き、[物理配線](Docs/media/physical-new.png)と[論理配線](Docs/media/network-new.png)をタブで切り替えます。速度・媒体や用途・VLAN ID を 1 行ずつ入力し、「＋ 行を追加」で複数の設定を登録できます。タブを切り替えても入力内容は残ります。

**複数の線をまとめて変更する**　同じ表の[使用中の行](Docs/media/network-edit.png)を変えると、このシートで同じ設定を使う線が変わります。「文書に登録」にチェックを入れると他のシートでも使えます。「登録済み」の行を変えると、その定義を参照する全シートに反映されます。[変更前と変更後](Docs/media/network-review.png)を確認して「変更を適用」を押します。両タブの変更を 1 回の Undo で戻せます。

**配線の表示をすっきりさせる**　右下の「配線ラベル」をオフにすると、そのシートの速度・媒体、VLAN ID・IP セグメントが配線上から消えます。凡例、手入力した線名、端点の IP は残ります。表示はシートごとに保存され、Excel・PNG・SVG にも反映されます。オンに戻すと、各線の表示設定に戻ります。

**配線を直す**　機器の面につないだ線を選び、左右または上下へドラッグするか矢印キーで動かします。物理ポートにつないだ端はそのままで、カギ線の途中をずらせます。1 本だけなら線を選び、右で[物理配線](Docs/media/wire-physical.png)か[論理配線](Docs/media/wire-ends.png)を選びます。図上と新しく挿入する凡例には選んだ種類の情報だけが出ます。切り替え前の値は保持し、トランクはどちらでも表示します。線の両端の矢印や丸は「線の書式」で設定します。

**複数の VLAN を囲む**　論理線を Shift＋クリックで選び、右の[「トランク枠を追加」](Docs/media/trunk-select.png)を押します。[枠](Docs/media/trunk-frame.png)は自由に動かせます。線は 1 本ずつ編集でき、枠を消しても残ります。[1 本の太い線](Docs/media/trunk-overview.png)に許可 VLAN を記録するときは、その線で「トランク」をオンにし、「詳細」を開きます。

**同じ LAN に複数台をつなぐ**　左の「論理配線」で「LANを描く」を選び、必要なら左で VLAN ID を入れ、図上でドラッグします。「線を引く」で各機器からその横線につなぎます。右の「サブネット」に `198.51.100.0/24` を入れると、横線に VLAN と IP セグメントが一度だけ表示されます。「管理系」などの用途は任意で、凡例に載せられます。[L3 スイッチと VLAN の作例](Docs/media/logical-interfaces.png)は「構成テンプレート」から開けます。

**論理 IF と IP を書く**　配線を選んで、右の「論理IF・IPアドレス」に接続元と接続先の値を入力します。`Vlan100` や `.254` は機器のそばに表示されます。「線の表示」で VLAN だけ、IP セグメントだけ、両方、非表示を選べます。L3 スイッチ内に[VRF と SVI](Docs/media/logical-vrf.png)を置くには「部品を追加」→「VRF」で枠を作り、右で「SVI を追加」を押します。

**図形の大きさを変える**　図形をクリックし、[四隅か各辺の中央のハンドル](Docs/media/selection-resize.png)をドラッグします。選択中はポートや機器の縁をドラッグしても、新しい配線は始まりません。

**ホストの内部を上側に広げる**　機器を選び、右下のハンドルを見出しより上へドラッグします。戻すときは右上から下へドラッグします。右の「内部の配置」でも切り替えられます。

**アイコンを選ぶ**　「汎用」タブの左側から[標準アイコン 25 種類](Docs/media/rough-icons.png)を置けます。右の「アイコン」で絵だけを差し替えられます。

**図形を追加する**　左の「基本図形」から「すべての図形」を開きます。矢印、フローチャート、吹き出しなどを選び、キャンバス上でドラッグすると大きさを決められます。図形名は左上で検索できます。アイコンの移動に追従させるには「汎用」で左の「矢印でつなぐ」を使います。

**一式を置いてから調整する**　「ホーム」の左側にある[構成テンプレート](Docs/media/home-templates.png)で図の種類か製品名を選びます。配置後も同じ一覧から選べます。たとえば、物理構成図の「拠点の回線と LAN」には各拠点の回線終端・ルーター・スイッチとケーブル、論理構成図の「拠点間 VPN」にはトンネルと両端の LAN が入っています。[18 種の汎用構成](Docs/parts.md)を `samples/Templates.ncad` と `Templates.xlsx` で見比べられます。

**製品名から始める**　「ホーム」の「構成テンプレート」から [VMware vSphere](resources/libraries/VMware_vSphere.ncadlib)、[Microsoft Hyper-V](resources/libraries/Microsoft_Hyper-V.ncadlib)、[NetApp ONTAP](resources/libraries/NetApp_ONTAP.ncadlib) を開けます。事前のインポートは不要です。検索欄に `vmk`、`Hyper-V 構成`、`ONTAP` と直接入力しても、内部構成や増設候補のある部品を選べます。

[用途と VLAN の画面](Docs/media/management.png) ・ [凡例のプレビュー](Docs/media/legend.png) ・ [上に展開した ESXi](Docs/media/esxi-above.png) ・ [基本図形の一覧](Docs/media/shapes.png)

**よく使う構成を共有する**　機器を選択して右クリックし、「マイ部品に保存」で名前・分類・別名・追加候補を設定します。「オプション」→「マイ部品」→「マイ部品を管理」で `.ncadlib` に保存します。別の端末では「オプション」→「マイ部品」→「部品を取り込む」から読み込めます。汎用 108 点、製品別の部品集、自作部品は同じ形式です。[部品の作成と共有](Docs/parts.md)に最小の定義例があります。

## 図の中の機器や配線を探す

右上の「コンポーネント一覧」（⌘F / Ctrl+F）で、今のシートにあるものを左側に表示します。行を選ぶと図の対象に移動し、右側で編集できます。Excel 出力に一覧用のシートは増えません。

- [機器とポート](Docs/media/component-ports.png)　機器の「＋」を開くと、内部部品と各ポートの接続先や「空き」が分かります。複数の NIC に同じ名前のポートがある場合は、`SV-01 NIC 2 p1` のように指定できます。
- [配線の両端](Docs/media/component-wiring.png)　線ごとに種類、名前や速度、両端の機器とポートを表示します。LAG は構成する線を 1 本ずつ、ブレークアウトは束を 1 件として表示します。未接続の端にはセル番地が出ます。

## どんな図を描けるか

「オプション」→「作例を見る」から同じ業務システムを 3 通りの図で確認できます。

| [汎用](Docs/media/architecture.png) | [物理構成図](Docs/media/network.png) | [論理構成図](Docs/media/routing.png) |
|---|---|---|
| [![利用者から DB への要求](Docs/media/architecture.png)](Docs/media/architecture.png) | [![ESXi から ToR への配線](Docs/media/network.png)](Docs/media/network.png) | [![業務と管理の VLAN](Docs/media/routing.png)](Docs/media/routing.png) |
| 入口で振り分けた要求の行き先 | ESXi ホストの NIC と ToR の接続先 | VM と管理用 VMkernel の接続先 |

**ESXi の内部を描く**　論理構成図で `ESXi` を検索し「ESXi 内部ネットワーク」を配置します。右の「VM を追加」で接続先のポートグループを選ぶと、仮想 NIC と配線も含めて 1 回で追加・取り消しできます。[共有 vDS ほか製品別の操作例](Docs/parts.md#製品別の部品集を使う)も参照してください。


| 作図の対象 | 作例で試せる操作 |
|---|---|
| ネットワーク・セキュリティ | 冗長 FW、VLAN、LAG、負荷分散、増設カード、48 ポート、分岐ケーブルを編集 |
| サーバー・設備・クラウド | ラック、NIC、HBA、パッチパネル、PDU の配線やサブネットへの所属を変更 |
| vSphere・Hyper-V | vSwitch、ポートグループ、vmk、vmnic、共有 vDS や外部・内部・プライベートスイッチを配置 |
| ストレージ | ONTAP の LIF の所属と使用ポート、NFS・SMB・iSCSI・FC の利用先を追跡 |
| ディスクシェルフ | IOM ごとに SAS の A 系・B 系を結び、片方の接続先を変更 |

![SAS の A 系の配線を選択し、右側に両端の機器とポート、速度、媒体を表示](Docs/media/sas.png)

## Excel とのやり取り

- [フォント](Docs/media/home-font.png)、サイズ、色、罫線、結合はどのタブでも上部から変更できます。文字揃えや折り返しは右ペインで調整します。
- 同じ文書でセルをコピーしたら、貼り付け先を右クリックして[形式を選択して貼り付け](Docs/media/paste-special.png)を開くと、「すべて」「文字のみ」「書式のみ」を選べます。Mac は Option+⌘V、Windows は Ctrl+Alt+V でも開けます。文字だけなら Shift+⌘V / Ctrl+Shift+V で直接貼り付けられます。
- [ショートカット一覧](Docs/shortcuts.md)　セルの Ctrl+D / R は選択範囲を下 / 右へ埋めます。機器ごと増やすにはコピーと貼り付け、または範囲右下のハンドルを使います。Ctrl+6 で図形の背面にあるセルを編集できます。
- [XLSX 出力の範囲](Docs/13-export.md)　方眼はセル、機器と内部部品は入れ子のグループ、ポート名や凡例は編集可能な文字と図形になります。複雑な配線は線分に分かれるため、Excel で移動後に経路の調整が必要な場合があります。利用者が追加した SVG は PNG に変換します。配線ラベルを隠しても、トランクの許可 VLAN は Excel の代替テキストと SVG のタイトルに残ります。
- Excel からはタブ区切りの文字列を取り込み、貼り付け先の書式を維持します。数式の計算、任意のブックの読み込み、Excel での変更の逆取り込みは対象外です。

## ソースから実行

```sh
cargo run --locked --bin netcad
cargo test --locked --all-targets --all-features
cargo run --locked --bin netcad-cli -- sample Infrastructure.ncad --infrastructure
cargo run --locked --bin netcad-cli -- export Infrastructure.ncad Infrastructure.xlsx
```

[同梱ガイド](Docs/portable.txt) · [CLI・MCP](Docs/cli.md) · [ビルドと検証](Docs/development.md) · [仕様書索引](Docs/README.md) · [判断記録](Docs/decisions.md) · [開発ルール](AGENTS.md)

## ライセンス

Apache License 2.0 (Apache-2.0)。詳細は [LICENSE](LICENSE) と [第17章](Docs/17-nonfunctional.md) を参照してください。第三者の依存・素材はそれぞれのライセンスに従います。
