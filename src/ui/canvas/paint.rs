use super::*;
use eg::{Painter, Stroke, StrokeKind};
use render::Primitive;
use std::collections::HashMap;

#[derive(Default)]
pub(in crate::ui) struct Images(HashMap<Id, eg::TextureHandle>);
impl Images {
    fn image(&mut self, p: &Painter, doc: &Document, id: Id, r: eg::Rect) {
        if let std::collections::hash_map::Entry::Vacant(entry) = self.0.entry(id) {
            let Some(asset) = doc.assets.iter().find(|a| a.id == id) else {
                return;
            };
            let Ok(map) = export::raster(&asset.svg, Some((256, 256))) else {
                p.text(
                    r.center(),
                    eg::Align2::CENTER_CENTER,
                    "SVG ?",
                    eg::FontId::proportional(12.),
                    DANGER,
                );
                return;
            };
            let data = eg::ColorImage::from_rgba_premultiplied([256, 256], map.data());
            entry.insert(
                p.ctx()
                    .load_texture(id.to_string(), data, eg::TextureOptions::LINEAR),
            );
        }
        let target = eg::Rect::from_center_size(r.center(), Vec2::splat(r.size().min_elem()));
        p.image(
            self.0[&id].id(),
            target,
            eg::Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color::WHITE,
        );
    }
}
fn text(p: &Painter, map: Map, item: &Primitive, contents: &str, angle: i16) {
    let s = &item.style;
    let world = item.frame;
    let clip = map.rect(world);
    let p = p.with_clip_rect(clip);
    let color = s.color.as_deref().map_or(INK, rgb);
    let size = (f32::from(s.size.unwrap_or(14)) * map.zoom).max(2.);
    let font = match s.font.as_deref() {
        Some("Consolas" | "MS Gothic" | "ＭＳ ゴシック") => eg::FontId::monospace(size),
        Some("Yu Mincho" | "游明朝") => {
            eg::FontId::new(size, eg::FontFamily::Name("serif".into()))
        }
        _ if s.bold.unwrap_or(false) => bold(size),
        _ => eg::FontId::proportional(size),
    };
    let style = eg::TextFormat {
        font_id: font,
        color,
        italics: s.italic.unwrap_or(false),
        underline: if s.underline.unwrap_or(false) {
            Stroke::new(1.0_f32, color)
        } else {
            Stroke::NONE
        },
        ..Default::default()
    };
    for (x, y, body) in render::text_lines(contents, s, world) {
        if body.is_empty() {
            continue;
        }
        let pos = map.xy(x, y);
        if angle == 0 && (pos.y + size < clip.top() || pos.y - size > clip.bottom()) {
            continue;
        }
        let mut job = eg::text::LayoutJob::default();
        job.append(&body, 0., style.clone());
        let galley = p.layout_job(job);
        let anchor = match s.align.unwrap_or_default() {
            Align::Left => eg::Align2::LEFT_CENTER,
            Align::Center => eg::Align2::CENTER_CENTER,
            Align::Right => eg::Align2::RIGHT_CENTER,
        };
        let origin = anchor.anchor_size(pos, galley.size()).min;
        p.add(
            eg::epaint::TextShape::new(origin, galley, color)
                .with_angle_and_anchor(f32::from(angle).to_radians(), anchor),
        );
    }
}
pub(in crate::ui) fn primitive(
    p: &Painter,
    map: Map,
    part: &Primitive,
    asset: Option<(&mut Images, &Document)>,
) {
    let r = map.rect(part.frame);
    if !p.clip_rect().intersects(r.expand(8.)) {
        return;
    }
    let s = &part.style;
    let fill = s.fill.as_deref().map_or(Color::TRANSPARENT, rgb);
    let edge = s.stroke.as_deref().map_or(Color::TRANSPARENT, rgb);
    let stroke = Stroke::new((f32::from(s.width.unwrap_or(1)) * map.zoom).max(0.7), edge);
    let dashed = s.dashed.unwrap_or(false);
    match &part.geom {
        Geometry::Asset(id) => {
            if let Some((images, doc)) = asset {
                images.image(p, doc, *id, r);
            }
        }
        Geometry::Text {
            text: contents,
            angle,
        } => text(p, map, part, contents, *angle),
        Geometry::Oval => {
            p.add(eg::epaint::EllipseShape {
                center: r.center(),
                radius: r.size() * 0.5,
                fill,
                stroke,
            });
        }
        Geometry::Box | Geometry::Round => {
            let radius = if matches!(part.geom, Geometry::Round) {
                (map.zoom * 7.).min(r.size().min_elem() * 0.3)
            } else {
                0.
            };
            if dashed {
                p.rect_filled(r, radius, fill);
                dashed_box(p, r, stroke);
            } else {
                p.rect(r, radius, fill, stroke, StrokeKind::Middle);
            }
        }
        Geometry::Line { a, b, arrow } => {
            let (a, b) = (map.xy(a.0, a.1), map.xy(b.0, b.1));
            line(p, a, b, stroke, dashed);
            if *arrow && a != b {
                let dir = (b - a).normalized() * (10. * map.zoom);
                let left = dir.rot90() * 0.42;
                p.add(eg::Shape::convex_polygon(
                    vec![b, b - dir + left, b - dir - left],
                    edge,
                    Stroke::NONE,
                ));
            }
        }
    }
}
