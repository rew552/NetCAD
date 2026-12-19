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
    let matches =
        |name: &str, id: Id| found(name) || (!query.is_empty() && query == id.to_string());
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
            if matches(&shape.name, shape.id)
                || attrs(&shape.attrs)
                || shape.entries.iter().any(|e| found(&e.description))
            {
                hits.push(Hit {
                    sheet,
                    id: object,
                    object,
                    at,
                    kind: "shape",
                    name: shape.name.clone(),
                });
            }
            for p in &shape.ports {
                if hits.len() >= limit {
                    break;
                }
                if matches(&p.name, p.id) || found(&p.transceiver) {
                    hits.push(Hit {
                        sheet,
                        id: Some(p.id),
                        object,
                        at,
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
            if matches(&link.name, link.id) || attrs(&link.attrs) {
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
            if matches(&b.name, b.id) || attrs(&b.attrs) {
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
