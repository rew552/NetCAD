"""Black-box checks for isolated NetCAD samples using ibisOffice's local MCP."""
import argparse
import json
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile
from xml.etree import ElementTree as ET

def send(process, method, params, request=True):
    obj = {"jsonrpc": "2.0", "method": method, "params": params}
    if request:
        obj["id"] = 1
    process.stdin.write(json.dumps(obj) + "\n")
    process.stdin.flush()
    if request:
        for line in process.stdout:
            response = json.loads(line)
            if response.get("id") == 1:
                if "error" in response:
                    raise RuntimeError(response["error"])
                return response["result"]
        raise RuntimeError("ibisOffice exited before replying")

def drawing(z, index):
    name = f"xl/drawings/drawing{index}.xml"
    return ET.fromstring(z.read(name)) if name in z.namelist() else ET.Element("empty")

def signature(root):
    """Changing a fill/line must not flatten groups or disconnect endpoints."""
    return [(n.tag, n.get("id"), n.get("name"), n.get("idx"), n.get("rot"), n.text if n.tag.endswith("}t") else None)
            for n in root.iter() if n.tag.rsplit("}", 1)[-1] in
            ("grpSp", "sp", "cxnSp", "cNvPr", "t", "bodyPr", "stCxn", "endCxn")]

def paths(root):
    """Compare editable vector paths independently of the layer fill."""
    return [[(n.tag, n.attrib) for n in g.iter()] for g in root.findall(".//{*}custGeom")]

def expected_boxes(root):
    """Convert absolute EMUs and local group offsets independently of cell anchors."""
    result = {}
    def visit(parent, x, y):
        for item in parent:
            tag = item.tag.rsplit("}", 1)[-1]
            if tag not in ("sp", "pic", "cxnSp", "grpSp"):
                continue
            name = item.find(".//{*}cNvPr").get("name")
            transform = item.find(".//{*}xfrm")
            offset, size = transform.find("{*}off"), transform.find("{*}ext")
            left, top = x + int(offset.get("x")), y + int(offset.get("y"))
            if tag == "grpSp":
                assert transform.find("{*}chOff").attrib == {"x": "0", "y": "0"}
                assert transform.find("{*}chExt").attrib == size.attrib
                visit(item, left, top)
            else:
                assert name not in result
                result[name] = tuple(v / 12700 for v in (left, top, int(size.get("cx")), int(size.get("cy"))))
    for anchor in root:
        visit(anchor, 0, 0)
    return result

def check_geometry(shapes, expected):
    assert len(shapes) == len(expected)
    for shape in shapes:
        name = shape["name"]
        for key, value in zip(("x", "y", "width", "height"), expected[name]):
            assert abs(shape[key] - value) <= 0.01, (name, key, shape[key], value)

def check_paste(call, before, sheet, source, target, validator):
    """Reopen the exported port table from the native pasteboard check."""
    def read(handle, kind):
        return call("xlsx_get_cells", document_id=handle, sheet=sheet,
                    range="B2:M7", kind=kind)["rows"]

    values, styles = read(before, "text"), read(before, "format")
    assert len(values) == 6 and all(len(row) == 12 for row in values)
    assert values[2][0] == "0012" and values[3][4] == "管理\n東棟"
    assert values[3][8] == "" and styles[3][8]["fill"] == "#FEF1B6"
    assert values[5][8] == "=1+1" and styles[5][4]["italic"]
    title = styles[0][0]
    assert title["bold"] and title["fill"] == "#165879" and title["color"] == "#FFFFFF"
    assert title["horizontal_alignment"] == title["vertical_alignment"] == "center"
    for edge in ("top", "right", "bottom", "left"):
        assert title["borders"][edge] == {"style": "thin", "color": "#87AAC6"}
    assert values[2][4] == "西棟"
    values[2][4] = "西棟 更新"
    call("xlsx_set_cells", document_id=before, sheet=sheet, range="F4", values=[[values[2][4]]])
    saved = call("app_save_document", document_id=before, path=str(target))
    assert saved["saved"] and not saved.get("warnings"), saved
    # Use another path so the open document cannot mask a failed save.
    reopened = target.with_name("reopened.xlsx")
    reopened.write_bytes(target.read_bytes())
    after = call("app_open_document", path=str(reopened))["document_id"]
    assert read(after, "text") == values and read(after, "format") == styles
    expected = {"B2:M2"} | {f"{left}{row}:{right}{6 if row == 5 else row}"
                            for left, right in ("BE", "FI", "JM") for row in (3, 4, 5, 7)}
    for workbook in (source, target):
        with ZipFile(workbook) as z:
            xml = ET.fromstring(z.read("xl/worksheets/sheet1.xml"))
            assert {m.get("ref") for m in xml.findall(".//{*}mergeCell")} == expected
            assert not xml.findall(".//{*}f")
            assert not any("externalLinks/" in n or n.endswith("vbaProject.bin") for n in z.namelist())
            for name in z.namelist():
                if name.endswith(".rels"):
                    assert all(r.get("TargetMode") != "External" for r in ET.fromstring(z.read(name)))
    if validator:
        subprocess.run(["dotnet", validator, source, target], check=True)
    print("72 cells and 13 merges verified after editing F4 and reopening the workbook")

