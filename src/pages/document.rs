use crate::app::Viewer;
use crate::core::document::text::{PageText, TextPosition, TextSelection};
use crate::core::document::{PageLink, PageLinkTarget, PageSize};
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme,
    button::Button,
    scroll::{Scrollbar, ScrollbarHandle, ScrollbarShow},
};
use std::{cell::Cell, rc::Rc, sync::Arc};

const PAGE_PADDING: Pixels = px(12.);
const PAGE_GAP: Pixels = px(8.);
const PAGE_LABEL_HEIGHT: Pixels = px(20.);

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

fn page_image_height(width: u32, size: &PageSize) -> Pixels {
    px(width as f32 * size.height / size.width)
}

#[derive(Clone, Default)]
pub(crate) struct DocumentScroll {
    horizontal: ScrollHandle,
    page_starts: Rc<[Pixels]>,
    scrollbar_page: Rc<Cell<Option<usize>>>,
}

impl DocumentScroll {
    fn update_page_starts(&mut self, pages: &[PageSize], width: u32) {
        // The list measures nearby pages only. Use page geometry so the thumb
        // can reach pages that have never been laid out.
        let mut top = px(0.);
        self.page_starts = std::iter::once(top)
            .chain(pages.iter().map(|page| {
                top += page_image_height(width, page)
                    + PAGE_PADDING * 2.
                    + PAGE_GAP
                    + PAGE_LABEL_HEIGHT;
                top
            }))
            .collect();
    }

    pub(crate) fn take_scrollbar_page(&self) -> Option<usize> {
        self.scrollbar_page.take()
    }
}

#[derive(Clone)]
struct DocumentScrollbarHandle {
    scroll: DocumentScroll,
    pages: ListState,
}

impl ScrollbarHandle for DocumentScrollbarHandle {
    fn offset(&self) -> Point<Pixels> {
        let top = self.pages.logical_scroll_top();
        let start = self.scroll.page_starts[top.item_ix.min(self.scroll.page_starts.len() - 1)];
        let max_y =
            (self.content_size().height - self.pages.viewport_bounds().size.height).max(px(0.));
        point(
            self.scroll.horizontal.offset().x,
            -(start + top.offset_in_item).min(max_y),
        )
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        let previous = self.offset();
        if offset.x != previous.x {
            self.scroll.horizontal.set_offset(point(offset.x, px(0.)));
        }
        if offset.y != previous.y {
            let starts = &self.scroll.page_starts;
            let top = -offset.y;
            let page = starts
                .partition_point(|start| *start <= top)
                .saturating_sub(1)
                .min(starts.len() - 2);
            self.pages.scroll_to(ListOffset {
                item_ix: page,
                offset_in_item: top - starts[page],
            });
            self.scroll.scrollbar_page.set(Some(page));
        }
    }

