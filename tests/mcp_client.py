"""Optional protocol and schema check using the official Python MCP SDK."""
import argparse
import asyncio
import tempfile
from pathlib import Path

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
            batch = [{"op": "set_cell", "at": {"x": 0, "y": 1}, "text": "疎通試験"}]
            Draft202012Validator(schema).validate(batch)
            result = await invoke("apply", path=name, revision=created["revision"], commands=batch)
            assert (await invoke("inspect", path=name))["revision"] == result["revision"]
            assert (await invoke("search", path=name, query="試験"))["matches"][0]["name"] == "疎通試験"
            image = await client.call_tool("netcad_render", arguments={"path": name})
            assert image.content[0].type == "image" and image.content[0].mimeType == "image/png"
            await invoke("export", path=name, output="検証.xlsx")
            assert (Path(tmp) / "検証.xlsx").read_bytes().startswith(b"PK")
            print(info.serverInfo.name, info.protocolVersion, [t.name for t in tools])


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("executable", type=Path)
    asyncio.run(check(parser.parse_args().executable))