def run(binary, original, folder, validator, paste=False):
    source = folder / "before.xlsx"
    source.write_bytes(original.read_bytes())
    target = folder / "after.xlsx"
    with ZipFile(source) as z:
        sheets = [x.get("name") for x in ET.fromstring(z.read("xl/workbook.xml")).findall(".//{*}sheet")]
        first = sheets[0]
        models = {s: drawing(z, i) for i, s in enumerate(sheets, 1)}
    with subprocess.Popen([binary, "--mcp", "--allow-dir", str(folder)], text=True,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        def call(name, **args):
            response = send(proc, "tools/call", {"name": name, "arguments": args})
            if response.get("isError"):
                raise RuntimeError(response["content"][0]["text"])
            return response.get("structuredContent") or json.loads(response["content"][0]["text"])

        def items(handle, sheet):
            return call("xlsx_list_shapes", document_id=handle, sheet=sheet)["shapes"]

        def boxes(shapes):
            return sorted(tuple(s[k] for k in ("name", "x", "y", "width", "height")) for s in shapes)

        def check_literals(handle):
            if "文字列" not in sheets:
                return
            for address, value in (("N6", "=1+1"), ("N8", "=[帳票.xlsx]Sheet1!A1"),
                                   ("N10", "東館\n接続先 01"), ("N12", "00001"),
                                   ("N14", "_x0041_ & <確認>")):
                rows = call("xlsx_get_cells", document_id=handle, sheet="文字列", range=address)["rows"]
                assert rows == [[value]], (address, value, rows)

        print(send(proc, "initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
              "clientInfo": {"name": "NetCAD-test", "version": "1"}})["serverInfo"])
        send(proc, "notifications/initialized", {}, False)
        before = call("app_open_document", path=str(source))["document_id"]
        if paste:
            check_paste(call, before, first, source, target, validator)
            proc.stdin.close()
            return
        check_literals(before)
        snapshots = {s: items(before, s) for s in sheets}
        for s in sheets:
            check_geometry(snapshots[s], expected_boxes(models[s]))
        shapes = snapshots[first]
        line = next(s for s in shapes if s["kind"] == "line")
        if sheets == ["構成", "表"]:
            # The separate P03 workbook names its first port and legend by ID.
            filled = [next(s for s in shapes if s["name"] == name) for name in ("S103", "S11")]
        elif "標準アイコン" in sheets:
            # Recolor the first vector layer of each role, separately from its label.
            filled = [next(s for s in shapes if s["name"].startswith(prefix))
                      for prefix in ("wlc ", "auth ")]
        else:
            filled = [next(s for s in shapes if s["name"].startswith(prefix))
                      for prefix in ("ポート区画 ", "凡例枠 ")]
        call("xlsx_set_fill", document_id=before, sheet=first,
             shapes=[s["shape_id"] for s in filled], color="#DAC218")
        # Exercise one editable frame per vendor, as well as the standard
        # artwork above. Keep older samples without vendor sheets usable.
        frames = {}
        if "標準アイコン" in sheets:
            for title in sheets[sheets.index("標準アイコン") + 1:]:
                frame = next(s for s in snapshots[title] if ":" in s["name"])
                call("xlsx_set_fill", document_id=before, sheet=title,
                     shapes=[frame["shape_id"]], color="#145B83")
                frames[title] = frame["name"]
        call("xlsx_set_cells", document_id=before, sheet=first, range="A50", values=[["確認済"]])
        call("xlsx_set_line", document_id=before, sheet=first,
             shapes=[line["shape_id"]], color="#CD2222", width=2)
        saved = call("app_save_document", document_id=before, path=str(target))
        assert saved["saved"] and not saved.get("warnings"), saved
        reopened = folder / "reopened.xlsx"
        reopened.write_bytes(target.read_bytes())
        after = call("app_open_document", path=str(reopened))["document_id"]
        check_literals(after)
        assert call("xlsx_get_cells", document_id=after, sheet=first, range="A50")["rows"] == [["確認済"]]
        for s in sheets:
            assert boxes(snapshots[s]) == boxes(items(after, s)), f"changed shape coordinates in {s}"
            print(f"{len(snapshots[s])} positions match DrawingML and survive edits in {s}")
        with ZipFile(target) as z:
            for index, s in enumerate(sheets, 1):
                edited = drawing(z, index)
                assert signature(edited) == signature(models[s]), f"changed structure in {s}"
                if s in frames:
                    frame = next(sp for sp in edited.findall(".//{*}sp")
                                 if sp.find(".//{*}cNvPr").get("name") == frames[s])
                    assert frame.find("{*}spPr/{*}solidFill/{*}srgbClr").get("val").upper() == "145B83", s
                if "標準アイコン" in sheets:
                    assert paths(edited) and paths(edited) == paths(models[s]), s
            shapes = {n.find(".//{*}cNvPr").get("name"): n for n in drawing(z, 1).iter()
                      if n.tag.endswith(("}sp", "}cxnSp"))}
            for item in filled:
                assert shapes[item["name"]].find("{*}spPr/{*}solidFill/{*}srgbClr").get("val").upper() == "DAC218"
            assert shapes[line["name"]].find("{*}spPr/{*}ln/{*}solidFill/{*}srgbClr").get("val").upper() == "CD2222"
        proc.stdin.close()
    if validator:
        subprocess.run(["dotnet", validator, target], check=True)

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("workbook", type=Path)
    parser.add_argument("--binary", default="ibisOffice")
    parser.add_argument("--paste", action="store_true", help="Check Excel-Paste.xlsx from the native UI test")
    parser.add_argument("--validator", type=Path, help="Validate.dll also enables group text and move tests")
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()
        run(args.binary, args.workbook, root, args.validator, args.paste)
        if args.validator and not args.paste:
            edited = root / "sdk-edited.xlsx"
            subprocess.run(["dotnet", args.validator, "--edit-sample", args.workbook, edited], check=True)
            nested = root / "test-edited"
            nested.mkdir()
            run(args.binary, edited, nested, args.validator)
