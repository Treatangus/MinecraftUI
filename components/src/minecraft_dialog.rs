//! 带标题、正文、操作区和关闭规则的模态对话框。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Activation, Binding, BorderEdges, BorderFrame, Bounds, Command, Component, ComponentContext,
    CrossAxisAlignment, Element, ElementExt, Insets, Label, Layout, Node, RectFrame, Signal,
    TextMetrics, VisualState,
};

use crate::{
    MinecraftText,
    minecraft_overlay::MinecraftOverlay,
    minecraft_scroll_view::MinecraftScrollView,
    ore_ui::{Bevel, Elevation, paint_matrix, rect},
    oreui_theme::{MinecraftTheme, ORE_COLORS},
};

const CLOSE_SIZE: f32 = 28.0;
const HEADER_HEIGHT: f32 = 54.0;
const FRAME_WIDTH: f32 = BorderFrame::WIDTH;
const WHITE: u32 = 0xffffffff;
const ACTION_GAP: f32 = 8.0;
pub(crate) const DEFAULT_WIDTH: f32 = 520.0;

/// 对话框始终在根视口中居中，极小窗口按比例缩减两侧留白。
pub(crate) fn dialog_extent(preferred: f32, viewport: f32) -> f32 {
    let viewport = viewport.max(0.0);
    preferred.min(viewport - 2.0 * 12.0_f32.min(viewport * 0.05))
}

type Slot = Rc<dyn Fn() -> Vec<Node>>;
type ActionSlot = Rc<dyn Fn(MinecraftDialogActions) -> Vec<Node>>;
type Callback = Rc<RefCell<dyn FnMut()>>;

/// 对话框正文的滚动方式，标题和底部操作区始终独立布局。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftDialogScrollMode {
    /// 正文超过可用高度时，由对话框提供滚动视口。
    #[default]
    Auto,
    /// 正文获得有界高度，内部布局可用 `Length::Fill` 填满并自行处理滚动。
    Disabled,
}

/// 提供给对话框操作区的关闭句柄。
#[derive(Clone)]
pub struct MinecraftDialogActions {
    open: Signal<bool>,
    on_dismiss: Option<Callback>,
}

impl MinecraftDialogActions {
    /// 关闭当前对话框。只有打开状态确实改变时才触发 `on_dismiss`。
    pub fn close(&self) {
        if self.open.set(false) {
            invoke(self.on_dismiss.as_ref());
        }
    }
}

/// 阻止操作后方页面，提供独立的标题、正文和操作区。
pub struct MinecraftDialog {
    open: Signal<bool>,
    viewport: Binding<(f32, f32)>,
    title: Binding<String>,
    text: Option<Binding<String>>,
    title_content: Option<Slot>,
    base: Option<Slot>,
    content: Option<Slot>,
    actions: Option<ActionSlot>,
    stack_actions: Option<Binding<bool>>,
    show_close: Binding<bool>,
    persistent: bool,
    close_on_overlay: bool,
    close_on_escape: bool,
    width: f32,
    height: f32,
    body_padding: Insets,
    body_gap: f32,
    scroll_mode: MinecraftDialogScrollMode,
    body_offset: Option<Signal<f32>>,
    action_height: f32,
    action_padding: Insets,
    footer_divider: bool,
    footer_bevel: bool,
    elevation: u8,
    on_dismiss: Option<Callback>,
    on_close: Option<Callback>,
}

impl MinecraftDialog {
    /// 使用可见性信号和根视口逻辑尺寸创建对话框。
    pub fn new(open: Signal<bool>, viewport: impl Into<Binding<(f32, f32)>>) -> Self {
        Self {
            open,
            viewport: viewport.into(),
            title: "".into(),
            text: None,
            title_content: None,
            base: None,
            content: None,
            actions: None,
            stack_actions: None,
            show_close: true.into(),
            persistent: false,
            close_on_overlay: true,
            close_on_escape: true,
            width: DEFAULT_WIDTH,
            height: 320.0,
            body_padding: 16.0.into(),
            body_gap: 6.0,
            scroll_mode: MinecraftDialogScrollMode::Auto,
            body_offset: None,
            action_height: 72.0,
            action_padding: 16.0.into(),
            footer_divider: false,
            footer_bevel: false,
            elevation: 0,
            on_dismiss: None,
            on_close: None,
        }
    }

