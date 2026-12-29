/*! 承载单条内容的 Ore UI 卡片，可声明为静态、按钮或链接。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Activation, Binding, BorderEdges, BorderFrame, Bounds, Command, Component, ComponentContext,
    Element, ElementExt, Insets, Label, Layout, Node, Rect, RectFrame, Sound, VisualState,
};

use crate::{
    minecraft_card_actions::MinecraftCardActions,
    minecraft_card_item::MinecraftCardItem,
    minecraft_card_text::MinecraftCardText,
    oreui_colors::{DISABLED_EDGE, INK, SURFACE, SURFACE_LIGHT},
};

/** 将卡片中的目标地址交给应用处理。 */
type Navigate = Rc<RefCell<dyn FnMut(&str)>>;

/** 卡片的背景、边缘和立体效果。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftCardVariant {
    /** 平面外观。 */
    Flat,
    /** 突出边缘轮廓。 */
    Outlined,
    /** 使用立体高光与阴影。 */
    #[default]
    Raised,
}

/** 组合卡片。静态和可点击卡片中的操作按钮均独立接收输入。 */
#[derive(Default)]
pub struct MinecraftCard {
    /** 当前选用的外观预设。 */
    variant: Option<MinecraftCardVariant>,
    /** 外框的绘制规则。 */
    frame: crate::FrameMode,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Option<Binding<bool>>,
    /** 是否将整张卡片作为操作目标。 */
    clickable: bool,
    /** 外部导航目标。 */
    href: Option<Binding<String>>,
    /** 交给应用处理的内部路由。 */
    to: Option<Binding<String>>,
    /** 一次有效激活调用的处理函数。 */
    on_activate: Option<crate::ActivationHandler>,
    /** 将导航目标传递给应用的回调。 */
    on_navigate: Option<Navigate>,
    /** 当前展示的数据条目。 */
    item: MinecraftCardItem,
    /** 卡片的正文控件。 */
    text: Option<MinecraftCardText>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 构建操作区域的内容。 */
    actions: Option<MinecraftCardActions>,
    /** 相邻内容之间的逻辑间距。 */
    gap: f32,
}

impl MinecraftCard {
    /** 创建静态卡片。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 选择控件的视觉样式。 */
    pub fn variant(mut self, variant: MinecraftCardVariant) -> Self {
        self.variant = Some(variant);
        self
    }
    /** 配置外框的绘制方式。 */
    pub fn frame(mut self, frame: impl Into<crate::FrameMode>) -> Self {
        self.frame = frame.into();
        self
    }
    /** 让整张卡片处理指针与键盘激活。 */
    pub fn clickable(mut self, clickable: bool) -> Self {
        self.clickable = clickable;
        self
    }

    /** 阻止卡片激活，并切换卡片表面的禁用配色。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = Some(disabled.into());
        self
    }

    /** 设置交给应用处理的链接目标。非空链接优先于 `to`。 */
    pub fn href(mut self, target: impl Into<Binding<String>>) -> Self {
        self.href = Some(target.into());
        self
    }

    /** 设置应用内的导航目标。 */
    pub fn to(mut self, target: impl Into<Binding<String>>) -> Self {
        self.to = Some(target.into());
        self
    }

    /** 成功激活卡片时触发一次。 */
    pub fn on_activate(
        mut self,
        callback: impl FnMut(minecraftui_runtime::InputSource) + 'static,
    ) -> Self {
        self.on_activate = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 链接卡片激活时，将声明的目标交给应用。 */
    pub fn on_navigate(mut self, callback: impl FnMut(&str) + 'static) -> Self {
        self.on_navigate = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 直接组合内容和独立的交互控件。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /** 设置相邻区域的纵向间距，单位为逻辑像素。 */
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /** 声明卡片项最左侧的内容。 */
    pub fn leading_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.item = self.item.leading_content(compose);
        self
    }

    /** 声明卡片项的标题。 */
    pub fn title_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.item = self.item.title_content(compose);
        self
    }

