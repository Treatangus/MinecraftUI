/*! 浅色工具栏中的文字按钮，可同时显示内置图标。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets,
    Layout, Node, Sound, TextMetrics, VisualState,
};

use crate::{
    minecraft_header::{BarLabel, HEADER_EDGE, HEADER_FACE},
    minecraft_icon::{MinecraftIcon, MinecraftIconSet},
    minecraft_tooltip::{MinecraftTooltip, MinecraftTooltipPlacement},
    ore_ui::rect,
    oreui_colors::INK,
    oreui_size::{DEFAULT_ICON_SIZE, valid_icon_size},
};

/** 应用栏按钮的标准高度。 */
pub(crate) const ACTION_HEIGHT: f32 = 36.0;
/** 应用栏操作文字的字号。 */
const FONT_SIZE: f32 = 14.0;
/** 操作按钮两侧的留白。 */
const SIDE_PADDING: f32 = 12.0;
/** 按钮图标与操作文字的间隔。 */
const ICON_GAP: f32 = 5.0;

/** 应用栏传给操作项的可用高度，止于底边线的上沿。 */
pub(crate) struct AppBarActionHeight(/** 顶栏操作区的可用逻辑高度。 */ pub(crate) f32);

impl AppBarActionHeight {
    /** 根据外层应用栏和操作项配置计算有效高度。 */
    pub(crate) fn resolve(context: &ComponentContext<'_>, explicit: Option<f32>) -> f32 {
        explicit
            .or_else(|| context.inherited::<Self>().map(|height| height.0))
            .unwrap_or(ACTION_HEIGHT)
    }
}

/** 应用栏操作按钮，支持文字、图标和组合显示内容。 */
#[derive(Clone, Default)]
pub struct MinecraftAppBarButton {
    /** 当前显示的文字。 */
    text: Option<Binding<String>>,
    /** 用于展示的图标资源。 */
    icon: Option<Binding<String>>,
    /** 图标的逻辑边长。 */
    icon_size: Option<f32>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Option<Binding<bool>>,
    /** 前景或表面的颜色覆盖值。 */
    color: Option<Binding<u32>>,
    /** 提示文本。 */
    tip: Option<Binding<String>>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 一次有效激活调用的处理函数。 */
    on_activate: Option<crate::ActivationHandler>,
    /** 逻辑高度，供测量与绘制使用。 */
    height: Option<f32>,
}

