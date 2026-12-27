"""Optional protocol and schema check using the official Python MCP SDK."""
import argparse
import asyncio
import json
import tempfile
from pathlib import Path
from xml.etree import ElementTree
from zipfile import ZipFile

from jsonschema import Draft202012Validator
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client


async def check(executable):
    with tempfile.TemporaryDirectory() as tmp:
        server = StdioServerParameters(command=str(executable.resolve()), args=["mcp", "--root", tmp])
        async with stdio_client(server) as (reader, writer), ClientSession(reader, writer) as client:
            info = await client.initialize()
            tools = (await client.list_tools()).tools
            assert len(tools) == 7
            for tool in tools:
                Draft202012Validator.check_schema(tool.inputSchema)

            async def invoke(name, **params):
                result = await client.call_tool(f"netcad_{name}", arguments=params)
                assert not result.isError, result.content
                return result.structuredContent

            schema = await invoke("schema")
            Draft202012Validator.check_schema(schema)
            name = "作図.ncad"
            created = await invoke("new", path=name)
            example = Path(__file__).resolve().parents[1] / "examples/commands.json"
            batch = json.loads(example.read_text(encoding="utf-8"))
            cable = {"cable_number": "C-003", "notes": "予備"}
            next(c["link"] for c in batch if c["op"] == "add_link")["attrs"] = cable
            batch.append({"op": "set_cell", "at": {"x": 0, "y": 0}, "text": "疎通試験"})
            Draft202012Validator(schema).validate(batch)
            result = await invoke("apply", path=name, revision=created["revision"], commands=batch)
            inspected = await invoke("inspect", path=name)
            assert inspected["revision"] == result["revision"]
            sheet = inspected["document"]["sheets"][0]
            assert len(sheet["shapes"]) == 2 and len(sheet["links"]) == 1
            link = sheet["links"][0]
            assert link["start"]["port"] == sheet["shapes"][0]["ports"][0]["id"]
            assert link["end"]["port"] == sheet["shapes"][1]["ports"][0]["id"]
            assert not link["route"]["unresolved"]
            assert inspected["document"]["presets"] == [] and link["preset"] is None
            preset = {"id": "af7c1a35-c307-470b-9112-6909868fb80b", "category": "physical",
                      "name": "10GbE / MMF", "attrs": {"speed": "10GbE", "medium": "MMF"}}
            for target in (preset["id"], None):
                ops = [{"op": "add_preset", "preset": preset}] if target else []
                ops.append({"op": "assign_definition", "ids": [link["id"]], "preset": target})
                Draft202012Validator(schema).validate(ops)
                result = await invoke("apply", path=name, revision=inspected["revision"], commands=ops)
                inspected = await invoke("inspect", path=name)
                assert inspected["revision"] == result["revision"]
                assert len(inspected["document"]["presets"]) == 1
                changed = inspected["document"]["sheets"][0]["links"][0]
                assert changed == dict(link, preset=target) and changed["attrs"] == cable
            assert (await invoke("search", path=name, query="試験"))["matches"][0]["name"] == "疎通試験"
            parts_file = "標準.ncadlib"
            source = example.parents[1] / "resources/standard.ncadlib"
            (Path(tmp) / parts_file).write_bytes(source.read_bytes())
            library = (await invoke("inspect", path=parts_file))["library"]
            definitions = {p["drawing"]["id"]: p for p in library["parts"]}
            matches = (await invoke("search", path=parts_file, query="シャーシ"))["matches"]
            base = next(h for h in matches if h["name"] == "モジュール式スイッチ")
            module = definitions[base["additions"][0]]
            at = {"x": 6, "y": 20}
            ops = [{"op": "place_part", "part": definitions[base["id"]], "at": at},
                   {"op": "fill", "range": {"x": 0, "y": 0, "w": 1, "h": 3}, "axis": "row"}]
            Draft202012Validator(schema).validate(ops)
            placed = await invoke("apply", path=name, revision=inspected["revision"], commands=ops)
            owner = placed["diff"]["changed_sheets"][0]["added"][0]
            add = {"op": "place_part", "part": module, "parent": owner}
            Draft202012Validator(schema).validate([add])
            placed = await invoke("apply", path=name, revision=placed["revision"], commands=[add, add])
            installed = (await invoke("inspect", path=name))["document"]["sheets"][0]
            cards = [s for s in installed["shapes"] if s.get("parent") == owner]
            assert len(cards) == 2 and all(len(s["ports"]) == 8 for s in cards)
            assert len((await invoke("search", path=name, query=owner))["matches"]) == 3
            assert len([c for c in installed["cells"] if c["text"] == "疎通試験"]) == 3
            failure = await client.call_tool("netcad_apply", arguments={
                "path": name, "revision": placed["revision"],
                "commands": [add, {"op": "set_parent", "id": owner, "parent": cards[0]["id"]}],
            })
            assert failure.isError
            assert (await invoke("inspect", path=name))["revision"] == placed["revision"]
            image = await client.call_tool("netcad_render", arguments={"path": name})
            assert image.content[0].type == "image" and image.content[0].mimeType == "image/png"
            await invoke("export", path=name, output="検証.xlsx")
            assert (Path(tmp) / "検証.xlsx").read_bytes().startswith(b"PK")
            await invoke("apply", path=name, revision=placed["revision"],
                         commands=[{"op": "add_sheet", "name": "作業メモ"},
                                   {"op": "add_sheet", "name": "共有用"}])
            await invoke("export", path=name, output="選択.xlsx", sheets=[3, 1])
            with ZipFile(Path(tmp) / "選択.xlsx") as book:
                xml = ElementTree.fromstring(book.read("xl/workbook.xml"))
                assert [s.get("name") for s in xml.findall(".//{*}sheet")] == [sheet["name"], "共有用"]
            invalid = await client.call_tool("netcad_export", arguments={
                "path": name, "output": "無効.xlsx", "sheets": [],
            })
            assert invalid.isError and not (Path(tmp) / "無効.xlsx").exists()
            print(info.serverInfo.name, info.protocolVersion, [t.name for t in tools])


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("executable", type=Path)
    asyncio.run(check(parser.parse_args().executable))
