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

fn timings(mut e: Editor, subject: Id, kind: &str) {
    let original = e.snapshot();
    let mut shape = e.sheet().shape(subject).unwrap().clone();
    shape.name = "試験-01".to_owned();
    let ops = [
        (
            "move",
            Move {
                ids: vec![subject],
                delta: pt(1, 0),
            },
        ),
        ("rename", UpdateShape { shape }),
        (
            "input",
            SetCell {
                at: pt(0, 0),
                text: "東京事業所".into(),
            },
        ),
    ];
    for (name, op) in ops {
        let mut times = vec![];
        let count = if cfg!(debug_assertions) { 4 } else { 60 };
        for _ in 0..count {
            let start = Instant::now();
            e.apply(std::slice::from_ref(&op)).unwrap();
            times.push(start.elapsed().as_secs_f64() * 1000.);
            assert!(e.undo());
            assert_eq!(e.snapshot(), original);
        }
        times.sort_by(f64::total_cmp);
        let mean = times.iter().sum::<f64>() / count as f64;
        let p95 = times[(count * 95usize).div_ceil(100) - 1];
        println!("{kind} {name}, {count} iterations: mean {mean:.3} ms, p95 {p95:.3} ms");
    }
}

#[test]
fn measure_editing_on_campus() {
    let (commands, id) = fixture::campus();
    let mut e = Editor::new();
    e.apply(&commands).unwrap();
    timings(e, id, "campus");
}

#[test]
fn measure_editing_on_infrastructure() {
    let doc = sample::infrastructure().unwrap();
    let sheet = doc.sheets.iter().find(|s| s.name == "仮想基盤").unwrap();
    let subject = sheet
        .shapes
        .iter()
        .find(|s| s.name == "ESXi-01")
        .unwrap()
        .id;
    assert!(sheet.children(subject).count() >= 3);
    let id = sheet.id;
    let mut editor = Editor::from_document(doc).unwrap();
    editor.apply(&[SelectSheet { id }]).unwrap();
    timings(editor, subject, "infrastructure");
}

#[test]
fn measure_scene_with_200_labeled_links() {
    let (ops, _) = fixture::labeled_campus();
    let mut editor = Editor::new();
    editor.apply(&ops).unwrap();
    let mut times = Vec::new();
    let count = if cfg!(debug_assertions) { 2 } else { 60 };
    let mut visible = 0;
    for _ in 0..count {
        let start = Instant::now();
        let scene = render::render(editor.sheet(), editor.doc());
        times.push(start.elapsed().as_secs_f64() * 1000.);
        visible=scene.items.iter().filter(|i| i.parts.iter().any(|p|
            matches!(&p.geom,render::Geometry::Text{text,..} if text.contains("10 GbE")&&text.contains("DAC"))
        )).count();
    }
    times.sort_by(f64::total_cmp);
    let mean = times.iter().sum::<f64>() / count as f64;
    let p95 = times[(count * 95usize).div_ceil(100) - 1];
    println!(
        "campus scene, {visible} visible links, {count} iterations: mean {mean:.3} ms, p95 {p95:.3} ms"
    );
    assert_eq!(visible, 200);
}
