use crate::core::document::{PageLink, PageLinkTarget};
use pdfium_render::prelude::*;

pub(super) fn page_links(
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

#[cfg(test)]
mod tests {
    use crate::core::{backends::pdf::PdfDocument, document::PageLinkTarget};
    use std::path::Path;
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
}
