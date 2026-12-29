/*! 叠放内容、点击遮罩及 Escape 关闭的组件。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Activation, Binding, Component, ComponentContext, Element, Floating, FloatingAlign,
    FloatingPosition, FloatingSide, Insets, Key, Layout, Node, Rect, SemanticRole, Signal,
};

/* 由宿主组合控件在修改 open 之前检查关闭请求。true 表示 Escape，false 表示点击遮罩。 */
/** 在写入浮层打开状态前检查请求能否通过。 */
type CloseGuard = Rc<dyn Fn(bool) -> bool>;

/** 浮层内容在已知视口内的停靠位置。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftOverlayLocation {
    /** 水平或垂直居中。 */
    #[default]
    Center,
    /** 停靠在起始侧。 */
    Start,
    /** 停靠在末尾侧。 */
    End,
    /** 位于上方。 */
    Top,
    /** 位于下方。 */
    Bottom,
}

/** 浮层容器。视口内的基础内容在模态打开时保留状态。 */
pub struct MinecraftOverlay {
    /** 当前是否展开或显示。 */
    open: Signal<bool>,
    /** 宿主提供的可用逻辑视口。 */
    viewport: Option<Binding<(f32, f32)>>,
    /** 可用区域的逻辑宽高。 */
    size: (f32, f32),
    /** 内容区域的停靠位置。 */
    location: MinecraftOverlayLocation,
    /** 遮罩使用的颜色。 */
    scrim: u32,
    /** 是否隔离覆盖区域下方的输入。 */
    modal: bool,
    /** 点击遮罩时是否请求关闭。 */
    close_on_overlay: bool,
    /** 按下 Escape 时是否请求关闭。 */
    close_on_escape: bool,
    /** 覆盖区域下方的内容。 */
    base: Option<crate::NodeContent>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 界面关闭时的通知。 */
    on_close: Option<crate::NotificationHandler>,
    /** 返回关闭请求是否获准的函数。 */
    close_guard: Option<CloseGuard>,
}

impl MinecraftOverlay {
    crate::layers::window_bindings!();

    /** 组装打开状态、可选局部区域和当前控件的初始配置。 */
    fn configured(open: Signal<bool>, viewport: Option<Binding<(f32, f32)>>) -> Self {
        Self {
            open,
            viewport,
            size: (480.0, 360.0),
            location: MinecraftOverlayLocation::Center,
            scrim: 0x99000000,
            modal: true,
            close_on_overlay: true,
            close_on_escape: true,
            base: None,
            content: None,
            on_close: None,
            close_guard: None,
        }
    }

    /** 抽屉和加载遮罩沿用所属窗口或显式预览的布局方式。 */
    pub(crate) fn container(
        open: Signal<bool>,
        viewport: Option<Binding<(f32, f32)>>,
        base: Option<crate::NodeContent>,
    ) -> Self {
        let mut layer = Self::configured(open, viewport);
        layer.base = base;
        layer
    }

    /** 限定内容表面的宽高，遮罩仍覆盖宿主范围。 */
    pub fn surface_size(mut self, width: f32, height: f32) -> Self {
        self.size = (width, height);
        self
    }

    /** 设置相对父容器的停靠位置。 */
    pub fn location(mut self, location: MinecraftOverlayLocation) -> Self {
        self.location = location;
        self
    }

    /** 设置遮罩外观。 */
    pub fn scrim(mut self, color: u32) -> Self {
        self.scrim = color;
        self
    }

    /** 阻止覆盖范围内的输入穿透至底层界面。 */
    pub fn modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }

    /** 点击遮罩时发起关闭请求。 */
    pub fn close_on_overlay(mut self, close: bool) -> Self {
        self.close_on_overlay = close;
        self
    }

    /** 按下 Escape 时发起关闭请求。 */
    pub fn close_on_escape(mut self, close: bool) -> Self {
        self.close_on_escape = close;
        self
    }

    /** 声明覆盖层下方的页面内容。 */
    pub fn base(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.base = Some(Rc::new(compose));
        self
    }

    /** 用普通组合函数声明内部内容。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /** 关闭前检查，参数表示本次请求是否来自 Escape。 */
    pub fn close_guard(mut self, guard: impl Fn(bool) -> bool + 'static) -> Self {
        self.close_guard = Some(Rc::new(guard));
        self
    }
    /** 接收关闭通知。 */
    pub fn on_close(mut self, close: impl FnMut() + 'static) -> Self {
        self.on_close = Some(Rc::new(RefCell::new(close)));
        self
    }
}

impl Component for MinecraftOverlay {
    /** 在任意组合内声明的窗口浮层不参与父容器的行列分配。 */
    fn outside_flow(&self) -> bool {
        self.base.is_none() && self.viewport.is_none()
    }

