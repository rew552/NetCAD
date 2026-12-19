use netcad::{Command, Editor, storage};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command as Process, Stdio},
};
use tempfile::tempdir;
const BIN: &str = env!("CARGO_BIN_EXE_netcad-cli");
fn cli(dir: &Path, args: &[&str], ok: bool) -> Value {
    let output = Process::new(BIN)
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.success(), ok, "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap_or_else(|_| panic!("{output:?}"))
}
fn batch() -> Value {
    let a = "2481ee99-542a-426e-be64-a408d17a7baf";
    let b = "c450331d-c6bf-4688-8f21-3998b86cb3d6";
    json!([
        {"op":"add_shape","shape":{"id":a,"kind":"device","name":"Core 東京","bounds":{"x":4,"y":5,"w":8,"h":2}}},
        {"op":"add_shape","shape":{"id":b,"kind":"device","name":"Edge","bounds":{"x":4,"y":15,"w":8,"h":2}}},
        {"op":"add_ports","shape":a,"side":"bottom","prefix":"GE","start":"01","count":4},
        {"op":"add_link","link":{"name":"10G","start":{"kind":"anchor","shape":a,"side":"bottom","offset":4},"end":{"kind":"anchor","shape":b,"side":"top","offset":4}}},
        {"op":"set_cell","at":{"x":2,"y":5},"text":"回線表"}
    ])
}
#[test]
fn separate_process_matches_command_layer_and_reports_diff() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    let call = |cmd: &[&str]| cli(p, cmd, true);
    let r = call(&["new", "図.ncad"]);
    let revision = r["revision"].as_str().unwrap();
    let (doc, rev) = storage::read(&p.join("図.ncad")).unwrap();
    assert_eq!(rev, revision);
    let mut e = Editor::from_document(doc).unwrap();
    let cmds: Vec<Command> = serde_json::from_value(batch()).unwrap();
    e.apply(&cmds).unwrap();
    fs::write(p.join("cmd.json"), batch().to_string()).unwrap();
    let answer = call(&["apply", "図.ncad", "--revision", revision, "cmd.json"]);
    assert_ne!(answer["revision"], revision);
    assert_eq!(
        answer["diff"]["changed_sheets"].as_array().unwrap().len(),
        1
    );
    let inspection = call(&["inspect", "図.ncad"]);
    let d: netcad::Document = serde_json::from_value(inspection["document"].clone()).unwrap();
    assert_eq!(d.sheets[0].links[0].route, e.sheet().links[0].route);
    assert_eq!(d.sheets[0].shapes[0].bounds, e.sheet().shapes[0].bounds);
    assert_eq!(
        call(&["search", "図.ncad", "core"])["matches"][0]["name"],
        "Core 東京"
    );
    assert_eq!(
        call(&["search", "図.ncad", "GE02"])["matches"][0]["kind"],
        "port"
    );
    call(&["export", "図.ncad", "日本語.xlsx"]);
    assert!(fs::read(p.join("日本語.xlsx")).unwrap().starts_with(b"PK"));
    assert_eq!(
        cli(p, &["export", "図.ncad", "日本語.xlsx"], false)["error"]["code"],
        "exists"
    );
    call(&["export", "図.ncad", "日本語.svg"]);
    assert!(
        fs::read_to_string(p.join("日本語.svg"))
            .unwrap()
            .contains("GE04")
    );
    assert!(call(&["schema"]).to_string().contains("set_cell"));
}
#[test]
fn separate_process_cannot_modify_leased_changed_or_invalid_document() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    let path = p.join("test.ncad");
    let r = cli(p, &["new", "test.ncad"], true);
    let rev = r["revision"].as_str().unwrap();
    let update = |revision: &str| {
        cli(
            p,
            &["apply", "test.ncad", "--revision", revision, "cmd.json"],
            false,
        )["error"]["code"]
            .clone()
    };
    let bytes = fs::read(&path).unwrap();
    let lease = storage::Lease::acquire(&path).unwrap();
    fs::write(p.join("cmd.json"), batch().to_string()).unwrap();
    assert_eq!(update(rev), "locked");
    assert_eq!(cli(p, &["inspect", "test.ncad"], true)["revision"], rev);
    drop(lease);
    assert_eq!(update(&"0".repeat(64)), "conflict");
    let mut bad = batch();
    bad.as_array_mut()
        .unwrap()
        .push(json!({"op":"set_cell","at":{"x":-1,"y":0},"text":"bad"}));
    fs::write(p.join("cmd.json"), bad.to_string()).unwrap();
    assert_eq!(update(rev), "invalid");
    assert_eq!(bytes, fs::read(path).unwrap());
}
fn rpc(dir: &Path, calls: Vec<(&str, Value)>) -> Vec<Value> {
    let mut child = Process::new(BIN)
        .args(["mcp", "--root"])
        .arg(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut msgs = vec![
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","clientInfo":{"name":"test","version":"1"},"capabilities":{}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
    ];
    for (i, (name, args)) in calls.into_iter().enumerate() {
        msgs.push(json!({"jsonrpc":"2.0","id":3+i,"method":"tools/call","params":{"name":name,"arguments":args}}));
    }
    for msg in msgs {
        writeln!(input, "{msg}").unwrap();
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str::<Value>(s).unwrap()["result"].clone())
        .collect()
}
#[test]
fn mcp_edits_searches_renders_and_exports_in_bound_directory() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    let file = json!({"path":"test.ncad"});
    let r = rpc(p, vec![("netcad_new", file.clone())]);
    assert_eq!(r[0]["serverInfo"]["name"], "NetCAD");
    assert!(
        r[1]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "netcad_apply")
    );
    let rev = &r[2]["structuredContent"]["revision"];
    let result = rpc(
        p,
        vec![
            (
                "netcad_apply",
                json!({"path":"test.ncad","revision":rev,"commands":batch()}),
            ),
            ("netcad_search", json!({"path":"test.ncad","query":"東京"})),
            ("netcad_inspect", file.clone()),
            ("netcad_render", file),
            (
                "netcad_export",
                json!({"path":"test.ncad","output":"test.xlsx"}),
            ),
            (
                "netcad_apply",
                json!({"path":"test.ncad","revision":rev,"commands":batch()}),
            ),
        ],
    );
    assert_eq!(result[2]["isError"], false);
    assert_eq!(
        result[3]["structuredContent"]["matches"][0]["name"],
        "Core 東京"
    );
    assert_eq!(
        result[4]["structuredContent"]["document"]["sheets"][0]["links"][0]["name"],
        "10G"
    );
    assert_eq!(result[5]["content"][0]["type"], "image");
    assert!(
        result[5]["content"][0]["data"]
            .as_str()
            .unwrap()
            .starts_with("iVBOR")
    );
    assert!(p.join("test.xlsx").is_file());
    assert_eq!(result[7]["isError"], true);
}
#[test]
fn mcp_rejects_escape_unsupported_extensions_and_silent_overwrite() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("allowed");
    fs::create_dir(&root).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path(), root.join("outside")).unwrap();
    let r = rpc(
        &root,
        vec![
            ("netcad_new", json!({"path":"file.ncad"})),
            ("netcad_new", json!({"path":"file.ncad"})),
            ("netcad_new", json!({"path":"../parent.ncad"})),
            ("netcad_new", json!({"path":"outside/escaped.ncad"})),
            (
                "netcad_export",
                json!({"path":"file.ncad","output":"file.ncad"}),
            ),
            (
                "netcad_export",
                json!({"path":"file.ncad","output":"../parent.png"}),
            ),
            ("netcad_new", json!({"path":"anything.exe"})),
            ("netcad_inspect", json!({"path":"file.ncad","invalid":1})),
        ],
    );
    for result in &r[3..] {
        assert_eq!(result["isError"], true, "{result}");
    }
    assert!(!dir.path().join("parent.ncad").exists());
    assert!(!dir.path().join("escaped.ncad").exists());
    assert!(!root.join("anything.exe").exists());
}
