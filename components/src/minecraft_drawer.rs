//! 抽屉模式、停靠位置和头尾内容。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Binding, Component, ComponentContext, Element, Insets, Layout, Node, Signal,
};

use crate::{
    MinecraftButton, MinecraftButtonStyle, MinecraftOverlay, MinecraftOverlayLocation,
    MinecraftPanel, MinecraftScrollView,
};

type Slot = Rc<dyn Fn() -> Vec<Node>>;
type Close = Rc<RefCell<dyn FnMut()>>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftDrawerMode {
    #[default]
    Temporary,
    Persistent,
    Permanent,
}

/// 可挂在布局侧边，也可使用模态遮罩覆盖窄屏内容。
pub struct MinecraftDrawer {
    open: Signal<bool>,
    viewport: Binding<(f32, f32)>,
    title: Binding<String>,
    close_label: Binding<String>,
    size: f32,
    location: MinecraftOverlayLocation,
    mode: MinecraftDrawerMode,
    collapse_below: f32,
    close_on_overlay: bool,
    close_on_escape: bool,
    scroll_offset: Option<Signal<f32>>,
    slots: [Option<Slot>; 4],
    on_close: Option<Close>,
}

impl MinecraftDrawer {
    pub fn new(open: Signal<bool>, viewport: impl Into<Binding<(f32, f32)>>) -> Self {
        Self {
            open,
            viewport: viewport.into(),
            title: "".into(),
            close_label: "×".into(),
            size: 320.0,
            location: MinecraftOverlayLocation::Start,
            mode: MinecraftDrawerMode::Temporary,
            collapse_below: 760.0,
            close_on_overlay: true,
            close_on_escape: true,
            scroll_offset: None,
            slots: [None, None, None, None],
            on_close: None,
        }
    }

    pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
        self.title = title.into();
        self
    }

    pub fn close_label(mut self, label: impl Into<Binding<String>>) -> Self {
        self.close_label = label.into();
        self
    }

    pub fn drawer_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.size = size;
        }
        self
    }

    pub fn location(mut self, location: MinecraftOverlayLocation) -> Self {
        if location != MinecraftOverlayLocation::Center {
            self.location = location;
        }
        self
    }

    pub fn mode(mut self, mode: MinecraftDrawerMode) -> Self {
        self.mode = mode;
        self
    }

    /// 自定义持久抽屉改用模态布局的宽度阈值。零表示始终停靠。
    pub fn collapse_below(mut self, width: f32) -> Self {
        if width.is_finite() && width >= 0.0 {
            self.collapse_below = width;
        }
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

    /// 绑定内容区滚动位置，关闭或改变抽屉样式后可以继续使用。
    pub fn bind_scroll_offset(mut self, offset: Signal<f32>) -> Self {
        self.scroll_offset = Some(offset);
        self
    }

    pub fn base(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.slots[0] = Some(Rc::new(compose));
        self
    }

    pub fn header(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.slots[1] = Some(Rc::new(compose));
        self
    }

    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.slots[2] = Some(Rc::new(compose));
        self
    }

    pub fn footer(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.slots[3] = Some(Rc::new(compose));
        self
    }

    pub fn on_close(mut self, close: impl FnMut() + 'static) -> Self {
        self.on_close = Some(Rc::new(RefCell::new(close)));
        self
    }

    fn panel(&self, height: f32, width: f32) -> MinecraftPanel {
        let mut panel = MinecraftPanel::new().title(self.title.clone());
        if let Some(header) = self.slots[1].clone() {
            panel = panel.header(move || header());
        }
        if self.mode != MinecraftDrawerMode::Permanent {
            let open = self.open.clone();
            let callback = self.on_close.clone();
            let label = self.close_label.clone();
            panel = panel.actions_width(44.0).actions(move || {
                let open = open.clone();
                let callback = callback.clone();
                vec![Node::component(
                    "close",
                    Layout {
                        height: Some(35.0),
                        ..Layout::default()
                    },
                    MinecraftButton::with_text(label.clone())
                        .style(MinecraftButtonStyle::Gray)
                        .on_activate(move |_| {
                            if open.set(false)
                                && let Some(callback) = &callback
                            {
                                (callback.borrow_mut())();
                            }
                        }),
                )]
            });
        }
        if let Some(content) = self.slots[2].clone() {
            let body_height = (height - 80.0).max(0.0);
            let mut scroll = MinecraftScrollView::new(Vec::new()).with_children();
            if let Some(offset) = &self.scroll_offset {
                scroll = scroll.bind_offset(offset.clone());
            }
            panel = panel.content(move || {
                vec![Node::component_with_children(
                    "scroll",
                    Layout {
                        width: Some(width),
                        height: Some(body_height),
                        padding: Some(Insets::from(4.0)),
                        ..Layout::default()
                    },
                    scroll.clone(),
                    4.0,
                    content(),
                )]
            });
        }
        if let Some(footer) = self.slots[3].clone() {
            panel = panel.footer(move || footer());
        }
        panel
    }
}