    /// 设置标题栏文字。
    pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
        self.title = title.into();
        self
    }

    /// 设置默认正文，存在自定义正文时优先使用子组件。
    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// 声明用于替换标题文字的子树。
    pub fn title_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.title_content = Some(Rc::new(compose));
        self
    }

    /// 声明对话框后方的页面。
    pub fn base(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.base = Some(Rc::new(compose));
        self
    }

    /// 声明自定义正文。
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /// 声明操作区，并将可从按钮回调调用的关闭句柄传给它。
    pub fn actions(
        mut self,
        compose: impl Fn(MinecraftDialogActions) -> Vec<Node> + 'static,
    ) -> Self {
        // 组装时再读取回调，让 on_dismiss 不受 DSL 声明顺序影响。
        self.actions = Some(Rc::new(compose));
        self
    }

    /// 控制标题栏关闭按钮。无标题栏时隐藏按钮。
    pub fn show_close(mut self, show: impl Into<Binding<bool>>) -> Self {
        self.show_close = show.into();
        self
    }

    /// 持久对话框忽略遮罩点击和 Escape。
    pub fn persistent(mut self, persistent: bool) -> Self {
        self.persistent = persistent;
        self
    }

    /// 允许点击遮罩关闭。
    pub fn close_on_overlay(mut self, close: bool) -> Self {
        self.close_on_overlay = close;
        self
    }

    /// 允许按 Escape 关闭。
    pub fn close_on_escape(mut self, close: bool) -> Self {
        self.close_on_escape = close;
        self
    }

    /// 设置对话框首选逻辑宽度。
    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.width = width;
        }
        self
    }

    /// 设置对话框首选逻辑高度。
    pub fn height(mut self, height: f32) -> Self {
        if height.is_finite() && height > 0.0 {
            self.height = height;
        }
        self
    }

    /// 设置正文与对话框内缘之间的距离。
    pub fn body_padding(mut self, padding: Insets) -> Self {
        self.body_padding = padding;
        self
    }

    /// 设置正文中相邻组件的纵向间距。
    pub fn body_gap(mut self, gap: f32) -> Self {
        if gap.is_finite() && gap >= 0.0 {
            self.body_gap = gap;
        }
        self
    }

    /// 正文默认自动滚动。嵌入自带滚动的布局时可改用 `Disabled`。
    pub fn scroll_mode(mut self, mode: MinecraftDialogScrollMode) -> Self {
        self.scroll_mode = mode;
        self
    }

    /// 在 `Auto` 模式下共享正文滚动位置，例如在再次打开前将其重置。
    pub fn bind_body_offset(mut self, offset: Signal<f32>) -> Self {
        self.body_offset = Some(offset);
        self
    }

    /// 设置操作区高度。正文占据其余可用空间。
    pub fn action_height(mut self, height: f32) -> Self {
        if height.is_finite() && height >= 0.0 {
            self.action_height = height;
        }
        self
    }

    /// 控制操作区直接子项的排列。省略时按按钮数量、可用宽度和字号自动换行。
    pub fn stack_actions(mut self, stack: impl Into<Binding<bool>>) -> Self {
        self.stack_actions = Some(stack.into());
        self
    }

    /// 自定义操作区内边距，默认四边均为 16 逻辑像素。
    pub fn action_padding(mut self, padding: Insets) -> Self {
        self.action_padding = padding;
        self
    }

    /// 在正文和操作区之间绘制分割线。默认关闭，线条占用操作区高度。
    pub fn footer_divider(mut self, show: bool) -> Self {
        self.footer_divider = show;
        self
    }

    /// 让操作区使用与标题栏相同的底色和矩阵边线。默认关闭。
    pub fn footer_bevel(mut self, show: bool) -> Self {
        self.footer_bevel = show;
        self
    }

    /// 设置对话框外投影级别。默认为 0，最大为 24。
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }

    /// 用户使用标题关闭按钮、操作区关闭句柄、遮罩或 Escape 关闭时调用。
    pub fn on_dismiss(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /// 遮罩点击或 Escape 关闭时，在通用关闭回调之后调用。
    pub fn on_close(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_close = Some(Rc::new(RefCell::new(callback)));
        self
    }

    fn contents(&self, height: f32) -> DialogContents {
        let actions = self.actions.as_ref().map(|compose| {
            let compose = compose.clone();
            let dialog = MinecraftDialogActions {
                open: self.open.clone(),
                on_dismiss: self.on_dismiss.clone(),
            };
            Rc::new(move || compose(dialog.clone())) as Slot
        });
        DialogContents {
            open: self.open.clone(),
            height,
            title: self.title.clone(),
            text: self.text.clone(),
            title_content: self.title_content.clone(),
            content: self.content.clone(),
            actions,
            stack_actions: self.stack_actions.clone(),
            show_close: self.show_close.clone(),
            on_dismiss: self.on_dismiss.clone(),
            body_padding: self.body_padding,
            body_gap: self.body_gap,
            scroll_mode: self.scroll_mode,
            body_offset: self.body_offset.clone(),
            action_height: self.action_height,
            action_padding: self.action_padding,
            footer_divider: self.footer_divider,
            footer_bevel: self.footer_bevel,
            elevation: self.elevation,
        }
    }
}

