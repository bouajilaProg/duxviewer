use super::layout::Margins;
use crate::{
    app::Viewer,
    core::document::{PageLink, PageLinkTarget},
};
use gpui::{Context, RenderImage};
use std::sync::Arc;

pub(crate) type PageRenderKey = (u64, usize, u32, bool);

#[derive(Clone)]
pub(crate) struct RenderedPage {
    pub(crate) image: Arc<RenderImage>,
    pub(super) links: Arc<[PageLink]>,
}

impl Viewer {
    pub(super) fn request_page(
        &mut self,
        key: PageRenderKey,
        cx: &mut Context<Self>,
    ) -> Option<RenderedPage> {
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
