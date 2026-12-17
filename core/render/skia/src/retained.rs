//! 桌面宿主持有像素缓冲。仅在上一帧的像素和命令均有效时复用。

use std::{error::Error, mem::size_of_val};

use minecraftui_core::{Bounds, Command};
use skia_safe::Rect;

use crate::{MAX_FRAME_BYTES, Renderer};

// 防止极长文本或大量纹理被上一帧命令持续引用。
const MAX_COMMAND_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy)]
pub enum FrameUpdate {
    Full,
    Unchanged,
    /// 已裁到目标表面，右、下边界为开区间。
    Region {
        left: usize,
        top: usize,
        right: usize,
        bottom: usize,
    },
}

/// 一份可持久复用的桌面 RGBA 缓冲。切换窗口时应创建新实例。
#[derive(Default)]
pub struct RetainedFrame {
    pixels: Vec<u8>,
    viewport: Option<(usize, usize, f32)>,
    previous: Vec<Command>,
}

impl RetainedFrame {
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn draw(
        &mut self,
        renderer: &mut Renderer,
        commands: &[Command],
        width: usize,
        height: usize,
        scale: f32,
    ) -> Result<FrameUpdate, Box<dyn Error>> {
        let row_bytes = width.checked_mul(4).ok_or("invalid row size")?;
        let bytes = row_bytes
            .checked_mul(height)
            .filter(|size| *size > 0 && *size <= MAX_FRAME_BYTES)
            .ok_or("window size exceeds the frame buffer budget")?;
        let viewport = (width, height, scale);
        let update = if self.viewport == Some(viewport) {
            frame_update(&self.previous, commands, width, height, scale)
        } else {
            FrameUpdate::Full
        };
        if matches!(update, FrameUpdate::Unchanged) {
            return Ok(update);
        }

        // 调整尺寸或绘制失败后禁止将旧命令与部分更新的像素配对。
        self.viewport = None;
        if bytes > self.pixels.len() {
            self.pixels.try_reserve_exact(bytes - self.pixels.len())?;
        }
        self.pixels.resize(bytes, 0);
        if self.pixels.capacity() > bytes.saturating_mul(2) {
            self.pixels.shrink_to_fit();
        }
        if !renderer.draw_frame(
            commands,
            &mut self.pixels,
            width,
            height,
            row_bytes,
            scale,
            update,
        ) {
            return Err("Skia could not draw the frame".into());
        }
        if cacheable(commands) {
            if self.previous.len() == commands.len() {
                for (cached, current) in self.previous.iter_mut().zip(commands) {
                    if cached != current {
                        *cached = current.clone();
                    }
                }
            } else {
                self.previous.clear();
                if self.previous.capacity() > commands.len().saturating_mul(2) {
                    self.previous = Vec::new();
                }
                if self.previous.try_reserve_exact(commands.len()).is_err() {
                    return Ok(update);
                }
                self.previous.extend_from_slice(commands);
            }
            self.viewport = Some(viewport);
        } else {
            self.previous = Vec::new();
        }
        Ok(update)
    }
}

fn cacheable(commands: &[Command]) -> bool {
    let mut bytes = size_of_val(commands);
    for command in commands {
        let payload = match command {
            Command::Text { text, .. }
            | Command::StyledText { text, .. }
            | Command::CenteredText { text, .. }
            | Command::LabelText { text, .. } => text.len(),
            Command::FormattedText { runs, .. } => {
                size_of_val(&**runs) + runs.iter().map(|run| run.text.len()).sum::<usize>()
            }
            Command::TexturedQuads { texture, quads } => {
                texture.pixels().len() + size_of_val(&**quads)
            }
            Command::IconPixels { path, .. } => path.len(),
            _ => 0,
        };
        bytes = bytes.saturating_add(payload);
        if bytes > MAX_COMMAND_BYTES {
            return false;
        }
    }
    true
}

