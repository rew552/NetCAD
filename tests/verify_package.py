"""Check the exact ZIP bytes and notices before handing a build to a tester."""
import hashlib
from pathlib import Path, PurePosixPath
import re
import struct
import sys
from zipfile import ZipFile

def verify(path):
    if not __debug__:
        raise RuntimeError("Package verification needs Python assertions. Disable -O and PYTHONOPTIMIZE.")
    path = Path(path)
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
                     "samples/Port-Test.ncad", "samples/Port-Test.xlsx", "licenses/Rust.html"]:
            assert get(name)
        commands = Path(__file__).resolve().parents[1] / "examples/commands.json"
        assert get("samples/commands.json") == commands.read_bytes()
        notices = get("THIRD_PARTY_NOTICES.txt").decode()
        for key in ("eframe 0.33.3", "resvg 0.45.1", "Unicode", "LICENCE Version 1.0",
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
