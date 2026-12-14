use super::SearchRect;
use std::ops::Range;

#[derive(Clone, Debug)]
pub struct TextSpan {
    pub range: Range<usize>,
    pub bounds: SearchRect,
    right_to_left: bool,
}

/// UTF-8 byte offsets always refer to this exact extracted text.
#[derive(Clone, Debug, Default)]
pub struct PageText {
    pub text: String,
    pub spans: Vec<TextSpan>,
}

impl PageText {
    pub fn push(&mut self, text: &str, bounds: Option<SearchRect>) {
        self.push_directional(text, bounds, false);
    }

    pub fn push_directional(
        &mut self,
        text: &str,
        bounds: Option<SearchRect>,
        right_to_left: bool,
    ) {
        let start = self.text.len();
        self.text.push_str(text);
        if let Some(bounds) = bounds.filter(|b| {
            b.x.is_finite()
                && b.y.is_finite()
                && b.width.is_finite()
                && b.height.is_finite()
                && b.width > 0.
                && b.height > 0.
        }) {
            self.spans.push(TextSpan {
                range: start..self.text.len(),
                bounds,
                right_to_left,
            });
        }
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<usize> {
        let span = self.spans.iter().min_by(|a, b| {
            let distance = |s: &TextSpan| {
                let r = &s.bounds;
                let dx = (r.x - x).max(0.).max(x - r.x - r.width);
                let dy = (r.y - y).max(0.).max(y - r.y - r.height);
                dx * dx + dy * dy
            };
            distance(a).total_cmp(&distance(b))
        })?;
        let left_half = x < span.bounds.x + span.bounds.width / 2.;
        Some(if left_half != span.right_to_left {
            span.range.start
        } else {
            span.range.end
        })
    }

    pub fn bytes(&self) -> usize {
        self.text.len() + self.spans.len() * std::mem::size_of::<TextSpan>()
    }

    pub fn selection_rects(&self, range: Range<usize>) -> Vec<SearchRect> {
        let mut rectangles: Vec<SearchRect> = Vec::new();
        if range.is_empty() {
            return rectangles;
        }
        for span in &self.spans {
            if span.range.start >= range.end || span.range.end <= range.start {
                continue;
            }
            let rect = &span.bounds;
            if let Some(last) = rectangles.last_mut()
                && (last.y - rect.y).abs() < 0.5
                && (last.height - rect.height).abs() < 0.5
                && rect.x <= last.x + last.width + 1.
                && rect.x + rect.width >= last.x - 1.
            {
                let right = (last.x + last.width).max(rect.x + rect.width);
                last.x = last.x.min(rect.x);
                last.width = right - last.x;
            } else {
                rectangles.push(rect.clone());
            }
        }
        rectangles
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TextPosition {
    pub page: usize,
    pub offset: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextSelection {
    pub anchor: TextPosition,
    pub head: TextPosition,
}

impl TextSelection {
    pub fn ordered(self) -> (TextPosition, TextPosition) {
        (self.anchor.min(self.head), self.anchor.max(self.head))
    }

    pub fn page_range(self, page: usize, len: usize) -> Range<usize> {
        let (start, end) = self.ordered();
        if page < start.page || page > end.page {
            return 0..0;
        }
        let first = if page == start.page {
            start.offset.min(len)
        } else {
            0
        };
        let last = if page == end.page {
            end.offset.min(len)
        } else {
            len
        };
        first..last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_testing_preserves_unicode_and_cluster_boundaries() {
        let mut page = PageText::default();
        page.push(
            "λ",
            Some(SearchRect {
                x: 10.,
                y: 20.,
                width: 8.,
                height: 12.,
            }),
        );
        page.push("\n", None);
        page.push(
            "fi",
            Some(SearchRect {
                x: 10.,
                y: 40.,
                width: 10.,
                height: 12.,
            }),
        );
        assert_eq!(page.hit_test(11., 25.), Some(0));
        assert_eq!(page.hit_test(17., 25.), Some(2));
        assert_eq!(page.hit_test(11., 45.), Some(3));
        assert_eq!(page.hit_test(30., 45.), Some(5));
        assert_eq!(page.selection_rects(0..5).len(), 2);
        assert!(page.selection_rects(0..0).is_empty());
        assert_eq!(PageText::default().hit_test(0., 0.), None);
    }

    #[test]
    fn reverse_selection_spans_pages_and_preserves_whitespace() {
        let selection = TextSelection {
            anchor: TextPosition { page: 3, offset: 4 },
            head: TextPosition { page: 1, offset: 2 },
        };
        assert_eq!(selection.page_range(0, 10), 0..0);
        assert_eq!(selection.page_range(1, 10), 2..10);
        assert_eq!(selection.page_range(2, 10), 0..10);
        assert_eq!(selection.page_range(3, 10), 0..4);
        assert_eq!(selection.page_range(4, 10), 0..0);
        let text = "  λ\n    code";
        let range = TextSelection {
            anchor: TextPosition { page: 0, offset: 2 },
            head: TextPosition {
                page: 0,
                offset: text.len(),
            },
        }
        .page_range(0, text.len());
        assert_eq!(&text[range], "λ\n    code");
    }
}
