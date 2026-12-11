//! 叠放内容、点击遮罩及 Escape 关闭的组件。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Activation, Binding, Component, ComponentContext, Element, Insets, Layout, Node, Rect,
    SemanticRole, Signal,
};

type Slot = Rc<dyn Fn() -> Vec<Node>>;
type Close = Rc<RefCell<dyn FnMut()>>;

/// 浮层内容在已知视口内的停靠位置。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftOverlayLocation {
    #[default]
    Center,
    Start,
    End,
    Top,
    Bottom,
}

/// 浮层容器。视口内的基础内容在模态打开时保留状态。
pub struct MinecraftOverlay {
    open: Signal<bool>,
    viewport: Binding<(f32, f32)>,
    size: (f32, f32),
    location: MinecraftOverlayLocation,
    scrim: u32,
    modal: bool,
    close_on_overlay: bool,
    close_on_escape: bool,
    base: Option<Slot>,
    content: Option<Slot>,
    on_close: Option<Close>,
}

impl MinecraftOverlay {
    pub fn new(open: Signal<bool>, viewport: impl Into<Binding<(f32, f32)>>) -> Self {
        Self {
            open,
            viewport: viewport.into(),
            size: (480.0, 360.0),
            location: MinecraftOverlayLocation::Center,
            scrim: 0x99000000,
            modal: true,
            close_on_overlay: true,
            close_on_escape: true,
            base: None,
            content: None,
            on_close: None,
        }
    }

    pub fn surface_size(mut self, width: f32, height: f32) -> Self {
        self.size = (width, height);
        self
    }

    pub fn location(mut self, location: MinecraftOverlayLocation) -> Self {
        self.location = location;
        self
    }

    pub fn scrim(mut self, color: u32) -> Self {
        self.scrim = color;
        self
    }

    pub fn modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }

    pub fn close_on_overlay(mut self, close: bool) -> Self {
        self.close_on_overlay = close;
        self
    }

    pub fn close_on_escape(mut self, close: bool) -> Self {
        self.close_on_escape = close;
        self
    }

    pub fn base(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.base = Some(Rc::new(compose));
        self
    }

    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    pub fn on_close(mut self, close: impl FnMut() + 'static) -> Self {
        self.on_close = Some(Rc::new(RefCell::new(close)));
        self
    }
}

impl Component for MinecraftOverlay {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let (width, height) = self.viewport.get();
        let (width, height) = (finite(width), finite(height));
        let extent = Layout {
            height: Some(height),
            ..Layout::default()
        };
        let mut layers = vec![Node::column(
            "base",
            extent,
            0.0,
            self.base
                .as_ref()
                .map_or_else(Vec::new, |compose| compose()),
        )];
        let opened = self.open.get() && width > 0.0 && height > 0.0;
        if opened {
            let close = Dismiss {
                open: self.open.clone(),
                callback: self.on_close.clone(),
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
                            escape: self.close_on_escape.then_some(close),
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
            layers.push(Node::layers("front", extent, front));
        }
        let stack = if opened && self.modal {
            Node::modal_layers("layers", extent, layers)
        } else {
            Node::layers("layers", extent, layers)
        };
        Element::from(Rect::new(height)).with_children(0.0, vec![stack])
    }
}

fn finite(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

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

#[derive(Clone)]
struct Dismiss {
    open: Signal<bool>,
    callback: Option<Close>,
}

impl Dismiss {
    fn run(&self) -> bool {
        if !self.open.set(false) {
            return false;
        }
        if let Some(callback) = &self.callback {
            (callback.borrow_mut())();
        }
        true
    }
}

struct Shield {
    color: u32,
    escape: Option<Dismiss>,
    pointer: Option<Dismiss>,
    block_pointer: bool,
}

impl Component for Shield {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let mut element: Element = Rect::new(0.0).with_fill(self.color).into();
        if self.block_pointer || self.pointer.is_some() {
            let close = self.pointer.clone();
            element = element.with_activation(Activation::new(
                SemanticRole::Backdrop,
                false.into(),
                move |_| {
                    if let Some(close) = &close {
                        close.run();
                    }
                    None
                },
            ));
        }
        if let Some(close) = self.escape.clone() {
            element = element.on_escape(move || close.run());
        }
        element
    }
}
