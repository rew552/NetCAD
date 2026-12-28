use super::*;
use properties::forms;
use widgets::*;
mod examples;
mod legend;
mod network;
pub(super) mod network_table;
mod space;

#[derive(Default)]
enum Answer {
    #[default]
    Wait,
    Cancel,
    Accept,
    Discard,
    KeepStandard,
    ManageNetworks,
    Recover(PathBuf),
}
impl Dialog {
    fn title(&self) -> (&'static str, &'static str) {
        match self {
            Dialog::Examples(_) => ("作例を見る", "別ウィンドウで開く"),
            Dialog::Library(action) => action.title(),
            Dialog::Confirm { .. } => ("変更内容の確認", "続ける"),
            Dialog::Standard(_) => ("接続規格の確認", "規格を外す"),
            Dialog::Unsaved(_) => ("変更を保存しますか？", "保存"),
            Dialog::Recovery => ("復旧できる図面", "閉じる"),
            Dialog::Rename(..) => ("シート名を変更", "変更"),
            Dialog::Ports(..) => ("ポートを追加", "追加"),
            Dialog::EditRow(..) => ("ポート設定行を編集", "変更"),
            Dialog::Networks(t) if !t.review.is_empty() => ("変更内容の確認", "変更を適用"),
            Dialog::Networks(_) => ("NW定義", "登録"),
            Dialog::Legend(draft) if draft.id.is_some() => ("凡例を編集", "更新"),
            Dialog::Legend(_) => ("凡例を挿入", "配置場所を選ぶ"),
            Dialog::Trunk(..) => ("トランクの詳細", "適用"),
            Dialog::Bundle(Kind::Lag, ..) => ("LAG を作成", "作成"),
            Dialog::Bundle(..) => ("チーミングを作成", "作成"),
            Dialog::Cable(..) => ("ブレークアウト", "配置へ"),
            Dialog::Goto(_) => ("ジャンプ", "移動"),
            Dialog::Paste(..) => ("形式を選択して貼り付け", "貼り付け"),
            Dialog::Excel(_) => ("Excel に出力", "保存先を選ぶ…"),
            Dialog::Space(_, _, n) => {
                if *n > 0 {
                    ("行・列の挿入", "挿入")
                } else {
                    ("行・列の削除", "削除")
                }
            }
            Dialog::Help => ("NetCAD 操作ガイド", "閉じる"),
        }
    }
}
pub(super) fn field(ui: &mut Ui, label: &str, value: &mut String, first: bool) -> eg::Response {
    ui.horizontal(|ui| {
        let label = ui.add_sized([100., 27.], eg::Label::new(label).halign(eg::Align::Min));
        let r = ui
            .add(
                eg::TextEdit::singleline(value)
                    .desired_width(ui.available_width())
                    .margin(eg::Margin::symmetric(7, 6)),
            )
            .labelled_by(label.id);
        if first {
            r.request_focus();
        }
        r
    })
    .inner
}
impl App {
    fn excel_sheets(&self, ui: &mut Ui, selected: &mut Vec<Id>) -> bool {
        let sheets = &self.edit().doc().sheets;
        let current = self.sheet().id;
        ui.horizontal(|ui| {
            if ui.button("全シート").clicked() {
                *selected = sheets.iter().map(|s| s.id).collect();
            }
            if ui.button("現在のシートのみ").clicked() {
                *selected = vec![current];
            }
            if ui.button("すべて解除").clicked() {
                selected.clear();
            }
        });
        ui.add_space(4.);
        eg::ScrollArea::vertical()
            .id_salt("excel-sheets")
            .max_height(206.)
            .show(ui, |ui| {
                for sheet in sheets {
                    ui.horizontal(|ui| {
                        let mut on = selected.contains(&sheet.id);
                        if ui.checkbox(&mut on, &sheet.name).changed() {
                            if on {
                                selected.push(sheet.id);
                            } else {
                                selected.retain(|&id| id != sheet.id);
                            }
                        }
                        if sheet.id == current {
                            ui.label(subtle("表示中"));
                        }
                    });
                }
            });
        ui.separator();
        ui.label(emphasis(&format!(
            "出力対象　{} / {} シート",
            selected.len(),
            sheets.len()
        )));
        if selected.is_empty() {
            ui.colored_label(DANGER, "出力するシートを選んでください。");
        }
        ui.label(subtle("選んだシートだけを元の順序で出力します。配線ラベルを隠しても、トランクの許可 VLAN は図形の代替テキストに残ります。"));
        !selected.is_empty()
    }

