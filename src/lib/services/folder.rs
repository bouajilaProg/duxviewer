use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

pub fn supported(path: &Path) -> bool {
    if crate::core::backends::text::TextFormat::from_path(path).is_some() {
        return true;
    }
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        matches!(
            e.to_ascii_lowercase().as_str(),
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "csv"
        )
    })
}

#[derive(Default, PartialEq, Eq)]
pub struct Contents {
    pub directories: Vec<PathBuf>,
    pub files: Vec<PathBuf>,
}

pub fn scan(directory: &Path, current: Option<&Path>) -> Result<Contents> {
    let mut contents = Contents::default();
    for entry in std::fs::read_dir(directory).context("Cannot read folder")? {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => continue,
        };
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() {
            contents.directories.push(path);
        } else if kind.is_file() && (current == Some(path.as_path()) || supported(&path)) {
            contents.files.push(path);
        }
    }
    for paths in [&mut contents.directories, &mut contents.files] {
        paths.sort_by(|a, b| {
            natord::compare(
                &a.file_name().unwrap_or_default().to_string_lossy(),
                &b.file_name().unwrap_or_default().to_string_lossy(),
            )
            .then_with(|| a.cmp(b))
        });
    }
    Ok(contents)
}

impl Contents {
    pub fn neighbor(&self, current: Option<&Path>, direction: isize) -> Option<&Path> {
        let position = current.and_then(|current| self.files.iter().position(|p| p == current));
        let index = match position {
            Some(index) => index.checked_add_signed(direction)?,
            None if direction < 0 => self.files.len().checked_sub(1)?,
            None => 0,
        };
        self.files.get(index).map(PathBuf::as_path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scan_lists_directories_separately_and_filters_files() {
        let temp = tempfile::tempdir().unwrap();
        for name in ["a.PDF", "b.csv", "c.TXT", "d.Markdown", "e.bin"] {
            std::fs::write(temp.path().join(name), "").unwrap();
        }
        std::fs::create_dir(temp.path().join("fake.docx")).unwrap();
        let contents = scan(temp.path(), None).unwrap();
        assert_eq!(contents.files.len(), 4);
        assert_eq!(contents.directories, [temp.path().join("fake.docx")]);
        assert!(scan(&temp.path().join("missing"), None).is_err());

        let fallback = temp.path().join("e.bin");
        assert!(!contents.files.contains(&fallback));
        assert!(
            scan(temp.path(), Some(&fallback))
                .unwrap()
                .files
                .contains(&fallback)
        );
    }
    #[test]
    fn natural_order_and_boundaries() {
        let temp = tempfile::tempdir().unwrap();
        for name in ["file10.csv", "file2.csv", "file1.csv"] {
            std::fs::write(temp.path().join(name), "").unwrap();
        }
        let first = temp.path().join("file1.csv");
        let second = temp.path().join("file2.csv");
        let last = temp.path().join("file10.csv");
        let contents = scan(temp.path(), None).unwrap();
        assert_eq!(contents.neighbor(None, 1), Some(first.as_path()));
        assert_eq!(contents.neighbor(None, -1), Some(last.as_path()));
        assert_eq!(contents.neighbor(Some(&first), -1), None);
        assert_eq!(contents.neighbor(Some(&first), 1), Some(second.as_path()));
        assert_eq!(contents.neighbor(Some(&last), 1), None);
    }
}
