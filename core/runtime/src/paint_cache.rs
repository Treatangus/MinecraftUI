/*! 挂载图元只保留最近一次有效的绘制结果。命中时仍把信号依赖交给外层帧。 */
use crate::{Bounds, Command, Control, FrameObserver, Insets, VisualState};
use std::cell::{Cell, RefCell};

/** 单次场景绘制的命令复用计数，统计可见图元，不统计后端的纹理缓存。 */
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct PaintStats {
    /** 本帧复用上次命令的图元数量。 */
    pub reused: usize,
    /** 本帧重新生成命令的图元数量。 */
    pub recorded: usize,
    /** 复制给本帧的已缓存命令总数。 */
    pub reused_commands: usize,
}

/** 为单个图元设置上限，避免在场景和后端同时长期保留大型命令序列。 */
const MAX_COMMANDS: usize = 256;

/** 决定一组已录制命令是否适用于当前绘制的输入。 */
#[derive(Clone, Copy, PartialEq)]
struct PaintKey {
    /** 上次录制使用的绘制范围。 */
    bounds: Bounds,
    /** 上次传给控件的可选内边距。 */
    padding: Option<Insets>,
    /** 录制时的交互与外框状态。 */
    state: VisualState,
}

/** 一次绘制的可复用输入、命令和依赖。 */
#[derive(Default)]
struct Entry {
    /** 录制所依据的几何、留白和视觉状态。 */
    key: Option<PaintKey>,
    /** 本控件上一次完整录制的命令。 */
    commands: Vec<Command>,
    /** 仅跟踪录制阶段实际读取的响应式来源。 */
    observer: FrameObserver,
}

/** 未绘制或不可缓存的节点无需分配命令缓冲区。 */
#[derive(Default)]
pub(crate) struct PaintCache(/** 按需分配的单实例绘制记录。 */ RefCell<Option<Box<Entry>>>);

impl PaintCache {
    /** 输入、动画和控件更新可能改变内部非响应式状态。 */
    pub(crate) fn invalidate(&self) {
        if let Some(entry) = self.0.borrow_mut().as_mut() {
            entry.key = None;
        }
    }

    /** 卸下不可见图元引用的图像和信号。 */
    pub(crate) fn clear(&self) {
        self.0.borrow_mut().take();
    }

    /** 输入和依赖均未变化时复用命令，否则重新录制并更新统计。 */
    pub(crate) fn draw(
        &self,
        control: &dyn Control,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
        stats: &Cell<PaintStats>,
    ) {
        let paint = |out: &mut Vec<Command>| {
            if let Some(padding) = padding {
                control.paint_with_padding(bounds, padding, state, out)
            } else {
                control.paint(bounds, state, out)
            }
        };
        let mut counts = stats.get();
        if !control.cache_paint() {
            self.clear();
            paint(out);
            counts.recorded += 1;
            stats.set(counts);
            return;
        }
        let key = PaintKey {
            bounds,
            padding,
            state,
        };
        let mut slot = self.0.borrow_mut();
        let entry = slot.get_or_insert_with(Default::default);
        if entry.key == Some(key) && !entry.observer.is_dirty() {
            entry.observer.forward_reads();
            out.extend_from_slice(&entry.commands);
            counts.reused += 1;
            counts.reused_commands += entry.commands.len();
        } else {
            let start = out.len();
            entry.observer.track(|| paint(out));
            let recorded = &out[start..];
            counts.recorded += 1;
            if recorded.len() > MAX_COMMANDS {
                slot.take();
            } else {
                entry.commands.clear();
                entry.commands.extend_from_slice(recorded);
                entry.key = Some(key);
            }
        }
        stats.set(counts);
    }
}
