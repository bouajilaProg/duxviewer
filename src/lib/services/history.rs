use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub(crate) const MAX_RECENT: usize = 7;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecentFile {
    pub path: PathBuf,
    pub opened_at: u64,
    #[serde(default)]
    pub page: usize,
    #[serde(default)]
    pub sheet: usize,
    #[serde(default)]
    pub row: usize,
    #[serde(default)]
    pub column: usize,
    #[serde(default = "default_fit")]
    pub fit: u8,
    #[serde(default = "default_zoom")]
    pub zoom: f32,
}
fn default_zoom() -> f32 {
    1.0
}
fn default_fit() -> u8 {
    1
}

#[derive(Default)]
pub struct History {
    pub entries: Vec<RecentFile>,
    path: PathBuf,
}
impl History {
    pub fn load(directory: &Path) -> Self {
        let path = directory.join("recent.json");
        let mut entries: Vec<RecentFile> = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|error| {
                tracing::warn!(%error, "Ignoring invalid recent-file history");
                Vec::new()
            }),
            Err(error) => {
                if error.kind() != std::io::ErrorKind::NotFound {
                    tracing::warn!(%error, "Cannot read history");
                }
                Vec::new()
            }
        };
        entries.truncate(MAX_RECENT);
        Self { entries, path }
    }
    pub fn touch(&mut self, path: &Path) -> Result<()> {
        let path = path
            .canonicalize()
            .context("Cannot resolve document path")?;
        let previous = self
            .entries
            .iter()
            .position(|e| e.path == path)
            .map(|i| self.entries.remove(i));
        let mut entry = previous.unwrap_or(RecentFile {
            path,
            opened_at: 0,
            page: 0,
            sheet: 0,
            row: 0,
            column: 0,
            fit: 1,
            zoom: 1.0,
        });
        entry.opened_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.entries.insert(0, entry);
        self.entries.truncate(MAX_RECENT);
        self.save()
    }
    pub fn save(&self) -> Result<()> {
        self.save_entries(&self.entries)
    }

    fn save_entries(&self, entries: &[RecentFile]) -> Result<()> {
        let parent = self.path.parent().context("Invalid history path")?;
        std::fs::create_dir_all(parent)?;
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer_pretty(&mut temp, entries)?;
        temp.persist(&self.path).context("Cannot persist history")?;
        Ok(())
    }

    pub fn remove(&mut self, path: &Path) -> Result<()> {
        let entries: Vec<_> = self
            .entries
            .iter()
            .filter(|entry| entry.path != path)
            .cloned()
            .collect();
        self.save_entries(&entries)?;
        self.entries = entries;
        Ok(())
    }

    pub fn clear(&mut self) -> Result<()> {
        self.save_entries(&[])?;
        self.entries.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recent_history_is_deduplicated_bounded_and_persistent() {
        let temp = tempfile::tempdir().unwrap();
        let mut history = History::load(temp.path());
        for i in 0..45 {
            let p = temp.path().join(format!("{i}.csv"));
            std::fs::write(&p, "x").unwrap();
            history.touch(&p).unwrap();
        }
        let p = temp.path().join("40.csv");
        history.touch(&p).unwrap();
        let loaded = History::load(temp.path());
        assert_eq!(loaded.entries.len(), MAX_RECENT);
        assert_eq!(loaded.entries[0].path, p);
        assert_eq!(loaded.entries.iter().filter(|e| e.path == p).count(), 1);
        std::fs::write(temp.path().join("recent.json"), "broken").unwrap();
        assert!(History::load(temp.path()).entries.is_empty());
    }
    #[test]
    fn removal_preserves_source_files() {
        let temp = tempfile::tempdir().unwrap();
        let p = temp.path().join("source.csv");
        std::fs::write(&p, "source").unwrap();
        let mut history = History::load(temp.path());
        history.touch(&p).unwrap();
        history.remove(&p).unwrap();
        assert!(History::load(temp.path()).entries.is_empty());
        history.touch(&p).unwrap();
        history.clear().unwrap();
        assert!(History::load(temp.path()).entries.is_empty());
        assert_eq!(std::fs::read_to_string(p).unwrap(), "source");
    }
    #[test]
    fn reading_position_survives_restart() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("book.csv");
        std::fs::write(&path, "a,b").unwrap();
        let mut history = History::load(temp.path());
        history.touch(&path).unwrap();
        history.entries[0].row = 123;
        history.entries[0].sheet = 2;
        history.entries[0].zoom = 1.5;
        history.save().unwrap();
        let entry = &History::load(temp.path()).entries[0];
        assert_eq!(entry.row, 123);
        assert_eq!(entry.sheet, 2);
        assert_eq!(entry.zoom, 1.5);
    }
}
