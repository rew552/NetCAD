//! Synthetic topology shared only by scale and native rendering tests.
use netcad::{command::Command::*, *};
pub fn campus() -> (Vec<Command>, Id) {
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
    (ops, nodes[45].id)
}

/// Same geometry, with an attribute on each line so label placement runs on every edit.
pub fn labeled_campus() -> (Vec<Command>, Id) {
    let (mut ops, id) = campus();
    for op in &mut ops {
        if let AddLink { link } = op {
            link.relation = Relation::Physical;
            link.attrs.insert("speed".into(), "10GbE".into());
            link.attrs.insert("medium".into(), "DAC".into());
        }
    }
    (ops, id)
}
