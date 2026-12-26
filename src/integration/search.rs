use crate::*;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Hit {
    pub sheet: Option<Id>,
    pub object: Option<Id>,
    pub id: Option<Id>,
    pub at: Option<Point>,
    pub kind: &'static str,
    pub name: String,
}
pub fn search(doc: &Document, query: &str, limit: usize) -> Vec<Hit> {
    let mut hits = vec![];
    let query = query.to_lowercase();
    let found = |name: &str| name.to_lowercase().contains(&query);
    let attrs = |attrs: &Attributes| attrs.iter().any(|(k, v)| found(k) || found(v));
    let by_id = Id::parse_str(&query).ok();
    let matches = |name: &str, id: Id| found(name) || by_id == Some(id);
    let uses = |id: Option<Id>, local: &Attributes| {
        attrs(local)
            || id.and_then(|id| doc.preset(id).ok()).is_some_and(|p| {
                by_id == Some(p.id)
                    || !p.title_overridden(local) && found(&p.name)
                    || p.attrs
                        .iter()
                        .any(|(k, v)| !local.contains_key(k) && (found(k) || found(v)))
            })
    };
    let endpoint =
        |e: &Endpoint| by_id.is_some_and(|id| e.target_id() == Some(id) || e.port_id() == Some(id));
    for s in &doc.sheets {
        let sheet = Some(s.id);
        if matches(&s.name, s.id) {
            hits.push(Hit {
                sheet,
                id: sheet,
                object: None,
                at: None,
                kind: "sheet",
                name: s.name.clone(),
            });
        }
        for c in &s.cells {
            if hits.len() >= limit {
                break;
            }
            if !c.text.is_empty() && found(&c.text) {
                hits.push(Hit {
                    sheet,
                    id: None,
                    object: None,
                    at: Some(c.at),
                    kind: "cell",
                    name: c.text.clone(),
                });
            }
        }
        for shape in &s.shapes {
            if hits.len() >= limit {
                break;
            }
            let object = Some(shape.id);
            let at = Some(shape.bounds.origin());
            let lan = (shape.kind == Kind::Segment)
                .then(|| shape.segment_label(shape.preset.and_then(|id| doc.preset(id).ok())));
            if matches(&shape.name, shape.id)
                || lan.as_deref().is_some_and(found)
                || shape.kind == Kind::Trunk && found(&render::trunk_group(doc, s, shape, true))
                || uses(shape.preset, &shape.attrs)
                || shape
                    .extra_networks
                    .iter()
                    .any(|id| uses(Some(*id), &Attributes::new()))
                || shape
                    .entries
                    .iter()
                    .any(|e| found(&e.description) || uses(e.preset, &e.attrs))
                || by_id.is_some_and(|id| {
                    shape.members.contains(&id)
                        || shape.asset == Some(id)
                        || shape.parent == Some(id)
                        || shape.part == Some(id)
                })
                || found(&shape.icon)
                || found(&format!("{:?}", shape.kind))
            {
                hits.push(Hit {
                    sheet,
                    id: object,
                    object,
                    at,
                    kind: "shape",
                    name: lan
                        .filter(|_| shape.name.is_empty())
                        .unwrap_or_else(|| shape.name.clone()),
                });
            }
            for (p, placement) in shape.ports.iter().zip(shape.port_layout()) {
                if hits.len() >= limit {
                    break;
                }
                if matches(&p.name, p.id) || found(&p.transceiver) {
                    hits.push(Hit {
                        sheet,
                        id: Some(p.id),
                        object,
                        at: Some(placement.point),
                        kind: "port",
                        name: p.name.clone(),
                    });
                }
            }
        }
        for link in &s.links {
            if hits.len() >= limit {
                break;
            }
            if matches(&link.name, link.id)
                || found(&render::link_description(doc, link))
                || found(link.relation.title())
                || found(&format!("{:?}", link.relation))
                || if link.is_trunk() {
                    let mut active = link.attrs.clone();
                    active.retain(|key, _| !matches!(key.as_str(), "network" | "vlan" | "subnet"));
                    uses(link.diagram_preset(doc), &active)
                } else {
                    uses(link.preset, &link.attrs)
                }
                || link
                    .allowed_networks()
                    .iter()
                    .any(|id| uses(Some(*id), &Attributes::new()))
                || endpoint(&link.start)
                || endpoint(&link.end)
            {
                hits.push(Hit {
                    sheet,
                    id: Some(link.id),
                    object: Some(link.id),
                    at: link.route.points.first().copied(),
                    kind: "link",
                    name: link.name.clone(),
                });
            }
        }
        for b in &s.breakouts {
            if hits.len() >= limit {
                break;
            }
            if matches(&b.name, b.id)
                || uses(b.preset, &b.attrs)
                || b.ends()
                    .any(|leg| by_id == Some(leg.id) || endpoint(&leg.end))
            {
                hits.push(Hit {
                    sheet,
                    id: Some(b.id),
                    object: Some(b.id),
                    at: Some(b.junction),
                    kind: "breakout",
                    name: b.name.clone(),
                });
            }
        }
        if hits.len() >= limit {
            break;
        }
    }
    for p in &doc.presets {
        if hits.len() >= limit {
            break;
        }
        if matches(&p.name, p.id) || attrs(&p.attrs) {
            hits.push(Hit {
                sheet: None,
                object: None,
                id: Some(p.id),
                at: None,
                kind: "preset",
                name: p.name.clone(),
            });
        }
    }
    hits.truncate(limit);
    hits
}
