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
    for w in [
        1440., 1400., 1399., 1170., 1169., 1150., 1149., 1111., 1110., 1055., 1054., 1051., 1050.,
        900., 1440.,
    ] {
        let size = vec2(w, if w == 900. { 600. } else { 900. });
        let paint = |app: &mut App, events| draw_ui_size(app, &ctx, size, events);
        for (mode, label) in [
            (Mode::Physical, "物理構成図"),
            (Mode::Logical, "論理構成図"),
            (Mode::Rough, "汎用"),
            (Mode::Table, "ホーム"),
        ] {
            for _ in 0..3 {
                paint(&mut app, vec![]);
            }
            let out = paint(&mut app, vec![]);
            let p = control(&out, label, |p| p.y < 54.);
            let file = control(&out, "ファイル", |p| p.y < 52.);
            let legend = control(&out, "凡例を挿入", |p| p.y < 52.);
            let options = control(&out, "オプション", |p| p.y < 52.);
            let definitions = control(&out, "NW定義", |p| p.y < 52.);
            let labels = control(&out, "配線ラベル", |p| p.y > size.y - 60.);
            let grid = control(&out, "グリッド", |p| p.y > size.y - 60.);
            let tab = control(&out, "Sheet1", |p| p.y > size.y - 60.);
            assert!(
                tab.x + 102. < labels.x && labels.x + 70. < grid.x && grid.x < w - 230.,
                "{size:?} {tab:?} {labels:?} {grid:?}"
            );
            assert!(
                file.x < p.x
                    && p.x < options.x
                    && options.x + 90. < definitions.x
                    && definitions.x + 94. < legend.x
                    && legend.x + 47. <= w,
                "{size:?} {label} {file:?} {definitions:?} {legend:?}"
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
fn drawing_starts_only_in_the_left_pane_even_when_the_pane_is_closed() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    for width in [900., 1440.] {
        for (mode, tools) in [
            (Mode::Table, &[][..]),
            (Mode::Rough, &["矢印でつなぐ"][..]),
            (Mode::Physical, &["線を引く", "指定なし"][..]),
            (Mode::Logical, &["線を引く", "LANを描く", "指定なし"][..]),
        ] {
            app.switch_mode(&ctx, mode);
            for visible in [true, false] {
                app.prefs.left = visible;
                let draw = |app: &mut App| draw_ui_size(app, &ctx, vec2(width, 600.), vec![]);
                draw(&mut app);
                let out = draw(&mut app);
                for shape in &out.shapes {
                    if let eg::Shape::Text(t) = &shape.shape
                        && matches!(
                            t.galley.text(),
                            "矢印"
                                | "領域"
                                | "四角形"
                                | "矢印でつなぐ"
                                | "線を引く"
                                | "指定なし"
                                | "LANを描く"
                                | "ポート追加"
                                | "ポートを追加"
                        )
                    {
                        assert!(t.pos.y >= 95., "{mode:?} duplicated {}", t.galley.text());
                    }
                }
                if visible {
                    for tool in tools {
                        control(&out, tool, |p| p.y > 95. && p.x < 240.);
                    }
                }
            }
        }
    }
}

#[test]
fn physical_wiring_keeps_a_separate_single_line_and_breakout_action() {
    for (w, label) in [(900., "分岐配線"), (1440., "分岐配線")] {
        let ctx = Context::default();
        install(&ctx);
        let mut app = App::default();
        app.switch_mode(&ctx, Mode::Physical);
        let draw = |app: &mut App, events| draw_ui_size(app, &ctx, vec2(w, 600.), events);
        draw(&mut app, vec![]);
        let out = draw(&mut app, vec![]);
        let left = |p: Pos2| p.x < 255. && p.y > 95.;
        let line = control(&out, "線を引く", left);
        let branch = control(&out, label, left);
        assert!(line.x < branch.x && (branch.y - line.y).abs() < 4.);
        assert!(
            out.shapes
                .iter()
                .any(|s| matches!(&s.shape, eg::Shape::Text(t)
            if t.galley.text() == label && t.galley.rows.len() == 1
            && s.clip_rect.contains_rect(eg::Rect::from_min_size(t.pos, t.galley.size()))))
        );
        draw(
            &mut app,
            vec![eg::Event::PointerMoved(branch), pointer(branch, true)],
        );
        draw(&mut app, vec![pointer(branch, false)]);
        assert!(matches!(app.dialog, Some(Dialog::Cable(_))));
        assert_eq!(app.tool, Tool::Select);
    }
}

#[test]
fn toolbar_keeps_search_and_font_in_place_even_for_blank_drawings() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    let item = Shape::new(Kind::Device, "SW-01", rect(1, 1, 8, 3));
    let id = item.id;
    app.exec(Command::AddShape { shape: item });
    let row = |p: Pos2| (52.0..95.).contains(&p.y);
    for w in [
        900., 964., 965., 1029., 1030., 1055., 1119., 1120., 1200., 1280., 1400., 1440.,
    ] {
        let draw = |app: &mut App| {
            let mut out = draw_ui_size(app, &ctx, vec2(w, 660.), vec![]);
            for _ in 0..2 {
                out = draw_ui_size(app, &ctx, vec2(w, 660.), vec![]);
            }
            out
        };
        app.switch_mode(&ctx, Mode::Logical);
        app.cell(pt(0, 0), false);
        let out = draw(&mut app);
        let search = |out: &eg::FullOutput| {
            control(
                out,
                if w < 1120. {
                    "一覧"
                } else {
                    "コンポーネント一覧"
                },
                row,
            )
        };
        let cells = control(&out, "セル選択", row);
        let objects = control(&out, "オブジェクト選択", row);
        assert!(cells.x < objects.x && objects.x < control(&out, "文字", row).x);
        let at = search(&out);
        assert!(at.x < w - 55.);
        let left = |p: Pos2| p.y > 95. && p.x < 240.;
        for name in ["線を引く", "LANを描く"] {
            control(&out, name, left);
        }
        let bold = |out: &eg::FullOutput| {
            out.shapes.iter().any(
                |s| matches!(&s.shape, eg::Shape::Text(t) if t.galley.text() == "B" && row(t.pos)),
            )
        };
        assert!(bold(&out));
        let font = control(&out, render::FONT, row);
        assert!(!app.view.inspector_open);
        app.toggle_inspector();
        assert_eq!(control(&draw(&mut app), render::FONT, row), font);
        assert!(app.view.inspector_open);
        app.toggle_inspector();
        app.objects(vec![id], None);
        assert_eq!(search(&draw(&mut app)), at, "device at {w}");
        app.cell(pt(1, 2), false);
        app.cell(pt(4, 6), true);
        assert_eq!(search(&draw(&mut app)), at, "range at {w}");
        app.merge();
        let merged = draw(&mut app);
        assert_eq!(search(&merged), at, "merged at {w}");
        assert_eq!(
            control(&merged, "線を引く", left),
            control(&out, "線を引く", left),
            "merged at {w}"
        );
        app.history(false);
        app.use_tool(Tool::Link(PathMode::Orthogonal));
        let out = draw(&mut app);
        assert_eq!(search(&out), at, "wiring at {w}");
        control(&out, "カギ線", row);
        control(&out, "直線", row);
        app.switch_mode(&ctx, Mode::Table);
        app.cell(pt(0, 0), false);
        let out = draw(&mut app);
        assert!(bold(&out));
        assert_eq!(search(&out), at, "table at {w}");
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
fn excel_dialog_lists_the_scope_and_cancel_preserves_the_view_and_document() {
    let mut app = App {
        ws: Workspace::example().unwrap(),
        ..Default::default()
    };
    let ctx = Context::default();
    install(&ctx);
    app.sheet_step(1);
    app.cell(pt(3, 4), false);
    let id = app.sheet().id;
    let snapshot = app.edit().snapshot();
    let state = (app.ws.dirty(), app.edit().can_undo(), app.selection.clone());
    draw_ui(&mut app, &ctx, vec![]);
    click_label(&mut app, &ctx, "ファイル", |p| p.y < 54.);
    label_position(&mut app, &ctx, "現在のシート", |p| p.y > 53.);
    click_label(&mut app, &ctx, "Excel に出力…", |p| p.y > 54.);
    let modal = |p: Pos2| p.x > 425. && p.y > 120.;
    label_position(&mut app, &ctx, "出力対象　3 / 3 シート", modal);
    click_label(&mut app, &ctx, "現在のシートのみ", modal);
    label_position(&mut app, &ctx, "出力対象　1 / 3 シート", modal);
    click_label(&mut app, &ctx, "論理構成", modal);
    label_position(&mut app, &ctx, "出力するシートを選んでください。", modal);
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Enter, Default::default())],
    );
    assert!(app.dialog.is_some() && app.job.is_none());
    for label in ["論理構成", "物理構成"] {
        click_label(&mut app, &ctx, label, modal);
    }
    label_position(&mut app, &ctx, "出力対象　2 / 3 シート", modal);
    click_label(&mut app, &ctx, "全シート", modal);
    label_position(&mut app, &ctx, "出力対象　3 / 3 シート", modal);
    click_label(&mut app, &ctx, "キャンセル", modal);
    assert!(app.dialog.is_none() && app.job.is_none());
    assert_eq!(app.edit().snapshot(), snapshot);
    assert_eq!(app.sheet().id, id);
    assert_eq!(
        (app.ws.dirty(), app.edit().can_undo(), app.selection),
        state
    );
}

