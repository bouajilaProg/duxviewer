use anyhow::{Context, Result};
use calamine::{Reader, Sheets, open_workbook_auto};
use std::{fs::File, io::BufReader, path::Path};
use crate::core::document::Sheet;

pub struct ExcelDocument {
    workbook: Sheets<BufReader<File>>,
    pub sheets: Vec<Sheet>,
}

#[cfg(test)] mod tests {
    use super::*;
    #[test]
    #[ignore = "requires DUXVIEWER_FIXTURES containing issues.xls and issues.xlsx from calamine"]
    fn opens_both_excel_containers() {
        let dir = std::env::var("DUXVIEWER_FIXTURES").unwrap();
        for name in ["issues.xls", "issues.xlsx"] {
            let mut doc = ExcelDocument::open(&Path::new(&dir).join(name)).unwrap();
            assert!(!doc.sheets.is_empty()); doc.load_sheet(0).unwrap();
            assert!(doc.load_sheet(usize::MAX).is_err());
        }
    }
}
impl ExcelDocument {
    pub fn open(path: &Path) -> Result<Self> {
        let workbook = open_workbook_auto(path).context("Cannot open Excel workbook; encrypted workbooks are not supported")?;
        let sheets = workbook.sheet_names().iter().map(|name| Sheet { name: name.clone(), ..Sheet::default() }).collect();
        Ok(Self { workbook, sheets })
    }
    pub fn load_sheet(&mut self, index: usize) -> Result<calamine::Range<calamine::Data>> {
        let sheet = self.sheets.get_mut(index).context("Sheet index is out of range")?;
        let range = self.workbook.worksheet_range(&sheet.name).context("Cannot read worksheet")?;
        let end = range.end().unwrap_or_default();
        if !range.is_empty() { sheet.rows = end.0 as usize + 1; sheet.columns = end.1 as usize + 1; }
        Ok(range)
    }
}
