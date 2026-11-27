use gpui::{prelude::*, *};
use gpui_component::button::Button;
use std::sync::Arc;
use crate::app::Viewer;

impl Viewer {
    pub fn document_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let index = self.page;
        let Some(size) = self.pages.get(index).cloned() else { return div().p_8().child("No pages to display.").into_any_element(); };
        let available_width = (f32::from(window.viewport_size().width) - 64.).max(160.);
        let available_height = (f32::from(window.viewport_size().height) - 230.).max(160.);
        let display_width = match self.fit { 1 => available_width, 2 => available_width.min(available_height * size.width / size.height), _ => 720. * self.zoom };
        self.zoom = display_width / 720.;
        let width = (display_width * window.scale_factor()).clamp(64., 4096.) as u32;
        self.request_page(index, width, cx);
        let mut body = div().id("document-page").size_full().overflow_scroll().p_6().flex().justify_center();
        if let Some(error) = &self.render_error {
            body = body.child(div().flex().flex_col().gap_3().child(error.clone()).child(Button::new("retry-render").label("Retry page").on_click(cx.listener(|this, _, _, cx| { this.image_key = None; this.render_error = None; cx.notify(); }))));
        } else if let Some(image) = &self.page_image {
            body = body.child(img(image.clone()).w(px(display_width)).h(px(display_width * size.height / size.width)).flex_none().bg(rgb(0xffffff)));
        } else { body = body.child("Rendering page…"); }
        body.into_any_element()
    }

    pub fn request_page(&mut self, index: usize, width: u32, cx: &mut Context<Self>) {
        let key = (self.generation, index, width);
        if self.image_key == Some(key) { return; }
        self.image_key = Some(key); self.page_image = None; self.render_error = None;
        let Some(document) = self.document.clone() else { return; };
        let worker = cx.background_executor().spawn(async move {
            let pixels = document.lock().map_err(|_| anyhow::anyhow!("Document worker failed"))?.render(index, width)?;
            let mut rgba = pixels.rgba;
            for pixel in rgba.chunks_exact_mut(4) { pixel.swap(0, 2); }
            let buffer = image::RgbaImage::from_raw(pixels.width, pixels.height, rgba).ok_or_else(|| anyhow::anyhow!("Engine returned invalid pixels"))?;
            anyhow::Ok(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
        });
        cx.spawn(async move |this, cx| {
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                if this.image_key != Some(key) { return; }
                match result { Ok(image) => this.page_image = Some(image), Err(error) => { this.render_error = Some(format!("Cannot render this page: {error:#}")); tracing::warn!(%error, "Page render failed"); } }
                cx.notify();
            });
        }).detach();
    }
}
