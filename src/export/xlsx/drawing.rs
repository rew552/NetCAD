//! Editable DrawingML, in the same paint order and coordinate system as the screen.
use super::*;
use crate::render::{Frame, Geometry, Item, Primitive, Scene};
use std::collections::HashMap;
const CELL_EMU: i64 = 228_600;
fn emu(px: f32) -> i64 {
    (f64::from(px) * 9_525.).round() as i64
}
fn anchor(out: &mut String, r: Frame) {
    out.push_str("<xdr:twoCellAnchor>");
    for (tag, x, y) in [("from", r.x, r.y), ("to", r.right(), r.bottom())] {
        let x = emu(x);
        let y = emu(y);
        let col = (x / CELL_EMU).min(i64::from(COLS) - 1);
        let row = (y / CELL_EMU).min(i64::from(ROWS) - 1);
        write!(out,"<xdr:{tag}><xdr:col>{col}</xdr:col><xdr:colOff>{}</xdr:colOff><xdr:row>{row}</xdr:row><xdr:rowOff>{}</xdr:rowOff></xdr:{tag}>",x-col*CELL_EMU,y-row*CELL_EMU).unwrap();
    }
}
const END: &str = "<xdr:clientData/></xdr:twoCellAnchor>";
fn xfrm(out: &mut String, r: Frame, origin: Frame, flip: &str, group: bool) {
    let (cx, cy) = (
        emu(r.w).max(i64::from(group)),
        emu(r.h).max(i64::from(group)),
    );
    write!(
        out,
        r#"<a:xfrm{flip}><a:off x="{}" y="{}"/><a:ext cx="{cx}" cy="{cy}"/>"#,
        emu(r.x - origin.x),
        emu(r.y - origin.y)
    )
    .unwrap();
    if group {
        write!(
            out,
            r#"<a:chOff x="0" y="0"/><a:chExt cx="{cx}" cy="{cy}"/>"#
        )
        .unwrap();
    }
    out.push_str("</a:xfrm>");
}
fn properties(id: usize, name: &str) -> String {
    let name = xml(&truncate_utf16(&name.replace(['\r', '\n', '\t'], " "), 180));
    format!(r#"<xdr:cNvPr id="{id}" name="{name} {id}"/>"#)
}
fn color(out: &mut String, c: Option<&str>) {
    if let Some(rgb) = c.and_then(|s| s.strip_prefix('#')) {
        write!(
            out,
            r#"<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>"#
        )
        .unwrap();
    } else {
        out.push_str("<a:noFill/>");
    }
}
fn style(out: &mut String, kind: &str, s: &Style) {
    write!(out, r#"<a:prstGeom prst="{kind}"><a:avLst/></a:prstGeom>"#).unwrap();
    color(out, s.fill.as_deref());
    write!(
        out,
        r#"<a:ln w="{}">"#,
        emu(f32::from(s.width.unwrap_or(1)))
    )
    .unwrap();
    color(out, s.stroke.as_deref());
    if s.dashed == Some(true) {
        out.push_str(r#"<a:prstDash val="dash"/>"#);
    }
}
fn text(out: &mut String, contents: &str, angle: i16, s: &Style) {
    let anchor = match s.vertical.unwrap_or_default() {
        Vertical::Top => "t",
        Vertical::Middle => "ctr",
        Vertical::Bottom => "b",
    };
    let align = match s.align.unwrap_or_default() {
        Align::Left => "l",
        Align::Center => "ctr",
        Align::Right => "r",
    };
    let wrap = if s.wrap == Some(true) {
        "square"
    } else {
        "none"
    };
    let font = xml(s.font.as_deref().unwrap_or(render::FONT));
    let sz = u32::from(s.size.unwrap_or(14)) * 75;
    write!(out,r#"<xdr:txBody><a:bodyPr rot="{}" wrap="{wrap}" anchor="{anchor}" lIns="0" rIns="0" tIns="0" bIns="0"><a:noAutofit/></a:bodyPr><a:lstStyle/>"#,i32::from(angle)*60000).unwrap();
    for line in contents.split('\n') {
        let u = if s.underline == Some(true) {
            "sng"
        } else {
            "none"
        };
        let strike = if s.strike == Some(true) {
            r#" strike="sngStrike""#
        } else {
            ""
        };
        write!(out,r#"<a:p><a:pPr algn="{align}"/><a:r><a:rPr lang="ja-JP" sz="{sz}" b="{}" i="{}" u="{u}"{strike}>"#,u8::from(s.bold.unwrap_or(false)),u8::from(s.italic.unwrap_or(false))).unwrap();
        color(out, Some(s.color.as_deref().unwrap_or(render::INK)));
        write!(out,r#"<a:latin typeface="{font}"/><a:ea typeface="{font}"/></a:rPr><a:t>{}</a:t></a:r></a:p>"#,xml(line)).unwrap();
    }
    out.push_str("</xdr:txBody>");
}
// Emit components in depth-first order. Only the root is anchored in cells.
// Child transforms are relative to their immediate parent. An internal link
// travels with the nearest enclosure shared by its two endpoints.
fn layers<'a>(scene: &'a Scene, sheet: &Sheet) -> Result<Vec<(&'a Item, usize)>> {
    let mut owner: HashMap<_, _> = sheet
        .shapes
        .iter()
        .filter_map(|s| s.parent.map(|p| (s.id, p)))
        .collect();
    if owner.is_empty() {
        return Ok(scene.items.iter().map(|i| (i, 0)).collect());
    }
    let containers: std::collections::HashSet<_> = sheet
        .shapes
        .iter()
        .filter(|s| s.container)
        .map(|s| s.id)
        .collect();
    // Cables stay inside the nearest enclosure shared by *all* endpoints.
    // External and partially connected cables remain on the sheet.
    let mut add_cable = |id: Id, ends: &[Option<Id>]| {
        let Some(Some(first)) = ends.first() else {
            return;
        };
        let ancestors = |node| std::iter::successors(Some(node), |n| owner.get(n).copied());
        let parent = ancestors(*first).find(|p| {
            containers.contains(p)
                && ends
                    .iter()
                    .all(|end| end.is_some_and(|n| ancestors(n).any(|a| a == *p)))
        });
        if let Some(parent) = parent {
            owner.insert(id, parent);
        }
    };
    // A tap inherits the enclosure of its parent wire, regardless of z-order.
    for index in sheet.link_order()? {
        let link = &sheet.links[index];
        add_cable(link.id, &[link.start.target_id(), link.end.target_id()]);
    }
    for cable in &sheet.breakouts {
        add_cable(
            cable.id,
            &cable
                .ends()
                .map(|leg| leg.end.target_id())
                .collect::<Vec<_>>(),
        );
    }
    let mut groups: HashMap<Option<Id>, Vec<&Item>> = HashMap::new();
    for item in &scene.items {
        groups
            .entry(owner.get(&item.id).copied())
            .or_default()
            .push(item);
    }
    let mut result = Vec::with_capacity(scene.items.len());
    let mut stack: Vec<_> = groups
        .remove(&None)
        .unwrap_or_default()
        .into_iter()
        .rev()
        .map(|i| (i, 0))
        .collect();
    while let Some((item, depth)) = stack.pop() {
        result.push((item, depth));
        if let Some(children) = groups.remove(&Some(item.id)) {
            stack.extend(children.into_iter().rev().map(|c| (c, depth + 1)));
        }
    }
    Ok(result)
}

/// Assign targets before writing any connectors. Port bands are shapes within the device group.
#[derive(Default)]
struct Sites {
    ports: HashMap<Id, (usize, Side)>,
    bodies: HashMap<Id, (usize, Rect)>,
}
impl Sites {
    fn new(layers: &[(&Item, usize)], sheet: &Sheet) -> Self {
        let mut sites = Self::default();
        let mut id = 1;
        let sides: HashMap<_, _> = sheet
            .shapes
            .iter()
            .flat_map(|s| &s.ports)
            .map(|p| (p.id, p.side))
            .collect();
        let shapes: HashMap<_, _> = sheet.shapes.iter().map(|s| (s.id, s.bounds)).collect();
        for (item, _) in layers {
            if item.group && item.parts.len() > 1 {
                id += 1;
            }
            for part in &item.parts {
                if matches!(
                    part.geom,
                    Geometry::Box | Geometry::Round | Geometry::Oval | Geometry::AutoShape(_)
                ) {
                    if let Some(port) = part.port {
                        if let Some(&side) = sides.get(&port) {
                            sites.ports.insert(port, (id, side));
                        }
                    } else if let Some(&bounds) = shapes.get(&item.id)
                        && part.frame == Frame::from(bounds)
                    {
                        sites.bodies.entry(item.id).or_insert((id, bounds));
                    }
                }
                id += 1;
            }
        }
        sites
    }
    fn endpoint(&self, out: &mut String, tag: &str, end: &Endpoint) {
        let site = match end {
            Endpoint::Free { .. } | Endpoint::Tap { .. } => None,
            Endpoint::Port { port, .. } => self.ports.get(port).copied(),
            Endpoint::Anchor {
                shape,
                side,
                offset,
            } => self
                .bodies
                .get(shape)
                .filter(|(_, bounds)| *offset * 2 == side.length(*bounds))
                .map(|(id, _)| (*id, *side)),
        };
        if let Some((id, side)) = site {
            let idx = match side {
                Side::Top => 0,
                Side::Left => 1,
                Side::Bottom => 2,
                Side::Right => 3,
            };
            write!(out, r#"<a:{tag} id="{id}" idx="{idx}"/>"#).unwrap();
        }
    }
}
#[derive(Default)]
struct Pictures {
    ids: HashMap<Id, usize>,
    rels: Vec<(&'static str, String)>,
}
impl Pictures {
    fn put(&mut self, package: &mut Package, doc: &Document, n: usize, id: Id) -> Result<usize> {
        if let Some(rid) = self.ids.get(&id) {
            return Ok(*rid);
        }
        let asset = doc
            .assets
            .iter()
            .find(|asset| asset.id == id)
            .ok_or_else(|| Error::invalid("アイコンが見つかりません"))?;
        let bytes = crate::export::raster(&asset.svg, Some((256, 256)))?
            .encode_png()
            .map_err(|e| Error::invalid(e.to_string()))?;
        let rid = self.ids.len() + 1;
        let name = format!("media/image{n}-{rid}.png");
        package.add(&format!("xl/{name}"), &bytes)?;
        self.ids.insert(id, rid);
        self.rels.push(("image", format!("../{name}")));
        Ok(rid)
    }
}
fn shape(out: &mut String, nv: &str, origin: Frame, p: &Primitive) {
    let is_text = matches!(p.geom, Geometry::Text { .. });
    write!(
        out,
        r#"<xdr:sp><xdr:nvSpPr>{nv}<xdr:cNvSpPr txBox="{}"/></xdr:nvSpPr><xdr:spPr>"#,
        u8::from(is_text)
    )
    .unwrap();
    xfrm(out, p.frame, origin, "", false);
    let geom = match p.geom {
        Geometry::AutoShape(auto) => auto.office(),
        Geometry::Oval => "ellipse",
        Geometry::Round => "roundRect",
        _ => "rect",
    };
    if is_text {
        style(out, geom, &Style::default());
    } else {
        style(out, geom, &p.style);
    }
    out.push_str("</a:ln></xdr:spPr>");
    if let Geometry::Text {
        text: contents,
        angle,
    } = &p.geom
    {
        text(out, contents, *angle, &p.style);
    }
    out.push_str("</xdr:sp>");
}
pub(super) fn write(
    package: &mut Package,
    n: usize,
    doc: &Document,
    sheet: &Sheet,
    scene: &Scene,
) -> Result<()> {
    let mut out = format!(
        r#"<xdr:wsDr xmlns:xdr="{BASE}/drawingml/2006/spreadsheetDrawing" xmlns:a="{BASE}/drawingml/2006/main" xmlns:r="{REL}">"#
    );
    let layers = layers(scene, sheet)?;
    ensure!(
        layers.len() == scene.items.len(),
        "描画要素の所属を確認してください"
    );
    let sites = Sites::new(&layers, sheet);
    let mut pictures = Pictures::default();
    let links: HashMap<_, _> = sheet.links.iter().map(|l| (l.id, l)).collect();
    // The renderer emits one segment per pair of points, starting at
    // each physical port and ending at the breakout junction.
    let mut branches = HashMap::new();
    for cable in &sheet.breakouts {
        let mut index = 0;
        for leg in cable.ends() {
            branches.insert((cable.id, index), &leg.end);
            index += leg.route.points.len() - 1;
        }
    }
    let mut id = 1;
    let mut stack = Vec::<Frame>::new();
    for (item, depth) in layers {
        while stack.len() > depth {
            stack.pop();
            out.push_str("</xdr:grpSp>");
            if stack.is_empty() {
                out.push_str(END);
            }
        }
        ensure!(stack.len() == depth, "グループの深さが不正です");
        let group = item.group && item.parts.len() > 1;
        let r = item.bounds;
        let mut origin = stack.last().copied().unwrap_or_default();
        if group {
            if depth == 0 {
                anchor(&mut out, r);
            }
            write!(
                out,
                "<xdr:grpSp><xdr:nvGrpSpPr>{}<xdr:cNvGrpSpPr/></xdr:nvGrpSpPr><xdr:grpSpPr>",
                properties(id, &item.name)
            )
            .unwrap();
            xfrm(&mut out, r, origin, "", true);
            out.push_str("</xdr:grpSpPr>");
            origin = r;
            stack.push(r);
            id += 1;
        }
        for (i, p) in item.parts.iter().enumerate() {
            if !group && depth == 0 {
                anchor(&mut out, p.frame);
            }
            let nv = properties(id, &p.name);
            match p.geom {
                Geometry::Line { a, b, arrow } => {
                    write!(out, "<xdr:cxnSp><xdr:nvCxnSpPr>{nv}<xdr:cNvCxnSpPr>").unwrap();
                    if let Some(link) = links.get(&item.id) {
                        if i == 0 {
                            sites.endpoint(&mut out, "stCxn", &link.start);
                        }
                        if i + 2 == link.route.points.len() {
                            sites.endpoint(&mut out, "endCxn", &link.end);
                        }
                    } else if let Some(endpoint) = branches.get(&(item.id, i)) {
                        sites.endpoint(&mut out, "stCxn", endpoint);
                    }
                    out.push_str("</xdr:cNvCxnSpPr></xdr:nvCxnSpPr><xdr:spPr>");
                    let flip = format!(
                        r#" flipH="{}" flipV="{}""#,
                        u8::from(a.0 > b.0),
                        u8::from(a.1 > b.1)
                    );
                    xfrm(&mut out, p.frame, origin, &flip, false);
                    style(&mut out, "line", &p.style);
                    if arrow {
                        out.push_str(r#"<a:tailEnd type="triangle"/>"#);
                    }
                    out.push_str("</a:ln></xdr:spPr></xdr:cxnSp>");
                }
                Geometry::Asset(asset) => {
                    let rid = pictures.put(package, doc, n, asset)?;
                    write!(out,r#"<xdr:pic><xdr:nvPicPr>{nv}<xdr:cNvPicPr/></xdr:nvPicPr><xdr:blipFill><a:blip r:embed="rId{rid}"/><a:stretch><a:fillRect/></a:stretch></xdr:blipFill><xdr:spPr>"#).unwrap();
                    xfrm(&mut out, p.frame, origin, "", false);
                    out.push_str(
                        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></xdr:spPr></xdr:pic>"#,
                    );
                }
                _ => shape(&mut out, &nv, origin, p),
            }
            if !group && depth == 0 {
                out.push_str(END);
            }
            id += 1;
        }
        ensure!(
            out.len() < 128 * 1024 * 1024,
            "図面が大きすぎます。シートを分けてください"
        );
    }
    while stack.pop().is_some() {
        out.push_str("</xdr:grpSp>");
        if stack.is_empty() {
            out.push_str(END);
        }
    }
    package.xml(
        &format!("xl/drawings/drawing{n}.xml"),
        &(out + "</xdr:wsDr>"),
    )?;
    if !pictures.rels.is_empty() {
        package.rels(
            &format!("xl/drawings/_rels/drawing{n}.xml.rels"),
            &pictures.rels,
        )?;
    }
    Ok(())
}
