# NetCAD 仕様書索引

このディレクトリはNetCADの製品仕様の正本である。2026-12-09時点の構想、合意事項、レビュー結果を初期ベースラインとする。ポートやグリッドなどの設計判断と、仕様レビューで採用した改善事項を反映している。ここに記載された機能が実装済みであることを意味しない。開発時の共通ルールは [AGENTS.md](../AGENTS.md) を参照する。実装着手前の検証計画は [第18章](18-testing.md) を参照する。

## NetCAD v0.5.0

- [v0.5.0 のダウンロードと変更点](https://github.com/rew552/NetCAD/releases/tag/v0.5.0)・[保存形式と制約](14-document.md)
- [標準テンプレート 18 種](parts.md#標準テンプレートを使う)・[製品別の部品集](parts.md#製品別の部品集を使う)
- 開発版の[標準アイコン 136 種と製品・サービス別 321 項目](rough-icons.md)・[クラウドと仮想化の作例](diagram-sources.md#クラウドと仮想化のアイコン)・[標準の 4 作例](diagram-sources.md#標準アイコンで描く4つの構成)
- [部品集の作成・共有・定義](parts.md)・[ショートカットと確認結果](shortcuts.md)・[編集画面の比較](editor-check.md)
- [修正版 A の検証と作例](verification-editor.md)・[変更前の検証](verification-0.2.0.md)・[Windows と Excel での受け入れ手順](windows-check.md)
- 過去のリリース記録　[v0.4.0](https://github.com/rew552/NetCAD/releases/tag/v0.4.0)・[v0.3.0](https://github.com/rew552/NetCAD/releases/tag/v0.3.0)・[v0.2.0](https://github.com/rew552/NetCAD/releases/tag/v0.2.0)・[v0.1.0](https://github.com/rew552/NetCAD/releases/tag/v0.1.0)
- [最初の図を描く](../README.md)・[CLIとMCPの例](cli.md)
- [開発環境と試験コマンド](development.md)・[判断記録](decisions.md)
- [旧版の検証記録](18-testing.md#開発時の検証記録)

## 参照方法
- 実装対象に対応する主担当章を先に読む。必要になった関連章のみ追加参照する。全章の一括読み込みを前提にしない。
- 製品の目的やスコープに関する判断は第01章を参照する。
- 各章は自身の責務の仕様のみ定義する。他章の仕様を重複定義しない。
- 明示的に暫定、PoC、実装設計事項としたもの以外は製品要件として扱う。「暫定」は推奨する初期方針、「PoC」は実装前に検証する事項を示す。技術案や数値目標を検証済みの事実として扱わない。
- 仕様の変更時は正本の章と必要な参照リンクを更新する。採用されていない機能を便宜的に実装しない。

## 仕様書の記述方針
- 確定要件は「〜する」「〜しない」、既定動作は「既定では〜する」、提供する操作は「〜できる」、許容する状態は「〜を許容する」と表記する。努力目標、技術候補、PoC事項は確定要件と区別する。
- 条件と動作を明確にし、一文に複数の要件を詰め込みすぎない。手順は番号付きリスト、比較や条件分岐は表を活用する。
- 用語の表記を統一する。ただし、図形とオブジェクト、接続点と端点、パレットと定義、文書とシートなど、意味の異なる概念は区別する。
- 他章に定めた規則は参照リンクで示す。文章の修正だけで、要件の強さや製品仕様を変更しない。未確定の内容は勝手に確定しない。

## 章一覧

| 章 | 責務・主な参照対象 | 関連章 |
|---|---|---|
| [01 製品概要](01-product.md) | 製品目標、設計原則、スコープ | [17](17-nonfunctional.md), [18](18-testing.md) |
| [02 UI](02-ui.md) | 画面、モード、パネル、一覧、シート操作 | [03](03-canvas.md), [04](04-editing.md), [06](06-shapes.md), [11](11-palette.md) |
| [03 キャンバス](03-canvas.md) | 正方形グリッド、座標、描画層、吸着 | [04](04-editing.md), [05](05-cells.md), [07](07-routing.md) |
| [04 共通編集](04-editing.md) | 選択、複製、範囲操作、空間挿入、ショートカット、Undo | [03](03-canvas.md), [05](05-cells.md), [06](06-shapes.md), [07](07-routing.md) |
| [05 セル・表](05-cells.md) | セル文字、書式、結合、Excel貼り付け | [03](03-canvas.md), [04](04-editing.md), [13](13-export.md) |
| [06 図形](06-shapes.md) | 機器、領域、アイコン、SVG、基本図形 | [03](03-canvas.md), [04](04-editing.md), [09](09-ports.md) |
| [07 配線](07-routing.md) | 端点、直交・直線、回避、並列、経路編集 | [03](03-canvas.md), [06](06-shapes.md), [09](09-ports.md), [10](10-physical.md) |
| [08 論理構成](08-logical.md) | ネットワーク、セグメント、VLAN、トランク | [07](07-routing.md), [11](11-palette.md), [12](12-legend.md) |
| [09 機器・ポート](09-ports.md) | 名称、個数、向き、機器サイズ、トランシーバー | [06](06-shapes.md), [07](07-routing.md), [10](10-physical.md) |
| [10 物理リンク](10-physical.md) | 速度、媒体、LAG、チーミング、ブレークアウト | [07](07-routing.md), [09](09-ports.md), [11](11-palette.md) |
| [11 パレット](11-palette.md) | 標準・ファイル定義、書式、参照、登録 | [06](06-shapes.md), [08](08-logical.md), [10](10-physical.md), [12](12-legend.md) |
| [12 凡例](12-legend.md) | 定義の選択、配置、表示、更新 | [08](08-logical.md), [10](10-physical.md), [11](11-palette.md) |
| [13 出力・互換性](13-export.md) | 編集可能なXLSX、PNG、SVG、受け入れ条件 | [03](03-canvas.md), [04](04-editing.md), [05](05-cells.md), [06](06-shapes.md), [07](07-routing.md), [08](08-logical.md), [09](09-ports.md), [10](10-physical.md), [11](11-palette.md), [12](12-legend.md) |
| [14 ファイル形式](14-document.md) | シート、ID、保存、内包アセット、復旧 | [04](04-editing.md), [11](11-palette.md), [15](15-architecture.md) |
| [15 アーキテクチャ](15-architecture.md) | Rust、eframe、描画と編集コマンド、依存 | [03](03-canvas.md), [07](07-routing.md), [13](13-export.md), [14](14-document.md), [16](16-integration.md) |
| [16 外部連携](16-integration.md) | CLI、MCP、トランザクション、排他 | [04](04-editing.md), [14](14-document.md), [15](15-architecture.md), [17](17-nonfunctional.md) |
| [17 非機能・配布](17-nonfunctional.md) | ポータブル、対応OS、性能、IME、通信、ライセンス | [13](13-export.md), [15](15-architecture.md), [16](16-integration.md) |
| [18 品質・検証](18-testing.md) | PoC、評価シナリオ、リリース判定 | [01](01-product.md), [13](13-export.md), [15](15-architecture.md), [17](17-nonfunctional.md) |

## 仕様の優先順位
最新の明示的な決定を優先する。未確定の実装詳細は担当章に暫定またはPoCとして記録し、製品原則に反する独断の機能追加は行わない。