impl Component for MinecraftDrawer {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        use MinecraftOverlayLocation::{Bottom, End, Start, Top};
        let (width, height) = self.viewport.get();
        let temporary = self.mode == MinecraftDrawerMode::Temporary
            || (self.mode == MinecraftDrawerMode::Persistent && width < self.collapse_below);
        let base = self.slots[0].clone();
        if temporary {
            let horizontal = matches!(self.location, Start | End);
            let panel_width = if horizontal {
                self.size.min(width * 0.9)
            } else {
                width
            };
            let panel_height = if horizontal {
                height
            } else {
                self.size.min(height * 0.9)
            };
            let open = self.open.clone();
            let on_close = self.on_close.clone();
            let content = self.slots[2].clone();
            let header = self.slots[1].clone();
            let footer = self.slots[3].clone();
            let title = self.title.clone();
            let close_label = self.close_label.clone();
            let scroll_offset = self.scroll_offset.clone();
            let overlay = MinecraftOverlay::new(self.open.clone(), (width, height))
                .location(self.location)
                .surface_size(panel_width, panel_height)
                .close_on_overlay(self.close_on_overlay)
                .close_on_escape(self.close_on_escape)
                .base(move || base.as_ref().map_or_else(Vec::new, |compose| compose()))
                .on_close({
                    let on_close = on_close.clone();
                    move || {
                        if let Some(callback) = &on_close {
                            (callback.borrow_mut())();
                        }
                    }
                })
                .content(move || {
                    let mut surface = Self::new(open.clone(), (width, height))
                        .title(title.clone())
                        .close_label(close_label.clone());
                    surface.slots[1] = header.clone();
                    surface.slots[2] = content.clone();
                    surface.slots[3] = footer.clone();
                    surface.on_close = on_close.clone();
                    surface.scroll_offset = scroll_offset.clone();
                    let layout = Layout {
                        width: Some(panel_width),
                        height: Some(panel_height),
                        ..Layout::default()
                    };
                    vec![
                        surface
                            .panel(panel_height, panel_width)
                            .into_node("panel", layout),
                    ]
                });
            return overlay.render(cx);
        }
        let shows_side = self.mode == MinecraftDrawerMode::Permanent || self.open.get();
        let is_vertical = matches!(self.location, Top | Bottom);
        let base = Node::column(
            "base",
            Layout::default(),
            0.0,
            base.as_ref().map_or_else(Vec::new, |slot| slot()),
        );
        let body = if shows_side {
            let panel_width = if is_vertical {
                width
            } else {
                self.size.min(width)
            };
            let panel_height = if is_vertical {
                self.size.min(height)
            } else {
                height
            };
            let drawer = self.panel(panel_height, panel_width).into_node(
                "panel",
                Layout {
                    width: Some(panel_width),
                    height: Some(panel_height),
                    ..Layout::default()
                },
            );
            let children = if matches!(self.location, End | Bottom) {
                vec![base, drawer]
            } else {
                vec![drawer, base]
            };
            if is_vertical {
                Node::column("dock", Layout::default(), 0.0, children)
            } else {
                Node::row(
                    "dock",
                    Layout {
                        height: Some(height),
                        ..Layout::default()
                    },
                    0.0,
                    children,
                )
            }
        } else {
            Node::column("dock", Layout::default(), 0.0, vec![base])
        };
        Element::from(minecraftui_core::Rect::new(0.0)).with_children(0.0, vec![body])
    }
}
