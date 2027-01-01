use crate::app::Viewer;
use crate::core::document::PageLinkTarget;
use crate::core::document::text::{TextPosition, TextSelection};
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme,
    button::Button,
    scroll::{Scrollbar, ScrollbarShow},
};

mod layout;
mod render;
mod scroll;
mod selection;

use layout::{DocumentLayout, LayoutSettings};
pub(crate) use render::{PageRenderKey, RenderedPage};
pub(crate) use scroll::DocumentScroll;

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

impl Viewer {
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
}
