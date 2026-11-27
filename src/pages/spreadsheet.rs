use gpui::{prelude::*, *};
use gpui_component::{button::Button, Disableable};
use crate::{app::Viewer, core::document::column_label};
use std::ops::Range;

impl Viewer {
    pub fn spreadsheet_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(sheet) = self.sheets.get(self.active_sheet).cloned() else { return div().p_8().child("No worksheets to display.").into_any_element(); };
        let visible_columns = ((f32::from(window.viewport_size().width) - 80.) / 160.).floor().max(1.) as usize;
        let columns = self.column..(self.column + visible_columns).min(sheet.columns);
        self.visible_columns = columns.clone();
        let controls = div().flex().items_center().gap_2().p_2()
            .child(Button::new("columns-left").label("Earlier columns").disabled(self.column == 0).on_click(cx.listener(move |this, _, _, cx| { this.column = this.column.saturating_sub(visible_columns); cx.notify(); })))
            .child(Button::new("columns-right").label("Later columns").disabled(columns.end >= sheet.columns).on_click(cx.listener(move |this, _, _, cx| { this.column = (this.column + visible_columns).min(sheet.columns.saturating_sub(1)); cx.notify(); })))
            .child(format!("{} rows · {} columns", sheet.rows, sheet.columns));
        let header = div().flex().h(px(30.)).bg(rgb(0xe9e6dc)).child(grid_cell("", 64.))
            .children(columns.clone().map(|column| grid_cell(column_label(column), 160.)));
        let rows = sheet.rows;
        div().size_full().flex().flex_col().child(controls).child(header)
            .child(if rows == 0 || sheet.columns == 0 { div().p_8().child("This sheet is empty.").into_any_element() } else {
                uniform_list("grid", rows, cx.processor(|this, range: Range<usize>, _, cx| {
                    this.row = range.start;
                    this.request_rows(range.clone(), cx);
                    range.map(|row| {
                        let data = if this.loaded_columns == this.visible_columns { row.checked_sub(this.grid_start).and_then(|offset| this.grid_rows.get(offset)) } else { None };
                        div().id(("row", row)).flex().h(px(30.)).bg(rgb(if row % 2 == 0 { 0xffffff } else { 0xfaf9f5 }))
                            .child(grid_cell((row + 1).to_string(), 64.))
                            .children(this.visible_columns.clone().enumerate().map(|(offset, _)| grid_cell(data.and_then(|r| r.get(offset)).cloned().unwrap_or_default(), 160.)))
                    }).collect()
                })).track_scroll(self.grid_scroll.clone()).flex_1().into_any_element()
            }).into_any_element()
    }
    pub fn request_rows(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        let columns = self.visible_columns.clone();
        if self.grid_pending || (self.loaded_columns == columns && range.start >= self.grid_start && range.end <= self.grid_start + self.grid_rows.len()) { return; }
        let Some(document) = self.document.clone() else { return; };
        let rows = range.start.saturating_sub(32)..range.end.saturating_add(64).min(self.sheets[self.active_sheet].rows);
        let generation = self.generation; let active = self.active_sheet;
        self.grid_pending = true;
        let start = rows.start;
        let request_columns = columns.clone();
        let worker = cx.background_executor().spawn(async move { document.lock().map_err(|_| anyhow::anyhow!("Document worker failed"))?.rows(rows, request_columns) });
        cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation || this.active_sheet != active { return; }
                this.grid_pending = false;
                match result { Ok(rows) => { this.grid_rows = rows; this.grid_start = start; this.loaded_columns = columns; }, Err(error) => this.status = format!("Cannot read rows: {error:#}") }
                cx.notify();
            });
        }).detach();
    }
}

pub fn grid_cell(text: impl Into<SharedString>, width: f32) -> Div {
    div().w(px(width)).h(px(30.)).flex_none().px_2().py_1().border_b_1().border_r_1().border_color(rgb(0xe0ddd4)).truncate().child(text.into())
}
