use super::*;
fn control(out: &eg::FullOutput, name: &str, where_: impl Fn(Pos2) -> bool) -> Pos2 {
    out.shapes
        .iter()
        .find_map(|s| {
            if let eg::Shape::Text(t) = &s.shape {
                let center = t.pos + t.galley.size() * 0.5;
                if t.galley.text() == name && where_(center) && s.clip_rect.contains(center) {
                    return Some(center);
                }
            }
            None
        })
        .unwrap_or_else(|| panic!("missing visible control {name}"))
}

#[test]
fn visual_states_at_window_sizes() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    let s = Shape::new(Kind::Device, "ESXi-02 管理", rect(2, 3, 9, 4));
    let id = s.id;
    assert!(app.exec(Command::AddShape { shape: s }));
    app.objects(vec![id], None);
    let before = app.edit().snapshot();
    for w in [1440., 1170., 1169., 1051., 1050., 900., 1440.] {
        let size = vec2(w, if w == 900. { 600. } else { 900. });
        let paint = |app: &mut App, events| draw_ui_size(app, &ctx, size, events);
        for (mode, label) in [
            (Mode::Physical, "物理構成図"),
            (Mode::Logical, "論理構成図"),
            (Mode::Rough, "ラフ"),
            (Mode::Table, "表"),
        ] {
            for _ in 0..3 {
                paint(&mut app, vec![]);
            }
            let out = paint(&mut app, vec![]);
            let p = control(&out, label, |p| p.y < 54.);
            let export = control(&out, "Excel 出力", |p| p.y < 54.);
            let arrow = control(&out, "▼", |p| p.y < 54. && p.x > export.x);
            assert!(
                p.x + 35. < control(&out, "新規", |p| p.y < 54.).x && arrow.x + 8. <= w,
                "{size:?} {label} {p:?} {arrow:?}"
            );
            paint(&mut app, vec![eg::Event::PointerMoved(p), pointer(p, true)]);
            paint(&mut app, vec![pointer(p, false)]);
            assert_eq!(app.prefs.mode, mode);
            let zone = app.view.map.unwrap().zone;
            println!(
                "size={size:?} mode={mode:?} zone={zone:?}, {}x{} cells",
                (zone.width() / 24.).floor(),
                (zone.height() / 24.).floor()
            );
            assert!(
                zone.width() >= w * 0.42 && zone.height() >= size.y - 188.,
                "canvas too small at {size:?}: {zone:?}"
            );
            assert_eq!(app.single(), Some(id));
            assert_eq!(app.edit().snapshot(), before);
        }
    }
}

#[test]
fn visual_states_first_fit_survives_native_window_sizing_without_overriding_manual_zoom() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    let shape = Shape::new(Kind::Rectangle, "利用者", rect(2, 2, 30, 34));
    app.exec(Command::AddShape { shape });
    app.view.fit = true;
    for size in [vec2(1440., 900.), vec2(1440., 861.)] {
        draw_ui_size(&mut app, &ctx, size, vec![]);
        let map = app.view.map.unwrap();
        let bounds = map.rect(app.sheet().shapes[0].bounds.into());
        assert!(
            map.zone.contains_rect(bounds),
            "{:?} does not contain {bounds:?}",
            map.zone
        );
    }
    app.set_zoom(1.5, None);
    draw_ui_size(&mut app, &ctx, vec2(1170., 750.), vec![]);
    assert_eq!(app.prefs.zoom, 1.5);
}

#[test]
fn mixed_script_labels_use_a_consistent_face() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    draw_ui(&mut app, &ctx, vec![]);
    let mut mismatches = vec![];
    for strong in [false, true] {
        for z in [1., 1.5] {
            for label in [
                "ポート 12",
                "VLAN 100 業務",
                "10 GbE",
                "vmnic0",
                "IOM B",
                "漢字Ａ1",
            ] {
                let font = document_font(
                    &Style {
                        bold: Some(strong),
                        ..Default::default()
                    },
                    14. * z,
                );
                let galley = ctx.fonts_mut(|f| f.layout_no_wrap(label.into(), font, INK));
                let row = &galley.rows[0];
                let a = &row.glyphs[0];
                let mut low = 1000f32;
                let mut high = 0f32;
                for g in &row.glyphs {
                    if g.chr.is_whitespace() {
                        continue;
                    }
                    let middle = g.pos.y + g.uv_rect.offset.y + g.uv_rect.size.y * 0.5;
                    low = low.min(middle);
                    high = high.max(middle);
                    if cfg!(target_os = "macos")
                        && (g.font_impl_ascent != a.font_impl_ascent
                            || g.font_impl_height != a.font_impl_height)
                    {
                        mismatches.push((label, g.chr));
                    }
                }
                if cfg!(target_os = "macos") {
                    assert!(
                        ((low + high - galley.size().y) * 0.5).abs() <= 1.55,
                        "{label} off-centre at {z}"
                    );
                }
                println!(
                    "bold={strong} z={z} {label} baseline={} height={} ink-centres={low:.1}..{high:.1} ({:.1} from centre)",
                    a.pos.y,
                    galley.size().y,
                    (high + low - galley.size().y) / 2.
                );
            }
        }
    }
    assert!(mismatches.is_empty(), "{mismatches:?}");
}

