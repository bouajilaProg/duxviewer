use crate::{
    app::Viewer,
    core::document::{Cell, column_label},
};
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, Disableable, Sizable,
    button::{Button, ButtonVariants},
    input::Input,
};
use std::ops::Range;

struct SpreadsheetViewport(WeakEntity<Viewer>);

impl UniformListDecoration for SpreadsheetViewport {
    fn compute(
        &self,
        visible: Range<usize>,
        _: Bounds<Pixels>,
        _: Point<Pixels>,
        _: Pixels,
        _: usize,
        _: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        if !visible.is_empty() {
            let _ = self.0.update(cx, |viewer, cx| {
                viewer.row = visible.start;
                viewer.request_rows(visible, cx);
            });
        }
        Empty.into_any_element()
    }
}

fn row_window(
    visible: Range<usize>,
    cached: Range<usize>,
    total_rows: usize,
) -> Option<Range<usize>> {
    // Start the next read while there are still buffered rows on screen.
    let required_start = visible.start.saturating_sub(12);
    let required_end = visible.end.saturating_add(12).min(total_rows);
    if visible.is_empty() || (cached.start <= required_start && cached.end >= required_end) {
        return None;
    }
    Some(visible.start.saturating_sub(32)..visible.end.saturating_add(64).min(total_rows))
}

