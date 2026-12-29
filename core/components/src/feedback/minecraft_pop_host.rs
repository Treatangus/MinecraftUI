/*! 接收并展示非阻塞弹出通知的队列与宿主。 */

use std::{cell::Cell, rc::Rc};

use minecraftui_runtime::{
    Component, ComponentContext, Element, Floating, FloatingAlign, FloatingPosition, FloatingSide,
    Layout, Node, Rect, Signal,
};

use crate::minecraft_snackbar::{MinecraftSnackbarVariant, Notice};

/** 未指定消息超时时间时的默认显示时长。 */
const DEFAULT_TIMEOUT: u64 = 3000;
/** 同时显示的弹出消息数上限。 */
const MAX_VISIBLE: usize = 5;

/** 同文案、同级别的未关闭通知如何处理。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftDuplicatePolicy {
    /** 允许相同消息并存。 */
    #[default]
    Allow,
    /** 忽略重复消息。 */
    Ignore,
    /** 合并计数，提升至顶部并重新计时。 */
    Merge,
}

/** 队列中一条带稳定编号的通知。 */
#[derive(Clone)]
struct Entry {
    /** 当前作用域内的稳定标识。 */
    id: u64,
    /** 当前显示的文字。 */
    text: String,
    /** 当前项目数量。 */
    count: u32,
    /** 自动消失前的停留时长，单位为毫秒。 */
    timeout: u64,
    /** 当前选用的外观预设。 */
    variant: MinecraftSnackbarVariant,
    /** 当前是否展开或显示。 */
    open: Signal<bool>,
}

impl PartialEq for Entry {
    /** 判断两个值的有效内容是否一致。 */
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

/** 可在事件回调中克隆并提交通知，最新消息排在最上面。 */
#[derive(Clone)]
pub struct MinecraftPopQueue {
    /** 下一条消息的编号来源。 */
    sequence: Rc<Cell<u64>>,
    /** 同时允许显示的数量上限。 */
    limit: Rc<Cell<usize>>,
    /** 遇到重复消息时采用的策略。 */
    duplicates: Rc<Cell<MinecraftDuplicatePolicy>>,
    /** 当前管理的条目集合。 */
    entries: Signal<Vec<Rc<Entry>>>,
}

impl Default for MinecraftPopQueue {
    /** 返回窗口消息队列的默认配置。 */
    fn default() -> Self {
        Self::new()
    }
}

impl MinecraftPopQueue {
    /** 创建窗口消息队列。 */
    pub fn new() -> Self {
        Self {
            sequence: Rc::new(Cell::new(0)),
            limit: Rc::new(Cell::new(MAX_VISIBLE)),
            duplicates: Rc::default(),
            entries: Signal::new(Vec::new()),
        }
    }

    /** 克隆的队列共享同一配置，减少上限时立即丢弃最旧的通知。 */
    pub fn max_visible(self, count: usize) -> Self {
        let n = count.max(1);
        self.limit.set(n);
        let mut entries = self.entries.peek();
        if entries.len() > n {
            entries.truncate(n);
            self.entries.set(entries);
        }
        self
    }
    /** 选择重复通知的合并或排队策略。 */
    pub fn duplicate_policy(self, policy: MinecraftDuplicatePolicy) -> Self {
        self.duplicates.set(policy);
        self
    }

    /** 默认最多五条可见消息，零毫秒使用默认的三秒。 */
    pub fn show(
        &self,
        message: impl Into<String>,
        timeout: u64,
        variant: MinecraftSnackbarVariant,
    ) -> u64 {
        let mut entries = self.entries.peek();
        let text = message.into();
        let mut count = 1;
        if self.duplicates.get() != MinecraftDuplicatePolicy::Allow
            && let Some(index) = entries
                .iter()
                .position(|e| e.open.peek() && e.text == text && e.variant == variant)
        {
            if self.duplicates.get() == MinecraftDuplicatePolicy::Ignore {
                return entries[index].id;
            }
            count = entries.remove(index).count.saturating_add(1);
        }
        let id = self.sequence.get().wrapping_add(1);
        self.sequence.set(id);
        entries.insert(
            0,
            Rc::new(Entry {
                id,
                text,
                count,
                timeout: if timeout == 0 {
                    DEFAULT_TIMEOUT
                } else {
                    timeout
                },
                variant,
                open: Signal::new(true),
            }),
        );
        entries.truncate(self.limit.get());
        self.entries.set(entries);
        id
    }

