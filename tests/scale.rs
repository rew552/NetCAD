use netcad::{command::Command::*, *};
use std::time::Instant;
#[test]
fn campus_100_devices_200_links() {
    let mut edit = Editor::new();
    let nodes: Vec<_> = (0..100)
        .map(|i| {
            Shape::new(
                Kind::Device,
                format!("SW-{i:02}"),
                rect(5 + i % 10 * 15, 4 + i / 10 * 10, 6, 2),
            )
        })
        .collect();
    let mut ops: Vec<_> = nodes
        .iter()
        .cloned()
        .map(|shape| AddShape { shape })
        .collect();
    let mut connect = |from: usize, to: usize, side: Side| {
        let offset = if side.horizontal() { 3 } else { 1 };
        let link = Link::new(
            Endpoint::Anchor {
                shape: nodes[from].id,
                side,
                offset,
            },
            Endpoint::Anchor {
                shape: nodes[to].id,
                side: side.opposite(),
                offset,
            },
        );
        ops.push(AddLink { link });
    };
    for i in 0..100 {
        if i % 10 != 9 {
            connect(i, i + 1, Side::Right);
        }
        if i < 90 {
            connect(i, i + 10, Side::Bottom);
        }
    }
    for i in 0..20 {
        connect(i, i + 10, Side::Bottom);
    }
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
        ids: vec![nodes[45].id],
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
