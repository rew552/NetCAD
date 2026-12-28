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
    serde_json::from_str(include_str!("../examples/commands.json")).unwrap()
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
fn excel_selection_from_cli_and_mcp_omits_unshared_sheets_and_rejects_invalid_lists() {
    use std::io::Read;
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    cli(dir, &["sample", "test.ncad"], true);
    let bytes = fs::read(dir.join("test.ncad")).unwrap();
    let check = |file: &str, expected: &[&str]| {
        let mut zip = zip::ZipArchive::new(fs::File::open(dir.join(file)).unwrap()).unwrap();
        let mut workbook = String::new();
        zip.by_name("xl/workbook.xml")
            .unwrap()
            .read_to_string(&mut workbook)
            .unwrap();
        let parsed = roxmltree::Document::parse(&workbook).unwrap();
        let names: Vec<_> = parsed
            .descendants()
            .filter(|e| e.tag_name().name() == "sheet")
            .map(|e| e.attribute("name").unwrap())
            .collect();
        assert_eq!(names, expected);
        let mut xml = String::new();
        for i in 0..zip.len() {
            let mut part = zip.by_index(i).unwrap();
            if part.name().ends_with(".xml") {
                part.read_to_string(&mut xml).unwrap();
            }
        }
        // The two core switches are intentionally present in both drawings.
        assert_eq!(xml.contains("WEB-01"), expected.contains(&"物理構成"));
        assert_eq!(
            xml.contains("業務ネットワーク"),
            expected.contains(&"論理構成")
        );
        assert_eq!(xml.contains("作業メモ"), expected.contains(&"作業メモ"));
        assert_eq!(
            xml.contains("管理系の VLAN を追記"),
            expected.contains(&"作業メモ")
        );
    };
    cli(dir, &["export", "test.ncad", "all.xlsx"], true);
    check("all.xlsx", &["物理構成", "論理構成", "作業メモ"]);
    cli(
        dir,
        &["export", "test.ncad", "one.xlsx", "--sheet", "2"],
        true,
    );
    check("one.xlsx", &["論理構成"]);
    cli(
        dir,
        &["export", "test.ncad", "pair.xlsx", "--sheets", "2,1"],
        true,
    );
    check("pair.xlsx", &["物理構成", "論理構成"]);
    for input in ["", "1,", "0", "1,4", "2,2"] {
        cli(
            dir,
            &["export", "test.ncad", "bad.xlsx", "--sheets", input],
            false,
        );
        assert!(!dir.join("bad.xlsx").exists());
    }
    let r = rpc(
        dir,
        vec![
            (
                "netcad_export",
                json!({"path":"test.ncad","output":"two.xlsx","sheets":[2,1]}),
            ),
            (
                "netcad_export",
                json!({"path":"test.ncad","output":"bad.xlsx","sheets":[]}),
            ),
            (
                "netcad_export",
                json!({"path":"test.ncad","output":"bad.xlsx","sheet":1,"sheets":[2]}),
            ),
            (
                "netcad_export",
                json!({"path":"test.ncad","output":"bad.xlsx","sheets":[2,"3"]}),
            ),
            (
                "netcad_export",
                json!({"path":"test.ncad","output":"bad.png","sheets":[1,2]}),
            ),
        ],
    );
    check("two.xlsx", &["物理構成", "論理構成"]);
    assert!(r[3..].iter().all(|v| v["isError"] == true));
    assert!(!dir.join("bad.xlsx").exists() && !dir.join("bad.png").exists());
    assert_eq!(fs::read(dir.join("test.ncad")).unwrap(), bytes);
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

#[test]
fn cli_reports_moved_device_and_following_links_and_finds_effective_network_attributes() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let run = |args: &[&str]| cli(root, args, true);
    let r = run(&["sample", "campus.ncad"]);
    let (doc, _) = storage::read(&root.join("campus.ncad")).unwrap();
    let sheet = &doc.sheets[0];
    let device = sheet.shapes.iter().find(|s| s.name == "WEB-01").unwrap();
    let affected: Vec<_> = sheet
        .links
        .iter()
        .filter(|l| l.start.owner() == Some(device.id) || l.end.owner() == Some(device.id))
        .map(|l| json!(l.id))
        .collect();
    assert_eq!(affected.len(), 2);
    fs::write(
        root.join("move.json"),
        json!([{"op":"move","ids":[device.id],"delta":{"x":1,"y":0}}]).to_string(),
    )
    .unwrap();
    let moved = run(&[
        "apply",
        "campus.ncad",
        "--revision",
        r["revision"].as_str().unwrap(),
        "move.json",
    ]);
    let diff = &moved["diff"]["changed_sheets"][0];
    let updates = diff["updated"].as_array().expect("updated ids");
    assert!(updates.contains(&json!(device.id)) && affected.iter().all(|id| updates.contains(id)));
    let team = sheet
        .shapes
        .iter()
        .find(|s| s.kind.is_bundle() && s.members.iter().all(|id| affected.contains(&json!(id))))
        .unwrap();
    assert!(updates.contains(&json!(team.id)));
    let (after, _) = storage::read(&root.join("campus.ncad")).unwrap();
    let followed = after.sheets[0].shape(team.id).unwrap();
    assert_ne!(team.bounds, followed.bounds);
    assert_eq!(team.members, followed.members);
    assert_eq!(updates.len(), 4);
    assert_eq!(diff["added"], json!([]));
    let matches = run(&["search", "campus.ncad", "192.0.2.0/24"]);
    let hits = matches["matches"].as_array().unwrap();
    let trunk = doc.sheets[1]
        .links
        .iter()
        .find(|l| !l.trunk.is_empty())
        .unwrap();
    assert!(hits.iter().any(|hit| hit["id"] == json!(trunk.id)));
    let by_label = run(&["search", "campus.ncad", "トランク"]);
    assert!(
        by_label["matches"]
            .as_array()
            .unwrap()
            .iter()
            .any(|hit| hit["id"] == json!(trunk.id))
    );
    for name in ["業務系", "業務ネットワーク", "凡例"] {
        assert!(hits.iter().any(|hit| hit["name"] == name), "missing {name}");
    }
    assert!(!hits.iter().any(|hit| hit["name"] == "管理ネットワーク"));
    let port = &device.port_layout()[0];
    let found = run(&["search", "campus.ncad", &port.id.to_string()]);
    let matches = found["matches"].as_array().unwrap();
    let hit = matches.iter().find(|h| h["kind"] == "port").unwrap();
    assert_eq!(hit["at"], json!(port.point.shifted(netcad::pt(1, 0))));
    assert!(matches.iter().any(|h| h["kind"] == "link"));

    // A definition-only change still changes the visible network, trunk and legend.
    let mut p = doc
        .presets
        .iter()
        .find(|p| p.name == "業務系")
        .unwrap()
        .clone();
    p.style.stroke = Some("#B83025".into());
    fs::write(
        root.join("preset.json"),
        json!([{"op":"update_preset","preset":p,"confirm":true}]).to_string(),
    )
    .unwrap();
    let changed = run(&[
        "apply",
        "campus.ncad",
        "--revision",
        moved["revision"].as_str().unwrap(),
        "preset.json",
    ]);
    let sheets = changed["diff"]["changed_sheets"].as_array().unwrap();
    assert_eq!(sheets.len(), 1);
    assert_eq!(sheets[0]["id"], json!(doc.sheets[1].id));
    let changed_ids = sheets[0]["updated"].as_array().unwrap();
    for hit in hits.iter().filter(|h| h["object"].is_string()) {
        assert!(changed_ids.contains(&hit["object"]));
    }

    let mut local = doc.clone();
    let segment = &mut local.sheets[1].shapes[0];
    let id = segment.id;
    segment
        .attrs
        .insert("subnet".into(), "203.0.113.0/24".into());
    let has = |q| {
        netcad::integration::search(&local, q, 100)
            .iter()
            .any(|h| h.id == Some(id))
    };
    assert!(has("203.0.113.0/24"));
    assert!(!has("192.0.2.0/24"));
}
#[test]
fn unknown_legend_sample_fields_block_inspection_and_overwrite() {
    use netcad::{Kind, Shape, rect};
    let mut edit = Editor::new();
    edit.apply(&[Command::AddShape {
        shape: Shape::new(Kind::Region, "西棟", rect(1, 1, 4, 4)),
    }])
    .unwrap();
    let mut legend = Shape::new(Kind::Legend, "凡例", rect(1, 9, 6, 1));
    legend.entries = edit.doc().legend_candidates(edit.sheet(), &[]);
    edit.apply(&[Command::AddShape { shape: legend }]).unwrap();
    let good = storage::encode(edit.doc()).unwrap();
    assert_eq!(storage::decode(&good).unwrap(), *edit.doc());
    let mut future: Value = serde_json::from_slice(&good).unwrap();
    let sample = &mut future["sheets"][0]["shapes"][1]["entries"][0]["sample"];
    assert_eq!(*sample, json!({"kind":"region"}));
    sample["future"] = json!("保留");

    let dir = tempdir().unwrap();
    let file = dir.path().join("新形式.ncad");
    let bytes = serde_json::to_vec(&future).unwrap();
    fs::write(&file, &bytes).unwrap();
    let rev = storage::revision(&file).unwrap().unwrap();
    fs::write(
        dir.path().join("edit.json"),
        r#"[{"op":"set_cell","at":{"x":0,"y":0},"text":"new"}]"#,
    )
    .unwrap();
    cli(
        dir.path(),
        &["apply", "新形式.ncad", "--revision", &rev, "edit.json"],
        false,
    );
    cli(dir.path(), &["inspect", "新形式.ncad", "--summary"], false);
    assert_eq!(fs::read(file).unwrap(), bytes);
    assert!(storage::decode(&bytes).is_err());
}

