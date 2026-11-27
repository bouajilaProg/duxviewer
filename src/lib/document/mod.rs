use anyhow::{Context, Result, bail, ensure};
use std::{io::Read, path::Path};
pub mod opened;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Pdf,
    Word,
    Excel,
    Csv,
}

#[derive(Clone, Debug)]
pub struct PageSize {
    pub width: f32,
    pub height: f32,
}

#[derive(Clone)]
pub struct PagePixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct Sheet {
    pub name: String,
    pub rows: usize,
    pub columns: usize,
}

pub type Row = Vec<String>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub row: usize,
    pub column: usize,
}

pub fn column_label(mut index: usize) -> String {
    let mut label = String::new();
    loop {
        label.insert(0, (b'A' + (index % 26) as u8) as char);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    label
}

pub fn detect(path: &Path) -> Result<Format> {
    ensure!(path.is_file(), "File is missing or is not a regular file");
    let extension = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let mut file = std::fs::File::open(path).context("Cannot open file for reading")?;
    let mut header = [0u8; 8];
    let count = file.read(&mut header)?;
    let header = &header[..count];
    let zip = header.starts_with(b"PK\x03\x04");
    let compound = header.starts_with(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]);
    match extension.as_str() {
        "pdf" => {
            ensure!(
                header.starts_with(b"%PDF-"),
                "The file does not contain a PDF header"
            );
            Ok(Format::Pdf)
        }
        "docx" => {
            ensure!(zip || compound, "The file is not a Word package");
            Ok(Format::Word)
        }
        "doc" => {
            ensure!(
                compound || header.starts_with(&[0xdb, 0xa5]) || header.starts_with(&[0xec, 0xa5]),
                "Unsupported or invalid legacy Word file"
            );
            Ok(Format::Word)
        }
        "xlsx" => {
            ensure!(zip || compound, "The file is not an Excel package");
            Ok(Format::Excel)
        }
        "xls" => {
            ensure!(compound, "Unsupported or invalid legacy Excel file");
            Ok(Format::Excel)
        }
        "csv" => Ok(Format::Csv),
        _ => bail!("Unsupported format. Open a PDF, DOC, DOCX, XLS, XLSX or CSV file."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_mismatched_and_unsupported_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wrong.pdf");
        std::fs::write(&path, "not a pdf").unwrap();
        assert!(detect(&path).is_err());
        let path = dir.path().join("empty.CSV");
        std::fs::write(&path, "").unwrap();
        assert_eq!(detect(&path).unwrap(), Format::Csv);
        assert!(detect(&dir.path().join("missing.pdf")).is_err());
    }
    #[test]
    fn spreadsheet_column_names() {
        assert_eq!(column_label(0), "A");
        assert_eq!(column_label(25), "Z");
        assert_eq!(column_label(26), "AA");
        assert_eq!(column_label(701), "ZZ");
    }
}
