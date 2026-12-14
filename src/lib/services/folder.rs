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

pub fn scan(path: &Path) -> Result<Vec<PathBuf>> {
    let folder = path.parent().context("Document has no parent folder")?;
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder).context("Cannot read document folder")? {
        let entry = entry?;
        let entry_path = entry.path();
        if entry.file_type()?.is_file() && (entry_path == path || supported(&entry_path)) {
            files.push(entry_path);
        }
    }
    files.sort_by(|a, b| {
        natord::compare(
            &a.file_name().unwrap_or_default().to_string_lossy(),
            &b.file_name().unwrap_or_default().to_string_lossy(),
        )
        .then_with(|| a.cmp(b))
    });
    Ok(files)
}

pub fn neighbor(current: &Path, direction: isize) -> Result<Option<PathBuf>> {
    let files = scan(current)?;
    let Some(index) = files.iter().position(|p| p == current) else {
        return Ok(None);
    };
    Ok(index
        .checked_add_signed(direction)
        .and_then(|i| files.get(i))
        .cloned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scan_excludes_subfolders_and_unsupported_files() {
        let temp = tempfile::tempdir().unwrap();
        for name in ["a.PDF", "b.csv", "c.TXT", "d.Markdown", "e.bin"] {
            std::fs::write(temp.path().join(name), "").unwrap();
        }
        std::fs::create_dir(temp.path().join("fake.docx")).unwrap();
        assert_eq!(scan(&temp.path().join("a.PDF")).unwrap().len(), 4);
        assert!(scan(&temp.path().join("missing/a.pdf")).is_err());
    }
    #[test]
    fn natural_order_and_boundaries() {
        let temp = tempfile::tempdir().unwrap();
        for name in ["file10.csv", "file2.csv", "file1.csv"] {
            std::fs::write(temp.path().join(name), "").unwrap();
        }
        let first = temp.path().join("file1.csv");
        assert!(neighbor(&first, -1).unwrap().is_none());
        assert_eq!(
            neighbor(&first, 1).unwrap(),
            Some(temp.path().join("file2.csv"))
        );
        assert!(
            neighbor(&temp.path().join("file10.csv"), 1)
                .unwrap()
                .is_none()
        );
        std::fs::remove_file(&first).unwrap();
        assert!(neighbor(&first, 1).unwrap().is_none());
    }
}