    /** 仅局部预览使用行内图层，普通浮层由窗口统一处理焦点和遮挡。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let (width, height) = self.viewport_size(context);
        let (width, height) = (finite(width), finite(height));
        let extent = Layout {
            height: Some(height),
            ..Layout::default()
        };
        let opened = self.open.get() && width > 0.0 && height > 0.0;
        let window = self.outside_flow();
        let mut layers = Vec::new();
        if let Some(base) = &self.base {
            layers.push(Node::column("base", extent, 0., base()));
        }
        if opened {
            let close = Dismiss {
                open: self.open.clone(),
                callback: self.on_close.clone(),
                guard: self.close_guard.clone(),
            };
            let mut front = Vec::new();
            if self.modal || self.close_on_overlay || self.scrim >> 24 != 0 {
                front.push(Node::component(
                    "scrim",
                    extent,
                    Shield {
                        color: self.scrim,
                        escape: self.close_on_escape.then(|| close.clone()),
                        pointer: self.close_on_overlay.then(|| close.clone()),
                        block_pointer: self.modal,
                    },
                ));
            }
            let surface = surface_layout(self.location, self.size, (width, height));
            front.push(Node::layers(
                "surface",
                surface,
                vec![
                    Node::component(
                        "inside",
                        Layout {
                            height: surface.height,
                            ..Layout::default()
                        },
                        Shield {
                            color: 0,
                            escape: self.close_on_escape.then(|| close.clone()),
                            pointer: None,
                            block_pointer: true,
                        },
                    ),
                    Node::column(
                        "content",
                        Layout {
                            height: surface.height,
                            ..Layout::default()
                        },
                        0.0,
                        self.content
                            .as_ref()
                            .map_or_else(Vec::new, |compose| compose()),
                    ),
                ],
            ));
            let front = Node::layers("front", extent, front);
            if window {
                /* 表面可能贴边，保留自己的遮罩与命中区域。透明模态背景只负责焦点隔离。 */
                let mut layer = Floating::new(FloatingPosition::new(
                    FloatingSide::Bottom,
                    FloatingAlign::Center,
                    0.,
                ));
                if self.modal {
                    layer = layer.modal(0).modal_margin(0.);
                }
                let escape = self.close_on_escape;
                let modal = self.modal;
                layer = layer.on_key(move |key| {
                    let consumed = key == Key::Escape && ((escape && close.run(true)) || modal);
                    (consumed, None)
                });
                layers.push(Node::floating(
                    "layers",
                    Layout::default(),
                    layer,
                    None,
                    Some(front),
                ));
            } else {
                layers.push(front);
            }
        }
        if window {
            return Element::new(Rect::new(0.)).with_children(0., layers);
        }
        let stack = if opened && self.modal {
            Node::modal_layers("layers", extent, layers)
        } else {
            Node::layers("layers", extent, layers)
        };
        Element::from(Rect::new(height)).with_children(0.0, vec![stack])
    }
}

/** 过滤无法用于布局的非有限数值。 */
fn finite(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/** 根据容器约束计算浮层表面的布局。 */
fn surface_layout(
    location: MinecraftOverlayLocation,
    (width, height): (f32, f32),
    (viewport_width, viewport_height): (f32, f32),
) -> Layout {
    use MinecraftOverlayLocation::{Bottom, Center, End, Start, Top};
    let width = match location {
        Top | Bottom => viewport_width,
        Start | End => finite(width).min(viewport_width * 0.9),
        Center => finite(width).min(viewport_width),
    };
    let height = match location {
        Start | End => viewport_height,
        Top | Bottom => finite(height).min(viewport_height * 0.9),
        Center => finite(height).min(viewport_height),
    };
    let (x, y) = match location {
        Center => (
            (viewport_width - width) * 0.5,
            (viewport_height - height) * 0.5,
        ),
        Start | Top => (0.0, 0.0),
        End => (viewport_width - width, 0.0),
        Bottom => (0.0, viewport_height - height),
    };
    Layout {
        width: Some(width),
        height: Some(height),
        margin: Insets::new(x, y, 0.0, 0.0),
        ..Layout::default()
    }
}

/** 根据遮罩输入和关闭策略请求收起浮层。 */
#[derive(Clone)]
struct Dismiss {
    /** 当前是否展开或显示。 */
    open: Signal<bool>,
    /** 完成当前操作时调用的处理函数。 */
    callback: Option<crate::NotificationHandler>,
    /** 允许拒绝关闭的检查函数。 */
    guard: Option<CloseGuard>,
}

impl Dismiss {
    /** 根据关闭原因和拦截策略决定是否收起浮层。 */
    fn run(&self, escape: bool) -> bool {
        if !self.open.peek() {
            return false;
        }
        if self.guard.as_ref().is_some_and(|f| !f(escape)) {
            return true;
        }
        if !self.open.set(false) {
            return false;
        }
        if let Some(callback) = &self.callback {
            (callback.borrow_mut())();
        }
        true
    }
}

/** 绘制遮罩并阻止输入传递到底层内容。 */
struct Shield {
    /** 前景或表面的颜色覆盖值。 */
    color: u32,
    /** 是否允许使用 Escape 关闭。 */
    escape: Option<Dismiss>,
    /** 是否因指针操作触发。 */
    pointer: Option<Dismiss>,
    /** 是否拦截穿透到下层的指针事件。 */
    block_pointer: bool,
}

impl Component for Shield {
    /** 用遮罩颜色构造浮层背景并配置输入拦截。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let mut element: Element = Rect::new(0.0).with_fill(self.color).into();
        if self.block_pointer || self.pointer.is_some() {
            let close = self.pointer.clone();
            element = element.with_activation(Activation::new(
                SemanticRole::Backdrop,
                false.into(),
                move |_| {
                    if let Some(close) = &close {
                        close.run(false);
                    }
                    None
                },
            ));
        }
        if let Some(close) = self.escape.clone() {
            element = element.on_escape(move || close.run(true));
        }
        element
    }
}
