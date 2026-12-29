/*! Windows 与 Android 同用的保留帧。仅在上一帧的像素和命令均有效时复用。 */

use std::{error::Error, mem::size_of_val};

use minecraftui_runtime::{Bounds, Command};
use skia_safe::Rect;

use crate::{MAX_FRAME_BYTES, Renderer};

/* 防止极长文本或大量纹理被上一帧命令持续引用。 */
/** 保留上一帧命令时允许间接持有的资源字节预算。 */
const MAX_COMMAND_BYTES: usize = 4 * 1024 * 1024;

/** 绘制后需要更新的物理像素范围。不能证明局部更新正确时回退整帧。 */
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum FrameUpdate {
    /** 需要替换整幅目标像素。 */
    Full,
    /** 上一帧像素可以直接复用。 */
    Unchanged,
    /** 已裁到目标表面，右、下边界为开区间。 */
    Region {
        /** 包含在更新范围中的左侧像素坐标。 */
        left: usize,
        /** 包含在更新范围中的顶部像素坐标。 */
        top: usize,
        /** 水平结束坐标，不含该列。 */
        right: usize,
        /** 垂直结束坐标，不含该行。 */
        bottom: usize,
    },
    /** 分散的更新区域。宿主可以分别提交各矩形。 */
    Regions(/** 已裁剪并合并的离散变化区域。 */ DamageAreas),
}

/** 裁到物理像素范围的半开矩形，包含抗锯齿外沿。 */
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DamageRect {
    /** 包含在更新范围中的左侧像素坐标。 */
    pub left: u32,
    /** 包含在更新范围中的顶部像素坐标。 */
    pub top: u32,
    /** 水平结束坐标，不含该列。 */
    pub right: u32,
    /** 垂直结束坐标，不含该行。 */
    pub bottom: u32,
}

impl DamageRect {
    /** 生成能完全覆盖两个半开矩形的最小外接矩形。 */
    fn union(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    /** 用加宽的整数计算区域所占像素数。 */
    fn area(self) -> u64 {
        u64::from(self.right - self.left) * u64::from(self.bottom - self.top)
    }
}

/** 小范围变化直接用定长数组记录，达到上限后回退整帧。 */
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DamageAreas {
    /** 固定容量的局部更新矩形存储。 */
    rects: [DamageRect; 8],
    /** 当前已写入的有效矩形数。 */
    len: usize,
}

impl DamageAreas {
    /** 只借用已经登记的有效更新矩形。 */
    pub fn as_slice(&self) -> &[DamageRect] {
        &self.rects[..self.len]
    }

    /** 并集额外占用不超过四分之一时合并，重新检查可能相连的其他区域。 */
    fn add(&mut self, mut incoming: DamageRect) -> Option<()> {
        if incoming.left >= incoming.right || incoming.top >= incoming.bottom {
            return Some(());
        }
        let mut index = 0;
        while index < self.len {
            let other = self.rects[index];
            let union = incoming.union(other);
            if 4 * union.area() <= 5 * (incoming.area() + other.area()) {
                self.len -= 1;
                self.rects[index] = self.rects[self.len];
                incoming = union;
                index = 0;
            } else {
                index += 1
            }
        }
        *self.rects.get_mut(self.len)? = incoming;
        self.len += 1;
        Some(())
    }

    /** 按总面积决定使用单区域、多区域还是整帧更新。 */
    fn finish(self, width: usize, height: usize) -> FrameUpdate {
        let pixels = self.as_slice().iter().map(|rect| rect.area()).sum::<u64>();
        if self.len == 0 || pixels * 4 >= 3 * (width * height) as u64 {
            return FrameUpdate::Full;
        }
        if self.len == 1 {
            let DamageRect {
                left,
                top,
                right,
                bottom,
            } = self.rects[0];
            return FrameUpdate::Region {
                left: left as usize,
                top: top as usize,
                right: right as usize,
                bottom: bottom as usize,
            };
        }
        FrameUpdate::Regions(self)
    }
}

impl FrameUpdate {
    /** 整帧与无变化时不提供局部区域，调用方先按枚举判断是否需要复制。 */
    pub fn rectangles(&self) -> impl Iterator<Item = DamageRect> + '_ {
        let single = match *self {
            Self::Region {
                left,
                top,
                right,
                bottom,
            } => Some(DamageRect {
                left: left as u32,
                top: top as u32,
                right: right as u32,
                bottom: bottom as u32,
            }),
            _ => None,
        };
        let multiple = match self {
            Self::Regions(areas) => areas.as_slice(),
            _ => &[],
        };
        single.into_iter().chain(multiple.iter().copied())
    }
}

/** 一份可持久复用的 RGBA 缓冲。切换窗口时应创建新实例。 */
#[derive(Default)]
pub struct RetainedFrame {
    /** 绑定设备绘制目标与本份保留帧的唯一身份。 */
    owner: std::sync::Arc<()>,
    /** 上一次成功执行得到的连续 RGBA 像素存储。 */
    pixels: Vec<u8>,
    /** 最近成功绘制的宽高和缩放，失效时强制完整重建。 */
    viewport: Option<(usize, usize, f32)>,
    /** 用于判断变化范围的上一批有效绘制命令。 */
    previous: Vec<Command>,
}