    fn content_size(&self) -> Size<Pixels> {
        size(
            self.scroll.horizontal.content_size().width,
            self.scroll.page_starts.last().copied().unwrap_or_default(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{DocumentScroll, DocumentScrollbarHandle, PageSize, ScrollbarHandle};
    use gpui::{ListAlignment, ListState, point, px};

    #[test]
    fn document_scrollbar_reaches_unmeasured_pages_without_panning_sideways() {
        let mut scroll = DocumentScroll::default();
        scroll.update_page_starts(
            &[
                PageSize {
                    width: 600.,
                    height: 800.,
                },
                PageSize {
                    width: 600.,
                    height: 400.,
                },
            ],
            600,
        );
        let handle = DocumentScrollbarHandle {
            scroll,
            pages: ListState::new(2, ListAlignment::Top, px(0.)),
        };
        assert_eq!(handle.content_size().height, px(1304.));

        handle.set_offset(point(px(-30.), px(0.)));
        assert_eq!(handle.pages.logical_scroll_top().item_ix, 0);
        assert_eq!(handle.scroll.take_scrollbar_page(), None);

        handle.set_offset(point(px(-30.), px(-900.)));
        let top = handle.pages.logical_scroll_top();
        assert_eq!(top.item_ix, 1);
        assert_eq!(top.offset_in_item, px(48.));
        assert_eq!(handle.offset(), point(px(-30.), px(-900.)));
        assert_eq!(handle.scroll.take_scrollbar_page(), Some(1));
    }
}

impl Viewer {
    pub fn document_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(size) = self.pages.get(self.page).cloned() else {
            return div().p_8().child("No pages to display.").into_any_element();
        };
        let content_width = f32::from(self.reader_pane_width(window)).max(160.);
        let available_width = (content_width - 48.).max(112.);
        let viewport_height = f32::from(self.page_list.viewport_bounds().size.height);
        let available_height = if viewport_height > 0. {
            viewport_height - 64.
        } else {
            f32::from(window.viewport_size().height) - 320.
        }
        .max(64.);
        let display_width = match self.fit {
            1 => available_width,
            2 => available_width.min(available_height * size.width / size.height),
            _ => 720. * self.zoom,
        };
        self.zoom = display_width / 720.;
        let width = (display_width as u32).max(1);
        if self.page_width != width {
            self.hovered_page_link = None;
            let position = self.page_list.logical_scroll_top();
            let offset = if self.page_width > 0 && position.item_ix == self.page {
                position.offset_in_item * (width as f32 / self.page_width as f32)
            } else {
                px(0.)
            };
            self.page_width = width;
            self.document_scroll.update_page_starts(&self.pages, width);
            self.page_list.reset(self.pages.len());
            self.page_list.scroll_to(ListOffset {
                item_ix: self.page,
                offset_in_item: offset,
            });
        }
        let pages = list(
            self.page_list.clone(),
            cx.processor(|this, index, window, cx| this.page_item(index, window, cx)),
        )
        .w(px((width as f32 + 48.).max(content_width)))
        .h_full();
        let viewer = cx.entity().downgrade();
        // Window input listeners must be registered during paint. Capture the
        // modified wheel before the page list handles it as ordinary scrolling.
        let zoom_input = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox, window, _| {
                window.on_mouse_event(move |event: &ScrollWheelEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture
                        || !event.modifiers.control
                        || !hitbox.should_handle_scroll(window)
                    {
                        return;
                    }
                    let delta = f32::from(event.delta.pixel_delta(px(48.)).y);
                    if delta == 0. || !delta.is_finite() {
                        return;
                    }
                    let _ = viewer.update(cx, |this, cx| {
                        this.zoom_by((delta * 0.003).clamp(-0.25, 0.25).exp(), cx);
                    });
                    cx.stop_propagation();
                });
            },
        )
        .absolute()
        .inset_0()
        .size_full();
        let mut viewport = div()
            .id("horizontal-pages")
            .size_full()
            .bg(cx.theme().tiles)
            .overflow_x_scroll()
            .track_scroll(&self.document_scroll.horizontal)
            .child(pages);
        viewport.style().restrict_scroll_to_axis = Some(true);
        let scrollbar = DocumentScrollbarHandle {
            scroll: self.document_scroll.clone(),
            pages: self.page_list.clone(),
        };
        let content = div()
            .relative()
            .size_full()
            .child(viewport)
            .child(zoom_input)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .child(Scrollbar::new(&scrollbar).scrollbar_show(ScrollbarShow::Always)),
            );
        #[cfg(feature = "flag")]
        let content = content.children(self.render_linked_page_preview(content_width, window, cx));
        let top = self.page_list.logical_scroll_top();
        if !self.show_link_destinations()
            || self.hovered_page_link.as_ref().is_some_and(|hovered| {
                hovered.scroll_top != (top.item_ix, top.offset_in_item)
                    || hovered.horizontal_offset != self.document_scroll.horizontal.offset().x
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
        let has_selection = self
            .document_selection
            .is_some_and(|selection| selection.anchor != selection.head);
        self.selection_context_menu(content, has_selection)
            .into_any_element()
    }

    #[cfg(feature = "flag")]
    fn render_linked_page_preview(
        &mut self,
        content_width: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let index = self.linked_page_preview?;
        let size = self.pages.get(index)?;
        let aspect = size.width / size.height;
        let width_limit = (content_width * 0.45).clamp(120., 280.);
        let height_limit =
            (f32::from(self.page_list.viewport_bounds().size.height) * 0.45).clamp(72., 320.);
        let width = width_limit.min(height_limit * aspect);
        let height = height_limit.min(width_limit / aspect);
        let render_width = (width * window.scale_factor()).clamp(64., 4096.) as u32;
        let rendered = self.request_page(index, render_width, cx);
        let key = (self.generation, index, render_width);
        let body = div().w(px(width_limit)).flex().justify_center();
        let body = if let Some(page) = rendered {
            body.child(img(page.image).w(px(width)).h(px(height)).bg(white()))
        } else if self.render_errors.contains_key(&key) {
            body.child("Cannot render the linked page.")
        } else {
            body.child("Rendering preview…")
        };
        Some(
            div()
                .id("linked-page-preview")
                .block_mouse_except_scroll()
                .absolute()
                .left_3()
                .bottom_3()
                .p_2()
                .flex()
                .flex_col()
                .gap_2()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background)
                .shadow_md()
                .child(
                    div()
                        .flex()
                        .items_center()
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
                .child(body)
                .into_any_element(),
        )
    }

    fn page_item(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(size) = self.pages.get(index).cloned() else {
            return div().into_any_element();
        };
        let width = self.page_width as f32;
        let height = page_image_height(self.page_width, &size);
        let render_width = (width * window.scale_factor()).clamp(64., 4096.) as u32;
        let key = (self.generation, index, render_width);
        let rendered = self.request_page(index, render_width, cx).or_else(|| {
            if self.render_errors.contains_key(&key) {
                return None;
            }
            self.images
                .get_most_recent_matching(|(generation, page, _)| {
                    (*generation, *page) == (key.0, index)
                })
        });
        let mut page = div()
            .id(("page-image", index))
            .relative()
            .w(px(width))
            .h(height)
            .bg(cx.theme().background)
            .flex_none();
        if let Some(rendered) = &rendered {
            page = page
                .bg(white())
                .child(img(rendered.image.clone()).size_full());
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
        let scale = width / size.width;
        if let Some(text) = self.request_page_text(index, cx) {
            if let Some(selection) = self.document_selection {
                let range = selection.page_range(index, text.text.len());
                for rect in text.selection_rects(range) {
                    page = page.child(
                        div()
                            .absolute()
                            .left(px(rect.x * scale))
                            .top(px(rect.y * scale))
                            .w(px(rect.width * scale))
                            .h(px(rect.height * scale))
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
                            let offset = down_text.hit_test(
                                f32::from(event.position.x - bounds.origin.x) / scale,
                                f32::from(event.position.y - bounds.origin.y) / scale,
                            );
                            let _ = down_viewer.update(cx, |this, cx| {
                                this.focus.focus(window);
                                this.selecting_text = offset.is_some();
                                if let Some(offset) = offset {
                                    let position = TextPosition {
                                        page: index,
                                        offset,
                                    };
                                    let anchor = if event.modifiers.shift {
                                        this.document_selection.map_or(position, |s| s.anchor)
                                    } else {
                                        position
                                    };
                                    this.document_selection = Some(TextSelection {
                                        anchor,
                                        head: position,
                                    });
                                } else {
                                    this.document_selection = None;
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
                                    this.selecting_text = false;
                                }
                                if !this.selecting_text || !hitbox.is_hovered(window) {
                                    return;
                                }
                                if let Some(offset) = text.hit_test(
                                    f32::from(event.position.x - bounds.origin.x) / scale,
                                    f32::from(event.position.y - bounds.origin.y) / scale,
                                ) && let Some(selection) = &mut this.document_selection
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
                                let _ = viewer.update(cx, |this, _| this.selecting_text = false);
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
                page = page.child(
                    div()
                        .absolute()
                        .left(px(rect.x * scale))
                        .top(px(rect.y * scale))
                        .w(px(rect.width * scale))
                        .h(px(rect.height * scale))
                        .bg(cx.theme().warning.opacity(0.4)),
                );
            }
        }
        if let Some(rendered) = rendered {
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
                    .left(px(link.left * width))
                    .top(height * link.top)
                    .w(px((link.right - link.left) * width))
                    .h(height * (link.bottom - link.top));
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
                                let top = this.page_list.logical_scroll_top();
                                this.hovered_page_link = Some(HoveredPageLink {
                                    id,
                                    label: label.clone(),
                                    scroll_top: (top.item_ix, top.offset_in_item),
                                    horizontal_offset: this.document_scroll.horizontal.offset().x,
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
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .py(PAGE_PADDING)
            .gap(PAGE_GAP)
            .child(
                div()
                    .h(PAGE_LABEL_HEIGHT)
                    .child(format!("Page {}", index + 1)),
            )
            .when_some(self.text_errors.get(&index), |d, error| {
                d.child(
                    div().child(error.clone()).child(
                        Button::new(("retry-text", index))
                            .label("Retry text")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.text_errors.remove(&index);
                                cx.notify();
                            })),
                    ),
                )
            })
            .child(page)
            .into_any_element()
    }

    pub fn clear_document_selection(&mut self) {
        self.hovered_page_link = None;
        self.document_selection = None;
        self.selecting_text = false;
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
        let document = self.document.clone()?;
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
        let Some(selection) = self.document_selection else {
            return;
        };
        let (start, end) = selection.ordered();
        if start == end {
            return;
        }
        let Some(document) = self.document.clone() else {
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
                if this.generation != generation || this.document_selection != Some(selection) {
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

    fn request_page(
        &mut self,
        index: usize,
        width: u32,
        cx: &mut Context<Self>,
    ) -> Option<RenderedPage> {
        let key = (self.generation, index, width);
        if let Some(image) = self.images.get(&key) {
            return Some(image);
        }
        if self.pending.contains(&key)
            || self.pending.len() >= 2
            || self.render_errors.contains_key(&key)
        {
            return None;
        }
        let document = self.document.clone()?;
        self.pending.insert(key);
        let worker = cx.background_executor().spawn(async move {
            let pixels = document
                .lock()
                .map_err(|_| anyhow::anyhow!("Document worker failed"))?
                .render(index, width)?;
            let mut rgba = pixels.rgba;
            for pixel in rgba.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
            let buffer = image::RgbaImage::from_raw(pixels.width, pixels.height, rgba)
                .ok_or_else(|| anyhow::anyhow!("Engine returned invalid pixels"))?;
            let bytes = buffer.len()
                + pixels.links.len() * std::mem::size_of::<PageLink>()
                + pixels
                    .links
                    .iter()
                    .map(|link| match &link.target {
                        PageLinkTarget::Page(_) => 0,
                        PageLinkTarget::Uri(uri) => uri.capacity(),
                    })
                    .sum::<usize>();
            anyhow::Ok((
                RenderedPage {
                    image: Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])),
                    links: pixels.links.into(),
                },
                bytes,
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
                    Ok((image, bytes)) => {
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
