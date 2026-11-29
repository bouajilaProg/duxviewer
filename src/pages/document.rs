use crate::app::Viewer;
use gpui::{prelude::*, *};
use gpui_component::button::Button;
use std::sync::Arc;

impl Viewer {
    pub fn document_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(size) = self.pages.get(self.page).cloned() else {
            return div().p_8().child("No pages to display.").into_any_element();
        };
        let content_width = f32::from(window.viewport_size().width).max(160.);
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
            self.page_width = width;
            self.page_list.reset(self.pages.len());
            self.page_list.scroll_to(ListOffset {
                item_ix: self.page,
                offset_in_item: px(0.),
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
        div()
            .id("horizontal-pages")
            .size_full()
            .bg(rgb(0xf3f4f5))
            .overflow_x_scroll()
            .child(pages)
            .child(zoom_input)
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
        let image = self.request_page(index, render_width, cx);
        let mut page = div()
            .w(px(width))
            .h(px(height))
            .bg(rgb(0xffffff))
            .flex_none();
        if let Some(image) = image {
            page = page.child(img(image).size_full());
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
                        .bg(rgba(0xffd43b66)),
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
            .child(page)
            .into_any_element()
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
