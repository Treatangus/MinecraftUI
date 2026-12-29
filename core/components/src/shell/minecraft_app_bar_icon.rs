/*! 浅色工具栏中的方形图标操作。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{Binding, Component, ComponentContext, Element, Layout, Length, Node};

use crate::minecraft_app_bar_button::{
    AppBarActionHeight, action_element, action_icon, action_node, action_text,
};
use crate::oreui_size::valid_icon_size;

/** 只显示图标的应用栏按钮，可由指针或键盘激活。 */
#[derive(Clone, Default)]
pub struct MinecraftAppBarIcon {
    /** 用于展示的图标资源。 */
    icon: Option<Binding<String>>,
    /** 图标的逻辑边长。 */
    icon_size: Option<f32>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Option<Binding<bool>>,
    /** 提示文本。 */
    tip: Option<Binding<String>>,
    /** 一次有效激活调用的处理函数。 */
    on_activate: Option<crate::ActivationHandler>,
    /** 逻辑高度，供测量与绘制使用。 */
    height: Option<f32>,
}

impl MinecraftAppBarIcon {
    /** 创建默认方形图标操作。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 按资源名设置图标。 */
    pub fn icon(mut self, icon: impl Into<Binding<String>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /** 图标在工具栏操作区内等比居中，默认边长为 24。 */
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).or(self.icon_size);
        self
    }

    /** 禁用输入和点击音效。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = Some(disabled.into());
        self
    }

    /** 指针悬停或键盘聚焦时显示的提示。 */
    pub fn tip(mut self, tip: impl Into<Binding<String>>) -> Self {
        self.tip = Some(tip.into());
        self
    }

    /** 读取当前提示文案。 */
    pub fn tooltip(&self) -> Option<String> {
        self.tip.as_ref().map(Binding::get)
    }

    /** 注册成功激活后执行的回调。 */
    pub fn on_activate(
        mut self,
        callback: impl FnMut(minecraftui_runtime::InputSource) + 'static,
    ) -> Self {
        self.on_activate = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 复用应用栏已注册的操作回调。 */
    pub(crate) fn with_action(mut self, callback: crate::ActivationHandler) -> Self {
        self.on_activate = Some(callback);
        self
    }

    /** 使用与高度相同的默认宽度声明节点。 */
    pub fn into_node(mut self, id: impl Into<String>, mut layout: Layout) -> Node {
        self.height = layout
            .height
            .filter(|height| height.is_finite() && *height >= 0.0);
        /* 组件挂载后才能取得顶栏实际高度，显式宽度和百分比声明优先。 */
        if layout.width.is_none() && layout.width_rule.is_none() {
            layout.width_rule = Some(Length::Auto);
        }
        let (tip, disabled) = (self.tip.clone(), self.disabled.clone());
        action_node(id, layout, self, tip, disabled)
    }
}

impl Component for MinecraftAppBarIcon {
    /** 将顶栏图标按钮的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let height = AppBarActionHeight::resolve(context, self.height);
        let disabled = self.disabled.clone().unwrap_or_else(|| false.into());
        let children = self.icon.as_ref().map(|icon| {
            action_icon(
                icon.clone(),
                action_text(disabled.clone()),
                self.icon_size,
                height,
                false,
            )
        });
        let action = action_element(
            height,
            Some(height),
            disabled,
            None,
            self.on_activate.clone(),
            children.into_iter().collect(),
        );
        match &self.tip {
            Some(label) => action.with_accessibility_label(label.clone()),
            None => action,
        }
    }
}
