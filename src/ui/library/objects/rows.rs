use super::*;
use properties::{links::endpoint_label, structure::display_name};
use std::collections::{HashMap, HashSet};

pub(super) struct Row {
    pub target: Target,
    pub at: Point,
    pub title: String,
    pub details: String,
    pub content: Content,
    pub depth: usize,
    pub matched: bool,
}

pub(super) enum Content {
    Component {
        subtitle: String,
        open: Option<bool>,
    },
    Port {
        peer: Option<String>,
    },
    Cable {
        badge: &'static str,
        ends: [String; 2],
    },
}

struct Outline<'a> {
    doc: &'a Document,
    sheet: &'a Sheet,
    expanded: &'a HashSet<Id>,
    children: HashMap<Id, Vec<&'a Shape>>,
    peers: HashMap<(Id, Id), Vec<&'a Endpoint>>,
    query: Vec<String>,
}

impl Outline<'_> {
    fn matches(&self, text: &str) -> bool {
        if self.query.is_empty() {
            return true;
        }
        let text = text.to_lowercase();
        self.query.iter().all(|term| {
            // In "SV-01 NIC 1 p1" the card number must not match SV-01 or p1.
            if self.query.len() > 1 && term.bytes().all(|c| c.is_ascii_digit()) {
                text.split(|c: char| !c.is_ascii_alphanumeric())
                    .any(|word| word == term)
            } else {
                text.contains(term)
            }
        })
    }

    fn details(&self, preset: Option<Id>, attrs: &Attributes) -> String {
        let mut values = self
            .doc
            .attributes(preset, attrs)
            .into_values()
            .collect::<Vec<_>>();
        if let Some(id) = preset
            && let Ok(p) = self.doc.preset(id)
            && !p.title_overridden(attrs)
        {
            // A VLAN appended to distinguish two presets isn't a second
            // VLAN on an object that explicitly overrode the definition.
            let name = if p.category == Category::Network
                && attrs
                    .get("vlan")
                    .is_some_and(|v| Some(v) != p.attrs.get("vlan"))
            {
                p.name.clone()
            } else {
                self.doc.preset_title(p)
            };
            values.insert(0, name);
        }
        values.join("  ")
    }

    fn component(&self, s: &Shape, parent: &str, depth: usize, rows: &mut Vec<Row>) {
        let title = display_name(self.doc, s);
        let path = if parent.is_empty() {
            title.clone()
        } else {
            format!("{parent} / {title}")
        };
        let children = self.children.get(&s.id).map_or(&[][..], Vec::as_slice);
        let expandable = !children.is_empty() || !s.ports.is_empty();
        let mut summary = Vec::new();
        if !children.is_empty() {
            summary.push(format!("内部部品 {}", children.len()));
        }
        if !s.ports.is_empty() {
            let free = s
                .ports
                .iter()
                .filter(|p| !self.peers.contains_key(&(s.id, p.id)))
                .count();
            summary.push(format!("{} ポート・空き {free}", s.ports.len()));
        }
        let kind = actions::shape_name(s);
        let mut info = if s.kind == Kind::Trunk {
            format!(
                "{} 本  {}",
                s.members.len(),
                render::trunk_group(self.doc, self.sheet, s, true)
            )
        } else {
            self.details(s.preset, &s.attrs)
        };
        for entry in &s.entries {
            info.push_str("  ");
            info.push_str(&self.doc.entry_info(entry).0);
        }
        let at = s.bounds.origin();
        let subtitle = if expandable {
            summary.join("  ")
        } else if title == kind && !info.is_empty() {
            info.clone()
        } else {
            format!("{kind}  {info}")
        };
        let mut details = format!(
            "{path}  {}\n{kind}  {}  {info}",
            cell_name(at),
            summary.join("  ")
        );
        if s.kind == Kind::Trunk {
            for &id in &s.extra_networks {
                details.push_str("  ");
                details.push_str(&self.details(Some(id), &Attributes::new()));
            }
        }
        let matched = self.matches(&details);
        let searching = !self.query.is_empty();
        let open = self.expanded.contains(&s.id);
        let start = rows.len();
        rows.push(Row {
            target: Target::Object(s.id),
            at,
            title,
            details,
            depth,
            matched,
            content: Content::Component {
                subtitle,
                open: (expandable && !searching).then_some(open),
            },
        });
        if searching || open {
            for child in children {
                self.component(child, &path, depth + 1, rows);
            }
            // Searching by a device name should not flood the list with all its ports.
            if !searching || !self.matches(&path) {
                for p in &s.ports {
                    let peers = self.peers.get(&(s.id, p.id));
                    let state = if peers.is_some() {
                        "接続済み"
                    } else {
                        "空き"
                    };
                    let details = format!(
                        "{path} / {}\n{}面  {state}  {}",
                        p.name,
                        actions::side_name(p.side),
                        p.transceiver
                    );
                    if !self.matches(&format!("ポート {details}")) {
                        continue;
                    }
                    let peer = peers.map(|peers| {
                        let mut dest = endpoint_label(self.doc, self.sheet, peers[0]);
                        if peers.len() > 1 {
                            dest = format!("{} 件  {dest}", peers.len());
                        }
                        dest
                    });
                    let details = if let Some(peer) = &peer {
                        format!("{details}\n{peer}")
                    } else {
                        details
                    };
                    rows.push(Row {
                        target: Target::Port(s.id, p.id),
                        at,
                        title: p.name.clone(),
                        details,
                        depth: depth + 1,
                        matched: true,
                        content: Content::Port { peer },
                    });
                }
            }
        }
        // Keep the path down to each match without changing open/closed state.
        if !matched && rows.len() == start + 1 {
            rows.pop();
        }
    }

    fn cables(&self, rows: &mut Vec<Row>) {
        let mut groups = HashMap::new();
        for group in &self.sheet.shapes {
            for &id in &group.members {
                groups.insert(id, &group.name);
            }
        }
        let label = |end| endpoint_label(self.doc, self.sheet, end);
        for l in &self.sheet.links {
            let badge = match l.relation {
                Relation::Physical => "物理",
                Relation::Network => "論理",
                Relation::Storage => "利用",
            };
            let mut ends = [label(&l.start), label(&l.end)];
            if l.relation == Relation::Network {
                for (end, note) in ends.iter_mut().zip(l.interface_labels()) {
                    if !note.is_empty() {
                        end.push_str("  ");
                        end.push_str(&note);
                    }
                }
            }
            let mut title = render::link_description(self.doc, l);
            if let Some(group) = groups.get(&l.id) {
                title = format!("{group}  {title}").trim().into();
            }
            if title.trim().is_empty() {
                title = l.relation.title().into();
            }
            let (badge, heading) = if title == l.relation.title() || title.trim() == badge {
                ("", l.relation.title().to_owned())
            } else {
                (badge, format!("{}  {title}", l.relation.title()))
            };
            let mut details = format!(
                "{heading}\n{}\n{}\n{}",
                ends[0],
                ends[1],
                if l.is_trunk() {
                    let mut attrs = l.attrs.clone();
                    attrs.retain(|key, _| !matches!(key.as_str(), "vlan" | "network" | "subnet"));
                    self.details(l.diagram_preset(self.doc), &attrs)
                } else {
                    self.details(l.preset, &l.attrs)
                }
            );
            for id in l.allowed_networks() {
                details.push_str("  ");
                details.push_str(&self.details(Some(*id), &Attributes::new()));
            }
            if self.matches(&details) {
                rows.push(Row {
                    target: Target::Object(l.id),
                    at: l.route.points[0],
                    title,
                    details,
                    depth: 0,
                    matched: true,
                    content: Content::Cable { badge, ends },
                });
            }
        }
        for b in &self.sheet.breakouts {
            let ends = [
                label(&b.input.end),
                format!("{} 分岐  {}", b.outputs.len(), label(&b.outputs[0].end)),
            ];
            let title = if b.name.trim().is_empty() {
                "ブレークアウト".into()
            } else {
                b.name.clone()
            };
            let details = format!(
                "ブレークアウト配線  {title}\n{}\n{}",
                b.ends()
                    .map(|leg| label(&leg.end))
                    .collect::<Vec<_>>()
                    .join("\n"),
                self.details(b.preset, &b.attrs)
            );
            if self.matches(&details) {
                rows.push(Row {
                    target: Target::Object(b.id),
                    at: b.junction,
                    title,
                    details,
                    depth: 0,
                    matched: true,
                    content: Content::Cable {
                        badge: "分岐",
                        ends,
                    },
                });
            }
        }
    }
}

