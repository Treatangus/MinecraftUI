/*! 抽屉模式、停靠位置和头尾内容。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Binding, Component, ComponentContext, Element, Insets, Layout, Node, Signal,
};

use crate::{
    MinecraftButton, MinecraftButtonVariant, MinecraftOverlay, MinecraftOverlayLocation,
    MinecraftPanel, MinecraftScrollView,
};

/** 决定抽屉是否占用布局空间和能否收起。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftDrawerMode {
    /** 覆盖正文，关闭后释放空间。 */
    #[default]
    Temporary,
    /** 打开时与正文共同分配空间。 */
    Persistent,
    /** 始终占用布局空间。 */
    Permanent,
}

/** 可挂在布局侧边，也可使用模态遮罩覆盖窄屏内容。 */
pub struct MinecraftDrawer {
    /** 当前是否展开或显示。 */
    open: Signal<bool>,
    /** 宿主提供的可用逻辑视口。 */
    viewport: Option<Binding<(f32, f32)>>,
    /** 标题文案。 */
    title: Binding<String>,
    /** 关闭操作的可见标签。 */
    close_label: Binding<String>,
    /** 沿抽屉展开方向的逻辑长度。 */
    size: f32,
    /** 内容区域的停靠位置。 */
    location: MinecraftOverlayLocation,
    /** 当前使用的行为模式。 */
    mode: MinecraftDrawerMode,
    /** 进入紧凑布局的逻辑宽度阈值。 */
    collapse_below: f32,
    /** 点击遮罩时是否请求关闭。 */
    close_on_overlay: bool,
    /** 按下 Escape 时是否请求关闭。 */
    close_on_escape: bool,
    /** 与宿主同步的逻辑滚动偏移。 */
    scroll_offset: Option<Signal<f32>>,
    /** 覆盖区域下方的内容。 */
    base: Option<crate::NodeContent>,
    /** 头部区域的内容。 */
    header: Option<crate::NodeContent>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 底部区域的内容。 */
    footer: Option<crate::NodeContent>,
    /** 界面关闭时的通知。 */
    on_close: Option<crate::NotificationHandler>,
}

impl MinecraftDrawer {
    crate::layers::window_bindings!();

    /** 组装打开状态、可选局部区域和当前控件的初始配置。 */
    fn configured(open: Signal<bool>, viewport: Option<Binding<(f32, f32)>>) -> Self {
        Self {
            open,
            viewport,
            title: "".into(),
            close_label: "×".into(),
            size: 320.0,
            location: MinecraftOverlayLocation::Start,
            mode: MinecraftDrawerMode::Temporary,
            collapse_below: 760.0,
            close_on_overlay: true,
            close_on_escape: true,
            scroll_offset: None,
            base: None,
            header: None,
            content: None,
            footer: None,
            on_close: None,
        }
    }

    /** 设置标题文案。 */
    pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
        self.title = title.into();
        self
    }

    /** 设置关闭按钮的标签。 */
    pub fn close_label(mut self, label: impl Into<Binding<String>>) -> Self {
        self.close_label = label.into();
        self
    }

    /** 设置抽屉沿展开方向占用的尺寸。 */
    pub fn drawer_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.size = size;
        }
        self
    }

    /** 设置相对父容器的停靠位置。 */
    pub fn location(mut self, location: MinecraftOverlayLocation) -> Self {
        if location != MinecraftOverlayLocation::Center {
            self.location = location;
        }
        self
    }

    /** 选择临时覆盖、常驻或永久显示的抽屉。 */
    pub fn mode(mut self, mode: MinecraftDrawerMode) -> Self {
        self.mode = mode;
        self
    }

    /** 自定义持久抽屉改用模态布局的宽度阈值。零表示始终停靠。 */
    pub fn collapse_below(mut self, width: f32) -> Self {
        if width.is_finite() && width >= 0.0 {
            self.collapse_below = width;
        }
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

    /** 绑定内容区滚动位置，关闭或改变抽屉样式后可以继续使用。 */
    pub fn bind_scroll_offset(mut self, offset: impl Into<Signal<f32>>) -> Self {
        self.scroll_offset = Some(offset.into());
        self
    }

    /** 声明覆盖层下方的页面内容。 */
    pub fn base(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.base = Some(Rc::new(compose));
        self
    }

    /** 声明头部内容。 */
    pub fn header(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.header = Some(Rc::new(compose));
        self
    }

    /** 用普通组合函数声明内部内容。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /** 声明底部内容。 */
    pub fn footer(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.footer = Some(Rc::new(compose));
        self
    }

    /** 接收关闭通知。 */
    pub fn on_close(mut self, close: impl FnMut() + 'static) -> Self {
        self.on_close = Some(Rc::new(RefCell::new(close)));
        self
    }

    /** 构造带标题、可滚动正文和底栏的抽屉表面。 */
    fn panel(&self, height: f32, width: f32) -> MinecraftPanel {
        let mut panel = MinecraftPanel::new().title(self.title.clone());
        if let Some(header) = self.header.clone() {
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
                    MinecraftButton::new(label.clone())
                        .variant(MinecraftButtonVariant::Secondary)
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
        if let Some(content) = self.content.clone() {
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
        if let Some(footer) = self.footer.clone() {
            panel = panel.footer(move || footer());
        }
        panel
    }
}

impl Component for MinecraftDrawer {
    /** 窗口级临时内容不占据背景布局的位置。 */
    fn outside_flow(&self) -> bool {
        self.mode == MinecraftDrawerMode::Temporary
            && self.base.is_none()
            && self.viewport.is_none()
    }

    /** 将抽屉的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        use MinecraftOverlayLocation::{Bottom, End, Start, Top};
        let (width, height) = self.viewport_size(context);
        let temporary = self.mode == MinecraftDrawerMode::Temporary
            || (self.mode == MinecraftDrawerMode::Persistent && width < self.collapse_below);
        let base = self.base.clone();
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
            let content = self.content.clone();
            let header = self.header.clone();
            let footer = self.footer.clone();
            let title = self.title.clone();
            let close_label = self.close_label.clone();
            let scroll_offset = self.scroll_offset.clone();
            let overlay = MinecraftOverlay::container(
                self.open.clone(),
                if self.mode == MinecraftDrawerMode::Temporary {
                    self.viewport.clone()
                } else {
                    Some((width, height).into())
                },
                base,
            )
            .location(self.location)
            .surface_size(panel_width, panel_height)
            .close_on_overlay(self.close_on_overlay)
            .close_on_escape(self.close_on_escape)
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
                surface.header = header.clone();
                surface.content = content.clone();
                surface.footer = footer.clone();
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
            return overlay.render(context);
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
        Element::from(minecraftui_runtime::Rect::new(0.0)).with_children(0.0, vec![body])
    }
}
