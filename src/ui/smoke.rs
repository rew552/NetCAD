//! Opt-in native rendering checks. Always isolated, never reads a real document.
use super::*;
use std::time::Instant;
#[path = "../../tests/fixtures/excel.rs"]
mod excel;
#[path = "../../tests/fixtures/campus.rs"]
mod fixture;

const CAMPUS: usize = 181;
const COMPOSITE: usize = CAMPUS + 1;
const CAMPUS_EDIT: usize = COMPOSITE + 1;
const LABELED: usize = CAMPUS_EDIT + 1;
const PASTE_PREVIEW: usize = LABELED + 1;
const PASTE_RESULT: usize = PASTE_PREVIEW + 1;
const LAST_SCREEN: usize = 207;
const WARMUP: u32 = 30;
const FRAMES: u32 = 120;
pub(super) struct Capture {
    app: App,
    dir: PathBuf,
    frame: u32,
    step: usize,
    start: Instant,
    last: Instant,
    pointer: Option<Pos2>,
    gaps: Vec<f64>,
    work: Vec<f64>,
}
impl Capture {
    pub fn new(dir: PathBuf, start: Instant) -> Self {
        std::fs::create_dir(&dir).expect("Use a new, empty output path");
        #[cfg(target_os = "macos")]
        clipboard::check_private_pasteboard();
        Self {
            app: App::default(),
            dir,
            frame: 0,
            step: 0,
            start,
            last: start,
            pointer: None,
            gaps: vec![],
            work: vec![],
        }
    }
    // One Nexus family, four diagram labels. Exercise the same pictograms
    // in the palette, on the sheet and in a reopened drawing.
    fn fabric(&mut self) {
        let app = &mut self.app;
        for (key, name, x, y) in [
            ("cisco:nexus-switch", "Spine-01", 9, 3),
            ("cisco:nexus-switch", "Spine-02", 27, 3),
            ("cisco:nexus-switch", "Leaf-01", 9, 12),
            ("cisco:nexus-switch", "Leaf-02", 27, 12),
            ("cisco:server", "Cisco UCS", 9, 21),
            ("netapp:aff", "NetApp AFF", 27, 21),
        ] {
            let part = app
                .catalog
                .all
                .parts
                .iter()
                .find(|p| p.drawing.shapes[0].icon == key)
                .unwrap()
                .clone();
            assert!(app.exec(Command::PlacePart {
                part: Box::new(part),
                at: Some(pt(x, y)),
                parent: None
            }));
            let mut s = app.sheet().shapes.last().unwrap().clone();
            s.name = name.into();
            assert!(app.exec(Command::UpdateShape { shape: s }));
        }
        for (a, b) in [(0, 2), (0, 3), (1, 2), (1, 3), (2, 4), (3, 5)] {
            let end = |index: usize, side| Endpoint::Anchor {
                shape: app.sheet().shapes[index].id,
                side,
                offset: 3,
            };
            let mut link = Link::new(end(a, Side::Bottom), end(b, Side::Top));
            link.mode = PathMode::Straight;
            link.relation = Relation::Network;
            assert!(app.exec(Command::AddLink { link }));
        }
        app.cell(pt(0, 0), false);
        let file = self.dir.join("Fabric.ncad");
        app.ws.save_as(&file, None).unwrap();
        let doc = storage::read(&file).unwrap().0;
        assert_eq!(&doc, app.edit().doc());
        assert_eq!(doc.sheets[0].links.len(), 6);
        export::write(&self.dir.join("Fabric.xlsx"), &doc, 0).unwrap();
    }
    fn mixed_labels(&mut self, z: f32) {
        self.app = App::default();
        self.app.prefs.mode = Mode::Physical;
        for (i, name) in [
            "ポート 12",
            "VLAN 100 業務",
            "10 GbE",
            "vmnic0",
            "IOM B",
            "漢字Ａ1",
        ]
        .into_iter()
        .enumerate()
        {
            let x = 2 + (i % 3) as i32 * 12;
            let y = 1 + (i / 3) as i32 * 12;
            let mut s = Shape::new(Kind::Device, name, rect(x, y + 1, 10, 7));
            s.style.bold = Some(i % 2 == 0);
            s.ports.push(Port {
                id: Id::new_v4(),
                name: name.into(),
                side: Side::Top,
                row: 1,
                ..Default::default()
            });
            self.app
                .ws
                .editor
                .apply(&[
                    Command::AddShape { shape: s },
                    Command::SetCell {
                        at: pt(x, y),
                        text: name.into(),
                    },
                ])
                .unwrap();
        }
        self.app.prefs.zoom = z;
        self.app.objects(vec![self.app.sheet().shapes[0].id], None);
    }
    fn management_networks(&mut self) {
        let app = &mut self.app;
        *app = App::default();
        app.prefs.mode = Mode::Logical;
        let device = |app: &mut App, name: &str, icon: &str, x, y, side, offset| {
            let mut shape = Shape::new(Kind::Device, name, rect(x, y, 9, 4));
            shape.icon = icon.into();
            let shape_id = shape.id;
            assert!(app.exec(Command::AddShape { shape }));
            Endpoint::Anchor {
                shape: shape_id,
                side,
                offset,
            }
        };
        for (index, (vlan, suffix, y)) in
            [("100", "A", 5), ("200", "B", 19)].into_iter().enumerate()
        {
            let mut preset = dialogs::network_table::blank(Category::Network);
            preset.name = "管理系".into();
            preset.style.stroke = Some("#16803D".into());
            preset.attrs.insert("vlan".into(), vlan.into());
            preset.attrs.insert(
                "subnet".into(),
                if index == 0 {
                    "198.51.100.0/24"
                } else {
                    "203.0.113.0/24"
                }
                .into(),
            );
            let id = preset.id;
            assert!(app.exec(Command::AddPreset { preset }));
            app.start_connection(id);
            let left = device(
                app,
                &format!("管理 SW-{suffix}"),
                "switch",
                2,
                y - 2,
                Side::Right,
                2,
            );
            let right = device(
                app,
                &format!("運用端末 {suffix}"),
                "pc",
                23,
                y - 2,
                Side::Left,
                2,
            );
            app.connect(left, right, PathMode::Orthogonal);
            let mut link = app.sheet().links.last().unwrap().clone();
            link.attrs.insert("start_ip".into(), ".254".into());
            link.attrs.insert("end_ip".into(), ".11".into());
            assert!(app.exec(Command::UpdateLink { link }));
            if index == 0 {
                let monitor = device(app, "監視サーバー", "server", 11, 10, Side::Top, 4);
                let tap = app.sheet().links[0].tap_at(pt(15, y)).unwrap();
                app.connect(tap, monitor, PathMode::Orthogonal);
            }
        }
        assert_eq!(app.sheet().links.len(), 3);
        app.view.fit = true;
    }

