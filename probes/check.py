"""Check the independent XLSX pair without a desktop spreadsheet."""
from pathlib import Path
import sys
from zipfile import ZipFile
from xml.etree import ElementTree as ET

folder = Path(sys.argv[1])
for mode in ("cells", "drawing"):
    file = folder / (mode + ".xlsx")
    assert file.is_file(), f"{file} not created"
    with ZipFile(file) as archive:
        xml = {name: ET.fromstring(archive.read(name)) for name in archive.namelist()}
        sheets = xml["xl/workbook.xml"].findall(".//{*}sheet")
        assert len(sheets) == 2
        page = xml["xl/worksheets/sheet1.xml"]
        assert not page.findall(".//{*}f")
        assert "=1+1" in [s.text for s in page.iterfind(".//{*}t")]
        assert page.find(".//{*}mergeCell") is not None
        if mode == "cells":
            assert page.find(".//{*}drawing") is None
            continue
        geometry = xml["xl/drawings/drawing1.xml"]
        ids = [el.attrib["id"] for el in geometry.iterfind(".//{*}cNvPr")]
        assert len(set(ids)) == len(ids)
        groups = geometry.findall(".//{*}grpSp")
        assert len(groups) == 4
        assert geometry.findall(".//{*}cxnSp")
        assert geometry.findall(".//*[@rot='-5400000']")
        assert any("凡例" in (s.text or "") for s in geometry.iterfind(".//{*}t"))
        print(len(groups), "device groups,", len(ids), "native items")
