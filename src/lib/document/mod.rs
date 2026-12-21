use anyhow::{Context, Result, bail, ensure};
use std::{io::Read, path::Path};
pub mod opened;
pub mod text;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Pdf,
    Word,
    Excel,
    Csv,
    PlainText,
    Binary,
    Text(crate::core::backends::text::TextFormat),
}

#[derive(Clone, Debug)]
pub struct PageSize {
    pub width: f32,
    pub height: f32,
}
impl PageSize {
    pub fn render_width(&self, requested: u32) -> Result<u32> {
        ensure!(
            self.width.is_finite()
                && self.height.is_finite()
                && self.width > 0.
                && self.height > 0.,
            "Page has invalid dimensions"
        );
        let ratio = self.height / self.width;
        let width = (requested.clamp(64, 4096) as f32)
            .min((16_000_000. / ratio).sqrt())
            .min(16_384. / ratio);
        ensure!(
            width >= 64.,
            "Page aspect ratio exceeds the rendering budget"
        );
        Ok(width as u32)
    }
}

#[derive(Clone)]
pub struct PagePixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub links: Vec<PageLink>,
}

#[derive(Clone)]
pub enum PageLinkTarget {
    Page(usize),
    Uri(String),
}

#[derive(Clone)]
pub struct PageLink {
    pub target: PageLinkTarget,
    // The clickable bounds as fractions of the rendered bitmap, from its top left.
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

/// A search rectangle in page coordinates, measured from the top left.
#[derive(Clone, Debug)]
pub struct SearchRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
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
pub fn parse_cell(address: &str) -> Result<Cell> {
    let address = address.trim();
    let split = address
        .bytes()
        .position(|b| b.is_ascii_digit())
        .context("Use a cell address such as A1")?;
    ensure!(split > 0, "A cell address must include a column name");
    let mut column = 0usize;
    for letter in address[..split].bytes() {
        ensure!(
            letter.is_ascii_alphabetic(),
            "Column names use letters A to Z"
        );
        column = column
            .checked_mul(26)
            .and_then(|c| c.checked_add((letter.to_ascii_uppercase() - b'A' + 1) as usize))
            .context("Column address is too large")?;
    }
    let row = address[split..]
        .parse::<usize>()
        .context("Row number is invalid")?;
    ensure!(row > 0, "Row numbers start at 1");
    Ok(Cell {
        row: row - 1,
        column: column - 1,
    })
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
    if let Some(format) = crate::core::backends::text::TextFormat::from_path(path) {
        return Ok(Format::Text(format));
    }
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
        _ => bail!(
            "Unsupported format. Open a PDF, DOC, DOCX, XLS, XLSX, CSV, Markdown or TXT file."
        ),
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
    #[test]
    fn render_budget_rejects_invalid_geometry() {
        assert!(
            PageSize {
                width: 0.,
                height: 10.
            }
            .render_width(720)
            .is_err()
        );
        assert!(
            PageSize {
                width: 1.,
                height: f32::INFINITY
            }
            .render_width(720)
            .is_err()
        );
        assert!(
            PageSize {
                width: 1.,
                height: 1_000_000.
            }
            .render_width(720)
            .is_err()
        );
        let p = PageSize {
            width: 600.,
            height: 840.,
        };
        let width = p.render_width(4096).unwrap();
        assert!(width as f32 * width as f32 * 1.4 <= 16_000_000.);
    }
    #[test]
    fn parses_grid_cell_addresses() {
        assert_eq!(
            parse_cell(" aa12 ").unwrap(),
            Cell {
                row: 11,
                column: 26
            }
        );
        assert_eq!(
            parse_cell("XFD1048576").unwrap(),
            Cell {
                row: 1_048_575,
                column: 16_383
            }
        );
        for address in [
            "A0",
            "12",
            "A-1",
            "é1",
            "A1B",
            "ZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZ1",
        ] {
            assert!(parse_cell(address).is_err());
        }
    }
}