#[test]
fn portable_library_and_cli_produce_the_same_nested_layout_as_the_editor() {
    use netcad::{parts::Library, pt};
    let dir = tempdir().unwrap();
    let p = dir.path();
    let call = |args: &[&str]| cli(p, args, true);
    fs::write(
        p.join("部品.ncadlib"),
        include_bytes!("../resources/standard.ncadlib"),
    )
    .unwrap();
    let lib = Library::standard().unwrap();
    let found = call(&["search", "部品.ncadlib", "シャーシ"]);
    let hit = found["matches"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "モジュール式スイッチ")
        .unwrap();
    let root = lib
        .get(serde_json::from_value(hit["id"].clone()).unwrap())
        .unwrap();
    let card = lib.get(root.additions[0]).unwrap();
    let inspect = call(&["inspect", "部品.ncadlib"]);
    assert_eq!(
        serde_json::from_value::<Library>(inspect["library"].clone()).unwrap(),
        lib
    );
    let rev = call(&["new", "SW.ncad"]);
    let apply = |ops: Value, rev: &Value, ok| {
        fs::write(p.join("コマンド.json"), ops.to_string()).unwrap();
        cli(
            p,
            &[
                "apply",
                "SW.ncad",
                "--revision",
                rev.as_str().unwrap(),
                "コマンド.json",
            ],
            ok,
        )
    };
    let placed = apply(
        json!([{"op":"place_part","part":root,"at":pt(2,1)}]),
        &rev["revision"],
        true,
    );
    let parent = placed["diff"]["changed_sheets"][0]["added"][0].clone();
    let mut e = Editor::from_document(storage::read(&p.join("SW.ncad")).unwrap().0).unwrap();
    let add = json!({"op":"place_part","part":card,"parent":parent});
    let ops = json!([add, add]);
    e.apply(&serde_json::from_value::<Vec<Command>>(ops.clone()).unwrap())
        .unwrap();
    let next = apply(ops, &placed["revision"], true);
    let path = p.join("SW.ncad");
    let (doc, rev) = storage::read(&path).unwrap();
    assert_eq!(rev, next["revision"]);
    let summary = |s: &netcad::Sheet| {
        s.shapes
            .iter()
            .map(|x| (x.bounds, x.parent, x.ports.len(), x.part))
            .collect::<Vec<_>>()
    };
    assert_eq!(summary(&doc.sheets[0]), summary(e.sheet()));
    let child = doc.sheets[0].shapes[1].id;
    let original = fs::read(&path).unwrap();
    apply(
        json!([add,{"op":"set_parent","id":parent,"parent":child}]),
        &next["revision"],
        false,
    );
    assert_eq!(original, fs::read(&path).unwrap());
    call(&["export", "SW.ncad", "SW.xlsx"]);
}