impl MinecraftAppBarButton {
    /** 创建空工具栏按钮。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 设置按钮文字。 */
    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = Some(text.into());
        self
    }

    /** 按资源名称设置按钮前方的图标。 */
    pub fn icon(mut self, icon: impl Into<Binding<String>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /** 设置图标边长，工具栏的首选宽度也按该尺寸计算。 */
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).or(self.icon_size);
        self
    }

    /** 禁用后保留布局并停止输入和声音。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = Some(disabled.into());
        self
    }

    /** 自定义按钮表面配色。 */
    pub fn color(mut self, color: impl Into<Binding<u32>>) -> Self {
        self.color = Some(color.into());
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

    /** 计算默认文字、图标和内边距所需宽度。自定义内容可由应用设置宽度。 */
    pub fn preferred_width(&self) -> f32 {
        self.measure_width(None, FONT_SIZE)
    }

    /** 在拥有宿主度量的应用中，使用与实际绘制相同的字形宽度。 */
    pub fn measured_width(&self, metrics: &TextMetrics) -> f32 {
        self.measure_width(Some(metrics), FONT_SIZE)
    }

    /** 测量宿主启用系统字号调整后的操作区宽度。 */
    pub fn measured_width_at_scale(&self, metrics: &TextMetrics, font_scale: f32) -> f32 {
        let scale = if font_scale.is_finite() && font_scale > 0.0 {
            font_scale
        } else {
            1.0
        };
        self.measure_width(Some(metrics), FONT_SIZE * scale)
    }

    /** 测量应用栏按钮图标、文字和留白的总宽度。 */
    fn measure_width(&self, metrics: Option<&TextMetrics>, font_size: f32) -> f32 {
        let text = self.text.as_ref().map(Binding::get);
        let text_width = text.as_ref().map_or(0.0, |text| {
            TextMetrics::measure_with(metrics, text, font_size, f32::INFINITY)
                .width()
                .ceil()
                + 1.0
        });
        let icon_width = if self.icon.is_some() {
            self.icon_size.unwrap_or(DEFAULT_ICON_SIZE)
                + if text.is_some() { ICON_GAP } else { 0.0 }
        } else {
            0.0
        };
        2.0 * SIDE_PADDING + icon_width + text_width
    }

    /** 在按钮中声明额外的显示节点。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /** 注册成功激活后执行的回调。 */
    pub fn on_activate(
        mut self,
        callback: impl FnMut(minecraftui_runtime::InputSource) + 'static,
    ) -> Self {
        self.on_activate = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 使用默认工具栏高度和内边距声明独立节点。 */
    pub fn into_node(mut self, id: impl Into<String>, mut layout: Layout) -> Node {
        self.height = layout
            .height
            .filter(|height| height.is_finite() && *height >= 0.0);
        layout
            .padding
            .get_or_insert(Insets::new(SIDE_PADDING, 0.0, SIDE_PADDING, 0.0));
        let (tip, disabled) = (self.tip.clone(), self.disabled.clone());
        action_node(id, layout, self, tip, disabled)
    }
}

impl Component for MinecraftAppBarButton {
    /** 将顶栏按钮的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let height = AppBarActionHeight::resolve(context, self.height);
        let disabled = self.disabled.clone().unwrap_or_else(|| false.into());
        let color = action_text(disabled.clone());
        let mut children = Vec::new();
        let has_label = self.text.is_some() || self.content.is_some();
        if let Some(icon) = &self.icon {
            children.push(action_icon(
                icon.clone(),
                color.clone(),
                self.icon_size,
                height,
                has_label,
            ));
        }
        if let Some(text) = &self.text {
            let label = BarLabel::new(
                text.clone(),
                context.font_size(FONT_SIZE).min(height),
                height,
            )
            .centered()
            .color(color);
            children.push(Node::component("text", Layout::default(), label));
        }
        if let Some(content) = &self.content {
            children.extend(content());
        }
        let row = Node::row("label", Layout::default(), ICON_GAP, children);
        let action = action_element(
            height,
            None,
            disabled,
            self.color.clone(),
            self.on_activate.clone(),
            vec![row],
        );
        match self.text.as_ref().or(self.tip.as_ref()) {
            Some(label) => action.with_accessibility_label(label.clone()),
            None => action,
        }
    }
}

/** 复用通用提示浮层。按钮本身保留整块绘制、命中和内边距。 */
pub(crate) fn action_node(
    id: impl Into<String>,
    mut layout: Layout,
    action: impl Component + Clone,
    tip: Option<Binding<String>>,
    disabled: Option<Binding<bool>>,
) -> Node {
    let Some(tip) = tip else {
        return Node::component(id, layout, action);
    };
    let trigger = Layout {
        padding: layout.padding.take(),
        height: layout.height,
        ..Layout::default()
    };
    let tip = MinecraftTooltip::new(tip)
        .placement(MinecraftTooltipPlacement::Bottom)
        .delay(350)
        .disabled(disabled.unwrap_or_else(|| false.into()))
        .trigger(move || Node::component("action", trigger, action.clone()));
    Node::component(id, layout, tip)
}

/** 构造应用栏操作图标。 */
pub(crate) fn action_icon(
    icon: Binding<String>,
    color: Binding<u32>,
    icon_size: Option<f32>,
    height: f32,
    fixed_width: bool,
) -> Node {
    let size = icon_size.unwrap_or(DEFAULT_ICON_SIZE).min(height);
    Node::component(
        "icon",
        Layout {
            width: fixed_width.then_some(size),
            height: Some(height),
            ..Layout::default()
        },
        MinecraftIcon::new(MinecraftIconSet::Normal, icon)
            .size(size)
            .color(color),
    )
}

/** 构造应用栏按钮的文字内容。 */
pub(crate) fn action_text(disabled: Binding<bool>) -> Binding<u32> {
    Binding::derive(move || if disabled.get() { 0xff828385 } else { INK })
}

/** 将应用栏操作内容组合成控件元素。 */
pub(crate) fn action_element(
    height: f32,
    intrinsic_width: Option<f32>,
    disabled: Binding<bool>,
    color: Option<Binding<u32>>,
    callback: Option<crate::ActivationHandler>,
    children: Vec<Node>,
) -> Element {
    Element::new(ActionFace {
        height,
        intrinsic_width,
        disabled: disabled.clone(),
        color,
    })
    .with_children(0.0, children)
    .with_activation(Activation::button(disabled, move |source| {
        if let Some(callback) = &callback {
            (callback.borrow_mut())(source);
        }
        Some(Sound::Click)
    }))
}

/** 应用栏中操作按钮的表面样式。 */
struct ActionFace {
    /** 逻辑高度，供测量与绘制使用。 */
    height: f32,
    /** 无外部宽度约束时所需的自然宽度。 */
    intrinsic_width: Option<f32>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 前景或表面的颜色覆盖值。 */
    color: Option<Binding<u32>>,
}

impl ElementExt for ActionFace {
    /** 按操作按钮配置的高度预留空间。 */
    fn height(&self) -> f32 {
        self.height
    }

    /** 测量不受父级宽度限制时的自然宽度。 */
    fn intrinsic_width(&self) -> Option<f32> {
        self.intrinsic_width
    }

    /** 绘制应用栏操作按钮的表面和内容。 */
    fn paint(&self, bounds: Bounds, _: Option<Insets>, state: VisualState, out: &mut Vec<Command>) {
        let custom = self.color.as_ref().map(Binding::get);
        let disabled = self.disabled.get();
        let face = if disabled {
            blend_face(custom.unwrap_or(HEADER_FACE), HEADER_FACE, 50)
        } else if state.press >= 0.5 {
            blend_face(custom.unwrap_or(0xffd0d1d4), 0xff000000, 82)
        } else if state.hovered {
            blend_face(custom.unwrap_or(0xfff4f6f9), 0xff000000, 96)
        } else {
            custom.unwrap_or(HEADER_FACE)
        };
        let edge = 2.0_f32.min(bounds.width * 0.5);
        let x_end = bounds.x + bounds.width;
        out.push(Command::RectMatrix {
            x: [bounds.x, bounds.x + edge, x_end - edge, x_end],
            y: [
                bounds.y,
                bounds.y,
                bounds.y + bounds.height,
                bounds.y + bounds.height,
            ],
            colors: [[face; 3], [0xffffffff, face, HEADER_EDGE], [face; 3]],
        });
        if state.focused && !disabled {
            let focus = Insets::from(4.0).apply(bounds);
            let weight = 2.0_f32.min(focus.width * 0.5).min(focus.height * 0.5);
            rect(out, focus.x, focus.y, focus.width, weight, INK);
            rect(
                out,
                focus.x,
                focus.y + focus.height - weight,
                focus.width,
                weight,
                INK,
            );
            rect(out, focus.x, focus.y, weight, focus.height, INK);
            rect(
                out,
                focus.x + focus.width - weight,
                focus.y,
                weight,
                focus.height,
                INK,
            );
        }
    }
}

/** 按交互进度混合按钮表面颜色。 */
fn blend_face(face: u32, background: u32, weight: u32) -> u32 {
    let channel = |shift: u32| -> u32 {
        let first = (face >> shift) & 0xff_u32;
        let second = (background >> shift) & 0xff_u32;
        ((first * weight + second * (100 - weight) + 50) / 100) << shift
    };
    0xff000000 | channel(16) | channel(8) | channel(0)
}
