/*! 提供 Ore UI 应用背景和最外层的声明式内容。 */

use std::rc::Rc;

use minecraftui_runtime::{Binding, Component, ComponentContext, Element, Node, Rect};

use crate::{oreui_colors::BACKGROUND, oreui_theme::MinecraftTheme};

/** 应用树的背景容器。语言和默认配置由应用持有并绑定到子组件。 */
#[derive(Default)]
pub struct MinecraftApp {
    /** 背景填充色。 */
    background: Option<Binding<u32>>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 相邻内容之间的逻辑间距。 */
    gap: f32,
}

impl MinecraftApp {
    /** 创建默认 Ore UI 背景的应用容器。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 将应用背景设为固定颜色或响应式配色。 */
    pub fn background(mut self, background: impl Into<Binding<u32>>) -> Self {
        self.background = Some(background.into());
        self
    }

    /** 声明应用容器内的页面。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /** 设置直接子节点的纵向间距。 */
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
}

impl Component for MinecraftApp {
    /** 将应用容器的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let background = self.background.clone().unwrap_or_else(|| {
            context
                .inherited::<MinecraftTheme>()
                .map_or(BACKGROUND, |theme| theme.background)
                .into()
        });
        let children = self.content.as_ref().map_or_else(Vec::new, |slot| slot());
        Element::new(Rect::new(0.0).with_fill(background)).with_children(self.gap, children)
    }
}
