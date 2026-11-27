use crate::core::document::Row;
use anyhow::{Context, Result};
use std::path::Path;

pub fn read_records(path: &Path, delimiter: u8) -> Result<Vec<Row>> {
    let mut reader = csv::ReaderBuilder::new().has_headers(false).flexible(true).delimiter(delimiter).from_path(path)?;
    reader.records().map(|record| {
        let record = record.context("Cannot read CSV; UTF-8 encoding is required")?;
        Ok(record.iter().map(str::to_owned).collect())
    }).collect()
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn csv_preserves_multiline_quotes_bom_and_empty_cells() {
        let temp = tempfile::tempdir().unwrap(); let path = temp.path().join("data.csv");
        std::fs::write(&path, "\u{feff}name,value\r\n\"two\nlines\",\"a,\"\"b\"\"\"\r\nempty,\r\n").unwrap();
        let rows = read_records(&path, b',').unwrap();
        assert_eq!(rows[0], ["name", "value"]); assert_eq!(rows[1], ["two\nlines", "a,\"b\""]); assert_eq!(rows[2], ["empty", ""]);
        std::fs::write(&path, "").unwrap(); assert!(read_records(&path, b',').unwrap().is_empty());
    }
}
