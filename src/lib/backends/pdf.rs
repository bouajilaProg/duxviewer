use crate::core::document::text::PageText;
use crate::core::document::{PagePixels, PageSize, SearchRect};
use anyhow::{Context, Result, anyhow, ensure};
use pdfium_render::prelude::*;
use std::{
    path::{Path, PathBuf},
    sync::{OnceLock, mpsc},
};

enum Request {
    Render(usize, u32, mpsc::Sender<Result<PagePixels>>),
    Text(usize, mpsc::Sender<Result<String>>),
    SelectionText(usize, mpsc::Sender<Result<PageText>>),
    Search(usize, String, mpsc::Sender<Result<Vec<SearchRect>>>),
}
pub struct PdfDocument {
    requests: mpsc::Sender<Request>,
    pub pages: Vec<PageSize>,
}

pub fn engine() -> Result<&'static Pdfium> {
    static ENGINE: OnceLock<std::result::Result<Pdfium, String>> = OnceLock::new();
    ENGINE
        .get_or_init(|| {
            (|| {
                Ok(Pdfium::new(
                    Pdfium::bind_to_library(library_path()?)
                        .context("Cannot load bundled PDFium")?,
                ))
            })()
            .map_err(|error: anyhow::Error| format!("{error:#}"))
        })
        .as_ref()
        .map_err(|error| anyhow!(error.clone()))
}

pub fn library_path() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("DUXVIEWER_PDFIUM") {
        return Ok(path.into());
    }
    let executable = std::env::current_exe()?;
    let candidate = executable
        .parent()
        .context("Executable directory unavailable")?
        .join("lib")
        .join(Pdfium::pdfium_platform_library_name());
    if candidate.is_file() {
        return Ok(candidate);
    }
    #[cfg(debug_assertions)]
    {
        let candidate = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("vendor/pdfium/lib")
            .join(Pdfium::pdfium_platform_library_name());
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(anyhow!(
        "Bundled PDFium is missing. Use the complete release package or run scripts/bundle-pdfium.sh for development."
    ))
}

