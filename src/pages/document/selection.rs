use crate::{app::Viewer, core::document::text::PageText};
use gpui::{ClipboardItem, Context};
use std::sync::Arc;

impl Viewer {
    pub(super) fn request_page_text(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) -> Option<Arc<PageText>> {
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
}
