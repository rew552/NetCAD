use super::xml;
use crate::{render::*, *};
use base64::{Engine, engine::general_purpose::STANDARD};
use resvg::{tiny_skia, usvg};
use std::fmt::Write as _;
use std::sync::{Arc, OnceLock};

pub fn svg(scene: &Scene, doc: &Document) -> Result<String> {
    let r = scene.bounds.grow(24.);
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{}" height="{}" viewBox="{} {} {} {}"><rect x="{}" y="{}" width="{}" height="{}" fill="white"/>"#,
        r.w.ceil(),
        r.h.ceil(),
        r.x,
        r.y,
        r.w,
        r.h,
        r.x,
        r.y,
        r.w,
        r.h
    );
    let mut count = 0;
    for p in &scene.cells {
        count += 1;
        draw(&mut out, p, doc, count)?;
    }
    for item in &scene.items {
        write!(
            out,
            r#"<g id="obj-{}"><title>{}</title>"#,
            item.id,
            xml(item
                .description
                .as_ref()
                .map(|d| format!("{}  {d}", item.name))
                .as_deref()
                .unwrap_or(&item.name))
        )
        .unwrap();
        for p in &item.parts {
            count += 1;
            draw(&mut out, p, doc, count)?;
        }
        out.push_str("</g>");
    }
    out.push_str("</svg>");
    Ok(out)
}
fn draw(out: &mut String, p: &Primitive, doc: &Document, num: usize) -> Result<()> {
    let r = p.frame;
    let s = &p.style;
    let (cx, cy) = r.mid();
    let width = s.width.unwrap_or(1);
    let stroke = s.stroke.as_deref().unwrap_or("none");
    let fill = s.fill.as_deref().unwrap_or("none");
    let dash = if s.dashed.unwrap_or(false) {
        r#" stroke-dasharray="7 5""#
    } else {
        ""
    };
    let attrs = format!(r#"fill="{fill}" stroke="{stroke}" stroke-width="{width}"{dash}"#);
    let dimensions = |r: Frame| {
        format!(
            r#"x="{}" y="{}" width="{}" height="{}""#,
            r.x, r.y, r.w, r.h
        )
    };
    let mut paths = |outline: &autoshape::Outline| {
        for (closed, d) in outline.svg_paths(r) {
            if !d.is_empty() {
                let color = if closed { fill } else { "none" };
                write!(out,r#"<path d="{d}" fill="{color}" fill-rule="evenodd" stroke="{stroke}" stroke-width="{width}" stroke-linejoin="round"{dash}/>"#).unwrap();
            }
        }
    };
    match &p.geom {
        Geometry::AutoShape(auto) => paths(auto.outline()),
        Geometry::Symbol(outline) => paths(outline),
        Geometry::Box | Geometry::Round => {
            let radius = if matches!(p.geom, Geometry::Round) {
                5
            } else {
                0
            };
            write!(out, r#"<rect {} rx="{radius}" {attrs}/>"#, dimensions(r)).unwrap();
        }
        Geometry::Oval => write!(
            out,
            r#"<ellipse cx="{cx}" cy="{cy}" rx="{}" ry="{}" {attrs}/>"#,
            r.w / 2.,
            r.h / 2.
        )
        .unwrap(),
        Geometry::Line { a, b } => {
            write!(
                out,
                r#"<path d="M {} {} L {} {}" {attrs}/>"#,
                a.0, a.1, b.0, b.1
            )
            .unwrap();
            if a != b {
                for ((start, tip, from), marker) in [(true, a, b), (false, b, a)]
                    .into_iter()
                    .zip(s.markers(false))
                {
                    let length = marker.extent(width);
                    let (x, y) = p.circle_center(start).unwrap_or(*tip);
                    match marker.kind {
                        MarkerKind::None => {}
                        MarkerKind::Circle => write!(
                            out,
                            r#"<circle cx="{x}" cy="{y}" r="{}" fill="{stroke}"/>"#,
                            length * 0.5
                        )
                        .unwrap(),
                        MarkerKind::Arrow => {
                            let angle = (y - from.1).atan2(x - from.0).to_degrees();
                            let half = length * 0.42;
                            write!(out,r#"<path transform="translate({x} {y}) rotate({angle})" fill="{stroke}" d="M0 0 L-{length} -{half} L-{length} {half} Z"/>"#).unwrap();
                        }
                    }
                }
            }
        }
        Geometry::Text { text, angle } => {
            let color = s.color.as_deref().unwrap_or(INK);
            let weight = if s.bold == Some(true) {
                "bold"
            } else {
                "normal"
            };
            let italic = if s.italic == Some(true) {
                "italic"
            } else {
                "normal"
            };
            let deco = match (s.underline == Some(true), s.strike == Some(true)) {
                (true, true) => "underline line-through",
                (true, false) => "underline",
                (false, true) => "line-through",
                (false, false) => "none",
            };
            let font = xml(s.font.as_deref().unwrap_or(FONT));
            let size = s.size.unwrap_or(14);
            let anchor = match s.align.unwrap_or_default() {
                Align::Left => "start",
                Align::Center => "middle",
                Align::Right => "end",
            };
            let area = r.text_area(*angle);
            write!(out,r#"<clipPath id="c{num}"><rect {}/></clipPath><g clip-path="url(#c{num})"><g transform="rotate({angle} {cx} {cy})" fill="{color}" font-family="{font}, Hiragino Sans, Meiryo, Noto Sans CJK JP, sans-serif" font-weight="{weight}" font-size="{size}" font-style="{italic}" text-decoration="{deco}" text-anchor="{anchor}">"#,dimensions(r)).unwrap();
            for (x, y, line) in text_lines(text, s, area) {
                write!(
                    out,
                    r#"<text x="{x}" y="{}" xml:space="preserve">{}</text>"#,
                    y + size as f32 * 0.35,
                    xml(&line)
                )
                .unwrap();
            }
            out.push_str("</g></g>");
        }
        Geometry::Asset(id) => {
            let asset = doc
                .assets
                .iter()
                .find(|a| a.id == *id)
                .ok_or_else(|| Error::invalid("SVG 素材が見つかりません"))?;
            crate::assets::validate_svg(&asset.svg)?;
            write!(
                out,
                r#"<image {} xlink:href="data:image/svg+xml;base64,{}"/>"#,
                dimensions(r),
                STANDARD.encode(&asset.svg)
            )
            .unwrap();
        }
    }
    ensure!(
        out.len() <= 128 * 1024 * 1024,
        "SVG が大きすぎます。図面を分けて出力してください"
    );
    Ok(())
}
pub fn raster(svg: &str, size: Option<(u32, u32)>) -> Result<tiny_skia::Pixmap> {
    static DB: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    let db = DB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        db.set_sans_serif_family(if cfg!(windows) {
            "Yu Gothic"
        } else if cfg!(target_os = "macos") {
            "Hiragino Sans"
        } else {
            "Noto Sans CJK JP"
        });
        Arc::new(db)
    });
    let mut options = usvg::Options {
        fontdb: db.clone(),
        languages: vec!["ja".into()],
        font_family: FONT.into(),
        ..Default::default()
    };
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let tree = usvg::Tree::from_str(svg, &options)
        .map_err(|e| Error::invalid(format!("SVG を描画できません。{e}")))?;
    let native = tree.size();
    let (w, h) = size.unwrap_or((native.width().ceil() as u32, native.height().ceil() as u32));
    ensure!(
        w > 0 && h > 0 && w <= 32768 && h <= 32768 && u64::from(w) * u64::from(h) <= 64_000_000,
        "PNG の上限は各辺32768px、合計6400万画素です。SVG または XLSX を使用してください"
    );
    let mut pixmap = tiny_skia::Pixmap::new(w, h)
        .ok_or_else(|| Error::invalid("画像用メモリを確保できません"))?;
    let scale = (w as f32 / native.width()).min(h as f32 / native.height());
    let transform = tiny_skia::Transform::from_row(
        scale,
        0.,
        0.,
        scale,
        (w as f32 - scale * native.width()) / 2.,
        (h as f32 - scale * native.height()) / 2.,
    );
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Ok(pixmap)
}
pub fn png(scene: &Scene, doc: &Document) -> Result<Vec<u8>> {
    raster(&svg(scene, doc)?, None)?
        .encode_png()
        .map_err(|e| Error::invalid(format!("PNG 出力エラー。{e}")))
}
