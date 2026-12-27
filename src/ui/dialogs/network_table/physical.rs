//! Input suggestions are ephemeral. Only an explicit choice edits the draft.
use super::*;

const GROUPS: &[(&str, &[&str])] = &[
    (
        "Ethernet",
        &[
            "100Mbps", "1GbE", "2.5GbE", "5GbE", "10GbE", "25GbE", "40GbE", "50GbE", "100GbE",
            "200GbE", "400GbE", "800GbE",
        ],
    ),
    (
        "Fibre Channel (FC)",
        &["8GFC", "16GFC", "32GFC", "64GFC", "128GFC"],
    ),
    ("InfiniBand (IB)", &["FDR", "EDR", "HDR", "NDR", "XDR"]),
    ("SAS", &["6G SAS", "12G SAS", "24G SAS"]),
    ("無線", &["Wi-Fi", "LTE", "5G"]),
];
const MEDIA: &[&str] = &["銅線", "MMF", "SMF", "DAC", "AOC"];

#[derive(Clone, Default)]
struct Picker {
    query: String,
    group: Option<usize>,
}

fn option(ui: &mut Ui, name: &str, detail: &str, selected: bool, reveal: bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 27.), eg::Sense::click());
    let r = r.on_hover_cursor(eg::CursorIcon::PointingHand);
    r.widget_info(|| {
        eg::WidgetInfo::selected(
            eg::WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            name,
        )
    });
    let painter = ui.painter();
    if let Some(fill) = control_fill(&r, selected) {
        painter.rect_filled(rect, 4., fill);
    }
    focus_ring(painter, &r);
    painter.text(
        rect.left_center() + vec2(27., 0.),
        eg::Align2::LEFT_CENTER,
        name,
        eg::FontId::proportional(13.),
        if selected { ACCENT } else { INK },
    );
    if !detail.is_empty() {
        painter.text(
            rect.right_center() - vec2(9., 0.),
            eg::Align2::RIGHT_CENTER,
            detail,
            eg::FontId::proportional(12.),
            MUTED,
        );
    }
    if selected {
        let tip = r.rect.left_center() + vec2(13., 2.);
        let stroke = (1.8, ACCENT);
        ui.painter().line_segment([tip - vec2(4., 3.), tip], stroke);
        ui.painter()
            .line_segment([tip, tip + vec2(6., -7.)], stroke);
        if reveal {
            r.scroll_to_me_animation(None, eg::style::ScrollAnimation::none());
        }
    }
    r.clicked()
}

fn choices(
    ui: &mut Ui,
    state: &mut Picker,
    current: &str,
    speed: bool,
    reveal: bool,
    height: f32,
    above: bool,
) -> Option<String> {
    let mut chosen = None;
    let input = ui.id().with("search");
    let (response, change) = forms::live_field(
        ui,
        input,
        &state.query,
        ui.available_width(),
        "検索または直接入力",
    );
    if reveal {
        response.request_focus();
    }
    if let Some(text) = change {
        state.query = text;
    }
    let query = state.query.trim();
    let filter = geometry::halfwidth_digits(query).to_lowercase();
    let composing = forms::composing(ui.ctx());
    if !filter.is_empty()
        && ui
            .add_enabled(!composing, eg::Button::new("入力値をそのまま使用"))
            .clicked()
    {
        chosen = Some(query.to_owned());
    }
    if filter.is_empty() && option(ui, "指定なし", "", current.is_empty(), false) {
        chosen = Some(String::new());
    }
    ui.separator();

    eg::ScrollArea::vertical()
        .id_salt(("candidates", &filter))
        .scroll_source(eg::scroll_area::ScrollSource {
            drag: false,
            ..Default::default()
        })
        .auto_shrink([false, !above])
        .min_scrolled_height(height)
        .max_height(height)
        .show(ui, |ui| {
            ui.set_width(ui.available_width() - 6.);
            let mut found = false;
            let groups = if speed { GROUPS } else { &[("", MEDIA)][..] };
            for (index, &(label, values)) in groups.iter().enumerate() {
                if speed && filter.is_empty() {
                    let expanded = state.group == Some(index);
                    let heading = ui.add_sized(
                        [ui.available_width(), 27.],
                        eg::Button::selectable(false, emphasis(label)).right_text("　"),
                    );
                    glyph(
                        ui.painter(),
                        if expanded { Mark::Down } else { Mark::Right },
                        heading.rect.right_center() - vec2(14., 0.),
                        14.,
                        MUTED,
                    );
                    if heading.clicked() {
                        state.group = (!expanded).then_some(index);
                    }
                    if !expanded {
                        continue;
                    }
                }
                let group_match = label.to_lowercase().contains(&filter);
                for &value in values {
                    if !group_match && !value.to_lowercase().contains(&filter) {
                        continue;
                    }
                    found = true;
                    let detail = if filter.is_empty() { "" } else { label };
                    if option(ui, value, detail, value == current, reveal) {
                        chosen = Some(value.into());
                    }
                }
            }
            if !found && !filter.is_empty() {
                ui.label(subtle("一致する候補はありません"));
            }
        });
    if composing { None } else { chosen }
}

