use super::{Format, PagePixels, PageSize, Row, Sheet, detect};
use crate::core::backends::{
    csv::{CsvDocument, detect_delimiter},
    excel::{ExcelDocument, ExcelSheet},
    pdf::PdfDocument,
    plain_text::PlainText,
    text::TextDocument,
    word::WordDocument,
};
use anyhow::{Result, bail};
use std::{ops::Range, path::Path};

pub enum Engine {
    PlainText(PlainText),
    Text(TextDocument),
    Pdf(PdfDocument),
    Word(WordDocument),
    Csv(CsvDocument),
    Excel {
        workbook: Box<ExcelDocument>,
        sheet: ExcelSheet,
        active: usize,
    },
}

pub struct OpenedDocument {
    pub engine: Engine,
    pub format: Format,
}
#[derive(Clone, Copy, Default)]
pub enum OpenMode {
    #[default]
    Auto,
    Text,
    Binary,
}

impl OpenedDocument {
    pub fn open(path: &Path, delimiter: Option<u8>) -> Result<Self> {
        Self::open_as(path, delimiter, OpenMode::Auto)
    }

    pub fn open_as(path: &Path, delimiter: Option<u8>, mode: OpenMode) -> Result<Self> {
        match mode {
            OpenMode::Text => Ok(Self::preview(
                Format::PlainText,
                PlainText::open_explicit(path)?,
            )),
            OpenMode::Binary => Ok(Self::preview(Format::Binary, PlainText::open_binary(path)?)),
            OpenMode::Auto => match detect(path) {
                Ok(format @ Format::Text(_)) => {
                    Self::open_document(path, delimiter, format)
                        .or_else(|_| Self::fallback_preview(path))
                }
                Err(_) => Self::fallback_preview(path),
                Ok(format) => Self::open_document(path, delimiter, format).or_else(|error| {
                    PlainText::open(path)
                        .map(|text| Self::preview(Format::PlainText, text))
                        .map_err(|_| error)
                }),
            },
        }
    }

    fn fallback_preview(path: &Path) -> Result<Self> {
        match PlainText::open(path) {
            Ok(text) => Ok(Self::preview(Format::PlainText, text)),
            Err(_) => Ok(Self::preview(Format::Binary, PlainText::open_binary(path)?)),
        }
    }

    fn preview(format: Format, text: PlainText) -> Self {
        Self {
            engine: Engine::PlainText(text),
            format,
        }
    }

    fn open_document(path: &Path, delimiter: Option<u8>, format: Format) -> Result<Self> {
        let engine = match format {
            Format::PlainText | Format::Binary => unreachable!("Handled by open_as"),
            Format::Text(format) => Engine::Text(TextDocument::open(path, format)?),
            Format::Pdf => Engine::Pdf(PdfDocument::open(path)?),
            Format::Word => Engine::Word(WordDocument::open(path)?),
            Format::Csv => Engine::Csv(CsvDocument::open(
                path,
                delimiter.unwrap_or(detect_delimiter(path)?),
            )?),
            Format::Excel => {
                let mut workbook = ExcelDocument::open(path)?;
                let sheet = workbook.sheet(0)?;
                Engine::Excel {
                    workbook: Box::new(workbook),
                    sheet,
                    active: 0,
                }
            }
        };
        Ok(Self { engine, format })
    }
    pub fn plain_text(&self) -> Option<&PlainText> {
        match &self.engine {
            Engine::PlainText(text) => Some(text),
            _ => None,
        }
    }

