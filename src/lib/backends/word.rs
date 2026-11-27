use crate::core::document::{PagePixels, PageSize};
use anyhow::{Context, Result, ensure};
use std::path::Path;

pub struct WordDocument {
    document: docboss_pages::Document,
    pub pages: Vec<PageSize>,
}
impl WordDocument {
    pub fn open(path: &Path) -> Result<Self> {
        let model = docboss_core::open(path)
            .context("Cannot open Word document; encrypted files require a decrypted copy")?;
        let document = docboss_pages::Document::new(model);
        let layout = document.layout();
        let pages: Vec<_> = layout
            .pages
            .iter()
            .map(|p| PageSize {
                width: p.width,
                height: p.height,
            })
            .collect();
        ensure!(!pages.is_empty(), "Word document has no renderable pages");
        if !layout.diagnostics.is_empty() {
            tracing::warn!(
                count = layout.diagnostics.len(),
                "Word layout contains approximations"
            );
        }
        Ok(Self { document, pages })
    }
    pub fn render(&self, index: usize, width: u32) -> Result<PagePixels> {
        let page = self
            .pages
            .get(index)
            .context("Page index is out of range")?;
        let scale = width.clamp(64, 4096) as f32 / page.width.max(1.0);
        let pixmap = docboss_render::render_page(&self.document.layout(), index, scale)?;
        if !pixmap.diagnostics.is_empty() {
            tracing::warn!(
                count = pixmap.diagnostics.len(),
                "Some Word page elements could not be rendered"
            );
        }
        Ok(PagePixels {
            width: pixmap.width,
            height: pixmap.height,
            rgba: pixmap.data,
        })
    }
    pub fn text(&self, index: usize) -> Result<String> {
        let page = self
            .document
            .page(index)
            .context("Page index is out of range")?;
        let output = page.to(&docboss_pages::Format::Text(Default::default()))?;
        Ok(output.as_text().unwrap_or_default().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires DUXVIEWER_WORD_FIXTURE path to a DOC or DOCX fixture"]
    fn renders_word_fixture() {
        let path = std::env::var_os("DUXVIEWER_WORD_FIXTURE").unwrap();
        let source = WordDocument::open(Path::new(&path)).unwrap();
        let pixels = source.render(0, 600).unwrap();
        assert!(pixels.width > 0 && pixels.height > 0);
        assert_eq!(
            pixels.rgba.len(),
            pixels.width as usize * pixels.height as usize * 4
        );
        assert!(source.render(source.pages.len(), 600).is_err());
        source.text(0).unwrap();
    }
}
