use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

pub fn supported(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e|
        matches!(e.to_ascii_lowercase().as_str(), "pdf" | "doc" | "docx" | "xls" | "xlsx" | "csv"))
}

pub fn scan(path: &Path) -> Result<Vec<PathBuf>> {
    let folder = path.parent().context("Document has no parent folder")?;
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder).context("Cannot read document folder")? {
        let entry = entry?;
        if entry.file_type()?.is_file() && supported(&entry.path()) { files.push(entry.path()); }
    }
    Ok(files)
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn scan_excludes_subfolders_and_unsupported_files() {
        let temp = tempfile::tempdir().unwrap();
        for name in ["a.PDF", "b.csv", "c.txt"] { std::fs::write(temp.path().join(name), "").unwrap(); }
        std::fs::create_dir(temp.path().join("fake.docx")).unwrap();
        assert_eq!(scan(&temp.path().join("a.PDF")).unwrap().len(), 2);
        assert!(scan(&temp.path().join("missing/a.pdf")).is_err());
    }
}
