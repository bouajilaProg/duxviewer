use super::{
    CUSTOM_ZOOM_WIDTH,
    layout::{DocumentLayout, Margins},
};
use crate::{
    app::{Viewer, settings::ZoomMode},
    core::{document::SearchRect, services::history::BookmarkScroll},
};
use gpui::{Context, ListOffset, ListState, Pixels, Point, ScrollHandle, Size, point, px, size};
use gpui_component::scroll::ScrollbarHandle;
use std::{
    cell::Cell,
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(crate) struct DocumentScroll {
    pub(super) horizontal: ScrollHandle,
    pub(super) starts: Rc<[Pixels]>,
    pub(super) scroll_item: Rc<Cell<Option<usize>>>,
    pub(super) layout: Option<DocumentLayout>,
    pub(super) spread: Option<usize>,
    pub(super) viewport: Size<Pixels>,
    pub(super) crops: HashMap<usize, Margins>,
    pub(super) crop_changed: bool,
    pub(super) navigation: Option<(usize, Option<SearchRect>)>,
    pub(super) last_page_turn: Option<Instant>,
    bookmark_scroll: Option<BookmarkScroll>,
}

impl DocumentScroll {
    pub(super) fn scrollbar(&self, pages: &ListState) -> DocumentScrollbarHandle {
        DocumentScrollbarHandle {
            horizontal: self.horizontal.clone(),
            starts: self.starts.clone(),
            scroll_item: self.scroll_item.clone(),
            pages: pages.clone(),
        }
    }

    pub(crate) fn bookmark_scroll(&self, width: u32, top: ListOffset) -> BookmarkScroll {
        BookmarkScroll {
            page_width: width,
            x: self.horizontal.offset().x.into(),
            y_in_page: top.offset_in_item.into(),
        }
    }

    pub(crate) fn restore_bookmark(&mut self, scroll: BookmarkScroll) {
        self.bookmark_scroll = Some(scroll);
    }

    pub(super) fn take_bookmark_offset(&mut self, page: usize, width: u32) -> Option<Pixels> {
        let scroll = self.bookmark_scroll.take()?;
        let scale = width as f32 / scroll.page_width.max(1) as f32;
        let x = (scroll.x * scale).min(0.);
        let page_height = self.starts[page + 1] - self.starts[page];
        self.horizontal.set_offset(point(px(x), px(0.)));
        Some(px(scroll.y_in_page * scale).clamp(px(0.), page_height))
    }
}

#[derive(Clone)]
pub(super) struct DocumentScrollbarHandle {
    horizontal: ScrollHandle,
    starts: Rc<[Pixels]>,
    scroll_item: Rc<Cell<Option<usize>>>,
    pages: ListState,
}

impl DocumentScrollbarHandle {
    fn max_y(&self) -> Pixels {
        (self.content_size().height - self.pages.viewport_bounds().size.height).max(px(0.))
    }
}

impl ScrollbarHandle for DocumentScrollbarHandle {
    fn offset(&self) -> Point<Pixels> {
        let top = self.pages.logical_scroll_top();
        let start = self
            .starts
            .get(top.item_ix)
            .copied()
            .unwrap_or_else(|| self.content_size().height);
        point(
            self.horizontal.offset().x,
            -(start + top.offset_in_item).min(self.max_y()),
        )
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        let previous = self.offset();
        if offset.x != previous.x {
            self.horizontal.set_offset(point(offset.x, px(0.)));
        }
        let top = (-offset.y).clamp(px(0.), self.max_y());
        if top != -previous.y && self.starts.len() > 1 {
            let item = self
                .starts
                .partition_point(|start| *start <= top)
                .saturating_sub(1)
                .min(self.starts.len() - 2);
            self.pages.scroll_to(ListOffset {
                item_ix: item,
                offset_in_item: top - self.starts[item],
            });
            self.scroll_item.set(Some(item));
        }
    }

    fn content_size(&self) -> Size<Pixels> {
        size(
            self.horizontal.content_size().width,
            self.starts.last().copied().unwrap_or_default(),
        )
    }
}

impl Viewer {
    pub(crate) fn current_bookmark_layout(&self) -> Option<(u32, ListOffset)> {
        let frame = self
            .reader
            .document_scroll
            .layout
            .as_ref()?
            .frames
            .get(self.reader.page)?;
        Some((
            f32::from(frame.full_size.width) as u32,
            self.reader.page_list.logical_scroll_top(),
        ))
    }

    pub(crate) fn sync_document_scroll(&mut self) {
        let Some(item) = self.reader.document_scroll.scroll_item.take() else {
            return;
        };
        let Some(layout) = &self.reader.document_scroll.layout else {
            return;
        };
        let settings = layout.settings;
        if settings.continuous && settings.item(self.reader.page) != item {
            self.reader.page =
                (item * settings.columns).min(self.reader.pages.len().saturating_sub(1));
        }
    }

    pub(crate) fn navigate_document_page(
        &mut self,
        page: usize,
        hit: Option<&SearchRect>,
        cx: &mut Context<Self>,
    ) {
        if page < self.reader.pages.len() {
            self.reader.document_scroll.scroll_item.take();
            self.reader.page = page;
            self.reader.document_scroll.navigation = Some((page, hit.cloned()));
            cx.notify();
        }
    }

    pub(crate) fn effective_document_zoom(&self) -> f32 {
        if self
            .reader
            .text_reader
            .as_ref()
            .is_some_and(|reader| reader.is_markdown())
        {
            return self.markdown_zoom;
        }
        if self.reader.fit == ZoomMode::Custom {
            return self.reader.zoom;
        }
        match (
            self.reader.document_scroll.layout.as_ref(),
            self.reader.pages.first(),
        ) {
            (Some(layout), Some(first)) if layout.settings.fit == self.reader.fit => {
                layout.frames[self.reader.page].scale * first.width / CUSTOM_ZOOM_WIDTH
            }
            _ => self.reader.zoom,
        }
    }

    pub(crate) fn scroll_paginated(
        &mut self,
        distance: Pixels,
        wheel: bool,
        cx: &mut Context<Self>,
    ) {
        let scroll = &self.reader.document_scroll;
        let Some(layout) = &scroll.layout else { return };
        let settings = layout.settings;
        let scrollbar = scroll.scrollbar(&self.reader.page_list);
        let offset = scrollbar.offset();
        let next_y = (offset.y - distance * self.reading_prefs().scroll_factor())
            .clamp(-scrollbar.max_y(), px(0.));
        if next_y != offset.y {
            scrollbar.set_offset(point(offset.x, next_y));
            self.sync_document_scroll();
            cx.notify();
        } else if !settings.continuous
            && distance != px(0.)
            && (!wheel
                || scroll
                    .last_page_turn
                    .is_none_or(|last| last.elapsed() >= Duration::from_millis(220)))
        {
            let direction = if distance > px(0.) { 1 } else { -1 };
            if let Some(page) = settings
                .spread(self.reader.page)
                .checked_add_signed(direction)
                .map(|spread| spread * settings.columns)
                .filter(|page| *page < self.reader.pages.len())
            {
                self.reader.document_scroll.last_page_turn = Some(Instant::now());
                self.navigate_document_page(page, None, cx);
            }
        }
    }
}
#[cfg(test)]
mod bookmark_tests {
    use super::{DocumentScroll, DocumentScrollbarHandle};
    use gpui::{ListAlignment, ListOffset, ListState, ScrollHandle, point, px};
    use gpui_component::scroll::ScrollbarHandle;
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn bookmark_offset_is_clamped_to_the_current_page_height() {
        let mut scroll = DocumentScroll::default();
        let saved = scroll.bookmark_scroll(
            600,
            ListOffset {
                item_ix: 1,
                offset_in_item: px(500.),
            },
        );
        scroll.restore_bookmark(saved);
        scroll.starts = Rc::from([px(0.), px(100.), px(300.)]);
        assert_eq!(scroll.take_bookmark_offset(1, 600), Some(px(200.)));
    }
    #[test]
    fn document_scrollbar_reaches_unmeasured_spreads_without_panning_sideways() {
        let handle = DocumentScrollbarHandle {
            horizontal: ScrollHandle::new(),
            starts: Rc::from([px(0.), px(852.), px(1304.)]),
            scroll_item: Rc::new(Cell::new(None)),
            pages: ListState::new(2, ListAlignment::Top, px(0.)),
        };
        assert_eq!(handle.content_size().height, px(1304.));
        handle.set_offset(point(px(-30.), px(0.)));
        assert_eq!(handle.pages.logical_scroll_top().item_ix, 0);
        assert_eq!(handle.scroll_item.take(), None);

        handle.set_offset(point(px(-30.), px(-900.)));
        let top = handle.pages.logical_scroll_top();
        assert_eq!(top.item_ix, 1);
        assert_eq!(top.offset_in_item, px(48.));
        assert_eq!(handle.offset(), point(px(-30.), px(-900.)));
        assert_eq!(handle.scroll_item.take(), Some(1));
    }

    #[test]
    fn bookmark_restores_scroll_at_the_laid_out_width() {
        let mut source = DocumentScroll::default();
        source.horizontal.set_offset(point(px(-80.), px(0.)));
        let saved = source.bookmark_scroll(
            600,
            ListOffset {
                item_ix: 0,
                offset_in_item: px(160.),
            },
        );
        source.restore_bookmark(saved);
        source.starts = Rc::from([px(0.), px(1200.)]);
        assert_eq!(source.take_bookmark_offset(0, 900), Some(px(240.)));
        assert_eq!(source.horizontal.offset().x, px(-120.));
        assert_eq!(source.take_bookmark_offset(0, 900), None);
    }
}
