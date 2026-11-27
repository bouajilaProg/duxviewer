use crate::core::document::Row;
use crate::core::document::Sheet;
use anyhow::{Context, Result};
use std::path::Path;
use std::{fs::File, ops::Range, path::PathBuf};

const STRIDE: usize = 256;
pub const DELIMITERS: [(u8, &str); 4] = [
    (b',', "Comma"),
    (b';', "Semicolon"),
    (b'\t', "Tab"),
    (b'|', "Pipe"),
];
pub fn detect_delimiter(path: &Path) -> Result<u8> {
    use std::io::Read;
    let mut bytes = Vec::new();
    File::open(path)?.take(64 * 1024).read_to_end(&mut bytes)?;
    let mut best = (0, b',');
    for (delimiter, _) in DELIMITERS {
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(false)
            .flexible(true)
            .delimiter(delimiter)
            .from_reader(bytes.as_slice());
        let widths: Vec<_> = reader
            .byte_records()
            .take(32)
            .filter_map(Result::ok)
            .map(|r| r.len())
            .collect();
        if let Some(&width) = widths.first() {
            let consistent = widths.iter().filter(|&&w| w == width).count();
            let score = if width > 1 { consistent * width } else { 0 };
            if score > best.0 {
                best = (score, delimiter);
            }
        }
    }
    Ok(best.1)
}
pub struct CsvDocument {
    path: PathBuf,
    delimiter: u8,
    offsets: Vec<csv::Position>,
    pub sheet: Sheet,
}
impl CsvDocument {
    pub fn open(path: &Path, delimiter: u8) -> Result<Self> {
        let mut reader = reader(path, delimiter)?;
        let mut offsets = Vec::new();
        let mut rows = 0;
        let mut columns = 0;
        let mut record = csv::StringRecord::new();
        loop {
            let position = reader.position().clone();
            if !reader
                .read_record(&mut record)
                .context("Invalid CSV; UTF-8 text is required")?
            {
                break;
            }
            if rows % STRIDE == 0 {
                offsets.push(position);
            }
            rows += 1;
            columns = columns.max(record.len());
        }
        Ok(Self {
            path: path.into(),
            delimiter,
            offsets,
            sheet: Sheet {
                name: "CSV".into(),
                rows,
                columns,
            },
        })
    }
    pub fn rows(&self, range: Range<usize>) -> Result<Vec<Row>> {
        if range.start >= self.sheet.rows || range.is_empty() {
            return Ok(Vec::new());
        }
        let base = range.start / STRIDE;
        let mut reader = reader(&self.path, self.delimiter)?;
        reader.seek(self.offsets[base].clone())?;
        let skip = range.start - base * STRIDE;
        reader
            .records()
            .skip(skip)
            .take(range.len().min(self.sheet.rows - range.start))
            .map(|r| Ok(r?.iter().map(str::to_owned).collect()))
            .collect()
    }
}
fn reader(path: &Path, delimiter: u8) -> Result<csv::Reader<File>> {
    Ok(csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter)
        .from_path(path)?)
}

#[cfg(test)]
pub fn read_records(path: &Path, delimiter: u8) -> Result<Vec<Row>> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter)
        .from_path(path)?;
    reader
        .records()
        .map(|record| {
            let record = record.context("Cannot read CSV; UTF-8 encoding is required")?;
            Ok(record.iter().map(str::to_owned).collect())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn csv_preserves_multiline_quotes_bom_and_empty_cells() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("data.csv");
        std::fs::write(
            &path,
            "\u{feff}name,value\r\n\"two\nlines\",\"a,\"\"b\"\"\"\r\nempty,\r\n",
        )
        .unwrap();
        let rows = read_records(&path, b',').unwrap();
        assert_eq!(rows[0], ["name", "value"]);
        assert_eq!(rows[1], ["two\nlines", "a,\"b\""]);
        assert_eq!(rows[2], ["empty", ""]);
        std::fs::write(&path, "").unwrap();
        assert!(read_records(&path, b',').unwrap().is_empty());
    }
    #[test]
    fn indexed_windows_seek_across_multiline_records() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("data.csv");
        let text: String = (0..1000).map(|i| format!("{i},\"line\n{i}\"\n")).collect();
        std::fs::write(&path, text).unwrap();
        let doc = CsvDocument::open(&path, b',').unwrap();
        assert_eq!(doc.offsets.len(), 4);
        assert_eq!(doc.sheet.rows, 1000);
        let rows = doc.rows(510..514).unwrap();
        assert_eq!(rows[0], ["510", "line\n510"]);
        assert_eq!(rows.len(), 4);
        assert!(doc.rows(1000..1005).unwrap().is_empty());
    }
    #[test]
    fn delimiter_detection_and_invalid_encoding() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("data.csv");
        std::fs::write(&path, "name;value\na;\"b,c\"\n").unwrap();
        assert_eq!(detect_delimiter(&path).unwrap(), b';');
        assert_eq!(CsvDocument::open(&path, b';').unwrap().sheet.columns, 2);
        assert_ne!(
            CsvDocument::open(&path, b',').unwrap().rows(0..2).unwrap(),
            CsvDocument::open(&path, b';').unwrap().rows(0..2).unwrap()
        );
        std::fs::write(&path, [0xff, 0xfe, b'a']).unwrap();
        assert!(CsvDocument::open(&path, b',').is_err());
    }
}
