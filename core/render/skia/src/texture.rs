//! 用最近邻采样把共享像素纹理映射到四边形。

use std::sync::{Arc, Weak};

use minecraftui_core::{PixelTexture, TexturedQuad};
use skia_safe::canvas::SrcRectConstraint;
use skia_safe::{
    AlphaType, Canvas, ColorType, Data, FilterMode, Image, ImageInfo, Matrix, Paint, Point, Rect,
    images,
};

const MAX_CACHE_ENTRIES: usize = 8;
const MAX_CACHE_BYTES: usize = 8 * 1024 * 1024;

struct CachedTexture {
    source: Weak<[u8]>,
    size: (u32, u32),
    image: Image,
}

#[derive(Default)]
pub(crate) struct TextureCache(Vec<CachedTexture>);

impl TextureCache {
    pub(crate) fn draw(&mut self, canvas: &Canvas, texture: &PixelTexture, quads: &[TexturedQuad]) {
        let Some(image) = self.image(texture) else {
            return;
        };
        let paint = Paint::default();
        for quad in quads {
            let [x, y, w, h] = quad.source.map(f32::from);
            if w <= 0.0
                || h <= 0.0
                || x + w > image.width() as f32
                || y + h > image.height() as f32
                || !quad
                    .corners
                    .iter()
                    .all(|&(x, y)| x.is_finite() && y.is_finite())
            {
                continue;
            }
            let source = Rect::from_xywh(x, y, w, h);
            let local = Rect::from_xywh(0.0, 0.0, w, h);
            let source_corners = [
                Point::new(0.0, 0.0),
                Point::new(w, 0.0),
                Point::new(w, h),
                Point::new(0.0, h),
            ];
            let dest = quad.corners.map(|(x, y)| Point::new(x, y));
            let Some(transform) = Matrix::from_poly_to_poly(&source_corners, &dest) else {
                continue;
            };
            canvas.save();
            canvas.concat(&transform);
            canvas.draw_image_rect_with_sampling_options(
                image,
                Some((&source, SrcRectConstraint::Strict)),
                local,
                FilterMode::Nearest,
                &paint,
            );
            canvas.restore();
        }
    }

    fn image(&mut self, texture: &PixelTexture) -> Option<&Image> {
        self.0.retain(|entry| entry.source.strong_count() > 0);
        let size = texture.size();
        let source = Arc::downgrade(texture.pixels());
        if let Some(index) = self
            .0
            .iter()
            .position(|entry| entry.size == size && entry.source.ptr_eq(&source))
        {
            return Some(&self.0[index].image);
        }
        let bytes = texture.pixels().len();
        let cached_bytes: usize = self
            .0
            .iter()
            .map(|entry| (entry.size.0 * entry.size.1 * 4) as usize)
            .sum();
        if self.0.len() == MAX_CACHE_ENTRIES || cached_bytes + bytes > MAX_CACHE_BYTES {
            self.0.clear();
        }
        let info = ImageInfo::new(
            (size.0 as i32, size.1 as i32),
            ColorType::RGBA8888,
            AlphaType::Unpremul,
            None,
        );
        let image =
            images::raster_from_data(&info, Data::new_copy(texture.pixels()), size.0 as usize * 4)?;
        self.0.push(CachedTexture {
            source,
            size,
            image,
        });
        self.0.last().map(|entry| &entry.image)
    }
}
