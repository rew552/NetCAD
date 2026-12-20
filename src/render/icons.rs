use super::*;
/// Original symbols made from native, editable primitives. Coordinates use a 32-unit square.
pub fn symbol(key: &str, bounds: Frame, color: &str) -> Vec<Primitive> {
    let k = bounds.w.min(bounds.h) / 32.;
    let x = bounds.mid().0 - 16. * k;
    let y = bounds.mid().1 - 16. * k;
    let width = if k >= 1.5 { 2 } else { 1 };
    let light = tint(color, 0.12);
    let mut out = vec![];
    let box_part = |geom, x1: f32, y1: f32, w: f32, h: f32, bg: &str, edge: &str| {
        let style = Style {
            fill: Some(bg.to_owned()),
            ..stroke(edge, width)
        };
        Primitive::new(
            key,
            geom,
            frame(x + x1 * k, y + y1 * k, w * k, h * k),
            style,
        )
    };
    let line = |x1: f32, y1: f32, x2: f32, y2: f32| {
        Primitive::line(
            key,
            (x + x1 * k, y + y1 * k),
            (x + x2 * k, y + y2 * k),
            &stroke(color, width),
        )
    };
    let port = |x: f32, y: f32, w: f32, h: f32| box_part(Geometry::Box, x, y, w, h, color, "none");
    let body = |x, y, w, h| box_part(Geometry::Box, x, y, w, h, &light, color);
    let ellipse = |x, y, w, h| box_part(Geometry::Oval, x, y, w, h, &light, color);
    match key {
        "switch" => {
            out.push(box_part(Geometry::Round, 1., 7., 30., 18., &light, color));
            for i in 0..5 {
                out.push(port(4. + i as f32 * 5., 16., 4., 4.));
            }
            out.extend([
                line(5., 12., 13., 12.),
                line(11., 10., 13., 12.),
                line(19., 12., 27., 12.),
                line(19., 12., 21., 10.),
            ]);
        }
        "router" => {
            out.push(ellipse(2., 2., 28., 28.));
            for (dx, dy) in [(1., 1.), (-1., 1.), (1., -1.), (-1., -1.)] {
                let (a, b) = (16. + dx * 7., 16. + dy * 7.);
                out.extend([
                    line(16. + dx * 2., 16. + dy * 2., a, b),
                    line(a, b, a - dx * 4., b),
                    line(a, b, a, b - dy * 4.),
                ]);
            }
        }
        "firewall" => {
            out.push(body(2., 5., 28., 22.));
            for i in 1..4 {
                out.push(line(2., 5. + 5.5 * i as f32, 30., 5. + 5.5 * i as f32));
            }
            for i in 0..4 {
                let a = 5. + 5.5 * i as f32;
                for j in 0..2 {
                    let x = 8. + 4. * (i % 2) as f32 + 11. * j as f32;
                    out.push(line(x, a, x, a + 5.5));
                }
            }
        }
        "storage" => {
            out.push(body(5., 7., 22., 18.));
            out.push(ellipse(5., 21., 22., 8.));
            out.push(box_part(Geometry::Box, 5.4, 18., 21.2, 7., &light, "none"));
            for j in [3., 10., 17.] {
                out.push(ellipse(5., j, 22., 8.));
            }
        }
        "cloud" => {
            for (a, b, w, h) in [
                (1., 11., 15., 14.),
                (8., 5., 16., 17.),
                (18., 10., 13., 15.),
            ] {
                out.push(ellipse(a, b, w, h));
            }
            out.extend([
                box_part(Geometry::Box, 7., 12., 18., 13., &light, "none"),
                line(7., 25., 25., 25.),
            ]);
        }
        "ap" => {
            out.push(ellipse(4., 4., 24., 24.));
            out.push(ellipse(9., 9., 14., 14.));
            out.push(box_part(Geometry::Oval, 14., 14., 4., 4., color, "none"));
        }
        "pc" | "vm" => {
            out.extend([
                body(2., 4., 28., 18.),
                line(16., 22., 16., 27.),
                line(9., 27., 23., 27.),
            ]);
            if key == "vm" {
                out.push(body(7., 8., 12., 9.));
                out.push(body(13., 11., 12., 8.));
            }
        }
        "lb" => {
            out.extend([
                body(11., 2., 10., 8.),
                line(16., 10., 16., 16.),
                line(5., 16., 27., 16.),
            ]);
            for x in [1., 12., 23.] {
                out.extend([line(x + 4., 16., x + 4., 22.), body(x, 22., 8., 7.)]);
            }
        }
        "ups" => {
            out.extend([
                port(12., 2., 8., 3.),
                box_part(Geometry::Round, 6., 5., 20., 24., &light, color),
                line(18., 9., 12., 17.),
                line(12., 17., 20., 17.),
                line(20., 17., 14., 25.),
            ]);
        }
        "pdu" => {
            out.push(box_part(Geometry::Round, 10., 1., 12., 30., &light, color));
            out.push(port(13., 4., 6., 3.));
            for y in [11., 17., 23.] {
                out.extend([port(13., y, 2., 4.), port(17., y, 2., 4.)]);
            }
        }
        "patch" => {
            out.push(body(1., 8., 30., 16.));
            for y in [11., 17.] {
                for x in [4., 10., 18., 24.] {
                    out.push(port(x, y, 4., 4.));
                }
            }
        }
        "rack" => {
            out.push(body(6., 1., 20., 30.));
            for j in 0..5 {
                out.extend([
                    line(8., 5. + 5. * j as f32, 19., 5. + 5. * j as f32),
                    port(21., 4. + 5. * j as f32, 2., 2.),
                ]);
            }
        }
        _ => {
            for y in [3., 13., 23.] {
                out.extend([
                    body(3., y, 26., 7.),
                    port(6., y + 2., 3., 3.),
                    line(15., y + 3.5, 25., y + 3.5),
                ]);
            }
        }
    }
    out
}
