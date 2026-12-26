//! A stable sidecar holds the OS lock while the data file is replaced.
//! No component interprets recovery snapshots as edits to the original file.
use crate::*;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    env,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Count the actual pretty-printed representation, including escaping,
/// indentation and the final newline, without allocating a second document.
pub(crate) fn encoded_size(value: &impl serde::Serialize) -> Result<usize> {
    struct Counter(usize);
    impl Write for Counter {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0 = self.0.saturating_add(bytes.len());
            if self.0 > MAX_DOCUMENT {
                return Err(std::io::ErrorKind::FileTooLarge.into());
            }
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut count = Counter(1);
    let result = serde_json::to_writer_pretty(&mut count, value);
    ensure!(
        count.0 <= MAX_DOCUMENT,
        "保存サイズが 32 MiB を超えています"
    );
    result?;
    Ok(count.0)
}

// The first schema-2 test builds linked each enclosure to its wires. Keep
// their saved coordinates and leave the actual wires untouched on import.
pub(crate) fn detach_frames(sheet: &mut Sheet, presets: &[Preset]) -> Result<HashSet<Id>> {
    let mut detached = HashSet::new();
    let mut frames = sheet
        .shapes
        .iter_mut()
        .filter(|s| s.kind == Kind::Trunk && !s.members.is_empty())
        .peekable();
    if frames.peek().is_none() {
        return Ok(detached);
    }
    let mut wires: HashSet<_> = sheet
        .links
        .iter()
        .filter(|l| l.relation == Relation::Network && !l.is_trunk())
        .map(|l| l.id)
        .collect();
    let definitions: HashMap<_, _> = presets
        .iter()
        .filter(|p| p.category == Category::Network)
        .map(|p| (p.id, p))
        .collect();
    for s in frames {
        ensure!(
            s.members.len() >= 2
                && s.members.iter().all(|id| wires.remove(id))
                && validation::unique(&s.imported_networks),
            "トランク枠の参照先を確認してください"
        );
        s.members.clear();
        if s.imported_networks.is_empty() {
            continue;
        }
        let note = s.attrs.entry("notes".into()).or_default();
        if !note.is_empty() {
            note.push('\n');
        }
        note.push_str("追加の許可 VLAN　");
        for (i, id) in s.imported_networks.drain(..).enumerate() {
            let p = definitions
                .get(&id)
                .ok_or_else(|| Error::invalid("トランク枠のネットワーク定義が見つかりません"))?;
            if i > 0 {
                note.push('、');
            }
            let tag = p.network_preview();
            note.push_str(if tag.is_empty() { &p.name } else { &tag });
            validation::text(note, 1024)?;
            detached.insert(id);
        }
    }
    Ok(detached)
}

pub fn decode(bytes: &[u8]) -> Result<Document> {
    ensure!(bytes.len() <= MAX_DOCUMENT, "文書が 32 MiB を超えています");
    #[derive(serde::Deserialize)]
    struct Header {
        #[serde(rename = "schemaVersion")]
        schema_version: u32,
    }
    let header: Header = serde_json::from_slice(bytes)?;
    if header.schema_version != SCHEMA_VERSION {
        return Err(Error::new(
            "unsupported_version",
            format!(
                "未対応の文書形式です（バージョン {}）。上書きできません",
                header.schema_version
            ),
        ));
    }
    let mut doc: Document = serde_json::from_slice(bytes)?;
    for sheet in &mut doc.sheets {
        detach_frames(sheet, &doc.presets)?;
    }
    doc.validate()?;
    encoded_size(&doc)?;
    Ok(doc)
}
pub fn encode(doc: &Document) -> Result<Vec<u8>> {
    doc.validate()?;
    let mut bytes = Vec::with_capacity(encoded_size(doc)?);
    serde_json::to_writer_pretty(&mut bytes, doc)?;
    bytes.push(b'\n');
    Ok(bytes)
}
pub fn bounded_read(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let f = File::open(path)?;
    let meta = f.metadata()?;
    ensure!(
        meta.is_file() && meta.len() <= limit as u64,
        "ファイルの形式またはサイズが上限を超えています"
    );
    let mut buf = Vec::with_capacity(meta.len() as usize);
    f.take(limit as u64 + 1).read_to_end(&mut buf)?;
    ensure!(buf.len() <= limit, "ファイルのサイズが上限を超えています");
    Ok(buf)
}
pub fn read(path: &Path) -> Result<(Document, String)> {
    let bytes = bounded_read(path, MAX_DOCUMENT)?;
    Ok((decode(&bytes)?, hash(&bytes)))
}
pub fn revision(path: &Path) -> Result<Option<String>> {
    if !path.try_exists()? {
        return Ok(None);
    }
    Ok(Some(hash(&bounded_read(path, MAX_DOCUMENT)?)))
}
pub fn normalize(path: &Path) -> Result<PathBuf> {
    if path.try_exists()? {
        return Ok(fs::canonicalize(path)?);
    }
    ensure!(
        fs::symlink_metadata(path).is_err(),
        "参照先が存在しないリンクです"
    );
    let name = path
        .file_name()
        .ok_or_else(|| Error::invalid("保存先ファイル名を指定してください"))?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    Ok(fs::canonicalize(parent)?.join(name))
}
fn writable(path: &Path) -> Result<()> {
    #[cfg(windows)]
    {
        let name = path.to_string_lossy();
        ensure!(
            !name.starts_with(r"\\?\UNC\")
                && (!name.starts_with(r"\\") || name.starts_with(r"\\?\")),
            "ネットワーク共有では排他を保証できません。ローカルに別名保存してください"
        );
    }
    if path.try_exists()? {
        let meta = path.symlink_metadata()?;
        ensure!(
            meta.is_file() && !meta.permissions().readonly(),
            "読み取り専用です。書き込み可能な場所へ別名保存してください"
        );
        // Sidecar locks cannot cover independent hard-link names. Checking
        // again at save time also catches aliases created during editing.
        #[cfg(unix)]
        let links = {
            use std::os::unix::fs::MetadataExt;
            meta.nlink()
        };
        #[cfg(windows)]
        let links = winapi_util::file::information(File::open(path)?)?.number_of_links();
        #[cfg(any(unix, windows))]
        ensure!(links == 1, "ハードリンクされた文書は別名保存してください");
    }
    Ok(())
}

#[derive(Debug)]
pub struct Lease {
    path: PathBuf,
    _guard: File,
}
impl Lease {
    pub fn acquire(path: &Path) -> Result<Self> {
        let path = normalize(path)?;
        writable(&path)?;
        let mut lock = path
            .file_name()
            .ok_or_else(|| Error::invalid("ファイル名が不正です"))?
            .to_os_string();
        lock.push(".lock");
        let lock = path.with_file_name(lock);
        if let Ok(meta) = fs::symlink_metadata(&lock) {
            ensure!(meta.is_file(), "ロックファイルが不正です");
        }
        let guard = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock)?;
        guard.try_lock().map_err(|e| match e {
            fs::TryLockError::WouldBlock => Error::new(
                "locked",
                "ほかの NetCAD が編集中です。読み取り専用で開くか、別名保存してください",
            ),
            fs::TryLockError::Error(e) => Error::from(e),
        })?;
        Ok(Self {
            path,
            _guard: guard,
        })
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
    // Recovery names are unique and never reused once the snapshot is gone.
    // Ordinary documents deliberately keep a stable sidecar across saves.
    fn retire_snapshot_lock(&self) {
        if !is_snapshot(&self.path) || !matches!(self.path.try_exists(), Ok(false)) {
            return;
        }
        let sidecar = self.path.with_extension("ncad.lock");
        if sidecar
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() == 0)
        {
            let _ = fs::remove_file(sidecar);
        }
    }
    pub fn save(&mut self, doc: &Document, expected: Option<&str>) -> Result<String> {
        let bytes = encode(doc)?;
        self.replace(&bytes, expected, || read(&self.path).map(|_| ()))
    }

    pub fn save_library(&self, library: &parts::Library, expected: Option<&str>) -> Result<String> {
        ensure!(
            self.path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("ncadlib")),
            "部品集の拡張子は .ncadlib です"
        );
        self.replace(&library.encode()?, expected, || {
            parts::Library::read(&self.path).map(|_| ())
        })
    }

    fn replace(
        &self,
        bytes: &[u8],
        expected: Option<&str>,
        check_original: impl FnOnce() -> Result<()>,
    ) -> Result<String> {
        let check = || -> Result<()> {
            writable(&self.path)?;
            let current = revision(&self.path)?;
            if current.as_deref() != expected {
                return Err(Error::new(
                    "conflict",
                    "外部でファイルが変更されました。別名保存するか、最新の内容を開き直してください",
                ));
            }
            Ok(())
        };
        check()?;
        if expected.is_some() {
            check_original()?;
        }
        write_checked(&self.path, bytes, check)?;
        Ok(hash(bytes))
    }
}
fn write_checked(path: &Path, bytes: &[u8], check: impl FnOnce() -> Result<()>) -> Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| Error::invalid("保存先が不正です"))?;
    let mut tmp = NamedTempFile::new_in(dir)?;
    tmp.write_all(bytes)?;
    if let Ok(meta) = path.metadata() {
        tmp.as_file().set_permissions(meta.permissions())?;
    }
    tmp.as_file().sync_all()?;
    check()?;
    tmp.persist(path).map_err(|e| {
        Error::new(
            "save_failed",
            format!("ファイルを置換できません。{}", e.error),
        )
    })?;
    #[cfg(unix)]
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}
/// For generated exports and per-user view settings, never native overwrites.
pub fn write_output(path: &Path, bytes: &[u8]) -> Result<()> {
    ensure!(
        !path.symlink_metadata().is_ok_and(|m| m.is_symlink()),
        "出力先がシンボリックリンクです。別の名前を指定してください"
    );
    let actual = normalize(path)?;
    ensure!(
        !["ncad", "lock"].iter().any(|ext| actual
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case(ext))),
        "文書やロックファイルに出力できません"
    );
    writable(&actual)?;
    write_checked(&actual, bytes, || writable(&actual))
}
pub fn user_folder() -> Result<PathBuf> {
    let home = |var: &str| env::var_os(var).map(PathBuf::from);
    let root = if cfg!(windows) {
        home("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        home("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        home("XDG_STATE_HOME").or_else(|| home("HOME").map(|h| h.join(".local/state")))
    };
    let root = root
        .ok_or_else(|| Error::new("no_state_dir", "設定と復旧用の保存先を決定できません"))?
        .join("NetCAD");
    fs::create_dir_all(&root)?;
    Ok(root)
}

pub struct Recovery {
    lease: Lease,
    revision: Option<String>,
}
impl Recovery {
    pub fn create(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir)?;
        let path = dir.join(format!("recover-{}.ncad", Id::new_v4()));
        Ok(Self {
            lease: Lease::acquire(&path)?,
            revision: None,
        })
    }
    pub fn write(&mut self, doc: &Document) -> Result<()> {
        self.revision = Some(self.lease.save(doc, self.revision.as_deref())?);
        Ok(())
    }
    pub fn clear(&mut self) -> Result<()> {
        if let Some(expected) = &self.revision {
            ensure!(
                revision(self.lease.path())?.as_ref() == Some(expected),
                "復旧データが外部で変更されています"
            );
            fs::remove_file(self.lease.path())?;
            self.revision = None;
        }
        Ok(())
    }
}
impl Drop for Recovery {
    fn drop(&mut self) {
        if self.revision.is_none() {
            self.lease.retire_snapshot_lock();
        }
    }
}
fn is_snapshot(path: &Path) -> bool {
    path.file_name()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix("recover-"))
        .and_then(|s| s.strip_suffix(".ncad"))
        .is_some_and(|s| Id::parse_str(s).is_ok())
}
pub fn recoverable(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files = vec![];
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_file() && is_snapshot(&path) && Lease::acquire(&path).is_ok() {
            files.push(path);
        }
    }
    files.sort_by_key(|p| std::cmp::Reverse(p.metadata().and_then(|m| m.modified()).ok()));
    Ok(files)
}
pub fn dismiss_snapshot(dir: &Path, path: &Path, expected: &str) -> Result<()> {
    ensure!(
        is_snapshot(path) && path.parent() == Some(dir) && path.symlink_metadata()?.is_file(),
        "復旧ファイルではありません"
    );
    let lock = Lease::acquire(path)?;
    ensure!(
        revision(lock.path())?.as_deref() == Some(expected),
        "復旧ファイルが変更されたため、削除せずに残しました"
    );
    fs::remove_file(path)?;
    lock.retire_snapshot_lock();
    Ok(())
}

/// Headless tools must not overwrite an existing deliverable, even if one is
/// created between rendering and the final rename.
pub fn create_output(path: &Path, bytes: &[u8]) -> Result<()> {
    let actual = normalize(path)?;
    ensure!(
        !["ncad", "lock"].iter().any(|ext| actual
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case(ext))),
        "元文書には出力できません"
    );
    let dir = actual
        .parent()
        .ok_or_else(|| Error::invalid("保存先が不正です"))?;
    let mut temp = NamedTempFile::new_in(dir)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(&actual).map_err(|e| {
        if e.error.kind() == std::io::ErrorKind::AlreadyExists {
            Error::new(
                "exists",
                "同名のファイルがあります。別の出力先を指定してください",
            )
        } else {
            Error::from(e.error)
        }
    })?;
    Ok(())
}