impl RetainedFrame {
    /** 只读借用当前保留的 RGBA 像素，调用方按实际更新范围提交。 */
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /** 检查帧规格并比较命令，成功后更新保留像素并返回实际变化范围。 */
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

        /* 调整尺寸或绘制失败后禁止将旧命令与部分更新的像素配对。 */
        self.viewport = None;
        if bytes > self.pixels.len() {
            self.pixels.try_reserve_exact(bytes - self.pixels.len())?;
        }
        self.pixels.resize(bytes, 0);
        if self.pixels.capacity() > bytes.saturating_mul(2) {
            self.pixels.shrink_to_fit();
        }
        let target = crate::FrameTarget::new(
            &mut self.pixels,
            width,
            height,
            row_bytes,
            update,
            Some(&self.owner),
        );
        let update = renderer.draw_frame(commands, target, scale)?.update;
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

/** 判断这批命令及其引用的资源是否适合跨帧保留。 */
fn cacheable(commands: &[Command]) -> bool {
    let mut pixels = std::collections::HashSet::new();
    let mut raster_bytes = |data: &[u8]| {
        if pixels.insert(data.as_ptr()) {
            data.len()
        } else {
            0
        }
    };
    let mut bytes = size_of_val(commands);
    for command in commands {
        let payload = match command {
            Command::Text { text, .. }
            | Command::StyledText { text, .. }
            | Command::CenteredText { text, .. }
            | Command::LabelText { text, .. } => text.len(),
            Command::Paragraph { block, .. } => block
                .spans
                .iter()
                .map(|span| span.text.len() + std::mem::size_of_val(span))
                .sum(),
            Command::FormattedText { runs, .. } => {
                size_of_val(&**runs) + runs.iter().map(|run| run.text.len()).sum::<usize>()
            }
            Command::TexturedQuads { texture, quads } => {
                raster_bytes(texture.pixels()) + size_of_val(&**quads)
            }
            Command::Image { image, .. } => raster_bytes(image.pixels()),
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

/** 比较新旧命令并合并受影响区域，无法确定边界时要求全量绘制。 */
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
    changed_areas(
        &previous[..prefix],
        before,
        after,
        suffix,
        width,
        height,
        scale,
    )
    .map_or(FrameUpdate::Full, |damage| damage.finish(width, height))
}

/** 分别回放旧、新命令栈。不同的平移、透明度或裁剪会使范围内相同的绘制也失效。
只有两边都退出变化的作用域后，才允许跳过不变的后缀。 */
fn changed_areas<'a>(
    prefix: &[Command],
    before: &'a [Command],
    after: &'a [Command],
    suffix: usize,
    width: usize,
    height: usize,
    scale: f32,
) -> Option<DamageAreas> {
    let mut damage = DamageAreas::default();
    let mut old = PaintCursor::new(width, height, scale);
    for command in prefix {
        old.advance(command)?;
    }
    let mut new = old.clone();
    let mut shared_depth = old.stack.len();
    let span = before.len().max(after.len()) - suffix;
    for index in 0..span + suffix {
        let shared = old.stack.len() == shared_depth && new.stack.len() == shared_depth;
        if shared && index >= span {
            break;
        }
        /* 中间长度不同时留出空位，让后缀继续按原来的对应关系比较。 */
        let at = |commands: &'a [Command]| {
            if index < span {
                commands[..commands.len() - suffix].get(index)
            } else {
                commands.get(commands.len() - suffix + (index - span))
            }
        };
        let pair = (at(before), at(after));
        let unchanged = shared && pair.0 == pair.1;
        for (cursor, command) in [(&mut old, pair.0), (&mut new, pair.1)] {
            let Some(command) = command else {
                continue;
            };
            if cursor.advance(command)? && !unchanged {
                cursor.state.record(&mut damage, command, width, height)?;
            }
        }
        shared_depth = if unchanged {
            old.stack.len()
        } else {
            shared_depth.min(old.stack.len()).min(new.stack.len())
        };
    }
    Some(damage)
}

/** 追踪绘制命令中影响重绘区域的坐标变换和裁剪。 */
#[derive(Clone, Copy)]
struct PaintContext {
    /** 当前逻辑坐标到物理像素的缩放倍率。 */
    scale: f32,
    /** 累计水平位移。 */
    dx: f32,
    /** 累计垂直位移。 */
    dy: f32,
    /** 上层裁剪后仍可绘制的物理范围。 */
    clip: Rect,
    /** 当前变换中是否包含无法精确推导的旋转。 */
    rotated: bool,
    /** 是否需要反向映射横坐标。 */
    mirrored: bool,
}

/** 每个命令最多前进一次。遇到不能可靠界定的绘制时让调用方改用整帧。 */
#[derive(Clone)]
struct PaintCursor {
    /** 游标当前的坐标和裁剪状态。 */
    state: PaintContext,
    /** 进入裁剪或变换前的上层状态。 */
    stack: Vec<PaintContext>,
    /** 当前图片后仍需跨过的备用命令数量。 */
    fallback: usize,
}

impl PaintCursor {
    /** 按完整目标尺寸和初始缩放建立命令遍历状态。 */
    fn new(width: usize, height: usize, scale: f32) -> Self {
        Self {
            state: PaintContext {
                scale,
                dx: 0.,
                dy: 0.,
                clip: Rect::from_wh(width as f32, height as f32),
                rotated: false,
                mirrored: false,
            },
            stack: Vec::new(),
            fallback: 0,
        }
    }

