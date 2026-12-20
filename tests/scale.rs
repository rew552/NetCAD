#[path = "fixtures/campus.rs"]
mod fixture;
use netcad::{command::Command::*, *};
use std::time::Instant;
#[test]
fn campus_100_devices_200_links() {
    let mut edit = Editor::new();
    let (ops, subject) = fixture::campus();
    let start = Instant::now();
    edit.apply(&ops).unwrap();
    let build = start.elapsed();
    assert_eq!(
        (edit.sheet().shapes.len(), edit.sheet().links.len()),
        (100, 200)
    );
    let unresolved = edit
        .sheet()
        .links
        .iter()
        .filter(|l| l.route.unresolved)
        .count();
    let before = edit.snapshot();
    let start = Instant::now();
    edit.apply(&[Move {
        ids: vec![subject],
        delta: pt(2, 2),
    }])
    .unwrap();
    let latency = start.elapsed();
    let changed = edit
        .sheet()
        .links
        .iter()
        .zip(&before.sheets[0].links)
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(changed, 4);
    let bytes = storage::encode(edit.doc()).unwrap();
    let loaded = storage::decode(&bytes).unwrap();
    assert_eq!(bytes, storage::encode(&loaded).unwrap());
    println!(
        "build {build:?}, move {latency:?}, changed {changed}/200, unresolved {unresolved}, {} bytes",
        bytes.len()
    );
    assert_eq!(unresolved, 0);
    edit.undo();
    assert_eq!(edit.doc(), before.as_ref());
}
