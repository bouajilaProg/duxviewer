use super::{Format, PagePixels, PageSize, Row, Sheet, detect};
use crate::core::backends::{
    csv::{CsvDocument, detect_delimiter},
    excel::{ExcelDocument, ExcelSheet},
    pdf::PdfDocument,
    word::WordDocument,
};
use anyhow::{Result, bail};
use std::{ops::Range, path::Path};

pub enum Engine {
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
impl OpenedDocument {
    pub fn open(path: &Path, delimiter: Option<u8>) -> Result<Self> {
        let format = detect(path)?;
        let engine = match format {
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
