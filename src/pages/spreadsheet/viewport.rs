use super::COLUMN_WIDTH;
use gpui::{Pixels, Point, Size, point, px, size};
use gpui_component::scroll::ScrollbarHandle;
use std::{cell::Cell, ops::Range, rc::Rc};

#[derive(Clone, Default)]
pub(crate) struct SpreadsheetScroll {
    x: Rc<Cell<Pixels>>,
    pub(super) content_width: Pixels,
    pub(super) viewport_width: Pixels,
}

impl SpreadsheetScroll {
    pub(super) fn layout(&mut self, columns: usize, viewport_width: Pixels) {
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

    pub(super) fn reveal_column(&self, column: usize) {
        let left = COLUMN_WIDTH * column as f32;
        let right = left + COLUMN_WIDTH.min(self.viewport_width);
        let start = -self.x.get();
        self.set_offset(point(
            -start.clamp(right - self.viewport_width, left),
            px(0.),
        ));
    }

    pub(super) fn visible_columns(&self, total: usize) -> Range<usize> {
        let end = ((self.viewport_width - self.x.get()) / COLUMN_WIDTH).ceil() as usize;
        self.first_column()..end.min(total)
    }

    pub(super) fn scroll_by(&self, delta: Pixels) -> bool {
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

pub(super) fn horizontal_wheel_delta(delta: Point<Pixels>, shift: bool) -> Option<Pixels> {
    let x = if shift && delta.x == px(0.) {
        delta.y
    } else if shift || delta.x.abs() > delta.y.abs() {
        delta.x
    } else {
        return None;
    };
    (x != px(0.) && f32::from(x).is_finite()).then_some(x)
}

pub(super) fn row_window(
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

#[cfg(test)]
mod tests {
    use super::{SpreadsheetScroll, horizontal_wheel_delta, row_window};
    use gpui::{point, px};
    use gpui_component::scroll::ScrollbarHandle;

    #[test]
    fn reopening_near_the_end_prefetches_only_existing_rows() {
        let requested = row_window(97..100, 0..20, 100).unwrap();
        assert_eq!(requested, 65..100);
        assert_eq!(row_window(97..100, requested, 100), None);
    }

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
