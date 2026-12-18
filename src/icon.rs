use std::sync::{Arc, OnceLock};

use gpui_kit::{Image, ImageFormat};
use image::RgbaImage;

const LOGO_PNG: &[u8] = include_bytes!("../assets/logo-128x128.png");

pub fn logo_image() -> Arc<Image> {
    static IMAGE: OnceLock<Arc<Image>> = OnceLock::new();
    IMAGE
        .get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, LOGO_PNG.to_vec())))
        .clone()
}

pub fn window_icon() -> Option<Arc<RgbaImage>> {
    match image::load_from_memory(LOGO_PNG) {
        Ok(image) => Some(Arc::new(image.into_rgba8())),
        Err(error) => {
            thinkpad_fan::debug_log!("icon: decode failed: {error}");
            None
        }
    }
}