fn frame_update(
    previous: &[Command],
    current: &[Command],
    width: usize,
    height: usize,
    scale: f32,
) -> FrameUpdate {
    let prefix = previous
        .iter()
        .zip(current)
        .take_while(|(a, b)| a == b)
        .count();
    let before = &previous[prefix..];
    let after = &current[prefix..];
    if before.is_empty() && after.is_empty() {
        return FrameUpdate::Unchanged;
    }
    let suffix = before
        .iter()
        .rev()
        .zip(after.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let before = &before[..before.len() - suffix];
    let after = &after[..after.len() - suffix];
    let Some(context) = PaintContext::at(&current[..prefix], width, height, scale) else {
        return FrameUpdate::Full;
    };
    let mut region: Option<Rect> = None;
    // 变动前后的坐标都要覆盖，旧滑块或消失的光标才会被擦除。
    for command in before.iter().chain(after) {
        let bounds = match command {
            Command::Rect {
                x,
                y,
                width,
                height,
                ..
            } => Rect::from_xywh(*x, *y, *width, *height),
            Command::RectMatrix { x, y, .. } => {
                let min_x = x.iter().copied().fold(f32::INFINITY, f32::min);
                let min_y = y.iter().copied().fold(f32::INFINITY, f32::min);
                let max_x = x.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                let max_y = y.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                Rect::new(min_x, min_y, max_x, max_y)
            }
            Command::RoundedRect { bounds, .. }
            | Command::IconPixels { bounds, .. }
            | Command::IconPng { bounds, .. }
            | Command::IconPath { bounds, .. } => logical_rect(*bounds),
            // 字形边缘和纹理可能超出逻辑内容框，以祖先裁剪范围为准。
            Command::Text { .. }
            | Command::StyledText { .. }
            | Command::LabelText { .. }
            | Command::CenteredText { .. }
            | Command::FormattedText { .. }
            | Command::TexturedQuads { .. } => {
                region = Some(context.clip);
                continue;
            }
            // 裁剪栈、变换或图片回退规则变化可能影响后续命令。
            _ => return FrameUpdate::Full,
        };
        let bounds = context.map(bounds);
        if !bounds.is_finite() {
            return FrameUpdate::Full;
        }
        region = Some(match region {
            Some(previous) => Rect::new(
                previous.left.min(bounds.left),
                previous.top.min(bounds.top),
                previous.right.max(bounds.right),
                previous.bottom.max(bounds.bottom),
            ),
            None => bounds,
        });
    }
    let Some(region) = region else {
        return FrameUpdate::Full;
    };
    // 为像素取整、抗锯齿和边缘采样额外保留两像素。
    let left = (region.left.max(context.clip.left).floor() - 2.0) as usize;
    let top = (region.top.max(context.clip.top).floor() - 2.0) as usize;
    let right = width.min((region.right.min(context.clip.right).ceil() + 2.0) as usize);
    let bottom = height.min((region.bottom.min(context.clip.bottom).ceil() + 2.0) as usize);
    if left >= right || top >= bottom || (right - left) * (bottom - top) >= width * height {
        return FrameUpdate::Full;
    }
    FrameUpdate::Region {
        left,
        top,
        right,
        bottom,
    }
}

#[derive(Clone, Copy)]
struct PaintContext {
    scale: f32,
    dx: f32,
    dy: f32,
    clip: Rect,
    rotated: bool,
}

impl PaintContext {
    /// 只回放公共前缀中的裁剪和变换，复杂旋转内部保守回退到整帧绘制。
    fn at(prefix: &[Command], width: usize, height: usize, scale: f32) -> Option<Self> {
        let mut state = Self {
            scale,
            dx: 0.0,
            dy: 0.0,
            clip: Rect::from_wh(width as f32, height as f32),
            rotated: false,
        };
        let mut stack = Vec::new();
        for (index, command) in prefix.iter().enumerate() {
            match command {
                Command::PushClip(bounds) | Command::PushRoundedClip { bounds, .. } => {
                    stack.push(state);
                    let rect = state.map(logical_rect(*bounds));
                    state.clip = Rect::new(
                        state.clip.left.max(rect.left),
                        state.clip.top.max(rect.top),
                        state.clip.right.min(rect.right),
                        state.clip.bottom.min(rect.bottom),
                    );
                }
                Command::PushScale { scale } => {
                    stack.push(state);
                    state.scale *= scale;
                }
                Command::PushTranslation { x, y } => {
                    stack.push(state);
                    state.dx += state.scale * x;
                    state.dy += state.scale * y;
                }
                Command::PushRotation { .. } => {
                    stack.push(state);
                    state.rotated = true;
                }
                Command::PopTransform | Command::PopClip => state = stack.pop()?,
                Command::PngImage {
                    fallback_commands, ..
                } if *fallback_commands > prefix.len() - index - 1 => return None,
                _ => {}
            }
        }
        (!state.rotated && state.scale.is_finite() && state.scale > 0.0).then_some(state)
    }

    fn map(self, rect: Rect) -> Rect {
        Rect::new(
            self.dx + self.scale * rect.left,
            self.dy + self.scale * rect.top,
            self.dx + self.scale * rect.right,
            self.dy + self.scale * rect.bottom,
        )
    }
}

fn logical_rect(bounds: Bounds) -> Rect {
    Rect::from_xywh(bounds.x, bounds.y, bounds.width, bounds.height)
}
