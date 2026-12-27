//! Restrained UI colours and OS-provided typefaces. No bundled vendor fonts.
use super::*;
pub const INK: Color = Color::from_rgb(25, 47, 70);
pub const MUTED: Color = Color::from_rgb(82, 104, 125);
pub const LINE: Color = Color::from_rgb(213, 224, 233);
pub const PAPER: Color = Color::from_rgb(246, 249, 252);
pub const ACCENT: Color = Color::from_rgb(0, 111, 114);
pub const PRESSED: Color = Color::from_rgb(203, 234, 231);
pub const HOVER: Color = Color::from_rgb(232, 238, 243);
pub const ACTIVE: Color = Color::from_rgb(224, 244, 241);
pub const BLUE: Color = Color::from_rgb(9, 109, 204);
pub const AMBER: Color = Color::from_rgb(158, 76, 8);
pub const DANGER: Color = Color::from_rgb(168, 50, 33);
pub fn rgb(s: &str) -> Color {
    if s == "none" {
        return Color::TRANSPARENT;
    }
    let Ok(hex) = u32::from_str_radix(s.trim_start_matches('#'), 16) else {
        return INK;
    };
    Color::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
pub fn hex(c: Color) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}
pub const FONTS: [&str; 7] = [
    render::FONT,
    "Meiryo",
    "MS Gothic",
    "Yu Mincho",
    "Arial",
    "Calibri",
    "Consolas",
];
fn face(name: &str, strong: bool) -> eg::FontFamily {
    eg::FontFamily::Name(if strong {
        format!("{name} Bold").into()
    } else {
        name.into()
    })
}
pub fn document_font(style: &Style, size: f32) -> eg::FontId {
    let strong = style.bold.unwrap_or(false);
    let name = match style.font.as_deref() {
        Some("ＭＳ ゴシック") => "MS Gothic",
        Some("游明朝") => "Yu Mincho",
        Some("游ゴシック") => render::FONT,
        Some("メイリオ") => "Meiryo",
        Some(name) if FONTS.contains(&name) => name,
        _ if strong => return bold(size),
        _ => return eg::FontId::proportional(size),
    };
    eg::FontId::new(size, face(name, strong))
}
// egui centres the line box, which can include a large line gap in CJK fonts.
// Align the ink of each face (including fallbacks) once, before glyph caching.
fn system_face(data: Vec<u8>) -> Option<eg::FontData> {
    let face = ttf_parser::Face::parse(&data, 0).ok()?;
    let em = f32::from(face.units_per_em());
    let mut centres = "国業田日HX"
        .chars()
        .filter_map(|c| {
            let box_ = face.glyph_bounding_box(face.glyph_index(c)?)?;
            Some((f32::from(box_.y_max) + f32::from(box_.y_min)) * 0.5)
        })
        .collect::<Vec<_>>();
    centres.sort_by(f32::total_cmp);
    let shift = if let Some(centre) = centres.get(centres.len() / 2) {
        let line_centre = (f32::from(face.ascender()) + f32::from(face.descender())
            - f32::from(face.line_gap()))
            * 0.5;
        ((centre - line_centre) / em).clamp(-0.4, 0.4)
    } else {
        0.
    };
    let mut font = eg::FontData::from_owned(data);
    font.tweak.y_offset_factor = shift;
    Some(font)
}
fn fonts() -> eg::FontDefinitions {
    let mut defs = eg::FontDefinitions::default();
    let windows = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:/Windows"))
        .join("Fonts");
    for (key, candidates) in [
        (
            "jp",
            &[
                "YuGothM.ttc",
                "meiryo.ttc",
                "/System/Library/Fonts/ヒラギノ角ゴシック W4.ttc",
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            ][..],
        ),
        (
            "bold",
            &[
                "YuGothB.ttc",
                "meiryob.ttc",
                "/System/Library/Fonts/ヒラギノ角ゴシック W6.ttc",
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
            ][..],
        ),
        (
            "serif",
            &[
                "yumin.ttf",
                "msmincho.ttc",
                "/System/Library/Fonts/ヒラギノ明朝 ProN.ttc",
            ][..],
        ),
        ("serif-b", &["yumindb.ttf"]),
        ("meiryo", &["meiryo.ttc"]),
        ("meiryo-b", &["meiryob.ttc"]),
        ("gothic", &["msgothic.ttc"]),
        (
            "arial",
            &["arial.ttf", "/System/Library/Fonts/Supplemental/Arial.ttf"],
        ),
        (
            "arial-b",
            &[
                "arialbd.ttf",
                "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
            ],
        ),
        ("calibri", &["calibri.ttf"]),
        ("calibri-b", &["calibrib.ttf"]),
        (
            "consolas",
            &[
                "consola.ttf",
                "/System/Library/Fonts/Supplemental/Courier New.ttf",
            ],
        ),
        (
            "consolas-b",
            &[
                "consolab.ttf",
                "/System/Library/Fonts/Supplemental/Courier New Bold.ttf",
            ],
        ),
    ] {
        if let Some(data) = candidates
            .iter()
            .find_map(|p| std::fs::read(windows.join(p)).ok().and_then(system_face))
        {
            defs.font_data.insert(key.into(), data.into());
        }
    }
    if defs.font_data.contains_key("jp") {
        for (key, family) in &mut defs.families {
            if key == &eg::FontFamily::Proportional {
                family.insert(0, "jp".into());
            } else {
                family.push("jp".into());
            }
        }
    }
    let mut bold = defs.families[&eg::FontFamily::Proportional].clone();
    if defs.font_data.contains_key("bold") {
        bold.insert(0, "bold".into());
    }
    defs.families
        .insert(eg::FontFamily::Name("bold".into()), bold);
    for (name, regular, heavy) in [
        (render::FONT, "jp", "bold"),
        ("Meiryo", "meiryo", "meiryo-b"),
        ("MS Gothic", "gothic", "gothic"),
        ("Yu Mincho", "serif", "serif-b"),
        ("Arial", "arial", "arial-b"),
        ("Calibri", "calibri", "calibri-b"),
        ("Consolas", "consolas", "consolas-b"),
    ] {
        for strong in [false, true] {
            let base = if matches!(name, "Consolas" | "MS Gothic") {
                eg::FontFamily::Monospace
            } else {
                eg::FontFamily::Proportional
            };
            let mut family = defs.families[&base].clone();
            for key in [
                if strong { "bold" } else { "jp" },
                regular,
                if strong { heavy } else { regular },
            ] {
                if defs.font_data.contains_key(key) {
                    family.retain(|s| s != key);
                    family.insert(0, key.into());
                }
            }
            defs.families.insert(face(name, strong), family);
        }
    }
    defs
}
pub fn install_theme(ctx: &Context) {
    static FONTS_CACHE: std::sync::OnceLock<eg::FontDefinitions> = std::sync::OnceLock::new();
    ctx.set_fonts(FONTS_CACHE.get_or_init(fonts).clone());
    let mut style = (*ctx.style()).clone();
    style.visuals = eg::Visuals::light();
    let v = &mut style.visuals;
    v.window_fill = Color::WHITE;
    v.window_corner_radius = eg::CornerRadius::same(9);
    v.menu_corner_radius = eg::CornerRadius::same(7);
    v.error_fg_color = DANGER;
    v.warn_fg_color = AMBER;
    v.interact_cursor = Some(eg::CursorIcon::PointingHand);
    v.panel_fill = Color::WHITE;
    v.faint_bg_color = PAPER;
    v.extreme_bg_color = Color::WHITE;
    v.window_stroke = eg::Stroke::new(1.0_f32, LINE);
    v.selection.bg_fill = Color::from_rgb(185, 226, 224);
    v.selection.stroke = eg::Stroke::new(1.5_f32, ACCENT);
    v.hyperlink_color = ACCENT;
    v.widgets.noninteractive.fg_stroke = eg::Stroke::new(1.0_f32, INK);
    v.widgets.noninteractive.bg_stroke = eg::Stroke::new(1.0_f32, LINE);
    v.widgets.inactive.weak_bg_fill = PAPER;
    v.widgets.inactive.bg_fill = Color::from_rgb(222, 231, 237);
    v.widgets.inactive.bg_stroke = eg::Stroke::new(1.0_f32, LINE);
    v.widgets.inactive.fg_stroke = eg::Stroke::new(1.0_f32, INK);
    v.widgets.hovered.weak_bg_fill = ACTIVE;
    v.widgets.hovered.bg_fill = ACTIVE;
    v.widgets.hovered.bg_stroke = eg::Stroke::new(1.0_f32, ACCENT);
    v.widgets.hovered.fg_stroke = eg::Stroke::new(1.0_f32, ACCENT);
    v.widgets.active.weak_bg_fill = PRESSED;
    v.widgets.active.fg_stroke = eg::Stroke::new(1.0_f32, ACCENT);
    v.widgets.active.bg_stroke = eg::Stroke::new(1.0_f32, ACCENT);
    for item in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.noninteractive,
    ] {
        item.corner_radius = eg::CornerRadius::same(5);
        item.expansion = 0.;
    }
    style.spacing.menu_margin = eg::Margin::same(6);
    style.spacing.button_padding = vec2(8., 4.);
    style.spacing.item_spacing = vec2(6., 6.);
    style.spacing.interact_size = vec2(32., 26.);
    style.spacing.combo_width = 105.;
    style.spacing.text_edit_width = 146.;
    style.spacing.scroll = eg::style::ScrollStyle {
        floating_width: 4.,
        handle_min_length: 20.,
        foreground_color: true,
        dormant_handle_opacity: 0.44,
        active_handle_opacity: 0.62,
        interact_handle_opacity: 0.85,
        ..eg::style::ScrollStyle::thin()
    };
    for (name, px) in [
        (eg::TextStyle::Heading, 16.),
        (eg::TextStyle::Body, 13.),
        (eg::TextStyle::Button, 13.),
        (eg::TextStyle::Small, 11.5),
    ] {
        style.text_styles.insert(name, eg::FontId::proportional(px));
    }
    ctx.set_style(style);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
}
pub fn bold(size: f32) -> eg::FontId {
    eg::FontId::new(size, eg::FontFamily::Name("bold".into()))
}
pub fn emphasis(text: &str) -> eg::RichText {
    eg::RichText::new(text).font(bold(13.)).color(INK)
}
pub fn subtle(text: &str) -> eg::RichText {
    eg::RichText::new(text).size(12.).color(MUTED)
}
pub fn primary(ui: &mut Ui, label: &str) -> eg::Response {
    ui.add(
        eg::Button::new(eg::RichText::new(label).color(Color::WHITE).font(bold(13.)))
            .fill(ACCENT)
            .stroke((1., ACCENT))
            .min_size(vec2(65., 29.)),
    )
}
pub fn line(p: &eg::Painter, a: Pos2, b: Pos2, stroke: eg::Stroke, dashed: bool) {
    if dashed {
        // Limit geometry even for links stretching across a very large sheet.
        let delta = b - a;
        let clip = p.clip_rect().expand(8.);
        let mut lo = 0_f32;
        let mut hi = 1_f32;
        for (d, start, min, max) in [
            (delta.x, a.x, clip.left(), clip.right()),
            (delta.y, a.y, clip.top(), clip.bottom()),
        ] {
            if d.abs() > 1e-5 {
                let (t, u) = ((min - start) / d, (max - start) / d);
                lo = lo.max(t.min(u));
                hi = hi.min(t.max(u));
            }
        }
        if lo < hi {
            p.extend(eg::Shape::dashed_line(
                &[a + delta * lo, a + delta * hi],
                stroke,
                5.,
                4.,
            ));
        }
    } else {
        p.line_segment([a, b], stroke);
    }
}
pub fn dashed_box(p: &eg::Painter, r: eg::Rect, stroke: eg::Stroke) {
    let pts = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    for w in pts.windows(2) {
        line(p, w[0], w[1], stroke, true);
    }
}
