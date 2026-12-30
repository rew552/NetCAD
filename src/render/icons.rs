//! Original network pictograms. The artwork uses a 32-unit square. Every layer
//! is a filled outline, never a wire, a font glyph or an imported image.
use super::*;
use crate::autoshape::Outline;
use kurbo::{BezPath, Shape as _};
use std::sync::LazyLock;

#[derive(Clone, Copy)]
enum Tone {
    Ink,
    Mid,
    Light,
    Paper,
}

struct Layer {
    tone: Tone,
    accent: Option<&'static str>,
    bounds: Frame,
    outline: Outline,
}

impl Layer {
    fn accent(mut self, color: &'static str) -> Self {
        self.accent = Some(color);
        self
    }

    fn new(tone: Tone, data: &str) -> Self {
        let path = BezPath::from_svg(data).expect("built-in icon path");
        let r = path.bounding_box();
        let outline = Outline::from_path(path, r);
        debug_assert!(outline.contours.iter().all(|c| c.closed));
        Self {
            tone,
            accent: None,
            bounds: frame(
                r.x0 as f32,
                r.y0 as f32,
                r.width() as f32,
                r.height() as f32,
            ),
            outline,
        }
    }
}

pub fn symbol(key: &str, bounds: Frame, color: &str) -> Vec<Primitive> {
    let k = bounds.w.min(bounds.h) / 32.;
    let x = bounds.mid().0 - 16. * k;
    let y = bounds.mid().1 - 16. * k;
    let ink = if crate::validation::valid_color(color) {
        color
    } else {
        EDGE
    };
    let mid = tint(ink, 0.6);
    let light = tint(ink, 0.2);
    // An explicit recolour uses each layer's normal monochrome tone, including
    // the details that carry accent colours in the library.
    let accents = match key.split_once(':').map(|pair| pair.0) {
        Some("aws") => "#191C21",
        Some("azure") => "#0078D4",
        Some("gcp") => "#1A62C5",
        Some("cisco") => "#005073",
        Some("vmware") => "#00697D",
        Some("ms") if key == "ms:windows-client" => "#005FB8",
        Some("ms") if key == "ms:windows-server" => "#004987",
        _ => "",
    }
    .eq_ignore_ascii_case(ink);
    let layer_at = |layer: &'static Layer, size: f32, dx: f32, dy: f32, reversed: bool| {
        let paint = match (layer.tone, reversed) {
            (Tone::Ink, false) | (Tone::Paper, true) => ink,
            (Tone::Mid, false) | (Tone::Light, true) => &mid,
            (Tone::Light, false) | (Tone::Mid, true) => &light,
            (Tone::Paper, false) | (Tone::Ink, true) => "#FFFFFF",
        };
        let paint = layer.accent.filter(|_| accents).unwrap_or(paint);
        let b = layer.bounds;
        Primitive::new(
            key,
            Geometry::Symbol(&layer.outline),
            frame(
                x + (dx + b.x * size) * k,
                y + (dy + b.y * size) * k,
                b.w * size * k,
                b.h * size * k,
            ),
            fill(paint),
        )
    };
    if let Some(layers) = devices::artwork(key) {
        return layers
            .iter()
            .map(|layer| layer_at(layer, 1., 0., 0., false))
            .collect();
    }
    let mut result = Vec::new();
    let (role, scale, dx, dy, reversed) = if let Some((pack, role)) = key.split_once(':')
        && let Some(plate) = roles::frame_for(pack)
    {
        result.extend(plate.iter().map(|layer| layer_at(layer, 1., 0., 0., false)));
        match pack {
            "vmware" => (role, 0.72, 6.5, 6.5, true),
            "gcp" => (role, 0.65, 5.6, 5.6, false),
            "oci" => (role, 0.68, 5.12, 5.12, true),
            "ms" => (role, 0.74, 4.16, 2.5, true),
            "aws" => (role, 0.70, 4., 7.4, true),
            _ => (role, 0.74, 4.16, 4.16, true),
        }
    } else {
        (key, 1., 0., 0., false)
    };
    for layer in products::artwork(key).unwrap_or_else(|| artwork(role)) {
        result.push(layer_at(layer, scale, dx, dy, reversed));
    }
    result
}

