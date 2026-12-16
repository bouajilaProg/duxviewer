use crate::app::Viewer;
use crate::core::document::text::{PageText, TextPosition, TextSelection};
use gpui::{prelude::*, *};
use gpui_component::{ActiveTheme, button::Button};
use std::sync::Arc;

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
        let width = display_width as u32;
        if self.page_width != width {
            let position = self.page_list.logical_scroll_top();
            let offset = if self.page_width > 0 && position.item_ix == self.page {
                position.offset_in_item * (width as f32 / self.page_width as f32)
            } else {
                px(0.)
            };
            self.page_width = width;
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
        let content = div()
            .id("horizontal-pages")
            .size_full()
            .bg(cx.theme().tiles)
            .overflow_x_scroll()
            .child(pages)
            .child(zoom_input);
        let has_selection = self
            .document_selection
            .is_some_and(|selection| selection.anchor != selection.head);
        self.selection_context_menu(content, has_selection)
            .into_any_element()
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
        let height = width * size.height / size.width;
        let render_width = (width * window.scale_factor()).clamp(64., 4096.) as u32;
        let key = (self.generation, index, render_width);
        let image = self.request_page(index, render_width, cx).or_else(|| {
            if self.render_errors.contains_key(&key) {
                return None;
            }
            self.images
                .get_most_recent_matching(|(generation, page, _)| {
                    (*generation, *page) == (key.0, index)
                })
        });
        let mut page = div()
            .w(px(width))
            .h(px(height))
            .bg(cx.theme().background)
            .flex_none();
        if let Some(image) = image {
            page = page.bg(white()).child(img(image).size_full());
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
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .py_3()
            .gap_2()
            .child(div().child(format!("Page {}", index + 1)))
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

    pub fn request_page(
        &mut self,
        index: usize,
        width: u32,
        cx: &mut Context<Self>,
    ) -> Option<Arc<RenderImage>> {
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
            let bytes = buffer.len();
            anyhow::Ok((
                Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])),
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
                            cx.drop_image(evicted, None);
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