#[test]
fn legend_is_the_single_primary_action_and_exports_are_in_file() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    draw_ui(&mut app, &ctx, vec![]);
    let out = draw_ui(&mut app, &ctx, vec![]);
    let legend = control(&out, "凡例を挿入", |p| p.y < 54.);
    let file = control(&out, "ファイル", |p| p.y < 54.);
    assert!(file.x < legend.x);
    assert!(!out.shapes.iter().any(|s|matches!(&s.shape,eg::Shape::Text(t) if t.pos.y<54. && (matches!(t.galley.text(), "▼" | "…" | "製品別") || t.galley.text().contains("出力")))));
    assert!(out.shapes.iter().any(
        |s| matches!(&s.shape,eg::Shape::Rect(r) if r.rect.contains(legend) && r.fill==ACCENT)
    ));
    click(&mut app, &ctx, file);
    let labels = [
        "名前を付けて保存…",
        "Excel に出力…",
        "PNG を出力…",
        "SVG を出力…",
    ]
    .map(|l| label_position(&mut app, &ctx, l, |p| p.y > 43.));
    assert!(labels.windows(2).all(|v| v[0].y < v[1].y));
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
fn file_edits_do_not_shift_header_controls() {
    for w in [900., 1055., 1150., 1400., 1440.] {
        let ctx = Context::default();
        install(&ctx);
        let mut app = App::default();
        let position = |app: &mut App| {
            let out = draw_ui_size(app, &ctx, vec2(w, 900.), vec![]);
            control(&out, "物理構成図", |p| p.y < 54.)
        };
        let initial = position(&mut app);
        app.set_text("変更".into());
        assert!(app.ws.dirty());
        assert_eq!(position(&mut app), initial);
    }
}

#[test]
fn typing_and_clearing_never_shifts_the_canvas() {
    for size in [vec2(1440., 900.), vec2(900., 600.)] {
        for panel in [Panel::Objects, Panel::Parts] {
            let ctx = Context::default();
            install(&ctx);
            let mut app = App::default();
            app.lib.panel = panel;
            app.focus = Focus::Left;
            app.focus_next = true;
            let paint = |app: &mut App, events| draw_ui_size(app, &ctx, size, events);
            for _ in 0..4 {
                paint(&mut app, vec![]);
            }
            let left = app.view.map.unwrap().zone.left();
            assert!(ctx.wants_keyboard_input());
            for input in ["S", "V-01 NIC 2 p1"] {
                paint(&mut app, vec![eg::Event::Text(input.into())]);
                for _ in 0..3 {
                    paint(&mut app, vec![]);
                    assert_eq!(
                        app.view.map.unwrap().zone.left(),
                        left,
                        "{size:?} {panel:?}"
                    );
                }
            }
            let out = paint(&mut app, vec![]);
            let clear = control(&out, "×", |p| {
                p.x < left && p.y > if panel == Panel::Parts { 100. } else { 135. } && p.y < 185.
            });
            paint(
                &mut app,
                vec![eg::Event::PointerMoved(clear), pointer(clear, true)],
            );
            paint(&mut app, vec![pointer(clear, false)]);
            paint(&mut app, vec![]);
            assert!(app.lib.find.is_empty() && app.lib.query.is_empty());
            assert_eq!(
                app.view.map.unwrap().zone.left(),
                left,
                "{size:?} {panel:?}"
            );
            assert!(ctx.wants_keyboard_input());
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
    let title = library::preset_caption(
        &original,
        original
            .preset(original.sheets[0].link(id).unwrap().preset.unwrap())
            .unwrap(),
    );
    tap(&mut app, control(&out, &title, |p| p.x > 1100.));
    let out = paint(&mut app, vec![]);
    tap(&mut app, control(&out, "25GbE", |p| p.x > 1100.));
    let changed = &app.sheet().links[0];
    assert_eq!(
        app.edit().doc().attributes(changed.preset, &changed.attrs)["speed"],
        "25GbE"
    );
    assert_eq!(original.presets, app.edit().doc().presets);
    assert_eq!(app.sheet().links[1..], original.sheets[0].links[1..]);
    app.history(false);
    app.objects(vec![id], None);
    assert_eq!(app.edit().snapshot(), original);
    let p = map.point(app.sheet().resolve(&a).unwrap().0);
    let q = map.point(app.sheet().resolve(&b).unwrap().0);
    assert!(map.zone.contains(p) && map.zone.contains(q));
    for cancel in [true, false] {
        let out = paint(&mut app, vec![]);
        tap(&mut app, control(&out, "指定なし", |p| p.x < 270.));
        paint(&mut app, vec![]);
        let out = paint(&mut app, vec![]);
        tap(&mut app, control(&out, "10GbE", |p| p.x < 270.));
        let out = paint(&mut app, vec![]);
        tap(&mut app, control(&out, "線を引く", |p| p.x < 270.));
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
    let pos = control(&out, "コンポーネント一覧", |p| p.y < 106.);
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

#[test]
fn small_zoom_keeps_the_current_address_and_separates_header_text() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    for (zoom, x, y) in [
        (0.25, 27, 7),
        (0.35, 703, 103),
        (0.6, 90, 92),
        (1., 1001, 1048574),
    ] {
        app.prefs.zoom = zoom;
        app.view.fit = false;
        app.cell(pt(x, y), false);
        app.view.offset = vec2((x - 11) as f32 * 24., (y - 5) as f32 * 24.);
        for _ in 0..5 {
            draw_ui_size(&mut app, &ctx, vec2(900., 600.), vec![]);
        }
        let out = draw_ui_size(&mut app, &ctx, vec2(900., 600.), vec![]);
        let zone = app.view.map.unwrap().zone;
        let mut columns = vec![];
        let mut rows = vec![];
        for item in &out.shapes {
            if let eg::Shape::Text(t) = &item.shape {
                let r = eg::Rect::from_min_size(t.pos, t.galley.size());
                if !item.clip_rect.contains(r.center()) {
                    continue;
                }
                if zone.x_range().contains(r.center().x)
                    && (zone.top() - 24. ..zone.top()).contains(&r.center().y)
                {
                    columns.push((r, t.galley.text().to_owned()));
                }
                if zone.y_range().contains(r.center().y)
                    && (zone.left() - 43. ..zone.left()).contains(&r.center().x)
                {
                    rows.push((r, t.galley.text().to_owned()));
                }
            }
        }
        for pair in columns.windows(2) {
            assert!(
                pair[0].0.right() + 2. <= pair[1].0.left(),
                "{zoom} columns touch: {pair:?}"
            );
        }
        assert!(
            columns.iter().any(|(_, s)| *s == column_name(x)),
            "missing column {x} at {zoom}"
        );
        assert!(
            rows.iter().any(|(_, s)| *s == (y + 1).to_string()),
            "missing row {y} at {zoom}"
        );
    }
}

#[test]
fn examples_start_with_the_current_view_in_a_small_window() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    for (mode, first) in [
        (Mode::Logical, "vSphere 仮想基盤"),
        (Mode::Physical, "冗長ネットワーク"),
        (Mode::Rough, "業務システムの概要"),
    ] {
        app.switch_mode(&ctx, mode);
        app.show_examples();
        for _ in 0..6 {
            draw_ui_size(&mut app, &ctx, vec2(1440., 900.), vec![]);
        }
        for _ in 0..6 {
            draw_ui_size(&mut app, &ctx, vec2(900., 600.), vec![]);
        }
        let out = draw_ui_size(&mut app, &ctx, vec2(900., 600.), vec![]);
        let title = control(&out, "作例を見る", |p| p.x < 250.);
        assert!(
            title.y > 38.,
            "example dialog clipped after shrinking: {title:?}"
        );
        control(&out, first, |p| p.x < 282. && p.y < 250.);
        control(&out, "別ウィンドウで開く", |p| p.y < 590.);
        app.dialog = None;
    }
}

#[test]
fn pressing_toolbar_tabs_and_wiring_rows_is_visible_before_release() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = example_app();
    app.prefs.mode = Mode::Physical;
    for (label, bar) in [("線を引く", false), ("汎用", true), ("10GbE", false)] {
        if label == "10GbE" {
            click_label(&mut app, &ctx, "指定なし", |p| p.x < 265.);
        }
        let p = label_position(&mut app, &ctx, label, |p| {
            if bar { p.y < 95. } else { p.x < 265. }
        });
        let color = |out: eg::FullOutput| {
            out.shapes.iter().rev().find_map(|s| {
                if let eg::Shape::Rect(r) = &s.shape
                    && r.rect.contains(p)
                    && r.fill != Color::TRANSPARENT
                    && r.rect.width() < 300.
                {
                    Some(r.fill)
                } else {
                    None
                }
            })
        };
        draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(p)]);
        let hover = color(draw_ui(&mut app, &ctx, vec![]));
        let pressed = color(draw_ui(&mut app, &ctx, vec![pointer(p, true)]));
        assert_ne!(hover, pressed, "{label}");
        draw_ui(
            &mut app,
            &ctx,
            vec![
                eg::Event::PointerMoved(Pos2::ZERO),
                pointer(Pos2::ZERO, false),
            ],
        );
        assert_eq!(app.prefs.mode, Mode::Physical);
        assert_eq!(app.tool, Tool::Select);
    }
}

