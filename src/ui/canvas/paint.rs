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
        p.image(
            self.0[&id].id(),
            r,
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
    let font = document_font(s, size);
    let style = eg::TextFormat {
        font_id: font,
        color,
        italics: s.italic.unwrap_or(false),
        strikethrough: if s.strike.unwrap_or(false) {
            Stroke::new(1.0_f32, color)
        } else {
            Stroke::NONE
        },
        underline: if s.underline.unwrap_or(false) {
            Stroke::new(1.0_f32, color)
        } else {
            Stroke::NONE
        },
        ..Default::default()
    };
    let radians = f32::from(angle).to_radians();
    let rotation = eg::emath::Rot2::from_angle(radians);
    for (x, y, body) in render::text_lines(contents, s, world.text_area(angle)) {
        if body.is_empty() {
            continue;
        }
        let mut pos = map.xy(x, y);
        if angle != 0 {
            pos = clip.center() + rotation * (pos - clip.center());
        }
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
                .with_angle_and_anchor(radians, anchor),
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
        Geometry::AutoShape(auto) => preset(p, r, *auto, fill, stroke, dashed),
        Geometry::Symbol(outline) => {
            // The triangle mesh has hard edges. Feather the outline by a
            // fraction of a physical pixel, independent of zoom and display DPI.
            let edge = Stroke::new(0.55 / p.pixels_per_point(), fill);
            draw_outline(p, r, outline, fill, edge, false);
        }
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
        Geometry::Line { a, b } => {
            let (a, b) = (map.xy(a.0, a.1), map.xy(b.0, b.1));
            line(p, a, b, stroke, dashed);
            for ((start, tip, from), marker) in [(true, a, b), (false, b, a)]
                .into_iter()
                .zip(part.style.markers(false))
            {
                let tip = part.circle_center(start).map_or(tip, |(x, y)| map.xy(x, y));
                marker_at(
                    p,
                    tip,
                    from,
                    marker.kind,
                    marker.extent(part.style.width.unwrap_or(1)) * map.zoom,
                    edge,
                );
            }
        }
    }
}

pub(in crate::ui) fn marker_at(
    p: &Painter,
    tip: Pos2,
    from: Pos2,
    kind: MarkerKind,
    length: f32,
    edge: Color,
) {
    if tip == from {
        return;
    }
    match kind {
        MarkerKind::None => {}
        MarkerKind::Circle => {
            p.circle_filled(tip, length * 0.5, edge);
        }
        MarkerKind::Arrow => {
            let dir = (tip - from).normalized() * length;
            let left = dir.rot90() * 0.42;
            p.add(eg::Shape::convex_polygon(
                vec![tip, tip - dir + left, tip - dir - left],
                edge,
                Stroke::NONE,
            ));
        }
    }
}

pub(in crate::ui) fn preset(
    p: &Painter,
    r: eg::Rect,
    auto: AutoShape,
    fill: Color,
    stroke: Stroke,
    dashed: bool,
) {
    draw_outline(p, r, auto.outline(), fill, stroke, dashed);
}

fn draw_outline(
    p: &Painter,
    r: eg::Rect,
    outline: &autoshape::Outline,
    fill: Color,
    stroke: Stroke,
    dashed: bool,
) {
    let point = |(x, y): autoshape::Vertex| r.min + vec2(r.width() * x, r.height() * y);
    if fill != Color::TRANSPARENT && !outline.triangles.is_empty() {
        let mut mesh = eg::Mesh::default();
        for tri in &outline.triangles {
            let i = mesh.vertices.len() as u32;
            for &pt in tri {
                mesh.colored_vertex(point(pt), fill);
            }
            mesh.add_triangle(i, i + 1, i + 2);
        }
        p.add(eg::Shape::mesh(mesh));
    }
    if stroke.is_empty() {
        return;
    }
    for contour in &outline.contours {
        let mut pts = contour
            .points
            .iter()
            .copied()
            .map(point)
            .collect::<Vec<_>>();
        if pts.len() < 2 {
            continue;
        }
        if dashed {
            if contour.closed {
                pts.push(pts[0]);
            }
            if r.size().max_elem() < 8192. {
                p.extend(eg::Shape::dashed_line(&pts, stroke, 7., 5.));
            } else {
                for w in pts.windows(2) {
                    line(p, w[0], w[1], stroke, true);
                }
            }
        } else if contour.closed {
            p.add(eg::Shape::closed_line(pts, stroke));
        } else {
            p.add(eg::Shape::line(pts, stroke));
        }
    }
}
