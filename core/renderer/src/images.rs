/*! 显示用户提供的静态 PNG，并限制解码和缓存占用。 */

use crate::cache::{ImageCache, ImageKey, Source};

use minecraftui_runtime::{Bounds, PixelTexture};
use skia_safe::canvas::SrcRectConstraint;
use skia_safe::{
    AlphaType, Canvas, ColorType, Data, FilterMode, ISize, Image, ImageInfo, Paint, Rect, codec,
    images,
};

/** 解析尺寸前校验的 PNG 文件头及首个数据块标识。 */
const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
/** 此解码路径允许的图片单边像素上限。 */
const MAX_DIMENSION: i32 = 1024;
/** 交给内置图片解码器的最大压缩数据量。 */
const MAX_ENCODED_BYTES: usize = 2 * 1024 * 1024;
impl ImageCache {
    /** 在可用矩形中按比例居中裁切图片，失败时允许执行备用命令。 */
    pub(crate) fn draw_cover(
        &mut self,
        canvas: &Canvas,
        bounds: Bounds,
        bytes: &'static [u8],
    ) -> bool {
        if !(bounds.width > 0.0
            && bounds.height > 0.0
            && bounds.width.is_finite()
            && bounds.height.is_finite())
        {
            return false;
        }
        let key = ImageKey::Cover(bytes.as_ptr().addr(), bytes.len());
        let Some(image) = self.resolve(key, Source::Static, 0, || decode_png(bytes)) else {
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
            &image,
            Some((&source, SrcRectConstraint::Strict)),
            Rect::from_xywh(bounds.x, bounds.y, bounds.width, bounds.height),
            FilterMode::Nearest,
            &Paint::default(),
        );
        true
    }
}

/** 校验 PNG 格式与尺寸后请求解码图像。 */
fn decode_png(bytes: &[u8]) -> Option<Image> {
    let (info, pixels) = png_rgba(bytes, AlphaType::Premul, |width, height| {
        (1..=MAX_DIMENSION).contains(&width) && (1..=MAX_DIMENSION).contains(&height)
    })?;
    images::raster_from_data(&info, Data::new_copy(&pixels), info.width() as usize * 4)
}

/** 以非预乘 RGBA8 解码调用方允许的 PNG 尺寸。 */
pub fn decode_png_texture(
    bytes: &[u8],
    accepts_size: impl FnOnce(i32, i32) -> bool,
) -> Option<PixelTexture> {
    let (info, pixels) = png_rgba(bytes, AlphaType::Unpremul, accepts_size)?;
    PixelTexture::from_rgba(info.width() as u32, info.height() as u32, pixels)
}

/** 将满足尺寸约束的 PNG 转换为连续的四通道像素。 */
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