#[test]
fn saved_and_exported_diagrams_exclude_transient_wiring_and_selection() {
    let mut app = App::default();
    app.prefs.mode = Mode::Physical;
    let ctx = Context::default();
    install(&ctx);
    let (id, a, b) = rack::rack(&mut app.ws.editor);
    let original = app.edit().snapshot();
    let clean = export::generate(&original, 0, "svg").unwrap().bytes;
    app.objects(vec![id], None);
    click_label(&mut app, &ctx, "指定なし", |p| p.x < 265.);
    click_label(&mut app, &ctx, "10GbE", |p| p.x < 265.);
    click_label(&mut app, &ctx, "線を引く", |p| p.x < 265.);
    let point = |app: &App, e: &Endpoint| {
        app.view
            .map
            .unwrap()
            .point(app.sheet().resolve(e).unwrap().0)
    };
    let start = point(&app, &a);
    click(&mut app, &ctx, start);
    let end = point(&app, &b);
    draw_ui(&mut app, &ctx, vec![eg::Event::PointerMoved(end)]);
    assert_eq!(app.view.wire, Some(a));
    let tmp = tempdir().unwrap();
    let target = tmp.path().join("作図中.ncad");
    app.ws.save_as(&target, None).unwrap();
    let read = storage::read(&target).unwrap().0;
    for d in [app.edit().doc(), &read] {
        assert_eq!(d, original.as_ref());
        assert_eq!(export::generate(d, 0, "svg").unwrap().bytes, clean);
    }
}

#[test]
fn normal_zoom_keeps_all_complete_column_headers() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    for _ in 0..3 {
        draw_ui(&mut app, &ctx, vec![]);
    }
    let out = draw_ui(&mut app, &ctx, vec![]);
    let map = app.view.map.unwrap();
    assert_eq!(map.step(), 24.);
    for x in 0..(map.zone.width() / map.step()) as i32 {
        let label = column_name(x);
        let center = control(&out, &label, |p| {
            p.y < map.zone.top() && p.y >= map.zone.top() - 24.
        });
        assert!((map.point(pt(x, 0)).x + 12. - center.x).abs() < 1.);
    }
}

#[test]
fn compact_window_does_not_replace_the_normal_pane_widths() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    app.switch_mode(&ctx, Mode::Table);
    app.lib.home.diagram = Some(parts::DiagramUse::Logical);
    let mut original = None;
    for size in [vec2(1440., 900.), vec2(900., 600.), vec2(1440., 900.)] {
        for _ in 0..8 {
            draw_ui_size(&mut app, &ctx, size, vec![]);
        }
        let out = draw_ui_size(&mut app, &ctx, size, vec![]);
        let zone = app.view.map.unwrap().zone;
        if size.x == 1440. {
            assert_eq!(*original.get_or_insert(zone), zone);
            let label = out
                .shapes
                .iter()
                .find_map(|s| {
                    if let eg::Shape::Text(t) = &s.shape
                        && t.galley.text() == "サーバークラスター"
                        && t.pos.x < 240.
                    {
                        return Some(&t.galley);
                    }
                    None
                })
                .unwrap();
            assert_eq!(label.rows.len(), 1);
        }
    }
}

#[test]
fn palette_sections_collapse_as_units_and_header_tools_keep_the_current_diagram() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    app.prefs.mode = Mode::Physical;
    let before = app.edit().snapshot();
    let left = |p: Pos2| p.x < 270. && p.y > 92.;
    let shown = |app: &mut App, label: &str| {
        draw_ui(app,&ctx,vec![]).shapes.iter().any(|s|matches!(&s.shape,eg::Shape::Text(t) if t.galley.text()==label&&left(t.pos)&&s.clip_rect.contains(t.pos+t.galley.size()*0.5)))
    };
    for name in ["基本図形", "物理配線", "分岐配線", "機器を置く", "スイッチ"]
    {
        label_position(&mut app, &ctx, name, left);
    }
    click_label(&mut app, &ctx, "機器を置く", left);
    assert!(!shown(&mut app, "スイッチ"));
    assert!(shown(&mut app, "分岐配線"));
    click_label(&mut app, &ctx, "物理配線", left);
    assert!(!shown(&mut app, "10GbE") && !shown(&mut app, "分岐配線"));
    click_label(&mut app, &ctx, "機器を置く", left);
    assert!(shown(&mut app, "スイッチ"));
    app.prefs.left = false;
    click_label(&mut app, &ctx, "NW定義", |p| p.y < 52.);
    assert!(!app.prefs.left && matches!(app.dialog, Some(Dialog::Networks(_))));
    click_label(&mut app, &ctx, "キャンセル", |p| p.x > 300.);
    option_action(&mut app, &ctx, "マイ部品");
    assert!(app.lib.panel == Panel::Parts && app.lib.parts == Parts::Mine);
    option_action(&mut app, &ctx, "マイ部品");
    assert!(app.lib.parts == Parts::All);
    assert_eq!(app.prefs.mode, Mode::Physical);
    assert_eq!(*before, *app.edit().doc());
}