#[test]
fn visual_states_output_arrow_has_its_own_contrasting_button() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    draw_ui(&mut app, &ctx, vec![]);
    let out = draw_ui(&mut app, &ctx, vec![]);
    let export = control(&out, "Excel 出力", |p| p.y < 54.);
    let at = control(&out, "▼", |p| p.y < 54. && p.x > export.x);
    assert!(
        out.shapes.iter().any(
            |s| matches!(&s.shape,eg::Shape::Rect(r) if r.rect.contains(at) && r.fill==ACCENT)
        ),
        "white arrow on white background"
    );
}

#[test]
fn visual_states_keep_both_endpoints_and_the_effective_speed_above_the_fold() {
    let mut app = App {
        ws: Workspace::from_example("sas").unwrap(),
        ..Default::default()
    };
    app.prefs.mode = Mode::Physical;
    let id = app.sheet().links[0].id;
    app.objects(vec![id], None);
    let ctx = Context::default();
    install(&ctx);
    for size in [vec2(1440., 900.), vec2(900., 600.)] {
        for _ in 0..4 {
            draw_ui_size(&mut app, &ctx, size, vec![]);
        }
        let out = draw_ui_size(&mut app, &ctx, size, vec![]);
        let right = app.view.map.unwrap().zone.right();
        for _ in 0..8 {
            draw_ui_size(&mut app, &ctx, size, vec![]);
        }
        let after = app.view.map.unwrap().zone.right();
        assert!(
            (right - after).abs() <= 1.,
            "inspector is growing every frame {right} to {after}"
        );
        assert!(
            size.x - right <= if size.x >= 1200. { 280. } else { 230. },
            "inspector expands past its requested size {}",
            size.x - right
        );
        for label in ["配線を編集", "接続元", "接続先", "速度", "媒体"] {
            let pos = control(&out, label, |p| p.x > right);
            assert!(pos.y < size.y - 64. && pos.x < size.x, "{label} {pos:?}");
        }
    }
}

#[test]
fn mixed_script_labels_do_not_jump_on_f2_or_commit() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    let label = "VLAN 100 業務";
    let mut host = Shape::new(Kind::Device, label, rect(5, 5, 12, 5));
    host.style.size = Some(16);
    host.style.bold = Some(true);
    host.ports.push(Port {
        id: Id::new_v4(),
        name: "ポート 12".into(),
        side: Side::Top,
        row: 1,
        ..Default::default()
    });
    let (id, port) = (host.id, host.ports[0].id);
    assert!(app.exec(Command::AddShape { shape: host }));
    assert!(app.exec(Command::SetCell {
        at: pt(4, 2),
        text: "漢字Ａ1".into()
    }));
    for z in [1., 1.5] {
        app.prefs.zoom = z;
        app.view.offset = Vec2::ZERO;
        for (name, selection) in [(label, None), ("ポート 12", Some(port)), ("漢字Ａ1", None)]
        {
            if name == "漢字Ａ1" {
                app.cell(pt(4, 2), false);
            } else {
                app.objects(vec![id], selection);
            }
            for _ in 0..3 {
                draw_ui(&mut app, &ctx, vec![]);
            }
            let read = |app: &mut App| {
                let out = draw_ui(app, &ctx, vec![]);
                let zone = app.view.map.unwrap().zone;
                out.shapes
                    .iter()
                    .rev()
                    .find_map(|s| {
                        let eg::Shape::Text(t) = &s.shape else {
                            return None;
                        };
                        if t.galley.text() != name {
                            return None;
                        }
                        let centre =
                            t.pos + eg::emath::Rot2::from_angle(t.angle) * t.galley.size() * 0.5;
                        zone.contains(centre)
                            .then(|| (centre, t.galley.job.sections[0].format.font_id.clone()))
                    })
                    .unwrap_or_else(|| panic!("{name} at {z}"))
            };
            let (pos, font) = read(&mut app);
            app.begin_text(None);
            let (editing, edit_font) = read(&mut app);
            assert_eq!(font, edit_font, "{name} at {z}");
            assert!(
                (editing.y - pos.y).abs() <= 1.5,
                "{name} at {z}: {pos:?} moved to {editing:?}"
            );
            draw_ui(
                &mut app,
                &ctx,
                vec![pressed(eg::Key::Enter, Default::default())],
            );
            let (after, end_font) = read(&mut app);
            assert_eq!((pos, font), (after, end_font));
        }
    }
}

