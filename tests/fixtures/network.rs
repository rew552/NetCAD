//! Networks are document content. Tests that need a saved one create it explicitly.
use netcad::{Category, Command, Editor, Id, Preset, Style, render};

pub fn network(name: &str) -> Preset {
    let color = match name {
        "管理系" => "#16803D",
        "ストレージ系" => "#9333EA",
        _ => "#2563EB",
    };
    Preset {
        id: Id::new_v4(),
        category: Category::Network,
        name: name.into(),
        style: Style {
            dashed: Some(false),
            ..render::stroke(color, 2)
        },
        ..Default::default()
    }
}

pub fn register(editor: &mut Editor, name: &str) -> Id {
    let preset = network(name);
    let id = preset.id;
    editor.apply(&[Command::AddPreset { preset }]).unwrap();
    id
}
