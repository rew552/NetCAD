//! File-oriented operations shared by the command line and the local MCP transport.
mod cli;
mod mcp;
mod search;
use crate::*;
pub use cli::run;
pub use search::{Hit, search};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

fn document_path(path: &Path) -> Result<()> {
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("ncad")),
        ".ncad 文書を指定してください"
    );
    Ok(())
}
fn create(path: &Path, doc: Document) -> Result<Value> {
    document_path(path)?;
    let mut lease = storage::Lease::acquire(path)?;
    let revision = lease.save(&doc, None)?;
    Ok(json!({"revision":revision,"sheet":doc.sheets[0].id}))
}
fn read_parts(path: &Path) -> Result<Option<(parts::Library, String)>> {
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("ncadlib"))
    {
        return Ok(None);
    }
    let bytes = storage::bounded_read(path, MAX_DOCUMENT)?;
    Ok(Some((
        parts::Library::decode(&bytes)?,
        storage::hash(&bytes),
    )))
}

fn part_info(p: &parts::Part) -> Value {
    json!({"id":p.id(),"name":p.name(),"category":p.category,"aliases":p.aliases,
        "uses":p.uses, "template":p.template, "connection":p.connection,"additions":p.additions,"bounds":p.bounds(),"shapes":p.drawing.shapes.len(),
        "ports":p.drawing.shapes.iter().map(|s| s.ports.len()).sum::<usize>()})
}

