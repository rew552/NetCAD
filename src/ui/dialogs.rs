use super::*;
use properties::{NET_KEYS, PHYS_KEYS, forms};
use widgets::*;
mod legend;
mod network;
mod space;

#[derive(Default)]
enum Answer {
    #[default]
    Wait,
    Cancel,
    Accept,
    Discard,
    Duplicate,
    Remove,
    Recover(PathBuf),
    Plain,
}
impl Dialog {
    fn title(&self) -> (&'static str, &'static str) {
        match self {
            Dialog::Confirm { .. } => ("変更内容の確認", "続ける"),
            Dialog::Unsaved(_) => ("変更を保存しますか？", "保存"),
            Dialog::Recovery => ("復旧できる図面", "閉じる"),
            Dialog::Rename(..) => ("シート名を変更", "変更"),
            Dialog::Ports(..) => ("ポートを追加", "追加"),
            Dialog::EditRow(..) => ("ポート設定行を編集", "変更"),
            Dialog::Preset(_, new) => {
                if *new {
                    ("定義を作成", "登録")
                } else {
                    ("定義を編集", "変更")
                }
            }
            Dialog::Legend(id, ..) => ("凡例を編集", if id.is_some() { "更新" } else { "配置へ" }),
            Dialog::Trunk(..) => ("トランク設定", "適用"),
            Dialog::Bundle(..) => ("リンクをまとめる", "作成"),
            Dialog::Cable(..) => ("ブレークアウト", "配置へ"),
            Dialog::Paste => ("形式を選択して貼り付け", "通常の貼り付け"),
            Dialog::Space(_, _, n) => {
                if *n > 0 {
                    ("行・列の挿入", "挿入")
                } else {
                    ("行・列の削除", "削除")
                }
            }
            Dialog::Repeat(..) => ("繰り返し展開", "展開"),
            Dialog::Help => ("NetCAD 操作ガイド", "閉じる"),
        }
    }
}
fn field(ui: &mut Ui, label: &str, value: &mut String, first: bool) -> eg::Response {
    ui.horizontal(|ui| {
        ui.add_sized([100., 27.], eg::Label::new(label).halign(eg::Align::Min));
        let r = ui.add(
            eg::TextEdit::singleline(value)
                .desired_width(ui.available_width())
                .margin(eg::Margin::symmetric(7, 6)),
        );
        if first {
            r.request_focus();
        }
        r
    })
    .inner
}
impl App {
    pub fn dialogs(&mut self, ctx: &Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let first = std::mem::take(&mut self.first_focus);
        let mut answer = Answer::Wait;
        let (label, ok) = dialog.title();
        let mut valid = true;
        let mut enter = false;
        let esc = ctx.input(|i| {
            i.key_pressed(eg::Key::Escape)
                && !i.events.iter().any(|e| matches!(e, eg::Event::Ime(_)))
        });
        let modal = eg::Modal::new(eg::Id::new(("settings", label))).show(ctx, |ui| {
            ui.set_width(
                if matches!(
                    dialog,
                    Dialog::Legend(..) | Dialog::Help | Dialog::Ports(..)
                ) {
                    570.
                } else {
                    440.
                },
            );
            ui.add_space(4.);
            ui.label(eg::RichText::new(label).font(bold(17.)).color(INK));
            ui.add_space(4.);
            ui.separator();
            ui.add_space(4.);
            eg::ScrollArea::vertical()
                .max_height((ctx.content_rect().height() - 200.).max(220.))
                .auto_shrink([false, true])
                .show(ui, |ui| match &mut dialog {
                    Dialog::Confirm { message, .. } => {
                        ui.label(&*message);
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
                    Dialog::Rename(_, name) | Dialog::Bundle(_, _, name) => {
                        let r = field(ui, "名前", name, first);
                        enter = r.lost_focus() && ui.input(|i| i.key_pressed(eg::Key::Enter));
                        valid = !name.trim().is_empty();
                    }
                    Dialog::Ports(id, rows) => valid = self.ports_dialog(ui, *id, rows),
                    Dialog::EditRow(id, row, spec, renumber) => {
                        valid = self.row_dialog(ui, *id, *row, spec, renumber)
                    }
                    Dialog::Preset(p, new) => {
                        valid = self.preset_dialog(ui, p, *new, first, &mut answer)
                    }
                    Dialog::Legend(_, entries, horizontal) => {
                        valid = self.legend_editor(ui, entries, horizontal)
                    }
                    Dialog::Trunk(_, ids) => self.trunk_dialog(ui, ids),
                    Dialog::Cable(config) => self.cable_dialog(ui, config),
                    Dialog::Paste => {
                        ui.label("通常の貼り付けは、同じ図面内の書式と図形を保持します。");
                        if ui.button("文字のみ貼り付け  （TSV）").clicked() {
                            answer = Answer::Plain;
                        }
                    }
                    Dialog::Space(axis, at, n) => valid = self.space_dialog(ui, axis, at, n),
                    Dialog::Repeat(axis, count, gap, number) => {
                        ui.horizontal(|ui| {
                            ui.selectable_value(axis, Axis::Row, "下方向");
                            ui.selectable_value(axis, Axis::Column, "右方向");
                        });
                        ui.horizontal(|ui| {
                            ui.label("追加回数");
                            ui.add(eg::DragValue::new(count).range(1..=256));
                            ui.label("間隔");
                            ui.add(eg::DragValue::new(gap).range(0..=4096).suffix(" セル"));
                        });
                        ui.checkbox(number, "名前の末尾の数字を繰り上げる");
                        ui.label(subtle("IPアドレスやポート名はそのまま複製します。"));
                    }
                    Dialog::Help => help(ui),
                });
            ui.add_space(6.);
            ui.separator();
            ui.with_layout(eg::Layout::right_to_left(eg::Align::Center), |ui| {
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
                if !matches!(dialog, Dialog::Help | Dialog::Recovery)
                    && ui.button("キャンセル").clicked()
                {
                    answer = Answer::Cancel;
                }
            });
        });
        if modal.should_close() || esc && !modal.any_popup_open {
            answer = Answer::Cancel;
        }
        match answer {
            Answer::Wait => self.dialog = Some(dialog),
            Answer::Cancel => {}
            Answer::Recover(path) => self.request(Next::Recover(path)),
            Answer::Discard => {
                if let Dialog::Unsaved(next) = dialog {
                    self.proceed(next);
                }
            }
            Answer::Plain => self.request_clipboard(ctx, true),
            Answer::Duplicate => {
                if let Dialog::Preset(mut p, _) = dialog {
                    p.id = Id::new_v4();
                    p.name.push_str(" のコピー");
                    p.hidden = false;
                    self.modal(Dialog::Preset(p, true));
                }
            }
            Answer::Remove => {
                if let Dialog::Preset(p, _) = dialog {
                    self.exec(Command::DeletePreset { id: p.id });
                }
            }
            Answer::Accept => self.accept(ctx, dialog),
        }
    }
    fn accept(&mut self, ctx: &Context, dialog: Dialog) {
        let command = match dialog {
            Dialog::Confirm { .. } => {
                self.dialog = Some(dialog);
                self.confirm_pending();
                return;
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
                self.batch(
                    rows.into_iter()
                        .map(|r| Command::AddPorts {
                            shape: id,
                            side: r.side,
                            prefix: r.prefix,
                            start: r.start,
                            count: r.count,
                        })
                        .collect(),
                );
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
            Dialog::Preset(p, new) => {
                self.lib.panel = Panel::Styles;
                self.prefs.left = true;
                if new {
                    Command::AddPreset { preset: *p }
                } else {
                    Command::UpdatePreset {
                        preset: *p,
                        confirm: false,
                    }
                }
            }
            Dialog::Legend(id, entries, horizontal) => {
                if let Some(id) = id
                    && let Ok(mut shape) = self.sheet().shape(id).cloned()
                {
                    shape.entries = entries;
                    shape.vertical = horizontal;
                    Command::UpdateShape { shape }
                } else {
                    self.lib.legend = entries;
                    self.lib.horizontal = horizontal;
                    self.use_tool(Tool::Draw(Kind::Legend));
                    return;
                }
            }
            Dialog::Trunk(id, trunk) => {
                let Ok(mut link) = self.sheet().link(id).cloned() else {
                    return;
                };
                link.trunk = trunk;
                Command::UpdateLink { link }
            }
            Dialog::Bundle(kind, members, name) => {
                let r = self
                    .sheet()
                    .selection_rect(&Selection::objects(members.clone()))
                    .unwrap_or_default();
                let at = pt(
                    (r.center().x - 2).clamp(0, COLS - 5),
                    (r.center().y - 1).clamp(0, ROWS - 2),
                );
                let shape = Shape::bundle(kind, name, members, at);
                let id = shape.id;
                if self.exec(Command::AddShape { shape }) {
                    self.objects(vec![id], None);
                }
                return;
            }
            Dialog::Cable(config) => {
                self.lib.cable = config;
                self.use_tool(Tool::Cable);
                return;
            }
            Dialog::Paste => {
                self.request_clipboard(ctx, false);
                return;
            }
            Dialog::Space(axis, at, count) => Command::Space {
                axis,
                at,
                count,
                confirm: false,
            },
            Dialog::Repeat(axis, n, gap, num) => {
                self.repeat(Repeatable::Repeat(axis, n, gap, num));
                return;
            }
        };
        self.exec(command);
    }
}
fn help(ui: &mut Ui) {
    ui.label("ファイルからサンプルを開くと、機器・配線・表を試せます。");
    eg::Grid::new("guide")
        .spacing(vec2(18., 9.))
        .show(ui, |ui| {
            for (title, action) in [
                ("作図", "左の部品を選んでクリック、またはドラッグで配置"),
                ("セル", "空白で入力。ドラッグで範囲を選択"),
                ("編集", "ダブルクリック または F2。Alt+Enter で改行"),
                ("接続", "ポートや図形の辺からドラッグ。空白では自由端"),
                ("経路", "リンクを選択して端点・折れ点・線分をドラッグ"),
                (
                    "ポートの移動",
                    "Alt を押しながらポートを別の面や位置へドラッグ",
                ),
                ("複数選択", "Ctrl+クリック または Alt+空白ドラッグ"),
                ("グループ化", "Ctrl+G　解除は Ctrl+Shift+G"),
                ("展開", "Ctrl+D で下へ、Ctrl+R で右へ。詳細は右クリック"),
                (
                    "移動・ズーム",
                    "手のひら、ホイール、中ボタン、Ctrl+ホイール",
                ),
                ("検索 / 置換", "Ctrl+F / Ctrl+H。置換は選択範囲だけ"),
                ("変換と保存", "Ctrl+S で原本を保存。Excel 出力は全シート"),
                (
                    "中止 / やり直し",
                    "Esc / Ctrl+Z / Ctrl+Y。F4 で直前の書式などを再適用",
                ),
            ] {
                ui.label(emphasis(title));
                ui.label(action);
                ui.end_row();
            }
        });
    ui.label(subtle("Macでは多くの Ctrl 操作を ⌘ でも使えます。"));
}