// Parse and triangulate each built-in symbol once, on first use. Layer bounds
// stay tight so an individual part can be selected in an ungrouped workbook.
macro_rules! layers {
    ($($tone:ident $(($accent:literal))? => $path:expr),+ $(,)?) => {{
        static ART: LazyLock<Vec<Layer>> = LazyLock::new(|| vec![
            $(Layer::new(Tone::$tone, $path)$(.accent($accent))?),+
        ]);
        ART.as_slice()
    }}
}

mod devices;
mod products;
mod roles;

fn artwork(key: &str) -> &'static [Layer] {
    match key {
        // People, endpoints and sites.
        "users" => layers![
            Mid => "M23 5a5 5 0 1 1 0 10a5 5 0 1 1 0-10Z
                    M16 25v-3q0-5 7-5c4 0 8 2 8 5v3Z",
            Paper => "M12 1a8 8 0 0 1 6 13.3L15 15.5C23 16 25 20 25 25V27H12Z",
            Ink => "M12 3a6 6 0 1 1 0 12a6 6 0 1 1 0-12Z
                    M1 27v-2c0-5 4-8 11-8s11 3 11 8v2q0 2-2 2H3q-2 0-2-2Z",
        ],
        "pc" => layers![
            Ink => "M5 3H27Q31 3 31 7V21Q31 24 28 24H19V27H24V29H8V27H13V24H4Q1 24 1 21V7Q1 3 5 3Z",
            Light => "M4 6H28V20H4Z",
            Paper => "M4 6H21L7 20H4Z",
        ],
        "phone" => layers![
            Ink => "M12 4H27Q31 4 31 8V24Q31 28 27 28H12V22Q12 20 10 18V14Q12 12 12 10Z
                    M4 2H8Q10 2 10 4V10L7 12V20L10 22V28Q10 30 8 30H4Q1 30 1 24V8Q1 2 4 2Z",
            Light => "M15 7H28V12H15Z",
            Paper => "M15 15h3v3h-3Z M20 15h3v3h-3Z M25 15h3v3h-3Z
                      M15 21h3v3h-3Z M20 21h3v3h-3Z M25 21h3v3h-3Z",
        ],
        "site" => layers![
            Ink => "M2 30V3Q2 2 3 2H17Q18 2 18 3V30H13V24H7V30Z",
            Mid => "M20 11H29Q30 11 30 12V30H20Z",
            Paper => "M5 6h3v3H5Z M12 6h3v3H12Z M5 12h3v3H5Z M12 12h3v3H12Z
                      M5 18h3v3H5Z M12 18h3v3H12Z M23 15h4v3H23Z M23 21h4v3H23Z",
        ],
        "datacenter" => layers![
            Ink => "M1 9L16 1 31 9V12L16 5 1 12Z M3 13H14.5V30H3Z M17.5 13H29V30H17.5Z",
            Paper => "M5.5 16H12V18.5H5.5Z M5.5 21H12V23.5H5.5Z
                      M20 16H26.5V18.5H20Z M20 21H26.5V23.5H20Z",
            Light => "M5.5 26H8V28H5.5Z M20 26H22.5V28H20Z",
        ],
        // Networking. Both switches carry the same two forwarding arrows.
        // Only the hardware switch has a row of physical jacks.
        "switch" => layers![
            Ink => "M4 4H28Q31 4 31 7V25Q31 28 28 28H4Q1 28 1 25V7Q1 4 4 4Z",
            Paper => "M6 8H21V5.5L27 9.5 21 13.5V11H6Z
                      M26 15H11V12.5L5 16.5 11 20.5V18H26Z",
            Light => "M5 22h4v3H5Z M11 22h4v3H11Z M17 22h4v3H17Z M23 22h4v3H23Z",
        ],
        "vswitch" => layers![
            Ink => "M4 5H28Q31 5 31 8V24Q31 27 28 27H4Q1 27 1 24V8Q1 5 4 5Z",
            Paper => "M3 11H6.5L9 18 11.5 11H15L11 22H7Z
                      M16 10.5H23V8L29 12 23 16V13.5H16Z
                      M28 18.5H21V16L15 20 21 24V21.5H28Z",
        ],
        "router" => layers![
            Ink => "M16 1a15 15 0 1 1 0 30a15 15 0 1 1 0-30Z",
            Paper => "M16 3L20.5 9H17.5V13H14.5V9H11.5Z M16 29L11.5 23H14.5V19H17.5V23H20.5Z
                      M3 14.5H8V11.5L13 16 8 20.5V17.5H3Z M29 14.5H24V11.5L19 16 24 20.5V17.5H29Z",
        ],
        "firewall" => layers![
            Ink => "M2 4H11V9H2Z M13 4H24V9H13Z M26 4H30V9H26Z
                    M2 11H5V16H2Z M7 11H17V16H7Z M19 11H30V16H19Z
                    M2 18H11V23H2Z M13 18H24V23H13Z M26 18H30V23H26Z
                    M2 25H5V29H2Z M7 25H17V29H7Z M19 25H30V29H19Z",
        ],
        "lb" => layers![
            Ink => "M16 1A4 4 0 1 1 16 9A4 4 0 1 1 16 1Z
                    M14.5 10H17.5V11H26Q28.5 11 28.5 13.5V17H31L27 22 23 17H25.5V14H17.5V17H20L16 22 12 17H14.5V14H6.5V17H9L5 22 1 17H3.5V13.5Q3.5 11 6 11H14.5Z",
            Mid => "M1 24H9V30H1Z M12 24H20V30H12Z M23 24H31V30H23Z",
        ],
        "ap" => layers![
            Ink => "M1 8Q16-5 31 8L29 10.5Q16-0.5 3 10.5Z M5 13Q16 3 27 13L24.8 15.5Q16 8 7.2 15.5Z
                    M16 15a3 3 0 1 1 0 6a3 3 0 1 1 0-6Z M5 23H27a3.5 3.5 0 0 1 0 7H5a3.5 3.5 0 0 1 0-7Z",
            Paper => "M7 25.5H10V27.5H7Z M12 25.5H15V27.5H12Z",
        ],
        "wlc" => layers![
            Ink => "M6 2H26Q28 2 28 4V15Q28 17 26 17H17.5V19H28V23H25V22H17.5V23H14.5V22H7V23H4V19H14.5V17H6Q4 17 4 15V4Q4 2 6 2Z
                    M1 24H10V30H1Z M12 24H20V30H12Z M22 24H31V30H22Z",
            Paper => "M7 7Q16-0.5 25 7L23 9.4Q16 3.5 9 9.4Z
                      M11 11Q16 6.5 21 11L19 13Q16 10.5 13 13Z M14.5 14H17.5V16H14.5Z",
        ],
        "onu" => layers![
            Ink => "M13 2H24Q27 2 27 5V25H30V29H7V25H10V5Q10 2 13 2Z
                    M1 16C2 16 4 17 4 19V20H10V23H4Q1 23 1 20Z",
            Paper => "M14 6H21V8H14Z M14 10H21V12H14Z M14 14H21V16H14Z",
            Mid => "M5 18H10V24H5Z M10 19H13V23H10Z",
        ],
        // A globe, an enclosed network and a locked passage distinguish
        // transport paths from the cloud at the end of a route.
        "internet" => layers![
            Ink => "M16 1a15 15 0 1 1 0 30a15 15 0 1 1 0-30Z",
            Paper => "M5.5 10Q7.5 6.5 11.5 5Q10 7 9.5 10Z M13 10Q14 5 16 4Q18 5 19 10Z
                      M22.5 10Q22 7 20.5 5Q24.5 6.5 26.5 10Z
                      M4.4 13H9Q8.6 16 9 19H4.4Q3.6 16 4.4 13Z M12 13H20V19H12Z
                      M23 13H27.6Q28.4 16 27.6 19H23Q23.4 16 23 13Z
                      M5.5 22H9.5Q10 25 11.5 27Q7.5 25.5 5.5 22Z M13 22H19Q18 27 16 28Q14 27 13 22Z
                      M22.5 22H26.5Q24.5 25.5 20.5 27Q22 25 22.5 22Z",
        ],
        "private-wan" => layers![
            Ink => "M16 1L30 8V24L16 31 2 24V8Z",
            Paper => "M16 4.5L27 10V22L16 27.5 5 22V10Z",
            Ink => "M14.5 9H17.5V15L23 18 21.5 20.5 16 17.5 10.5 20.5 9 18 14.5 15Z",
            Ink => "M16 7a3 3 0 1 1 0 6a3 3 0 1 1 0-6Z M10 17a3 3 0 1 1 0 6a3 3 0 1 1 0-6Z
                    M22 17a3 3 0 1 1 0 6a3 3 0 1 1 0-6Z",
        ],
        "vpn" => layers![
            Ink => "M7 12V10A9 9 0 0 1 25 10V12Q27 12 27 14V19H31V23H27V27Q27 30 24 30H8Q5 30 5 27V23H1V19H5V14Q5 12 7 12Z",
            Paper => "M11 12V10A5 5 0 0 1 21 10V12Z M14 21.5A3.5 3.5 0 1 1 18 21.5L19 26H13Z",
        ],
        "cloud" => layers![
            Ink => "M8 27C-1 27-1.5 14 6.5 12.5C8 2 22 1 25 12C33.5 13 33.5 27 24 27Z",
        ],
        // Services are shown by function, without a server chassis.
        "auth" => layers![
            Ink => "M16 1Q22 5 29 6V13Q29 25 16 31Q3 25 3 13V6Q10 5 16 1Z",
            Paper => "M7 16L10 13 14 17 22 9 25 12 14 23Z",
        ],
        "dns" => layers![
            Ink => "M13 1A12 12 0 0 1 23.2 19.3L31 27 27 31 19.3 23.2A12 12 0 1 1 13 1Z",
            Paper => "M13 4a9 9 0 1 1 0 18a9 9 0 1 1 0-18Z",
            Ink => "M10 6H16V10.5H14.25V12H18.5V15H20V19H14.5V15H16V14H10V15H11.5V19H6V15H7.5V12H11.75V10.5H10Z",
        ],
        "proxy" => layers![
            Ink => "M10 2H22V8H17V13H22V19H17V24H22V30H10V24H15V19H10V13H15V8H10Z",
            Mid => "M1 8.5H6V5.5L12 10.5 6 15.5V12.5H1Z M20 19.5H25V16.5L31 21.5 25 26.5V23.5H20Z",
        ],
        "monitoring" => layers![
            Ink => "M4 3H28Q31 3 31 6V22Q31 25 28 25H19V27H24V30H8V27H13V25H4Q1 25 1 22V6Q1 3 4 3Z",
            Paper => "M3 13H9L13 6 18 17 21 10 24 14H29V17H22.5L21.5 15.5 18 23 12.5 12.5 11 16H3Z",
        ],
        "backup" => layers![
            Ink => "M5 6A15 15 0 1 1 1 17H5A11 11 0 1 0 8 9L12 13H1V2Z",
            Mid => "M15 9.5H18V15.5L23 18.5 21.5 21 15 17Z",
        ],
        // Compute. The host keeps the same chassis as the physical server.
        "server" => layers![
            Ink => "M4 2H28Q30 2 30 4V8Q30 10 28 10H4Q2 10 2 8V4Q2 2 4 2Z
                    M4 12H28Q30 12 30 14V18Q30 20 28 20H4Q2 20 2 18V14Q2 12 4 12Z
                    M4 22H28Q30 22 30 24V28Q30 30 28 30H4Q2 30 2 28V24Q2 22 4 22Z",
            Paper => "M7 4.25a1.75 1.75 0 1 1 0 3.5a1.75 1.75 0 1 1 0-3.5Z
                      M7 14.25a1.75 1.75 0 1 1 0 3.5a1.75 1.75 0 1 1 0-3.5Z
                      M7 24.25a1.75 1.75 0 1 1 0 3.5a1.75 1.75 0 1 1 0-3.5Z",
            Light => "M16 5H26V7H16Z M16 15H26V17H16Z M16 25H26V27H16Z",
        ],
        "hypervisor" => layers![
            Ink => "M1 3H14.5V15H1Z M17.5 3H31V15H17.5Z
                    M4 21H28Q30 21 30 23V27Q30 29 28 29H4Q2 29 2 27V23Q2 21 4 21Z",
            Light => "M3 7H12.5V13H3Z M19.5 7H29V13H19.5Z",
            Mid => "M1 16.5H31V19.5H1Z",
            Paper => "M7 23.25a1.75 1.75 0 1 1 0 3.5a1.75 1.75 0 1 1 0-3.5Z M16 24H26V26H16Z",
        ],
        "vm" => layers![
            Mid => "M1 3H26V6H4V23H1Z",
            Ink => "M6 8H31V29H6Z",
            Paper => "M8 13H11L13 20 15 13H18L14.5 24H11.5Z
                      M19 13H21.6L24 17.5 26.4 13H29V24H26.5V18L24 22.5 21.5 18V24H19Z",
        ],
        "database" => layers![
            Ink => "M4 7C4 .5 28 .5 28 7S4 13.5 4 7Z
                    M4 11Q16 17 28 11V16C28 22 4 22 4 16Z
                    M4 20Q16 26 28 20V25C28 31.5 4 31.5 4 25Z",
            Mid => "M7 7C7 4 25 4 25 7S7 10 7 7Z",
        ],
        // Storage. Show the array as several disks on one base. Reserve
        // the tall tiered cylinder for a database and the drive bays for a shelf.
        "storage" => layers![
            Ink => "M1 6C1 2 10 2 10 6V17C10 21 1 21 1 17Z
                    M11.5 6C11.5 2 20.5 2 20.5 6V17C20.5 21 11.5 21 11.5 17Z
                    M22 6C22 2 31 2 31 6V17C31 21 22 21 22 17Z
                    M3 22H29Q31 22 31 24V27Q31 29 29 29H3Q1 29 1 27V24Q1 22 3 22Z",
            Light => "M2.5 6C2.5 4 8.5 4 8.5 6S2.5 8 2.5 6Z M13 6C13 4 19 4 19 6S13 8 13 6Z
                      M23.5 6C23.5 4 29.5 4 29.5 6S23.5 8 23.5 6Z",
            Paper => "M1 10Q5.5 13 10 10V12Q5.5 15 1 12Z M11.5 10Q16 13 20.5 10V12Q16 15 11.5 12Z
                      M22 10Q26.5 13 31 10V12Q26.5 15 22 12Z
                      M5 24.3h2.4v2.4H5Z M10 24.3h2.4v2.4H10Z M19 24.5H27V26.5H19Z",
        ],
        "shelf" => layers![
            Ink => "M1 7H31V25H1Z",
            Light => "M3 10H7V22H3Z M8.5 10H12.5V22H8.5Z M14 10H18V22H14Z
                      M19.5 10H23.5V22H19.5Z M25 10H29V22H25Z",
            Ink => "M3 18H7V20H3Z M8.5 18H12.5V20H8.5Z M14 18H18V20H14Z
                    M19.5 18H23.5V20H19.5Z M25 18H29V20H25Z",
        ],
        "volume" => layers![
            Light => "M2 19Q16 25 30 19V24C30 30 2 30 2 24Z",
            Ink => "M2 10C2 2 30 2 30 10V15C30 22 2 22 2 15Z",
            Mid => "M5 10C5 6 27 6 27 10S5 14 5 10Z",
        ],
        "lun" => layers![
            Ink => "M7 4H25Q27 4 28 7L31 20V26Q31 28 29 28H3Q1 28 1 26V20L4 7Q5 4 7 4Z",
            Light => "M5.9 6.5H26.1L28.5 19H3.5Z",
            Ink => "M7 9H9.2V15H12V17H7Z M13 9H15V14Q15 16 16 16T17 14V9H19V14Q19 17.5 16 17.5T13 14Z
                    M20 9H21.7L23.6 13V9H25.4V17H23.7L21.8 13V17H20Z",
            Paper => "M5 22.5H14V24.5H5Z M24 22H27V25H24Z",
        ],
        "datastore" => layers![
            Ink => "M2 8C2 .5 30 .5 30 8V23C30 31.5 2 31.5 2 23Z",
            Light => "M5 8C5 4 27 4 27 8S5 12 5 8Z",
            Paper => "M7 14H11C18 14 18 24 11 24H7Z
                      M24.5 14.7Q23 13.7 21 13.7C16 13.7 15.6 19 19.7 19.8L21.5 20.3C24.1 21.1 21.4 23.3 18 20.9L16.8 23C21.5 26.2 27.5 23 24.5 19.5Q24 18.6 21.6 18C18.2 17.2 20 15.2 23.4 16.8Z",
            Ink => "M9.5 16.2H11C14.5 16.2 14.5 21.8 11 21.8H9.5Z",
        ],
        "share" => layers![
            Ink => "M1 8Q1 5 4 5H12L15 8H28Q31 8 31 11V24Q31 27 28 27H4Q1 27 1 24Z",
            Light => "M1 11H31V13H1Z",
            Paper => "M13 14H19V18H17V19H24V21H26V25H20V21H12V25H6V21H8V19H15V18H13Z",
        ],
        // Rack fittings and power.
        "rack" => layers![
            Ink => "M5 1H27V29H25V31H21V29H11V31H7V29H5Z",
            Light => "M8 4H24V26H8Z",
            Ink => "M9 6H23V10H9Z M9 12H23V16H9Z M9 18H23V22H9Z",
            Paper => "M11 7H13V9H11Z M11 13H13V15H11Z M11 19H13V21H11Z",
        ],
        "patch" => layers![
            Ink => "M1 9H31V23H1Z",
            Light => "M3 11H15V13H3Z M17 11H29V13H17Z",
            Paper => "M3 15H8V19H7V21H4V19H3Z M10 15H15V19H14V21H11V19H10Z
                      M17 15H22V19H21V21H18V19H17Z M24 15H29V19H28V21H25V19H24Z",
        ],
        "pdu" => layers![
            Ink => "M11 1H21Q23 1 23 3V29Q23 31 21 31H11Q9 31 9 29V3Q9 1 11 1Z",
            Light => "M12 3H20V7H12Z",
            Paper => "M16 9a4.4 4.4 0 1 1 0 8.8a4.4 4.4 0 1 1 0-8.8Z
                      M16 19.5a4.4 4.4 0 1 1 0 8.8a4.4 4.4 0 1 1 0-8.8Z",
            Ink => "M13.6 12h1.6v3h-1.6Z M16.8 12h1.6v3h-1.6Z
                    M13.6 22.5h1.6v3h-1.6Z M16.8 22.5h1.6v3h-1.6Z",
        ],
        "ups" => layers![
            Ink => "M11 1H21V4H23Q27 4 27 8V27Q27 31 23 31H9Q5 31 5 27V8Q5 4 9 4H11Z",
            Paper => "M18.5 6L10 19H15.2L13.5 29 23 14.5H17Z",
        ],
        _ => roles::artwork(key).unwrap_or_else(|| artwork("server")),
    }
}
