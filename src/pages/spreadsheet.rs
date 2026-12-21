use crate::{
    app::Viewer,
    core::document::{Cell, column_label},
};
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, Disableable, Sizable,
    button::{Button, ButtonVariants},
    input::Input,
    scroll::{Scrollbar, ScrollbarHandle, ScrollbarShow},
};
use std::{cell::Cell as StateCell, ops::Range, rc::Rc};

const COLUMN_WIDTH: Pixels = px(160.);
const ROW_GUTTER_WIDTH: Pixels = px(64.);
const SCROLLBAR_HEIGHT: Pixels = px(16.);

#[derive(Clone, Default)]
pub(crate) struct SpreadsheetScroll {
    x: Rc<StateCell<Pixels>>,
    content_width: Pixels,
    viewport_width: Pixels,
}

impl SpreadsheetScroll {
    fn layout(&mut self, columns: usize, viewport_width: Pixels) {
        self.content_width = COLUMN_WIDTH * columns as f32;
        self.viewport_width = viewport_width.max(px(1.));
        self.set_offset(self.offset());
    }

    pub(crate) fn first_column(&self) -> usize {
        (-self.x.get() / COLUMN_WIDTH).floor() as usize
    }

    pub(crate) fn jump_to_column(&self, column: usize) {
        // Document history can be restored before the viewport has been laid out.
        self.x.set(-COLUMN_WIDTH * column as f32);
    }

    fn reveal_column(&self, column: usize) {
        let left = COLUMN_WIDTH * column as f32;
        let right = left + COLUMN_WIDTH.min(self.viewport_width);
        let start = -self.x.get();
        self.set_offset(point(
            -start.clamp(right - self.viewport_width, left),
            px(0.),
        ));
    }

    fn visible_columns(&self, total: usize) -> Range<usize> {
        let end = ((self.viewport_width - self.x.get()) / COLUMN_WIDTH).ceil() as usize;
        self.first_column()..end.min(total)
    }

    fn scroll_by(&self, delta: Pixels) -> bool {
        let old = self.offset();
        self.set_offset(point(old.x + delta, px(0.)));
        self.offset() != old
    }
}

impl ScrollbarHandle for SpreadsheetScroll {
    fn offset(&self) -> Point<Pixels> {
        point(self.x.get(), px(0.))
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        let min_x = (self.viewport_width - self.content_width).min(px(0.));
        self.x.set(offset.x.clamp(min_x, px(0.)));
    }

    fn content_size(&self) -> Size<Pixels> {
        size(self.content_width, px(0.))
    }
}

fn horizontal_wheel_delta(delta: Point<Pixels>, shift: bool) -> Option<Pixels> {
    let x = if shift && delta.x == px(0.) {
        delta.y
    } else if shift || delta.x.abs() > delta.y.abs() {
        delta.x
    } else {
        return None;
    };
    (x != px(0.) && f32::from(x).is_finite()).then_some(x)
}

