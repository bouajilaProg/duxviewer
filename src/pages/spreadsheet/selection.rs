use crate::{app::Viewer, core::document::Cell};
use gpui::{ClipboardItem, Context, ScrollStrategy};

impl Viewer {
    pub fn jump_cell(&mut self, cx: &mut Context<Self>) {
        let result = crate::core::document::parse_cell(&self.cell_input.read(cx).value());
        match result {
            Ok(cell)
                if self
                    .reader
                    .sheets
                    .get(self.reader.active_sheet)
                    .is_some_and(|s| cell.row < s.rows && cell.column < s.columns) =>
            {
                self.reader.row = cell.row;
                self.reader.spreadsheet_scroll.jump_to_column(cell.column);
                self.reader
                    .grid_scroll
                    .scroll_to_item(cell.row, ScrollStrategy::Center);
                self.select_cell(cell, false);
            }
            Ok(_) => self.show_notice("That cell is outside the current sheet's used range.", cx),
            Err(error) => self.show_notice(error.to_string(), cx),
        }
        cx.notify();
    }
    pub fn is_selected(&self, cell: Cell) -> bool {
        self.reader.selection.is_some_and(|(a, b)| {
            (a.row.min(b.row)..=a.row.max(b.row)).contains(&cell.row)
                && (a.column.min(b.column)..=a.column.max(b.column)).contains(&cell.column)
        })
    }
    pub fn select_cell(&mut self, cell: Cell, extend: bool) {
        self.reader.selection = Some((
            if extend {
                self.reader.selection.map(|s| s.0).unwrap_or(cell)
            } else {
                cell
            },
            cell,
        ));
        self.reader.selected_text = cell
            .row
            .checked_sub(self.reader.grid_start)
            .and_then(|r| self.reader.grid_rows.get(r))
            .and_then(|row| {
                cell.column
                    .checked_sub(self.reader.loaded_columns.start)
                    .and_then(|c| row.get(c))
            })
            .cloned()
            .unwrap_or_default();
    }
    pub fn move_cell(
        &mut self,
        row_delta: isize,
        column_delta: isize,
        extend: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(sheet) = self.reader.sheets.get(self.reader.active_sheet) else {
            return;
        };
        if sheet.rows == 0 || sheet.columns == 0 {
            return;
        }
        let current = self.reader.selection.map(|s| s.1).unwrap_or_default();
        let cell = Cell {
            row: current
                .row
                .saturating_add_signed(row_delta)
                .min(sheet.rows - 1),
            column: current
                .column
                .saturating_add_signed(column_delta)
                .min(sheet.columns - 1),
        };
        self.reader.spreadsheet_scroll.reveal_column(cell.column);
        if cell.row < self.reader.row || cell.row > self.reader.row + 12 {
            self.reader
                .grid_scroll
                .scroll_to_item(cell.row, ScrollStrategy::Center);
        }
        self.select_cell(cell, extend);
        cx.notify();
    }
    pub fn copy_selection(&mut self, cx: &mut Context<Self>) {
        if !self.reader.pages.is_empty() {
            self.copy_document_selection(cx);
            return;
        }
        let Some((a, b)) = self.reader.selection else {
            return;
        };
        let Some(document) = self.reader.document.clone() else {
            return;
        };
        let rows = a.row.min(b.row)..a.row.max(b.row) + 1;
        let columns = a.column.min(b.column)..a.column.max(b.column) + 1;
        if rows.len().saturating_mul(columns.len()) > 10_000 {
            self.show_notice("Select up to 10,000 cells to copy at once.", cx);
            cx.notify();
            return;
        }
        let generation = self.generation;
        let worker = cx.background_executor().spawn(async move {
            let rows = document
                .lock()
                .map_err(|_| anyhow::anyhow!("Document worker failed"))?
                .rows(rows, columns)?;
            let mut writer = csv::WriterBuilder::new()
                .delimiter(b'\t')
                .from_writer(Vec::new());
            for row in rows {
                writer.write_record(row)?;
            }
            anyhow::Ok(String::from_utf8(writer.into_inner()?)?)
        });
        cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                match result {
                    Ok(text) => {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                        this.show_notice("Selection copied", cx);
                    }
                    Err(error) => this.show_notice(format!("Cannot copy selection: {error:#}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }
}
