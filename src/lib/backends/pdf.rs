use crate::core::document::text::PageText;
use crate::core::document::{PageLink, PageLinkTarget, PagePixels, PageSize, SearchRect};
use anyhow::{Context, Result, anyhow, ensure};
use pdfium_render::prelude::*;
use std::{
    path::{Path, PathBuf},
    sync::{OnceLock, mpsc},
};
use unicode_bidi::{BidiClass, Level, ParagraphBidiInfo, bidi_class};

struct PdfGlyph {
    value: char,
    bounds: Option<SearchRect>,
}

impl PdfGlyph {
    fn center_x(&self) -> Option<f32> {
        self.bounds.as_ref().map(|rect| rect.x + rect.width / 2.)
    }
}

#[derive(Default)]
struct PdfTextRun {
    glyphs: Vec<PdfGlyph>,
    baseline: Option<f32>,
}

impl PdfTextRun {
    fn left(&self) -> f32 {
        self.glyphs
            .iter()
            .filter_map(|glyph| glyph.bounds.as_ref().map(|rect| rect.x))
            .fold(f32::INFINITY, f32::min)
    }
}

fn page_text_in_selection_order(mut runs: Vec<PdfTextRun>) -> PageText {
    // PDF content streams can paint text long after its visual neighbors.
    // Sort by baseline before assigning the byte offsets used for selection.
    let baseline = |run: &PdfTextRun| run.baseline.unwrap_or(f32::INFINITY);
    runs.sort_by(|a, b| baseline(a).total_cmp(&baseline(b)));
    let mut page = PageText::default();
    let mut remaining = runs.as_mut_slice();
    while let Some(first) = remaining.first() {
        let top = baseline(first);
        let row_len = remaining.partition_point(|run| baseline(run) <= top + 1.5);
        let (row, rest) = remaining.split_at_mut(row_len);
        // Leave runs without geometry in their original order.
        if top.is_finite() {
            row.sort_by(|a, b| a.left().total_cmp(&b.left()));
        }
        if !page.text.is_empty() {
            page.push("\n", None);
        }
        for (index, run) in row.iter().enumerate() {
            if index > 0 {
                page.push(if top.is_finite() { " " } else { "\n" }, None);
            }
            append_pdf_line(&mut page, &run.glyphs);
        }
        remaining = rest;
    }
    page
}

fn append_pdf_line(page: &mut PageText, line: &[PdfGlyph]) {
    let right_to_left = |c| matches!(bidi_class(c), BidiClass::R | BidiClass::AL);
    if !line.iter().any(|glyph| right_to_left(glyph.value)) {
        for glyph in line {
            page.push(glyph.value.encode_utf8(&mut [0; 4]), glyph.bounds.clone());
        }
        return;
    }

    let base = line.iter().find_map(|glyph| match bidi_class(glyph.value) {
        BidiClass::R | BidiClass::AL => Some(Level::rtl()),
        BidiClass::L => Some(Level::ltr()),
        _ => None,
    });
    // PDFium can return visual order within Arabic words and content-stream
    // order between words. Use geometry to recover a consistent visual line
    // before mapping it back to Unicode reading order.
    let slots: Vec<_> = line
        .chunk_by(|a, b| a.value.is_whitespace() == b.value.is_whitespace())
        .collect();
    let mut words: Vec<_> = slots
        .iter()
        .copied()
        .filter(|slot| !slot[0].value.is_whitespace())
        .map(|slot| {
            let mut clusters: Vec<Vec<&PdfGlyph>> = Vec::new();
            for glyph in slot {
                if bidi_class(glyph.value) == BidiClass::NSM
                    && let Some(cluster) = clusters.last_mut()
                {
                    cluster.push(glyph);
                } else {
                    clusters.push(vec![glyph]);
                }
            }
            clusters.sort_by(|a, b| {
                a[0].center_x()
                    .unwrap_or(f32::INFINITY)
                    .total_cmp(&b[0].center_x().unwrap_or(f32::INFINITY))
            });
            clusters
        })
        .collect();
    words.sort_by(|a, b| {
        a[0][0]
            .center_x()
            .unwrap_or(f32::INFINITY)
            .total_cmp(&b[0][0].center_x().unwrap_or(f32::INFINITY))
    });
    let mut words = words.into_iter();
    let mut visual: Vec<Vec<&PdfGlyph>> = Vec::new();
    for slot in slots {
        if slot[0].value.is_whitespace() {
            visual.extend(slot.iter().map(|glyph| vec![glyph]));
        } else if let Some(word) = words.next() {
            visual.extend(word);
        }
    }
    let text: String = visual.iter().map(|cluster| cluster[0].value).collect();
    let bidi = ParagraphBidiInfo::new(&text, base);
    let levels = bidi.reordered_levels_per_char(0..text.len());
    for index in ParagraphBidiInfo::reorder_visual(&levels) {
        for glyph in &visual[index] {
            page.push_directional(
                glyph.value.encode_utf8(&mut [0; 4]),
                glyph.bounds.clone(),
                levels[index].is_rtl(),
            );
        }
    }
}

