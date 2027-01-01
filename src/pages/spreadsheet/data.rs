use super::viewport::{SpreadsheetScroll, row_window};
use crate::app::Viewer;
use gpui::{Context, UniformListScrollHandle};
use std::ops::Range;

impl Viewer {
    pub fn switch_sheet(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.loading || index == self.reader.active_sheet || self.reader.sheet_loading {
            return;
        }
        let Some(document) = self.reader.document.clone() else {
            return;
        };
        self.search.cancel();
        self.generation += 1;
        let id = self.reader.id;
        self.reader.sheet_loading = true;
        self.reader.grid_error = None;
        self.reader.grid_rows.clear();
        self.reader.grid_pending = false;
        self.reader.selection = None;
        self.reader.selected_text.clear();
        let worker = cx.background_executor().spawn(async move {
            let mut document = document
                .lock()
                .map_err(|_| anyhow::anyhow!("Document worker failed"))?;
            document.switch_sheet(index)?;
            anyhow::Ok((document.sheets().to_vec(), document.active_sheet()))
        });
        cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                let Some(reader) = this.reader_by_id(id) else {
                    return;
                };
                reader.sheet_loading = false;
                match result {
                    Ok((sheets, active)) => {
                        reader.sheets = sheets;
                        reader.active_sheet = active;
                        reader.row = 0;
                        reader.spreadsheet_scroll = SpreadsheetScroll::default();
                        reader.grid_scroll = UniformListScrollHandle::new();
                    }
                    Err(error) => this.show_notice(format!("Cannot open sheet: {error:#}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn request_rows(&mut self, visible: Range<usize>, cx: &mut Context<Self>) {
        let columns = self.reader.visible_columns.clone();
        if self.reader.grid_error.is_some() || self.reader.grid_pending {
            return;
        }
        let cached = if self.reader.loaded_columns.start <= columns.start
            && self.reader.loaded_columns.end >= columns.end
        {
            self.reader.grid_start..self.reader.grid_start + self.reader.grid_rows.len()
        } else {
            0..0
        };
        let Some(rows) = row_window(
            visible,
            cached,
            self.reader.sheets[self.reader.active_sheet].rows,
        ) else {
            return;
        };
        let Some(document) = self.reader.document.clone() else {
            return;
        };
        let generation = self.generation;
        let active = self.reader.active_sheet;
        // Keep nearby cells loaded as a trackpad gesture crosses column boundaries.
        let columns = columns.start.saturating_sub(4)
            ..columns
                .end
                .saturating_add(4)
                .min(self.reader.sheets[active].columns);
        self.reader.grid_pending = true;
        let start = rows.start;
        let request_columns = columns.clone();
        let worker = cx.background_executor().spawn(async move {
            document
                .lock()
                .map_err(|_| anyhow::anyhow!("Document worker failed"))?
                .rows(rows, request_columns)
        });
        cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation || this.reader.active_sheet != active {
                    return;
                }
                this.reader.grid_pending = false;
                match result {
                    Ok(rows) => {
                        this.reader.grid_rows = rows;
                        this.reader.grid_start = start;
                        this.reader.loaded_columns = columns;
                        if let Some((_, cell)) = this.reader.selection
                            && let Some(value) = cell
                                .row
                                .checked_sub(start)
                                .and_then(|r| this.reader.grid_rows.get(r))
                                .and_then(|r| {
                                    cell.column
                                        .checked_sub(this.reader.loaded_columns.start)
                                        .and_then(|c| r.get(c))
                                })
                        {
                            this.reader.selected_text.clone_from(value);
                        }
                    }
                    Err(error) => {
                        let message = format!(
                            "Cannot read rows: {error:#}. Reopen the document if it changed."
                        );
                        this.reader.grid_error = Some(message);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
