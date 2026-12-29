use crate::app::{Viewer, settings::ZoomMode};
use crate::core::document::text::{PageText, TextPosition, TextSelection};
use crate::core::document::{PageLink, PageLinkTarget, PagePixels, PageSize, SearchRect};
use crate::core::services::history::BookmarkScroll;
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme,
    button::Button,
    scroll::{Scrollbar, ScrollbarHandle, ScrollbarShow},
};
use std::{
    cell::Cell,
    collections::HashMap,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

pub(crate) type PageRenderKey = (u64, usize, u32, bool);

#[derive(Clone)]
pub(crate) struct RenderedPage {
    pub(crate) image: Arc<RenderImage>,
    links: Arc<[PageLink]>,
}

pub(crate) struct HoveredPageLink {
    id: (usize, usize),
    label: SharedString,
    scroll_top: (usize, Pixels),
    horizontal_offset: Pixels,
}

const PAGE_PADDING: Pixels = px(12.);
const PAGE_LABEL_GAP: Pixels = px(8.);
const PAGE_LABEL_HEIGHT: Pixels = px(20.);
const READER_PADDING: Pixels = px(48.);
const CUSTOM_ZOOM_WIDTH: f32 = 720.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Margins {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Margins {
    fn detect(pixels: &PagePixels) -> Self {
        let (width, height) = (pixels.width as usize, pixels.height as usize);
        if width == 0
            || height == 0
            || width
                .checked_mul(height)
                .and_then(|area| area.checked_mul(4))
                != Some(pixels.rgba.len())
        {
            return Self::default();
        }

        let mut left = width;
        let mut top = height;
        let mut right = 0;
        let mut bottom = 0;
        for (y, row) in pixels.rgba.chunks_exact(width * 4).enumerate() {
            for (x, pixel) in row.chunks_exact(4).enumerate() {
                // Ignore nearly white pixels and fully transparent pixels.
                if pixel[3] > 0 && pixel[..3].iter().any(|channel| *channel < 250) {
                    left = left.min(x);
                    top = top.min(y);
                    right = right.max(x + 1);
                    bottom = bottom.max(y + 1);
                }
            }
        }

        if left >= right || top >= bottom {
            return Self::default();
        }
        // Keep a border around content and avoid extreme zoom on nearly blank pages.
        let x_padding = (width / 32).max(2);
        let y_padding = (height / 32).max(2);
        let center_x = left + (right - left) / 2;
        let center_y = top + (bottom - top) / 2;
        Self {
            left: left
                .saturating_sub(x_padding)
                .min(center_x.saturating_sub(width / 8)) as f32
                / width as f32,
            top: top
                .saturating_sub(y_padding)
                .min(center_y.saturating_sub(height / 8)) as f32
                / height as f32,
            right: width.saturating_sub((right + x_padding).max(center_x + width / 8)) as f32
                / width as f32,
            bottom: height.saturating_sub((bottom + y_padding).max(center_y + height / 8)) as f32
                / height as f32,
        }
    }

    fn size(self, size: &PageSize) -> PageSize {
        PageSize {
            width: size.width * (1. - self.left - self.right),
            height: size.height * (1. - self.top - self.bottom),
        }
    }
}

#[derive(Clone, Copy)]
struct PageFrame {
    scale: f32,
    size: Size<Pixels>,
    full_size: Size<Pixels>,
    origin: Point<Pixels>,
}

impl PageFrame {
    fn new(size: &PageSize, margins: Margins, scale: f32) -> Self {
        let full_size = gpui::size(px(size.width * scale), px(size.height * scale));
        let cropped = margins.size(size);
        Self {
            scale,
            size: gpui::size(px(cropped.width * scale), px(cropped.height * scale)),
            full_size,
            origin: point(
                full_size.width * margins.left,
                full_size.height * margins.top,
            ),
        }
    }

    fn view_point(self, x: f32, y: f32) -> Point<Pixels> {
        point(px(x * self.scale), px(y * self.scale)) - self.origin
    }

    fn document_point(self, point: Point<Pixels>) -> Point<f32> {
        let point = point + self.origin;
        gpui::point(
            f32::from(point.x) / self.scale,
            f32::from(point.y) / self.scale,
        )
    }
}

#[derive(Clone, Copy, PartialEq)]
struct LayoutSettings {
    viewport: Size<Pixels>,
    columns: usize,
    gap: Pixels,
    zoom: f32,
    fit: ZoomMode,
    crop: bool,
    continuous: bool,
}

impl LayoutSettings {
    fn item_count(self, page_count: usize) -> usize {
        page_count.div_ceil(self.columns)
    }

    fn spread(self, page: usize) -> usize {
        page / self.columns
    }

    fn item(self, page: usize) -> usize {
        if self.continuous {
            self.spread(page)
        } else {
            0
        }
    }
}

struct DocumentLayout {
    settings: LayoutSettings,
    frames: Vec<PageFrame>,
    spread_sizes: Vec<Size<Pixels>>,
}

impl DocumentLayout {
    fn new(settings: LayoutSettings, pages: &[PageSize], crops: &HashMap<usize, Margins>) -> Self {
        let mut frames = Vec::with_capacity(pages.len());
        let mut spread_sizes = Vec::with_capacity(settings.item_count(pages.len()));
        let reference_scale = CUSTOM_ZOOM_WIDTH / pages[0].width;
        let available_height =
            (settings.viewport.height - PAGE_PADDING * 2. - PAGE_LABEL_HEIGHT - PAGE_LABEL_GAP)
                .max(px(64.));
        for (spread, pages) in pages.chunks(settings.columns).enumerate() {
            let gap = settings.gap * (pages.len() - 1) as f32;
            let available_width = (settings.viewport.width - READER_PADDING - gap).max(px(64.));
            let margins = |index| {
                if settings.crop {
                    crops
                        .get(&(spread * settings.columns + index))
                        .copied()
                        .unwrap_or_default()
                } else {
                    Margins::default()
                }
            };
            let (width, height) = pages.iter().enumerate().fold(
                (0.0_f32, 0.0_f32),
                |(width, height), (index, size)| {
                    let cropped = margins(index).size(size);
                    (width + cropped.width, height.max(cropped.height))
                },
            );
            let fit_width = f32::from(available_width) / width;
            let scale = match settings.fit {
                ZoomMode::FitWidth => fit_width,
                ZoomMode::FitPage => fit_width.min(f32::from(available_height) / height),
                ZoomMode::ActualSize => 96. / 72.,
                ZoomMode::Custom => reference_scale * settings.zoom,
            };
            frames.extend(
                pages
                    .iter()
                    .enumerate()
                    .map(|(index, size)| PageFrame::new(size, margins(index), scale)),
            );
            spread_sizes.push(gpui::size(px(width * scale) + gap, px(height * scale)));
        }
        Self {
            settings,
            frames,
            spread_sizes,
        }
    }
}

#[derive(Default)]
pub(crate) struct DocumentScroll {
    horizontal: ScrollHandle,
    starts: Rc<[Pixels]>,
    scroll_item: Rc<Cell<Option<usize>>>,
    layout: Option<DocumentLayout>,
    spread: Option<usize>,
    viewport: Size<Pixels>,
    crops: HashMap<usize, Margins>,
    crop_changed: bool,
    navigation: Option<(usize, Option<SearchRect>)>,
    last_page_turn: Option<Instant>,
    bookmark_scroll: Option<BookmarkScroll>,
}

impl DocumentScroll {
    fn scrollbar(&self, pages: &ListState) -> DocumentScrollbarHandle {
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

    fn take_bookmark_offset(&mut self, page: usize, width: u32) -> Option<Pixels> {
        let scroll = self.bookmark_scroll.take()?;
        let scale = width as f32 / scroll.page_width.max(1) as f32;
        let x = (scroll.x * scale).min(0.);
        let page_height = self.starts[page + 1] - self.starts[page];
        self.horizontal.set_offset(point(px(x), px(0.)));
        Some(px(scroll.y_in_page * scale).clamp(px(0.), page_height))
    }
}

#[derive(Clone)]
struct DocumentScrollbarHandle {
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

    pub fn document_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let prefs = self.reading_prefs();
        let width = self.reader_pane_width(window).max(px(160.));
        let measured = self.reader.document_scroll.viewport;
        let height = if measured.height > px(0.) {
            measured.height
        } else {
            (window.viewport_size().height - px(200.)).max(px(64.))
        };
        let settings = LayoutSettings {
            viewport: size(width, height),
            columns: if prefs.facing_pages { 2 } else { 1 },
            gap: px(f32::from(prefs.page_spacing)),
            zoom: self.reader.zoom,
            fit: self.reader.fit,
            crop: prefs.crop_margins,
            continuous: prefs.continuous,
        };
        let scroll = &mut self.reader.document_scroll;
        let old_scale = scroll
            .layout
            .as_ref()
            .map(|layout| layout.frames[self.reader.page].scale);
        let crop_changed = std::mem::take(&mut scroll.crop_changed);
        let rebuild = scroll
            .layout
            .as_ref()
            .is_none_or(|layout| layout.settings != settings)
            || (settings.crop && crop_changed);
        if rebuild {
            scroll.layout = Some(DocumentLayout::new(
                settings,
                &self.reader.pages,
                &scroll.crops,
            ));
        }

        let spread = (!settings.continuous).then(|| settings.spread(self.reader.page));
        let spread_changed = scroll.spread != spread;
        if rebuild || spread_changed {
            let layout = scroll.layout.as_ref().unwrap();
            let sizes = spread.map_or(layout.spread_sizes.as_slice(), |spread| {
                &layout.spread_sizes[spread..=spread]
            });
            let spread_count = sizes.len();
            let heights = sizes.iter().map(|size| size.height);
            let mut top = px(0.);
            scroll.starts = std::iter::once(top)
                .chain(heights.map(|height| {
                    top += height
                        + PAGE_PADDING * 2.
                        + PAGE_LABEL_HEIGHT
                        + PAGE_LABEL_GAP
                        + if settings.continuous {
                            settings.gap
                        } else {
                            px(0.)
                        };
                    top
                }))
                .collect();
            let old_position = self.reader.page_list.logical_scroll_top();
            let item = settings.item(self.reader.page);
            self.reader.page_list.reset(spread_count);
            self.reader.page_list.scroll_to(ListOffset {
                item_ix: item,
                offset_in_item: if !spread_changed && old_position.item_ix == item {
                    old_position.offset_in_item
                        * old_scale
                            .map_or(1., |scale| layout.frames[self.reader.page].scale / scale)
                } else {
                    px(0.)
                },
            });
            if spread_changed {
                scroll.horizontal.set_offset(point(px(0.), px(0.)));
            }
            scroll.spread = spread;
        }
        let layout = scroll.layout.as_ref().unwrap();
        let item = settings.item(self.reader.page);
        let bookmark_width = f32::from(layout.frames[self.reader.page].full_size.width) as u32;
        if let Some(offset) = scroll.take_bookmark_offset(item, bookmark_width) {
            self.reader.page_list.scroll_to(ListOffset {
                item_ix: item,
                offset_in_item: offset,
            });
        }
        let layout = scroll.layout.as_ref().unwrap();
        if let Some((page, hit)) = scroll.navigation.take() {
            let frame = layout.frames[page];
            let offset = hit.as_ref().map_or(px(0.), |hit| {
                (frame.view_point(hit.x, hit.y).y - px(48.)).max(px(0.))
            });
            self.reader.page_list.scroll_to(ListOffset {
                item_ix: settings.item(page),
                offset_in_item: offset,
            });
            if let Some(hit) = hit {
                let first = settings.spread(page) * settings.columns;
                let spread_x = ((width - layout.spread_sizes[settings.spread(page)].width) / 2.)
                    .max(READER_PADDING / 2.);
                let preceding_width: Pixels = layout.frames[first..page]
                    .iter()
                    .fold(px(0.), |width, frame| {
                        width + frame.size.width + settings.gap
                    });
                let x = spread_x + preceding_width + frame.view_point(hit.x, hit.y).x;
                let adjustment = scroll.horizontal.offset().x;
                if x + adjustment < px(0.) || x + adjustment > width - px(40.) {
                    let max_x = (layout.spread_sizes[settings.spread(page)].width + READER_PADDING
                        - width)
                        .max(px(0.));
                    scroll
                        .horizontal
                        .set_offset(point((-x + px(48.)).clamp(-max_x, px(0.)), px(0.)));
                }
            }
        }
        let spread_width = spread.map_or_else(
            || {
                layout
                    .spread_sizes
                    .iter()
                    .map(|size| size.width)
                    .fold(px(0.), Pixels::max)
            },
            |spread| layout.spread_sizes[spread].width,
        );
        let pages = list(
            self.reader.page_list.clone(),
            cx.processor(|this, index, window, cx| this.spread_item(index, window, cx)),
        )
        .w((spread_width + READER_PADDING).max(width))
        .h_full();
        let viewer = cx.entity().downgrade();
        // Capture vertical input so wheel and keyboard use the same document geometry.
        let reader_input = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                if bounds.size != measured {
                    let viewer = viewer.clone();
                    window.on_next_frame(move |_, cx| {
                        let _ = viewer.update(cx, |this, cx| {
                            this.reader.document_scroll.viewport = bounds.size;
                            cx.notify();
                        });
                    });
                }
                window.on_mouse_event(move |event: &ScrollWheelEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || !hitbox.should_handle_scroll(window) {
                        return;
                    }
                    let line_height = if event.modifiers.control {
                        px(48.)
                    } else {
                        window.line_height()
                    };
                    let delta = event.delta.pixel_delta(line_height);
                    let y = f32::from(delta.y);
                    if y == 0. || !y.is_finite() {
                        return;
                    }
                    let _ = viewer.update(cx, |this, cx| {
                        if event.modifiers.control {
                            this.zoom_by((y * 0.003).clamp(-0.25, 0.25).exp(), cx);
                        } else if delta.y.abs() >= delta.x.abs() {
                            this.scroll_paginated(-delta.y, event.delta.precise(), cx);
                        }
                    });
                    if event.modifiers.control || delta.y.abs() >= delta.x.abs() {
                        cx.stop_propagation();
                    }
                });
            },
        )
        .absolute()
        .inset_0()
        .size_full();
        let scrollbar = self
            .reader
            .document_scroll
            .scrollbar(&self.reader.page_list);
        let mut viewport = div()
            .id("horizontal-pages")
            .size_full()
            .bg(cx.theme().tiles)
            .overflow_x_scroll()
            .track_scroll(&self.reader.document_scroll.horizontal)
            .child(pages);
        viewport.style().restrict_scroll_to_axis = Some(true);
        let content = div()
            .relative()
            .size_full()
            .child(viewport)
            .child(reader_input)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .child(Scrollbar::new(&scrollbar).scrollbar_show(ScrollbarShow::Always)),
            );
        let top = self.reader.page_list.logical_scroll_top();
        if !self.show_link_destinations()
            || self.hovered_page_link.as_ref().is_some_and(|hovered| {
                hovered.scroll_top != (top.item_ix, top.offset_in_item)
                    || hovered.horizontal_offset
                        != self.reader.document_scroll.horizontal.offset().x
            })
        {
            self.hovered_page_link = None;
        }
        let content = content.when_some(self.hovered_page_link.as_ref(), |content, hovered| {
            content.child(
                div()
                    .absolute()
                    .left_3()
                    .right_3()
                    .bottom_3()
                    .flex()
                    .justify_end()
                    .child(
                        div()
                            .min_w_0()
                            .max_w_full()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .border_1()
                            .border_color(cx.theme().border)
                            .bg(cx.theme().background)
                            .text_sm()
                            .truncate()
                            .child(hovered.label.clone()),
                    ),
            )
        });
        #[cfg(feature = "flag")]
        let content = content.when_some(self.linked_page_preview, |content, index| {
            let size = self.reader.pages.get(index).cloned();
            let rendered = size.as_ref().and_then(|_| {
                let layout = self.reader.document_scroll.layout.as_ref()?;
                let render_width = (280. * window.scale_factor()).clamp(64., 4096.) as u32;
                let key = (self.generation, index, render_width, layout.settings.crop);
                self.request_page(key, cx)
            });
            let body = if let (Some(size), Some(rendered)) = (size, rendered) {
                let aspect = size.width / size.height;
                let preview_width = 280_f32.min(320. * aspect);
                let preview_height = preview_width / aspect;
                div()
                    .flex()
                    .justify_center()
                    .child(
                        img(rendered.image)
                            .w(px(preview_width))
                            .h(px(preview_height))
                            .bg(white()),
                    )
                    .into_any_element()
            } else {
                div()
                    .child(format!("Page {} preview", index + 1))
                    .into_any_element()
            };
            content.child(
                div()
                    .id("linked-page-preview")
                    .absolute()
                    .left_3()
                    .bottom_3()
                    .p_2()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background)
                    .shadow_md()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .gap_2()
                            .child(format!("Page {} preview", index + 1))
                            .child(
                                Button::new("close-linked-page-preview")
                                    .label("Close")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.linked_page_preview = None;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(body),
            )
        });
        let has_selection = self
            .reader
            .document_selection
            .is_some_and(|selection| selection.anchor != selection.head);
        self.selection_context_menu(content, has_selection)
            .into_any_element()
    }

    fn spread_item(
        &mut self,
        item: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let layout = self.reader.document_scroll.layout.as_ref().unwrap();
        let settings = layout.settings;
        let spread = self.reader.document_scroll.spread.unwrap_or(item);
        let left = ((settings.viewport.width - layout.spread_sizes[spread].width) / 2.)
            .max(READER_PADDING / 2.);
        let first = spread * settings.columns;
        let end = (first + settings.columns).min(self.reader.pages.len());
        div()
            .w_full()
            .flex()
            .pl(left)
            .items_start()
            .gap(settings.gap)
            .pt(PAGE_PADDING)
            .pb(PAGE_PADDING
                + if settings.continuous {
                    settings.gap
                } else {
                    px(0.)
                })
            .children((first..end).map(|page| self.page_item(page, window, cx)))
            .into_any_element()
    }

    fn page_item(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let layout = self.reader.document_scroll.layout.as_ref().unwrap();
        let frame = layout.frames[index];
        let render_width =
            (f32::from(frame.full_size.width) * window.scale_factor()).clamp(64., 4096.) as u32;
        let key = (self.generation, index, render_width, layout.settings.crop);
        let rendered = self.request_page(key, cx).or_else(|| {
            if self.render_errors.contains_key(&key) {
                return None;
            }
            self.images
                .get_most_recent_matching(|(generation, page, _, _)| {
                    (*generation, *page) == (key.0, index)
                })
        });
        let mut page = div()
            .relative()
            .overflow_hidden()
            .w(frame.size.width)
            .h(frame.size.height)
            .bg(cx.theme().background)
            .flex_none();
        if let Some(rendered) = &rendered {
            page = page.bg(white()).child(
                img(rendered.image.clone())
                    .absolute()
                    .left(-frame.origin.x)
                    .top(-frame.origin.y)
                    .w(frame.full_size.width)
                    .h(frame.full_size.height)
                    .object_fit(ObjectFit::Fill),
            );
        } else if let Some(error) = self.render_errors.get(&key) {
            page = page.child(
                div()
                    .p_6()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(error.clone())
                    .child(Button::new(("retry", index)).label("Retry page").on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.render_errors.remove(&key);
                            cx.notify();
                        }),
                    )),
            );
        } else {
            page = page.child(div().p_6().child(format!("Rendering page {}…", index + 1)));
        }
        if let Some(text) = self.request_page_text(index, cx) {
            if let Some(selection) = self.reader.document_selection {
                let range = selection.page_range(index, text.text.len());
                for rect in text.selection_rects(range) {
                    let origin = frame.view_point(rect.x, rect.y);
                    page = page.child(
                        div()
                            .absolute()
                            .left(origin.x)
                            .top(origin.y)
                            .w(px(rect.width * frame.scale))
                            .h(px(rect.height * frame.scale))
                            .bg(cx.theme().primary.opacity(0.47)),
                    );
                }
            }
            let viewer = cx.entity().downgrade();
            page = page.cursor(CursorStyle::IBeam).child(
                canvas(
                    |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                    move |bounds, hitbox, window, _| {
                        let hitbox = hitbox.id;
                        let down_viewer = viewer.clone();
                        let down_text = text.clone();
                        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                            if phase != DispatchPhase::Bubble
                                || event.button != MouseButton::Left
                                || !hitbox.is_hovered(window)
                            {
                                return;
                            }
                            let point = frame.document_point(event.position - bounds.origin);
                            let offset = down_text.hit_test(point.x, point.y);
                            let _ = down_viewer.update(cx, |this, cx| {
                                this.focus.focus(window);
                                this.reader.selecting_text = offset.is_some();
                                if let Some(offset) = offset {
                                    let position = TextPosition {
                                        page: index,
                                        offset,
                                    };
                                    let anchor = if event.modifiers.shift {
                                        this.reader
                                            .document_selection
                                            .map_or(position, |s| s.anchor)
                                    } else {
                                        position
                                    };
                                    this.reader.document_selection = Some(TextSelection {
                                        anchor,
                                        head: position,
                                    });
                                } else {
                                    this.reader.document_selection = None;
                                    this.show_notice("This page has no selectable text.", cx);
                                }
                                cx.notify();
                            });
                        });
                        let move_viewer = viewer.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                            if phase != DispatchPhase::Bubble {
                                return;
                            }
                            let _ = move_viewer.update(cx, |this, cx| {
                                if event.pressed_button != Some(MouseButton::Left) {
                                    this.reader.selecting_text = false;
                                }
                                if !this.reader.selecting_text || !hitbox.is_hovered(window) {
                                    return;
                                }
                                let point = frame.document_point(event.position - bounds.origin);
                                if let Some(offset) = text.hit_test(point.x, point.y)
                                    && let Some(selection) = &mut this.reader.document_selection
                                {
                                    let head = TextPosition {
                                        page: index,
                                        offset,
                                    };
                                    if selection.head != head {
                                        selection.head = head;
                                        cx.notify();
                                    }
                                }
                            });
                        });
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture && event.button == MouseButton::Left
                            {
                                let _ =
                                    viewer.update(cx, |this, _| this.reader.selecting_text = false);
                            }
                        });
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            );
        }
        for hit in self
            .search
            .hits
            .iter()
            .filter(|hit| hit.page == Some(index))
        {
            for rect in &hit.rectangles {
                let origin = frame.view_point(rect.x, rect.y);
                page = page.child(
                    div()
                        .absolute()
                        .left(origin.x)
                        .top(origin.y)
                        .w(px(rect.width * frame.scale))
                        .h(px(rect.height * frame.scale))
                        .bg(cx.theme().warning.opacity(0.4)),
                );
            }
        }
        if let Some(rendered) = &rendered {
            let show_destinations = self.show_link_destinations();
            for (link_index, link) in rendered.links.iter().enumerate() {
                let can_preview =
                    cfg!(feature = "flag") && matches!(link.target, PageLinkTarget::Page(_));
                if !show_destinations && !can_preview {
                    continue;
                }
                let mut hit_area = div()
                    .id(("pdf-link", link_index))
                    .absolute()
                    .left(px(link.left * f32::from(frame.full_size.width)) - frame.origin.x)
                    .top(px(link.top * f32::from(frame.full_size.height)) - frame.origin.y)
                    .w(px(
                        (link.right - link.left) * f32::from(frame.full_size.width)
                    ))
                    .h(px(
                        (link.bottom - link.top) * f32::from(frame.full_size.height)
                    ));
                if show_destinations {
                    let id = (index, link_index);
                    let label: SharedString = match &link.target {
                        PageLinkTarget::Page(target) => format!("Page {}", target + 1).into(),
                        PageLinkTarget::Uri(uri) => SharedString::new(uri.as_str()),
                    };
                    hit_area = hit_area
                        .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                            if event.pressed_button.is_none()
                                && this
                                    .hovered_page_link
                                    .as_ref()
                                    .is_none_or(|hovered| hovered.id != id)
                            {
                                let top = this.reader.page_list.logical_scroll_top();
                                this.hovered_page_link = Some(HoveredPageLink {
                                    id,
                                    label: label.clone(),
                                    scroll_top: (top.item_ix, top.offset_in_item),
                                    horizontal_offset: this
                                        .reader
                                        .document_scroll
                                        .horizontal
                                        .offset()
                                        .x,
                                });
                                cx.notify();
                            }
                        }))
                        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                            if !*hovered
                                && this
                                    .hovered_page_link
                                    .as_ref()
                                    .is_some_and(|hovered| hovered.id == id)
                            {
                                this.hovered_page_link = None;
                                cx.notify();
                            }
                        }));
                }
                #[cfg(feature = "flag")]
                if let PageLinkTarget::Page(target) = link.target {
                    hit_area = hit_area.cursor_pointer().on_click(cx.listener(
                        move |this, event: &ClickEvent, _, cx| {
                            if let ClickEvent::Mouse(event) = event
                                && (event.up.button != MouseButton::Left
                                    || event.down.modifiers.modified()
                                    || event.up.modifiers.modified()
                                    || (event.up.position - event.down.position).magnitude() > 4.)
                            {
                                return;
                            }
                            this.linked_page_preview = Some(target);
                            cx.stop_propagation();
                            cx.notify();
                        },
                    ));
                }
                page = page.child(hit_area);
            }
        }
        div()
            .w(frame.size.width)
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .gap(PAGE_LABEL_GAP)
            .child(
                div()
                    .h(PAGE_LABEL_HEIGHT)
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(format!("Page {}", index + 1))
                    .when_some(self.text_errors.get(&index).cloned(), |label, error| {
                        label.child(
                            Button::new(("retry-text", index))
                                .label("Retry text")
                                .tooltip(error)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.text_errors.remove(&index);
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .child(page)
            .into_any_element()
    }

    pub fn clear_document_selection(&mut self) {
        self.hovered_page_link = None;
        self.reader.document_selection = None;
        self.reader.selecting_text = false;
        self.page_text.clear();
        self.text_pending.clear();
        self.text_errors.clear();
    }

    fn request_page_text(&mut self, index: usize, cx: &mut Context<Self>) -> Option<Arc<PageText>> {
        if let Some(text) = self.page_text.get(&index) {
            return Some(text);
        }
        if self.text_pending.contains(&index)
            || self.text_pending.len() >= 2
            || self.text_errors.contains_key(&index)
        {
            return None;
        }
        let document = self.reader.document.clone()?;
        let generation = self.generation;
        self.text_pending.insert(index);
        let worker = cx.background_executor().spawn(async move {
            let text = document
                .lock()
                .map_err(|_| anyhow::anyhow!("Document worker failed"))?
                .selection_text(index)?;
            anyhow::ensure!(
                text.bytes() <= 8 * 1024 * 1024,
                "Page text exceeds the selection memory limit"
            );
            anyhow::Ok(Arc::new(text))
        });
        cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.text_pending.remove(&index);
                match result {
                    Ok(text) => {
                        let bytes = text.bytes();
                        this.page_text.insert(index, text, bytes);
                    }
                    Err(error) => {
                        this.text_errors
                            .insert(index, format!("Cannot select page text: {error:#}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
        None
    }

    pub fn copy_document_selection(&mut self, cx: &mut Context<Self>) {
        let Some(selection) = self.reader.document_selection else {
            return;
        };
        let (start, end) = selection.ordered();
        if start == end {
            return;
        }
        let Some(document) = self.reader.document.clone() else {
            return;
        };
        let generation = self.generation;
        let worker = cx.background_executor().spawn(async move {
            let document = document
                .lock()
                .map_err(|_| anyhow::anyhow!("Document worker failed"))?;
            let mut result = String::new();
            for page in start.page..=end.page {
                let text = document.selection_text(page)?;
                let range = selection.page_range(page, text.text.len());
                let selected = text
                    .text
                    .get(range)
                    .ok_or_else(|| anyhow::anyhow!("Invalid text selection"))?;
                if page > start.page {
                    result.push('\n');
                }
                anyhow::ensure!(
                    result.len().saturating_add(selected.len()) <= 8 * 1024 * 1024,
                    "Select up to 8 MiB of text at once"
                );
                result.push_str(selected);
            }
            anyhow::Ok(result)
        });
        cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation
                    || this.reader.document_selection != Some(selection)
                {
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

    fn request_page(&mut self, key: PageRenderKey, cx: &mut Context<Self>) -> Option<RenderedPage> {
        let (_, index, width, crop) = key;
        if let Some(image) = self.images.get(&key) {
            return Some(image);
        }
        if self.pending.contains(&key)
            || self.pending.len() >= 2
            || self.render_errors.contains_key(&key)
        {
            return None;
        }
        let document = self.reader.document.clone()?;
        self.pending.insert(key);
        let detect_crop = crop && !self.reader.document_scroll.crops.contains_key(&index);
        let worker = cx.background_executor().spawn(async move {
            let pixels = document
                .lock()
                .map_err(|_| anyhow::anyhow!("Document worker failed"))?
                .render(index, width)?;
            let margins = detect_crop.then(|| Margins::detect(&pixels));
            let links = pixels.links;
            let mut rgba = pixels.rgba;
            for pixel in rgba.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
            let buffer = image::RgbaImage::from_raw(pixels.width, pixels.height, rgba)
                .ok_or_else(|| anyhow::anyhow!("Engine returned invalid pixels"))?;
            let bytes = buffer.len()
                + links.len() * std::mem::size_of::<PageLink>()
                + links
                    .iter()
                    .map(|link| match &link.target {
                        PageLinkTarget::Page(_) => 0,
                        PageLinkTarget::Uri(uri) => uri.capacity(),
                    })
                    .sum::<usize>();
            anyhow::Ok((
                RenderedPage {
                    image: Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])),
                    links: links.into(),
                },
                bytes,
                margins,
            ))
        });
        cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != key.0 {
                    return;
                }
                this.pending.remove(&key);
                match result {
                    Ok((image, bytes, margins)) => {
                        if let Some(margins) = margins
                            && let std::collections::hash_map::Entry::Vacant(entry) =
                                this.reader.document_scroll.crops.entry(index)
                        {
                            entry.insert(margins);
                            this.reader.document_scroll.crop_changed |=
                                margins != Margins::default();
                        }
                        for evicted in this.images.insert(key, image, bytes) {
                            cx.drop_image(evicted.image, None);
                        }
                    }
                    Err(error) => {
                        this.render_errors
                            .insert(key, format!("Cannot render this page: {error:#}"));
                        tracing::warn!(%error, "Page render failed");
                    }
                }
                cx.notify();
            });
        })
        .detach();
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DocumentLayout, DocumentScrollbarHandle, LayoutSettings, Margins, PAGE_LABEL_GAP,
        PAGE_LABEL_HEIGHT, PAGE_PADDING, PageFrame, PagePixels, PageSize, READER_PADDING, ZoomMode,
    };
    use gpui::{ListAlignment, ListState, ScrollHandle, point, px, size};
    use gpui_component::scroll::ScrollbarHandle;
    use std::{cell::Cell, collections::HashMap, rc::Rc};

    fn page(width: f32, height: f32) -> PageSize {
        PageSize { width, height }
    }

    fn layout_settings() -> LayoutSettings {
        LayoutSettings {
            viewport: size(px(1000.), px(700.)),
            columns: 2,
            gap: px(24.),
            zoom: 1.,
            fit: ZoomMode::FitPage,
            crop: false,
            continuous: true,
        }
    }

    #[test]
    fn facing_pages_fit_together_and_keep_document_page_indices() {
        let mut settings = layout_settings();
        let pages = [page(600., 800.), page(480., 980.), page(640., 720.)];
        let layout = DocumentLayout::new(settings, &pages, &HashMap::new());
        assert_eq!(layout.spread_sizes.len(), 2);
        assert_eq!(settings.item(0), settings.item(1));
        assert_eq!(settings.item(2), 1);
        assert_eq!(layout.frames[0].scale, layout.frames[1].scale);
        assert!(layout.spread_sizes[0].width <= px(1000.) - READER_PADDING);
        assert!(
            layout.spread_sizes[0].height + PAGE_PADDING * 2. + PAGE_LABEL_HEIGHT + PAGE_LABEL_GAP
                <= px(700.) + px(0.01)
        );
        settings.continuous = false;
        assert_eq!(settings.item(2), 0);
        assert_eq!(settings.spread(2), 1);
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
    fn margin_crop_keeps_blank_pages_and_preserves_content_coordinates() {
        let mut pixels = PagePixels {
            width: 100,
            height: 100,
            rgba: vec![255; 100 * 100 * 4],
            links: Vec::new(),
        };
        assert_eq!(Margins::detect(&pixels), Margins::default());
        for y in 30..90 {
            for x in 20..70 {
                let start = (y * 100 + x) * 4;
                pixels.rgba[start..start + 3].fill(100);
            }
        }
        let margins = Margins::detect(&pixels);
        assert!(margins.left > 0. && margins.left < 0.2);
        assert!(margins.top > 0. && margins.top < 0.3);
        assert!(margins.right > 0. && margins.right < 0.3);
        assert!(margins.bottom > 0. && margins.bottom < 0.1);

        let frame = PageFrame::new(&page(100., 100.), margins, 2.);
        let view = frame.view_point(20., 30.);
        assert!(view.x >= px(0.) && view.y >= px(0.));
        assert_eq!(frame.document_point(view), point(20., 30.));
    }
}

#[cfg(test)]
mod bookmark_tests {
    use super::DocumentScroll;
    use gpui::{ListOffset, point, px};
    use std::rc::Rc;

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
