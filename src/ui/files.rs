use super::*;
use rfd::FileDialog;

/// Only a catalog key crosses the process boundary. The parent never changes
/// its active document, recovery lease or save target to display a sample.
pub(super) fn launch_example(executable: &Path, key: &str) -> Result<()> {
    let info = sample::example_info(key)?;
    let mut child = std::process::Command::new(executable)
        .args(["--example", info.key])
        .env_remove("NETCAD_TEST_OUTPUT")
        .spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
pub(super) fn open_example_window(key: &str) -> Result<()> {
    launch_example(&std::env::current_exe()?, key)
}

fn extension(path: PathBuf, ext: &str) -> PathBuf {
    if path.extension().is_none() {
        path.with_extension(ext)
    } else {
        path
    }
}
fn choose_target(ws: &Workspace, ext: &str) -> Option<PathBuf> {
    let label = match ext {
        "ncad" => "NetCAD 図面",
        "xlsx" => "Excel ブック",
        "svg" => "SVG 画像",
        _ => "PNG 画像",
    };
    let mut dialog = FileDialog::new().add_filter(label, &[ext]);
    let mut stem = "無題".to_string();
    if let Some(path) = &ws.path {
        if let Some(parent) = path.parent() {
            dialog = dialog.set_directory(parent);
        }
        if let Some(name) = path.file_stem() {
            stem = name.to_string_lossy().into_owned();
        }
    }
    dialog
        .set_file_name(format!("{stem}.{ext}"))
        .save_file()
        .map(|path| extension(path, ext))
}
impl App {
    pub fn init(
        path: Option<PathBuf>,
        example: Option<&sample::ExampleInfo>,
        clipboard: clipboard::Clipboard,
    ) -> Self {
        let mut app = Self {
            clipboard,
            ..Default::default()
        };
        let init = storage::user_folder().and_then(Local::init);
        let warning;
        match init {
            Ok((local, prefs)) => {
                warning = local.settings_warning.clone();
                app.local = local;
                app.prefs = prefs;
            }
            Err(e) => warning = Some(format!("表示設定・自動復旧が利用できません。{e}")),
        }
        if let Some(info) = example {
            app.local.temporary_view = true;
            match Workspace::from_example(info.key) {
                Ok(ws) => {
                    app.ws = ws;
                    app.view.fit = true;
                    app.prefs.mode = info.usage.into();
                    app.prefs.left = true;
                    app.prefs.right = true;
                }
                Err(e) => app.warn(e),
            }
        } else if let Some(path) = path {
            app.proceed(Next::Open(path));
        } else if !app.local.available.is_empty() {
            app.modal(Dialog::Recovery);
        }
        if let Err(e) = app.catalog.load(&app.local) {
            app.warn(format!(
                "マイ部品を開けません。保存済みの部品集は変更しません。{e}"
            ));
        } else if let Some(text) = warning {
            app.warn(text);
        }
        app
    }
    pub fn open_dialog(&mut self) {
        if let Some(path) = FileDialog::new()
            .add_filter("NetCAD 図面", &["ncad"])
            .pick_file()
        {
            self.request(Next::Open(path));
        }
    }
    pub fn request(&mut self, next: Next) {
        if !self.commit_text() {
            return;
        }
        if matches!(next, Next::Quit) && self.job.is_some() {
            self.warn("出力処理が終わってから閉じてください");
            return;
        }
        if let Next::Open(path) = &next
            && self.ws.path.is_some()
            && storage::normalize(path).ok() == self.ws.path
        {
            self.notify("この図面はすでに開いています");
            return;
        }
        if self.ws.dirty() {
            self.modal(Dialog::Unsaved(next));
        } else {
            self.proceed(next);
        }
    }
    pub fn proceed(&mut self, next: Next) {
        let fit = !matches!(next, Next::Blank | Next::Quit);
        let quit = matches!(next, Next::Quit);
        let candidate = match next {
            Next::Quit | Next::Blank => Ok((Workspace::default(), None)),
            #[cfg(any(test, feature = "ui-test"))]
            Next::Sample => Workspace::example().map(|ws| (ws, None)),
            Next::Open(path) => Workspace::open(&path),
            Next::Recover(path) => Workspace::recovered(&path).map(|ws| {
                (
                    ws,
                    Some("復旧したコピーです。別名で保存してください".into()),
                )
            }),
        };
        let (ws, msg) = match candidate {
            Ok(x) => x,
            Err(e) => {
                self.warn(e);
                return;
            }
        };
        self.dialog = None;
        self.notice = None;
        if let Err(e) = self.local.clear() {
            self.warn(e);
        }
        if quit {
            if let Err(e) = self.local.save_settings(&self.prefs) {
                self.warn(e);
            }
            self.quitting = true;
            return;
        }
        self.ws = ws;
        self.lib = Library::default();
        self.view = View {
            fit,
            ..Default::default()
        };
        self.cancel();
        self.focus = Focus::Canvas;
        self.focus_next = false;
        self.show_format = false;
        self.request_paste = false;
        self.clip = None;
        self.last = None;
        self.cell(pt(0, 0), false);
        if let Some(msg) = msg {
            self.warn(msg);
        }
    }
    pub fn save(&mut self, as_new: bool) -> bool {
        if !self.commit_text() {
            return false;
        }
        let result = if as_new || self.ws.path.is_none() || self.ws.read_only() {
            let Some(path) = choose_target(&self.ws, "ncad") else {
                return false;
            };
            storage::revision(&path).and_then(|rev| self.ws.save_as(&path, rev.as_deref()))
        } else {
            self.ws.save()
        };
        match result {
            Ok(()) => {
                self.notify(format!("{} を保存しました", self.ws.name()));
                if let Err(e) = self.local.clear() {
                    self.warn(e);
                }
                if let Some(src) = self.ws.recovery_source.take()
                    && let Err(e) = self.local.forget(&src)
                {
                    self.warn(e);
                }
                true
            }
            Err(e) => {
                self.warn(e);
                false
            }
        }
    }
    pub fn export(&mut self, ctx: &Context, ext: &str) {
        if self.job.is_some() || !self.commit_text() {
            return;
        }
        if ext == "xlsx" {
            let ids = self.edit().doc().sheets.iter().map(|s| s.id).collect();
            self.modal(Dialog::Excel(ids));
        } else {
            self.export_to_file(ctx, ext, None);
        }
    }
    pub(super) fn export_to_file(&mut self, ctx: &Context, ext: &str, selected: Option<Vec<Id>>) {
        if self.job.is_some() || selected.as_ref().is_some_and(Vec::is_empty) {
            return;
        }
        let Some(path) = choose_target(&self.ws, ext) else {
            return;
        };
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(ext))
        {
            self.warn(format!("拡張子 .{ext} を指定してください"));
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let doc = self.edit().snapshot();
        let sheet = self.index();
        self.job = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = if let Some(ids) = selected {
                export::xlsx_sheets(&doc, &ids).and_then(|output| {
                    storage::write_output(&path, &output.bytes)?;
                    Ok(output.warnings)
                })
            } else {
                export::write(&path, &doc, sheet)
            };
            let result = result.map(|warnings| {
                let mut message = format!(
                    "{} を出力しました",
                    path.file_name().unwrap_or_default().to_string_lossy()
                );
                for warning in warnings {
                    message.push('\n');
                    message.push_str(&warning);
                }
                message
            });
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
    pub fn poll_job(&mut self) {
        let Some(rx) = &self.job else { return };
        match rx.try_recv() {
            Ok(Ok(message)) => self.notify(message),
            Ok(Err(e)) => self.warn(e),
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => self.warn("出力に失敗しました。保存先と図面を確認してください"),
        }
        self.job = None;
    }
    pub fn import_asset(&mut self) {
        let Some(path) = FileDialog::new()
            .add_filter("SVG 画像", &["svg"])
            .pick_file()
        else {
            return;
        };
        let data = storage::bounded_read(&path, assets::MAX_SVG_BYTES).and_then(|bytes| {
            String::from_utf8(bytes).map_err(|_| Error::invalid("SVG は UTF-8 で保存してください"))
        });
        let svg = match data {
            Ok(s) => s,
            Err(e) => {
                self.warn(e);
                return;
            }
        };
        let id = Id::new_v4();
        let name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if self.exec(Command::AddAsset {
            asset: Asset { id, name, svg },
        }) {
            self.use_tool(Tool::Asset(id));
        }
    }
}