impl PdfDocument {
    pub fn open(path: &Path) -> Result<Self> {
        let pdfium = engine()?;
        let bytes = std::fs::read(path).context("Cannot read PDF")?;
        let (requests, receiver) = mpsc::channel();
        let (ready, result) = mpsc::channel();
        std::thread::Builder::new()
            .name("pdfium".into())
            .spawn(move || {
                let run = || -> Result<()> {
                    let doc = pdfium
                        .load_pdf_from_byte_vec(bytes, None)
                        .context("Cannot open PDF; it may be corrupt or password protected")?;
                    let pages: Vec<_> = doc
                        .pages()
                        .iter()
                        .map(|p| PageSize {
                            width: p.width().value,
                            height: p.height().value,
                        })
                        .collect();
                    ensure!(!pages.is_empty(), "PDF contains no pages");
                    let _ = ready.send(Ok(pages));
                    while let Ok(request) = receiver.recv() {
                        match request {
                            Request::Render(index, width, reply) => {
                                let result = (|| {
                                    let page = doc.pages().get(i32::try_from(index)?)?;
                                    let bitmap = page.render_with_config(
                                        &PdfRenderConfig::new()
                                            .set_target_width(width.clamp(64, 4096) as i32),
                                    )?;
                                    Ok(PagePixels {
                                        width: bitmap.width() as u32,
                                        height: bitmap.height() as u32,
                                        rgba: bitmap.as_rgba_bytes(),
                                    })
                                })();
                                let _ = reply.send(result);
                            }
                            Request::Text(index, reply) => {
                                let _ = reply.send((|| {
                                    Ok(doc.pages().get(i32::try_from(index)?)?.text()?.all())
                                })());
                            }
                            Request::SelectionText(index, reply) => {
                                let _ = reply.send((|| {
                                    let page = doc.pages().get(i32::try_from(index)?)?;
                                    let text = page.text()?;
                                    let mut result = PageText::default();
                                    for character in text.chars().iter() {
                                        let Some(value) = character.unicode_char() else {
                                            continue;
                                        };
                                        let bounds = character
                                            .loose_bounds()
                                            .or_else(|_| character.tight_bounds())
                                            .ok()
                                            .map(|bounds| SearchRect {
                                                x: bounds.left().value,
                                                y: page.height().value - bounds.top().value,
                                                width: bounds.width().value,
                                                height: bounds.height().value,
                                            });
                                        result.push(&value.to_string(), bounds);
                                    }
                                    Ok(result)
                                })());
                            }
                            Request::Search(index, query, reply) => {
                                let _ = reply.send((|| {
                                    let page = doc.pages().get(i32::try_from(index)?)?;
                                    let text = page.text()?;
                                    let search = text.search(&query, &PdfSearchOptions::new())?;
                                    let mut rectangles = Vec::new();
                                    for result in
                                        search.iter(PdfSearchDirection::SearchForward).take(1000)
                                    {
                                        for segment in result.iter() {
                                            let bounds = segment.bounds();
                                            rectangles.push(SearchRect {
                                                x: bounds.left().value,
                                                y: page.height().value - bounds.top().value,
                                                width: bounds.width().value,
                                                height: bounds.height().value,
                                            });
                                        }
                                    }
                                    Ok(rectangles)
                                })());
                            }
                        }
                    }
                    Ok(())
                };
                if let Err(error) = run() {
                    let _ = ready.send(Err(error));
                }
            })?;
        let pages = result
            .recv()
            .context("PDF worker stopped before opening the file")??;
        Ok(Self { requests, pages })
    }
    pub fn render(&self, index: usize, width: u32) -> Result<PagePixels> {
        let width = self
            .pages
            .get(index)
            .context("Page index is out of range")?
            .render_width(width)?;
        let (reply, result) = mpsc::channel();
        self.requests.send(Request::Render(index, width, reply))?;
        result.recv().context("PDF render worker stopped")?
    }
    pub fn text(&self, index: usize) -> Result<String> {
        let (reply, result) = mpsc::channel();
        self.requests.send(Request::Text(index, reply))?;
        result.recv().context("PDF text worker stopped")?
    }
    pub fn search_rects(&self, index: usize, query: &str) -> Result<Vec<SearchRect>> {
        let (reply, result) = mpsc::channel();
        self.requests
            .send(Request::Search(index, query.into(), reply))?;
        result.recv().context("PDF search worker stopped")?
    }
    pub fn selection_text(&self, index: usize) -> Result<PageText> {
        let (reply, result) = mpsc::channel();
        self.requests.send(Request::SelectionText(index, reply))?;
        result.recv().context("PDF text worker stopped")?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires bundled PDFium"]
    fn selection_text_matches_visible_characters_and_page_coordinates() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample.pdf");
        let document = PdfDocument::open(&path).unwrap();
        let text = document.selection_text(0).unwrap();
        assert!(text.text.contains("DuxViewer duck fixture"));
        assert!(!text.spans.is_empty());
        for span in &text.spans {
            assert!(text.text.get(span.range.clone()).is_some());
            assert!(span.bounds.x >= 0. && span.bounds.y >= 0.);
            assert!(span.bounds.x + span.bounds.width <= document.pages[0].width);
            assert!(span.bounds.y + span.bounds.height <= document.pages[0].height);
        }
        let first = &text.spans[0];
        assert_eq!(
            text.hit_test(first.bounds.x, first.bounds.y + first.bounds.height / 2.),
            Some(first.range.start)
        );
        assert!(document.selection_text(usize::MAX).is_err());
    }
    #[test]
    #[ignore = "requires bundled PDFium"]
    fn finds_visible_search_rectangles() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample.pdf");
        let document = PdfDocument::open(&path).unwrap();
        let matches = document.search_rects(0, "DUCK").unwrap();
        assert!(!matches.is_empty());
        let page = &document.pages[0];
        for rect in matches {
            assert!(rect.width > 0. && rect.height > 0.);
            assert!(rect.x >= 0. && rect.y >= 0.);
            assert!(rect.x + rect.width <= page.width);
            assert!(rect.y + rect.height <= page.height);
        }
        assert!(
            document
                .search_rects(0, "not-present-918273")
                .unwrap()
                .is_empty()
        );
        assert!(document.search_rects(usize::MAX, "duck").is_err());
    }
    #[test]
    #[ignore = "requires bundled PDFium"]
    fn renders_pdf_and_rejects_invalid_page() {
        let pdfium = engine().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("page.pdf");
        let mut doc = pdfium.create_new_pdf().unwrap();
        doc.pages_mut()
            .create_page_at_end(PdfPagePaperSize::a4())
            .unwrap();
        doc.save_to_file(&path).unwrap();
        let source = PdfDocument::open(&path).unwrap();
        let page = source.render(0, 600).unwrap();
        assert_eq!(page.width, 600);
        assert!(source.render(1, 600).is_err());
        assert_eq!(source.text(0).unwrap(), "");
    }
}