#[test]
fn compact_palette_reveals_the_selected_vlan_without_moving_the_equipment() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    app.prefs.mode = Mode::Logical;
    let size = vec2(900., 600.);
    let p = net_fixture::register(&mut app.ws.editor, "管理系");
    app.start_connection(p);
    let labels = |app: &mut App| {
        let mut output = draw_ui_size(app, &ctx, size, vec![]);
        for _ in 0..4 {
            output = draw_ui_size(app, &ctx, size, vec![]);
        }
        output
            .shapes
            .into_iter()
            .filter_map(|s| {
                let eg::Shape::Text(t) = s.shape else {
                    return None;
                };
                if t.pos.x > 195. || !s.clip_rect.contains(t.pos + t.galley.size() * 0.5) {
                    return None;
                }
                Some((t.galley.text().to_string(), t.pos.y))
            })
            .collect::<std::collections::HashMap<_, _>>()
    };
    let mut used = Link::new(Endpoint::free(10, 12), Endpoint::free(20, 12));
    used.relation = Relation::Network;
    used.preset = Some(p);
    used.attrs.insert("vlan".into(), "210".into());
    assert!(app.exec(Command::AddLink { link: used }));
    let initial = labels(&mut app);
    assert!(initial.contains_key("管理系"));
    assert!(
        !initial.contains_key("VLAN 210"),
        "only the selected setting remains visible"
    );
    assert!(
        initial.contains_key("L3 スイッチ"),
        "leave room to choose equipment while wiring: {initial:?}"
    );
    assert!(initial.contains_key("論理配線"));
    let mut preset = app.edit().doc().preset(p).unwrap().clone();
    preset.attrs.insert("vlan".into(), "200".into());
    assert!(app.exec(Command::UpdatePreset {
        preset,
        confirm: true
    }));
    let after = labels(&mut app);
    assert!(
        after
            .keys()
            .any(|k| k.contains("管理系") && k.contains("200")),
        "{after:?}"
    );
    assert!(
        after
            .iter()
            .any(|(k, y)| k.contains("200") && *y > after["論理配線"]),
        "the narrow picker keeps the selected ID legible"
    );
    assert!(!after.contains_key("VLAN 210"));
    assert_eq!(after["機器を置く"], initial["機器を置く"]);
}

#[test]
fn long_document_titles_leave_room_for_every_header_action() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    let mut problems = Vec::new();
    for readonly in [true, false] {
        let dir = tempdir().unwrap();
        let path = dir
            .path()
            .join("本社と支店のサーバーとWAN回線の構成図・ラック配置・検証用・更新用.ncad");
        app.ws = Workspace::default();
        if readonly {
            app.ws.path = Some(path);
        } else {
            app.ws.save_as(&path, None).unwrap();
            app.exec(Command::AddShape {
                shape: Shape::new(Kind::Rectangle, "A", rect(5, 5, 8, 4)),
            });
        }
        for w in [
            900., 940., 999., 1000., 1010., 1054., 1055., 1129., 1130., 1149., 1150., 1250., 1359.,
            1360., 1366., 1399., 1400., 1440., 1550., 1920.,
        ] {
            let size = vec2(w, 740.);
            for _ in 0..2 {
                draw_ui_size(&mut app, &ctx, size, vec![]);
            }
            let out = draw_ui_size(&mut app, &ctx, size, vec![]);
            let x = |label| control(&out, label, |p| p.y < 52.).x;
            let gap = x("NW定義") - x("論理構成図");
            let right = w - x("凡例を挿入");
            if gap < 110. || right < 40. {
                problems.push((readonly, w, gap, right));
            }
        }
    }
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn physical_palette_orders_speeds_and_switches_and_jumps_to_storage() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = example_app();
    app.prefs.mode = Mode::Physical;
    let left = |p: Pos2| p.x < 240. && p.y > 95.;
    click_label(&mut app, &ctx, "指定なし", left);
    let pos: Vec<_> = [
        "1GbE", "10GbE", "25GbE", "40GbE", "100GbE", "200GbE", "400GbE", "800GbE",
    ]
    .iter()
    .map(|name| label_position(&mut app, &ctx, name, left))
    .collect();
    for pair in pos.windows(2) {
        assert!(pair[0].y < pair[1].y);
    }
    click_label(&mut app, &ctx, "指定なし", left);
    let switches: Vec<_> = [
        "スイッチ",
        "24ポートスイッチ",
        "48ポートスイッチ",
        "PoE スイッチ",
        "モジュール式スイッチ",
    ]
    .iter()
    .map(|name| label_position(&mut app, &ctx, name, left))
    .collect();
    assert!(switches.windows(2).all(|p| p[0].y < p[1].y));
    click_label(&mut app, &ctx, "種類で探す", left);
    click_label(&mut app, &ctx, "ストレージ機器", |p| {
        p.x < 440. && p.y > 120.
    });
    click_label(&mut app, &ctx, "IP ストレージ", left);
    assert!(
        matches!(app.tool,Tool::Part(id) if app.catalog.all.get(id).unwrap().drawing.shapes.len()==3)
    );
    assert!(app.sheet().empty());
}

#[test]
fn narrow_palette_keeps_inventory_access_and_at_least_four_devices_visible() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    app.prefs.mode = Mode::Physical;
    let size = vec2(900., 600.);
    for _ in 0..4 {
        draw_ui_size(&mut app, &ctx, size, vec![]);
    }
    let out = draw_ui_size(&mut app, &ctx, size, vec![]);
    let list = control(&out, "一覧", |p| p.y < 95.);
    assert!(list.x > 670. && list.x < 865.);
    for name in [
        "線を引く",
        "分岐配線",
        "指定なし",
        "スイッチ",
        "24ポートスイッチ",
        "48ポートスイッチ",
        "PoE スイッチ",
    ] {
        control(&out, name, |p| p.x < 196. && p.y > 95. && p.y < 524.);
    }
}

#[test]
fn custom_icons_are_beside_the_import_controls_and_not_in_the_favorites_menu() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    app.prefs.mode = Mode::Rough;
    option_action(&mut app, &ctx, "マイ部品");
    let left = |p: Pos2| p.x < 255. && p.y > 115.;
    label_position(&mut app, &ctx, "部品を取り込む…", left);
    label_position(&mut app, &ctx, "SVG アイコンを追加…", left);
    assert!(app.sheet().empty());
}

