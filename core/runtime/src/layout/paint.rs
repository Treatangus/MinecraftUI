/*! 按可见范围录制图元、层级变换、裁剪与滚动前景。 */

use super::{BACKDROP_BORDER_WIDTH, Insets, LayerQueue, MountedNode};
use crate::{Binding, Bounds, Command, Decoration};

/** 同一次控件绘制提供子内容位移和子内容绘制完毕后使用的滚动前景。 */
type PaintedControl<'a> = (f32, Option<&'a dyn crate::ScrollInput>);
impl MountedNode {
    /** 从根节点开始按既定浮层次序录制可见内容。 */
    pub(crate) fn paint_frame<'scene>(
        &self,
        clip: Bounds,
        out: &mut Vec<Command>,
        paint_control: &impl Fn(
            usize,
            Bounds,
            Option<Insets>,
            &mut Vec<Command>,
        ) -> PaintedControl<'scene>,
    ) {
        let mut layers = LayerQueue::new();
        self.paint(clip, out, paint_control, &mut layers);
        while let Some((layer, scrim)) = layers.next() {
            if let Some(color) = scrim
                && color >> 24 != 0
                && !layer.bounds.is_empty()
            {
                out.push(Command::Rect {
                    x: clip.x,
                    y: clip.y,
                    width: clip.width,
                    height: clip.height,
                    color,
                });
            }
            layer.paint(clip, out, paint_control, &mut layers);
        }
    }

    /** 执行可见性与裁剪检查，并处理整组内容透明度。 */
    fn paint<'a, 'scene>(
        &'a self,
        clip: Bounds,
        out: &mut Vec<Command>,
        paint_control: &impl Fn(
            usize,
            Bounds,
            Option<Insets>,
            &mut Vec<Command>,
        ) -> PaintedControl<'scene>,
        layers: &mut LayerQueue<(&'a Self, Option<u32>)>,
    ) {
        if self.options.visibility() != crate::Visibility::Visible {
            return;
        }
        let opacity = self
            .options
            .motion
            .as_ref()
            .and_then(|motion| motion.opacity.as_ref())
            .map_or_else(
                || self.options.opacity.as_ref().map_or(1., Binding::get),
                crate::AnimatedValue::value,
            );
        let transparent = opacity.is_finite() && opacity < 1.0;
        if transparent {
            out.push(Command::PushRoundedClip {
                bounds: self.bounds,
                radius: 0.0,
                opacity: (opacity.max(0.0) * 255.0).round() as u8,
            });
        }
        let decorated =
            !self.options.decorations.is_empty() && !self.bounds.intersect(clip).is_empty();
        if decorated {
            for decoration in &self.options.decorations {
                if matches!(decoration, Decoration::Background(_)) {
                    decoration.paint(self.bounds, out)
                }
            }
        }
        self.paint_visible(clip, out, paint_control, layers);
        if decorated {
            for decoration in &self.options.decorations {
                if matches!(decoration, Decoration::Border { .. }) {
                    decoration.paint(self.bounds, out)
                }
            }
        }
        if transparent {
            out.push(Command::PopClip);
        }
    }

    /** 按背景、控件、后代和滚动前景顺序录制命令。 */
    fn paint_visible<'a, 'scene>(
        &'a self,
        clip: Bounds,
        out: &mut Vec<Command>,
        paint_control: &impl Fn(
            usize,
            Bounds,
            Option<Insets>,
            &mut Vec<Command>,
        ) -> PaintedControl<'scene>,
        layers: &mut LayerQueue<(&'a Self, Option<u32>)>,
    ) {
        let (children, layer) = self.split_layers();
        if let (Some(layer), Some(spec)) = (layer, &self.floating) {
            layers.push((layer, spec.scrim), spec.scrim.is_some(), spec.order);
        }
        let visible = self.bounds.intersect(clip);
        if visible.is_empty() && self.content_clip.intersect(clip).is_empty() {
            for child in children
                .iter()
                .filter(|child| child.contains_floating_layers)
            {
                child.paint(Bounds::default(), out, paint_control, layers);
            }
            return;
        }
        let (offset, scroll) = if let Some(index) = self.content.index() {
            crate::Composition::painting(&self.context, || {
                paint_control(index, self.bounds, self.effective_padding(), out)
            })
        } else {
            if let Some(backdrop) = &self.backdrop {
                let (fill, border) = backdrop.get();
                paint_backdrop(self.bounds, fill, border, out);
            }
            (0.0, None)
        };
        if children.is_empty() {
            if let Some(scroll) = scroll {
                scroll.paint_overlay(out);
            }
            return;
        }
        let content_clip = self.content_clip.intersect(clip);
        if content_clip.is_empty() {
            for child in children
                .iter()
                .filter(|child| child.contains_floating_layers)
            {
                child.paint(Bounds::default(), out, paint_control, layers);
            }
            return;
        }
        let clip_changed = content_clip != clip;
        /* 只在容器缩小裁剪区域时压栈，减少重复裁剪命令。 */
        if clip_changed {
            out.push(Command::PushClip(content_clip));
        }
        if offset != 0.0 {
            out.push(Command::PushTranslation { x: 0.0, y: offset });
        }
        for child in children {
            child.paint(content_clip, out, paint_control, layers);
        }
        if offset != 0.0 {
            out.push(Command::PopTransform);
        }
        if clip_changed {
            out.push(Command::PopClip);
        }
        if let Some(scroll) = scroll {
            scroll.paint_overlay(out);
        }
    }
}

/** 绘制容器的背景面和固定厚度的外轮廓。 */
fn paint_backdrop(bounds: Bounds, fill: u32, border: u32, out: &mut Vec<Command>) {
    let right = bounds.x + bounds.width;
    let bottom = bounds.y + bounds.height;
    let horizontal = BACKDROP_BORDER_WIDTH.min(bounds.width * 0.5);
    let vertical = BACKDROP_BORDER_WIDTH.min(bounds.height * 0.5);
    /* 九宫格的背景与边框在同一像素边界拼合，避免四条边重复覆盖。 */
    out.push(Command::RectMatrix {
        x: [bounds.x, bounds.x + horizontal, right - horizontal, right],
        y: [bounds.y, bounds.y + vertical, bottom - vertical, bottom],
        colors: [
            [border, border, border],
            [border, fill, border],
            [border, border, border],
        ],
    });
}
