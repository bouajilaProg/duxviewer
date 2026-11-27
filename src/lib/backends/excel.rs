use crate::core::document::{Row, Sheet};
use anyhow::{Context, Result};
use calamine::{Data, DataType};
use calamine::{Reader, Sheets, open_workbook_auto};
use std::ops::Range;
use std::{fs::File, io::BufReader, path::Path};

pub struct ExcelSheet {
    pub values: calamine::Range<Data>,
    formulas: calamine::Range<String>,
}
impl ExcelSheet {
    fn dimensions(&self) -> (usize, usize) {
        self.values
            .end()
            .into_iter()
            .chain(self.formulas.end())
            .fold((0, 0), |(rows, columns), (row, column)| {
                (rows.max(row as usize + 1), columns.max(column as usize + 1))
            })
    }
    pub fn rows(&self, rows: Range<usize>, columns: Range<usize>) -> Vec<Row> {
        rows.map(|row| {
            columns
                .clone()
                .map(|column| {
                    let position = (row as u32, column as u32);
                    let value = self.values.get_value(position).unwrap_or(&Data::Empty);
                    if matches!(value, Data::Empty)
                        && self
                            .formulas
                            .get_value(position)
                            .is_some_and(|v| !v.is_empty())
                    {
                        "[formula result unavailable]".into()
                    } else {
                        display(value)
                    }
                })
                .collect()
        })
        .collect()
    }
}
fn display(value: &Data) -> String {
    match value {
        Data::Empty => String::new(),
        Data::DateTime(_) => value
            .as_datetime()
            .map(|v| v.format("%Y-%m-%d %H:%M:%S").to_string())
            .unwrap_or_else(|| value.to_string()),
        Data::Error(error) => format!("{error:?}"),
        _ => value.to_string(),
    }
}

pub struct ExcelDocument {
    workbook: Sheets<BufReader<File>>,
    pub sheets: Vec<Sheet>,
}

impl ExcelDocument {
    pub fn sheet(&mut self, index: usize) -> Result<ExcelSheet> {
        let values = self.load_sheet(index)?;
        let name = &self.sheets[index].name;
        let formulas = self
            .workbook
            .worksheet_formula(name)
            .context("Cannot read worksheet formulas")?;
        let sheet = ExcelSheet { values, formulas };
        let (rows, columns) = sheet.dimensions();
        self.sheets[index].rows = rows;
        self.sheets[index].columns = columns;
        Ok(sheet)
    }
    pub fn open(path: &Path) -> Result<Self> {
        let workbook = open_workbook_auto(path)
            .context("Cannot open Excel workbook; encrypted workbooks are not supported")?;
        let sheets = workbook
            .sheet_names()
            .iter()
            .map(|name| Sheet {
                name: name.clone(),
                ..Sheet::default()
            })
            .collect();
        Ok(Self { workbook, sheets })
    }
    pub fn load_sheet(&mut self, index: usize) -> Result<calamine::Range<calamine::Data>> {
        let sheet = self
            .sheets
            .get_mut(index)
            .context("Sheet index is out of range")?;
        let range = self
            .workbook
            .worksheet_range(&sheet.name)
            .context("Cannot read worksheet")?;
        let end = range.end().unwrap_or_default();
        if !range.is_empty() {
            sheet.rows = end.0 as usize + 1;
            sheet.columns = end.1 as usize + 1;
        }
        Ok(range)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formulas_without_cached_values_extend_the_used_range() {
        let values = calamine::Range::new((0, 0), (0, 0));
        let mut formulas = calamine::Range::new((0, 0), (9, 9));
        formulas.set_value((9, 9), "1+1".into());
        let sheet = ExcelSheet { values, formulas };
        assert_eq!(sheet.dimensions(), (10, 10));
        assert_eq!(
            sheet.rows(9..10, 9..10)[0][0],
            "[formula result unavailable]"
        );
    }
    #[test]
    fn preserves_blanks_and_marks_missing_formula_results() {
        let mut values = calamine::Range::new((0, 0), (1, 2));
        values.set_value((0, 1), Data::Float(42.0));
        let mut formulas = calamine::Range::new((0, 0), (1, 2));
        formulas.set_value((1, 2), "SUM(A1:B1)".into());
        let sheet = ExcelSheet { values, formulas };
        assert_eq!(
            sheet.rows(0..2, 0..3),
            vec![
                vec!["", "42", ""],
                vec!["", "", "[formula result unavailable]"]
            ]
        );
    }
    #[test]
    #[ignore = "requires DUXVIEWER_FIXTURES containing issues.xls and issues.xlsx from calamine"]
    fn opens_both_excel_containers() {
        let dir = std::env::var("DUXVIEWER_FIXTURES").unwrap();
        for name in ["issues.xls", "issues.xlsx"] {
            let mut doc = ExcelDocument::open(&Path::new(&dir).join(name)).unwrap();
            assert!(!doc.sheets.is_empty());
            doc.load_sheet(0).unwrap();
            assert!(doc.load_sheet(usize::MAX).is_err());
        }
    }
}