#[test]
fn drawings_open_the_inspector_on_selection_without_rescaling_or_hiding_the_target() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    let item = Shape::new(Kind::Device, "SV-01", rect(39, 2, 8, 3));
    let id = item.id;
    let bounds = item.bounds;
    app.exec(Command::AddShape { shape: item });
    let before = app.edit().snapshot();
    let draw = |app: &mut App| draw_ui(app, &ctx, vec![]);
    draw(&mut app);
    let m = app.view.map.unwrap();
    assert!(!app.view.inspector_open);
    click(&mut app, &ctx, m.point(bounds.center()));
    for _ in 0..24 {
        draw(&mut app);
    }
    let narrow = app.view.map.unwrap();
    assert_eq!(app.single(), Some(id));
    assert!(app.view.inspector_open && narrow.zone.width() < m.zone.width());
    assert_eq!(narrow.zoom, m.zoom);
    assert_eq!(narrow.point(pt(0, 0)).y, m.point(pt(0, 0)).y);
    assert!(narrow.zone.contains_rect(narrow.rect(bounds.into())));
    click(&mut app, &ctx, narrow.zone.center());
    draw(&mut app);
    assert!(!app.view.inspector_open);
    assert_eq!(app.view.map.unwrap().zone, m.zone);
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Num1, eg::Modifiers::CTRL)],
    );
    assert!(app.view.inspector_open);
    control(&draw(&mut app), "セルの内容", |p| p.x > 1100.);
    app.toggle_inspector();
    draw(&mut app);
    assert!(!app.view.inspector_open && app.prefs.right);
    app.switch_mode(&ctx, Mode::Table);
    control(&draw(&mut app), "セルの内容", |p| p.x > 1100.);
    app.switch_mode(&ctx, Mode::Logical);
    draw(&mut app);
    assert!(!app.view.inspector_open);
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn the_second_click_near_the_right_edge_edits_the_drawing_not_the_panel() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    let item = Shape::new(Kind::Device, "SV-01", rect(38, 2, 9, 4));
    let id = item.id;
    app.exec(Command::AddShape { shape: item });
    draw_ui(&mut app, &ctx, vec![]);
    let m = app.view.map.unwrap();
    let point = m.point(pt(43, 4));
    click(&mut app, &ctx, point);
    draw_ui(&mut app, &ctx, vec![]);
    assert!(!app.view.inspector_open);
    click(&mut app, &ctx, point);
    for _ in 0..24 {
        draw_ui(&mut app, &ctx, vec![]);
    }
    assert_eq!(app.view.inline.as_ref().unwrap().target, Target::Object(id));
    assert_eq!(app.view.map.unwrap().zone, m.zone);
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Escape, eg::Modifiers::NONE)],
    );
    draw_ui(&mut app, &ctx, vec![]);
    assert!(app.view.inspector_open);
    assert_eq!(app.sheet().shape(id).unwrap().name, "SV-01");
}

#[test]
fn narrow_inspector_prioritizes_the_selected_switch_and_hides_blank_cell_options() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    app.prefs.mode = Mode::Physical;
    let size = vec2(900., 600.);
    let show = |app: &mut App| {
        for _ in 0..5 {
            draw_ui_size(app, &ctx, size, vec![]);
        }
        draw_ui_size(app, &ctx, size, vec![])
    };
    let right = |p: Pos2| p.x > 676. && p.y > 95. && p.y < 533.;
    let out = show(&mut app);
    assert_eq!(app.view.map.unwrap().zone.right(), size.x);
    let labels = |out: &eg::FullOutput| {
        out.shapes
            .iter()
            .filter_map(|s| {
                if let eg::Shape::Text(t) = &s.shape
                    && s.clip_rect.contains(t.pos + t.galley.size() * 0.5)
                    && right(t.pos + t.galley.size() * 0.5)
                {
                    Some(t.galley.text().to_owned())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
    };
    assert!(
        !labels(&out)
            .iter()
            .any(|t| matches!(t.as_str(), "セルの内容" | "文字と書式を消去" | "セルを結合"))
    );
    app.proceed(Next::Sample);
    let s = app
        .sheet()
        .shapes
        .iter()
        .find(|s| !s.ports.is_empty())
        .unwrap();
    let (id, last) = (s.id, s.ports.last().unwrap().name.clone());
    app.objects(vec![id], None);
    let out = show(&mut app);
    for label in [
        "空き 3 / 8",
        "ポートを追加",
        "部品を追加",
        "接続する",
        &last,
    ] {
        control(&out, label, right);
    }
    assert!(
        labels(&out)
            .iter()
            .all(|t| !matches!(t.as_str(), "機器" | "内部部品  0" | "＋ 追加"))
    );
    assert!(size.x - app.view.map.unwrap().zone.right() <= 230.);
}

#[test]
fn wire_inspector_has_one_action_per_end_and_no_trunk_button_on_plain_sas() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    app.prefs.mode = Mode::Physical;
    app.ws = Workspace::from_example("sas").unwrap();
    let wire = app.sheet().links[0].id;
    app.objects(vec![wire], None);
    let before = app.edit().snapshot();
    for _ in 0..4 {
        draw_ui(&mut app, &ctx, vec![]);
    }
    let out = draw_ui(&mut app, &ctx, vec![]);
    let labels: Vec<_> = out
        .shapes
        .iter()
        .filter_map(|s| {
            if let eg::Shape::Text(t) = &s.shape
                && t.pos.x > 1150.
                && s.clip_rect.contains(t.pos + t.galley.size() * 0.5)
            {
                Some(t.galley.text())
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        labels.iter().filter(|t| **t == "変更").count(),
        2,
        "{labels:?}"
    );
    let positions: Vec<_> = out
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            eg::Shape::Text(t) if t.pos.x > 1150. && t.galley.text() == "変更" => Some(t.pos.x),
            _ => None,
        })
        .collect();
    assert!((positions[0] - positions[1]).abs() <= 1., "{positions:?}");
    assert!(!labels.contains(&"トランクを設定…"));
    assert!(labels.contains(&"SAS"));
    assert_eq!(app.edit().snapshot(), before);
}

#[test]
fn shared_ribbon_actions_do_not_move_when_switching_tabs() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    for width in [900., 1055., 1170., 1440.] {
        let mut fixed = None;
        for mode in [Mode::Table, Mode::Rough, Mode::Physical, Mode::Logical] {
            app.switch_mode(&ctx, mode);
            let draw = |a: &mut App| draw_ui_size(a, &ctx, vec2(width, 670.), vec![]);
            draw(&mut app);
            let out = draw(&mut app);
            let at = [
                "ファイル",
                "ホーム",
                "汎用",
                "物理構成図",
                "論理構成図",
                "セル選択",
                "オブジェクト選択",
                "文字",
                "凡例を挿入",
                if width < 1120. {
                    "一覧"
                } else {
                    "コンポーネント一覧"
                },
                "NW定義",
                render::FONT,
                "14",
                "B",
                "I",
                "U",
            ]
            .map(|name| control(&out, name, |p| p.y < 95.));
            assert!(at[..5].windows(2).all(|p| p[0].x < p[1].x));
            assert_eq!(*fixed.get_or_insert(at), at, "{width} {mode:?}");
        }
    }
}

#[test]
fn home_border_menu_shows_a_different_grid_for_each_edge_and_applies_the_choice() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    app.switch_mode(&ctx, Mode::Table);
    app.cell(pt(1, 1), false);
    app.cell(pt(3, 3), true);
    click_label(&mut app, &ctx, "罫線", |p| p.y < 95.);
    let pos = label_position(&mut app, &ctx, "下罫線", |p| p.y > 95.);
    let out = draw_ui(&mut app, &ctx, vec![]);
    let mut patterns = std::collections::HashSet::new();
    for (_, label) in menus::BORDERS {
        let text = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                eg::Shape::Text(t) if t.galley.text() == *label && t.pos.y > 90. => Some(t),
                _ => None,
            })
            .unwrap();
        let anchor = text.pos + vec2(0., text.galley.size().y * 0.5);
        let mut lines = vec![];
        for s in &out.shapes {
            if let eg::Shape::LineSegment { points, stroke } = &s.shape {
                let p = points[0] - anchor;
                let q = points[1] - anchor;
                if p.x < 0.
                    && p.x >= -30.
                    && p.y.abs() <= 11.
                    && q.y.abs() <= 11.
                    && stroke.width >= 1.4
                {
                    lines.push([
                        p.x.round() as i32,
                        p.y.round() as i32,
                        q.x.round() as i32,
                        q.y.round() as i32,
                    ]);
                }
            }
        }
        assert!(
            !lines.is_empty() && patterns.insert(lines),
            "{label} needs a distinct border preview"
        );
    }
    click(&mut app, &ctx, pos);
    assert_eq!(app.sheet().cell(pt(2, 3)).unwrap().style.borders, Some(4));
    assert_eq!(
        app.sheet()
            .cell(pt(2, 2))
            .and_then(|c| c.style.borders)
            .unwrap_or(0),
        0
    );
    app.history(false);
    assert!(app.sheet().cells.is_empty());
}