    /// Show only operations the received clipboard payload can support.
    /// The source shown here is the one applied on confirmation.
    fn paste_options(
        &self,
        ui: &mut Ui,
        kind: &mut PasteKind,
        input: Option<&PasteInput>,
        first: bool,
    ) -> bool {
        let Some(input) = input else {
            ui.label(if first {
                "クリップボードを確認中…"
            } else {
                "セルや文字をコピーしてから開いてください。"
            });
            return false;
        };
        let area = match self.paste_area(input) {
            Ok(area) => area,
            Err(err) => {
                ui.colored_label(DANGER, err.to_string());
                return false;
            }
        };
        let mut destination = cell_name(area.origin());
        if area.w > 1 || area.h > 1 {
            destination.push_str(&format!(":{}", cell_name(area.last())));
        }
        ui.label(subtle(&format!("貼り付け先　{destination}")));
        let source = self.clip.as_ref();
        let table = input.table.as_ref().ok().and_then(|t| t.as_deref());
        if source.is_none() && table.is_none() {
            *kind = PasteKind::Text;
            ui.label(emphasis("文字のみ"));
            if let Err(e) = &input.table {
                ui.label(subtle(&e.message));
            }
            ui.label("外部の文字や表は、貼り付け先の書式で取り込みます。");
            if let Err(e) = self.check_external_paste(area, *kind) {
                ui.colored_label(DANGER, e.message);
                return false;
            }
            return true;
        }
        if let Some(source) = source
            && !source.data.with_cells
        {
            *kind = PasteKind::All;
            ui.label(emphasis("図形・配線"));
            ui.label(if source.cut {
                "書式を保ったまま移動します。"
            } else {
                "書式を保ったままコピーします。"
            });
            return true;
        }

        let cut = source.is_some_and(|s| s.cut);
        let label_width = if table.is_some() { 156. } else { 116. };
        let shortcuts = !first
            && ui.input(|i| {
                i.modifiers.is_none() && !i.events.iter().any(|e| matches!(e, eg::Event::Ime(_)))
            });
        for (choice, key, label, detail) in [
            (
                PasteKind::All,
                eg::Key::A,
                if table.is_some() {
                    "元の書式を保持  (A)"
                } else {
                    "すべて  (A)"
                },
                if table.is_some() {
                    "文字と書式をコピー"
                } else if cut {
                    "書式や図形も含めて移動"
                } else {
                    "文字・書式・結合・図形をコピー"
                },
            ),
            (
                PasteKind::Text,
                eg::Key::V,
                "文字のみ  (V)",
                if cut {
                    "切り取り元を残し、文字だけをコピー"
                } else {
                    "貼り付け先の書式を残す"
                },
            ),
            (
                PasteKind::Formats,
                eg::Key::T,
                "書式のみ  (T)",
                "文字を残して、色や罫線などを上書き",
            ),
        ] {
            if choice == PasteKind::Formats && cut {
                continue;
            }
            if shortcuts && ui.input(|i| i.key_pressed(key)) {
                *kind = choice;
            }
            let row = eg::Frame::NONE
                .fill(if *kind == choice {
                    ACTIVE
                } else {
                    Color::TRANSPARENT
                })
                .corner_radius(5.)
                .inner_margin(eg::Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_min_width(ui.available_width());
                        ui.allocate_ui(vec2(label_width, 28.), |ui| {
                            ui.set_min_width(label_width);
                            ui.radio_value(kind, choice, label);
                        });
                        ui.label(subtle(detail));
                    });
                })
                .response
                .interact(eg::Sense::click())
                .on_hover_cursor(eg::CursorIcon::PointingHand);
            if row.clicked() {
                *kind = choice;
            }
        }
        if let Some(table) = table {
            ui.separator();
            if !table.data.content.merges.is_empty() {
                ui.label(if *kind == PasteKind::All {
                    "元の結合を再現し、範囲内の文字を置き換えます。"
                } else {
                    "コピー元のセル結合は作りません。"
                });
            }
            if *kind != PasteKind::Text {
                ui.label(subtle(
                    "列幅・行高、表示形式、数式、条件付き書式は取り込みません。",
                ));
                if !table.omitted.is_empty() {
                    ui.label(subtle(&format!("一部を省略します（{}）。", table.omitted)));
                }
            }
            if let Err(e) = self.check_external_paste(area, *kind) {
                ui.colored_label(DANGER, e.message);
                return false;
            }
        }
        if cut {
            ui.label(subtle(
                "書式だけを使う場合は、切り取り元をコピーしてください。",
            ));
        }
        true
    }

    pub fn dialogs(&mut self, ctx: &Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let first = std::mem::take(&mut self.first_focus);
        let mut answer = Answer::Wait;
        let (label, ok) = dialog.title();
        let mut valid = true;
        let mut enter = false;
        // Esc may arrive a frame before the IME clears the preedit.
        let esc = !forms::composing(ctx)
            && ctx.input(|i| {
                i.key_pressed(eg::Key::Escape)
                    && !i.events.iter().any(|e| matches!(e, eg::Event::Ime(_)))
            });
        let id = eg::Id::new(("settings", label));
        let mut area = eg::Modal::default_area(id);
        if matches!(&dialog, Dialog::Networks(t) if t.review.is_empty()) {
            // Keep the title, tabs and first input fixed as pages change height.
            let y = ((ctx.content_rect().height() - 570.) * 0.5).clamp(16., 220.);
            area = area.anchor(eg::Align2::CENTER_TOP, vec2(0., y));
        }
        let modal = eg::Modal::new(id)
            .area(area)
            .backdrop_color(Color::from_rgba_unmultiplied(18, 38, 57, 78))
            .frame(eg::Frame::window(&ctx.style()).inner_margin(eg::Margin::symmetric(18, 14)))
            .show(ctx, |ui| {
                ui.set_width(
                    if matches!(
                        dialog,
                        Dialog::Examples(_) | Dialog::Legend(_) | Dialog::Networks(_)
                    ) {
                        (ctx.content_rect().width() - 80.).clamp(340., 780.)
                    } else if matches!(
                        dialog,
                        Dialog::Help | Dialog::Ports(..) | Dialog::EditRow(..) | Dialog::Library(_)
                    ) {
                        570.
                    } else {
                        440.
                    },
                );
                ui.add_space(4.);
                let heading = eg::RichText::new(label).font(bold(17.)).color(INK);
                if let Dialog::Networks(table) = &mut dialog {
                    network_table::heading(ui, table, heading);
                } else {
                    ui.label(heading);
                }
                ui.add_space(4.);
                ui.separator();
                ui.add_space(4.);
                eg::ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 200.).max(220.))
                    .auto_shrink([false, true])
                    .show(ui, |ui| match &mut dialog {
                        Dialog::Examples(preview) => self.examples_dialog(ui, preview),
                        Dialog::Library(action) => valid = self.library_dialog(ui, action, first),
                        Dialog::Excel(selected) => valid = self.excel_sheets(ui, selected),
                        Dialog::Confirm { message, .. } => {
                            ui.label(&*message);
                        }
                        Dialog::Standard(link) => {
                            let attrs = self.edit().doc().attributes(link.preset, &link.attrs);
                            let new = ["speed", "medium"]
                                .into_iter()
                                .filter_map(|k| attrs.get(k))
                                .map(|s| s.trim())
                                .filter(|s| !s.is_empty())
                                .collect::<Vec<_>>()
                                .join(" / ");
                            ui.label(format!(
                                "変更後の速度・媒体　{}",
                                if new.is_empty() { "指定なし" } else { &new }
                            ));
                            ui.label("この配線に個別に設定した接続規格を残しますか？");
                            ui.label(emphasis(&link.attrs["standard"]));
                        }
                        Dialog::Unsaved(_) => {
                            ui.label(format!(
                                "「{}」には未保存の変更があります。",
                                self.ws.name()
                            ));
                        }
                        Dialog::Recovery => {
                            ui.label("復旧データは無題のコピーとして開きます。");
                            for (i, path) in self.local.available.iter().enumerate() {
                                let since = path
                                    .metadata()
                                    .and_then(|m| m.modified())
                                    .ok()
                                    .and_then(|t| t.elapsed().ok())
                                    .map(|t| format!("{} 分前", t.as_secs() / 60))
                                    .unwrap_or_default();
                                ui.horizontal(|ui| {
                                    ui.label(format!("復旧データ {}   {since}", i + 1));
                                    if ui.button("開く").clicked() {
                                        answer = Answer::Recover(path.clone());
                                    }
                                });
                            }
                        }
                        Dialog::Bundle(_, members, name) => {
                            ui.label(format!("選択したリンク  {} 本", members.len()));
                            let r = field(ui, "グループ名", name, first);
                            enter = r.lost_focus() && ui.input(|i| i.key_pressed(eg::Key::Enter));
                            valid = !name.trim().is_empty() && members.len() >= 2;
                            ui.label(subtle(
                                "並走する部分を囲みます。離れたリンクには同じ名前を表示します。",
                            ));
                            ui.label(subtle("元の経路や VLAN 設定は変わりません。"));
                        }
                        Dialog::Rename(_, name) => {
                            let r = field(ui, "名前", name, first);
                            enter = r.lost_focus() && ui.input(|i| i.key_pressed(eg::Key::Enter));
                            valid = !name.trim().is_empty();
                        }
                        Dialog::Ports(id, rows) => valid = self.ports_dialog(ui, *id, rows),
                        Dialog::EditRow(id, row, spec, renumber) => {
                            valid = self.row_dialog(ui, *id, *row, spec, renumber)
                        }
                        Dialog::Networks(rows) => {
                            valid = network_table::editor(ui, self.edit().doc(), rows, first)
                        }
                        Dialog::Legend(draft) => valid = self.legend_editor(ui, draft),
                        Dialog::Trunk(id, ids, show) => {
                            valid = self.trunk_dialog(ui, *id, ids, show, &mut answer)
                        }
                        Dialog::Cable(config) => self.cable_dialog(ui, config),
                        Dialog::Goto(address) => {
                            let r = field(ui, "参照先", address, first);
                            valid = keys::parse_range(address).is_some();
                            enter = r.lost_focus()
                                && ui.input(|i| {
                                    i.key_pressed(eg::Key::Enter)
                                        && !i.events.iter().any(|e| matches!(e, eg::Event::Ime(_)))
                                });
                            ui.label(subtle("A1、D20、B3:F9 のように入力してください。"));
                        }
                        Dialog::Paste(kind, input) => {
                            if input.is_none() {
                                *input = ui
                                    .input(|i| {
                                        i.events.iter().find_map(|event| match event {
                                            eg::Event::Paste(text) => Some(text.clone()),
                                            _ => None,
                                        })
                                    })
                                    .map(|text| self.paste_input(text));
                            }
                            valid = self.paste_options(ui, kind, input.as_ref(), first);
                            enter = !first
                                && ui.input(|i| {
                                    i.modifiers.is_none()
                                        && i.key_pressed(eg::Key::Enter)
                                        && !i.events.iter().any(|e| matches!(e, eg::Event::Ime(_)))
                                });
                        }
                        Dialog::Space(axis, at, n) => valid = self.space_dialog(ui, axis, at, n),
                        Dialog::Help => help(ui),
                    });
                ui.add_space(6.);
                ui.separator();
                // The footer must shrink with the modal after a window resize.
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), 32.),
                    eg::Layout::right_to_left(eg::Align::Center),
                    |ui| {
                        let ok = match &dialog {
                            Dialog::Networks(t) if t.review.is_empty() => &t.submit,
                            _ => ok,
                        };
                        if ui
                            .add_enabled_ui(valid, |ui| primary(ui, ok))
                            .inner
                            .clicked()
                            || valid && enter
                        {
                            answer = Answer::Accept;
                        }
                        if matches!(dialog, Dialog::Unsaved(_)) && ui.button("破棄").clicked() {
                            answer = Answer::Discard;
                        }
                        if matches!(dialog, Dialog::Standard(_))
                            && ui.button("規格を残す").clicked()
                        {
                            answer = Answer::KeepStandard;
                        }
                        let cancel = match &dialog {
                            Dialog::Networks(t) if !t.review.is_empty() => "戻る",
                            _ => "キャンセル",
                        };
                        if !matches!(dialog, Dialog::Help | Dialog::Recovery)
                            && ui.button(cancel).clicked()
                        {
                            answer = Answer::Cancel;
                        }
                    },
                );
            });
        if modal.should_close() || esc && !modal.any_popup_open {
            answer = Answer::Cancel;
        }
        match answer {
            Answer::Wait => self.dialog = Some(dialog),
            Answer::Cancel => {
                if let Dialog::Networks(mut t) = dialog {
                    if !t.review.is_empty() {
                        t.review.clear();
                        self.dialog = Some(Dialog::Networks(t));
                    } else if let Some(parent) = t.return_to {
                        self.modal(*parent);
                    }
                }
            }
            Answer::Recover(path) => self.request(Next::Recover(path)),
            Answer::KeepStandard => {
                if let Dialog::Standard(link) = dialog {
                    self.exec(Command::UpdateLink { link: *link });
                }
            }
            Answer::Discard => {
                if let Dialog::Unsaved(next) = dialog {
                    self.proceed(next);
                }
            }
            Answer::ManageNetworks => {
                self.new_definition(ctx, Category::Network);
                if let Some(Dialog::Networks(wizard)) = &mut self.dialog {
                    wizard.return_to = Some(Box::new(dialog));
                }
            }
            Answer::Accept => self.accept(ctx, dialog),
        }
    }
    fn accept(&mut self, ctx: &Context, dialog: Dialog) {
        let command = match dialog {
            Dialog::Excel(selected) => {
                self.export_to_file(ctx, "xlsx", Some(selected));
                return;
            }
            Dialog::Examples(preview) => {
                if let Err(e) = files::open_example_window(preview.key) {
                    self.warn(format!("作例を開けません。{e}"));
                }
                return;
            }
            Dialog::Library(action) => {
                if let Err(e) = self.apply_library(&action) {
                    self.warn(e);
                    self.modal(Dialog::Library(action));
                }
                return;
            }
            Dialog::Confirm { .. } => {
                self.dialog = Some(dialog);
                self.confirm_pending();
                return;
            }
            Dialog::Standard(mut link) => {
                if link
                    .preset
                    .and_then(|id| self.edit().doc().preset(id).ok())
                    .and_then(|p| p.attribute("standard"))
                    .is_some_and(|s| !s.is_empty())
                {
                    link.attrs.insert("standard".into(), String::new());
                } else {
                    link.attrs.remove("standard");
                }
                Command::UpdateLink { link: *link }
            }
            Dialog::Unsaved(next) => {
                if self.save(false) {
                    self.proceed(next);
                }
                return;
            }
            Dialog::Recovery | Dialog::Help => return,
            Dialog::Rename(id, name) => Command::RenameSheet { id, name },
            Dialog::Ports(id, rows) => {
                match PortRow::add_commands(id, &rows) {
                    Ok(commands) => {
                        self.batch(commands);
                    }
                    Err(err) => self.warn(err),
                }
                return;
            }
            Dialog::EditRow(id, row, spec, renumber) => {
                let Ok(s) = self.sheet().shape(id) else {
                    return;
                };
                match spec.update(s, row, renumber) {
                    Ok(ports) => Command::SetPorts {
                        shape: id,
                        ports,
                        confirm: false,
                    },
                    Err(e) => {
                        self.warn(e);
                        return;
                    }
                }
            }
            Dialog::Networks(rows) => {
                self.save_table(rows);
                return;
            }
            Dialog::Legend(draft) => {
                if let Some(id) = draft.id {
                    let Ok(original) = self.sheet().shape(id) else {
                        return;
                    };
                    let shape = self.edit().doc().with_legend_items(
                        original,
                        draft.entries(),
                        draft.horizontal,
                    );
                    Command::UpdateShape { shape }
                } else {
                    self.lib.legend = draft.entries();
                    self.lib.horizontal = draft.horizontal;
                    self.use_tool(Tool::Draw(Kind::Legend));
                    return;
                }
            }
            Dialog::Trunk(id, trunk, show) => {
                let Ok(mut link) = self.sheet().link(id).cloned() else {
                    return;
                };
                link.trunk = trunk;
                link.set_trunk(true);
                link.show_trunk_vlans = show && !link.trunk.is_empty();
                if link.show_trunk_vlans && !self.sheet().hide_link_labels {
                    link.hide_summary = false;
                }
                Command::UpdateLink { link }
            }
            Dialog::Bundle(kind, members, name) => {
                let shape = Shape::automatic_bundle(kind, name, members);
                let id = shape.id;
                if self.exec(Command::AddShape { shape }) {
                    self.objects(vec![id], None);
                }
                return;
            }
            Dialog::Cable(config) => {
                self.lib.cable = config;
                self.select_drawing_tool(Tool::Cable);
                return;
            }
            Dialog::Goto(address) => {
                if let Some(r) = keys::parse_range(&address) {
                    self.select_range(r);
                    self.focus_selection();
                }
                return;
            }
            Dialog::Paste(kind, input) => {
                if let Some(input) = input {
                    self.apply_paste(input, kind);
                }
                return;
            }
            Dialog::Space(axis, at, count) => Command::Space {
                axis,
                at,
                count,
                confirm: false,
            },
        };
        self.exec(command);
    }
}
fn help(ui: &mut Ui) {
    ui.label("「オプション」から「作例を見る」を選ぶと、1 枚ずつ別ウィンドウで試せます。");
    let section = |ui: &mut Ui, name: &str, open: bool, rows: &[(&str, &str)]| {
        eg::CollapsingHeader::new(emphasis(name))
            .default_open(open)
            .show_unindented(ui, |ui| {
                eg::Grid::new(("guide", name))
                    .spacing(vec2(16., 7.))
                    .show(ui, |ui| {
                        for &(title, action) in rows {
                            ui.label(subtle(title));
                            ui.label(action);
                            ui.end_row();
                        }
                    });
            });
    };
    section(
        ui,
        "作図と配線",
        true,
        &[
            ("配置", "左から方眼へドラッグ。右クリックでお気に入りに登録"),
            (
                "移動とコピー",
                if cfg!(target_os = "macos") {
                    "⌘+ドラッグでコピー。Shift を押すと移動もコピーも縦横に固定"
                } else {
                    "Ctrl+ドラッグでコピー。Shift を押すと移動もコピーも縦横に固定"
                },
            ),
            (
                "線だけコピー",
                if cfg!(target_os = "macos") {
                    "⌘C → ⌘V。選択外の機器や線につながる端は未接続になります"
                } else {
                    "Ctrl+C → Ctrl+V。選択外の機器や線につながる端は未接続になります"
                },
            ),
            (
                "基本図形",
                "左の「基本図形」から選び、方眼上でドラッグして大きさを指定",
            ),
            (
                "アイコン",
                "「汎用」の「種類で探す」で分類を開く。右の「アイコン」で絵だけを変更。WLC や DNS でも検索",
            ),
            (
                "矢印",
                "「汎用」の左にある「矢印でつなぐ」は図形に追従。「基本図形」の矢印は注釈用",
            ),
            (
                "構成と部品",
                "「ホーム」で「構成テンプレート」か「部品集」を開き、「製品」で絞り込み",
            ),
            (
                "作例",
                "「オプション」→「作例を見る」で別ウィンドウに開きます",
            ),
            (
                "一覧",
                "「コンポーネント一覧」で作図済みの機器、配線、ポートを探す",
            ),
            (
                "内部部品",
                "機器を選び右の「部品を追加」。右下の角を見出しの上まで引くと上に展開",
            ),
            (
                "配線",
                "左で「線を引く」を選び、始点と終点を順にクリック、またはドラッグ",
            ),
            (
                "連続配線",
                "左で定義を選び「線を引く」を押すと、同じ設定で続けて配線。Esc で終了",
            ),
            (
                "配線中の操作",
                "線をドラッグして位置を調整。線上をクリックすると途中に接続",
            ),
            (
                "NW定義",
                "右上の「NW定義」で物理配線と論理配線を切り替えて追加・編集",
            ),
            (
                "物理配線",
                "速度・規格とメディアは定義で選択または直接入力。番号と備考は右の「ケーブル情報」から",
            ),
            (
                "暫定経路",
                "下の「暫定経路」を押すたびに次の未解決の線や分岐を表示",
            ),
            (
                "線上の表示",
                "右下の「配線ラベル」で速度・VLAN ID などをシートごとに表示・非表示。Excel・画像にも反映",
            ),
            (
                "トランク",
                "複数の論理線を選んで「トランク枠を追加」。枠と線は別々に移動・削除できます",
            ),
            (
                "配線の編集",
                "右で物理・論理を切り替え、「線の書式」で始点と終点の形・大きさを変更",
            ),
            (
                "一括変更",
                "同種の線を複数選び、右で定義を変更・解除。定義自体の編集は全シートの参照先に反映",
            ),
            ("マイ部品", "「オプション」から「マイ部品」を選択"),
            (
                "凡例",
                "「凡例を挿入」にマウスを重ねて見本を確認。クリックして項目を選択",
            ),
            (
                "複数の機器を同じ LAN につなぐ",
                "「LANを描く」を選んで図上でドラッグ。「線を引く」で機器から横線へ",
            ),
            (
                "論理インターフェース",
                "線を選び、右の「論理IF・IPアドレス」で IF 名や .254 などを入力",
            ),
            (
                "VRF と SVI",
                "L3 スイッチの「部品を追加」で VRF を選び、枠の「SVI を追加」で配置",
            ),
            (
                "線の形を変更",
                "カギ線と直線を切り替え。端点・折れ点はドラッグで調整",
            ),
            ("ポートの移動", "Alt+ドラッグで別の面や位置へ移動"),
            ("共有先", "「接続する」で論理接続やストレージ利用を選択"),
            (
                "再利用",
                "右クリックで「マイ部品に保存」。取り込みは「オプション」→「マイ部品」",
            ),
            (
                "移動・ズーム",
                "中ボタン、ホイール、Ctrl+ホイール、Ctrl+Alt+＋ / －",
            ),
        ],
    );
    section(
        ui,
        "セルの入力とコピー",
        true,
        &[
            ("入力", "文字で置換、F2 で末尾から編集、Alt+Enter で改行"),
            (
                "確定",
                "Enter は下、Tab は右。Shift で逆。Ctrl+Enter は範囲に入力",
            ),
            (
                "消去",
                "Backspace は 1 セルの編集、Delete は選択範囲の内容消去",
            ),
            (
                "貼り付け",
                if cfg!(target_os = "macos") {
                    "⌘C / X / V。Shift+⌘V は文字のみ"
                } else {
                    "Ctrl+C / X / V。Ctrl+Shift+V は文字のみ"
                },
            ),
            (
                "形式を選択",
                if cfg!(target_os = "macos") {
                    "右クリックまたは Option+⌘V。A すべて、V 文字のみ、T 書式のみ → Enter"
                } else {
                    "右クリックまたは Ctrl+Alt+V。A すべて、V 文字のみ、T 書式のみ → Enter"
                },
            ),
            (
                "下 / 右へコピー",
                "Ctrl+D / R で先頭行 / 列の内容と書式を範囲内にコピー",
            ),
            (
                "範囲のコピー",
                "右下のハンドルをドラッグして機器を含む範囲全体をコピー",
            ),
        ],
    );
    section(
        ui,
        "移動・選択・書式",
        false,
        &[
            (
                "移動",
                "矢印、Ctrl+矢印、End → 矢印。Shift または F8 で範囲を拡張",
            ),
            (
                "端へ移動",
                "Home は行頭、Ctrl+Home / End は A1 / 使用範囲の末尾",
            ),
            ("ページ移動", "Page Up / Down で上下。Alt を加えると左右"),
            ("ジャンプ", "F5 またはセルで Ctrl+G。例 B2 または A1:D5"),
            (
                "範囲の四隅",
                "Ctrl+. で順送り。Ctrl+Backspace で現在のセルを表示",
            ),
            (
                "日付 / 時刻",
                "Ctrl+; / Ctrl+Shift+: で現在の値を文字列として入力",
            ),
            (
                "図形の表示",
                if cfg!(target_os = "macos") {
                    "⌘6 で図形と配線を隠す / 再表示。画面だけに反映"
                } else {
                    "Ctrl+6 で図形と配線を隠す / 再表示。画面だけに反映"
                },
            ),
            (
                "選択",
                "Ctrl+A で領域、再度で全体。Ctrl+Shift+8 は領域。Shift+空白で行、Ctrl+空白で列",
            ),
            ("行・列", "Ctrl+＋ / － で挿入 / 削除。確定前に対象を確認"),
            (
                "書式",
                "Ctrl+1 / Ctrl+Shift+F で右側を表示。Ctrl+B / I / U、Ctrl+5 は取り消し線",
            ),
            ("外枠", "Ctrl+Shift+& で設定。Ctrl+Shift+_ で解除"),
        ],
    );
    section(
        ui,
        "図形・検索・パネル",
        false,
        &[
            (
                "図形・配線を囲む",
                "上部の「オブジェクト選択」を選び、空白からドラッグ。Esc でセル選択に戻る",
            ),
            (
                "複数選択",
                if cfg!(target_os = "macos") {
                    "⌘ または Shift＋クリックで追加。Option＋ドラッグで一度だけ囲む"
                } else {
                    "Ctrl または Shift＋クリックで追加。Alt＋ドラッグで一度だけ囲む"
                },
            ),
            (
                "図形・配線を削除",
                "Backspace または Delete。接続への影響が出るときは確認",
            ),
            (
                "図形へ移動",
                "Ctrl+Alt+5。Tab / Shift+Tab で次 / 前。矢印で移動",
            ),
            ("全選択", "図形の選択中に Ctrl+Shift+空白 または Ctrl+A"),
            ("グループ化", "図形の選択中に Ctrl+G。Ctrl+Shift+G で解除"),
            (
                "名前を編集",
                "F2 またはダブルクリックで末尾から編集。Esc で中止",
            ),
            (
                "検索 / 置換",
                "Ctrl+F / H。置換は選択範囲のみ。Alt+F10 で一覧",
            ),
            (
                "フォーカス",
                "F6 / Shift+F6 でパネルを移動。Shift+F10 でメニュー",
            ),
        ],
    );
    section(
        ui,
        "シート・保存・取り消し",
        false,
        &[
            (
                "シート",
                "Ctrl+Page Up / Down で前後。Shift+F11 / Alt+Shift+F1 で追加",
            ),
            ("ファイル", "Ctrl+N / O / S。F12 / Ctrl+Shift+S で別名保存"),
            ("終了", "Ctrl+W / Ctrl+F4 / Ctrl+Q。未保存の変更を確認"),
            (
                "取り消し",
                "Ctrl+Z で戻す。Ctrl+Y / F4 でやり直し、または直前の書式などを反復",
            ),
            (
                "Excel 出力",
                "「ファイル」で全シート・現在のシート・複数のシートを選択。原本は .ncad 形式で保存",
            ),
        ],
    );
    ui.label(subtle("Mac では多くの Ctrl 操作に ⌘ も使えます。"));
}
