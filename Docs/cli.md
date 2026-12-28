# CLI と MCP の使い方

`netcad-cli` はGUIと同じコマンドを使い、保存済みの図面を操作する。ポートを開く必要はない。通常の作図にはCLIもMCPも不要。

## 2台の機器を接続する

展開した `NetCAD` フォルダーで実行する。例は新しい名前を使い、既存の図面や出力ファイルを上書きしない。ソースから試す場合は `netcad-cli` を `target/release` に、[commands.json](../examples/commands.json) を `examples` に読み替える。

### Windows PowerShell

```powershell
$cli = ".\netcad-cli.exe"
$dir = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $dir | Out-Null
$file = Join-Path $dir "試作.ncad"
$initial = & $cli new $file | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw "新規作成に失敗しました" }
& $cli apply $file --revision $initial.revision .\samples\commands.json
if ($LASTEXITCODE -ne 0) { throw "編集に失敗しました" }
& $cli inspect $file --summary
& $cli search $file GE02
& $cli export $file (Join-Path $dir "出力.xlsx")
& $cli export $file (Join-Path $dir "確認.png") --sheet 1
$dir
```

### macOS

サンプルではJSONの読み取りにPython 3を使用する。

```sh
set -e
dir=$(mktemp -d)
file="$dir/試作.ncad"
initial=$(./netcad-cli new "$file")
rev=$(printf '%s' "$initial" | python3 -c 'import json,sys; print(json.load(sys.stdin)["revision"])')
./netcad-cli apply "$file" --revision "$rev" samples/commands.json
./netcad-cli inspect "$file" --summary
./netcad-cli search "$file" GE02
./netcad-cli export "$file" "$dir/出力.xlsx"
./netcad-cli export "$file" "$dir/確認.png" --sheet 1
printf '%s\n' "$dir"
```

1セルに見出し、2台の機器、上面にGE01〜04、TE1同士を結ぶ10Gの線ができる。変更は5コマンドで1回の保存。新規作成の代わりに `sample` を指定すると、GUIと同じ3シートの合成例ができる。

## 部品集を検索する

展開先の `samples/Standard.ncadlib` は汎用部品、`samples/libraries/` の各ファイルは製品別の部品集。CLI と MCP の検索は指定したファイルが対象。製品別ファイルには、内部構成や追加候補が必要とする共通部品も含む。

```sh
./netcad-cli search samples/Standard.ncadlib "SAN 二重化"
./netcad-cli search samples/libraries/VMware_vSphere.ncadlib vmk
./netcad-cli search samples/libraries/Microsoft_Hyper-V.ncadlib "外部スイッチ構成"
./netcad-cli search samples/libraries/NetApp_ONTAP.ncadlib LIF
```

## 内部部品のある機器を置く

展開した `NetCAD` フォルダーで次の例を Python 3 から実行する。書込先は新規の一時フォルダー。部品名は検索に使い、追加先には配置後の機器の ID を渡す。`Standard.ncadlib` を自作部品集に置き換えるときは、部品名と追加候補も変更する。

```python
import json
import os
import subprocess
import tempfile
from pathlib import Path

cli = Path("netcad-cli.exe" if os.name == "nt" else "netcad-cli").resolve()
work = Path(tempfile.mkdtemp())
file = work / "増設.ncad"

def run(*args, commands=None):
    data = None if commands is None else json.dumps(commands).encode("utf-8")
    return json.loads(subprocess.check_output([cli, *args], input=data))

library = Path("samples/Standard.ncadlib")
parts = {p["drawing"]["id"]: p for p in run("inspect", library)["library"]["parts"]}
found = run("search", library, "シャーシ")["matches"]
base = next(m for m in found if m["name"] == "モジュール式スイッチ")
card = parts[base["additions"][0]]
rev = run("new", file)["revision"]
place = {"op": "place_part", "part": parts[base["id"]], "at": {"x": 2, "y": 2}}
result = run("apply", file, "--revision", rev, "-", commands=[place])
owner = result["diff"]["changed_sheets"][0]["added"][0]
add = {"op": "place_part", "part": card, "parent": owner}
run("apply", file, "--revision", result["revision"], "-", commands=[add, add])
sheet = run("inspect", file)["document"]["sheets"][0]
cards = [s for s in sheet["shapes"] if s.get("parent") == owner]
assert len(cards) == 2 and all(len(c["ports"]) == 8 for c in cards)
run("export", file, work / "増設.xlsx")
print(work)
```

