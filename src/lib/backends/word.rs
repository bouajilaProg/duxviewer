use crate::core::document::{PagePixels, PageSize};
use crate::core::document::{SearchRect, text::PageText};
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
        let scale = page.render_width(width)? as f32 / page.width;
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
            links: Vec::new(),
        })
    }
    pub fn text(&self, index: usize) -> Result<String> {
        Ok(self.selection_text(index)?.text)
    }
    pub fn selection_text(&self, index: usize) -> Result<PageText> {
        let layout = self.document.layout();
        let page = layout
            .pages
            .get(index)
            .context("Page index is out of range")?;
        // Model blocks belong to the page where they start. Read the actual
        // laid-out runs so paragraphs continued on another page remain searchable.
        let mut text = PageText::default();
        let mut previous: Option<(f32, f32, f32)> = None;
        for item in &page.items {
            if let docboss_layout::Item::Glyphs(run) = item {
                let font = layout.fonts.font(run.font);
                let (left, right) = run.glyphs.iter().fold(
                    (f32::INFINITY, f32::NEG_INFINITY),
                    |(left, right), glyph| {
                        let advance = font.as_ref().map_or(run.size * 0.5, |font| {
                            f32::from(font.advance(glyph.id)) * run.size
                                / f32::from(font.units_per_em().max(1))
                        });
                        (left.min(glyph.x), right.max(glyph.x + advance))
                    },
                );
                if let Some((baseline, previous_left, previous_right)) = previous {
                    if (baseline - run.baseline).abs() > 0.5 {
                        text.push("\n", None);
                    } else if (left - previous_right).max(previous_left - right) > run.size * 0.1
                        && !text.text.ends_with(char::is_whitespace)
                    {
                        text.push(" ", None);
                    }
                }
                // The engine can merge words into one run while dropping their
                // space characters. Recover visible gaps for one-to-one glyph
                // runs; keep the engine's text for ligatures/complex clusters.
                let characters: Vec<_> = run.text.chars().collect();
                if characters.len() == run.glyphs.len() {
                    let mut previous_glyph: Option<(f32, f32)> = None;
                    for (character, glyph) in characters.into_iter().zip(&run.glyphs) {
                        let advance = font.as_ref().map_or(run.size * 0.5, |font| {
                            f32::from(font.advance(glyph.id)) * run.size
                                / f32::from(font.units_per_em().max(1))
                        });
                        if let Some((previous_x, previous_end)) = previous_glyph {
                            let gap = (glyph.x - previous_end).max(previous_x - glyph.x - advance);
                            if gap > run.size * 0.15
                                && !character.is_whitespace()
                                && !text.text.ends_with(char::is_whitespace)
                            {
                                text.push(" ", None);
                            }
                        }
                        text.push(
                            &character.to_string(),
                            Some(SearchRect {
                                x: glyph.x,
                                y: run.baseline + glyph.y - run.size,
                                width: advance.max(run.size * 0.1),
                                height: run.size * 1.2,
                            }),
                        );
                        previous_glyph = Some((glyph.x, glyph.x + advance));
                    }
                } else {
                    // The layout API has no cluster map. Keep complex runs
                    // intact rather than assigning characters to wrong glyphs.
                    text.push(
                        &run.text,
                        Some(SearchRect {
                            x: left,
                            y: run.baseline - run.size,
                            width: right - left,
                            height: run.size * 1.2,
                        }),
                    );
                }
                previous = Some((run.baseline, left, right));
            }
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_geometry_tracks_text_and_page_breaks() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample.docx");
        let document = WordDocument::open(&path).unwrap();
        for page in 0..document.pages.len() {
            let text = document.selection_text(page).unwrap();
            assert_eq!(text.text, document.text(page).unwrap());
            assert!(!text.spans.is_empty());
            for span in &text.spans {
                assert!(text.text.get(span.range.clone()).is_some());
                assert!(span.bounds.x.is_finite() && span.bounds.y.is_finite());
                assert!(span.bounds.width > 0. && span.bounds.height > 0.);
            }
        }
        assert!(document.selection_text(0).unwrap().text.contains("مرحبا"));
        assert!(
            document
                .selection_text(1)
                .unwrap()
                .text
                .contains("Second page duck")
        );
        assert!(document.selection_text(usize::MAX).is_err());
    }
    #[test]
    fn text_follows_the_rendered_page_after_a_break() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample.docx");
        let doc = WordDocument::open(&path).unwrap();
        assert!(!doc.text(0).unwrap().contains("Second page duck"));
        assert!(doc.text(1).unwrap().contains("Second page duck"));
    }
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