#[test]
fn inspector_keeps_horizontal_and_vertical_alignment_on_one_row() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    app.switch_mode(&ctx, Mode::Table);
    app.cell(pt(1, 1), false);
    for _ in 0..3 {
        draw_ui(&mut app, &ctx, vec![]);
    }
    let out = draw_ui(&mut app, &ctx, vec![]);
    let zone = app.view.map.unwrap().zone;
    let wrap = control(&out, "折り返し", |p| p.x > zone.right());
    let y = wrap.y - 34.;
    // Click the last item of each three-icon alignment group.
    let width = ctx.content_rect().width() - zone.right() - 28.;
    for end in [0.5, 1.] {
        click(
            &mut app,
            &ctx,
            pos2(zone.right() + 14. + width * (end - 1. / 12.), y),
        );
    }
    let s = &app.sheet().cell(pt(1, 1)).unwrap().style;
    assert_eq!(s.align, Some(Align::Right));
    assert_eq!(s.vertical, Some(Vertical::Bottom));
    app.history(false);
    assert_eq!(app.current_style().align, Some(Align::Right));
    assert_eq!(app.current_style().vertical, None);
}

#[test]
fn a_cell_range_has_the_same_formatting_anchor_in_each_mode() {
    let ctx = Context::default();
    install(&ctx);
    for w in [900., 975., 1055., 1110., 1111., 1250., 1440.] {
        let mut app = App::default();
        let mut previous = None;
        for mode in [Mode::Table, Mode::Rough, Mode::Logical, Mode::Physical] {
            app.switch_mode(&ctx, mode);
            app.cell(pt(2, 3), false);
            app.cell(pt(5, 8), true);
            let draw = |a: &mut App| draw_ui_size(a, &ctx, vec2(w, 660.), vec![]);
            for _ in 0..3 {
                draw(&mut app);
            }
            let output = draw(&mut app);
            let row = |p: Pos2| (54.0..94.).contains(&p.y);
            let positions = [
                "14",
                "B",
                if w < 1120. {
                    "一覧"
                } else {
                    "コンポーネント一覧"
                },
            ]
            .map(|name| control(&output, name, row));
            assert_eq!(
                *previous.get_or_insert(positions),
                positions,
                "{mode:?} at width {w}"
            );
            assert!(positions[2].x < w - 55.);
            control(&output, "基本図形", |p| p.y > 96. && p.x < 240.);
        }
    }
}
#[test]
fn compact_network_rows_show_both_vlan_numbers_with_their_subnets() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    app.switch_mode(&ctx, Mode::Logical);
    for (x, vlan, subnet) in [(1, "100", "198.51.100.0/24"), (10, "200", "203.0.113.0/24")] {
        let mut preset = net_fixture::network("管理系");
        preset.attrs = [
            ("vlan".into(), vlan.into()),
            ("subnet".into(), subnet.into()),
        ]
        .into();
        let id = preset.id;
        assert!(app.exec(Command::AddPreset { preset }));
        app.start_connection(id);
        app.connect(
            Endpoint::free(x, 3),
            Endpoint::free(x, 7),
            PathMode::Orthogonal,
        );
    }
    // Opening the picker keeps the drawing pane in place.
    app.cancel();
    let draw = |app: &mut App| draw_ui_size(app, &ctx, vec2(900., 600.), vec![]);
    for _ in 0..8 {
        draw(&mut app);
    }
    let out = draw(&mut app);
    let at = control(&out, "指定なし", |p| p.x < 196.);
    draw_ui_size(
        &mut app,
        &ctx,
        vec2(900., 600.),
        vec![eg::Event::PointerMoved(at), pointer(at, true)],
    );
    draw_ui_size(&mut app, &ctx, vec2(900., 600.), vec![pointer(at, false)]);
    for _ in 0..4 {
        draw(&mut app);
    }
    let out = draw(&mut app);
    for item in [
        "VLAN 100",
        "198.51.100.0/24",
        "VLAN 200",
        "203.0.113.0/24",
        "機器を置く",
    ] {
        control(&out, item, |p| p.x < 280. && p.y < 533.);
    }
}

#[test]
fn home_row_and_column_menu_targets_the_range_and_never_a_stale_cell() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    app.switch_mode(&ctx, Mode::Table);
    let item = Shape::new(Kind::Rectangle, "", rect(1, 1, 3, 3));
    let id = item.id;
    app.exec(Command::AddShape { shape: item });
    app.objects(vec![id], None);
    let open = |app: &mut App, at| {
        for _ in 0..3 {
            draw_ui(app, &ctx, vec![]);
        }
        let pos = app.view.map.unwrap().point(at) + vec2(6., 6.);
        let button = |pressed| eg::Event::PointerButton {
            pos,
            button: eg::PointerButton::Secondary,
            pressed,
            modifiers: Default::default(),
        };
        draw_ui(app, &ctx, vec![eg::Event::PointerMoved(pos), button(true)]);
        draw_ui(app, &ctx, vec![button(false)]);
        draw_ui(app, &ctx, vec![])
    };
    let out = open(&mut app, pt(2, 2));
    assert!(
        !out.shapes
            .iter()
            .any(|s| matches!(&s.shape,eg::Shape::Text(t) if t.galley.text()=="列を削除…"))
    );
    assert!(app.dialog.is_none());
    draw_ui(
        &mut app,
        &ctx,
        vec![pressed(eg::Key::Escape, Default::default())],
    );
    app.cell(pt(2, 5), false);
    app.cell(pt(3, 8), true);
    open(&mut app, pt(2, 6));
    click_label(&mut app, &ctx, "列を削除…", |_| true);
    assert!(matches!(
        app.dialog,
        Some(Dialog::Space(Axis::Column, 2, -2))
    ));
    assert!(app.sheet().shape(id).is_ok());
}

#[test]
fn compact_purpose_menu_can_scroll_to_the_last_saved_name_and_apply_it() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    app.switch_mode(&ctx, Mode::Logical);
    app.start_connection(None);
    for i in 1..=32 {
        let preset = Preset {
            id: Id::new_v4(),
            category: Category::Network,
            name: format!("拠点 {i:02}"),
            ..Default::default()
        };
        assert!(app.exec(Command::AddPreset { preset }));
    }
    let draw = |app: &mut App, events| draw_ui_size(app, &ctx, vec2(900., 600.), events);
    let press = |app: &mut App, at| {
        draw(app, vec![eg::Event::PointerMoved(at), pointer(at, true)]);
        draw(app, vec![pointer(at, false)]);
    };
    draw(&mut app, vec![]);
    let out = draw(&mut app, vec![]);
    let at = control(&out, "指定なし", |p| p.x < 200.);
    press(&mut app, at);
    for _ in 0..4 {
        draw(&mut app, vec![]);
    }
    let first = control(&draw(&mut app, vec![]), "拠点 01", |_| true);
    let over = first + vec2(25., 12.);
    for _ in 0..8 {
        draw(
            &mut app,
            vec![
                eg::Event::PointerMoved(over),
                eg::Event::MouseWheel {
                    unit: eg::MouseWheelUnit::Point,
                    delta: vec2(0., -200.),
                    modifiers: Default::default(),
                },
            ],
        );
    }
    for _ in 0..16 {
        draw(&mut app, vec![]);
    }
    let last = control(&draw(&mut app, vec![]), "拠点 32", |p| {
        p.x < 300. && p.y < 590.
    });
    press(&mut app, last);
    draw(&mut app, vec![]);
    assert_eq!(
        app.active_wiring().map(|p| p.name.as_str()),
        Some("拠点 32")
    );
    assert!(app.sheet().links.is_empty());
}