impl Viewer {
    pub fn spreadsheet_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(sheet) = self.sheets.get(self.active_sheet).cloned() else {
            return div()
                .p_8()
                .child("No worksheets to display.")
                .into_any_element();
        };
        // Reserve the row-number gutter outside the data viewport.
        let visible_columns = ((f32::from(window.viewport_size().width) - 64.) / 160.)
            .floor()
            .max(1.) as usize;
        let columns = self.column..(self.column + visible_columns).min(sheet.columns);
        self.visible_columns = columns.clone();
        let controls = div()
            .flex()
            .flex_wrap()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .px(px(16.))
            .py(px(8.))
            .border_b_1()
            .border_color(cx.theme().border)
            .child(div().w(px(72.)).child(Input::new(&self.cell_input).small()))
            .child(
                Button::new("jump-cell")
                    .ghost()
                    .small()
                    .label("Go to cell")
                    .on_click(cx.listener(|this, _, _, cx| this.jump_cell(cx))),
            )
            .child(div().flex_1())
            .child(
                Button::new("columns-left")
                    .ghost()
                    .small()
                    .label("‹")
                    .tooltip("Earlier columns")
                    .disabled(self.column == 0)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.column = this.column.saturating_sub(visible_columns);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("columns-right")
                    .ghost()
                    .small()
                    .label("›")
                    .tooltip("Later columns")
                    .disabled(columns.end >= sheet.columns)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.column =
                            (this.column + visible_columns).min(sheet.columns.saturating_sub(1));
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("{} rows · {} columns", sheet.rows, sheet.columns)),
            )
            .when(
                self.format == Some(crate::core::document::Format::Csv),
                |bar| {
                    bar.child(
                        Button::new("sheet-options")
                            .ghost()
                            .small()
                            .label("CSV options")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sheet_options_visible = !this.sheet_options_visible;
                                cx.notify();
                            })),
                    )
                },
            )
            .when(self.grid_error.is_some(), |d| {
                d.child(
                    Button::new("retry-rows")
                        .label("Retry rows")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.grid_error = None;
                            cx.notify();
                        })),
                )
            });
        let selection = div()
            .id("cell-contents")
            .flex_none()
            .max_h(px(80.))
            .overflow_y_scroll()
            .px(px(16.))
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(12.))
            .border_b_1()
            .border_color(cx.theme().border)
            .text_size(px(12.))
            .child(
                Button::new("copy-cells")
                    .ghost()
                    .small()
                    .label("Copy")
                    .disabled(self.selection.is_none())
                    .on_click(cx.listener(|this, _, _, cx| this.copy_selection(cx))),
            )
            .child(
                div().flex_1().min_w_0().child(
                    self.selection
                        .map(|(_, cell)| {
                            format!(
                                "{}{}: {}",
                                column_label(cell.column),
                                cell.row + 1,
                                self.selected_text
                            )
                        })
                        .unwrap_or_else(|| {
                            "Select a cell to see its contents. Shift-click to extend.".into()
                        }),
                ),
            );
        let header = div()
            .flex()
            .h(px(30.))
            .flex_none()
            .bg(cx.theme().muted)
            .child(grid_cell("", 64., cx.theme().border))
            .children(
                columns
                    .clone()
                    .map(|column| grid_cell(column_label(column), 160., cx.theme().border)),
            );
        let rows = sheet.rows;
        let tabs = div()
            .flex()
            .flex_wrap()
            .flex_none()
            .gap(px(4.))
            .px(px(16.))
            .py(px(6.))
            .border_t_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().muted)
            .children(self.sheets.iter().enumerate().map(|(index, sheet)| {
                Button::new(("sheet", index))
                    .ghost()
                    .small()
                    .label(sheet.name.clone())
                    .when(index == self.active_sheet, |b| b.bg(cx.theme().accent))
                    .on_click(cx.listener(move |this, _, _, cx| this.switch_sheet(index, cx)))
            }));
        let delimiters = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .flex_none()
            .px(px(16.))
            .py(px(6.))
            .child("CSV delimiter:")
            .children(crate::core::backends::csv::DELIMITERS.into_iter().map(
                |(delimiter, label)| {
                    Button::new(("delimiter", delimiter as usize))
                        .ghost()
                        .small()
                        .label(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(path) = this.current.clone() {
                                this.load_path(path, Some(delimiter), cx);
                            }
                        }))
                },
            ));
        div().size_full().min_h_0().overflow_hidden().flex().flex_col().child(controls).when(self.format == Some(crate::core::document::Format::Csv) && self.sheet_options_visible, |d| d.child(delimiters)).child(selection).child(header)
            .child(if rows == 0 || sheet.columns == 0 { div().p_8().child("This sheet is empty.").into_any_element() } else {
                let grid = uniform_list("grid", rows, cx.processor(|this, range: Range<usize>, _, cx| {
                    range.map(|row| {
                        let data = if this.loaded_columns == this.visible_columns { row.checked_sub(this.grid_start).and_then(|offset| this.grid_rows.get(offset)) } else { None };
                        div().id(("row", row)).flex().h(px(30.)).bg(if row % 2 == 0 { cx.theme().background } else { cx.theme().muted })
                            .child(grid_cell((row + 1).to_string(), 64., cx.theme().border))
                            .children(this.visible_columns.clone().enumerate().map(|(offset, column)| {
                                let cell = Cell { row, column }; let value = data.and_then(|r| r.get(offset)).cloned().unwrap_or_default();
                                grid_cell(value.clone(), 160., cx.theme().border).id(SharedString::from(format!("cell-{row}-{column}"))).cursor_pointer()
                                    .when(this.search.hits.iter().any(|hit| hit.cell == Some(cell)), |d| d.bg(cx.theme().warning).text_color(cx.theme().warning_foreground))
                                    .when(this.is_selected(cell), |d| d.bg(cx.theme().primary).text_color(cx.theme().primary_foreground))
                                    .hover(|d| d.border_color(cx.theme().ring))
                                    .on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                        this.select_cell(cell, event.modifiers.shift); this.selected_text = value.clone(); this.focus.focus(window); cx.notify();
                                    }))
                            }))
                    }).collect()
                }))
                    // GPUI also calls the row renderer for its row-zero sizing probe.
                    // Only the viewport callback should trigger data loading.
                    .with_decoration(SpreadsheetViewport(cx.weak_entity()))
                    .track_scroll(self.grid_scroll.clone())
                    .flex_1();
                div()
                    .flex_1()
                    .min_h_0()
                    .child(self.selection_context_menu(
                        div().size_full().flex().flex_col().child(grid),
                        self.selection.is_some(),
                    ))
                    .into_any_element()
            }).child(tabs).into_any_element()
    }
    pub fn switch_sheet(&mut self, index: usize, cx: &mut Context<Self>) {
        if index == self.active_sheet {
            return;
        }
        let Some(document) = self.document.clone() else {
            return;
        };
        self.search.cancel();
        self.generation += 1;
        let generation = self.generation;
        self.loading = true;
        self.grid_error = None;
        self.grid_rows.clear();
        self.grid_pending = false;
        self.selection = None;
        self.selected_text.clear();
        let worker = cx.background_executor().spawn(async move {
            let mut document = document
                .lock()
                .map_err(|_| anyhow::anyhow!("Document worker failed"))?;
            document.switch_sheet(index)?;
            anyhow::Ok((document.sheets(), document.active_sheet()))
        });
        cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.loading = false;
                match result {
                    Ok((sheets, active)) => {
                        this.sheets = sheets;
                        this.active_sheet = active;
                        this.row = 0;
                        this.column = 0;
                        this.grid_scroll = UniformListScrollHandle::new();
                    }
                    Err(error) => this.show_notice(format!("Cannot open sheet: {error:#}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub fn jump_cell(&mut self, cx: &mut Context<Self>) {
        let result = crate::core::document::parse_cell(&self.cell_input.read(cx).value());
        match result {
            Ok(cell)
                if self
                    .sheets
                    .get(self.active_sheet)
                    .is_some_and(|s| cell.row < s.rows && cell.column < s.columns) =>
            {
                self.row = cell.row;
                self.column = cell.column;
                self.grid_scroll
                    .scroll_to_item(cell.row, ScrollStrategy::Center);
                self.select_cell(cell, false);
            }
            Ok(_) => self.show_notice("That cell is outside the current sheet's used range.", cx),
            Err(error) => self.show_notice(error.to_string(), cx),
        }
        cx.notify();
    }
    fn request_rows(&mut self, visible: Range<usize>, cx: &mut Context<Self>) {
        let columns = self.visible_columns.clone();
        if self.grid_error.is_some() || self.grid_pending {
            return;
        }
        let cached = if self.loaded_columns == columns {
            self.grid_start..self.grid_start + self.grid_rows.len()
        } else {
            0..0
        };
        let Some(rows) = row_window(visible, cached, self.sheets[self.active_sheet].rows) else {
            return;
        };
        let Some(document) = self.document.clone() else {
            return;
        };
        let generation = self.generation;
        let active = self.active_sheet;
        self.grid_pending = true;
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
                if this.generation != generation || this.active_sheet != active {
                    return;
                }
                this.grid_pending = false;
                match result {
                    Ok(rows) => {
                        this.grid_rows = rows;
                        this.grid_start = start;
                        this.loaded_columns = columns;
                        if let Some((_, cell)) = this.selection
                            && let Some(value) = cell
                                .row
                                .checked_sub(start)
                                .and_then(|r| this.grid_rows.get(r))
                                .and_then(|r| {
                                    cell.column
                                        .checked_sub(this.loaded_columns.start)
                                        .and_then(|c| r.get(c))
                                })
                        {
                            this.selected_text.clone_from(value);
                        }
                    }
                    Err(error) => {
                        let message = format!(
                            "Cannot read rows: {error:#}. Reopen the document if it changed."
                        );
                        this.grid_error = Some(message);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Viewer {
    pub fn is_selected(&self, cell: Cell) -> bool {
        self.selection.is_some_and(|(a, b)| {
            (a.row.min(b.row)..=a.row.max(b.row)).contains(&cell.row)
                && (a.column.min(b.column)..=a.column.max(b.column)).contains(&cell.column)
        })
    }
    pub fn select_cell(&mut self, cell: Cell, extend: bool) {
        self.selection = Some((
            if extend {
                self.selection.map(|s| s.0).unwrap_or(cell)
            } else {
                cell
            },
            cell,
        ));
        self.selected_text = cell
            .row
            .checked_sub(self.grid_start)
            .and_then(|r| self.grid_rows.get(r))
            .and_then(|row| {
                cell.column
                    .checked_sub(self.loaded_columns.start)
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
        let Some(sheet) = self.sheets.get(self.active_sheet) else {
            return;
        };
        if sheet.rows == 0 || sheet.columns == 0 {
            return;
        }
        let current = self.selection.map(|s| s.1).unwrap_or_default();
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
        if !self.visible_columns.contains(&cell.column) {
            self.column = cell.column;
        }
        if cell.row < self.row || cell.row > self.row + 12 {
            self.grid_scroll
                .scroll_to_item(cell.row, ScrollStrategy::Center);
        }
        self.select_cell(cell, extend);
        cx.notify();
    }
    pub fn copy_selection(&mut self, cx: &mut Context<Self>) {
        if !self.pages.is_empty() {
            self.copy_document_selection(cx);
            return;
        }
        let Some((a, b)) = self.selection else {
            return;
        };
        let Some(document) = self.document.clone() else {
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

fn grid_cell(text: impl Into<SharedString>, width: f32, border: Hsla) -> Div {
    let text = text.into();
    let preview: String = text.chars().take(256).collect();
    div()
        .w(px(width))
        .h(px(30.))
        .flex_none()
        .px_2()
        .py_1()
        .border_b_1()
        .border_r_1()
        .border_color(border)
        .truncate()
        .child(preview)
}

#[cfg(test)]
mod tests {
    use super::row_window;

    #[test]
    fn prefetches_before_the_visible_rows_leave_the_cache() {
        let initial = row_window(0..20, 0..0, 2224).unwrap();
        assert_eq!(initial, 0..84);
        assert_eq!(row_window(52..72, initial.clone(), 2224), None);
        let next = row_window(53..73, initial, 2224).unwrap();
        assert_eq!(next, 21..137);
        assert_eq!(row_window(64..84, next, 2224), None);
    }

    #[test]
    fn stops_prefetching_when_the_cache_reaches_the_end() {
        let last = row_window(2204..2224, 2100..2184, 2224).unwrap();
        assert_eq!(last, 2172..2224);
        assert_eq!(row_window(2204..2224, last, 2224), None);
        assert_eq!(row_window(0..0, 0..0, 0), None);
    }
}
