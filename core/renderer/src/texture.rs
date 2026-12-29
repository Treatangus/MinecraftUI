/*! 用最近邻采样把共享像素纹理映射到四边形。 */

use crate::cache::ImageCache;
use minecraftui_runtime::{PixelTexture, TexturedQuad};
use skia_safe::{Canvas, FilterMode, Matrix, Paint, Point, Rect, canvas::SrcRectConstraint};

impl ImageCache {
    /** 把同一纹理的指定区域依次映射到目标四边形。 */
    pub(crate) fn draw_texture(
        &mut self,
        canvas: &Canvas,
        texture: &PixelTexture,
        quads: &[TexturedQuad],
    ) {
        let Some(image) = self.texture(texture) else {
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
                &image,
                Some((&source, SrcRectConstraint::Strict)),
                local,
                FilterMode::Nearest,
                &paint,
            );
            canvas.restore();
        }
    }
}