#[test]
fn add_vm_to_selected_pg_via_editor_cli_and_mcp() {
    use netcad::{parts::Library, pt};
    let lib = Library::decode(include_bytes!(
        "../resources/libraries/VMware_vSphere.ncadlib"
    ))
    .unwrap();
    let find = |name: &str| lib.parts.iter().find(|p| p.name() == name).unwrap();
    let host = find("ESXi 内部ネットワーク");
    let guest = find("VM と仮想 NIC");
    let mut e = Editor::new();
    e.apply(&[Command::PlacePart {
        part: Box::new(host.clone()),
        at: Some(pt(1, 1)),
        parent: None,
    }])
    .unwrap();
    let owner = e.sheet().shapes[0].id;
    let target = e
        .sheet()
        .shapes
        .iter()
        .find(|s| s.name == "PG-業務")
        .unwrap()
        .id;
    let commands = json!([{"op":"place_part_connected","part":guest,"parent":owner,"source":guest.connection.as_ref().unwrap().source,"target":target}]);
    let dir = tempdir().unwrap();
    let p = dir.path();
    fs::write(p.join("command.json"), commands.to_string()).unwrap();
    let data = storage::encode(e.doc()).unwrap();
    for path in ["cli.ncad", "mcp.ncad"] {
        fs::write(p.join(path), &data).unwrap();
    }
    let (_, rev) = storage::read(&p.join("cli.ncad")).unwrap();
    e.apply(&serde_json::from_value::<Vec<Command>>(commands.clone()).unwrap())
        .unwrap();
    cli(
        p,
        &["apply", "cli.ncad", "--revision", &rev, "command.json"],
        true,
    );
    let reply = rpc(
        p,
        vec![(
            "netcad_apply",
            json!({"path":"mcp.ncad","revision":rev,"commands":commands}),
        )],
    );
    assert_ne!(reply[2]["isError"], true, "{:?}", reply[2]);
    for path in ["cli.ncad", "mcp.ncad"] {
        let (actual, _) = storage::read(&p.join(path)).unwrap();
        let s = &actual.sheets[0];
        let link = s.links.last().unwrap();
        assert_eq!(link.relation, netcad::Relation::Network);
        assert_eq!(link.end.owner(), Some(target));
        let vnic = s.shape(link.start.owner().unwrap()).unwrap();
        assert_eq!(vnic.name, "vNIC0");
        assert_ne!(vnic.id, guest.connection.as_ref().unwrap().source);
        let vm = s.shape(vnic.parent.unwrap()).unwrap();
        assert_eq!(vm.name, "VM-02");
        assert_eq!(vm.parent, Some(owner));
        assert_eq!(link.route, e.sheet().links.last().unwrap().route);
        assert_eq!(s.shapes.len(), e.sheet().shapes.len());
    }
}

