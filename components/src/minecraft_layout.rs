//! 在同一个场景中停靠应用栏、侧区和页面主体。

use std::rc::Rc;

use minecraftui_core::{Binding, Component, ComponentContext, Element, Layout, Node, Rect, Signal};

use crate::{
    minecraft_app::ShellSlot,
    minecraft_appbar::{MinecraftAppbar, MinecraftAppbarPosition},
    minecraft_main::MinecraftMain,
    oreui_colors::BACKGROUND,
    oreui_theme::MinecraftTheme,
};

/// 用子布局组织顶部、底部、侧栏和中间的主内容。
#[derive(Default)]
pub struct MinecraftLayout {
    top: Option<ShellSlot>,
    bottom: Option<ShellSlot>,
    start: Option<ShellSlot>,
    end: Option<ShellSlot>,
    content: Option<ShellSlot>,
    start_width: Option<f32>,
    end_width: Option<f32>,
    top_height: Option<f32>,
    bottom_height: Option<f32>,
    viewport_height: Option<Binding<f32>>,
    scroll_offset: Option<Signal<f32>>,
    appbars: Vec<(String, MinecraftAppbar)>,
}

impl MinecraftLayout {
    /// 创建没有任何停靠区域的布局。
    pub fn new() -> Self {
        Self::default()
    }

    /// 声明布局顶部的额外区域。
    pub fn top(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.top = Some(Rc::new(compose));
        self
    }

    /// 声明布局底部的额外区域。
    pub fn bottom(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.bottom = Some(Rc::new(compose));
        self
    }

    /// 声明主内容左侧的区域。
    pub fn start(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.start = Some(Rc::new(compose));
        self
    }

    /// 声明主内容右侧的区域。
    pub fn end(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.end = Some(Rc::new(compose));
        self
    }

    /// 设置左侧区域宽度，默认 220 逻辑像素。
    pub fn start_width(mut self, width: f32) -> Self {
        self.start_width = Some(length(width));
        self
    }

    /// 设置右侧区域宽度，默认 220 逻辑像素。
    pub fn end_width(mut self, width: f32) -> Self {
        self.end_width = Some(length(width));
        self
    }

    /// 设置普通顶部区域占用的高度。限制主体高度时应同时指定。
    pub fn top_height(mut self, height: f32) -> Self {
        self.top_height = Some(length(height));
        self
    }

    /// 设置普通底部区域占用的高度。限制主体高度时应同时指定。
    pub fn bottom_height(mut self, height: f32) -> Self {
        self.bottom_height = Some(length(height));
        self
    }

    /// 设置当前视口高度，主体使用扣除停靠区域后的空间独立滚动。
    pub fn viewport_height(mut self, height: impl Into<Binding<f32>>) -> Self {
        self.viewport_height = Some(height.into());
        self
    }

    /// 控制主内容滚动位置，侧区的滚动位置独立。
    pub fn bind_scroll_offset(mut self, offset: Signal<f32>) -> Self {
        self.scroll_offset = Some(offset);
        self
    }

    /// 声明布局管理的一条应用栏，位置和顺序来自该栏自身。
    pub fn appbar(mut self, id: impl Into<String>, appbar: MinecraftAppbar) -> Self {
        let id = id.into();
        assert!(
            self.appbars.iter().all(|(existing, _)| *existing != id),
            "应用栏 ID 重复：{id:?}"
        );
        self.appbars.push((id, appbar));
        self
    }

    /// 声明中间主内容。
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    fn center(&self, height: Option<f32>) -> Node {
        let mut columns = Vec::with_capacity(3);
        if let Some(slot) = &self.start {
            columns.push(side("start", self.start_width, height, slot()));
        }
        let mut main = MinecraftMain::new();
        if let Some(slot) = &self.content {
            let slot = slot.clone();
            main = main.content(move || slot());
        }
        if let Some(height) = height {
            main = main.scroll_height(height);
        }
        if let Some(offset) = &self.scroll_offset {
            main = main.bind_scroll_offset(offset.clone());
        }
        columns.push(Node::component("main", Layout::default(), main));
        if let Some(slot) = &self.end {
            columns.push(side("end", self.end_width, height, slot()));
        }
        Node::row("body", Layout::default(), 0.0, columns)
    }
}

impl Component for MinecraftLayout {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let mut appbars: Vec<_> = self.appbars.iter().collect();
        appbars.sort_by_key(|(_, appbar)| appbar.layout_order());
        let height = self.viewport_height.as_ref().map(|height| {
            let bars: f32 = appbars.iter().map(|(_, bar)| bar.layout_height()).sum();
            let top = self.top.as_ref().and(self.top_height).unwrap_or_default();
            let bottom = self
                .bottom
                .as_ref()
                .and(self.bottom_height)
                .unwrap_or_default();
            (length(height.get()) - bars - top - bottom).max(0.0)
        });
        let mut children = Vec::with_capacity(appbars.len() + 3);
        for (id, appbar) in &appbars {
            if appbar.is_fixed() && appbar.layout_position() == MinecraftAppbarPosition::Top {
                children.push(appbar.clone().into_node(id.as_str(), Layout::default()));
            }
        }
        if let Some(slot) = &self.top {
            children.push(band("top", self.top_height, slot()));
        }
        for (id, appbar) in &appbars {
            if !appbar.is_fixed() && appbar.layout_position() == MinecraftAppbarPosition::Top {
                children.push(appbar.clone().into_node(id.as_str(), Layout::default()));
            }
        }
        children.push(self.center(height));
        for (id, appbar) in appbars {
            if appbar.layout_position() == MinecraftAppbarPosition::Bottom {
                children.push(appbar.clone().into_node(id.as_str(), Layout::default()));
            }
        }
        if let Some(slot) = &self.bottom {
            children.push(band("bottom", self.bottom_height, slot()));
        }
        let background = cx
            .inherited::<MinecraftTheme>()
            .map_or(BACKGROUND, |theme| theme.background);
        Element::new(Rect::new(0.0).with_fill(background)).with_children(0.0, children)
    }
}

fn band(id: &str, height: Option<f32>, children: Vec<Node>) -> Node {
    Node::column(
        id,
        Layout {
            height,
            ..Layout::default()
        },
        0.0,
        children,
    )
}

fn side(id: &str, width: Option<f32>, height: Option<f32>, children: Vec<Node>) -> Node {
    Node::column(
        id,
        Layout {
            width: Some(width.unwrap_or(220.0)),
            height,
            ..Layout::default()
        },
        0.0,
        children,
    )
}

fn length(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}
