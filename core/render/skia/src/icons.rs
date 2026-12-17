//! 使用 Skia 绘制并缓存已经通过导入校验的图标。

use std::{collections::HashMap, sync::Arc};

use minecraftui_core::Bounds;
use skia_safe::{
    BlendMode, Canvas, Color, Data, FilterMode, Image, Paint, Path, Rect, color_filters, surfaces,
};

use crate::color_argb;

const CACHE_CAPACITY: usize = 256;
const BITMAP_CACHE_BYTES: usize = 4 * 1024 * 1024;
const PIXEL_CACHE_CAPACITY: usize = 128;
const PIXEL_CACHE_BYTES: usize = 4 * 1024 * 1024;
type CacheKey = (usize, usize);
type PixelKey = (usize, [u32; 4], u16);

struct PixelEntry {
    // 缓存驻留期间保留路径地址，避免分配器重用该地址后命中旧图标。
    _path: Arc<str>,
    mask: Option<Image>,
}

#[derive(Default)]
pub(crate) struct IconCache {
    paths: HashMap<CacheKey, Option<Path>>,
    bitmaps: HashMap<CacheKey, Option<Image>>,
    bitmap_bytes: usize,
    pixels: HashMap<PixelKey, PixelEntry>,
    pixel_bytes: usize,
}

impl IconCache {
    pub(crate) fn draw_path(
        &mut self,
        canvas: &Canvas,
        bounds: Bounds,
        (width, height): (u16, u16),
        path: &'static str,
        color: u32,
    ) {
        if width == 0 || height == 0 || color >> 24 == 0 {
            return;
        }
        let key = cache_key(path.as_bytes());
        if self.paths.len() == CACHE_CAPACITY && !self.paths.contains_key(&key) {
            self.paths.clear();
        }
        let path = self.paths.entry(key).or_insert_with(|| {
            if path.as_bytes().contains(&0) {
                return None;
            }
            Path::from_svg(path).filter(Path::is_finite)
        });
        let Some(path) = path else { return };

        let mut paint = Paint::default();
        paint.set_anti_alias(false);
        paint.set_color(color_argb(color));
        canvas.save();
        canvas.clip_rect(bounds_rect(bounds), None, false);
        canvas.translate((bounds.x, bounds.y));
        canvas.scale((
            bounds.width / f32::from(width),
            bounds.height / f32::from(height),
        ));
        canvas.draw_path(path, &paint);
        canvas.restore();
    }

    pub(crate) fn draw_png(&mut self, canvas: &Canvas, bounds: Bounds, png: &'static [u8]) {
        let key = cache_key(png);
        let image = if let Some(cached) = self.bitmaps.get(&key) {
            cached.clone()
        } else {
            let image = Image::from_encoded(Data::new_copy(png));
            // Skia 可延迟解码，按压缩数据与展开后的 RGBA 像素同时计费。
            let bytes = image.as_ref().map_or(0, |image| {
                (image.width() as usize)
                    .saturating_mul(image.height() as usize)
                    .saturating_mul(4)
                    .saturating_add(png.len())
            });
            if bytes <= BITMAP_CACHE_BYTES {
                if self.bitmaps.len() >= CACHE_CAPACITY
                    || self.bitmap_bytes + bytes > BITMAP_CACHE_BYTES
                {
                    self.bitmaps.clear();
                    self.bitmap_bytes = 0;
                }
                self.bitmap_bytes += bytes;
                self.bitmaps.insert(key, image.clone());
            }
            image
        };
        if let Some(image) = image {
            canvas.draw_image_rect_with_sampling_options(
                &image,
                None,
                bounds_rect(bounds),
                FilterMode::Nearest,
                &Paint::default(),
            );
        }
    }

    pub(crate) fn draw_pixels(
        &mut self,
        canvas: &Canvas,
        bounds: Bounds,
        view_box: Bounds,
        path: &Arc<str>,
        pixel_size: u16,
        color: u32,
    ) {
        if color >> 24 == 0 || bounds.width <= 0.0 || bounds.height <= 0.0 || path.len() > 64 * 1024
        {
            return;
        }
        let side = pixel_size.clamp(1, 512);
        let key = (
            path.as_ptr().addr(),
            [view_box.x, view_box.y, view_box.width, view_box.height].map(f32::to_bits),
            side,
        );
        if !self.pixels.contains_key(&key) {
            let mask_bytes = usize::from(side).pow(2) * 4;
            if self.pixel_bytes + mask_bytes > PIXEL_CACHE_BYTES
                || self.pixels.len() == PIXEL_CACHE_CAPACITY
            {
                self.pixels.clear();
                self.pixel_bytes = 0;
            }
            let mask = pixel_mask(path, view_box, side);
            if mask.is_some() {
                self.pixel_bytes += mask_bytes;
            }
            self.pixels.insert(
                key,
                PixelEntry {
                    _path: path.clone(),
                    mask,
                },
            );
        }
        if let Some(mask) = &self.pixels[&key].mask {
            // 缓存的是形状遮罩。改色只更新采样画笔，复用同一网格。
            let mut paint = Paint::default();
            paint.set_color_filter(color_filters::blend(color_argb(color), BlendMode::SrcIn));
            canvas.draw_image_rect_with_sampling_options(
                mask,
                None,
                bounds_rect(bounds),
                FilterMode::Nearest,
                &paint,
            );
        }
    }
}

fn pixel_mask(path: &str, view_box: Bounds, side: u16) -> Option<Image> {
    if path.as_bytes().contains(&0)
        || !view_box.width.is_finite()
        || !view_box.height.is_finite()
        || view_box.width <= 0.0
        || view_box.height <= 0.0
    {
        return None;
    }
    let path = Path::from_svg(path).filter(Path::is_finite)?;
    let size = f32::from(side);
    let scale = size / view_box.width.max(view_box.height);
    let dx = (size - view_box.width * scale) * 0.5 - view_box.x * scale;
    let dy = (size - view_box.height * scale) * 0.5 - view_box.y * scale;
    if ![scale, dx, dy].into_iter().all(f32::is_finite) || scale <= 0.0 {
        return None;
    }

    let mut surface = surfaces::raster_n32_premul((i32::from(side), i32::from(side)))?;
    let canvas = surface.canvas();
    canvas.clear(Color::TRANSPARENT);
    canvas.translate((dx, dy));
    canvas.scale((scale, scale));
    // 先裁剪到 viewBox，随后关闭抗锯齿，保证网格只有实色像素。
    canvas.clip_rect(bounds_rect(view_box), None, false);
    let mut paint = Paint::default();
    paint.set_color(Color::WHITE);
    paint.set_anti_alias(false);
    canvas.draw_path(&path, &paint);
    Some(surface.image_snapshot())
}

fn cache_key(bytes: &'static [u8]) -> CacheKey {
    // 图标表中的静态切片地址稳定，缓存查询无需逐帧散列资源内容。
    (bytes.as_ptr().addr(), bytes.len())
}

fn bounds_rect(bounds: Bounds) -> Rect {
    Rect::from_xywh(bounds.x, bounds.y, bounds.width, bounds.height)
}