#[test]
fn search_matches_a_shared_lans_effective_vlan_and_preserves_an_explicit_name() {
    use netcad::{Kind, Shape, rect};
    let mut e = Editor::new();
    let mut p = netcad::Preset {
        id: netcad::Id::new_v4(),
        name: "管理系".into(),
        category: netcad::Category::Network,
        ..Default::default()
    };
    p.attrs.insert("vlan".into(), "100".into());
    let mut lan = Shape::new(Kind::Segment, "", rect(1, 5, 24, 3));
    lan.preset = Some(p.id);
    lan.show_details = true;
    lan.attrs.insert("vlan".into(), "137".into());
    e.apply(&[
        Command::AddPreset { preset: p },
        Command::AddShape { shape: lan.clone() },
    ])
    .unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path().join("lan.ncad");
    for (title, expected) in [("", "管理系  VLAN 137"), ("拠点間", "拠点間")] {
        lan.name = title.into();
        e.apply(&[Command::UpdateShape { shape: lan.clone() }])
            .unwrap();
        fs::write(&path, storage::encode(e.doc()).unwrap()).unwrap();
        let result = cli(dir.path(), &["search", "lan.ncad", "VLAN 137"], true);
        let hits = result["matches"].as_array().unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0]["name"], expected);
        assert_eq!(hits[0]["id"], lan.id.to_string());
    }
    // A number-only definition is still searchable by its original ID,
    // but that number is no longer the VLAN of this particular LAN.
    let mut numbered = e.doc().preset(lan.preset.unwrap()).unwrap().clone();
    numbered.name = "VLAN 100".into();
    e.apply(&[Command::UpdatePreset {
        preset: numbered,
        confirm: true,
    }])
    .unwrap();
    let old = netcad::integration::search(e.doc(), "VLAN 100", 100);
    assert_eq!(old.len(), 1);
    assert_eq!(old[0].kind, "preset");
}
