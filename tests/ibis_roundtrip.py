"""Optional black-box check for an isolated NetCAD workbook, using ibisOffice 0.8.13."""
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

def run(binary, original, folder):
    source = folder / "before.xlsx"
    source.write_bytes(original.read_bytes())
    target = folder / "after.xlsx"
    with ZipFile(source) as z:
        sheets = [x.get("name") for x in ET.fromstring(z.read("xl/workbook.xml")).findall(".//{*}sheet")]
        first = sheets[0]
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

        print(send(proc, "initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
              "clientInfo": {"name": "NetCAD-test", "version": "1"}})["serverInfo"])
        send(proc, "notifications/initialized", {}, False)
        before = call("app_open_document", path=str(source))["document_id"]
        snapshots = {s: items(before, s) for s in sheets}
        shapes = snapshots[first]
        line = next(s for s in shapes if s["kind"] == "line")
        call("xlsx_set_cells", document_id=before, sheet=first, range="A50", values=[["確認済"]])
        call("xlsx_set_line", document_id=before, sheet=first,
             shapes=[line["shape_id"]], color="#CD2222", width=2)
        saved = call("app_save_document", document_id=before, path=str(target))
        assert saved["saved"] and not saved.get("warnings"), saved
        after = call("app_open_document", path=str(target))["document_id"]
        assert call("xlsx_get_cells", document_id=after, sheet=first, range="A50")["rows"] == [["確認済"]]
        for s in sheets:
            assert boxes(snapshots[s]) == boxes(items(after, s)), f"changed shape coordinates in {s}"
            print(f"{len(snapshots[s])} positions preserved after cell and line edits in {s}")
        with ZipFile(target) as z:
            xml = z.read("xl/drawings/drawing1.xml")
            assert b"CD2222" in xml.upper() and b"grpSp" in xml
        proc.stdin.close()

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("workbook", type=Path)
    parser.add_argument("--binary", default="ibisOffice")
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        run(args.binary, args.workbook, Path(tmp).resolve())
