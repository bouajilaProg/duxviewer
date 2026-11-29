use gpui::{Img, RenderImage, Styled, img, px};
use std::sync::{Arc, LazyLock};

pub fn duck(size: f32) -> Img {
    img(duck_image()).w(px(size)).h(px(size)).flex_none()
}

fn duck_image() -> Arc<RenderImage> {
    static DUCK: LazyLock<Arc<RenderImage>> = LazyLock::new(|| {
        let tree = resvg::usvg::Tree::from_data(
            include_bytes!("../../assets/duck.svg"),
            &Default::default(),
        )
        .expect("embedded duck SVG is valid");
        let mut pixmap = resvg::tiny_skia::Pixmap::new(96, 96).expect("nonzero brand dimensions");
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(2., 2.),
            &mut pixmap.as_mut(),
        );
        let mut pixels = pixmap.take();
        for pixel in pixels.as_chunks_mut::<4>().0 {
            let alpha = u32::from(pixel[3]);
            for channel in &mut pixel[..3] {
                if let Some(value) = (u32::from(*channel) * 255).checked_div(alpha) {
                    *channel = value.min(255) as u8;
                }
            }
            pixel.swap(0, 2);
        }
        let buffer =
            image::RgbaImage::from_raw(96, 96, pixels).expect("brand raster dimensions match");
        Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]))
    });
    DUCK.clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duck_brand_uses_yellow_in_bgra_order() {
        let image = duck_image();
        let pixels = image.as_bytes(0).unwrap();
        let offset = (70 * 96 + 40) * 4;
        assert_eq!(&pixels[offset..offset + 4], &[0x42, 0xc5, 0xf4, 0xff]);
    }
}