fn inspect(path: &Path, summary: bool) -> Result<Value> {
    if let Some((lib, revision)) = read_parts(path)? {
        if summary {
            let parts = lib.parts.iter().map(part_info).collect::<Vec<_>>();
            return Ok(json!({"revision":revision,"version":lib.version,"parts":parts}));
        }
        return Ok(json!({"revision":revision,"library":lib}));
    }
    document_path(path)?;
    let (d, rev) = storage::read(path)?;
    if summary {
        let sheets: Vec<_> = d
            .sheets
            .iter()
            .map(|s| json!({"id":s.id,"name":s.name,"cells":s.cells.len(),"objects":s.order.len()}))
            .collect();
        Ok(json!({"revision":rev,"sheets":sheets,"presets":d.presets.len()}))
    } else {
        Ok(json!({"revision":rev,"document":d}))
    }
}
fn find(path: &Path, query: &str) -> Result<Value> {
    if let Some((lib, revision)) = read_parts(path)? {
        let by_id = Id::parse_str(query).ok();
        let mut found = lib
            .parts
            .iter()
            .filter(|p| Some(p.id()) == by_id || p.matches(query));
        let matches = found.by_ref().take(1000).map(part_info).collect::<Vec<_>>();
        return Ok(
            json!({"revision":revision,"matches":matches,"truncated":found.next().is_some()}),
        );
    }
    document_path(path)?;
    let (d, rev) = storage::read(path)?;
    let mut matches = search(&d, query, 1001);
    let truncated = matches.len() > 1000;
    matches.truncate(1000);
    Ok(json!({"revision":rev,"matches":matches,"truncated":truncated}))
}
fn modified<T: PartialEq>(before: &[T], after: &[T], id: impl Fn(&T) -> Id) -> HashSet<Id> {
    let previous: HashMap<_, _> = before.iter().map(|x| (id(x), x)).collect();
    after
        .iter()
        .filter_map(|x| {
            let key = id(x);
            previous
                .get(&key)
                .is_some_and(|&old| old != x)
                .then_some(key)
        })
        .collect()
}
fn updated_ids(before: &Sheet, after: &Sheet, presets: &HashSet<Id>) -> Vec<Id> {
    let mut ids = modified(&before.shapes, &after.shapes, |x| x.id);
    ids.extend(modified(&before.links, &after.links, |x| x.id));
    ids.extend(modified(&before.breakouts, &after.breakouts, |x| x.id));
    if !presets.is_empty() {
        let has = |id: Option<Id>| id.is_some_and(|id| presets.contains(&id));
        for shape in &after.shapes {
            if has(shape.preset) || shape.entries.iter().any(|e| has(e.preset)) {
                ids.insert(shape.id);
            }
        }
        for link in &after.links {
            if has(link.preset) || link.trunk.iter().any(|id| presets.contains(id)) {
                ids.insert(link.id);
            }
        }
        ids.extend(
            after
                .breakouts
                .iter()
                .filter(|b| has(b.preset))
                .map(|b| b.id),
        );
    }
    let existing: HashSet<_> = before.order.iter().collect();
    after
        .order
        .iter()
        .copied()
        .filter(|id| existing.contains(id) && ids.contains(id))
        .collect()
}
fn diff(old: &Document, new: &Document) -> Value {
    let mut changed = vec![];
    let mut removed = vec![];
    let presets = modified(&old.presets, &new.presets, |p| p.id);
    for (index, sheet) in new.sheets.iter().enumerate() {
        let previous = old.sheets.iter().find(|s| s.id == sheet.id);
        let updated = previous
            .map(|s| updated_ids(s, sheet, &presets))
            .unwrap_or_default();
        if updated.is_empty() && old.sheets.get(index) == Some(sheet) {
            continue;
        }
        let before: std::collections::HashSet<_> = previous
            .into_iter()
            .flat_map(|s| s.order.iter().copied())
            .collect();
        let after: std::collections::HashSet<_> = sheet.order.iter().copied().collect();
        let added: Vec<_> = sheet
            .order
            .iter()
            .filter(|id| !before.contains(id))
            .collect();
        let deleted: Vec<_> = previous
            .into_iter()
            .flat_map(|s| &s.order)
            .filter(|id| !after.contains(id))
            .collect();
        let cells_updated = sheet
            .cells
            .iter()
            .filter(|c| previous.and_then(|s| s.cell(c.at)) != Some(c))
            .count();
        let cells_removed = previous
            .into_iter()
            .flat_map(|s| &s.cells)
            .filter(|c| sheet.cell(c.at).is_none())
            .count();
        changed.push(
            json!({"id":sheet.id,"name":sheet.name,"index":index,"added":added,"deleted":deleted,
            "updated":updated,
            "order_changed":previous.is_some_and(|s|s.order!=sheet.order),
            "groups_changed":previous.is_some_and(|s|s.groups!=sheet.groups),
            "merges_changed":previous.is_some_and(|s|s.merges!=sheet.merges),
            "cells_updated":cells_updated,"cells_removed":cells_removed,"cell_count":sheet.cells.len(),"object_count":sheet.order.len()}),
        );
    }
    for s in &old.sheets {
        if new.sheets.iter().all(|x| x.id != s.id) {
            removed.push(s.id);
        }
    }
    json!({"changed_sheets":changed,"deleted_sheets":removed,"presets_changed":old.presets!=new.presets,"assets_changed":old.assets!=new.assets})
}
fn apply(path: &Path, expected: &str, commands: &[Command]) -> Result<Value> {
    document_path(path)?;
    ensure!(!commands.is_empty(), "編集コマンドがありません");
    let mut lease = storage::Lease::acquire(path)?;
    let (doc, rev) = storage::read(lease.path())?;
    if rev != expected {
        return Err(Error::new(
            "conflict",
            "指定したリビジョンが古いため、文書を読み直してください",
        ));
    }
    let mut e = Editor::from_document(doc)?;
    let original = e.snapshot();
    e.apply(commands)?;
    let changes = diff(&original, e.doc());
    let revision = if e.dirty() {
        lease.save(e.doc(), Some(expected))?
    } else {
        rev
    };
    Ok(json!({"revision":revision,"diff":changes,"applied":commands.len(),"sheet":e.sheet().id}))
}
fn render_file(
    path: &Path,
    selection: Option<&[usize]>,
    kind: &str,
) -> Result<(String, export::Output)> {
    document_path(path)?;
    let (d, rev) = storage::read(path)?;
    let Some(numbers) = selection else {
        return Ok((rev, export::generate(&d, 0, kind)?));
    };
    ensure!(
        !numbers.is_empty()
            && numbers.len() <= d.sheets.len()
            && numbers.iter().all(|n| (1..=d.sheets.len()).contains(n)),
        "シート番号が範囲外です。1から指定してください"
    );
    let output = if kind == "xlsx" {
        let ids: Vec<_> = numbers.iter().map(|n| d.sheets[n - 1].id).collect();
        export::xlsx_sheets(&d, &ids)?
    } else {
        ensure!(numbers.len() == 1, "画像は1シートずつ出力してください");
        export::generate(&d, numbers[0] - 1, kind)?
    };
    Ok((rev, output))
}
fn export_file(
    path: &Path,
    out: &Path,
    sheet: Option<usize>,
    sheets: Option<Vec<usize>>,
) -> Result<Value> {
    let kind = out
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    ensure!(
        sheets.is_none() || (kind == "xlsx" && sheet.is_none()),
        "sheets は XLSX 専用です。sheet とは同時に指定できません"
    );
    let selection = sheets
        .as_deref()
        .or_else(|| sheet.as_ref().map(std::slice::from_ref));
    let (rev, output) = render_file(path, selection, &kind)?;
    storage::create_output(out, &output.bytes)?;
    Ok(json!({"revision":rev,"bytes":output.bytes.len(),"warnings":output.warnings}))
}
fn schema() -> Value {
    json!(schemars::schema_for!(Vec<Command>))
}
