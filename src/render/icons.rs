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
        "vswitch" => {
            // Upper ports join a virtual bus. A separate physical uplink
            // differentiates this from the one-to-many load balancer.
            for x in [6., 16., 26.] {
                out.extend([ellipse(x - 3., 1., 6., 6.), line(x, 7., x, 12.)]);
            }
            out.extend([
                box_part(Geometry::Round, 1., 12., 30., 9., &light, color),
                line(6., 16.5, 26., 16.5),
                line(6., 16.5, 9., 14.),
                line(26., 16.5, 23., 19.),
                line(16., 21., 16., 25.),
                body(11., 25., 10., 6.),
            ]);
        }
        "hypervisor" => {
            out.push(box_part(Geometry::Round, 1., 2., 30., 28., &light, color));
            for x in [5., 18.] {
                out.push(box_part(Geometry::Box, x, 6., 9., 11., "#FFFFFF", color));
                out.push(line(x, 9., x + 9., 9.));
            }
            out.extend([
                line(1., 21., 31., 21.),
                port(5., 24., 4., 3.),
                line(14., 25., 26., 25.),
            ]);
        }
        "storage" => {
            out.push(box_part(Geometry::Round, 1., 5., 30., 22., &light, color));
            out.push(line(1., 14., 31., 14.));
            out.push(line(16., 5., 16., 14.));
            for x in [5., 20.] {
                out.push(port(x, 8., 7., 3.));
            }
            for x in [4., 10., 16., 22.] {
                out.push(body(x, 17., 5., 7.));
            }
        }
        "shelf" => {
            out.push(body(1., 7., 30., 18.));
            for y in [9., 17.] {
                for x in [4., 10., 16., 22.] {
                    out.push(box_part(Geometry::Box, x, y, 5., 6., "#FFFFFF", color));
                }
            }
            out.extend([port(1., 11., 2., 9.), port(29., 11., 2., 9.)]);
        }
        "database" => {
            out.push(ellipse(5., 21., 22., 8.));
            out.push(box_part(Geometry::Box, 5., 7., 22., 18., &light, "none"));
            out.extend([
                line(5., 7., 5., 25.),
                line(27., 7., 27., 25.),
                ellipse(5., 3., 22., 8.),
            ]);
        }
        "volume" => {
            for i in [0., 4., 8.] {
                out.push(body(10. - i, 3. + i, 20., 17.));
            }
            out.push(line(6., 16., 18., 16.));
        }
        "lun" => {
            out.push(ellipse(3., 3., 26., 26.));
            out.push(ellipse(12., 12., 8., 8.));
            out.extend([
                line(16., 3., 16., 12.),
                line(20., 16., 29., 16.),
                body(17., 21., 14., 8.),
                line(20., 25., 28., 25.),
            ]);
        }
        "datastore" => {
            out.extend([
                line(7., 9., 7., 13.),
                line(25., 9., 25., 13.),
                line(7., 13., 25., 13.),
                line(16., 13., 16., 17.),
                body(2., 3., 10., 6.),
                body(20., 3., 10., 6.),
                body(4., 17., 24., 12.),
                line(4., 23., 28., 23.),
                port(7., 19., 4., 2.),
                port(7., 25., 4., 2.),
            ]);
        }
        "share" => {
            out.extend([
                body(2., 6., 12., 7.),
                body(2., 10., 28., 16.),
                line(2., 14., 30., 14.),
            ]);
        }
        "users" => {
            out.push(box_part(Geometry::Round, 15., 15., 15., 12., &light, color));
            out.extend([
                ellipse(18., 5., 9., 9.),
                box_part(Geometry::Round, 1., 16., 18., 13., &light, color),
                ellipse(5., 3., 11., 11.),
            ]);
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
        "pc" => {
            out.extend([
                body(2., 4., 28., 18.),
                line(16., 22., 16., 27.),
                line(9., 27., 23., 27.),
            ]);
        }
        "vm" => {
            out.extend([
                body(2., 3., 21., 17.),
                line(2., 7., 23., 7.),
                box_part(Geometry::Box, 9., 11., 21., 17., "#FFFFFF", color),
                line(9., 16., 30., 16.),
                port(12., 13., 3., 2.),
            ]);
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
