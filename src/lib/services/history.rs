use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs::OpenOptions,
    path::{Path, PathBuf},
    sync::LazyLock,
    time::{SystemTime, UNIX_EPOCH},
};

static SESSION_OWNER: LazyLock<String> = LazyLock::new(|| {
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("{}-{}", std::process::id(), started.as_nanos())
});

pub(crate) const MAX_RECENT: usize = 7;
pub(crate) const RECENT_LIMIT: usize = 50;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ReadingPosition {
    pub page: usize,
    pub sheet: usize,
    pub row: usize,
    pub column: usize,
    pub fit: u8,
    pub zoom: f32,
}

impl Default for ReadingPosition {
    fn default() -> Self {
        Self {
            page: 0,
            sheet: 0,
            row: 0,
            column: 0,
            fit: 1,
            zoom: 1.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Bookmark {
    pub path: PathBuf,
    pub position: ReadingPosition,
    pub scroll: BookmarkScroll,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct BookmarkScroll {
    pub page_width: u32,
    pub x: f32,
    pub y_in_page: f32,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct HistoryData {
    recent: Vec<PathBuf>,
    positions: Vec<(PathBuf, ReadingPosition)>,
    bookmarks: Vec<Bookmark>,
    session: Vec<PathBuf>,
    #[serde(alias = "session_tabs")]
    session_documents: Vec<(PathBuf, Vec<u64>)>,
    session_owner: String,
    position_revision: u64,
}

#[derive(Deserialize)]
struct LegacyEntry {
    path: PathBuf,
    #[serde(flatten)]
    position: ReadingPosition,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum HistoryFile {
    Current(HistoryData),
    Legacy(Vec<LegacyEntry>),
}

pub struct History {
    data: HistoryData,
    path: PathBuf,
}

#[derive(Clone, Copy)]
pub enum HistoryScope {
    Recent,
    Positions,
    Session,
}

impl History {
    pub fn load(directory: &Path) -> Self {
        let path = directory.join("recent.json");
        let data = Self::read(&path);
        Self { data, path }
    }

    fn read(path: &Path) -> HistoryData {
        match std::fs::read(path) {
            Ok(bytes) => match serde_json::from_slice::<HistoryFile>(&bytes) {
                Ok(HistoryFile::Current(data)) => data,
                Ok(HistoryFile::Legacy(entries)) => HistoryData {
                    recent: entries.iter().map(|entry| entry.path.clone()).collect(),
                    positions: entries
                        .into_iter()
                        .map(|entry| (entry.path, entry.position))
                        .collect(),
                    ..HistoryData::default()
                },
                Err(error) => {
                    tracing::warn!(%error, "Ignoring invalid document history");
                    HistoryData::default()
                }
            },
            Err(error) => {
                if error.kind() != std::io::ErrorKind::NotFound {
                    tracing::warn!(%error, "Cannot read history");
                }
                HistoryData::default()
            }
        }
    }

    pub fn recent(&self) -> &[PathBuf] {
        &self.data.recent
    }

    pub fn restorable_document(&self) -> Option<&Path> {
        self.data
            .session
            .iter()
            .find(|path| path.is_file())
            .map(PathBuf::as_path)
    }

    pub fn session(&self) -> &[PathBuf] {
        &self.data.session
    }

    pub fn has_positions(&self) -> bool {
        !self.data.positions.is_empty()
    }

    pub fn position(&self, path: &Path) -> Option<&ReadingPosition> {
        self.data
            .positions
            .iter()
            .find(|(key, _)| key == path)
            .map(|(_, position)| position)
    }

    pub fn position_revision(&self) -> u64 {
        self.data.position_revision
    }

    pub(crate) fn bookmarks(&self) -> &[Bookmark] {
        &self.data.bookmarks
    }

    pub(crate) fn has_bookmark(&self, path: &Path, page: usize) -> bool {
        self.bookmarks()
            .iter()
            .any(|bookmark| bookmark.path == path && bookmark.position.page == page)
    }

    pub(crate) fn add_bookmark(&mut self, bookmark: Bookmark) -> Result<()> {
        self.update(|data, _| {
            if data.bookmarks.iter().any(|existing| {
                existing.path == bookmark.path && existing.position.page == bookmark.position.page
            }) {
                return false;
            }
            data.bookmarks.insert(0, bookmark);
            true
        })
    }

    pub(crate) fn remove_bookmark(&mut self, path: &Path, page: usize) -> Result<()> {
        self.update(|data, _| {
            let count = data.bookmarks.len();
            data.bookmarks
                .retain(|bookmark| bookmark.path != path || bookmark.position.page != page);
            data.bookmarks.len() != count
        })
    }

    pub fn record_document(
        &mut self,
        window: u64,
        opened: Option<&Path>,
        recent_limit: Option<usize>,
    ) -> Result<()> {
        self.update(|data, session_owner| {
            if data.session_owner != session_owner {
                if opened.is_none() {
                    return false;
                }
                data.session_documents.clear();
                session_owner.clone_into(&mut data.session_owner);
            }
            for (_, windows) in &mut data.session_documents {
                windows.retain(|&id| id != window);
            }
            if let Some(path) = opened {
                if let Some(limit) = recent_limit {
                    move_to_front(&mut data.recent, path, limit);
                }
                let mut windows = data
                    .session_documents
                    .iter()
                    .position(|(tab, _)| tab == path)
                    .map(|index| data.session_documents.remove(index).1)
                    .unwrap_or_default();
                if !windows.contains(&window) {
                    windows.push(window);
                }
                data.session_documents.insert(0, (path.into(), windows));
            }
            data.sync_session();
            true
        })
    }

    pub fn retain_session_windows(&mut self, open_windows: &[u64]) -> Result<()> {
        self.update(|data, session_owner| {
            if data.session_owner != session_owner {
                return false;
            }
            for (_, windows) in &mut data.session_documents {
                windows.retain(|id| open_windows.contains(id));
            }
            data.sync_session();
            true
        })
    }

    pub fn set_position(
        &mut self,
        path: &Path,
        revision: u64,
        position: ReadingPosition,
    ) -> Result<()> {
        self.update(|data, _| {
            if data.position_revision != revision {
                return false;
            }
            data.positions.retain(|(key, _)| key != path);
            data.positions.push((path.into(), position));
            true
        })
    }

    pub fn trim_recent(&mut self, limit: usize) -> Result<()> {
        self.update(|data, _| {
            if data.recent.len() <= limit {
                return false;
            }
            data.recent.truncate(limit);
            true
        })
    }

    pub fn remove_recent(&mut self, path: &Path) -> Result<()> {
        self.update(|data, _| {
            data.recent.retain(|entry| entry != path);
            true
        })
    }

    pub fn clear(&mut self, scope: HistoryScope) -> Result<()> {
        self.update(|data, _| {
            match scope {
                HistoryScope::Recent => data.recent.clear(),
                HistoryScope::Positions => {
                    data.positions.clear();
                    data.position_revision = data.position_revision.wrapping_add(1);
                }
                HistoryScope::Session => {
                    data.session.clear();
                    data.session_documents.clear();
                }
            }
            true
        })
    }

    pub fn clear_all(&mut self) -> Result<()> {
        self.update(|data, _| {
            *data = HistoryData {
                bookmarks: std::mem::take(&mut data.bookmarks),
                position_revision: data.position_revision.wrapping_add(1),
                ..HistoryData::default()
            };
            true
        })
    }

    fn update(&mut self, mutate: impl FnOnce(&mut HistoryData, &str) -> bool) -> Result<()> {
        let parent = self.path.parent().context("Invalid history path")?;
        std::fs::create_dir_all(parent)?;
        // The lock stays on its own inode when recent.json is atomically replaced.
        let lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(parent.join("recent.lock"))?;
        lock.lock()?;
        let mut data = Self::read(&self.path);
        if mutate(&mut data, &SESSION_OWNER) {
            let mut temp = tempfile::NamedTempFile::new_in(parent)?;
            serde_json::to_writer_pretty(&mut temp, &data)?;
            temp.persist(&self.path).context("Cannot persist history")?;
        }
        self.data = data;
        Ok(())
    }
}

impl HistoryData {
    fn sync_session(&mut self) {
        self.session_documents
            .retain(|(_, windows)| !windows.is_empty());
        self.session = self
            .session_documents
            .iter()
            .take(RECENT_LIMIT)
            .map(|(path, _)| path.clone())
            .collect();
    }
}

fn move_to_front(entries: &mut Vec<PathBuf>, path: &Path, limit: usize) {
    entries.retain(|entry| entry != path);
    entries.insert(0, path.into());
    entries.truncate(limit);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documents_open_in_multiple_windows_share_a_session() {
        let temp = tempfile::tempdir().unwrap();
        let first_path = Path::new("first.pdf");
        let second_path = Path::new("second.pdf");
        let mut first = History::load(temp.path());
        let mut second = History::load(temp.path());

        first.record_document(1, Some(first_path), None).unwrap();
        second.record_document(2, Some(second_path), None).unwrap();

        let history = History::load(temp.path());
        assert_eq!(history.session(), [second_path, first_path]);
        assert!(history.recent().is_empty());
    }

    #[test]
    fn session_forgets_closed_and_replaced_documents_without_changing_recents() {
        let temp = tempfile::tempdir().unwrap();
        let mut history = History::load(temp.path());
        let first = Path::new("first.pdf");
        let shared = Path::new("shared.pdf");
        let replacement = Path::new("replacement.pdf");

        history.record_document(1, Some(first), Some(5)).unwrap();
        history.record_document(2, Some(shared), Some(5)).unwrap();
        history
            .record_document(1, Some(replacement), Some(5))
            .unwrap();

        let saved = History::load(temp.path());
        assert_eq!(saved.session(), [replacement, shared]);
        assert_eq!(saved.recent(), [replacement, shared, first]);

        history.retain_session_windows(&[1]).unwrap();
        assert_eq!(History::load(temp.path()).session(), [replacement]);
        history.record_document(1, None, None).unwrap();
        assert!(History::load(temp.path()).session().is_empty());
    }

    #[test]
    fn startup_picks_one_existing_document_from_legacy_session_history() {
        let temp = tempfile::tempdir().unwrap();
        let missing = temp.path().join("missing.pdf");
        let newest = temp.path().join("newest.pdf");
        let older = temp.path().join("older.pdf");
        std::fs::write(&newest, "").unwrap();
        std::fs::write(&older, "").unwrap();
        let legacy = serde_json::json!({ "session": [missing, newest, older] });
        std::fs::write(temp.path().join("recent.json"), legacy.to_string()).unwrap();

        let mut history = History::load(temp.path());
        assert_eq!(history.restorable_document(), Some(newest.as_path()));
        history.clear(HistoryScope::Session).unwrap();
        assert_eq!(history.restorable_document(), None);
    }

    #[test]
    fn bookmarks_survive_history_writes_and_reopening() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("reader.pdf");
        let bookmark = |page| Bookmark {
            path: path.clone(),
            position: ReadingPosition {
                page,
                fit: 0,
                zoom: 1.5,
                ..ReadingPosition::default()
            },
            scroll: BookmarkScroll {
                page_width: 1080,
                x: -42.,
                y_in_page: 183.5,
            },
        };
        let mut history = History::load(temp.path());
        let mut other = History::load(temp.path());
        history.add_bookmark(bookmark(1)).unwrap();
        other.add_bookmark(bookmark(2)).unwrap();
        other.add_bookmark(bookmark(2)).unwrap();
        history.clear_all().unwrap();

        let mut reopened = History::load(temp.path());
        assert_eq!(reopened.bookmarks().len(), 2);
        let saved = &reopened.bookmarks()[0];
        assert_eq!(saved.path, path);
        assert_eq!(saved.position.page, 2);
        assert_eq!(saved.position.fit, 0);
        assert_eq!(saved.position.zoom, 1.5);
        assert_eq!(saved.scroll.page_width, 1080);
        assert_eq!(saved.scroll.x, -42.);
        assert_eq!(saved.scroll.y_in_page, 183.5);

        reopened.remove_bookmark(&path, 2).unwrap();
        let reopened = History::load(temp.path());
        assert!(!reopened.has_bookmark(&path, 2));
        assert!(reopened.has_bookmark(&path, 1));
    }

    #[test]
    fn history_stores_are_independent_and_persistent() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("source.csv");
        let other = temp.path().join("other.csv");
        let mut history = History::load(temp.path());
        history.record_document(1, Some(&path), Some(1)).unwrap();
        history.record_document(2, Some(&other), None).unwrap();
        history.record_document(1, Some(&path), Some(1)).unwrap();
        history
            .set_position(
                &path,
                history.position_revision(),
                ReadingPosition {
                    row: 123,
                    ..ReadingPosition::default()
                },
            )
            .unwrap();

        let mut loaded = History::load(temp.path());
        assert_eq!(loaded.recent(), std::slice::from_ref(&path));
        assert_eq!(loaded.session(), [path.clone(), other.clone()]);
        loaded.clear(HistoryScope::Recent).unwrap();
        assert_eq!(loaded.session(), [path.clone(), other]);
        assert_eq!(loaded.position(&path).unwrap().row, 123);
        loaded.clear(HistoryScope::Positions).unwrap();
        assert!(loaded.position(&path).is_none());
        assert!(!loaded.session().is_empty());
        loaded.clear(HistoryScope::Session).unwrap();
        assert!(History::load(temp.path()).session().is_empty());
    }

    #[test]
    fn an_open_window_cannot_restore_cleared_positions_or_recent_entries() {
        let temp = tempfile::tempdir().unwrap();
        let mut first = History::load(temp.path());
        let path = Path::new("source.pdf");
        let revision = first.position_revision();
        first.record_document(1, Some(path), Some(2)).unwrap();
        let mut second = History::load(temp.path());
        second.clear_all().unwrap();
        first
            .set_position(path, revision, ReadingPosition::default())
            .unwrap();
        let loaded = History::load(temp.path());
        assert!(loaded.recent().is_empty());
        assert!(loaded.session().is_empty());
        assert!(!loaded.has_positions());
    }

    #[test]
    fn legacy_positions_and_recent_files_survive_migration() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(
            temp.path().join("recent.json"),
            r#"[{"path":"book.pdf","opened_at":1,"page":4,"zoom":1.5}]"#,
        )
        .unwrap();
        let mut history = History::load(temp.path());
        let path = Path::new("book.pdf");
        assert_eq!(history.recent(), [path]);
        let position = history.position(path).unwrap();
        assert_eq!(position.page, 4);
        assert_eq!(position.zoom, 1.5);
        history.clear_all().unwrap();
        let loaded = History::load(temp.path());
        assert!(loaded.recent().is_empty());
        assert!(!loaded.has_positions());
    }
}