#[test]
fn hovering_the_legend_button_previews_the_sheet_and_keeps_all_rows_for_insertion() {
    let ctx = Context::default();
    install(&ctx);
    ctx.style_mut(|style| style.interaction.tooltip_delay = 0.);
    let mut app = App::default();
    app.switch_mode(&ctx, Mode::Logical);
    app.start_connection(None);
    for i in 1..=8 {
        let mut preset = net_fixture::network("管理系");
        preset.attrs.insert("vlan".into(), (100 + i).to_string());
        let id = preset.id;
        assert!(app.exec(Command::AddPreset { preset }));
        app.start_connection(id);
        app.connect(
            Endpoint::free(1, i),
            Endpoint::free(6, i),
            PathMode::Orthogonal,
        );
    }
    app.use_tool(Tool::Select);
    let before = app.edit().snapshot();
    let draw = |app: &mut App, events| draw_ui_size(app, &ctx, vec2(900., 600.), events);
    let button = control(&draw(&mut app, vec![]), "凡例を挿入", |p| p.y < 54.);
    draw(&mut app, vec![eg::Event::PointerMoved(button)]);
    for _ in 0..12 {
        draw(&mut app, vec![]);
    }
    let preview = draw(&mut app, vec![]);
    for label in [
        "このシートの凡例　8 件",
        "ほか 2 件",
        "クリックして項目と並び方を選べます。",
    ] {
        control(&preview, label, |p| p.x > 450. && p.y < 596.);
    }
    assert!(app.dialog.is_none());
    assert_eq!(*before, *app.edit().doc());
    draw(&mut app, vec![pointer(button, true)]);
    draw(&mut app, vec![pointer(button, false)]);
    let Some(Dialog::Legend(draft)) = &app.dialog else {
        panic!("open legend")
    };
    assert_eq!(draft.entries(), before.legend_candidates(app.sheet(), &[]));
    assert_eq!(draft.entries().len(), 8);
    assert_eq!(*before, *app.edit().doc());
}

#[test]
fn rough_icon_search_stays_in_place_at_minimum_window_size() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    app.switch_mode(&ctx, Mode::Rough);
    let mut s = Shape::new(Kind::Icon, "拠点間回線", rect(5, 4, 6, 5));
    s.icon = "cloud".into();
    assert!(app.exec(Command::AddShape { shape: s.clone() }));
    app.objects(vec![s.id], None);
    let draw = |app: &mut App, events| draw_ui_size(app, &ctx, vec2(900., 600.), events);
    let visible = |app: &mut App, label| {
        for _ in 0..5 {
            draw(app, vec![]);
        }
        control(&draw(app, vec![]), label, |p| p.x > 630. && p.y > 90.)
    };
    let click = |app: &mut App, p| {
        draw(app, vec![eg::Event::PointerMoved(p), pointer(p, true)]);
        draw(app, vec![pointer(p, false)]);
    };
    let button = visible(&mut app, "クラウド");
    click(&mut app, button);
    let field = visible(&mut app, "アイコンを検索");
    draw(&mut app, vec![eg::Event::Text("MPLS".into())]);
    let filtered = visible(&mut app, "MPLS");
    assert!(
        (field.y - filtered.y).abs() < 2.,
        "field moved from {field} to {filtered}"
    );
    let item = visible(&mut app, "閉域網");
    assert!(item.y < 590.);
    click(&mut app, item);
    s.icon = "private-wan".into();
    assert_eq!(app.sheet().shape(s.id).unwrap(), &s);
}

#[test]
fn more_products_do_not_consume_list_height_and_the_last_is_searchable_at_900px() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    app.switch_mode(&ctx, Mode::Table);
    let draw = |app: &mut App, events| draw_ui_size(app, &ctx, vec2(900., 600.), events);
    let button = |app: &mut App, label| {
        for _ in 0..4 {
            draw(app, vec![]);
        }
        control(&draw(app, vec![]), label, |p| p.x < 240. && p.y > 100.)
    };
    let click = |app: &mut App, p| {
        draw(app, vec![eg::Event::PointerMoved(p), pointer(p, true)]);
        draw(app, vec![pointer(p, false)]);
    };
    let at = button(&mut app, "冗長ネットワーク");
    let id = app
        .catalog
        .generic()
        .iter()
        .find(|p| p.name() == "拠点間 VPN")
        .unwrap()
        .id();
    for name in [
        "Test A1", "Test A2", "Test A3", "Test A4", "Test A5", "Test A6", "Test A7", "Test A8",
        "Test A9", "Test B1", "Test B2", "Test B3", "Test B4", "Test B5", "Test B6", "Test B7",
        "Test B8",
    ] {
        app.catalog.products.push(parts::ProductLibrary {
            name,
            members: vec![id],
        });
    }
    assert_eq!(at, button(&mut app, "冗長ネットワーク"));
    let picker = button(&mut app, "製品");
    click(&mut app, picker);
    button(&mut app, "製品名で検索");
    draw(&mut app, vec![eg::Event::Text("Ｔｅｓｔ　Ｂ８".into())]);
    let option = button(&mut app, "B8");
    assert!(option.y < 590.);
    click(&mut app, option);
    assert_eq!(
        app.lib.home.templates.product,
        ProductFilter::Product("Test B8")
    );
    button(&mut app, "拠点間 VPN");
    assert!(app.sheet().empty());
}

#[test]
fn home_reuses_tools_and_leaves_row_operations_in_the_context_menu() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    let draw = |app: &mut App, events| draw_ui_size(app, &ctx, vec2(900., 600.), events);
    app.switch_mode(&ctx, Mode::Table);
    app.prefs.favorites.push("shape/Rectangle".into());
    let at = pt(3, 4);
    app.cell(at, false);
    app.header = Some(Axis::Row);
    for _ in 0..3 {
        draw(&mut app, vec![]);
    }
    let out = draw(&mut app, vec![]);
    for label in ["基本図形", "お気に入り", "構成テンプレート", "矩形", "物理"]
    {
        control(&out, label, |p| p.x < 196. && p.y > 95.);
    }
    assert!(!out.shapes.iter().any(|s|
        matches!(&s.shape, eg::Shape::Text(t) if matches!(t.galley.text(),"行と列"|"セルの編集"|"行を挿入"|"行を削除"|"列を挿入"|"列を削除"))));
    app.cell(at, false);
    let map = app.view.map.unwrap();
    let pos = map.point(at) + vec2(10., 10.);
    let right = |pressed| eg::Event::PointerButton {
        pos,
        button: eg::PointerButton::Secondary,
        pressed,
        modifiers: Default::default(),
    };
    draw(&mut app, vec![eg::Event::PointerMoved(pos), right(true)]);
    draw(&mut app, vec![right(false)]);
    for _ in 0..3 {
        draw(&mut app, vec![]);
    }
    let out = draw(&mut app, vec![]);
    for label in [
        "文字を編集",
        "形式を選択して貼り付け…",
        "行を挿入…",
        "行を削除…",
        "列を挿入…",
        "列を削除…",
        "文字と書式を消去",
    ] {
        let at = control(&out, label, |_| true);
        assert!((12.0..=588.0).contains(&at.y), "{label} at {at:?}");
    }
}

#[test]
fn cell_pointer_distinguishes_selecting_filling_and_drawing() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    for mode in [Mode::Table, Mode::Rough, Mode::Physical, Mode::Logical] {
        app.switch_mode(&ctx, mode);
        app.cell(pt(3, 4), false);
        for _ in 0..3 {
            draw_ui(&mut app, &ctx, vec![]);
        }
        let map = app.view.map.unwrap();
        let cursor = |app: &mut App, p| {
            draw_ui(app, &ctx, vec![eg::Event::PointerMoved(p)])
                .platform_output
                .cursor_icon
        };
        let blank = map.zone.center();
        assert_eq!(cursor(&mut app, blank), eg::CursorIcon::Default);
        assert_eq!(
            cursor(&mut app, map.point(pt(4, 5))),
            eg::CursorIcon::Crosshair
        );
        app.use_tool(Tool::Draw(Kind::Rectangle));
        assert_eq!(cursor(&mut app, blank), eg::CursorIcon::Crosshair);
    }
}