fn column_strip(inset: Pixels, cells: impl IntoIterator<Item = impl IntoElement>) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .child(div().flex().relative().left(-inset).children(cells))
}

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
                viewer.reader.row = visible.start;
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
        let Some(sheet) = self.reader.sheets.get(self.reader.active_sheet).cloned() else {
            return div()
                .p_8()
                .child("No worksheets to display.")
                .into_any_element();
        };
        self.reader.spreadsheet_scroll.layout(
            sheet.columns,
            self.reader_pane_width(window) - ROW_GUTTER_WIDTH,
        );
        let scroll = self.reader.spreadsheet_scroll.clone();
        let columns = scroll.visible_columns(sheet.columns);
        let inset = -scroll.offset().x - COLUMN_WIDTH * columns.start as f32;
        let page_width = COLUMN_WIDTH * (scroll.viewport_width / COLUMN_WIDTH).floor().max(1.);
        self.reader.visible_columns = columns.clone();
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
                    .disabled(scroll.offset().x == px(0.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.reader.spreadsheet_scroll.scroll_by(page_width);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("columns-right")
                    .ghost()
                    .small()
                    .label("›")
                    .tooltip("Later columns")
                    .disabled(scroll.viewport_width - scroll.offset().x >= scroll.content_width)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.reader.spreadsheet_scroll.scroll_by(-page_width);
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
                self.reader.format == Some(crate::core::document::Format::Csv),
                |bar| {
                    bar.child(
                        Button::new("sheet-options")
                            .ghost()
                            .small()
                            .label("CSV options")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.reader.sheet_options_visible =
                                    !this.reader.sheet_options_visible;
                                cx.notify();
                            })),
                    )
                },
            )
            .when(self.reader.grid_error.is_some(), |d| {
                d.child(
                    Button::new("retry-rows")
                        .label("Retry rows")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.reader.grid_error = None;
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
                    .disabled(self.reader.selection.is_none())
                    .on_click(cx.listener(|this, _, _, cx| this.copy_selection(cx))),
            )
            .child(
                div().flex_1().min_w_0().child(
                    self.reader
                        .selection
                        .map(|(_, cell)| {
                            format!(
                                "{}{}: {}",
                                column_label(cell.column),
                                cell.row + 1,
                                self.reader.selected_text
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
            .child(grid_cell("", ROW_GUTTER_WIDTH, cx.theme().border))
            .child(column_strip(
                inset,
                columns
                    .map(|column| grid_cell(column_label(column), COLUMN_WIDTH, cx.theme().border)),
            ));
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
            .children(self.reader.sheets.iter().enumerate().map(|(index, sheet)| {
                Button::new(("sheet", index))
                    .ghost()
                    .small()
                    .label(sheet.name.clone())
                    .when(index == self.reader.active_sheet, |b| {
                        b.bg(cx.theme().accent)
                    })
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
                            if let Some(path) = this.reader.current.clone() {
                                this.reload_with_delimiter(path, delimiter, cx);
                            }
                        }))
                },
            ));
        let grid = uniform_list(
            "grid",
            rows,
            cx.processor(move |this, range: Range<usize>, _, cx| {
                range
                    .map(|row| {
                        let data = row
                            .checked_sub(this.reader.grid_start)
                            .and_then(|offset| this.reader.grid_rows.get(offset));
                        let cells = this.reader.visible_columns.clone().map(|column| {
                            let cell = Cell { row, column };
                            let value = column
                                .checked_sub(this.reader.loaded_columns.start)
                                .and_then(|offset| data.and_then(|row| row.get(offset)))
                                .cloned()
                                .unwrap_or_default();
                            grid_cell(value.clone(), COLUMN_WIDTH, cx.theme().border)
                                .id(SharedString::from(format!("cell-{row}-{column}")))
                                .cursor_pointer()
                                .when(
                                    this.search.hits.iter().any(|hit| hit.cell == Some(cell)),
                                    |d| {
                                        d.bg(cx.theme().warning)
                                            .text_color(cx.theme().warning_foreground)
                                    },
                                )
                                .when(this.is_selected(cell), |d| {
                                    d.bg(cx.theme().primary)
                                        .text_color(cx.theme().primary_foreground)
                                })
                                .hover(|d| d.border_color(cx.theme().ring))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                        this.select_cell(cell, event.modifiers.shift);
                                        this.reader.selected_text = value.clone();
                                        this.focus.focus(window);
                                        cx.notify();
                                    }),
                                )
                        });
                        div()
                            .id(("row", row))
                            .flex()
                            .h(px(30.))
                            .bg(if row % 2 == 0 {
                                cx.theme().background
                            } else {
                                cx.theme().muted
                            })
                            .child(grid_cell(
                                (row + 1).to_string(),
                                ROW_GUTTER_WIDTH,
                                cx.theme().border,
                            ))
                            .child(column_strip(inset, cells))
                    })
                    .collect()
            }),
        )
        // The row renderer is also called for the sizing probe.
        .with_decoration(SpreadsheetViewport(cx.weak_entity()))
        .track_scroll(self.reader.grid_scroll.clone())
        .flex_1();

        let viewer = cx.weak_entity();
        // Handle horizontal gestures before the row list can consume the wheel event.
        let wheel_input = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox, window, _| {
                window.on_mouse_event(move |event: &ScrollWheelEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || !hitbox.should_handle_scroll(window) {
                        return;
                    }
                    let delta = event.delta.pixel_delta(px(48.));
                    if let Some(x) = horizontal_wheel_delta(delta, event.modifiers.shift) {
                        let _ = viewer.update(cx, |this, cx| {
                            if this.reader.spreadsheet_scroll.scroll_by(x) {
                                cx.notify();
                            }
                        });
                        cx.stop_propagation();
                    }
                });
            },
        )
        .absolute()
        .inset_0()
        .size_full();
        let body = if rows == 0 || sheet.columns == 0 {
            div()
                .flex_1()
                .child(header)
                .child(div().p_8().child("This sheet is empty."))
        } else {
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(header)
                .child(div().flex_1().min_h_0().child(self.selection_context_menu(
                    div().size_full().flex().flex_col().child(grid),
                    self.reader.selection.is_some(),
                )))
                .when(scroll.content_width > scroll.viewport_width, |body| {
                    body.child(
                        div()
                            .relative()
                            .ml(ROW_GUTTER_WIDTH)
                            .h(SCROLLBAR_HEIGHT)
                            .flex_none()
                            .child(
                                Scrollbar::horizontal(&scroll)
                                    .scrollbar_show(ScrollbarShow::Always),
                            ),
                    )
                })
                .child(wheel_input)
        };
        div()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(controls)
            .when(
                self.reader.format == Some(crate::core::document::Format::Csv)
                    && self.reader.sheet_options_visible,
                |d| d.child(delimiters),
            )
            .child(selection)
            .child(body)
            .child(tabs)
            .into_any_element()
    }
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
            anyhow::Ok((document.sheets(), document.active_sheet()))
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
    fn request_rows(&mut self, visible: Range<usize>, cx: &mut Context<Self>) {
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

impl Viewer {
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

fn grid_cell(text: impl Into<SharedString>, width: Pixels, border: Hsla) -> Div {
    let text = text.into();
    let preview: String = text.chars().take(256).collect();
    div()
        .w(width)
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
    use super::{SpreadsheetScroll, horizontal_wheel_delta, row_window};
    use gpui::{point, px};
    use gpui_component::scroll::ScrollbarHandle;

    #[test]
    fn routes_shift_wheel_and_horizontal_trackpad_input() {
        assert_eq!(horizontal_wheel_delta(point(px(0.), px(-48.)), false), None);
        assert_eq!(
            horizontal_wheel_delta(point(px(0.), px(-48.)), true),
            Some(px(-48.))
        );
        assert_eq!(
            horizontal_wheel_delta(point(px(-5.), px(2.)), false),
            Some(px(-5.))
        );
        assert_eq!(
            horizontal_wheel_delta(point(px(-5.), px(2.)), true),
            Some(px(-5.))
        );
    }

    #[test]
    fn scrolls_partial_columns_and_clamps_to_the_sheet_edges() {
        let mut scroll = SpreadsheetScroll::default();
        scroll.layout(10, px(360.));
        assert_eq!(scroll.visible_columns(10), 0..3);
        assert!(scroll.scroll_by(px(-5.)));
        assert_eq!(scroll.offset().x, px(-5.));
        assert_eq!(scroll.visible_columns(10), 0..3);

        scroll.set_offset(point(px(-2000.), px(0.)));
        assert_eq!(scroll.offset().x, px(-1240.));
        assert_eq!(scroll.visible_columns(10), 7..10);
        assert!(!scroll.scroll_by(px(-48.)));
        assert!(scroll.scroll_by(px(2000.)));
        assert_eq!(scroll.offset().x, px(0.));
    }

    #[test]
    fn reveals_a_partially_visible_column_and_handles_a_sheet_that_fits() {
        let mut scroll = SpreadsheetScroll::default();
        scroll.layout(4, px(360.));
        scroll.reveal_column(2);
        assert_eq!(scroll.offset().x, px(-120.));
        scroll.layout(4, px(640.));
        assert_eq!(scroll.offset().x, px(0.));
        assert!(!scroll.scroll_by(px(-48.)));
    }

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
