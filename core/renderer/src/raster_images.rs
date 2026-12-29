/*! 通用图片、头像和皮肤按共享像素身份复用同一套 RGBA 上传逻辑。 */
use crate::cache::{ImageCache, ImageKey, Source};
use minecraftui_runtime::{Bounds, RasterImage};
use skia_safe::{
    AlphaType, BlendMode, Canvas, Color, ColorType, Data, FilterMode, Image, ImageInfo, Paint,
    Rect, canvas::SrcRectConstraint, color_filters, images,
};
use std::sync::Arc;

/** 两种共享像素源均按原始 RGBA8 解读，交给 Skia 的副本独立于应用生命周期。 */
fn rgba((width, height): (u32, u32), pixels: &[u8]) -> Option<Image> {
    let info = ImageInfo::new(
        (width as i32, height as i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        None,
    );
    images::raster_from_data(&info, Data::new_copy(pixels), width as usize * 4)
}

impl ImageCache {
    /** 按位图存储身份查找或建立 Skia 图像。 */
    fn image(&mut self, raster: &RasterImage) -> Option<Image> {
        let pixels = Arc::downgrade(raster.pixels());
        self.resolve(
            ImageKey::Raster(pixels.as_ptr().addr(), raster.size()),
            Source::Raster(pixels),
            0,
            || rgba(raster.size(), raster.pixels()),
        )
    }

    /** 为共享像素纹理创建可复用的只读取样图像。 */
    pub(super) fn texture(&mut self, texture: &minecraftui_runtime::PixelTexture) -> Option<Image> {
        let pixels = Arc::downgrade(texture.pixels());
        self.resolve(
            ImageKey::Texture(pixels.as_ptr().addr(), texture.size()),
            Source::Texture(pixels),
            0,
            || rgba(texture.size(), texture.pixels()),
        )
    }

    /** 按给定源区域、插值和着色参数绘制已解码的图片。 */
    pub(crate) fn draw_image(
        &mut self,
        canvas: &Canvas,
        bounds: Bounds,
        source: Bounds,
        raster: &RasterImage,
        linear: bool,
        tint: Option<u32>,
    ) {
        let rect = |b: Bounds| Rect::from_xywh(b.x, b.y, b.width, b.height);
        let dest = rect(bounds);
        let src = rect(source);
        if !src.is_finite() || !dest.is_finite() || src.is_empty() || dest.is_empty() {
            return;
        }
        let Some(image) = self.image(raster) else {
            return;
        };
        let mut paint = Paint::default();
        if let Some(color) = tint {
            paint.set_color_filter(color_filters::blend(Color::new(color), BlendMode::SrcIn));
        }
        let filter = if linear {
            FilterMode::Linear
        } else {
            FilterMode::Nearest
        };
        canvas.draw_image_rect_with_sampling_options(
            &image,
            Some((&src, SrcRectConstraint::Strict)),
            dest,
            filter,
            &paint,
        );
    }
}

/** 验证栅格图片的缓存生命周期与像素操作。 */
#[cfg(test)]
mod tests {
    use super::*;
    use minecraftui_runtime::Command;
    /** 检查正在使用的大图可复用且结束后可释放。 */
    #[test]
    fn active_large_raster_is_reused_and_released() {
        let source = RasterImage::from_rgba(2049, 2048, vec![0; 2049 * 2048 * 4]).unwrap();
        let mut renderer = crate::Renderer::new();
        let cache = &mut renderer.cache;
        let id = cache.image(&source).unwrap().unique_id();
        assert_eq!(cache.image(&source).unwrap().unique_id(), id);

        drop(source);
        cache.purge_dead();
        assert_eq!(renderer.cache_stats().image_bytes, 0);
    }
    /** 核对像素图裁切、着色和缓存回收。 */
    #[test]
    fn pixels_can_be_cropped_tinted_and_trimmed() {
        let image = RasterImage::from_rgba(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]).unwrap();
        let mut command = Command::Image {
            bounds: Bounds {
                x: 0.,
                y: 0.,
                width: 2.,
                height: 1.,
            },
            source: Bounds {
                x: 1.,
                y: 0.,
                width: 1.,
                height: 1.,
            },
            image,
            linear: false,
            tint: None,
        };
        let mut renderer = crate::Renderer::new();
        let mut pixels = [0u8; 8];
        assert!(renderer.draw(std::slice::from_ref(&command), &mut pixels, 2, 1, 8, 1.));
        assert_eq!(pixels, [0, 0, 255, 255, 0, 0, 255, 255]);
        if let Command::Image { tint, .. } = &mut command {
            *tint = Some(0xff00ff00);
        }
        assert!(renderer.draw(&[command], &mut pixels, 2, 1, 8, 1.));
        assert_eq!(pixels, [0, 255, 0, 255, 0, 255, 0, 255]);
        assert_eq!(renderer.cache_stats().image_entries, 1);
        renderer.trim();
        assert_eq!(renderer.cache_stats().image_entries, 0);
    }
}
