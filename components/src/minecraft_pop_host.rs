//! 接收并展示非阻塞弹出通知的队列与宿主。

use std::{cell::Cell, rc::Rc};

use minecraftui_core::{
    Component, ComponentContext, Element, Floating, FloatingAlign, FloatingPosition, FloatingSide,
    Layout, Node, Rect, Signal,
};

use crate::minecraft_snackbar::{MinecraftSnackbarVariant, Notice};

const DEFAULT_TIMEOUT: u64 = 3000;
const MAX_VISIBLE: usize = 5;

#[derive(Clone)]
struct Entry {
    id: u64,
    text: String,
    timeout: u64,
    variant: MinecraftSnackbarVariant,
    open: Signal<bool>,
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

/// 可在事件回调中克隆并提交通知，最新消息排在最上面。
#[derive(Clone)]
pub struct MinecraftPopQueue {
    sequence: Rc<Cell<u64>>,
    entries: Signal<Vec<Rc<Entry>>>,
}

impl Default for MinecraftPopQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl MinecraftPopQueue {
    pub fn new() -> Self {
        Self {
            sequence: Rc::new(Cell::new(0)),
            entries: Signal::new(Vec::new()),
        }
    }

    /// 最多保留五条可见消息，零毫秒使用默认的三秒。
    pub fn show(
        &self,
        message: impl Into<String>,
        timeout: u64,
        variant: MinecraftSnackbarVariant,
    ) -> u64 {
        let id = self.sequence.get().wrapping_add(1);
        self.sequence.set(id);
        let mut entries = self.entries.peek();
        entries.insert(
            0,
            Rc::new(Entry {
                id,
                text: message.into(),
                timeout: if timeout == 0 {
                    DEFAULT_TIMEOUT
                } else {
                    timeout
                },
                variant,
                open: Signal::new(true),
            }),
        );
        entries.truncate(MAX_VISIBLE);
        self.entries.set(entries);
        id
    }

    /// 关闭某条通知，完成退出动画后移出队列。
    pub fn dismiss(&self, id: u64) {
        if let Some(entry) = self.entries.peek().iter().find(|entry| entry.id == id) {
            entry.open.set(false);
        }
    }

    pub fn clear(&self) {
        self.entries.set(Vec::new());
    }

    fn remove(&self, id: u64) {
        let mut entries = self.entries.peek();
        entries.retain(|entry| entry.id != id);
        self.entries.set(entries);
    }
}

pub struct MinecraftPopHost {
    queue: MinecraftPopQueue,
    width: f32,
    elevation: u8,
}

impl MinecraftPopHost {
    pub fn new(queue: MinecraftPopQueue) -> Self {
        Self {
            queue,
            width: 360.0,
            elevation: 0,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.width = width;
        }
        self
    }

    /// 设置通知条外投影级别。默认为 0，最大为 24。
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }
}

impl Component for MinecraftPopHost {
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
                        text: entry.text.clone().into(),
                        variant: entry.variant,
                        visible: entry.open.clone(),
                        timeout: entry.timeout,
                        action: None,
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