enum Request {
    Render(usize, u32, mpsc::Sender<Result<PagePixels>>),
    Text(usize, mpsc::Sender<Result<String>>),
    SelectionText(usize, mpsc::Sender<Result<PageText>>),
    Search(usize, String, mpsc::Sender<Result<Vec<SearchRect>>>),
}

fn page_links(
    page: &PdfPage<'_>,
    page_count: usize,
    config: &PdfRenderConfig,
    width: u32,
    height: u32,
) -> Vec<PageLink> {
    page.annotations()
        .iter()
        .filter_map(|annotation| {
            let annotation = annotation.as_link_annotation()?;
            if annotation.is_hidden()
                || annotation.is_printable_but_not_viewable()
                || annotation.is_read_only()
            {
                return None;
            }
            let link = annotation.link().ok()?;
            let action = link.action();
            let target = if let Some(uri) = action.as_ref().and_then(PdfAction::as_uri_action) {
                let uri = uri.uri().ok()?;
                let uri: String = uri
                    .trim()
                    .chars()
                    .take(1024)
                    .map(|character| {
                        if character.is_control()
                            || matches!(character, '\u{061c}' | '\u{200e}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
                        {
                            '�'
                        } else {
                            character
                        }
                    })
                    .collect();
                if uri.is_empty() {
                    return None;
                }
                PageLinkTarget::Uri(uri)
            } else {
                let destination = match &action {
                    Some(action) => action.as_local_destination_action()?.destination().ok()?,
                    None => link.destination()?,
                };
                let target = usize::try_from(destination.page_index().ok()?).ok()?;
                if target >= page_count {
                    return None;
                }
                PageLinkTarget::Page(target)
            };
            let rect = link.rect().ok()?;
            if ![rect.left(), rect.right(), rect.top(), rect.bottom()]
                .iter()
                .all(|point| point.value.is_finite())
            {
                return None;
            }
            let (x1, y1) = page
                .points_to_pixels(rect.left(), rect.top(), config)
                .ok()?;
            let (x2, y2) = page
                .points_to_pixels(rect.right(), rect.bottom(), config)
                .ok()?;
            let fraction =
                |position: i32, extent: u32| (position as f32 / extent as f32).clamp(0., 1.);
            let left = fraction(x1.min(x2), width);
            let right = fraction(x1.max(x2), width);
            let top = fraction(y1.min(y2), height);
            let bottom = fraction(y1.max(y2), height);
            (right > left && bottom > top).then_some(PageLink {
                target,
                left,
                top,
                right,
                bottom,
            })
        })
        .collect()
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
                    let page_count = pages.len();
                    let _ = ready.send(Ok(pages));
                    while let Ok(request) = receiver.recv() {
                        match request {
                            Request::Render(index, width, reply) => {
                                let result = (|| {
                                    let page = doc.pages().get(i32::try_from(index)?)?;
                                    let config = PdfRenderConfig::new()
                                        .set_target_width(width.clamp(64, 4096) as i32);
                                    let bitmap = page.render_with_config(&config)?;
                                    let width = bitmap.width() as u32;
                                    let height = bitmap.height() as u32;
                                    Ok(PagePixels {
                                        width,
                                        height,
                                        rgba: bitmap.as_rgba_bytes(),
                                        links: page_links(
                                            &page, page_count, &config, width, height,
                                        ),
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
                                    let page_height = page.height().value;
                                    let mut runs = Vec::new();
                                    let mut run = PdfTextRun::default();
                                    for character in text.chars().iter() {
                                        let Some(value) = character.unicode_char() else {
                                            continue;
                                        };
                                        if matches!(value, '\r' | '\n') {
                                            if !run.glyphs.is_empty() {
                                                runs.push(std::mem::take(&mut run));
                                            }
                                            continue;
                                        }
                                        let bounds = character
                                            .loose_bounds()
                                            .or_else(|_| character.tight_bounds())
                                            .ok()
                                            .map(|bounds| SearchRect {
                                                x: bounds.left().value,
                                                y: page_height - bounds.top().value,
                                                width: bounds.width().value,
                                                height: bounds.height().value,
                                            });
                                        if run.baseline.is_none() && !value.is_whitespace() {
                                            run.baseline = character
                                                .origin_y()
                                                .ok()
                                                .map(|origin| page_height - origin.value)
                                                .filter(|y| y.is_finite());
                                        }
                                        run.glyphs.push(PdfGlyph { value, bounds });
                                    }
                                    if !run.glyphs.is_empty() {
                                        runs.push(run);
                                    }
                                    Ok(page_text_in_selection_order(runs))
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
    fn renders_resolvable_page_and_uri_links() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/linked-pages.pdf");
        let document = PdfDocument::open(&fixture).unwrap();
        for width in [300, 900] {
            let page = document.render(0, width).unwrap();
            assert_eq!(page.links.len(), 3);
            for link in &page.links[..2] {
                assert!(matches!(link.target, PageLinkTarget::Page(1)));
                assert!((link.left - 69. / 595.).abs() < 0.004);
            }
            assert!((page.links[0].top - (842. - 550.) / 842.).abs() < 0.004);
            assert!((page.links[1].top - (842. - 500.) / 842.).abs() < 0.004);
            assert!(
                matches!(&page.links[2].target, PageLinkTarget::Uri(uri) if uri == "https://example.org/")
            );
        }
        assert!(document.render(1, 240).unwrap().links.is_empty());
    }

    #[test]
    fn selection_follows_visible_lines_when_pdf_draw_order_differs() {
        let run = |text: &str, x: f32, y: f32| PdfTextRun {
            baseline: Some(y + 10.),
            glyphs: text
                .chars()
                .enumerate()
                .map(|(index, value)| PdfGlyph {
                    value,
                    bounds: Some(SearchRect {
                        x: x + index as f32 * 8.,
                        y,
                        width: 8.,
                        height: 10.,
                    }),
                })
                .collect(),
        };
        let page = page_text_in_selection_order(vec![
            run("TekUp", 10., 10.),
            run("Cours", 10., 38.),
            run("Autre poste", 10., 52.),
            run("Enseignant", 10., 24.),
            run("2022", 120., 10.5),
        ]);
        assert_eq!(page.text, "TekUp 2022\nEnseignant\nCours\nAutre poste");
        let start = page.hit_test(10., 29.).unwrap();
        let end = page.hit_test(49., 43.).unwrap();
        assert_eq!(&page.text[start..end], "Enseignant\nCours");
        assert_eq!(page.selection_rects(start..end).len(), 2);
    }

    #[test]
    fn arabic_pdf_drag_keeps_reading_order_and_reverses_glyph_edges() {
        let mut glyphs = Vec::new();
        for (word, x) in [("ابحرم", 100.), ("ملاعلاب", 20.)] {
            if !glyphs.is_empty() {
                glyphs.push(PdfGlyph {
                    value: ' ',
                    bounds: None,
                });
            }
            glyphs.extend(word.chars().enumerate().map(|(index, value)| PdfGlyph {
                value,
                bounds: Some(SearchRect {
                    x: x + index as f32 * 10.,
                    y: 10.,
                    width: 10.,
                    height: 12.,
                }),
            }));
        }
        let mut page = PageText::default();
        append_pdf_line(&mut page, &glyphs);
        assert_eq!(page.text, "مرحبا بالعالم");
        let start = page.hit_test(152., 16.).unwrap();
        let end = page.hit_test(101., 16.).unwrap();
        assert_eq!(&page.text[start..end], "مرحبا");
        assert_eq!(page.selection_rects(start..end).len(), 1);
        let start = page.hit_test(139., 16.).unwrap();
        let end = page.hit_test(121., 16.).unwrap();
        assert_eq!(&page.text[start..end], "رح");
    }

    #[test]
    fn arabic_pdf_line_preserves_latin_and_numbers_in_mixed_text() {
        let mut glyphs = Vec::new();
        for (word, x) in [("لبق", 160.), ("123", 112.), ("PDF", 62.), ("دعب", 24.)] {
            if !glyphs.is_empty() {
                glyphs.push(PdfGlyph {
                    value: ' ',
                    bounds: None,
                });
            }
            glyphs.extend(word.chars().enumerate().map(|(index, value)| PdfGlyph {
                value,
                bounds: Some(SearchRect {
                    x: x + index as f32 * 10.,
                    y: 10.,
                    width: 10.,
                    height: 12.,
                }),
            }));
        }
        let mut page = PageText::default();
        append_pdf_line(&mut page, &glyphs);
        assert_eq!(page.text, "قبل PDF 123 بعد");
        let start = page.hit_test(63., 16.).unwrap();
        let end = page.hit_test(91., 16.).unwrap();
        assert_eq!(&page.text[start..end], "PDF");
    }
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
