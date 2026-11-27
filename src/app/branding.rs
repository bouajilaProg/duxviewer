use gpui::{Image, ImageFormat, Img, Styled, img, px};
use std::sync::{Arc, LazyLock};

pub fn duck(size: f32) -> Img {
    static DUCK: LazyLock<Arc<Image>> = LazyLock::new(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Svg,
            include_bytes!("../../assets/duck.svg").to_vec(),
        ))
    });
    img(DUCK.clone()).w(px(size)).h(px(size)).flex_none()
}
