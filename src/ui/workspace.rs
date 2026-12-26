use super::*;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use storage::{Lease, Recovery};

pub(super) struct RecoverySource {
    path: PathBuf,
    revision: String,
}

#[derive(Default)]
pub(super) struct Workspace {
    pub editor: Editor,
    pub path: Option<PathBuf>,
    lease: Option<Lease>,
    revision: Option<String>,
    untitled: bool,
    pub recovery_source: Option<RecoverySource>,
}
impl Workspace {
    pub fn dirty(&self) -> bool {
        self.untitled || self.editor.dirty()
    }
    pub fn read_only(&self) -> bool {
        self.path.is_some() && self.lease.is_none()
    }
    pub fn name(&self) -> String {
        self.path
            .as_deref()
            .and_then(Path::file_name)
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| {
                if self.recovery_source.is_some() {
                    "復旧した図面".into()
                } else {
                    "無題".into()
                }
            })
    }
    pub fn open(path: &Path) -> Result<(Self, Option<String>)> {
        let path = storage::normalize(path)?;
        let result = Lease::acquire(&path);
        let (doc, revision) = storage::read(&path)?;
        let (lease, msg) = match result {
            Ok(l) => (Some(l), None),
            Err(err) => (None, Some(format!("読み取り専用で開きました。{err}"))),
        };
        Ok((
            Self {
                editor: Editor::from_document(doc)?,
                path: Some(path),
                lease,
                revision: Some(revision),
                ..Default::default()
            },
            msg,
        ))
    }
    #[cfg(any(test, feature = "ui-test"))]
    pub fn example() -> Result<Self> {
        Ok(Self {
            editor: Editor::from_document(sample::example()?)?,
            untitled: true,
            ..Default::default()
        })
    }
    pub fn from_example(key: &str) -> Result<Self> {
        Ok(Self {
            editor: Editor::from_document(sample::example_sheet(key)?)?,
            ..Default::default()
        })
    }
    pub fn recovered(path: &Path) -> Result<Self> {
        let source = Lease::acquire(path)?;
        let (doc, revision) = storage::read(source.path())?;
        Ok(Self {
            editor: Editor::from_document(doc)?,
            untitled: true,
            recovery_source: Some(RecoverySource {
                path: source.path().to_owned(),
                revision,
            }),
            ..Default::default()
        })
    }
    pub fn save(&mut self) -> Result<()> {
        let lease = self
            .lease
            .as_mut()
            .ok_or_else(|| Error::new("read_only", "別名で保存してください"))?;
        self.revision = Some(lease.save(self.editor.doc(), self.revision.as_deref())?);
        self.untitled = false;
        self.editor.mark_saved();
        Ok(())
    }
    pub fn save_as(&mut self, path: &Path, expected: Option<&str>) -> Result<()> {
        let path = storage::normalize(path)?;
        ensure!(
            path.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("ncad")),
            "文書の拡張子は .ncad を指定してください"
        );
        if self.path.as_ref() == Some(&path) {
            return self.save();
        }
        if let Some(src) = &self.recovery_source {
            ensure!(path != src.path, "復旧データとは別の名前で保存してください");
        }
        let mut lease = Lease::acquire(&path)?;
        let rev = lease.save(self.editor.doc(), expected)?;
        self.path = Some(path);
        self.lease = Some(lease);
        self.revision = Some(rev);
        self.untitled = false;
        self.editor.mark_saved();
        Ok(())
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum Mode {
    #[default]
    Rough,
    Logical,
    Physical,
    Table,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub(super) struct Settings {
    pub grid: bool,
    pub left: bool,
    pub right: bool,
    pub zoom: f32,
    pub mode: Mode,
    pub favorites: Vec<String>,
    pub recent: Vec<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            grid: true,
            left: true,
            right: true,
            zoom: 1.,
            mode: Mode::Rough,
            favorites: vec![],
            recent: vec![],
        }
    }
}

#[derive(Default)]
pub(super) struct Local {
    folder: Option<PathBuf>,
    pub settings_warning: Option<String>,
    pub temporary_view: bool,
    backup: Option<Recovery>,
    last_serial: Option<u64>,
    next_backup: Option<Instant>,
    pub available: Vec<PathBuf>,
}
impl Local {
    pub fn init(folder: PathBuf) -> Result<(Self, Settings)> {
        std::fs::create_dir_all(&folder)?;
        let folder = std::fs::canonicalize(folder)?;
        drop(tempfile::tempfile_in(&folder)?);
        let available = storage::recoverable(&folder)?;
        let settings = folder.join("view.json");
        let mut settings_warning = None;
        let mut prefs = if settings.is_file() {
            storage::bounded_read(&settings, 1024 * 1024)
                .and_then(|s| Ok(serde_json::from_slice::<Settings>(&s)?))
                .unwrap_or_else(|e| {
                    settings_warning = Some(format!(
                        "表示設定を読み込めないため初期値を使います。view.json は変更しません。{e}"
                    ));
                    Settings::default()
                })
        } else {
            Settings::default()
        };
        prefs.zoom = prefs.zoom.clamp(0.25, 3.);
        Ok((
            Self {
                folder: Some(folder),
                settings_warning,
                available,
                ..Default::default()
            },
            prefs,
        ))
    }
    pub fn parts_path(&self) -> Option<PathBuf> {
        self.folder
            .as_ref()
            .map(|p| p.join(format!("parts-v{}.ncadlib", parts::VERSION)))
    }
    pub fn save_settings(&self, prefs: &Settings) -> Result<()> {
        if let Some(folder) = &self.folder
            && self.settings_warning.is_none()
            && !self.temporary_view
        {
            storage::write_output(
                &folder.join("view.json"),
                &serde_json::to_vec_pretty(prefs)?,
            )?;
        }
        Ok(())
    }
    pub fn forget(&mut self, source: &RecoverySource) -> Result<()> {
        if let Some(folder) = &self.folder {
            storage::dismiss_snapshot(folder, &source.path, &source.revision)?;
            self.available.retain(|x| x != &source.path);
        }
        Ok(())
    }
    pub fn clear(&mut self) -> Result<()> {
        self.last_serial = None;
        self.next_backup = None;
        if let Some(r) = &mut self.backup {
            r.clear()?;
        }
        self.backup = None;
        Ok(())
    }
    pub fn update(&mut self, ctx: &Context, ws: &Workspace) -> Result<()> {
        if self.folder.is_none() {
            return Ok(());
        }
        if !ws.dirty() {
            if self.backup.is_some() || self.next_backup.is_some() {
                self.clear()?;
            }
            return Ok(());
        }
        let serial = ws.editor.serial();
        if self.last_serial == Some(serial) {
            return Ok(());
        }
        let now = Instant::now();
        let deadline = *self
            .next_backup
            .get_or_insert_with(|| now + Duration::from_secs(3));
        if now >= deadline {
            self.next_backup = Some(now + Duration::from_secs(15));
            ctx.request_repaint_after(Duration::from_secs(15));
            self.checkpoint(ws)?;
        } else {
            ctx.request_repaint_after(deadline - now);
        }
        Ok(())
    }
    pub fn checkpoint(&mut self, ws: &Workspace) -> Result<()> {
        let Some(folder) = &self.folder else {
            return Ok(());
        };
        if !ws.dirty() {
            return self.clear();
        }
        if self.backup.is_none() {
            self.backup = Some(Recovery::create(folder)?);
        }
        if let Some(backup) = &mut self.backup {
            backup.write(ws.editor.doc())?;
        }
        self.next_backup = None;
        self.last_serial = Some(ws.editor.serial());
        Ok(())
    }
}
