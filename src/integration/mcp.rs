//! Local JSON-RPC, one message per line. This process holds no GUI state and opens no sockets.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    fs,
    io::{BufRead, Read, Write},
    path::{Component, PathBuf},
};
const PROTOCOL: &str = "2025-11-25";
fn list() -> Value {
    let path =
        json!({"type":"string","description":"Relative .ncad path within the configured root"});
    let source = json!({"type":"string","description":"Relative .ncad document or .ncadlib library path within the configured root"});
    let sheet = json!({"type":"integer","minimum":1,"default":1});
    let mut tools = vec![];
    let mut add = |name: &str,
                   description: &str,
                   properties: Value,
                   required: &[&str],
                   read: bool| {
        tools.push(json!({"name":name,"description":description,"inputSchema":{"type":"object","properties":properties,"required":required,"additionalProperties":false},
            "annotations":{"readOnlyHint":read,"destructiveHint":name=="netcad_apply","openWorldHint":false}}));
    };
    add(
        "netcad_new",
        "Create a blank document, failing if it already exists.",
        json!({"path":path}),
        &["path"],
        false,
    );
    add(
        "netcad_inspect",
        "Read a saved document or component library, optionally as a summary. Use library.parts entries as place_part inputs.",
        json!({"path":source,"summary":{"type":"boolean"}}),
        &["path"],
        true,
    );
    add(
        "netcad_search",
        "Search a document by name, ID, text or attributes, or a library by name, ID, category or aliases. Up to 1000 hits.",
        json!({"path":source,"query":{"type":"string"}}),
        &["path", "query"],
        true,
    );
    add(
        "netcad_schema",
        "Return the JSON Schema of an edit batch. Coordinates are zero-based cells.",
        json!({}),
        &[],
        true,
    );
    add(
        "netcad_apply",
        "Atomically edit a saved document. Use the current revision and the commands from netcad_schema.",
        json!({"path":path,"revision":{"type":"string"},"commands":{"type":"array","minItems":1,"maxItems":4096,"items":{"type":"object","properties":{"op":{"type":"string"}},"required":["op"]}}}),
        &["path", "revision", "commands"],
        false,
    );
    add(
        "netcad_export",
        "Export to a new XLSX (all sheets by default), SVG or PNG (first sheet by default). Use sheet or, for XLSX only, sheets in 1-based numbering. XLSX preserves document order. Allowed VLANs remain in XLSX alternative text and SVG titles even when labels are hidden.",
        json!({"path":path,"output":{"type":"string"},"sheet":{"type":"integer","minimum":1},
            "sheets":{"type":"array","items":{"type":"integer","minimum":1},"minItems":1,"maxItems":256,"uniqueItems":true}}),
        &["path", "output"],
        false,
    );
    add(
        "netcad_render",
        "Read a saved sheet as a PNG image. Sheet numbering starts at 1.",
        json!({"path":path,"sheet":sheet}),
        &["path"],
        true,
    );
    json!({"tools":tools})
}
/// Resolve directories first. Reject alternate streams and links to arbitrary files.
fn confined(root: &Path, name: &str) -> Result<PathBuf> {
    let path = Path::new(name);
    ensure!(
        !name.is_empty()
            && !name.contains(':')
            && path.components().all(|c| matches!(c, Component::Normal(_))),
        "ルート内の相対パスを指定してください"
    );
    let path = root.join(path);
    ensure!(
        !path.is_symlink(),
        "リンクを経由するファイルは使用できません"
    );
    let actual = storage::normalize(&path)?;
    ensure!(
        actual.starts_with(root) && actual != root,
        "許可されたフォルダーの外は使用できません"
    );
    Ok(actual)
}
fn call(root: &Path, name: &str, args: Value) -> Result<Value> {
    let tools = list();
    let tool = tools["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == name)
        .ok_or_else(|| Error::invalid("不明なツールです"))?;
    let object = args
        .as_object()
        .ok_or_else(|| Error::invalid("引数はオブジェクトで指定してください"))?;
    for (k, v) in object {
        let ty = &tool["inputSchema"]["properties"][k]["type"];
        let valid = match ty.as_str() {
            Some("string") => v.is_string(),
            Some("integer") => v.is_u64() && v.as_u64() != Some(0),
            Some("boolean") => v.is_boolean(),
            Some("array") => v.is_array(),
            _ => false,
        };
        ensure!(valid, "不明または不正な引数です。{k}");
    }
    for key in tool["inputSchema"]["required"].as_array().unwrap() {
        ensure!(
            object.contains_key(key.as_str().unwrap()),
            "必須の引数がありません。{key}"
        );
    }
    let file = |key: &str| confined(root, args[key].as_str().unwrap_or_default());
    let sheet = args
        .get("sheet")
        .map(|v| serde_json::from_value::<usize>(v.clone()))
        .transpose()?;
    let value = match name {
        "netcad_new" => create(&file("path")?, Document::default())?,
        "netcad_inspect" => inspect(&file("path")?, args["summary"].as_bool().unwrap_or(false))?,
        "netcad_search" => find(&file("path")?, args["query"].as_str().unwrap())?,
        "netcad_schema" => schema(),
        "netcad_apply" => {
            let commands: Vec<Command> = serde_json::from_value(args["commands"].clone())?;
            apply(
                &file("path")?,
                args["revision"].as_str().unwrap(),
                &commands,
            )?
        }
        "netcad_export" => {
            let sheets = args
                .get("sheets")
                .cloned()
                .map(serde_json::from_value)
                .transpose()?;
            export_file(&file("path")?, &file("output")?, sheet, sheets)?
        }
        "netcad_render" => {
            let (revision, image) = render_file(
                &file("path")?,
                sheet.as_ref().map(std::slice::from_ref),
                "png",
            )?;
            ensure!(
                image.bytes.len() <= 16 * 1024 * 1024,
                "画像が大きすぎます。netcad_export で保存してください"
            );
            return Ok(
                json!({"isError":false,"content":[{"type":"image","mimeType":"image/png","data":STANDARD.encode(image.bytes)},{"type":"text","text":revision}],"structuredContent":{"revision":revision,"warnings":image.warnings}}),
            );
        }
        _ => return Err(Error::invalid("不明なツールです")),
    };
    Ok(
        json!({"isError":false,"content":[{"type":"text","text":value.to_string()}],"structuredContent":value}),
    )
}
#[derive(Default)]
enum Phase {
    #[default]
    Start,
    Waiting,
    Ready,
}
fn failure(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
fn respond(root: &Path, phase: &mut Phase, msg: Value) -> Option<Value> {
    let id = &msg["id"];
    if msg["jsonrpc"] != "2.0" || !msg["method"].is_string() {
        return Some(failure(id, -32600, "Invalid request"));
    }
    let method = msg["method"].as_str()?;
    if msg.get("id").is_none() {
        if method == "notifications/initialized" && matches!(phase, Phase::Waiting) {
            *phase = Phase::Ready;
        }
        return None;
    }
    if !id.is_string() && !id.is_i64() && !id.is_u64() {
        return Some(failure(&Value::Null, -32600, "Invalid request id"));
    }
    let params = &msg["params"];
    let result = match method {
        "ping" => json!({}),
        "initialize" if matches!(phase, Phase::Start) => {
            let Some(v) = params["protocolVersion"].as_str() else {
                return Some(failure(id, -32602, "Missing protocolVersion"));
            };
            let version = if ["2025-03-26", "2025-06-18", PROTOCOL].contains(&v) {
                v
            } else {
                PROTOCOL
            };
            *phase = Phase::Waiting;
            json!({"protocolVersion":version,"capabilities":{"tools":{"listChanged":false}},"serverInfo":{"name":"NetCAD","version":env!("CARGO_PKG_VERSION")}})
        }
        _ if !matches!(phase, Phase::Ready) => return Some(failure(id, -32002, "Not initialized")),
        "tools/list" => list(),
        "tools/call" => {
            let Some(name) = params["name"].as_str() else {
                return Some(failure(id, -32602, "Missing tool name"));
            };
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            call(root,name,args).unwrap_or_else(|err|json!({"isError":true,"content":[{"type":"text","text":json!({"error":err}).to_string()}],"structuredContent":{"error":err}}))
        }
        _ => return Some(failure(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
pub(super) fn serve(root: &Path, mut input: impl BufRead, mut out: impl Write) -> Result<()> {
    let root = fs::canonicalize(root)?;
    ensure!(root.is_dir(), "作業フォルダーを指定してください");
    let mut phase = Phase::default();
    let mut bytes = vec![];
    loop {
        bytes.clear();
        if input
            .by_ref()
            .take(MAX_DOCUMENT as u64 + 1)
            .read_until(b'\n', &mut bytes)?
            == 0
        {
            break;
        }
        let answer = if bytes.len() > MAX_DOCUMENT {
            if !bytes.ends_with(b"\n") {
                input.skip_until(b'\n')?;
            }
            Some(failure(&Value::Null, -32600, "Message too large"))
        } else {
            match serde_json::from_slice(&bytes) {
                Ok(msg) => respond(&root, &mut phase, msg),
                Err(_) => Some(failure(&Value::Null, -32700, "Parse error")),
            }
        };
        if let Some(answer) = answer {
            serde_json::to_writer(&mut out, &answer)?;
            writeln!(out)?;
            out.flush()?;
        }
    }
    Ok(())
}