impl Component for MinecraftDialog {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let (viewport_width, viewport_height) = self.viewport.get();
        let width = dialog_extent(self.width, viewport_width);
        let height = dialog_extent(self.height, viewport_height);
        let dismiss = self.on_dismiss.clone();
        let close = self.on_close.clone();
        let base = self.base.clone();
        let contents = self.contents(height);
        let frame_layout = cx.layout();
        let scrim = cx
            .inherited::<MinecraftTheme>()
            .map_or(ORE_COLORS.scrim, |theme| theme.scrim);
        MinecraftOverlay::new(self.open.clone(), self.viewport.clone())
            .surface_size(width, height)
            .scrim(scrim)
            .close_on_overlay(self.close_on_overlay && !self.persistent)
            .close_on_escape(self.close_on_escape && !self.persistent)
            .on_close(move || {
                invoke(dismiss.as_ref());
                invoke(close.as_ref());
            })
            .base(move || base.as_ref().map_or_else(Vec::new, |compose| compose()))
            .content(move || vec![contents.clone().into_node(width, frame_layout)])
            .render(cx)
    }
}

#[derive(Clone)]
struct DialogContents {
    open: Signal<bool>,
    height: f32,
    title: Binding<String>,
    text: Option<Binding<String>>,
    title_content: Option<Slot>,
    content: Option<Slot>,
    actions: Option<Slot>,
    stack_actions: Option<Binding<bool>>,
    show_close: Binding<bool>,
    on_dismiss: Option<Callback>,
    body_padding: Insets,
    body_gap: f32,
    scroll_mode: MinecraftDialogScrollMode,
    body_offset: Option<Signal<f32>>,
    action_height: f32,
    action_padding: Insets,
    footer_divider: bool,
    footer_bevel: bool,
    elevation: u8,
}

impl Component for DialogContents {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let theme = cx.inherited::<MinecraftTheme>();
        let theme = theme.as_deref().unwrap_or(&ORE_COLORS);
        let title = self.title.get();
        let frame = cx.layout().border_edges.insets(FRAME_WIDTH);
        let available = (self.height - frame.top - frame.bottom).max(0.0);
        let width = cx.available_width();
        let mut children = Vec::with_capacity(3);
        let header_height = if !title.is_empty() || self.title_content.is_some() {
            let size = cx.font_size(20.0);
            let title_width = (width
                - 32.0
                - if self.show_close.get() {
                    CLOSE_SIZE + 12.0
                } else {
                    0.0
                })
            .max(0.0);
            let label = Label::new(title.clone(), size, theme.text)
                .with_metrics(cx.inherited::<TextMetrics>())
                .wrap(true);
            let lines = label
                .height_for_width(title_width)
                .min(2.0 * label.height());
            let height = HEADER_HEIGHT.max(lines + 20.0).min(available * 0.45);
            children.push(self.header(title, height, size, theme.surface_light));
            height
        } else {
            0.0
        };
        let actions = self
            .actions
            .as_ref()
            .map_or_else(Vec::new, |compose| compose());
        let action_width = width - self.action_padding.left - self.action_padding.right;
        let gaps = actions.len().saturating_sub(1) as f32 * ACTION_GAP;
        let stacked = actions.len() > 1
            && self.stack_actions.as_ref().map_or_else(
                || {
                    let minimum = cx.font_size(104.0);
                    let total = actions
                        .iter()
                        .map(|node| {
                            let layout = node.layout();
                            layout.width.or(layout.min_width).unwrap_or(minimum)
                                + layout.margin.left
                                + layout.margin.right
                        })
                        .sum::<f32>();
                    total + gaps > action_width
                },
                Binding::get,
            );
        let action_insets = self.action_padding.top
            + self.action_padding.bottom
            + if self.footer_divider {
                FRAME_WIDTH
            } else {
                0.0
            };
        let mut action_height = cx.font_size(17.0).max(17.0) + 23.0;
        if actions.len() == 1 {
            // 显式声明的行、列或自定义操作面板沿用调用方提供的可用高度。
            action_height = action_height.max(self.action_height - action_insets);
        }
        let heights = actions.iter().map(|node| {
            let layout = node.layout();
            layout
                .height
                .unwrap_or(action_height)
                .max(layout.min_height.unwrap_or(0.0))
                + layout.margin.top
                + layout.margin.bottom
        });
        let buttons_height = if stacked {
            heights.sum::<f32>() + gaps
        } else {
            heights.fold(0.0, f32::max)
        };
        let needed = buttons_height + action_insets;
        // 软键盘挤压窗口时，正文与过高的操作区分别滚动，保留可聚焦的按钮。
        let remaining = available - header_height;
        let body_min = if self.content.is_some() || self.text.is_some() {
            (cx.font_size(16.0) + 24.0).min(remaining * 0.45)
        } else {
            0.0
        };
        let preferred = if actions.is_empty() {
            0.0
        } else {
            self.action_height.max(needed)
        };
        let footer_height = preferred.min(remaining - body_min);
        children.push(self.body(remaining - footer_height));
        if !actions.is_empty() {
            let actions = actions
                .into_iter()
                .map(|node| node.with_default_height(action_height.into()))
                .collect();
            let strip = if stacked {
                Node::column("buttons", Layout::default(), ACTION_GAP, actions)
            } else {
                Node::row("buttons", Layout::default(), ACTION_GAP, actions)
            };
            children.push(self.footer(strip, footer_height, preferred > footer_height, theme));
        }
        Element::new(DialogFrame {
            color: theme.surface,
            border: theme.border,
            elevation: Elevation::new(self.elevation, theme.shadow),
        })
        .with_children(0.0, children)
    }
}