#[test]
fn visual_states_keep_sheet_search_and_focus_when_resizing() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    let host = Shape::new(Kind::Device, "ESXi-02", rect(1, 2, 6, 3));
    let id = host.id;
    app.exec(Command::AddShape { shape: host });
    app.objects(vec![id], None);
    app.search_panel(false);
    draw_ui_size(&mut app, &ctx, vec2(1440., 900.), vec![]);
    for (w, input) in [(1170., "ES"), (1169., "Xi"), (900., "-0"), (1440., "2")] {
        draw_ui_size(
            &mut app,
            &ctx,
            vec2(w, 600.),
            vec![eg::Event::Text(input.into())],
        );
        assert!(ctx.wants_keyboard_input());
        assert_eq!(app.single(), Some(id));
    }
    assert_eq!(app.lib.find, "ESXi-02");
    assert!(app.view.inline.is_none());
}

#[test]
fn drawing_from_a_selected_dac_matches_the_rack_design() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    app.prefs.mode = Mode::Physical;
    let (id, a, b) = rack::rack(&mut app.ws.editor);
    app.objects(vec![id], None);
    app.view.fit = false;
    app.prefs.zoom = 1.;
    let paint = |app: &mut App, events| draw_ui_size(app, &ctx, vec2(1440., 900.), events);
    let tap = |app: &mut App, p| {
        paint(app, vec![eg::Event::PointerMoved(p), pointer(p, true)]);
        paint(app, vec![pointer(p, false)]);
        paint(app, vec![]);
    };
    for _ in 0..4 {
        paint(&mut app, vec![]);
    }
    let original = app.edit().snapshot();
    let map = app.view.map.unwrap();
    let out = paint(&mut app, vec![]);
    let speed = control(&out, "速度", |p| p.x > 1100.);
    tap(&mut app, pos2(map.zone.right() + 242., speed.y));
    let out = paint(&mut app, vec![]);
    tap(&mut app, control(&out, "25GbE", |p| p.x > 1100.));
    assert_eq!(app.sheet().links[0].attrs["speed"], "25GbE");
    assert_eq!(app.sheet().links[1..], original.sheets[0].links[1..]);
    app.history(false);
    app.objects(vec![id], None);
    assert_eq!(app.edit().snapshot(), original);
    let p = map.point(app.sheet().resolve(&a).unwrap().0);
    let q = map.point(app.sheet().resolve(&b).unwrap().0);
    assert!(map.zone.contains(p) && map.zone.contains(q));
    for cancel in [true, false] {
        let out = paint(&mut app, vec![]);
        tap(&mut app, control(&out, "10GbE", |p| p.x < 270.));
        assert_eq!(app.edit().snapshot(), original);
        tap(&mut app, p);
        assert_eq!(app.view.wire, Some(a.clone()));
        if cancel {
            paint(&mut app, vec![pressed(eg::Key::Escape, Default::default())]);
            assert!(app.view.wire.is_none());
            assert_eq!(app.edit().snapshot(), original);
        } else {
            tap(&mut app, q);
        }
    }
    assert_eq!(app.sheet().links.len(), 4);
    let l = &app.sheet().links[3];
    assert_eq!((&l.start, &l.end), (&a, &b));
    assert_eq!(
        app.edit().doc().attributes(l.preset, &l.attrs)["speed"],
        "10GbE"
    );
    assert_eq!(app.sheet().links[..3], original.sheets[0].links);
    let out = paint(&mut app, vec![]);
    let pos = control(&out, "シート内を検索", |p| p.y < 106.);
    tap(&mut app, pos);
    paint(&mut app, vec![eg::Event::Text("ESXi-02".into())]);
    let out = paint(&mut app, vec![]);
    tap(
        &mut app,
        control(&out, "ESXi-02", |p| p.x < 275. && p.y > 220.),
    );
    assert_eq!(app.single(), Some(app.sheet().shapes[3].id));
}

#[test]
fn narrow_search_can_read_the_full_assembly_name() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    app.prefs.mode = Mode::Logical;
    app.lib.query = "ESXi".into();
    for _ in 0..4 {
        draw_ui_size(&mut app, &ctx, vec2(900., 600.), vec![]);
    }
    let out = draw_ui_size(&mut app, &ctx, vec2(900., 600.), vec![]);
    let (f, clip) = out
        .shapes
        .iter()
        .find_map(|s| {
            if let eg::Shape::Text(t) = &s.shape
                && t.galley.text() == "ESXi 内部ネットワーク"
                && t.pos.x < 235.
            {
                Some((t, s.clip_rect))
            } else {
                None
            }
        })
        .unwrap();
    assert!(!f.galley.elided);
    assert!(clip.contains_rect(eg::Rect::from_min_size(f.pos, f.galley.size())));
    let blank = control(&out, "ESXi ホスト", |p| p.x < 235.);
    assert!(blank.y > f.pos.y + f.galley.size().y + 6.);
}