    /// One vertical trunk with ten nonconsecutive VLAN IDs. Only two
    /// networks have their gateway on the local L3 switch.
    fn trunk_example(&mut self, ctx: &Context) {
        let app = &mut self.app;
        *app = App::default();
        app.prefs.mode = Mode::Logical;
        let all = app.catalog.all.clone();
        let part = |name| all.parts.iter().find(|p| p.name() == name).unwrap().id();
        let mut networks = vec![];
        for (i, vlan) in [10, 20, 30, 50, 100, 200, 120, 300, 310, 910]
            .into_iter()
            .enumerate()
        {
            let id = Id::new_v4();
            let mut attrs = Attributes::from([("vlan".into(), vlan.to_string())]);
            let (name, ink) = match vlan {
                100 => ("業務端末".into(), "#166DB9"),
                200 => ("業務サーバー".into(), "#007968"),
                _ => (format!("VLAN {vlan}"), "#486A89"),
            };
            if vlan == 100 || vlan == 200 {
                attrs.insert("network".into(), name.clone());
                attrs.insert("subnet".into(), format!("10.{vlan}.0.0/24"));
            }
            assert!(app.exec(Command::AddPreset {
                preset: Preset {
                    id,
                    name,
                    attrs,
                    category: Category::Network,
                    style: Style {
                        dashed: Some(i == 5),
                        ..render::stroke(ink, 2)
                    },
                    ..Default::default()
                }
            }));
            networks.push(id);
        }
        app.place_part(part("L2 スイッチ"), pt(6, 2), None);
        let upper = app.single().unwrap();
        app.place_part(part("L3 スイッチ"), pt(6, 10), None);
        let lower = app.single().unwrap();
        app.place_part(part("VRF"), pt(0, 0), Some(lower));
        let vrf = app.single().unwrap();
        assert!(app.set_text("VRF 業務".into()));
        for (i, vlan) in [(4, "100"), (5, "200")] {
            app.place_part(part("VLAN インターフェース"), pt(0, 0), Some(vrf));
            let mut shape = app.sheet().shape(app.single().unwrap()).unwrap().clone();
            shape.attrs.insert("vlan".into(), vlan.into());
            shape.attrs.insert("ip".into(), ".254".into());
            shape
                .style
                .stroke
                .clone_from(&app.edit().doc().preset(networks[i]).unwrap().style.stroke);
            assert!(app.exec(Command::UpdateShape { shape }));
        }
        let svi = app.single().unwrap();
        let mut link = Link::new(
            Endpoint::Anchor {
                shape: upper,
                side: Side::Bottom,
                offset: 7,
            },
            Endpoint::Anchor {
                shape: lower,
                side: Side::Top,
                offset: 7,
            },
        );
        link.relation = Relation::Network;
        let id = link.id;
        if self.step < 123 {
            link.trunk.clone_from(&networks);
            link.style = Style {
                dashed: Some(false),
                ..render::stroke("#196BAB", 2)
            };
            link.show_trunk_vlans = self.step == 122;
            assert!(app.exec(Command::AddLink { link }));
            app.objects(
                vec![match self.step {
                    115 => vrf,
                    116 => svi,
                    _ => id,
                }],
                None,
            );
        } else {
            // Reproduce the two independent SVIs five cells apart, including
            // their parent VRF and the path through the two nested containers.
            assert!(app.batch(vec![
                Command::Delete {
                    ids: vec![upper],
                    confirm: true
                },
                Command::Move {
                    ids: vec![lower],
                    delta: pt(0, -8)
                }
            ]));
            let outgoing: Vec<_> = app.sheet().children(vrf).cloned().collect();
            let mut lanes = vec![];
            let y = app.sheet().shape(lower).unwrap().bounds.bottom() + 6;
            for (mut s, net) in outgoing.into_iter().zip([networks[4], networks[5]]) {
                let x = s.bounds.center().x;
                let start = s.anchor_at(pt(x, s.bounds.bottom()));
                s.id = Id::new_v4();
                s.parent = None;
                s.attrs.insert("ip".into(), ".253".into());
                s.bounds.y = y;
                let mut lane = Link::new(start, s.anchor_at(pt(x, y)));
                lane.relation = Relation::Network;
                lane.preset = Some(net);
                lanes.push(lane.id);
                assert!(app.batch(vec![
                    Command::AddShape { shape: s },
                    Command::AddLink { link: lane }
                ]));
            }
            app.objects(lanes.clone(), None);
            if self.step != 127 {
                app.add_trunk_frame();
                let frame = app.single().unwrap();
                assert_eq!(app.sheet().shape(frame).unwrap().kind, Kind::Trunk);
                if self.step == 123 {
                    let host = render::Frame::from(app.sheet().shape(lower).unwrap().bounds);
                    let labels = app.scene();
                    let tags = labels
                        .items
                        .iter()
                        .flat_map(|i| &i.parts)
                        .filter(|p| p.name == "配線ラベル")
                        .collect::<Vec<_>>();
                    assert_eq!(tags.len(), 2);
                    assert!(
                        tags.iter().all(|tag| tag.frame.y > host.bottom()),
                        "labels must fit below the chassis"
                    );
                }
                if self.step == 124 {
                    app.objects(vec![lanes[0]], None);
                } else if self.step == 125 {
                    app.move_selection(pt(0, 2));
                } else if self.step == 126 {
                    app.cell(pt(1, 1), false);
                } else if matches!(self.step, 134 | 135) {
                    app.objects(vec![lower], None);
                    app.modal(Dialog::Ports(
                        lower,
                        vec![PortRow {
                            side: if self.step == 134 {
                                Side::Bottom
                            } else {
                                Side::Right
                            },
                            prefix: "25GE".into(),
                            start: "1/0/08".into(),
                            ..Default::default()
                        }],
                    ));
                }
            }
        }
        assert!(
            app.sheet().links.iter().all(|l| !l.route.unresolved),
            "step {}: {:?}",
            self.step,
            app.sheet().links
        );
        app.prefs.zoom = 1.25;
        app.view.jump = None;
        app.open_inspector();
        if let Some(file) = match self.step {
            114 => Some("trunk.ncad"),
            122 => Some("trunk-detail.ncad"),
            123 => Some("trunk-logical.ncad"),
            125 => Some("trunk-moved.ncad"),
            127 => Some("trunk-before.ncad"),
            _ => None,
        } {
            std::fs::write(
                self.dir.join(file),
                storage::encode(app.edit().doc()).unwrap(),
            )
            .unwrap();
        } else if self.step == 117 {
            app.modal(Dialog::Trunk(id, networks, false));
        } else if self.step == 118 {
            app.view.fit = true;
        } else if self.step == 119 {
            app.cell(pt(1, 1), false);
            app.start_connection(networks[5]);
        } else if self.step == 120 {
            app.cell(pt(1, 1), false);
        } else if self.step == 121 {
            app.cell(pt(1, 1), false);
            app.start_connection(networks[5]);
            app.new_definition(ctx, Category::Network);
        }
    }
    fn campus(&mut self, labeled: bool) {
        let mut app = App::default();
        let (commands, _) = if labeled {
            fixture::labeled_campus()
        } else {
            fixture::campus()
        };
        app.ws.editor.apply(&commands).unwrap();
        let id = app.sheet().id;
        app.ws
            .editor
            .apply(&[
                Command::DuplicateSheet { id },
                Command::DuplicateSheet { id },
                Command::SelectSheet { id },
            ])
            .unwrap();
        assert_eq!(app.edit().doc().sheets.len(), 3);
        assert_eq!(
            (app.sheet().shapes.len(), app.sheet().links.len()),
            (100, 200)
        );
        app.prefs.zoom = 0.35;
        app.prefs.mode = Mode::Logical;
        self.app = app;
    }
    fn report(&mut self, ctx: &Context) {
        assert_eq!(self.gaps.len(), FRAMES as usize);
        self.gaps.sort_by(f64::total_cmp);
        self.work.sort_by(f64::total_cmp);
        let p95 = self.gaps.len() * 95 / 100 - 1;
        eprintln!(
            "NetCAD native {} size={:?} scale={} {} frames | {:.1} updates/s | p95 interval {:.2} ms | p95 UI work {:.2} ms",
            match self.step {
                CAMPUS => "campus pan",
                CAMPUS_EDIT => "campus edit",
                LABELED => "campus labeled edit",
                _ => "composite edit",
            },
            ctx.content_rect().size(),
            ctx.pixels_per_point(),
            FRAMES,
            1000. * f64::from(FRAMES) / self.gaps.iter().sum::<f64>(),
            self.gaps[p95],
            self.work[p95]
        );
    }
}
impl eframe::App for Capture {
    // These inputs are local to the synthetic test window. Never move the OS
    // pointer or click other apps. Locate controls using the rendered labels.
    fn raw_input_hook(&mut self, _: &Context, input: &mut eg::RawInput) {
        let key = |key, modifiers| eg::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        if self.frame == 10 {
            match self.step {
                PASTE_RESULT => input.events.push(key(eg::Key::Enter, eg::Modifiers::NONE)),
                173 => input.events.extend([
                    key(eg::Key::A, eg::Modifiers::COMMAND),
                    eg::Event::Text("25GbE".into()),
                    key(eg::Key::Enter, eg::Modifiers::NONE),
                ]),
                178 => input.events.push(eg::Event::Text("100".into())),
                196 => input.events.push(eg::Event::Text("MPLS".into())),
                200 => input
                    .events
                    .push(eg::Event::Text("オブジェクトストレージ".into())),
                174 => input
                    .events
                    .push(key(eg::Key::Backspace, eg::Modifiers::NONE)),
                _ => {}
            }
        }
        if ((106..CAMPUS).contains(&self.step) || self.step > PASTE_RESULT) && self.frame == 1 {
            input.events.push(eg::Event::PointerGone);
        }
        if let Some(pos) = self.pointer {
            let start = if matches!(
                self.step,
                151 | 179 | 190 | 191 | 194 | 195 | 197 | 199 | 201 | 203 | 204
            ) && self.frame > 12
            {
                13
            } else {
                5
            };
            if self.frame == start {
                input.events.push(eg::Event::PointerMoved(pos));
            }
            if !matches!(self.step, 102 | 105 | 192)
                && (start + 1..=start + 2).contains(&self.frame)
            {
                input.events.push(eg::Event::PointerButton {
                    pos,
                    button: if self.step == 149 {
                        eg::PointerButton::Secondary
                    } else {
                        eg::PointerButton::Primary
                    },
                    pressed: self.frame == start + 1,
                    modifiers: Default::default(),
                });
            }
        }
        if self.frame == 20 {
            match self.step {
                197 => input.events.push(eg::Event::Text("VPN GW".into())),
                203 => input.events.push(eg::Event::Text("ＯＣＩ".into())),
                _ => {}
            }
        }
    }

    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if self.step > LAST_SCREEN {
            ctx.send_viewport_cmd(eg::ViewportCommand::Close);
            return;
        }
        let tick = Instant::now();
        if self.step == CAMPUS {
            if self.frame == 2 {
                ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(1440., 900.)));
            }
            self.app.view.offset.x = self.frame.min(WARMUP + FRAMES) as f32 * 3.;
        }
        let measuring = (CAMPUS..=LABELED).contains(&self.step);
        if (COMPOSITE..=LABELED).contains(&self.step) && self.frame < WARMUP + FRAMES {
            // Repaint and edit through the same application actions as the keyboard.
            let zoom = if self.step == COMPOSITE { 0.6 } else { 0.35 };
            let id = self.app.selection.ids()[0];
            match self.frame % 6 {
                0 => {
                    let old = self.app.sheet().shape(id).unwrap().bounds;
                    self.app.move_selection(pt(1, 0));
                    assert_eq!(self.app.sheet().shape(id).unwrap().bounds.x, old.x + 1);
                }
                1 | 3 => self.app.history(false),
                2 => {
                    assert!(self.app.set_text("試験-01".to_owned()));
                    assert_eq!(self.app.sheet().shape(id).unwrap().name, "試験-01");
                }
                4 => self.app.set_zoom(zoom + 0.1, None),
                _ => self.app.set_zoom(zoom, None),
            }
        }
        if self.step == PASTE_RESULT && self.frame == 12 {
            assert!(self.app.dialog.is_none());
            let sheet = self.app.sheet();
            assert_eq!(sheet.cell(pt(1, 3)).unwrap().text, "0012");
            assert_eq!(sheet.cell(pt(5, 4)).unwrap().text, "管理\n東棟");
            assert_eq!(
                sheet.cell(pt(9, 4)).unwrap().style.fill.as_deref(),
                Some("#FEF1B6")
            );
            assert_eq!(sheet.cell(pt(9, 6)).unwrap().text, "=1+1");
            assert_eq!(sheet.merges.len(), 13);
            let path = self.dir.join("Excel-Paste.ncad");
            self.app.ws.save_as(&path, None).unwrap();
            let doc = storage::read(&path).unwrap().0;
            assert_eq!(&doc, self.app.edit().doc());
            export::write(&self.dir.join("Excel-Paste.xlsx"), &doc, 0).unwrap();
            self.app.cell(pt(0, 0), false);
            self.app.notice = None;
        }
        self.app.show(ctx);
        // Hover hints depend on wall time. A fast renderer can otherwise
        // reach the next capture during egui's post-click suppression.
        if self.step == 192 {
            let delay = ctx.style().interaction.tooltip_delay;
            let remaining = ctx.input(|i| match self.frame {
                4 => 0.15 - i.pointer.time_since_last_click(),
                18 => delay + 0.15 - i.pointer.time_since_last_movement(),
                _ => 0.,
            });
            if remaining > 0. {
                ctx.request_repaint_after_secs(remaining);
                return;
            }
        }
        let foreground_action = match (self.step, self.frame) {
            (151, 12) => Some("その他の色"),
            (151, 24) => Some("適用"),
            (168, 4) => Some("論理配線"),
            (170, 4) => Some("2件を登録"),
            (171, 4) => Some("現在のシートのみ"),
            (175, 4) => Some("Sheet1"),
            (176, 4) => Some("暫定経路 2"),
            (178 | 179, 4) => Some("指定なし"),
            (179, 12) => Some("Ethernet"),
            (180, 4) => Some("ケーブル情報"),
            (188 | 193, 4) => Some("製品"),
            (189, 4) => Some("部品集"),
            (190 | 191, 4) => Some("種類で探す"),
            (190, 12) => Some("NIC・HBA・増設カード"),
            (191, 12) => Some("論理 IF・VRF"),
            (192, 4) => Some("L3 スイッチと VLAN"),
            (194, 4) => Some("種類"),
            (194, 12) => Some("運用・開発"),
            (195, 4) => Some("種類で探す"),
            (195, 12) => Some("拠点・設備"),
            (196 | 203, 4) => Some("クラウド"),
            (203, 12) => Some("アイコン集"),
            (197, 4) => Some("アイコン"),
            (197, 12) => Some("ルーター"),
            (198 | 199 | 201 | 204, 4) => Some("アイコン集"),
            (199, 12) => Some("AWS"),
            (200, 4) => Some("Amazon S3"),
            (201, 12) => Some("Microsoft Azure"),
            (204, 12) => Some("Cisco"),
            _ => None,
        };
        if let Some(label) = foreground_action {
            let layers = ctx.memory(|m| m.layer_ids().collect::<Vec<_>>());
            let middle = ctx.content_rect().center().x;
            let at = ctx.graphics(|g| {
                layers
                    .into_iter()
                    .filter(|id| {
                        !matches!(
                            (self.step, self.frame),
                            (190 | 191 | 194 | 195 | 199 | 201 | 204, 12)
                        ) || id.order == eg::Order::Foreground
                    })
                    .filter_map(|id| g.get(id))
                    .flat_map(|layer| layer.all_entries())
                    .find_map(|s| {
                        let eg::Shape::Text(t) = &s.shape else {
                            return None;
                        };
                        let bounds = eg::Rect::from_min_size(t.pos, t.galley.size());
                        (t.galley.text() == label
                            && s.clip_rect.contains_rect(bounds)
                            && (!matches!(self.step, 196 | 197 | 200 | 203)
                                || bounds.center().x > middle)
                            && (!matches!(self.step, 178 | 179) || bounds.center().x > 195.))
                            .then(|| bounds.center())
                    })
            });
            // The device section animates open. On a fast display the label
            // can still be clipped after five frames. Keep checking its bounds.
            if at.is_none() && (self.step, self.frame) == (197, 12) {
                let elapsed = ctx.input(|i| i.pointer.time_since_last_click());
                let duration = ctx.style().animation_time;
                if elapsed < duration {
                    ctx.request_repaint_after_secs(duration - elapsed);
                    return;
                }
            }
            let at =
                at.unwrap_or_else(|| panic!("foreground control must fit the window: {label}"));
            assert!(ctx.content_rect().contains(at));
            if self.frame != 24 {
                self.pointer = Some(at);
            }
        }
        if self.step == 149 && self.frame == 4 {
            let map = self.app.view.map.unwrap();
            self.pointer = Some(map.point(pt(3, 4)) + vec2(9., 9.));
        }
        if matches!(
            self.step,
            96..=103 | 105 | 108 | 109 | 128 | 130 | 131 | 132 | 145 | 151..=153 | 157 | 159 | 162 | 163 | 164 | 173
        ) && self.frame == 4
        {
            let (label, offset) = match self.step {
                96..=98 => ("部品を追加", 0.),
                // At 900px the border button is icon-only, following text and fill colors.
                131 => ("U", 90.),
                151 => ("U", 59.),
                152 | 153 => ("配線ラベル", 0.),
                157 | 159 => ("NW定義", 0.),
                103 | 108 | 109 | 162 | 163 => ("指定なし", 0.),
                164 => ("線を引く", 0.),
                173 => ("速度", 82.),
                132 => (render::FONT, 0.),
                145 => ("14", 25.),
                128 => ("機器情報", 0.),
                130 => ("部品を追加", 0.),
                99 => ("ファイル", 0.),
                100 => ("オプション", 0.),
                101 => ("罫線", 0.),
                102 | 105 => ("凡例を挿入", 0.),
                _ => unreachable!(),
            };

            self.pointer = ctx.graphics(|g| {
                g.get(eg::LayerId::background())?
                    .all_entries()
                    .find_map(|s| {
                        let eg::Shape::Text(t) = &s.shape else {
                            return None;
                        };
                        let at = t.pos + t.galley.size() * 0.5;
                        (t.galley.text() == label
                            && s.clip_rect.contains(at)
                            && (!(108..=111).contains(&self.step) || at.x < 230.)
                            && (self.step != 173 || at.x > 650.)
                            && (self.step != 145 || at.y < 95.))
                            .then(|| at + vec2(offset, 0.))
                    })
            });
            assert!(self.pointer.is_some(), "missing {label}");
        }
        if self.step == 0 && self.frame == 0 {
            eprintln!(
                "NetCAD GUI entry to first UI pass {:.2} ms",
                self.start.elapsed().as_secs_f64() * 1000.
            );
        }
        if measuring && (WARMUP..WARMUP + FRAMES).contains(&self.frame) {
            self.gaps
                .push(tick.duration_since(self.last).as_secs_f64() * 1000.);
            self.work.push(tick.elapsed().as_secs_f64() * 1000.);
        }
        self.last = tick;
        self.frame += 1;
        let goal = if measuring {
            WARMUP + FRAMES
        } else if matches!(self.step, 102 | 105 | 177..=180 | 194..=LAST_SCREEN) {
            122
        } else if self.pointer.is_some() {
            34
        } else {
            18
        };
        if self.frame == goal {
            if (152..=155).contains(&self.step) {
                assert!(self.app.sheet().hide_link_labels);
            }
            if self.step == 157 {
                assert!(
                    matches!(&self.app.dialog, Some(Dialog::Networks(p)) if p.current.category == Category::Physical)
                );
            }
            if matches!(self.step, 159 | 168 | 169) {
                assert!(
                    matches!(&self.app.dialog, Some(Dialog::Networks(t)) if t.current.category == Category::Network)
                );
            }
            if self.step == 170 {
                assert!(matches!(&self.app.dialog, Some(Dialog::Networks(t)) if t.review.len()==2));
                assert!(!self.app.ws.dirty());
            }
            if self.step == 171 {
                assert!(
                    matches!(&self.app.dialog, Some(Dialog::Excel(ids)) if ids == &[self.app.sheet().id])
                );
            }
            if self.step == 173 {
                assert!(
                    matches!(&self.app.dialog, Some(Dialog::Standard(link)) if link.attrs["speed"] == "25GbE")
                );
                assert_eq!(self.app.sheet().links[0].attrs["speed"], "10GbE");
            }
            if self.step == 174 {
                assert!(self.app.view.wire.is_none());
                assert_eq!(self.app.sheet().links.len(), 6);
                assert_eq!(self.app.active_wiring().unwrap().name, "25GbE");
            }
            match self.step {
                175 => {
                    assert_eq!(self.app.index(), 0);
                    assert_eq!(self.app.active, pt(12, 12));
                    assert_eq!(self.app.view.offset, vec2(120., 144.));
                    assert!(!self.app.ws.dirty());
                }
                176 => {
                    assert_eq!(
                        self.app.route_status(),
                        (2, Some("分岐配線　出力 1　1/2".into()))
                    );
                    assert!(!self.app.ws.dirty());
                }
                177..=180 | 187..=LAST_SCREEN => {
                    let expected = match self.step {
                        177 => &["3件 / 2シート", "0件 / 0シート"][..],
                        178 => &["100Mbps", "100GbE", "入力値をそのまま使用"][..],
                        179 => &["Ethernet", "10GbE", "25GbE"][..],
                        180 => &["ケーブル番号", "C-031", "備考"][..],
                        187 => &["構成テンプレート", "部品集", "製品", "冗長ネットワーク"][..],
                        188 => &["製品名で検索", "18 件", "Hyper-V", "6 件"][..],
                        189 => &["Hyper-V ホスト", "Hyper-V・vSphere"][..],
                        190 => &["NIC・HBA・増設カード", "4ポート NIC", "HBA"][..],
                        191 => &["論理 IF・VRF", "VLAN インターフェース", "VRF"][..],
                        192 => &["標準    ·    論理構成図", "8 図形    6 接続"][..],
                        193 => &["製品名で検索", "46 件", "ONTAP", "23 件"][..],
                        194 => &["運用・開発", "監視", "ログ管理", "アラート"][..],
                        195 => &["拠点・設備", "データセンター", "クラウド", "リージョン"][..],
                        196 => &["MPLS", "閉域網"][..],
                        197 => &["VPN GW", "VPN ゲートウェイ"][..],
                        198 => &[
                            "アイコン集を検索",
                            "クラウド",
                            "AWS",
                            "Google Cloud",
                            "Microsoft Azure",
                            "製品別",
                            "Cisco",
                        ][..],
                        199 => &[
                            "AWS",
                            "コンピューティング",
                            "Amazon EC2",
                            "AWS Lambda",
                            "AWS Batch",
                        ][..],
                        200 => &["オブジェクトストレージ", "AWS", "Amazon S3", "Google Cloud"][..],
                        201 => &["Azure", "Azure VNet", "Azure Subnet"][..],
                        202 => &["VMware", "NSX Tier-0", "NSX Tier-1", "NSX Segment"][..],
                        203 => &["ＯＣＩ", "クラウド", "Oracle Cloud (OCI)"][..],
                        204 => &[
                            "Cisco",
                            "Catalyst",
                            "スイッチ",
                            "StackWise",
                            "無線コントローラー",
                        ][..],
                        205 => &[
                            "Catalyst",
                            "StackWise（スタック）",
                            "Nexus",
                            "仮想スイッチ",
                            "Spine-01",
                            "Leaf-02",
                            "NetApp AFF",
                        ][..],
                        206 => &[
                            "NetApp",
                            "製品ファミリー",
                            "AFF",
                            "ASA",
                            "FAS",
                            "StorageGRID",
                        ][..],
                        207 => &["Windows クライアント", "Windows Server"][..],
                        _ => unreachable!(),
                    };
                    let layers = ctx.memory(|m| m.layer_ids().collect::<Vec<_>>());
                    for &label in expected {
                        assert!(ctx.graphics(|g| layers.iter().filter_map(|id|g.get(*id))
                            .flat_map(|layer|layer.all_entries()).any(|s|matches!(&s.shape,eg::Shape::Text(t)
                                if t.galley.text()==label && s.clip_rect.contains(t.pos+t.galley.size()*0.5)))),
                            "screen {} missing {label}",self.step);
                    }
                    if matches!(self.step, 178 | 179) {
                        assert!(self.app.edit().doc().presets.is_empty() && !self.app.ws.dirty());
                    }
                }
                _ => {}
            }
            if matches!(self.step, 162 | 163) {
                assert!(eg::Popup::is_any_open(ctx), "wiring picker");
            }
            if self.step == 103 {
                assert!(eg::Popup::is_any_open(ctx), "definition menu");
            }
            if measuring {
                self.report(ctx);
                self.gaps.clear();
                self.work.clear();
            }
            ctx.send_viewport_cmd(eg::ViewportCommand::Screenshot(eg::UserData::default()));
        }
        if let Some(image) = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                eg::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        }) {
            let size =
                resvg::tiny_skia::IntSize::from_wh(image.width() as u32, image.height() as u32)
                    .unwrap();
            let bytes = image.pixels.iter().flat_map(|c| c.to_array()).collect();
            let buffer = resvg::tiny_skia::Pixmap::from_vec(bytes, size).unwrap();
            buffer
                .save_png(self.dir.join(format!("screen-{}.png", self.step)))
                .unwrap();
            if self.pointer.take().is_some() {
                eg::Popup::close_all(ctx);
            }
            self.step += 1;
            self.frame = 0;
            match self.step {
                1 => {
                    self.app.proceed(Next::Sample);
                    self.app.prefs.mode = Mode::Physical;
                }
                2 => {
                    let id = self.app.sheet().shapes[0].id;
                    self.app.objects(vec![id], None);
                }
                3 => {
                    self.app.sheet_step(1);
                    self.app.view.fit = true;
                    self.app.prefs.mode = Mode::Logical;
                    let id = self.app.sheet().links.last().unwrap().id;
                    self.app.objects(vec![id], None);
                }
                4 => {
                    self.app.sheet_step(1);
                    self.app.view.fit = true;
                    self.app.prefs.mode = Mode::Table;
                    self.app.cell(pt(1, 6), false);
                    self.app.cell(pt(38, 12), true);
                }
                5 => {
                    self.app.sheet_step(-1);
                    self.app.sheet_step(-1);
                    self.app.prefs.mode = Mode::Physical;
                    let id = self.app.sheet().shapes[0].id;
                    self.app.objects(vec![id], None);
                    self.app.view.fit = true;
                    self.app.modal(Dialog::Ports(
                        id,
                        vec![
                            PortRow::default(),
                            PortRow {
                                prefix: "２５GE".into(),
                                start: "１/０/０８".into(),
                                side: Side::Top,
                                ..PortRow::default()
                            },
                        ],
                    ));
                }
                6 => self.app.legend_dialog(None, false),
                7 => self.app.modal(Dialog::Space(Axis::Column, 8, -5)),
                8 => self.app.modal(Dialog::Cable(CableConfig::default())),
                9 => {
                    self.app = App::default();
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(900., 600.)));
                }
                10 => {
                    self.app.proceed(Next::Sample);
                    self.app.prefs.mode = Mode::Physical;
                    self.app.view.fit = true;
                    self.app.objects(vec![self.app.sheet().shapes[0].id], None);
                }
                11 => {
                    let id = self.app.sheet().shapes[0].id;
                    self.app.modal(Dialog::Ports(
                        id,
                        vec![PortRow::default(), PortRow::default()],
                    ));
                }
                12 => {
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(1440., 900.)));
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Logical;
                    self.app.lib.query = "vsphere".into();
                    for (name, at) in [
                        ("ESXi 内部ネットワーク", pt(2, 3)),
                        ("ESXi 内部ネットワーク", pt(34, 3)),
                        ("分散スイッチ vDS", pt(5, 33)),
                        ("共有データストア", pt(40, 33)),
                    ] {
                        let id = self
                            .app
                            .catalog
                            .all
                            .parts
                            .iter()
                            .find(|p| p.name() == name)
                            .unwrap()
                            .id();
                        self.app.place_part(id, at, None);
                    }
                    let ids: Vec<_> = self
                        .app
                        .sheet()
                        .shapes
                        .iter()
                        .filter(|s| s.parent.is_none())
                        .map(|s| s.id)
                        .collect();
                    self.app.objects(vec![ids[1]], None);
                    self.app.set_text("ESXi-02".into());
                    for i in 0..2 {
                        for (j, relation) in [(2, Relation::Network), (3, Relation::Storage)] {
                            let a = self.app.sheet().shape(ids[i]).unwrap();
                            let b = self.app.sheet().shape(ids[j]).unwrap();
                            let start = a.anchor_at(pt(
                                a.bounds.x + 7 + (j - 2) as i32 * 11,
                                a.bounds.bottom(),
                            ));
                            let end = b.anchor_at(pt(b.bounds.x + 3 + i as i32 * 7, b.bounds.y));
                            self.app
                                .connect_as(start, end, PathMode::Orthogonal, relation);
                        }
                    }
                    self.app.objects(vec![ids[0]], None);
                    self.app.view.fit = true;
                }
                13 => {
                    self.app.register_selection();
                }
                14 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Physical;
                    self.app.lib.query = "SAS".into();
                    for (name, at) in [
                        ("ディスクシェルフ", pt(3, 2)),
                        ("ディスクシェルフ", pt(3, 20)),
                    ] {
                        let id = self
                            .app
                            .catalog
                            .all
                            .parts
                            .iter()
                            .find(|p| p.name() == name)
                            .unwrap()
                            .id();
                        self.app.place_part(id, at, None);
                    }
                    self.app.set_text("Shelf 02".into());
                    for i in 1..=2 {
                        let a = &self.app.sheet().shapes[i];
                        let b = &self.app.sheet().shapes[i + 3];
                        self.app.connect(
                            Endpoint::Port {
                                shape: a.id,
                                port: a.ports[2].id,
                            },
                            Endpoint::Port {
                                shape: b.id,
                                port: b.ports[0].id,
                            },
                            PathMode::Orthogonal,
                        );
                        self.app.set_text(if i == 1 {
                            "SAS A".into()
                        } else {
                            "SAS B".into()
                        });
                    }
                    self.app.view.fit = true;
                }
                15 => {
                    self.app.set_zoom(1.5, None);
                    let s = &self.app.sheet().shapes[1];
                    self.app.objects(vec![s.id], Some(s.ports[2].id));
                    self.app.focus_selection();
                }
                16 => {
                    self.app = App::default();
                    self.app.ws = Workspace::from_example("vsphere").unwrap();
                    self.app.prefs.mode = Mode::Logical;
                    self.app.lib.query = "vSphere".into();
                    let id = self.app.sheet().shapes[0].id;
                    self.app.objects(vec![id], None);
                    self.app.view.fit = true;
                }
                17 => self.app.modal(Dialog::Help),
                18 => {
                    self.app.dialog = None;
                    self.app = App::default();
                    self.app.ws = Workspace::from_example("sas").unwrap();
                    self.app.prefs.mode = Mode::Physical;
                    self.app.lib.query = "SAS".into();
                    let id = self.app.sheet().links[0].id;
                    self.app.objects(vec![id], None);
                    self.app.view.fit = true;
                }
                19 => {
                    ctx.set_zoom_factor(1.5);
                    let s = &self.app.sheet().shapes[3];
                    self.app.objects(vec![s.id], Some(s.ports[2].id));
                    self.app.set_zoom(1., None);
                    self.app.focus_selection();
                }
                20 => {
                    ctx.set_zoom_factor(1.);
                    self.app = App::default();
                    self.app.ws = Workspace::from_example("ontap").unwrap();
                    self.app.prefs.mode = Mode::Logical;
                    self.app.lib.query = "ONTAP".into();
                    let id = self.app.sheet().links[0].id;
                    self.app.objects(vec![id], None);
                    self.app.view.fit = true;
                }
                21 => {
                    let id = self.app.sheet().shapes[0].id;
                    self.app.objects(vec![id], None);
                    self.app.register_selection();
                }
                22 => {
                    self.app.show_examples();
                }
                23 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Logical;
                    self.app.lib.query = "Hyper-V 構成".into();
                    let id = self
                        .app
                        .catalog
                        .all
                        .parts
                        .iter()
                        .find(|p| p.name() == "外部（管理共有＋SET）")
                        .unwrap()
                        .id();
                    self.app.place_part(id, pt(2, 2), None);
                    self.app.view.fit = true;
                }
                24 => {
                    ctx.set_zoom_factor(1.5);
                    let lib = parts::Library::decode(include_bytes!(
                        "../../examples/edge-device.ncadlib"
                    ))
                    .unwrap();
                    self.app.modal(Dialog::Library(LibraryAction::Import(lib)));
                }
                25 => {
                    ctx.set_zoom_factor(1.);
                    self.app = App::default();
                    self.app.ws = Workspace::from_example("network").unwrap();
                    self.app.prefs.mode = Mode::Table;
                    self.app.lib.home.diagram = Some(parts::DiagramUse::Physical);
                    self.app.view.fit = true;
                    let id = self.app.sheet().shapes[0].id;
                    self.app.objects(vec![id], None);
                }
                26 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Table;
                    self.app.lib.home.diagram = Some(parts::DiagramUse::Physical);
                    let id = self
                        .app
                        .catalog
                        .generic()
                        .iter()
                        .find(|p| p.name() == "SAN 二重化")
                        .unwrap()
                        .id();
                    self.app.place_part(id, pt(3, 3), None);
                    let hba = self
                        .app
                        .sheet()
                        .shapes
                        .iter()
                        .find(|s| s.name == "HBA-A")
                        .unwrap()
                        .id;
                    self.app.objects(vec![hba], None);
                    self.app.view.fit = true;
                }
                27 => {
                    self.app.switch_mode(ctx, Mode::Table);
                    self.app.lib.home.diagram = None;
                    self.app.lib.home.templates.product = ProductFilter::Product("NetApp ONTAP");
                    ctx.set_zoom_factor(1.5);
                }
                28 => {
                    ctx.set_zoom_factor(1.);
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Table;
                    self.app.lib.home.diagram = Some(parts::DiagramUse::Logical);
                    let id = self
                        .app
                        .catalog
                        .generic()
                        .iter()
                        .find(|p| p.name() == "拠点間 VPN")
                        .unwrap()
                        .id();
                    self.app.place_part(id, pt(3, 3), None);
                    let link = self.app.sheet().links.last().unwrap().id;
                    self.app.objects(vec![link], None);
                    self.app.view.fit = true;
                }
                29 => self.mixed_labels(1.),
                30 => self.mixed_labels(1.5),
                31 => self.app.begin_text(None),
                32 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Physical;
                    self.app.ws = Workspace::from_example("sas").unwrap();
                    self.app.view.fit = true;
                    self.app.objects(vec![self.app.sheet().links[0].id], None);
                    let id = self
                        .app
                        .edit()
                        .doc()
                        .presets
                        .iter()
                        .find(|p| p.name == "10GbE")
                        .unwrap()
                        .id;
                    self.app.start_connection(id);
                }
                33..=44 => {
                    let index = (self.step - 33) % 4;
                    let narrow = self.step >= 37;
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(if narrow {
                        vec2(900., 600.)
                    } else {
                        vec2(1440., 900.)
                    }));
                    self.app = App::default();
                    self.app.prefs.mode =
                        [Mode::Rough, Mode::Physical, Mode::Logical, Mode::Table][index];
                    if self.step < 41 {
                        if index == 3 {
                            self.app.proceed(Next::Sample);
                            self.app.sheet_step(1);
                            self.app.sheet_step(1);
                            self.app.cell(pt(2, 5), false);
                        } else {
                            self.app.ws =
                                Workspace::from_example(["architecture", "sas", "vsphere"][index])
                                    .unwrap();
                            if index == 1 {
                                self.app.objects(vec![self.app.sheet().links[0].id], None);
                            }
                        }
                        self.app.view.fit = true;
                    }
                }
                45 => {
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(1440., 900.)));
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Physical;
                    let (id, _, _) = rack::rack(&mut self.app.ws.editor);
                    self.app.objects(vec![id], None);
                    self.app.view.fit = false;
                    self.app.prefs.zoom = 1.;
                }
                46 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Logical;
                    self.app.lib.query = "ESXi".into();
                    let key = |name: &str| {
                        self.app
                            .catalog
                            .all
                            .parts
                            .iter()
                            .find(|p| p.name() == name)
                            .unwrap()
                            .id()
                    };
                    let (host, vm) = (key("ESXi 内部ネットワーク"), key("VM と仮想 NIC"));
                    self.app.place_part(host, pt(1, 1), None);
                    let owner = self.app.single();
                    let target = self
                        .app
                        .sheet()
                        .shapes
                        .iter()
                        .find(|s| s.name == "PG-業務")
                        .unwrap()
                        .id;
                    self.app
                        .place_with_target(vm, Point::default(), owner, Some(target));
                    self.app.view.fit = true;
                }
                47 => {
                    self.app = App::default();
                    self.app.proceed(Next::Sample);
                    self.app.sheet_step(1);
                    self.app.prefs.mode = Mode::Logical;
                    let wire = self.app.sheet().links.last().unwrap();
                    let id = wire.id;
                    self.app.objects(vec![id], None);
                    self.app.view.fit = true;
                }
                48 => {
                    let l = self.app.sheet().links.last().unwrap();
                    self.app.modal(Dialog::Trunk(l.id, vec![l.trunk[0]], true));
                }
                49 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Physical;
                    for x in [5, 27, 16] {
                        self.app.connect(
                            Endpoint::free(x, 3),
                            Endpoint::free(x, 19),
                            PathMode::Orthogonal,
                        );
                    }
                    let ids = self.app.sheet().links[..2].iter().map(|l| l.id).collect();
                    self.app.objects(ids, None);
                    self.app.bundle(Kind::Lag);
                }
                50 => {
                    self.app.dialog = None;
                    let members = self.app.sheet().links[..2].iter().map(|l| l.id).collect();
                    let shape = Shape::automatic_bundle(Kind::Lag, "LAG 1", members);
                    let id = shape.id;
                    assert!(self.app.exec(Command::AddShape { shape }));
                    self.app.objects(vec![id], None);
                }
                51..=54 => {
                    let (key, selected) = [
                        ("vsphere", "プロキシスイッチ"),
                        ("ontap", "lif01"),
                        ("storage", "Share-01"),
                        ("san", "LUN 01"),
                    ][self.step - 51];
                    self.app = App::default();
                    self.app.ws = Workspace::from_example(key).unwrap();
                    self.app.prefs.mode = Mode::Logical;
                    let id = self
                        .app
                        .sheet()
                        .shapes
                        .iter()
                        .find(|s| s.name == selected)
                        .unwrap()
                        .id;
                    self.app.objects(vec![id], None);
                    self.app.view.fit = true;
                }
                55 | 56 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Rough;
                    let icons: Vec<_> = self
                        .app
                        .catalog
                        .generic()
                        .iter()
                        .filter(|p| p.drawing.shapes[0].kind == Kind::Icon)
                        .map(|p| {
                            (
                                p.name().to_owned(),
                                p.drawing.shapes[0].icon.clone(),
                                p.drawing.shapes[0].style.clone(),
                            )
                        })
                        .collect();
                    for (i, (name, key, mut style)) in icons.into_iter().enumerate() {
                        if self.step == 56 {
                            style.stroke = Some("#151515".into());
                        }
                        let mut s = Shape::new(
                            Kind::Icon,
                            name,
                            rect(1 + (i % 6) as i32 * 9, 1 + (i / 6) as i32 * 7, 8, 5),
                        );
                        s.icon = key;
                        s.style = style;
                        assert!(self.app.exec(Command::AddShape { shape: s }));
                    }
                    self.app.cell(pt(0, 0), false);
                    self.app.prefs.grid = false;
                    self.app.view.fit = true;
                }
                57..=60 => {
                    let key = ["architecture", "wiring", "routing", "trunk"][self.step - 57];
                    self.app = App::default();
                    self.app.ws = Workspace::from_example(key).unwrap();
                    self.app.prefs.mode = sample::example_info(key).unwrap().usage.into();
                    let sheet = self.app.sheet();
                    let id = match self.step {
                        57 => sheet.links[0].id,
                        58 => sheet.links[1].id,
                        59 => {
                            sheet
                                .shapes
                                .iter()
                                .find(|s| s.name == "PG-業務")
                                .unwrap()
                                .id
                        }
                        _ => {
                            sheet
                                .shapes
                                .iter()
                                .find(|s| s.kind == Kind::Lag)
                                .unwrap()
                                .id
                        }
                    };
                    self.app.objects(vec![id], None);
                    self.app.view.fit = true;
                }
                61 | 62 => {
                    self.app = App::default();
                    self.app.prefs.mode = if self.step == 61 {
                        Mode::Rough
                    } else {
                        Mode::Logical
                    };
                    self.app.show_examples();
                }
                63..=66 => {
                    self.app = App::default();
                    self.app.prefs.mode =
                        [Mode::Rough, Mode::Physical, Mode::Logical, Mode::Table][self.step - 63];
                }
                67 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Physical;
                    let (id, start, _) = rack::rack(&mut self.app.ws.editor);
                    self.app.objects(vec![id], None);
                    let definition = self
                        .app
                        .edit()
                        .doc()
                        .presets
                        .iter()
                        .find(|p| p.name == "10GbE")
                        .unwrap()
                        .id;
                    self.app.start_connection(definition);
                    self.app.view.wire = Some(start);
                }
                68 => {
                    self.app.cancel();
                    self.app.search_panel(false);
                    self.app.lib.find = "ESXi-02".into();
                }
                69 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Logical;
                    let p = Preset {
                        id: Id::new_v4(),
                        name: "業務 LAN".into(),
                        category: Category::Network,
                        attrs: [
                            ("vlan".into(), "20".into()),
                            ("subnet".into(), "192.0.2.0/24".into()),
                        ]
                        .into(),
                        style: Style {
                            dashed: Some(true),
                            stroke: Some("#2161A3".into()),
                            ..Default::default()
                        },
                        ..Default::default()
                    };
                    self.app.show_definitions(p, false);
                }
                70 => {
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(900., 600.)));
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Logical;
                    self.app.show_examples();
                }
                71 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Logical;
                    self.app.ws = Workspace::from_example("routing").unwrap();
                    self.app.ws.path = Some(
                        self.dir
                            .join("東京事業所　仮想化ホストと管理系ネットワーク.ncad"),
                    );
                    assert!(self.app.ws.read_only());
                    self.app.view.fit = true;
                    self.app
                        .warn("保存できません。別の名前で保存してください。");
                }
                72 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Physical;
                    self.app.lib.query = "存在しない部品".into();
                    self.app.new_definition(ctx, Category::Physical);
                }
                73 => {
                    self.app.dialog = None;
                    self.app.focus = Focus::Left;
                    self.app.focus_next = true;
                }
                74 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Physical;
                    self.app.ws = Workspace::from_example("trunk").unwrap();
                    let ids = self.app.sheet().links.iter().map(|l| l.id).collect();
                    self.app.objects(ids, None);
                    self.app.view.fit = true;
                }
                75 => {
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(1440., 900.)));
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Logical;
                    self.app.ws = Workspace::from_example("hyperv").unwrap();
                    self.app.lib.query = "Hyper-V 構成".into();
                    self.app.objects(vec![self.app.sheet().shapes[0].id], None);
                    self.app.view.fit = true;
                }
                76 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Logical;
                    self.app.ws = Workspace::from_example("ontap").unwrap();
                    self.app.lib.query = "LIF".into();
                    let lif = self
                        .app
                        .sheet()
                        .shapes
                        .iter()
                        .find(|s| s.name == "lif01")
                        .unwrap()
                        .id;
                    self.app.objects(vec![lif], None);
                    self.app.view.fit = true;
                }
                77 => self.management_networks(),
                78 => self.app.legend_dialog(None, false),
                79 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Logical;
                    let id = self
                        .app
                        .catalog
                        .all
                        .parts
                        .iter()
                        .find(|p| p.name() == "ESXi 内部ネットワーク")
                        .unwrap()
                        .id();
                    self.app.place_part(id, pt(2, 2), None);
                    let mut shape = self
                        .app
                        .sheet()
                        .shapes
                        .iter()
                        .find(|s| s.container && s.parent.is_none())
                        .unwrap()
                        .clone();
                    let id = shape.id;
                    shape.heading_bottom = true;
                    assert!(self.app.exec(Command::UpdateShape { shape }));
                    self.app.objects(vec![id], None);
                    self.app.switch_mode(ctx, Mode::Table);
                    self.app.lib.home.diagram = None;
                    self.app.lib.home.templates.product = ProductFilter::Product("VMware vSphere");
                    self.app.view.fit = true;
                }
                80 | 81 => {
                    if self.step == 81 {
                        ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(900., 600.)));
                    }
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Physical;
                    eg::Popup::open_id(ctx, eg::Id::new("shape-gallery"));
                }
                82 => {
                    eg::Popup::close_all(ctx);
                    self.management_networks();
                }
                83 => {
                    self.app.legend_dialog(None, false);
                }
                84 => {
                    self.app = App::default();
                    self.app.proceed(Next::Sample);
                    self.app.prefs.mode = Mode::Physical;
                    let id = self.app.sheet().links[0].id;
                    self.app.objects(vec![id], None);
                    self.app.search_panel(false);
                    self.app.lib.filter = ObjectFilter::Links;
                }
                85 => {
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(1440., 900.)));
                    self.app.view.fit = true;
                }
                86 => {
                    self.app.lib.filter = ObjectFilter::Devices;
                    let id = self
                        .app
                        .sheet()
                        .shapes
                        .iter()
                        .find(|s| !s.ports.is_empty())
                        .unwrap()
                        .id;
                    self.app.objects(vec![id], None);
                }
                87 => {
                    let id = self.app.single().unwrap();
                    let port = self.app.sheet().shape(id).unwrap().ports[0].id;
                    self.app.objects(vec![id], Some(port));
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(900., 600.)));
                }
                88 => {
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(1440., 900.)));
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Rough;
                    let icons: Vec<_> = self
                        .app
                        .catalog
                        .generic()
                        .iter()
                        .filter(|p| p.drawing.shapes[0].kind == Kind::Icon && !p.is_template())
                        .map(parts::Part::id)
                        .collect();
                    for (i, id) in icons.into_iter().enumerate() {
                        self.app.place_part(
                            id,
                            pt(2 + (i % 6) as i32 * 8, 2 + (i / 6) as i32 * 6),
                            None,
                        );
                    }
                    self.app.cell(pt(0, 0), false);
                    self.app.view.fit = true;
                }
                89 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Physical;
                    let mut host = Shape::new(Kind::Device, "SV-01", rect(4, 4, 16, 11));
                    host.container = true;
                    host.heading_bottom = true;
                    host.icon = "server".into();
                    host.part = self
                        .app
                        .catalog
                        .generic()
                        .iter()
                        .find(|p| p.aliases[0] == "server")
                        .map(parts::Part::id);
                    let id = host.id;
                    assert!(self.app.exec(Command::AddShape { shape: host }));
                    for key in ["nic", "nic", "hba"] {
                        let card = self
                            .app
                            .catalog
                            .generic()
                            .iter()
                            .find(|p| p.aliases[0] == key)
                            .unwrap()
                            .id();
                        self.app.place_part(card, Point::default(), Some(id));
                    }
                    self.app.objects(vec![id], None);
                    self.app.view.fit = true;
                }
                90 => {
                    let nic = self
                        .app
                        .sheet()
                        .shapes
                        .iter()
                        .find(|s| s.name == "NIC 2")
                        .unwrap();
                    self.app.objects(vec![nic.id], Some(nic.ports[0].id));
                    self.app.search_panel(false);
                    self.app.lib.filter = ObjectFilter::Devices;
                }
                91 => {
                    self.app.lib.find = "NIC 2 p1".into();
                }
                92 => {
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(1440., 900.)));
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Table;
                    self.app.lib.home.diagram = Some(parts::DiagramUse::Logical);
                    let id = self
                        .app
                        .catalog
                        .generic()
                        .iter()
                        .find(|p| p.matches("l3_segments"))
                        .unwrap()
                        .id();
                    self.app.place_part(id, pt(2, 2), None);
                    self.app.view.fit = true;
                    let id = self
                        .app
                        .sheet()
                        .shapes
                        .iter()
                        .find(|s| s.kind == Kind::Segment)
                        .unwrap()
                        .id;
                    self.app.objects(vec![id], None);
                }
                93 => {
                    self.app.lib.parts = Parts::All;
                    let id = self.app.sheet().links[0].id;
                    self.app.objects(vec![id], None);
                }
                94 => {
                    self.app.cell(pt(0, 0), false);
                    self.app.use_tool(Tool::Draw(Kind::Segment));
                    self.app.lib.style = self.app.sheet().links[1].preset;
                }
                95 => {
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(900., 600.)));
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Logical;
                    let mut preset = dialogs::network_table::blank(Category::Network);
                    preset.name = "ストレージ系".into();
                    preset.style.stroke = Some("#9333EA".into());
                    preset.attrs.insert("vlan".into(), "4094".into());
                    let id = preset.id;
                    assert!(self.app.exec(Command::AddPreset { preset }));
                    self.app.start_connection(id);
                }
                96..=98 => {
                    self.app = App::default();
                    self.app.prefs.mode = if self.step == 98 {
                        Mode::Logical
                    } else {
                        Mode::Physical
                    };
                    if self.step == 97 {
                        self.app.place(Tool::Draw(Kind::Device), pt(1, 2), None);
                    } else {
                        let name = if self.step == 96 {
                            "サーバー"
                        } else {
                            "ESXi ホスト"
                        };
                        let id = self
                            .app
                            .catalog
                            .all
                            .parts
                            .iter()
                            .find(|p| p.name() == name)
                            .unwrap()
                            .id();
                        self.app.place_part(id, pt(1, 2), None);
                    }
                }
                99 | 100 | 102 => {
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(1440., 900.)));
                    self.management_networks();
                    self.app.cancel();
                    self.app.cell(pt(0, 0), false);
                }
                101 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Table;
                    self.app.proceed(Next::Sample);
                    self.app.sheet_step(1);
                    self.app.sheet_step(1);
                    self.app.cell(pt(3, 6), false);
                    self.app.cell(pt(12, 8), true);
                    self.app.view.fit = true;
                }
                103 | 104 => {
                    let width = if self.step == 103 {
                        vec2(900., 600.)
                    } else {
                        vec2(1440., 900.)
                    };
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(width));
                    self.management_networks();
                    self.app.cancel();
                    self.app.cell(pt(0, 0), false);
                }
                105 => {
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(900., 600.)));
                    self.app = App::default();
                }
                106 | 107 => {
                    self.pointer = None;
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(if self.step == 106 {
                        vec2(1440., 900.)
                    } else {
                        vec2(900., 600.)
                    }));
                    self.management_networks();
                    self.app.use_tool(Tool::Select);
                    let id = self.app.sheet().links[2].id;
                    self.app.objects(vec![id], None);
                    self.app.format(Style {
                        start_marker: Some(LineMarker {
                            kind: MarkerKind::Circle,
                            size: MarkerSize::Medium,
                        }),
                        end_marker: Some(LineMarker {
                            kind: MarkerKind::Arrow,
                            size: MarkerSize::Large,
                        }),
                        ..Style::default()
                    });
                    self.app.open_inspector();
                    self.app.show_format = self.step == 107;
                }
                108..=113 => {
                    self.pointer = None;
                    let small = matches!(self.step, 109 | 112);
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(if small {
                        vec2(900., 600.)
                    } else {
                        vec2(1440., 900.)
                    }));
                    self.management_networks();
                    if self.step < 110 {
                        self.app.cancel();
                        self.app.cell(pt(0, 0), false);
                    }
                    if (110..=112).contains(&self.step) {
                        self.app.new_definition(ctx, self.app.definition_category());
                    }
                    if self.step == 111
                        && let Some(Dialog::Networks(wizard)) = &mut self.app.dialog
                    {
                        wizard.current.active = wizard.current.saved[0].draft.id;
                    }
                    if self.step == 113 {
                        self.app.use_tool(Tool::Select);
                        let mut l = self.app.sheet().links[2].clone();
                        let id = l.id;
                        l.relation = Relation::Physical;
                        l.attrs.insert("speed".into(), "25GbE".into());
                        l.attrs.insert("medium".into(), "DAC".into());
                        l.attrs.insert("standard".into(), "25GBASE-CR".into());
                        assert!(self.app.exec(Command::UpdateLink { link: l }));
                        self.app.objects(vec![id], None);
                        self.app.open_inspector();
                    }
                }
                114..=127 | 134 | 135 => {
                    self.pointer = None;
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(if self.step == 118 {
                        vec2(900., 600.)
                    } else {
                        vec2(1440., 900.)
                    }));
                    self.trunk_example(ctx);
                }
                128..=130 => {
                    self.app = App::default();
                    self.app.prefs.mode = if self.step == 129 {
                        Mode::Logical
                    } else {
                        Mode::Physical
                    };
                    let name = if self.step == 129 {
                        "LUN"
                    } else {
                        "スイッチ"
                    };
                    let id = self
                        .app
                        .catalog
                        .generic()
                        .iter()
                        .find(|p| p.name() == name)
                        .unwrap()
                        .id();
                    self.app.place_part(id, pt(1, 2), None);
                    if self.step == 130 {
                        ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(900., 600.)));
                    }
                }
                131..=133 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Table;
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(if self.step == 131 {
                        vec2(900., 600.)
                    } else {
                        vec2(1440., 900.)
                    }));
                    if self.step == 133 {
                        let link = Link::new(Endpoint::free(3, 5), Endpoint::free(15, 5));
                        let id = link.id;
                        assert!(self.app.exec(Command::AddLink { link }));
                        self.app.objects(vec![id], None);
                    } else {
                        self.app.cell(pt(1, 1), false);
                        self.app.cell(pt(5, 4), true);
                    }
                }
                136..=140 => {
                    self.pointer = None;
                    let small = self.step == 139 || self.step == 140;
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(if small {
                        vec2(900., 600.)
                    } else {
                        vec2(1440., 900.)
                    }));
                    if self.step == 136 {
                        self.app = App::default();
                        self.app.switch_mode(ctx, Mode::Table);
                        self.app.lib.home.diagram = Some(parts::DiagramUse::Physical);
                        let part = self
                            .app
                            .catalog
                            .generic()
                            .iter()
                            .find(|p| p.name() == "冗長ネットワーク")
                            .unwrap()
                            .id();
                        self.app.place_part(part, pt(3, 3), None);
                        self.app.view.fit = true;
                    } else {
                        self.management_networks();
                    }
                    if self.step == 137 || self.step == 140 {
                        self.app.use_tool(Tool::Link(PathMode::Orthogonal));
                        self.app.lib.style = self.app.sheet().links[0].preset;
                    } else if matches!(self.step, 138 | 139) {
                        self.app.new_definition(ctx, Category::Network);
                        let Some(Dialog::Networks(rows)) = &mut self.app.dialog else {
                            unreachable!()
                        };
                        let table = &mut rows.current;
                        let rows = &mut table.additions;
                        rows.clear();
                        for (name, number, color, width, dashed) in [
                            ("業務", 110, "#2563EB", 2, false),
                            ("バックアップ", 120, "#7741BD", 2, true),
                            ("ストレージ", 130, "#087D86", 4, false),
                        ] {
                            let mut row = dialogs::network_table::blank(Category::Network);
                            row.name = name.into();
                            row.attrs.insert("vlan".into(), number.to_string());
                            row.attrs
                                .insert("subnet".into(), format!("10.10.{number}.0/24"));
                            row.style = render::stroke(color, width);
                            row.style.dashed = Some(dashed);
                            rows.push(row);
                        }
                        table.active = rows[0].id;
                    }
                }
                141..=148 => {
                    let small = matches!(self.step, 142 | 144..=148);
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(if small {
                        vec2(900., 600.)
                    } else {
                        vec2(1440., 900.)
                    }));
                    if matches!(self.step, 141 | 142 | 145..=147) {
                        self.app = App::default();
                        self.app.prefs.mode = Mode::Table;
                        self.app.cell(pt(1, 1), false);
                        self.app.set_text("管理ネットワーク".into());
                        self.app.cell(pt(6, 1), true);
                        self.app.format(Style {
                            bold: Some(true),
                            fill: Some("#D5F3F0".into()),
                            ..Default::default()
                        });
                        self.app.copy(&Context::default(), false);
                        if self.step != 146 {
                            self.app.notice = None;
                            self.app.cell(pt(1, 4), false);
                        }
                        if self.step == 147 {
                            self.app.choose_paste(ctx, Some("SW-01\tVLAN 10".into()));
                        } else if self.step < 143 {
                            let source = self.app.clip.as_ref().unwrap().text.clone();
                            let input = self.app.paste_input(source);
                            self.app
                                .modal(Dialog::Paste(PasteKind::Formats, Some(input)));
                        }
                    } else if self.step == 148 {
                        self.app = App::default();
                        self.app.prefs.mode = Mode::Physical;
                        self.app.new_definition(ctx, self.app.definition_category());
                    } else {
                        self.management_networks();
                        self.app.cancel();
                        self.app.cell(pt(0, 0), false);
                        self.app.new_definition(ctx, self.app.definition_category());
                    }
                }
                149 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Table;
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(900., 600.)));
                }
                150 | 151 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Table;
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(900., 600.)));
                    if self.step == 150 {
                        self.app.cell(pt(1, 1), false);
                        self.app.set_text("管理IP".into());
                        let shape = Shape::new(Kind::Device, "SV-01", rect(7, 6, 8, 3));
                        let id = shape.id;
                        assert!(self.app.exec(Command::AddShape { shape }));
                        self.app.objects(vec![id], None);
                        self.app.choose_paste(ctx, Some("VLAN 100".into()));
                    }
                }
                152 => {
                    self.app = App::default();
                    self.app.proceed(Next::Sample);
                    self.app.prefs.mode = Mode::Physical;
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(1440., 900.)));
                }
                153 => self.management_networks(),
                154 => {
                    let id = self.app.sheet().links[0].id;
                    self.app.selection_tool(true);
                    self.app.objects(vec![id], None);
                    self.app.view.fit = true;
                }
                155 => {
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(900., 600.)));
                    self.app.view.fit = true;
                }
                156 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Physical;
                    for x in [3, 8] {
                        let mut link = Link::new(
                            Endpoint::Free { at: pt(x, 2) },
                            Endpoint::Free { at: pt(x, 13) },
                        );
                        link.attrs = [
                            ("speed".into(), "50GbE".into()),
                            ("medium".into(), "DAC".into()),
                        ]
                        .into();
                        assert!(self.app.exec(Command::AddLink { link }));
                    }
                    self.app.view.fit = false;
                }
                158 => {
                    self.management_networks();
                    self.app.cancel();
                    self.app.cell(pt(0, 0), false);
                    self.app.view.fit = true;
                }
                160 => {
                    let Some(Dialog::Networks(t)) = &mut self.app.dialog else {
                        unreachable!()
                    };
                    let t = &mut t.current;
                    let group = &mut t.saved[0];
                    t.active = group.draft.id;
                    group.draft.attrs.insert("vlan".into(), "110".into());
                    let row = &mut t.additions[0];
                    row.name = "監視".into();
                    row.attrs.insert("vlan".into(), "300".into());
                    row.attrs.insert("subnet".into(), "192.0.2.0/24".into());
                }
                161 => {
                    let Some(Dialog::Networks(t)) = self.app.dialog.take() else {
                        unreachable!()
                    };
                    self.app.save_table(t);
                    assert!(
                        matches!(&self.app.dialog,Some(Dialog::Networks(t)) if t.review.len()==2)
                    );
                    assert_eq!(
                        self.app
                            .edit()
                            .doc()
                            .preset(self.app.sheet().links[0].preset.unwrap())
                            .unwrap()
                            .attrs["vlan"],
                        "100"
                    );
                }
                162..=168 => {
                    self.pointer = None;
                    let size = if self.step < 167 {
                        vec2(900., 600.)
                    } else {
                        vec2(1440., 900.)
                    };
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(size));
                    if self.step == 163 {
                        self.management_networks();
                        self.app.cancel();
                        self.app.cell(pt(0, 0), false);
                    } else {
                        self.app = App::default();
                        self.app.prefs.mode = Mode::Physical;
                    }
                    match self.step {
                        165 => {
                            self.app.ws.editor =
                                Editor::from_document(sample::example_document()).unwrap();
                            let p = self
                                .app
                                .edit()
                                .doc()
                                .presets
                                .iter()
                                .find(|p| p.name == "25GbE")
                                .unwrap()
                                .id;
                            self.app.start_connection(p);
                        }
                        166 | 167 => {
                            self.app.prefs.mode = Mode::Logical;
                            self.app.new_definition(ctx, Category::Network);
                        }
                        168 => {
                            self.app.new_definition(ctx, Category::Physical);
                            let Some(Dialog::Networks(wizard)) = &mut self.app.dialog else {
                                unreachable!()
                            };
                            wizard.current.additions[0].attrs = [
                                ("speed".into(), "50GbE".into()),
                                ("medium".into(), "DAC".into()),
                            ]
                            .into();
                            // Switch via the actual tab above, retaining this draft.
                        }
                        _ => {}
                    }
                }
                169 => {
                    let Some(Dialog::Networks(t)) = &mut self.app.dialog else {
                        unreachable!()
                    };
                    let row = &mut t.current.additions[0];
                    row.name = "管理".into();
                    row.attrs.insert("vlan".into(), "100".into());
                    row.attrs.insert("subnet".into(), "192.0.2.0/24".into());
                    row.style.stroke = Some("#16803D".into());
                }
                171 => {
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(900., 600.)));
                    self.app = App::default();
                    self.app.ws = Workspace::example().unwrap();
                    self.app.sheet_step(1);
                    self.app.export(ctx, "xlsx");
                }
                172..=174 => {
                    self.app = App::default();
                    self.app.ws = Workspace::from_example("network").unwrap();
                    self.app.prefs.mode = Mode::Physical;
                    self.app.view.fit = true;
                    if self.step == 172 {
                        let core = self
                            .app
                            .sheet()
                            .shapes
                            .iter()
                            .find(|s| s.name == "Core-B")
                            .unwrap();
                        let id = core.id;
                        let mut ports = core.ports.clone();
                        let row = ports.remove(6).row;
                        assert!(self.app.exec(Command::SetPorts {
                            shape: id,
                            ports,
                            confirm: false
                        }));
                        let mut spec =
                            PortRow::from_shape(self.app.sheet().shape(id).unwrap(), row);
                        spec.count = "8".into();
                        self.app.modal(Dialog::EditRow(id, row, spec, false));
                    } else if self.step == 173 {
                        self.app.objects(vec![self.app.sheet().links[0].id], None);
                    } else {
                        let preset = self
                            .app
                            .edit()
                            .doc()
                            .presets
                            .iter()
                            .find(|p| p.name == "25GbE")
                            .unwrap()
                            .id;
                        self.app.start_connection(preset);
                        self.app.connect(
                            Endpoint::free(13, 16),
                            Endpoint::free(29, 16),
                            PathMode::Orthogonal,
                        );
                        self.app.view.wire = Some(Endpoint::free(13, 20));
                    }
                }
                175 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Physical;
                    self.app.cell(pt(12, 12), false);
                    self.app.view.offset = vec2(120., 144.);
                    self.app.add_sheet();
                    self.app.ws.editor.mark_saved();
                }
                176 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Physical;
                    let mut cable = Breakout::new(pt(126, 97), Side::Bottom, 2, "", "").unwrap();
                    cable.attrs.clear();
                    let shape = Shape::new(Kind::Device, "集約スイッチ", rect(123, 101, 6, 4));
                    assert!(self.app.batch(vec![
                        Command::AddShape { shape },
                        Command::AddBreakout { cable }
                    ]));
                    self.app.ws.editor.mark_saved();
                }
                177 => {
                    self.management_networks();
                    let id = self.app.sheet().links[0].preset.unwrap();
                    self.app.cancel();
                    self.app.add_sheet();
                    self.app.start_connection(id);
                    self.app.connect(
                        Endpoint::free(3, 5),
                        Endpoint::free(12, 5),
                        PathMode::Orthogonal,
                    );
                    self.app.cancel();
                    let mut preset = dialogs::network_table::blank(Category::Network);
                    preset.name = "予備".into();
                    assert!(self.app.exec(Command::AddPreset { preset }));
                    self.app.sheet_step(-1);
                    self.app.edit_definition(Category::Network, id);
                }
                178 | 179 => {
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(if self.step == 178 {
                        vec2(900., 600.)
                    } else {
                        vec2(1440., 900.)
                    }));
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Physical;
                    self.app.new_definition(ctx, Category::Physical);
                }
                180 => {
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Physical;
                    let mut preset = dialogs::network_table::blank(Category::Physical);
                    preset.attrs = [
                        ("speed".into(), "10GbE".into()),
                        ("medium".into(), "MMF".into()),
                    ]
                    .into();
                    preset.name = library::physical_name(&preset);
                    let mut link = Link::new(Endpoint::free(3, 10), Endpoint::free(23, 10));
                    link.preset = Some(preset.id);
                    link.attrs.insert("cable_number".into(), "C-031".into());
                    link.attrs.insert("notes".into(), "東棟の幹線".into());
                    let id = link.id;
                    assert!(self.app.batch(vec![
                        Command::AddPreset { preset },
                        Command::AddLink { link }
                    ]));
                    self.app.objects(vec![id], None);
                }
                PASTE_PREVIEW => {
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(900., 600.)));
                    self.app = App::default();
                    self.app.prefs.mode = Mode::Table;
                    self.app.prefs.zoom = 1.6;
                    self.app.prefs.left = false;
                    self.app.cell(pt(1, 1), false);
                    let (text, html) = excel::clipboard();
                    self.app.clipboard = clipboard::Clipboard::sample_table(text.clone(), html);
                    let before = self.app.edit().snapshot();
                    self.app.paste(text, PasteKind::All);
                    assert_eq!(self.app.selection.range(), Some(rect(1, 1, 12, 6)));
                    assert!(self.app.sheet().merges.is_empty());
                    assert_eq!(self.app.sheet().cell(pt(5, 4)).unwrap().text, "管理\n東棟");
                    assert_eq!(
                        self.app.sheet().cell(pt(1, 1)).unwrap().style,
                        Style::default()
                    );
                    self.app.history(false);
                    assert_eq!(self.app.edit().snapshot(), before);
                    self.app.cell(pt(1, 1), false);
                    self.app.choose_paste(&Context::default(), None);
                    assert!(
                        matches!(&self.app.dialog,Some(Dialog::Paste(_,Some(input))) if matches!(input.table,Ok(Some(_))))
                    );
                }
                COMPOSITE => {
                    self.app = App::default();
                    self.app.ws.editor =
                        Editor::from_document(sample::infrastructure().unwrap()).unwrap();
                    assert_eq!(self.app.edit().doc().sheets.len(), sample::EXAMPLES.len());
                    self.app.sheet_step(1);
                    self.app.prefs.mode = Mode::Logical;
                    self.app.lib.query = "vSphere".into();
                    let id = self.app.sheet().shapes[0].id;
                    self.app.objects(vec![id], None);
                    self.app.view.fit = false;
                    self.app.prefs.zoom = 0.6;
                }
                CAMPUS_EDIT | LABELED => {
                    self.campus(self.step == LABELED);
                    let id = self.app.sheet().shapes[45].id;
                    self.app.objects(vec![id], None);
                }
                CAMPUS => {
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(vec2(1440., 900.)));
                    ctx.set_zoom_factor(1.);
                    self.campus(false);
                }
                187..=193 => {
                    self.app = App::default();
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(if self.step == 193 {
                        vec2(900., 600.)
                    } else {
                        vec2(1440., 900.)
                    }));
                    self.app.prefs.mode = match self.step {
                        190 => Mode::Physical,
                        191 => Mode::Logical,
                        _ => Mode::Table,
                    };
                    if matches!(self.step, 188 | 192) {
                        self.app.lib.home.diagram = Some(parts::DiagramUse::Logical);
                    }
                    if self.step == 193 {
                        self.app.lib.home.section = HomeSection::Components;
                    }
                }
                194..=LAST_SCREEN => {
                    self.app = App::default();
                    ctx.send_viewport_cmd(eg::ViewportCommand::InnerSize(
                        if matches!(self.step, 194 | 196 | 198 | 201 | 203 | 204) {
                            vec2(900., 600.)
                        } else {
                            vec2(1440., 900.)
                        },
                    ));
                    self.app.prefs.mode = Mode::Rough;
                    match self.step {
                        202 => self.app.lib.query = "NSX".to_owned(),
                        205 => {
                            self.app.lib.icon_pack = Some("Cisco");
                            self.fabric();
                        }
                        206 => self.app.lib.icon_pack = Some("NetApp"),
                        207 => self.app.lib.query = "Windows".to_owned(),
                        _ => {}
                    }
                    if matches!(self.step, 196 | 197 | 200 | 203) {
                        let mut shape = if self.step == 200 {
                            let mut icon = self
                                .app
                                .catalog
                                .all
                                .parts
                                .iter()
                                .find(|p| p.name() == "Amazon S3")
                                .unwrap()
                                .drawing
                                .shapes[0]
                                .clone();
                            icon.name = "静的ファイル".into();
                            icon.bounds = rect(5, 4, 6, 5);
                            icon
                        } else if matches!(self.step, 196 | 203) {
                            Shape::new(Kind::Icon, "拠点間回線", rect(5, 4, 6, 5))
                        } else {
                            self.app.prefs.mode = Mode::Physical;
                            Shape::new(Kind::Device, "支店ルーター", rect(6, 5, 14, 6))
                        };
                        shape.icon = match self.step {
                            196 | 203 => "cloud",
                            200 => "aws:object",
                            _ => "router",
                        }
                        .into();
                        let id = shape.id;
                        assert!(self.app.exec(Command::AddShape { shape }));
                        self.app.objects(vec![id], None);
                    }
                }
                _ => {}
            }
        }
        assert!(self.frame < 300, "screenshot timed out");
        ctx.request_repaint();
    }
}
