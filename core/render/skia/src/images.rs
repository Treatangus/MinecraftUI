//! 显示用户提供的静态 PNG，并限制解码和缓存占用。

use std::collections::HashMap;

use minecraftui_core::{Bounds, PixelTexture};
use skia_safe::canvas::SrcRectConstraint;
use skia_safe::{
    AlphaType, Canvas, ColorType, Data, FilterMode, ISize, Image, ImageInfo, Paint, Rect, codec,
    images,
};

const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
const MAX_DIMENSION: i32 = 1024;
const MAX_ENCODED_BYTES: usize = 2 * 1024 * 1024;
const CACHE_BYTES: usize = 8 * 1024 * 1024;
const CACHE_CAPACITY: usize = 32;

#[derive(Default)]
pub(crate) struct PngCache {
    entries: HashMap<(usize, usize), Option<Image>>,
    bytes: usize,
}

impl PngCache {
    pub(crate) fn draw(&mut self, canvas: &Canvas, bounds: Bounds, bytes: &'static [u8]) -> bool {
        if !(bounds.width > 0.0
            && bounds.height > 0.0
            && bounds.width.is_finite()
            && bounds.height.is_finite())
        {
            return false;
        }
        let key = (bytes.as_ptr().addr(), bytes.len());
        if !self.entries.contains_key(&key) {
            let image = decode_png(bytes);
            let bytes = image.as_ref().map_or(0, |image| {
                image.width() as usize * image.height() as usize * 4
            });
            if self.entries.len() >= CACHE_CAPACITY || self.bytes + bytes > CACHE_BYTES {
                self.entries.clear();
                self.bytes = 0;
            }
            self.bytes += bytes;
            self.entries.insert(key, image);
        }
        let Some(image) = self.entries[&key].as_ref() else {
            return false;
        };

        let image_w = image.width() as f32;
        let image_h = image.height() as f32;
        let scale = (bounds.width / image_w).max(bounds.height / image_h);
        let source_w = bounds.width / scale;
        let source_h = bounds.height / scale;
        let source = Rect::from_xywh(
            (image_w - source_w) * 0.5,
            (image_h - source_h) * 0.5,
            source_w,
            source_h,
        );
        canvas.draw_image_rect_with_sampling_options(
            image,
            Some((&source, SrcRectConstraint::Strict)),
            Rect::from_xywh(bounds.x, bounds.y, bounds.width, bounds.height),
            FilterMode::Nearest,
            &Paint::default(),
        );
        true
    }
}

fn decode_png(bytes: &[u8]) -> Option<Image> {
    let (info, pixels) = png_rgba(bytes, AlphaType::Premul, |width, height| {
        (1..=MAX_DIMENSION).contains(&width) && (1..=MAX_DIMENSION).contains(&height)
    })?;
    images::raster_from_data(&info, Data::new_copy(&pixels), info.width() as usize * 4)
}

/// 以非预乘 RGBA8 解码调用方允许的 PNG 尺寸。
pub fn decode_png_texture(
    bytes: &[u8],
    accepts_size: impl FnOnce(i32, i32) -> bool,
) -> Option<PixelTexture> {
    let (info, pixels) = png_rgba(bytes, AlphaType::Unpremul, accepts_size)?;
    PixelTexture::from_rgba(info.width() as u32, info.height() as u32, pixels)
}

fn png_rgba(
    bytes: &[u8],
    alpha: AlphaType,
    accepts_size: impl FnOnce(i32, i32) -> bool,
) -> Option<(ImageInfo, Vec<u8>)> {
    if bytes.len() > MAX_ENCODED_BYTES || !bytes.starts_with(PNG_MAGIC) {
        return None;
    }
    let width = i32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
    let height = i32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
    if !(1..=MAX_DIMENSION).contains(&width)
        || !(1..=MAX_DIMENSION).contains(&height)
        || !accepts_size(width, height)
    {
        return None;
    }
    let mut codec = codec::Codec::from_data(Data::new_copy(bytes))?;
    if codec.dimensions() != ISize::new(width, height) {
        return None;
    }
    let image_info = ImageInfo::new((width, height), ColorType::RGBA8888, alpha, None);
    let row_bytes = width as usize * 4;
    let mut pixels = vec![0; row_bytes * height as usize];
    let status = codec.get_pixels_with_options(&image_info, &mut pixels, row_bytes, None);
    if status != codec::Result::Success {
        return None;
    }
    Some((image_info, pixels))
}
