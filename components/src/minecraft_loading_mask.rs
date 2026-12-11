//! 用原生像素环和文字覆盖应用视口。

use std::rc::Rc;

use minecraftui_core::{
    Binding, Component, ComponentContext, Element, Label, Layout, Node, Signal,
};

use crate::minecraft_overlay::MinecraftOverlay;
use crate::minecraft_spinner::MinecraftSpinner;
use crate::oreui_colors::BACKGROUND;

const DIAMETER: f32 = 60.0;
const GAP: f32 = 14.0;
const FONT_SIZE: f32 = 20.0;
const LABEL_HEIGHT: f32 = 24.0;

/// 加载时阻止操作，遮罩关闭后继续显示原先的应用内容。
pub struct MinecraftLoadingMask {
    open: Signal<bool>,
    viewport: Binding<(f32, f32)>,
    text: Binding<String>,
    animated: Binding<bool>,
    base: Option<Rc<dyn Fn() -> Vec<Node>>>,
}

impl MinecraftLoadingMask {
    /// 使用开关信号和绑定的根视口逻辑尺寸创建遮罩。
    pub fn new(open: Signal<bool>, viewport: impl Into<Binding<(f32, f32)>>) -> Self {
        Self {
            open,
            viewport: viewport.into(),
            text: "Loading…".into(),
            animated: true.into(),
            base: None,
        }
    }

    /// 设置显示文案，可直接绑定应用语言。
    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = text.into();
        self
    }

    /// 设置加载环是否转动，静止时保留像素环。
    pub fn animated(mut self, animated: impl Into<Binding<bool>>) -> Self {
        self.animated = animated.into();
        self
    }

    /// 声明被遮罩覆盖的应用内容。
    pub fn base(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.base = Some(Rc::new(compose));
        self
    }
}

impl Component for MinecraftLoadingMask {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let (width, _) = self.viewport.get();
        let animated = self.animated.clone();
        let text = self.text.clone();
        let base = self.base.clone();
        MinecraftOverlay::new(self.open.clone(), self.viewport.clone())
            .surface_size(width, DIAMETER + GAP + LABEL_HEIGHT)
            .close_on_overlay(false)
            .close_on_escape(false)
            .scrim(BACKGROUND)
            .base(move || base.as_ref().map_or_else(Vec::new, |compose| compose()))
            .content(move || {
                let spinner = MinecraftSpinner::new()
                    .diameter(DIAMETER)
                    .animated(animated.clone());
                let label = LoadingLabel(text.clone());
                let label_layout = Layout {
                    height: Some(LABEL_HEIGHT),
                    ..Layout::default()
                };
                let nodes = vec![
                    Node::component("spinner", Layout::default(), spinner),
                    Node::component("label", label_layout, label),
                ];
                vec![Node::column("loading", Layout::default(), GAP, nodes)]
            })
            .render(cx)
    }
}

struct LoadingLabel(Binding<String>);

impl Component for LoadingLabel {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Label::new(self.0.clone(), FONT_SIZE, 0xffffffff)
            .centered()
            .into()
    }
}
