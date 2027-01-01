use super::{CUSTOM_ZOOM_WIDTH, PAGE_LABEL_GAP, PAGE_LABEL_HEIGHT, PAGE_PADDING, READER_PADDING};
use crate::{
    app::settings::ZoomMode,
    core::document::{PagePixels, PageSize},
};
use gpui::{Pixels, Point, Size, point, px};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Margins {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Margins {
    pub(super) fn detect(pixels: &PagePixels) -> Self {
        let (width, height) = (pixels.width as usize, pixels.height as usize);
        if width == 0
            || height == 0
            || width
                .checked_mul(height)
                .and_then(|area| area.checked_mul(4))
                != Some(pixels.rgba.len())
        {
            return Self::default();
        }

        let mut left = width;
        let mut top = height;
        let mut right = 0;
        let mut bottom = 0;
        for (y, row) in pixels.rgba.chunks_exact(width * 4).enumerate() {
            for (x, pixel) in row.as_chunks::<4>().0.iter().enumerate() {
                // Ignore nearly white pixels and fully transparent pixels.
                if pixel[3] > 0 && pixel[..3].iter().any(|channel| *channel < 250) {
                    left = left.min(x);
                    top = top.min(y);
                    right = right.max(x + 1);
                    bottom = bottom.max(y + 1);
                }
            }
        }

        if left >= right || top >= bottom {
            return Self::default();
        }
        // Keep a border around content and avoid extreme zoom on nearly blank pages.
        let x_padding = (width / 32).max(2);
        let y_padding = (height / 32).max(2);
        let center_x = left + (right - left) / 2;
        let center_y = top + (bottom - top) / 2;
        Self {
            left: left
                .saturating_sub(x_padding)
                .min(center_x.saturating_sub(width / 8)) as f32
                / width as f32,
            top: top
                .saturating_sub(y_padding)
                .min(center_y.saturating_sub(height / 8)) as f32
                / height as f32,
            right: width.saturating_sub((right + x_padding).max(center_x + width / 8)) as f32
                / width as f32,
            bottom: height.saturating_sub((bottom + y_padding).max(center_y + height / 8)) as f32
                / height as f32,
        }
    }

    fn size(self, size: &PageSize) -> PageSize {
        PageSize {
            width: size.width * (1. - self.left - self.right),
            height: size.height * (1. - self.top - self.bottom),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct PageFrame {
    pub(super) scale: f32,
    pub(super) size: Size<Pixels>,
    pub(super) full_size: Size<Pixels>,
    pub(super) origin: Point<Pixels>,
}

impl PageFrame {
    fn new(size: &PageSize, margins: Margins, scale: f32) -> Self {
        let full_size = gpui::size(px(size.width * scale), px(size.height * scale));
        let cropped = margins.size(size);
        Self {
            scale,
            size: gpui::size(px(cropped.width * scale), px(cropped.height * scale)),
            full_size,
            origin: point(
                full_size.width * margins.left,
                full_size.height * margins.top,
            ),
        }
    }

    pub(super) fn view_point(self, x: f32, y: f32) -> Point<Pixels> {
        point(px(x * self.scale), px(y * self.scale)) - self.origin
    }

    pub(super) fn document_point(self, point: Point<Pixels>) -> Point<f32> {
        let point = point + self.origin;
        gpui::point(
            f32::from(point.x) / self.scale,
            f32::from(point.y) / self.scale,
        )
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct LayoutSettings {
    pub(super) viewport: Size<Pixels>,
    pub(super) columns: usize,
    pub(super) gap: Pixels,
    pub(super) zoom: f32,
    pub(super) fit: ZoomMode,
    pub(super) crop: bool,
    pub(super) continuous: bool,
}

impl LayoutSettings {
    pub(super) fn item_count(self, page_count: usize) -> usize {
        page_count.div_ceil(self.columns)
    }

    pub(super) fn spread(self, page: usize) -> usize {
        page / self.columns
    }

    pub(super) fn item(self, page: usize) -> usize {
        if self.continuous {
            self.spread(page)
        } else {
            0
        }
    }
}

pub(super) struct DocumentLayout {
    pub(super) settings: LayoutSettings,
    pub(super) frames: Vec<PageFrame>,
    pub(super) spread_sizes: Vec<Size<Pixels>>,
}

impl DocumentLayout {
    pub(super) fn new(
        settings: LayoutSettings,
        pages: &[PageSize],
        crops: &HashMap<usize, Margins>,
    ) -> Self {
        let mut frames = Vec::with_capacity(pages.len());
        let mut spread_sizes = Vec::with_capacity(settings.item_count(pages.len()));
        let reference_scale = CUSTOM_ZOOM_WIDTH / pages[0].width;
        let available_height =
            (settings.viewport.height - PAGE_PADDING * 2. - PAGE_LABEL_HEIGHT - PAGE_LABEL_GAP)
                .max(px(64.));
        for (spread, pages) in pages.chunks(settings.columns).enumerate() {
            let gap = settings.gap * (pages.len() - 1) as f32;
            let available_width = (settings.viewport.width - READER_PADDING - gap).max(px(64.));
            let margins = |index| {
                if settings.crop {
                    crops
                        .get(&(spread * settings.columns + index))
                        .copied()
                        .unwrap_or_default()
                } else {
                    Margins::default()
                }
            };
            let (width, height) = pages.iter().enumerate().fold(
                (0.0_f32, 0.0_f32),
                |(width, height), (index, size)| {
                    let cropped = margins(index).size(size);
                    (width + cropped.width, height.max(cropped.height))
                },
            );
            let fit_width = f32::from(available_width) / width;
            let scale = match settings.fit {
                ZoomMode::FitWidth => fit_width,
                ZoomMode::FitPage => fit_width.min(f32::from(available_height) / height),
                ZoomMode::ActualSize => 96. / 72.,
                ZoomMode::Custom => reference_scale * settings.zoom,
            };
            frames.extend(
                pages
                    .iter()
                    .enumerate()
                    .map(|(index, size)| PageFrame::new(size, margins(index), scale)),
            );
            spread_sizes.push(gpui::size(px(width * scale) + gap, px(height * scale)));
        }
        Self {
            settings,
            frames,
            spread_sizes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DocumentLayout, LayoutSettings, Margins, PAGE_LABEL_GAP, PAGE_LABEL_HEIGHT, PAGE_PADDING,
        PageFrame, PagePixels, PageSize, READER_PADDING, ZoomMode,
    };
    use gpui::{point, px, size};
    use std::collections::HashMap;
    fn page(width: f32, height: f32) -> PageSize {
        PageSize { width, height }
    }

    fn layout_settings() -> LayoutSettings {
        LayoutSettings {
            viewport: size(px(1000.), px(700.)),
            columns: 2,
            gap: px(24.),
            zoom: 1.,
            fit: ZoomMode::FitPage,
            crop: false,
            continuous: true,
        }
    }

    #[test]
    fn facing_pages_fit_together_and_keep_document_page_indices() {
        let mut settings = layout_settings();
        let pages = [page(600., 800.), page(480., 980.), page(640., 720.)];
        let layout = DocumentLayout::new(settings, &pages, &HashMap::new());
        assert_eq!(layout.spread_sizes.len(), 2);
        assert_eq!(settings.item(0), settings.item(1));
        assert_eq!(settings.item(2), 1);
        assert_eq!(layout.frames[0].scale, layout.frames[1].scale);
        assert!(layout.spread_sizes[0].width <= px(1000.) - READER_PADDING);
        assert!(
            layout.spread_sizes[0].height + PAGE_PADDING * 2. + PAGE_LABEL_HEIGHT + PAGE_LABEL_GAP
                <= px(700.) + px(0.01)
        );
        settings.continuous = false;
        assert_eq!(settings.item(2), 0);
        assert_eq!(settings.spread(2), 1);
    }

    #[test]
    fn margin_crop_keeps_blank_pages_and_preserves_content_coordinates() {
        let mut pixels = PagePixels {
            width: 100,
            height: 100,
            rgba: vec![255; 100 * 100 * 4],
            links: Vec::new(),
        };
        assert_eq!(Margins::detect(&pixels), Margins::default());
        for y in 30..90 {
            for x in 20..70 {
                let start = (y * 100 + x) * 4;
                pixels.rgba[start..start + 3].fill(100);
            }
        }
        let margins = Margins::detect(&pixels);
        assert!(margins.left > 0. && margins.left < 0.2);
        assert!(margins.top > 0. && margins.top < 0.3);
        assert!(margins.right > 0. && margins.right < 0.3);
        assert!(margins.bottom > 0. && margins.bottom < 0.1);

        let frame = PageFrame::new(&page(100., 100.), margins, 2.);
        let view = frame.view_point(20., 30.);
        assert!(view.x >= px(0.) && view.y >= px(0.));
        assert_eq!(frame.document_point(view), point(20., 30.));
    }
}