pub(super) fn field(ui: &mut Ui, p: &mut Preset, key: &str, width: f32, focus: bool) {
    let speed = key == "speed";
    let value = p.attribute(key).unwrap_or_default();
    let legacy = p.attribute("standard").filter(|s| speed && !s.is_empty());
    let title = match (value, legacy) {
        ("", None) => "指定なし".to_string(),
        ("", Some(s)) => s.to_string(),
        (v, Some(s)) => format!("{v} / {s}"),
        (v, None) => v.to_owned(),
    };
    let current = if value.is_empty() {
        legacy.unwrap_or_default()
    } else {
        value
    };
    let text = if current.is_empty() {
        subtle(&title)
    } else {
        eg::RichText::new(&title)
    };
    let button = ui
        .add_sized(
            [width, 27.],
            eg::Button::new(text).truncate().right_text("　"),
        )
        .on_hover_text(title);
    glyph(
        ui.painter(),
        Mark::Down,
        button.rect.right_center() - vec2(12., 0.),
        12.,
        MUTED,
    );
    if focus {
        button.request_focus();
    }
    let id = eg::Id::new(("physical-picker", p.id, key));
    let opening = button.clicked();
    let mut picked = None;
    // Keep the search field still when filtering changes the result count.
    let screen = ui.ctx().content_rect();
    let top = button.rect.top() - screen.top();
    let bottom = screen.bottom() - button.rect.bottom();
    let above = top > bottom;
    let height = (top.max(bottom) - 94.).clamp(120., if speed { 315. } else { 148. });
    eg::Popup::from_toggle_button_response(&button)
        .align(if above {
            eg::RectAlign::TOP_START
        } else {
            eg::RectAlign::BOTTOM_START
        })
        .align_alternatives(&[])
        .id(id)
        .width(280.)
        .gap(3.)
        .close_behavior(eg::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(264.);
            ui.spacing_mut().item_spacing.y = 2.;
            let mut state = if opening {
                Picker {
                    query: String::new(),
                    group: GROUPS
                        .iter()
                        .position(|(_, items)| items.contains(&current)),
                }
            } else {
                ui.data_mut(|d| d.remove_temp::<Picker>(id))
                    .unwrap_or_default()
            };
            picked = choices(ui, &mut state, current, speed, opening, height, above);
            // The popup text cursor can be above the scrollable table.
            // Keep its parent row visible instead of scrolling to that cursor.
            button.scroll_to_me_animation(None, eg::style::ScrollAnimation::none());
            if picked.is_some() {
                ui.close();
            } else {
                ui.data_mut(|d| d.insert_temp(id, state));
            }
        });
    if let Some(v) = picked
        && (v != value || legacy.is_some())
    {
        // Selecting just the old speed also replaces a combined legacy value.
        // A different medium invalidates a legacy standard as well.
        p.attrs.remove("standard");
        if v.is_empty() {
            p.attrs.remove(key);
        } else {
            p.attrs.insert(key.into(), v);
        }
    }
}

pub(super) fn color(ui: &mut Ui, p: &mut Preset) {
    let automatic = p.style.stroke.is_none();
    let style = p.preview_style();
    let base = style.stroke.as_deref().unwrap_or(render::EDGE);
    let r = ui
        .add_sized(
            [ui.available_width(), 27.],
            eg::Button::new(if automatic { "自動" } else { "手動" }),
        )
        .on_hover_text(base);
    ui.painter()
        .circle_filled(r.rect.left_center() + vec2(12., 0.), 6., rgb(base));
    glyph(
        ui.painter(),
        Mark::Down,
        r.rect.right_center() - vec2(10., 0.),
        12.,
        MUTED,
    );
    menus::color_menu(&r).show(|ui| {
        if ui.selectable_label(automatic, "自動").clicked() {
            p.style.stroke = None;
            ui.close();
        }
        if let Some(color) = menus::colors(ui, base, false) {
            p.style.stroke = Some(color);
            ui.close();
        }
    });
}

#[test]
fn standard_choices_are_exactly_five_groups_of_twenty_eight_distinct_values() {
    assert_eq!(GROUPS.len(), 5);
    let values = GROUPS
        .iter()
        .flat_map(|(_, items)| items.iter().copied())
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(values.len(), 28);
    assert_eq!(
        GROUPS.iter().map(|(_, v)| v.len()).collect::<Vec<_>>(),
        [12, 5, 5, 3, 3]
    );
    assert!(!values.contains("電源"));
}

#[test]
fn changing_between_automatic_and_the_same_explicit_color_is_visible_in_the_review() {
    let mut automatic = blank(Category::Physical);
    automatic.attrs.insert("speed".into(), "10GbE".into());
    let mut manual = automatic.clone();
    manual.style.stroke = automatic.preview_style().stroke;
    let (left, right) = describe_change(&automatic, &manual);
    assert!(
        left.contains("自動") && right.contains("手動"),
        "{left} / {right}"
    );
}