    /** 关闭某条通知，完成退出动画后移出队列。 */
    pub fn dismiss(&self, id: u64) {
        if let Some(entry) = self.entries.peek().iter().find(|entry| entry.id == id) {
            entry.open.set(false);
        }
    }

    /** 清空通知队列。 */
    pub fn clear(&self) {
        self.entries.set(Vec::new());
    }

    /** 从队列中移除指定消息。 */
    fn remove(&self, id: u64) {
        let mut entries = self.entries.peek();
        entries.retain(|entry| entry.id != id);
        self.entries.set(entries);
    }
}

/** 观察指定的通知队列，在当前视口内展示临时消息。 */
pub struct MinecraftPopHost {
    /** 与当前通知宿主相连的消息队列。 */
    queue: MinecraftPopQueue,
    /** 布局使用的逻辑宽度。 */
    width: f32,
    /** 表面的立体边缘高度。 */
    elevation: u8,
}

impl MinecraftPopHost {
    /** 为指定消息队列创建通知宿主。 */
    pub fn new(queue: MinecraftPopQueue) -> Self {
        Self {
            queue,
            width: 360.0,
            elevation: 0,
        }
    }

    /** 指定分配给当前内容的宽度。 */
    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.width = width;
        }
        self
    }

    /** 限制同时显示的通知数量。 */
    pub fn max_visible(mut self, count: usize) -> Self {
        self.queue = self.queue.max_visible(count);
        self
    }
    /** 选择重复通知的合并或排队策略。 */
    pub fn duplicate_policy(mut self, policy: MinecraftDuplicatePolicy) -> Self {
        self.queue = self.queue.duplicate_policy(policy);
        self
    }

    /** 设置通知条外投影级别。默认为 0，最大为 24。 */
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }
}

impl Component for MinecraftPopHost {
    /** 将通知宿主的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let messages: Vec<_> = self
            .queue
            .entries
            .get()
            .into_iter()
            .map(|entry| {
                let queue = self.queue.clone();
                let id = entry.id;
                let open = entry.open.clone();
                Node::component(
                    id.to_string(),
                    Layout::default(),
                    Notice {
                        text: if entry.count > 1 {
                            format!("{} ×{}", entry.text, entry.count)
                        } else {
                            entry.text.clone()
                        }
                        .into(),
                        variant: entry.variant,
                        visible: entry.open.clone(),
                        timeout: entry.timeout,
                        action: None,
                        dismiss: None,
                        on_expire: Rc::new(move || {
                            open.set(false);
                        }),
                        on_finished: Rc::new(move || queue.remove(id)),
                        top: true,
                        compact: true,
                        elevation: self.elevation,
                    },
                )
            })
            .collect();
        let popup = (!messages.is_empty()).then(|| {
            Node::column(
                "messages",
                Layout {
                    width: Some(self.width),
                    ..Layout::default()
                },
                8.0,
                messages,
            )
        });
        let position = FloatingPosition::new(FloatingSide::Top, FloatingAlign::Center, 24.0);
        Element::from(Rect::new(0.0)).with_children(
            0.0,
            vec![Node::floating(
                "pop-host",
                Layout::default(),
                Floating::new(position),
                None,
                popup,
            )],
        )
    }
}

/** 验证消息队列容量与重复消息合并规则。 */
#[cfg(test)]
mod tests {
    use super::*;
    /** 检查队列限制容量并只合并同类型的重复消息。 */
    #[test]
    fn queue_limits_and_coalesces_without_mixing_variants() {
        let queue = MinecraftPopQueue::new()
            .max_visible(2)
            .duplicate_policy(MinecraftDuplicatePolicy::Merge);
        let show = |message| queue.show(message, 250, MinecraftSnackbarVariant::Info);
        let first = show("Saved");
        let next = show("Saved");
        assert_ne!(first, next);
        assert_eq!(queue.entries.peek().len(), 1);
        assert_eq!(queue.entries.peek()[0].count, 2);
        queue.show("Saved", 240, MinecraftSnackbarVariant::Warning);
        assert_eq!(queue.entries.peek().len(), 2);
        show("Third");
        assert_eq!(queue.entries.peek().len(), 2);
        let queue = queue.duplicate_policy(MinecraftDuplicatePolicy::Ignore);
        let a = queue.show("Fourth", 100, MinecraftSnackbarVariant::Success);
        assert_eq!(
            a,
            queue.show("Fourth", 100, MinecraftSnackbarVariant::Success)
        );
        queue.dismiss(a);
        assert_ne!(
            a,
            queue.show("Fourth", 100, MinecraftSnackbarVariant::Success)
        );
    }
}
