//! 承载单条内容的 Ore UI 卡片，可声明为静态、按钮或链接。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Activation, Binding, BorderEdges, BorderFrame, Bounds, Command, Component, ComponentContext,
    Element, ElementExt, Insets, Label, Layout, Node, Rect, RectFrame, Sound, VisualState,
};

use crate::{
    minecraft_card_actions::MinecraftCardActions,
    minecraft_card_item::MinecraftCardItem,
    minecraft_card_text::MinecraftCardText,
    oreui_colors::{DISABLED_EDGE, INK, SURFACE, SURFACE_LIGHT},
};

pub(crate) type Slot = Rc<dyn Fn() -> Vec<Node>>;
type Click = Rc<RefCell<dyn FnMut()>>;
type Navigate = Rc<RefCell<dyn FnMut(&str)>>;

/// 可组合卡片。静态卡片中的操作按钮各自接收输入。
#[derive(Default)]
pub struct MinecraftCard {
    disabled: Option<Binding<bool>>,
    clickable: bool,
    href: Option<Binding<String>>,
    to: Option<Binding<String>>,
    on_click: Option<Click>,
    on_navigate: Option<Navigate>,
    item: MinecraftCardItem,
    text: Option<MinecraftCardText>,
    content: Option<Slot>,
    actions: Option<MinecraftCardActions>,
    gap: f32,
}

impl MinecraftCard {
    /// 创建静态卡片。
    pub fn new() -> Self {
        Self::default()
    }

    /// 让整张卡片处理指针与键盘激活。
    pub fn clickable(mut self, clickable: bool) -> Self {
        self.clickable = clickable;
        self
    }

    /// 阻止卡片激活，并切换卡片表面的禁用配色。
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = Some(disabled.into());
        self
    }

    /// 设置交给应用处理的链接目标。非空链接优先于 `to`。
    pub fn href(mut self, target: impl Into<Binding<String>>) -> Self {
        self.href = Some(target.into());
        self
    }

    /// 设置应用内的导航目标。
    pub fn to(mut self, target: impl Into<Binding<String>>) -> Self {
        self.to = Some(target.into());
        self
    }

    /// 成功激活卡片时触发一次。
    pub fn on_click(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_click = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /// 链接卡片激活时，将声明的目标交给应用。
    pub fn on_navigate(mut self, callback: impl FnMut(&str) + 'static) -> Self {
        self.on_navigate = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /// 直接组合卡片子组件。交互式卡片的子节点用于显示。
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /// 设置相邻区域的纵向间距，单位为逻辑像素。
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// 声明卡片项最左侧的内容。
    pub fn prepend(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.item = self.item.prepend(compose);
        self
    }

    /// 声明卡片项的标题。
    pub fn title(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.item = self.item.title(compose);
        self
    }

    /// 使用标准标题样式显示固定或响应式文案。
    pub fn title_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.item = self.item.title_text(text);
        self
    }

    /// 声明卡片项的副标题。
    pub fn subtitle(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.item = self.item.subtitle(compose);
        self
    }

    /// 使用标准副标题样式显示固定或响应式文案。
    pub fn subtitle_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.item = self.item.subtitle_text(text);
        self
    }

    /// 声明卡片项最右侧的内容。
    pub fn append(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.item = self.item.append(compose);
        self
    }

    /// 在卡片项的中央区域补充内容。
    pub fn item(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.item = self.item.content(compose);
        self
    }

    /// 声明使用卡片正文内边距的内容区。
    pub fn text(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.text = Some(MinecraftCardText::new().content(compose));
        self
    }

    /// 使用标准正文样式显示文字。
    pub fn body_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = Some(MinecraftCardText::new().text(text));
        self
    }

    /// 声明卡片底部的横向操作区。
    pub fn actions(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.actions = Some(MinecraftCardActions::new().content(compose));
        self
    }

    fn target(&self) -> Option<String> {
        self.href
            .iter()
            .chain(self.to.iter())
            .map(Binding::get)
            .find(|target| !target.is_empty())
    }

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
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let target = self.target();
        let interactive = self.clickable || target.is_some();
        let disabled = self.disabled.clone().unwrap_or_else(|| false.into());
        // 交互卡片的焦点轮廓会变色，默认只让静态卡片自动共用外边框。
        let muted = disabled.get();
        let color = card_frame(interactive, muted, VisualState::default()).border;
        let border = BorderFrame::new(color, BorderEdges::ALL).with_insets();
        let border = if interactive {
            border.explicit()
        } else {
            border
        };
        let frame = Rect::new(0.0)
            .with_bordered_frame(border, move |state| card_frame(interactive, muted, state));
        let content = Node::column("content", Layout::default(), self.gap, self.children());
        let element = Element::new(frame).with_children(0.0, vec![content]);
        if !interactive {
            return element;
        }

        let click = self.on_click.clone();
        let navigate = self.on_navigate.clone();
        element.with_activation(Activation::button(disabled, move |_| {
            if let Some(callback) = &click {
                (callback.borrow_mut())();
            }
            if let (Some(target), Some(callback)) = (&target, &navigate) {
                (callback.borrow_mut())(target);
            }
            Some(Sound::Click)
        }))
    }
}

fn card_frame(interactive: bool, disabled: bool, state: VisualState) -> RectFrame {
    // 禁用色按参考卡片在默认背景上的半透明效果取值。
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

/// 以卡片指定的行高绘制标签，长行使用基础标签的省略规则。
pub(crate) struct CardLabel {
    pub text: Binding<String>,
    pub size: f32,
    pub line_factor: f32,
    pub color: u32,
    pub padding: Insets,
}

impl ElementExt for CardLabel {
    fn height(&self) -> f32 {
        let lines = self.text.get().lines().count().max(1);
        self.size * self.line_factor * lines as f32 + self.padding.top + self.padding.bottom
    }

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
