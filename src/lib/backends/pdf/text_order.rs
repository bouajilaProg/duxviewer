use crate::core::document::{SearchRect, text::PageText};
use anyhow::Result;
use pdfium_render::prelude::PdfPage;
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

pub(super) fn selection_text(page: &PdfPage<'_>) -> Result<PageText> {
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
}
#[cfg(test)]
mod tests {
    use super::{PdfGlyph, PdfTextRun, append_pdf_line, page_text_in_selection_order};
    use crate::core::document::{SearchRect, text::PageText};
    #[test]
    fn unpositioned_runs_keep_their_input_order() {
        let run = |value| PdfTextRun {
            glyphs: vec![PdfGlyph {
                value,
                bounds: None,
            }],
            baseline: None,
        };
        let text = page_text_in_selection_order(vec![run('B'), run('A')]);
        assert_eq!(text.text, "B\nA");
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
}
