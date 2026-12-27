//! The same 100% rack and selected DAC as the physical editor design.
use netcad::*;

pub fn rack(e: &mut Editor) -> (Id, Endpoint, Endpoint) {
    let presets = sample::example_document().presets;
    e.apply(
        &presets
            .into_iter()
            .filter(|p| matches!(p.name.as_str(), "10GbE" | "25GbE" | "10G DAC"))
            .map(|preset| Command::AddPreset { preset })
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let dac = e
        .doc()
        .presets
        .iter()
        .find(|p| p.name == "10G DAC")
        .unwrap()
        .id;
    let mut ends = Vec::new();
    for (name, x, y, side, names) in [
        ("ToR-A", 4, 2, Side::Bottom, ["Eth1/2", "Eth1/1"]),
        ("ToR-B", 22, 2, Side::Bottom, ["Eth1/1", "Eth1/2"]),
        ("ESXi-01", 4, 19, Side::Top, ["vmnic0", "vmnic1"]),
        ("ESXi-02", 22, 19, Side::Top, ["vmnic0", "vmnic1"]),
    ] {
        let mut s = Shape::new(Kind::Device, name, rect(x, y, 10, 6));
        let switch = side == Side::Bottom;
        s.icon = if switch { "switch" } else { "server" }.into();
        s.style.fill = Some(if switch { "#EAF3F9" } else { "#F5F8FC" }.into());
        for name in names {
            let port = Port {
                id: Id::new_v4(),
                side,
                name: name.into(),
                row: 1,
                ..Default::default()
            };
            ends.push(Endpoint::Port {
                shape: s.id,
                port: port.id,
            });
            s.ports.push(port);
        }
        s.fit(None);
        e.apply(&[Command::AddShape { shape: s }]).unwrap();
    }
    let mut selected = None;
    for (a, b) in [(5, 2), (6, 0), (7, 3)] {
        let mut link = Link::new(ends[a].clone(), ends[b].clone());
        selected.get_or_insert(link.id);
        link.preset = Some(dac);
        link.show_details = true;
        e.apply(&[Command::AddLink { link }]).unwrap();
    }
    (selected.unwrap(), ends[4].clone(), ends[1].clone())
}