impl DialogContents {
    fn into_node(self, width: f32, frame_layout: Layout) -> Node {
        let layout = Layout {
            width: Some(width),
            height: Some(self.height),
            border_edges: frame_layout.border_edges,
            border_collapse: frame_layout.border_collapse,
            ..Layout::default()
        };
        Node::component("dialog", layout, self)
    }

    fn header(&self, title: String, height: f32, size: f32, color: u32) -> Node {
        let inset = 10.0_f32.min((height - size - 7.0).max(0.0) * 0.5);
        let content_height = height - 2.0 * inset;
        let layout = Layout {
            height: Some(height),
            padding: Some(Insets::new(16.0, inset, 16.0, inset)),
            ..Layout::default()
        };
        let mut row = vec![if let Some(compose) = &self.title_content {
            Node::column("title", Layout::default(), 0.0, compose())
        } else {
            Node::component(
                "title",
                Layout::default().with_height(content_height),
                MinecraftText::new(title)
                    .font_size(20.0)
                    .wrap(content_height >= 2.0 * (size + 7.0)),
            )
        }];
        if self.show_close.get() {
            let size = Layout {
                width: Some(CLOSE_SIZE.min(content_height)),
                height: Some(CLOSE_SIZE.min(content_height)),
                ..Layout::default()
            };
            row.push(Node::component(
                "close",
                size,
                DialogClose(self.open.clone(), self.on_dismiss.clone()),
            ));
        }
        Node::component_with_children(
            "header",
            layout,
            Header(color),
            0.0,
            vec![Node::row(
                "content",
                Layout {
                    align: CrossAxisAlignment::Center,
                    height: Some(content_height),
                    ..Layout::default()
                },
                12.0,
                row,
            )],
        )
    }

    fn body(&self, height: f32) -> Node {
        let mut padding = self.body_padding;
        padding.top = padding.top.min(height * 0.2);
        padding.bottom = padding.bottom.min(height * 0.2);
        let layout = Layout {
            height: Some(height),
            padding: Some(padding),
            ..Layout::default()
        };
        let content = if let Some(compose) = &self.content {
            compose()
        } else if let Some(text) = &self.text {
            vec![Node::component(
                "text",
                Layout::default(),
                MinecraftText::new(text.clone()).font_size(16.0).wrap(true),
            )]
        } else {
            Vec::new()
        };
        // 普通列将剩余高度传递给子布局，避免外层滚动视口按自然高度测量它。
        if content.is_empty() || self.scroll_mode == MinecraftDialogScrollMode::Disabled {
            Node::column("body", layout, self.body_gap, content)
        } else {
            let mut scroll = MinecraftScrollView::new(Vec::new())
                .with_children()
                .frame(false);
            if let Some(offset) = &self.body_offset {
                scroll = scroll.bind_offset(offset.clone());
            }
            Node::component_with_children("body", layout, scroll, self.body_gap, content)
        }
    }