pub(super) fn outline(doc: &Document, sheet: &Sheet, lib: &Library) -> Vec<Row> {
    let mut rows = vec![];
    let mut index = Outline {
        doc,
        sheet,
        expanded: &lib.expanded,
        children: HashMap::new(),
        peers: HashMap::new(),
        query: lib.find.split_whitespace().map(str::to_lowercase).collect(),
    };
    if lib.filter != ObjectFilter::Links {
        for s in &sheet.shapes {
            if let Some(parent) = s.parent {
                index.children.entry(parent).or_default().push(s);
            }
        }
        let mut connect = |a: &Endpoint, b| {
            if let Endpoint::Port { shape, port } = a {
                index.peers.entry((*shape, *port)).or_default().push(b);
            }
        };
        for l in &sheet.links {
            connect(&l.start, &l.end);
            connect(&l.end, &l.start);
        }
        for cable in &sheet.breakouts {
            for leg in &cable.outputs {
                connect(&cable.input.end, &leg.end);
                connect(&leg.end, &cable.input.end);
            }
        }
        for s in &sheet.shapes {
            if s.parent.is_none()
                && (lib.filter == ObjectFilter::All || matches!(s.kind, Kind::Icon | Kind::Device))
            {
                index.component(s, "", 0, &mut rows);
            }
        }
    }
    if lib.filter != ObjectFilter::Devices {
        index.cables(&mut rows);
    }
    if lib.filter == ObjectFilter::All && !index.query.is_empty() {
        for cell in &sheet.cells {
            let label = cell_name(cell.at);
            if !cell.text.is_empty() && index.matches(&format!("セル {label} {}", cell.text)) {
                rows.push(Row {
                    target: Target::Cell(cell.at),
                    at: cell.at,
                    title: cell.text.clone(),
                    details: cell.text.clone(),
                    depth: 0,
                    matched: true,
                    content: Content::Component {
                        subtitle: "セル".into(),
                        open: None,
                    },
                });
            }
        }
    }
    rows
}