    /** 使用标准标题样式显示固定或响应式文案。 */
    pub fn title_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.item = self.item.title_text(text);
        self
    }

    /** 声明卡片项的副标题。 */
    pub fn supporting_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.item = self.item.supporting_content(compose);
        self
    }

    /** 使用标准副标题样式显示固定或响应式文案。 */
    pub fn description(mut self, text: impl Into<Binding<String>>) -> Self {
        self.item = self.item.description(text);
        self
    }

    /** 声明卡片项最右侧的内容。 */
    pub fn trailing_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.item = self.item.trailing_content(compose);
        self
    }

    /** 在卡片项的中央区域补充内容。 */
    pub fn item(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.item = self.item.content(compose);
        self
    }

    /** 声明使用卡片正文内边距的内容区。 */
    pub fn text(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.text = Some(MinecraftCardText::new().content(compose));
        self
    }

    /** 使用标准正文样式显示文字。 */
    pub fn body_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = Some(MinecraftCardText::new().text(text));
        self
    }

    /** 声明卡片底部的横向操作区。 */
    pub fn actions(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.actions = Some(MinecraftCardActions::new().content(compose));
        self
    }

    /** 确定卡片导航应使用的目标。 */
    fn target(&self) -> Option<String> {
        self.href
            .iter()
            .chain(self.to.iter())
            .map(Binding::get)
            .find(|target| !target.is_empty())
    }

    /** 按卡片内容区顺序生成节点。 */
    fn children(&self) -> Vec<Node> {
        let mut children = Vec::new();
        if self.item.has_content() {
            children.push(Node::component(
                "_card_item",
                Layout::default(),
                self.item.clone(),
            ));
        }
        if let Some(text) = &self.text {
            let text = text.clone().leading(children.is_empty());
            children.push(Node::component("_card_text", Layout::default(), text));
        }
        if let Some(content) = &self.content {
            children.extend(content());
        }
        if let Some(actions) = &self.actions {
            let actions = actions.clone().leading(children.is_empty());
            children.push(Node::component("_card_actions", Layout::default(), actions));
        }
        children
    }
}

impl Component for MinecraftCard {
    /** 将卡片的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let target = self.target();
        let interactive = self.clickable || target.is_some() || self.on_activate.is_some();
        let disabled = self.disabled.clone().unwrap_or_else(|| false.into());
        /* 交互卡片的焦点轮廓会变色，默认只让静态卡片自动共用外边框。 */
        let muted = disabled.get();
        let color = card_frame(interactive, muted, VisualState::default()).border;
        let border = BorderFrame::new(color, BorderEdges::ALL).with_insets();
        let border = if interactive {
            border.explicit()
        } else {
            border
        };
        let nested = context
            .inherited::<crate::design::frame::NestedContent>()
            .is_some();
        let variant = if self.frame == crate::FrameMode::Frameless {
            MinecraftCardVariant::Flat
        } else {
            self.variant.unwrap_or(if self.frame.resolve(!nested) {
                MinecraftCardVariant::Raised
            } else {
                MinecraftCardVariant::Flat
            })
        };
        let frame = if variant == MinecraftCardVariant::Flat {
            Rect::new(0.)
        } else {
            Rect::new(0.).with_bordered_frame(border, move |state| {
                let mut frame = card_frame(interactive, muted, state);
                if variant == MinecraftCardVariant::Outlined {
                    frame.light = frame.face;
                    frame.shade = frame.face;
                }
                frame
            })
        };
        let content = Node::column("content", Layout::default(), self.gap, self.children());
        let element = Element::new(CardSurface {
            frame,
            interactive,
            muted,
            variant,
        })
        .with_children(0., vec![content]);
        if !interactive && !muted {
            return element;
        }

