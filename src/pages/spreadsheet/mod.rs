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
use std::ops::Range;

const COLUMN_WIDTH: Pixels = px(160.);
const ROW_GUTTER_WIDTH: Pixels = px(64.);
const SCROLLBAR_HEIGHT: Pixels = px(16.);

mod data;
mod selection;
mod viewport;

pub(crate) use viewport::SpreadsheetScroll;
use viewport::horizontal_wheel_delta;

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
