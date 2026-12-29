/*! 将当前页面与可返回的上级路径排列在一起。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt,
    InputSource, Insets, Layout, Node, Rect, Sound, VisualState,
};

use crate::ore_ui::{estimate, label, rect};
use crate::oreui_colors::{DISABLED_EDGE, TEXT, TEXT_MUTED};

/** 可绑定文案和导航回调的单级路径。 */
pub struct MinecraftBreadcrumbItem {
    /** 当前作用域内的稳定标识。 */
    id: String,
    /** 标题文案。 */
    title: Binding<String>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 一次有效激活调用的处理函数。 */
    on_activate: Option<crate::ActivationHandler>,
}

impl MinecraftBreadcrumbItem {
    /** 以稳定的业务标识创建导航路径项。 */
    pub fn new(id: impl Into<String>, title: impl Into<Binding<String>>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            disabled: false.into(),
            on_activate: None,
        }
    }

    /** 设置标题文案。 */
    pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
        self.title = title.into();
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 导航目标由应用处理。也可声明无回调的只读路径。 */
    pub fn on_activate(mut self, callback: impl FnMut(InputSource) + 'static) -> Self {
        self.on_activate = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

/** 横向导航路径，末项显示当前页面。 */
pub struct MinecraftBreadcrumbs {
    /** 按声明顺序排列的项目。 */
    items: Vec<MinecraftBreadcrumbItem>,
    /** 分隔线的绘制配置。 */
    divider: Binding<String>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 相邻内容之间的逻辑间距。 */
    gap: f32,
}

impl MinecraftBreadcrumbs {
    /** 按条目顺序创建面包屑。 */
    pub fn new(items: Vec<MinecraftBreadcrumbItem>) -> Self {
        Self {
            items,
            divider: "/".into(),
            disabled: false.into(),
            font_size: 16.0,
            gap: 8.0,
        }
    }

    /** 提供按显示顺序排列的条目。 */
    pub fn items(mut self, items: Vec<MinecraftBreadcrumbItem>) -> Self {
        self.items = items;
        self
    }

    /** 配置内容之间的分隔线。 */
    pub fn divider(mut self, divider: impl Into<Binding<String>>) -> Self {
        self.divider = divider.into();
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
        self
    }

    /** 设置相邻内容之间的逻辑间距。 */
    pub fn gap(mut self, gap: f32) -> Self {
        if gap.is_finite() && gap >= 0.0 {
            self.gap = gap;
        }
        self
    }
}

impl Component for MinecraftBreadcrumbs {
    /** 将面包屑的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let size = self.font_size;
        let height = size + 10.0;
        let divider: Rc<str> = self.divider.get().into();
        let mut segments = Vec::with_capacity(self.items.len().saturating_mul(2));
        for (index, item) in self.items.iter().enumerate() {
            if index > 0 && !divider.is_empty() {
                segments.push(crumb_node(
                    format!("divider:{index}"),
                    Crumb {
                        title: divider.clone(),
                        size,
                        color: TEXT_MUTED,
                        disabled: false.into(),
                        callback: None,
                    },
                ));
            }
            let group_disabled = self.disabled.clone();
            let item_disabled = item.disabled.clone();
            let disabled = Binding::derive(move || group_disabled.get() || item_disabled.get());
            segments.push(crumb_node(
                format!("item:{}", item.id),
                Crumb {
                    title: item.title.get().into(),
                    size,
                    color: if index + 1 == self.items.len() {
                        0xffffffff
                    } else {
                        TEXT
                    },
                    disabled,
                    callback: item.on_activate.clone(),
                },
            ));
        }
        Element::from(Rect::new(height)).with_children(
            0.0,
            vec![Node::row("segments", Layout::default(), self.gap, segments)],
        )
    }
}

/** 将单项面包屑转换成可导航节点。 */
fn crumb_node(id: String, crumb: Crumb) -> Node {
    let width = (crumb.title.chars().map(estimate).sum::<f32>() * crumb.size).ceil();
    let layout = Layout {
        width: Some(width),
        ..Layout::default()
    };
    Node::component(id, layout, crumb)
}

/** 路径导航中的单个可操作条目。 */
struct Crumb {
    /** 标题文案。 */
    title: Rc<str>,
    /** 文本测量与绘制共用的逻辑字号。 */
    size: f32,
    /** 前景或表面的颜色覆盖值。 */
    color: u32,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 完成当前操作时调用的处理函数。 */
    callback: Option<crate::ActivationHandler>,
}

impl Component for Crumb {
    /** 构建可按路径导航的面包屑标签。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let mut result = Element::new(CrumbLabel {
            title: self.title.clone(),
            size: self.size,
            color: if self.disabled.get() {
                DISABLED_EDGE
            } else {
                self.color
            },
        });
        if let Some(callback) = self.callback.clone() {
            result =
                result.with_activation(Activation::button(self.disabled.clone(), move |source| {
                    (callback.borrow_mut())(source);
                    Some(Sound::Click)
                }));
        }
        result
    }
}

/** 绘制当前路径片段的文字。 */
struct CrumbLabel {
    /** 标题文案。 */
    title: Rc<str>,
    /** 文本测量与绘制共用的逻辑字号。 */
    size: f32,
    /** 前景或表面的颜色覆盖值。 */
    color: u32,
}

impl ElementExt for CrumbLabel {
    /** 为面包屑文字添加上下间距。 */
    fn height(&self) -> f32 {
        self.size + 10.0
    }

    /** 绘制路径项标题及交互反馈线。 */
    fn paint(&self, bounds: Bounds, _: Option<Insets>, state: VisualState, out: &mut Vec<Command>) {
        label(out, &self.title, bounds, self.size, self.color, false);
        if state.focused || state.hovered {
            /* 悬停或键盘聚焦时只强调可导航的路径。 */
            let y = bounds.y + (bounds.height + self.size * 0.75) * 0.5;
            rect(out, bounds.x, y, bounds.width, 2.0, self.color);
        }
    }
}