#[test]
fn inspector_formats_both_ends_in_place_without_font_or_definition_sections() {
    let ctx = Context::default();
    install(&ctx);
    for mode in [Mode::Physical, Mode::Logical, Mode::Rough] {
        let mut app = App::default();
        app.switch_mode(&ctx, mode);
        let mut link = Link::new(Endpoint::free(3, 3), Endpoint::free(9, 8));
        if mode != Mode::Physical {
            link.relation = Relation::Network;
        }
        let id = link.id;
        assert!(app.exec(Command::AddLink { link }));
        app.objects(vec![id], None);
        let right = |p: Pos2| p.x > 1150.;
        let start = label_position(&mut app, &ctx, "始点", right);
        let end = label_position(&mut app, &ctx, "終点", right);
        let out = draw_ui(&mut app, &ctx, vec![]);
        for label in ["線の書式", "線の色", "線幅", "カギ線"] {
            control(&out, label, right);
        }
        for label in [
            "文字と線",
            "線の詳細",
            "終点に矢印",
            "定義と凡例",
            "備考と凡例の説明",
            "文字色",
            "B",
            "I",
            "U",
        ] {
            assert!(!out.shapes.iter().any(|s| matches!(&s.shape,eg::Shape::Text(t) if t.galley.text()==label && (right(t.pos)||t.pos.y<96.))),"{label}");
        }
        click(&mut app, &ctx, start + vec2(100., 0.));
        click(&mut app, &ctx, end + vec2(67., 0.));
        let get = |app: &App| app.sheet().link(id).unwrap().style.markers(false);
        assert_eq!(
            get(&app).map(|m| m.kind),
            [MarkerKind::Circle, MarkerKind::Arrow]
        );
        assert_eq!(start, label_position(&mut app, &ctx, "始点", right));
        assert_eq!(end, label_position(&mut app, &ctx, "終点", right));
        click_label(&mut app, &ctx, "中", |p| {
            right(p) && (p.y - start.y).abs() < 10.
        });
        click_label(&mut app, &ctx, "大", right);
        assert_eq!(
            get(&app).map(|m| m.size),
            [MarkerSize::Large, MarkerSize::Medium]
        );
        let doc = storage::decode(&storage::encode(app.edit().doc()).unwrap()).unwrap();
        assert_eq!(&doc, app.edit().doc());
        app.history(false);
        assert_eq!(get(&app)[0].size, MarkerSize::Medium);
    }
}

#[test]
fn grabbing_a_large_circle_on_a_device_moves_the_end_not_the_segment() {
    let mut app = App::default();
    let ctx = Context::default();
    install(&ctx);
    let device = Shape::new(Kind::Device, "Router", rect(2, 2, 8, 4));
    let mut link = Link::new(
        Endpoint::Anchor {
            shape: device.id,
            side: Side::Right,
            offset: 2,
        },
        Endpoint::free(20, 4),
    );
    let id = link.id;
    link.style.start_marker = Some(LineMarker {
        kind: MarkerKind::Circle,
        size: MarkerSize::Large,
    });
    link.style.width = Some(6);
    assert!(app.batch(vec![
        Command::AddShape { shape: device },
        Command::AddLink { link }
    ]));
    app.objects(vec![id], None);
    app.prefs.zoom = 1.5;
    for _ in 0..3 {
        draw_ui(&mut app, &ctx, vec![]);
    }
    let m = app.view.map.unwrap();
    let scene = app.scene();
    let item = scene.items.iter().find(|x| x.id == id).unwrap();
    let (x, y) = item
        .parts
        .iter()
        .find_map(|p| p.circle_center(true))
        .unwrap();
    let at = m.xy(x, y);
    assert!(at.distance(m.point(pt(10, 4))) > 7.);
    for pos in [at, m.point(pt(10, 4))] {
        assert_eq!(
            m.hit(app.sheet(), &scene, &[id], pos),
            canvas::Hit::End(id, true)
        );
    }
}
#[test]
fn definition_review_keeps_short_and_long_values_under_their_headings() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    app.new_definition(&ctx, Category::Network);
    let Some(Dialog::Networks(t)) = &mut app.dialog else {
        panic!()
    };
    t.review = vec![
        [
            "Sheet1（2件）".into(),
            "管理系  VLAN 100  198.51.100.0/24".into(),
            "管理系  VLAN 110  198.51.100.0/24".into(),
        ],
        ["新規登録".into(), "—".into(), "監視  VLAN 300".into()],
    ];
    for size in [vec2(900., 600.), vec2(1440., 900.)] {
        for _ in 0..8 {
            draw_ui_size(&mut app, &ctx, size, vec![]);
        }
        let out = draw_ui_size(&mut app, &ctx, size, vec![]);
        let left = |name: &str| {
            out.shapes
                .iter()
                .find_map(|s| {
                    if let eg::Shape::Text(t) = &s.shape
                        && t.galley.text() == name
                        && s.clip_rect.contains(t.pos)
                    {
                        Some(t.pos.x)
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| panic!("missing {name}"))
        };
        let columns = ["変更対象", "変更前", "変更後"].map(left);
        assert!(
            columns[1] - columns[0] > 125. && columns[2] - columns[1] > 240.,
            "{columns:?}"
        );
        let Some(Dialog::Networks(t)) = &app.dialog else {
            panic!()
        };
        for row in &t.review {
            for (name, x) in row.iter().zip(columns) {
                assert!((left(name) - x).abs() < 2., "{name}");
            }
        }
    }
}

#[test]
fn at_minimum_size_the_last_network_row_stays_visible_and_the_header_and_submit_are_reachable() {
    let ctx = Context::default();
    install(&ctx);
    let mut app = App::default();
    let paint = |app: &mut App, events| draw_ui_size(app, &ctx, vec2(900., 600.), events);
    let click = |app: &mut App, pos| {
        paint(app, vec![eg::Event::PointerMoved(pos), pointer(pos, true)]);
        paint(app, vec![pointer(pos, false)]);
    };
    app.new_definition(&ctx, Category::Network);
    let before = app.edit().snapshot();
    let mut fields = None;
    for i in 0..12 {
        for _ in 0..18 {
            paint(&mut app, vec![]);
        }
        let vlan = format!("{}", 130 + i);
        paint(&mut app, vec![eg::Event::Text(vlan.clone())]);
        let out = paint(&mut app, vec![]);
        let title = control(&out, "VLAN ID", |p| p.x > 40.);
        let add = control(&out, "＋ 行を追加", |_| true);
        let last = control(&out, &vlan, |p| {
            p.x > 40. && p.x < 230. && p.y > title.y && p.y < add.y
        });
        let labels = ["VLAN ID", "用途", "サブネット", "線の色", "線種"]
            .map(|l| control(&out, l, |p| p.x > 40.).x);
        assert_eq!(*fields.get_or_insert(labels), labels, "{i}");
        assert!(last.y > title.y + 15. && last.y < add.y - 12.);
        let submit = control(
            &out,
            &if i == 0 {
                "登録".to_owned()
            } else {
                format!("{}件を登録", i + 1)
            },
            |_| true,
        );
        assert!(submit.x < 865. && submit.y < 595.);
        if i == 11 {
            click(&mut app, submit);
        } else {
            click(&mut app, add);
        }
    }
    assert!(app.dialog.is_none());
    assert_eq!(app.edit().doc().presets.len(), before.presets.len() + 12);
    app.history(false);
    assert_eq!(app.edit().snapshot(), before);
}