    pub fn text_document(&self) -> Option<&TextDocument> {
        match &self.engine {
            Engine::Text(document) => Some(document),
            _ => None,
        }
    }
    pub fn text_document_mut(&mut self) -> Option<&mut TextDocument> {
        match &mut self.engine {
            Engine::Text(document) => Some(document),
            _ => None,
        }
    }
    pub fn pages(&self) -> Vec<PageSize> {
        match &self.engine {
            Engine::Pdf(d) => d.pages.clone(),
            Engine::Word(d) => d.pages.clone(),
            _ => Vec::new(),
        }
    }
    pub fn sheets(&self) -> Vec<Sheet> {
        match &self.engine {
            Engine::Csv(d) => vec![d.sheet.clone()],
            Engine::Excel { workbook, .. } => workbook.sheets.clone(),
            _ => Vec::new(),
        }
    }
    pub fn active_sheet(&self) -> usize {
        match &self.engine {
            Engine::Excel { active, .. } => *active,
            _ => 0,
        }
    }
    pub fn switch_sheet(&mut self, index: usize) -> Result<()> {
        if let Engine::Excel {
            workbook,
            sheet,
            active,
        } = &mut self.engine
        {
            *sheet = workbook.sheet(index)?;
            *active = index;
        }
        Ok(())
    }
    pub fn render(&self, index: usize, width: u32) -> Result<PagePixels> {
        match &self.engine {
            Engine::Pdf(d) => d.render(index, width),
            Engine::Word(d) => d.render(index, width),
            _ => bail!("This document has no rendered pages"),
        }
    }
    pub fn text(&self, index: usize) -> Result<String> {
        match &self.engine {
            Engine::Pdf(d) => d.text(index),
            Engine::Word(d) => d.text(index),
            _ => bail!("Use grid search for spreadsheets"),
        }
    }
    pub fn selection_text(&self, index: usize) -> Result<super::text::PageText> {
        match &self.engine {
            Engine::Pdf(d) => d.selection_text(index),
            Engine::Word(d) => d.selection_text(index),
            _ => bail!("This document has no page text"),
        }
    }
    pub fn search_rects(&self, index: usize, query: &str) -> Result<Vec<super::SearchRect>> {
        match &self.engine {
            Engine::Pdf(document) => document.search_rects(index, query),
            _ => Ok(Vec::new()),
        }
    }
    pub fn rows(&self, rows: Range<usize>, columns: Range<usize>) -> Result<Vec<Row>> {
        match &self.engine {
            Engine::Csv(d) => Ok(d
                .rows(rows)?
                .into_iter()
                .map(|row| {
                    columns
                        .clone()
                        .map(|i| row.get(i).cloned().unwrap_or_default())
                        .collect()
                })
                .collect()),
            Engine::Excel { sheet, .. } => Ok(sheet.rows(rows, columns)),
            _ => bail!("This document is not a spreadsheet"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }
    #[test]
    fn opens_synthetic_office_and_csv_without_source_writes() {
        for name in ["sample.docx", "sample.xlsx", "sample.csv"] {
            let path = fixture(name);
            let before = std::fs::read(&path).unwrap();
            let mut doc = OpenedDocument::open(&path, None).unwrap();
            match doc.format {
                Format::Word => {
                    assert_eq!(doc.pages().len(), 2);
                    assert!(doc.text(0).unwrap().contains("duck"));
                    assert!(doc.render(0, 400).unwrap().height > 0);
                }
                Format::Excel => {
                    assert_eq!(doc.rows(0..2, 0..3).unwrap()[1][1], "42");
                    assert!(doc.rows(1..2, 2..3).unwrap()[0][0].starts_with("2025-01-01"));
                    assert_eq!(
                        doc.rows(3..4, 1..2).unwrap()[0][0],
                        "[formula result unavailable]"
                    );
                    doc.switch_sheet(1).unwrap();
                    assert_eq!(doc.sheets()[1].rows, 0);
                }
                Format::Csv => assert_eq!(doc.rows(1..2, 0..1).unwrap()[0][0], "Duck"),
                _ => unreachable!(),
            }
            drop(doc);
            assert_eq!(std::fs::read(&path).unwrap(), before);
        }
    }
    #[test]
    fn fallback_and_explicit_previews_preserve_source_bytes() {
        let directory = tempfile::tempdir().unwrap();
        let text = directory.path().join("notes.pdf");
        std::fs::write(&text, "Read-only notes 🦆").unwrap();
        let mut permissions = std::fs::metadata(&text).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&text, permissions).unwrap();
        let document = OpenedDocument::open(&text, None).unwrap();
        assert_eq!(document.format, Format::PlainText);
        assert_eq!(
            document.plain_text().unwrap().contents,
            "Read-only notes 🦆"
        );

        let binary = directory.path().join("archive.dat");
        std::fs::write(&binary, b"header\0body").unwrap();
        let document = OpenedDocument::open(&binary, None).unwrap();
        assert_eq!(document.format, Format::Binary);
        assert!(
            document
                .plain_text()
                .unwrap()
                .contents
                .contains("68 65 61 64 65 72 00")
        );
        assert_eq!(
            OpenedDocument::open_as(&binary, None, OpenMode::Text)
                .unwrap()
                .format,
            Format::PlainText
        );
        assert_eq!(
            OpenedDocument::open_as(&text, None, OpenMode::Binary)
                .unwrap()
                .format,
            Format::Binary
        );
        assert_eq!(std::fs::read(binary).unwrap(), b"header\0body");
    }

    #[test]
    fn recognized_text_uses_the_reader_and_keeps_explicit_preview_modes() {
        use crate::core::backends::text::TextFormat;

        let directory = tempfile::tempdir().unwrap();
        let markdown = directory.path().join("guide.md");
        std::fs::write(&markdown, "# A guide\n").unwrap();
        let document = OpenedDocument::open(&markdown, None).unwrap();
        assert_eq!(document.format, Format::Text(TextFormat::Markdown));
        assert!(document.text_document().unwrap().preview.is_some());

        let document = OpenedDocument::open_as(&markdown, None, OpenMode::Text).unwrap();
        assert_eq!(document.format, Format::PlainText);
        assert_eq!(document.plain_text().unwrap().contents, "# A guide\n");

        let binary = directory.path().join("binary.txt");
        std::fs::write(&binary, b"header\0body").unwrap();
        assert_eq!(
            OpenedDocument::open(&binary, None).unwrap().format,
            Format::Binary
        );
    }

    #[test]
    fn corrupt_office_files_return_errors() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["broken.docx", "broken.xlsx"] {
            let path = dir.path().join(name);
            std::fs::write(&path, b"PK\x03\x04broken").unwrap();
            assert!(OpenedDocument::open(&path, None).is_err());
        }
    }
    #[test]
    #[ignore = "requires bundled PDFium"]
    fn pdf_text_rendering_and_source_integrity() {
        let path = fixture("sample.pdf");
        let before = std::fs::read(&path).unwrap();
        let doc = OpenedDocument::open(&path, None).unwrap();
        assert_eq!(doc.pages().len(), 2);
        assert!(doc.text(0).unwrap().contains("duck"));
        assert!(doc.render(1, 600).is_ok());
        let second = OpenedDocument::open(&path, None).unwrap();
        assert!(second.render(0, 600).is_ok());
        assert_eq!(std::fs::read(path).unwrap(), before);
    }
}