    /** 返回 true 表示当前命令直接产生像素。图片回退段只能包含独立绘制。 */
    fn advance(&mut self, command: &Command) -> Option<bool> {
        let mut state = self.state;
        match command {
            Command::PushClip(bounds) | Command::PushRoundedClip { bounds, .. } => {
                self.stack.push(state);
                let rect = if state.rotated {
                    state.clip
                } else {
                    state.map(logical_rect(*bounds))
                };
                state.clip = Rect::new(
                    state.clip.left.max(rect.left),
                    state.clip.top.max(rect.top),
                    state.clip.right.min(rect.right),
                    state.clip.bottom.min(rect.bottom),
                );
            }
            Command::PushScale { scale } => {
                self.stack.push(state);
                state.scale *= scale;
            }
            Command::PushMirrorX { center_x } => {
                self.stack.push(state);
                let offset = 2. * center_x;
                if offset.is_finite() {
                    state.dx += state.scale_x() * offset;
                    state.mirrored = !state.mirrored;
                }
            }
            Command::PushTranslation { x, y } => {
                self.stack.push(state);
                state.dx += state.scale_x() * x;
                state.dy += state.scale * y;
            }
            Command::PushRotation { .. } => {
                self.stack.push(state);
                state.rotated = true;
            }
            Command::PopTransform | Command::PopClip => state = self.stack.pop()?,
            Command::PngImage {
                fallback_commands, ..
            } => {
                if self.fallback > 0 {
                    return None;
                }
                self.fallback = *fallback_commands;
                return Some(true);
            }
            _ => {
                self.fallback = self.fallback.saturating_sub(1);
                return Some(true);
            }
        }
        if self.fallback > 0 || !state.scale.is_finite() || state.scale <= 0. {
            return None;
        }
        self.state = state;
        Some(false)
    }
}

impl PaintContext {
    /** 把命令可能影响的范围登记到本次变化集合。 */
    fn record(
        self,
        damage: &mut DamageAreas,
        command: &Command,
        width: usize,
        height: usize,
    ) -> Option<()> {
        let bounds = if self.rotated {
            self.clip
        } else {
            self.bounds(command)?
        };
        if !bounds.is_finite() || !self.clip.is_finite() {
            return None;
        }
        /* 每个命令分别处理新旧位置和外沿。相隔很远的滑块不应更新它们之间的背景。 */
        damage.add(DamageRect {
            left: (bounds.left.max(self.clip.left).floor() - 2.) as u32,
            top: (bounds.top.max(self.clip.top).floor() - 2.) as u32,
            right: (width as u32).min((bounds.right.min(self.clip.right).ceil() + 2.) as u32),
            bottom: (height as u32).min((bounds.bottom.min(self.clip.bottom).ceil() + 2.) as u32),
        })
    }

    /** 求得指定指令的保守图形边界。 */
    fn bounds(self, command: &Command) -> Option<Rect> {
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
            Command::PngImage {
                bounds,
                fallback_commands: 0,
                ..
            }
            | Command::RoundedRect { bounds, .. }
            | Command::Paragraph { bounds, .. }
            | Command::Image { bounds, .. }
            | Command::IconPixels { bounds, .. }
            | Command::IconPng { bounds, .. }
            | Command::IconPath { bounds, .. } => logical_rect(*bounds),
            /* 字形边缘和纹理可能超出逻辑内容框，以祖先裁剪范围为准。 */
            Command::Text { .. }
            | Command::StyledText { .. }
            | Command::LabelText { .. }
            | Command::CenteredText { .. }
            | Command::FormattedText { .. }
            | Command::TexturedQuads { .. } => {
                return Some(self.clip);
            }
            /* 裁剪栈、变换或图片回退规则变化可能影响后续命令。 */
            _ => return None,
        };
        Some(self.map(bounds))
    }

    /** 按镜像状态取得有符号的水平倍率。 */
    fn scale_x(self) -> f32 {
        if self.mirrored {
            -self.scale
        } else {
            self.scale
        }
    }

    /** 将本地矩形变换到设备像素坐标。 */
    fn map(self, rect: Rect) -> Rect {
        let (left, right) = if self.mirrored {
            (rect.right, rect.left)
        } else {
            (rect.left, rect.right)
        };
        Rect::new(
            self.dx + self.scale_x() * left,
            self.dy + self.scale * rect.top,
            self.dx + self.scale_x() * right,
            self.dy + self.scale * rect.bottom,
        )
    }
}

/** 从逻辑矩形推导保守覆盖范围。 */
fn logical_rect(bounds: Bounds) -> Rect {
    Rect::from_xywh(bounds.x, bounds.y, bounds.width, bounds.height)
}
