# 配布用の第三者通知

[scripts/notices.py](../../scripts/notices.py) は対象OSごとに Cargo.lock と同じバージョンを解決し、通常の依存関係に含まれるライブラリを収録する。掲載順はパッケージ名とバージョン順。同じ本文には同じ番号を付ける。プロシージャマクロ、ビルドスクリプト、開発試験だけに使うツールは対象外。OSの日本語フォントは再配布しない。

原則として取得した各クレートに付属する文書を使用する。パッケージ内に本文がない場合の参照先を以下に示す。

- egui 系は [0.33.3 の MIT 本文](https://github.com/emilk/egui/blob/44cdd653e2317d300fb8a6c9c36b03f23991e803/LICENSE-MIT) と Apache-2.0 の本文。epaint_default_fonts は内包フォントの MIT・OFL・Ubuntu Font Licence とフォント内の著作権表示も収録する。
- objc2 系は [旧系列の MIT 本文](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt) と [現系列のライセンス説明](https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md)。Apple SDKについて記載された上流の留意事項も省略していない。
- dispatch 0.2.0 の[公開ソース](https://github.com/SSheldon/rust-dispatch/tree/82d6c7a5b75dc0c71c3f46f87bb6c16a476f7748)はパッケージメタデータで MIT と著者 Steven Sheldon を明記。独立したライセンスファイルは含まれていない。同著者による上記 MIT の許諾文を掲載し、宣言された著者を併記する。
- clipboard-win は [5.5.0 の Boost Software License 1.0 本文](https://github.com/DoumanAsh/clipboard-win/blob/a71229f8eab05000491982a0e6b4b3e66b3e0c6c/LICENSE)。
- profiling 1.0.18 はクレートの Apache-2.0 の選択肢を使用する。

Rustの配布物に含まれる標準ライブラリの著作権表示を同梱する。LLVM-MinGWによるWindowsビルドではツールチェーンの配布物からランタイム等の通知文を取得する。対象の追加・バージョン更新時は同梱内容を再点検する。
