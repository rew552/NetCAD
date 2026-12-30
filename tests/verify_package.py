"""Check the exact ZIP bytes and notices before handing a build to a tester."""
import hashlib
from io import BytesIO
import json
from pathlib import Path, PurePosixPath
import re
import struct
import sys
from xml.etree import ElementTree
from zipfile import ZipFile

def verify(path):
    if not __debug__:
        raise RuntimeError("Package verification needs Python assertions. Disable -O and PYTHONOPTIMIZE.")
    path = Path(path)
    resources = Path(__file__).resolve().parents[1] / "resources"
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    assert path.with_suffix(".zip.sha256").read_text().split() == [digest, path.name]
    with ZipFile(path) as z:
        assert z.testzip() is None
        paths = z.namelist()
        assert len(set(paths)) == len(paths)
        for name in paths:
            assert name.startswith("NetCAD/") and ".." not in PurePosixPath(name).parts
            assert not name.endswith((".lock", ".pdb", ".dylib", ".dll", ".log"))
        def get(file):
            return z.read("NetCAD/" + file)
        for name in paths:
            data = z.read(name)
            for marker in ("/Users/", "\\Users\\", "/private/var/folders/"):
                for encoding in ("utf-8", "utf-16-le"):
                    assert marker.encode(encoding) not in data, f"Local path in {name}"
        for name in ["LICENSE", "README.txt", "samples/NetCAD.ncad", "samples/NetCAD.xlsx",
                     "samples/Port-Test.ncad", "samples/Port-Test.xlsx", "licenses/Rust.html",
                     "samples/Infrastructure.ncad", "samples/Infrastructure.xlsx",
                     "samples/Modules.ncadlib", "samples/Standard.ncadlib"]:
            assert get(name)
        for stem in ["NetCAD", "Port-Test", "Infrastructure", "Templates", "Rough"]:
            doc = json.loads(get(f"samples/{stem}.ncad"))
            assert doc["schemaVersion"] == 3
            names = [s["name"] for s in doc["sheets"]]
            with ZipFile(BytesIO(get(f"samples/{stem}.xlsx"))) as book:
                assert book.testzip() is None
                root = ElementTree.fromstring(book.read("xl/workbook.xml"))
                assert [s.attrib["name"] for s in root.findall(".//{*}sheet")] == names
                if stem == "Rough":
                    assert len(names) == 18 and names[9] == "標準アイコン"
                    libraries = {"標準アイコン": json.loads(get("samples/Standard.ncadlib"))}
                    for file in sorted((resources / "icons").glob("*.ncadlib")):
                        data = get("samples/icons/" + file.name)
                        assert data == file.read_bytes()
                        libraries[file.stem.replace("_", " ")] = json.loads(data)
                    assert names[9:] == ["標準アイコン", "AWS", "Microsoft Azure", "Google Cloud",
                                         "Oracle Cloud", "Cisco", "Microsoft", "NetApp", "VMware"]
                    assert set(names[9:]) == set(libraries)
                    icons = {}
                    for sheet in doc["sheets"][9:]:
                        library = libraries[sheet["name"]]
                        entries = {p["drawing"]["id"]: p["drawing"]["shapes"][0]["icon"]
                                   for p in library["parts"]
                                   if p.get("uses") == ["rough"] and not p.get("template")}
                        assert len(entries) == len(sheet["shapes"])
                        assert {s["part"] for s in sheet["shapes"]} == set(entries)
                        assert not (icons.keys() & entries.keys())
                        icons.update(entries)
                    assert len(doc["sheets"][9]["shapes"]) == 136
                    assert len(icons) == len(set(icons.values())) == 469
                    for i, sheet in enumerate(doc["sheets"], 1):
                        xml = ElementTree.fromstring(book.read(f"xl/drawings/drawing{i}.xml"))
                        groups = xml.findall(".//{*}grpSp")
                        assert len(groups) == len(sheet["shapes"]) and not xml.findall(".//{*}pic")
                        assert len(xml.findall(".//{*}cxnSp")) == len(sheet["links"])
                        for group, shape in zip(groups, sheet["shapes"]):
                            assert shape["icon"] == icons[shape["part"]]
                            assert [n.text for n in group.findall(".//{*}t")] == [shape["name"]]
                            assert group.find(".//{*}custGeom") is not None
            if stem == "Infrastructure":
                assert names[0] == "冗長ネットワーク"
                assert {"増設・分岐", "LAG とトランク", "SAS とシェルフ", "NAS 利用", "SAN 利用",
                        "業務システム 概要", "業務システム 配線", "業務システム 経路"} <= set(names)
                assert all(not link["route"]["unresolved"] for s in doc["sheets"] for link in s["links"])
            if stem == "Templates":
                parts = json.loads(get("samples/Standard.ncadlib"))["parts"]
                expected = [p["drawing"] for p in parts if p.get("template")]
                assert [s["name"] for s in doc["sheets"]] == [t["name"] for t in expected]
                for s, t in zip(doc["sheets"], expected):
                    for field in ("shapes", "links", "breakouts"):
                        assert len(s[field]) == len(t[field])
                    assert all(not link["route"]["unresolved"] for link in s["links"])
        standard = resources / "standard.ncadlib"
        assert get("samples/Standard.ncadlib") == standard.read_bytes()
        libraries = sorted((standard.parent / "libraries").glob("*.ncadlib"))
        assert libraries
        for file in libraries:
            assert get("samples/libraries/" + file.name) == file.read_bytes()
        lib = json.loads(get("samples/Modules.ncadlib"))
        assert lib["version"] == 2 and len(lib["parts"]) >= 2
        examples = Path(__file__).resolve().parents[1] / "examples"
        for name in ("commands.json", "edge-device.ncadlib"):
            assert get("samples/" + name) == (examples / name).read_bytes()
        notices = get("THIRD_PARTY_NOTICES.txt").decode()
        for key in ("eframe 0.33.3", "resvg 0.45.1", "chrono 0.4.46", "Unicode", "LICENCE Version 1.0",
                    "SIL OPEN FONT LICENSE", "Google Inc.", "John Slegers", "Canonical Ltd.",
                    "Bitstream", "Source Foundry", "Apache License", "Permission is hereby granted"):
            assert key in notices, key
        assert "/Users/" not in notices
        assert not re.search(r"(?m)^ibis[-_].* v?\d", notices)
        if "windows" in path.name:
            assert "clipboard-win" in notices
            for name, subsystem in [("netcad.exe", 2), ("netcad-cli.exe", 3)]:
                data = get(name)
                pe = struct.unpack_from("<I", data, 60)[0]
                assert data[:2] == b"MZ" and data[pe:pe+6] == b"PE\0\0\x64\x86"
                assert struct.unpack_from("<H", data, pe+24+68)[0] == subsystem
                if name == "netcad.exe":
                    assert b".rsrc" in data and "NetCAD".encode("utf-16-le") in data
            if "gnullvm" in notices:
                assert "MinGW-w64 runtime licensing" in notices
        else:
            assert "objc2" in notices and "Steven Sheldon" in notices
            assert get("NetCAD.app/Contents/Resources/NetCAD.icns").startswith(b"icns")
            for f in ("netcad-cli", "NetCAD.app/Contents/MacOS/netcad"):
                assert get(f)[:4] == b"\xcf\xfa\xed\xfe"
                assert z.getinfo("NetCAD/" + f).external_attr >> 16 & 0o111
    print(f"OK  {path.name}  {len(paths)} files  {digest[:12]}")

if __name__ == "__main__":
    if not sys.argv[1:]:
        sys.exit("Pass the zip files to verify.")
    for file in sys.argv[1:]:
        verify(file)