    fn footer(&self, strip: Node, height: f32, scroll: bool, theme: &MinecraftTheme) -> Node {
        let mut padding = self.action_padding;
        if self.footer_divider {
            padding.top += FRAME_WIDTH;
        }
        let actions = if scroll {
            padding.top = padding.top.min(height * 0.1);
            padding.bottom = padding.bottom.min(height * 0.1);
            vec![Node::component_with_children(
                "scroll",
                Layout {
                    height: Some((height - padding.top - padding.bottom).max(0.0)),
                    padding: Some(Insets::default()),
                    ..Layout::default()
                },
                MinecraftScrollView::new(Vec::new())
                    .with_children()
                    .frame(false),
                0.0,
                vec![strip],
            )]
        } else {
            vec![strip]
        };
        let layout = Layout {
            height: Some(height),
            padding: Some(padding),
            ..Layout::default()
        };
        if !self.footer_divider && !self.footer_bevel {
            return Node::column("actions", layout, 0.0, actions);
        }
        let background = FooterBackground {
            divider: self.footer_divider.then_some(theme.border),
            bevel: self.footer_bevel.then_some(theme.surface_light),
        };
        Node::component_with_children("actions", layout, background, 0.0, actions)
    }
}

#[derive(Clone, Copy)]
struct Header(u32);

impl Component for Header {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(*self)
    }
}

impl ElementExt for Header {
    fn height(&self) -> f32 {
        HEADER_HEIGHT
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        // 标题已位于外框内，矩阵的底边同时分隔正文。
        paint_dialog_band(out, bounds, self.0);
    }
}

fn paint_dialog_band(out: &mut Vec<Command>, bounds: Bounds, color: u32) {
    paint_matrix(out, bounds, Bevel::highlighted(color, 20, 10));
}

#[derive(Clone, Copy)]
struct FooterBackground {
    divider: Option<u32>,
    bevel: Option<u32>,
}

impl Component for FooterBackground {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(*self)
    }
}

impl ElementExt for FooterBackground {
    fn height(&self) -> f32 {
        0.0
    }

    fn paint(&self, mut bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        if let Some(color) = self.divider {
            let line_height = FRAME_WIDTH.min(bounds.height);
            rect(out, bounds.x, bounds.y, bounds.width, line_height, color);
            // 分割线占用独立一行，使矩阵上沿的亮边保持完整。
            bounds.y += line_height;
            bounds.height -= line_height;
        }
        if let Some(color) = self.bevel {
            paint_dialog_band(out, bounds, color);
        }
    }
}

struct DialogFrame {
    color: u32,
    border: u32,
    elevation: Elevation,
}

impl ElementExt for DialogFrame {
    fn border_frame(&self) -> Option<BorderFrame> {
        Some(BorderFrame::new(self.border, BorderEdges::ALL).with_insets())
    }

    fn height(&self) -> f32 {
        0.0
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, state: VisualState, out: &mut Vec<Command>) {
        self.elevation.paint(out, bounds);
        RectFrame::paint_framed_edges(
            out,
            bounds,
            [self.color; 3],
            self.border,
            (0.0, 0),
            state.border_edges,
        );
    }
}

struct DialogClose(Signal<bool>, Option<Callback>);

impl Component for DialogClose {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let dialog = MinecraftDialogActions {
            open: self.0.clone(),
            on_dismiss: self.1.clone(),
        };
        Element::new(CloseIcon).with_activation(Activation::button(false.into(), move |_| {
            dialog.close();
            None
        }))
    }
}

struct CloseIcon;

impl ElementExt for CloseIcon {
    fn height(&self) -> f32 {
        CLOSE_SIZE
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, state: VisualState, out: &mut Vec<Command>) {
        if state.hovered {
            rect(
                out,
                bounds.x,
                bounds.y,
                bounds.width,
                bounds.height,
                0x26ffffff,
            );
        }
        if state.focused {
            out.push(Command::RoundedRect {
                bounds,
                radius: 0.0,
                color: WHITE,
                stroke: 2.0,
            });
        }
        let cell = (bounds.width.min(bounds.height) / 7.0).min(2.0);
        let x = bounds.x + (bounds.width - cell * 7.0) * 0.5;
        let y = bounds.y + (bounds.height - cell * 7.0) * 0.5;
        for row in 0..7 {
            rect(
                out,
                x + row as f32 * cell,
                y + row as f32 * cell,
                cell,
                cell,
                WHITE,
            );
            if row != 3 {
                rect(
                    out,
                    x + (6 - row) as f32 * cell,
                    y + row as f32 * cell,
                    cell,
                    cell,
                    WHITE,
                );
            }
        }
    }
}

fn invoke(callback: Option<&Callback>) {
    if let Some(callback) = callback {
        callback.borrow_mut()();
    }
}
