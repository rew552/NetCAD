//! Registered definitions are the only source for the drawing and inspector menus.
use super::*;

const KEYS: [&str; 3] = ["network", "vlan", "subnet"];

pub(in crate::ui) fn vlan_id(value: &str) -> Option<u16> {
    let digits = geometry::halfwidth_digits(value.trim());
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|n| (1..=4094).contains(n))
}

fn field_value(key: &str, value: &str) -> String {
    if key == "vlan"
        && let Some(id) = vlan_id(value)
    {
        return id.to_string();
    }
    value.trim().to_owned()
}

const PHYSICAL_KEYS: [&str; 3] = ["speed", "medium", "standard"];

pub(in crate::ui) fn drawing_fields(p: &Preset) -> [String; 3] {
    let keys = if p.category == Category::Physical {
        PHYSICAL_KEYS
    } else {
        KEYS
    };
    keys.map(|k| field_value(k, p.attribute(k).unwrap_or("")))
}

pub(in crate::ui) fn palette(doc: &Document, cat: Category) -> Vec<&Preset> {
    doc.presets
        .iter()
        .filter(|p| p.category == cat && !p.hidden)
        .collect()
}