`set_parent` の `id` に移す図形、`parent` に新しい所属先を指定する。`parent` を `null` にすると現在位置で所属だけを外す。共有先はリンクの `relation` に `network` または `storage` を設定する。物理配線には `physical` を使う。

## 編集と確認

| コマンド | 入出力 |
|---|---|
| `new FILE`、`sample FILE [--infrastructure]` | 新しい .ncad、最初のシートIDとリビジョン。`sample FILE --infrastructure` は14シートのインフラ作例 |
| `inspect FILE` | 文書全体とリビジョン、または部品集。`--summary` で各シートまたは部品の概要を取得 |
| `search FILE TEXT` | 文書の名称、ID、セル、属性、所属先、または部品集の名前・分類・別名などの検索。最大1,000件と `truncated` |
| `schema` | 編集コマンドの配列に対応したJSON Schema |
| `apply FILE --revision SHA256 COMMANDS` | UTF-8のJSON配列を一括適用。`COMMANDS` はファイル名または標準入力を表す `-`。結果のリビジョン、シートID、件数、差分を返す |
| `export FILE OUTPUT` | 開発版では .xlsx は全シートが既定。`--sheet 2` で単独、`--sheets 1,3` で複数。.svg と .png は `--sheet 2` などで指定、既定は 1。出力先には未使用の名前を指定 |
| `mcp --root DIR` | 既存の作業フォルダーをルートに標準入出力で待ち受ける |

座標は左上が `{"x":0,"y":0}` の整数グリッドで、幅・高さもセル単位。1回のapplyは先頭シートから始まる。別シートを編集するときは `{"op":"select_sheet","id":"対象シートのUUID"}` を配列の先頭に置く。同じバッチ内で後続のコマンドが参照する機器やポートには、一意なUUIDを先に割り当てる。自動生成されたIDは `inspect` で確認できる。

シート番号は 1 から始まる。XLSX は指定順に関係なく文書の順序で出力する。空の指定、重複、範囲外の番号はエラーになる。v0.5.0 で全シートを出力していた `--sheet 1` は開発版では先頭だけが対象になる。全シートが必要なら番号を省略する。配線ラベルを隠しても許可 VLAN は Excel の代替テキストと SVG のタイトルに残る。

`assign_definition` は GUI と同じ規則で、選択した同種の配線に定義を割り当てる。例は `{"op":"assign_definition","ids":["対象のUUID"],"preset":"定義のUUID"}`。解除は `"preset":null`。個別規格の置き換えが必要な場合は内容を確認してから `"confirm":true` で再実行する。対象に他の種類を含む場合は全体を変更しない。従来の `delete_preset` は参照中の定義を非表示にして参照を保持する。GUI の一覧ではこの場合に削除操作を表示しない。

結果はJSONで標準出力に返す。異常時は終了コードが非ゼロとなり、`error.code` と `error.message` が理由を示す。`conflict` は再読込して差分を確認する。`locked` はGUIなど別プロセスが編集中。`confirmation_required` は値や接続が失われる可能性を示す。対象と影響を確認したコマンドだけ `"confirm":true` で再実行する。失敗時は全体を取り消す。保存後の履歴は次のプロセスに引き継がれない。

## MCPクライアントと接続する

クライアントのstdioサーバー設定で、実行ファイルと作業用フォルダーを絶対パスで指定する。例のパスは実際の配置に合わせる。

```json
{
  "command": "C:\\Tools\\NetCAD\\netcad-cli.exe",
  "args": ["mcp", "--root", "C:\\Diagrams"]
}
```

[初期化](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle)の後にツールを列挙する。ファイルはすべてルート内の相対パス。新規作成の `netcad_new`、調査の `netcad_inspect` と `netcad_search`、コマンド定義の `netcad_schema`、一括編集の `netcad_apply`、PNG取得の `netcad_render`、ファイル出力の `netcad_export` を使える。引数と呼出順は[公式Python SDKを使った例](../tests/mcp_client.py)を参照。

開発版の `netcad_export` は上記の CLI と同じ既定値を使う。単独なら `"sheet":2`、XLSX の複数指定なら `"sheets":[1,3]` を付ける。両方の同時指定はできない。

GUIが開いている文書は保存済みの状態だけを参照できる。ローカル接続でも、接続先のクライアントがデータを外部送信する場合がある。作業用フォルダーとクライアントの送信設定は、扱う図面に合わせて選ぶ。