        let click = self.on_activate.clone();
        let navigate = self.on_navigate.clone();
        element.with_activation(Activation::button(disabled, move |source| {
            if let Some(callback) = &click {
                (callback.borrow_mut())(source);
            }
            if let (Some(target), Some(callback)) = (&target, &navigate) {
                (callback.borrow_mut())(target);
            }
            Some(Sound::Click)
        }))
    }
}

/** 绘制卡片背景和焦点边缘。 */
struct CardSurface {
    /** 卡片主体的背景和外框。 */
    frame: Rect,
    /** 是否接收用户交互。 */
    interactive: bool,
    /** 是否采用弱化的文字颜色。 */
    muted: bool,
    /** 当前选用的外观预设。 */
    variant: MinecraftCardVariant,
}
impl ElementExt for CardSurface {
    /** 判断当前交互状态是否允许子控件处理输入。 */
    fn allows_child_input(&self) -> bool {
        true
    }
    /** 卡片背景的高度由内部内容确定。 */
    fn height(&self) -> f32 {
        0.
    }
    /** 提供参与相邻边框合并的边缘信息。 */
    fn border_frame(&self) -> Option<BorderFrame> {
        self.frame.border_frame()
    }
    /** 绘制卡片表面及四周边线。 */
    fn paint(&self, b: Bounds, p: Option<Insets>, s: VisualState, out: &mut Vec<Command>) {
        if self.variant == MinecraftCardVariant::Flat {
            let frame = card_frame(self.interactive, self.muted, s);
            crate::ore_ui::rect(out, b.x, b.y, b.width, b.height, frame.face);
            if s.focused {
                crate::ore_ui::rect(out, b.x, b.y, b.width, 2., frame.border);
            }
        } else {
            self.frame.paint(b, p, s, out)
        }
    }
}
/** 按卡片状态生成表面外框。 */
fn card_frame(interactive: bool, disabled: bool, state: VisualState) -> RectFrame {
    /* 禁用色按参考卡片在默认背景上的半透明效果取值。 */
    let (face, light, shade, border) = if disabled {
        (0xff3c3d3e, 0xff494a4b, 0xff444546, 0xff333334)
    } else if interactive && state.press >= 0.5 {
        (SURFACE, 0xff1b1c1c, 0xff414243, INK)
    } else if interactive && state.hovered {
        (SURFACE_LIGHT, 0xff6c6c6e, 0xff656567, DISABLED_EDGE)
    } else {
        (SURFACE, 0xff4a4b4b, 0xff414243, INK)
    };
    RectFrame {
        inset: 0.0,
        depth: 0.0,
        press: 0.0,
        face,
        light,
        shade,
        border: if interactive && state.focused && !disabled {
            0xffffffff
        } else {
            border
        },
        shadow: INK,
    }
}

/** 以卡片指定的行高绘制标签，长行使用基础标签的省略规则。 */
pub(crate) struct CardLabel {
    /** 用于展示的文本。 */
    pub text: Binding<String>,
    /** 文字的逻辑字号。 */
    pub size: f32,
    /** 相对字号的行高倍数。 */
    pub line_factor: f32,
    /** 文字颜色。 */
    pub color: u32,
    /** 文字区域的内边距。 */
    pub padding: Insets,
}

impl ElementExt for CardLabel {
    /** 按正文行数、字号和行距计算卡片文本高度。 */
    fn height(&self) -> f32 {
        let lines = self.text.get().lines().count().max(1);
        self.size * self.line_factor * lines as f32 + self.padding.top + self.padding.bottom
    }

    /** 在卡片可用空间内逐行绘制正文。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        let inner = self
            .padding
            .apply(padding.unwrap_or_default().apply(bounds));
        let line_height = self.size * self.line_factor;
        let rows = ((inner.height + 0.01) / line_height).floor() as usize;
        for (index, text) in self.text.get().lines().take(rows).enumerate() {
            let line = Bounds {
                y: inner.y + index as f32 * line_height,
                height: line_height,
                ..inner
            };
            Label::paint_text(out, text, line, self.size, self.color, false);
        }
    }
}
