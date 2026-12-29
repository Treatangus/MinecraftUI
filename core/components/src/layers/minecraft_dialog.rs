/*! 带标题、正文、操作区和关闭规则的模态对话框。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Activation, Binding, BorderEdges, BorderFrame, Bounds, Command, Component, ComponentContext,
    CrossAxisAlignment, Element, ElementExt, Floating, FloatingAlign, FloatingPosition,
    FloatingSide, Insets, Key, Label, Layout, Length, MainAxisAlignment, Node, Rect, RectFrame,
    Signal, TextMetrics, VisualState,
};

use crate::{
    MinecraftText,
    minecraft_scroll_view::MinecraftScrollView,
    ore_ui::{Bevel, Elevation, paint_matrix, rect},
    oreui_theme::{MinecraftTheme, ORE_COLORS},
};

/** 对话框关闭按钮的边长。 */
const CLOSE_SIZE: f32 = 28.0;
/** 对话框标题栏的标准高度。 */
const HEADER_HEIGHT: f32 = 54.0;
/** 对话框外框的边线宽度。 */
const FRAME_WIDTH: f32 = BorderFrame::WIDTH;
/** 对话框亮色前景的默认颜色。 */
const WHITE: u32 = 0xffffffff;
/** 对话框操作按钮之间的距离。 */
const ACTION_GAP: f32 = 8.0;
/** 未指定尺寸时的对话框宽度。 */
pub(crate) const DEFAULT_WIDTH: f32 = 520.0;

/** 对话框始终在根视口中居中，极小窗口按比例缩减两侧留白。 */
pub(crate) fn dialog_extent(preferred: f32, viewport: f32) -> f32 {
    let viewport = viewport.max(0.0);
    preferred.min(viewport - 2.0 * 12.0_f32.min(viewport * 0.05))
}

/** 通过当前对话框操作对象构建底部按钮。 */
type ActionsContent = Rc<dyn Fn(MinecraftDialogActions) -> Vec<Node>>;
/** 交给 on_close_request，在应用确认后才会改变可见性。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinecraftDialogCloseReason {
    /** 由对话框关闭按钮发起。 */
    CloseButton,
    /** 用户触发内容区操作。 */
    Action,
    /** 由遮罩区域发起。 */
    Overlay,
    /** 用户按下 Escape 或触发等效返回操作。 */
    Escape,
    /** 通过确认按钮接受结果。 */
    Confirm,
    /** 主动放弃本轮编辑。 */
    Cancel,
    /** 应用直接切换了打开信号。 */
    External,
    /** 源页面或所在窗口已经卸载。 */
    Unmounted,
}

/** 对话框正文的滚动方式，标题和底部操作区始终独立布局。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftDialogScrollMode {
    /** 正文超过可用高度时，由对话框提供滚动视口。 */
    #[default]
    Auto,
    /** 正文获得有界高度，内部布局可用 `Length::Fill` 填满并自行处理滚动。 */
    Disabled,
}

/** 确认、取消和标题关闭共用的会话句柄。关闭后或重新打开时，旧回调立刻失效。 */
#[derive(Clone)]
pub struct MinecraftDialogActions {
    /** 当前对话框打开期间的会话。 */
    session: std::rc::Weak<DialogSession>,
}

/** 记录当前打开的对话框实例与会话编号。 */
#[derive(Default)]
struct DialogState {
    /** 用于隔离不同打开周期的会话编号。 */
    serial: u64,
    /** 当前仍有效的会话或状态。 */
    current: Option<Rc<DialogSession>>,
}

/** 将关闭请求和完成回调限定在同一次打开期间。 */
struct DialogSession {
    /** 用于隔离不同打开周期的会话编号。 */
    serial: u64,
    /** 当前是否展开或显示。 */
    open: Signal<bool>,
    /** 用于通知依赖方重新读取的修订号。 */
    revision: u64,
    /** 本次关闭请求的原因。 */
    reason: std::cell::Cell<Option<MinecraftDialogCloseReason>>,
    /** 当前会话的关闭请求检查函数。 */
    request: RefCell<Option<crate::EventHandler<MinecraftDialogCloseReason, bool>>>,
    /** 用户发起关闭时的通知。 */
    dismiss: RefCell<Option<crate::NotificationHandler>>,
    /** 关闭请求处理函数。 */
    close: RefCell<Option<crate::NotificationHandler>>,
    /** 关闭流程结束后发送的通知。 */
    closed: RefCell<Option<crate::EventHandler<MinecraftDialogCloseReason>>>,
}

impl DialogSession {
    /** 检查会话是否仍是当前打开的实例。 */
    fn active(&self) -> bool {
        self.reason.get().is_none() && self.open.peek() && self.revision == self.open.revision()
    }

    /** 完成会话并确保关闭通知仅发生一次。 */
    fn finish(&self) {
        let reason = self.reason.get().unwrap_or_else(|| {
            if self.open.revision() != self.revision {
                MinecraftDialogCloseReason::External
            } else {
                MinecraftDialogCloseReason::Unmounted
            }
        });
        self.reason.set(Some(reason));
        if let Some(done) = self.closed.take() {
            done.borrow_mut()(reason);
        }
    }
}

impl MinecraftDialogActions {
    /** 申请关闭。应用可以通过 on_close_request 拒绝此次操作。 */
    pub fn close(&self) {
        self.try_close(MinecraftDialogCloseReason::Action);
    }

    /** 只有本次打开的对话框允许退出并且实际改变状态时才返回 true。 */
    pub fn try_close(&self, reason: MinecraftDialogCloseReason) -> bool {
        if matches!(
            reason,
            MinecraftDialogCloseReason::External | MinecraftDialogCloseReason::Unmounted
        ) {
            return false;
        }
        let Some(session) = self.session.upgrade() else {
            return false;
        };
        if !session.active() {
            return false;
        }
        if let Some(guard) = session.request.borrow().clone() {
            /* 检查回调可能再次请求关闭。一次只允许最外层检查决定当前会话的结果。 */
            let Ok(mut check) = guard.try_borrow_mut() else {
                return false;
            };
            if !check(reason) || !session.active() {
                return false;
            }
        }
        session.reason.set(Some(reason));
        if !session.open.set(false) {
            return false;
        }
        if !matches!(
            reason,
            MinecraftDialogCloseReason::Confirm | MinecraftDialogCloseReason::Cancel
        ) {
            invoke(session.dismiss.borrow().as_ref());
        }
        if matches!(
            reason,
            MinecraftDialogCloseReason::Escape | MinecraftDialogCloseReason::Overlay
        ) {
            invoke(session.close.borrow().as_ref());
        }
        true
    }

    /** 异步完成前检查会话有效性，已经退出的编辑器不能提交给下一次打开的记录。 */
    pub fn is_open(&self) -> bool {
        self.session
            .upgrade()
            .is_some_and(|session| session.active())
    }
}

/** 阻止操作后方页面，提供独立的标题、正文和操作区。 */
pub struct MinecraftDialog {
    /** 完整的自定义内容。 */
    custom: Option<crate::NodeContent>,
    /** 关闭请求只由用户操作发起。外部状态和卸载仅产生完成通知。 */
    on_closed: Option<crate::EventHandler<MinecraftDialogCloseReason>>,
    /** 是否使用指定高度代替按内容测量。 */
    fixed_height: bool,
    /** 内容是否占满整个可用视口。 */
    fullscreen: Binding<bool>,
    /** 允许调用方拒绝关闭的回调。 */
    request: Option<crate::EventHandler<MinecraftDialogCloseReason, bool>>,
    /** 内容起始侧的图标。 */
    leading_icon: Option<Binding<String>>,
    /** 标题区内边距。 */
    header_padding: Insets,
    /** 操作按钮的对齐方式。 */
    actions_alignment: MainAxisAlignment,
    /** 当前是否展开或显示。 */
    open: Signal<bool>,
    /** 宿主提供的可用逻辑视口。 */
    viewport: Option<Binding<(f32, f32)>>,
    /** 标题文案。 */
    title: Binding<String>,
    /** 当前显示的文字。 */
    text: Option<Binding<String>>,
    /** 替换默认标题的组合内容。 */
    title_content: Option<crate::NodeContent>,
    /** 覆盖区域下方的内容。 */
    base: Option<crate::NodeContent>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 构建操作区域的内容。 */
    actions: Option<ActionsContent>,
    /** 是否将操作按钮改为纵向排列。 */
    stack_actions: Option<Binding<bool>>,
    /** 是否显示关闭按钮。 */
    show_close: Binding<bool>,
    /** 是否拦截外部区域触发的关闭请求。 */
    persistent: bool,
    /** 点击遮罩时是否请求关闭。 */
    close_on_overlay: bool,
    /** 按下 Escape 时是否请求关闭。 */
    close_on_escape: bool,
    /** 布局使用的逻辑宽度。 */
    width: f32,
    /** 逻辑高度，供测量与绘制使用。 */
    height: f32,
    /** 正文区域内边距。 */
    body_padding: Insets,
    /** 正文子项之间的逻辑间距。 */
    body_gap: f32,
    /** 短屏下的滚动范围配置。 */
    scroll_mode: MinecraftDialogScrollMode,
    /** 正文区域的滚动偏移。 */
    body_offset: Option<Signal<f32>>,
    /** 操作区域的逻辑高度。 */
    action_height: f32,
    /** 操作区域内边距。 */
    action_padding: Insets,
    /** 是否绘制底部区域的分隔线。 */
    footer_divider: bool,
    /** 是否绘制底部区域的立体边缘。 */
    footer_bevel: bool,
    /** 表面的立体边缘高度。 */
    elevation: u8,
    /** 用户请求取消时的回调。 */
    on_dismiss: Option<crate::NotificationHandler>,
    /** 界面关闭时的通知。 */
    on_close: Option<crate::NotificationHandler>,
}

impl MinecraftDialog {
    crate::layers::window_bindings!();

    /** 组装打开状态、可选局部区域和当前控件的初始配置。 */
    fn configured(open: Signal<bool>, viewport: Option<Binding<(f32, f32)>>) -> Self {
        Self {
            open,
            fullscreen: false.into(),
            custom: None,
            on_closed: None,
            fixed_height: false,
            request: None,
            leading_icon: None,
            header_padding: Insets::new(16., 10., 16., 10.),
            actions_alignment: MainAxisAlignment::Start,
            viewport,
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

    /** 使用整个可用视口布局弹窗。 */
    pub fn fullscreen(mut self, fullscreen: impl Into<Binding<bool>>) -> Self {
        self.fullscreen = fullscreen.into();
        self
    }
    /** 在内容起始端显示指定图标。 */
    pub fn leading_icon(mut self, leading_icon: impl Into<Binding<String>>) -> Self {
        self.leading_icon = Some(leading_icon.into());
        self
    }
    /** 设置标题区域内边距。 */
    pub fn header_padding(mut self, header_padding: impl Into<Insets>) -> Self {
        self.header_padding = header_padding.into();
        self
    }
    /** 设置操作按钮在操作区域内的对齐方式。 */
    pub fn actions_alignment(mut self, actions_alignment: MainAxisAlignment) -> Self {
        self.actions_alignment = actions_alignment;
        self
    }
    /** 返回 false 时保留对话框和当前焦点，不执行关闭回调。 */
    pub fn on_close_request(
        mut self,
        request: impl FnMut(MinecraftDialogCloseReason) -> bool + 'static,
    ) -> Self {
        self.request = Some(Rc::new(RefCell::new(request)));
        self
    }
    /** 设置标题栏文字。 */
    pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
        self.title = title.into();
        self
    }

    /** 设置默认正文，存在自定义正文时优先使用子组件。 */
    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = Some(text.into());
        self
    }

    /** 声明用于替换标题文字的子树。 */
    pub fn title_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.title_content = Some(Rc::new(compose));
        self
    }

    /** 声明对话框后方的页面。 */
    pub fn base(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.base = Some(Rc::new(compose));
        self
    }

    /** 使用整棵自定义布局，默认自动测量并在超过视口时滚动。 */
    pub fn show(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.custom = Some(Rc::new(compose));
        self
    }

    /** 本轮编辑会话实际离开后通知一次。外部关闭和卸载同样有独立原因。 */
    pub fn on_closed(mut self, callback: impl FnMut(MinecraftDialogCloseReason) + 'static) -> Self {
        self.on_closed = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 声明自定义正文。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /** 声明操作区，并将可从按钮回调调用的关闭句柄传给它。 */
    pub fn actions(
        mut self,
        compose: impl Fn(MinecraftDialogActions) -> Vec<Node> + 'static,
    ) -> Self {
        /* 组装时再读取回调，让 on_dismiss 不受 DSL 声明顺序影响。 */
        self.actions = Some(Rc::new(compose));
        self
    }

    /** 控制标题栏关闭按钮。无标题栏时隐藏按钮。 */
    pub fn show_close_button(mut self, show: impl Into<Binding<bool>>) -> Self {
        self.show_close = show.into();
        self
    }

    /** 持久对话框忽略遮罩点击和 Escape。 */
    pub fn persistent(mut self, persistent: bool) -> Self {
        self.persistent = persistent;
        self
    }

    /** 允许点击遮罩关闭。 */
    pub fn close_on_overlay(mut self, close: bool) -> Self {
        self.close_on_overlay = close;
        self
    }

    /** 允许按 Escape 关闭。 */
    pub fn close_on_escape(mut self, close: bool) -> Self {
        self.close_on_escape = close;
        self
    }

    /** 设置对话框首选逻辑宽度。 */
    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.width = width;
        }
        self
    }

    /** 设置对话框首选逻辑高度。 */
    pub fn height(mut self, height: f32) -> Self {
        if height.is_finite() && height > 0.0 {
            self.height = height;
            self.fixed_height = true;
        }
        self
    }

    /** 设置正文与对话框内缘之间的距离。 */
    pub fn content_padding(mut self, padding: impl Into<Insets>) -> Self {
        self.body_padding = padding.into();
        self
    }

    /** 设置正文中相邻组件的纵向间距。 */
    pub fn body_gap(mut self, gap: f32) -> Self {
        if gap.is_finite() && gap >= 0.0 {
            self.body_gap = gap;
        }
        self
    }

    /** 正文默认自动滚动。嵌入自带滚动的布局时可改用 `Disabled`。 */
    pub fn scroll_mode(mut self, mode: MinecraftDialogScrollMode) -> Self {
        self.scroll_mode = mode;
        self
    }

    /** 在 `Auto` 模式下共享正文滚动位置，例如在再次打开前将其重置。 */
    pub fn bind_body_offset(mut self, offset: impl Into<Signal<f32>>) -> Self {
        self.body_offset = Some(offset.into());
        self
    }

    /** 设置操作区高度。正文占据其余可用空间。 */
    pub fn action_height(mut self, height: f32) -> Self {
        if height.is_finite() && height >= 0.0 {
            self.action_height = height;
        }
        self
    }

    /** 控制操作区直接子项的排列。省略时按按钮数量、可用宽度和字号自动换行。 */
    pub fn stack_actions(mut self, stack: impl Into<Binding<bool>>) -> Self {
        self.stack_actions = Some(stack.into());
        self
    }

    /** 自定义操作区内边距，默认四边均为 16 逻辑像素。 */
    pub fn actions_padding(mut self, padding: impl Into<Insets>) -> Self {
        self.action_padding = padding.into();
        self
    }

    /** 在正文和操作区之间绘制分割线。默认关闭，线条占用操作区高度。 */
    pub fn footer_divider(mut self, show: bool) -> Self {
        self.footer_divider = show;
        self
    }

    /** 让操作区使用与标题栏相同的底色和矩阵边线。默认关闭。 */
    pub fn footer_bevel(mut self, show: bool) -> Self {
        self.footer_bevel = show;
        self
    }

    /** 设置对话框外投影级别。默认为 0，最大为 24。 */
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }

    /** 用户使用标题关闭按钮、操作区关闭句柄、遮罩或 Escape 关闭时调用。 */
    pub fn on_dismiss(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 遮罩点击或 Escape 关闭时，在通用关闭回调之后调用。 */
    pub fn on_close(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_close = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 组织标准正文或整棵自定义内容。 */
    fn contents(&self, height: f32, handle: MinecraftDialogActions) -> DialogContents {
        let actions = self.actions.as_ref().map(|compose| {
            let compose = compose.clone();
            let handle = handle.clone();
            Rc::new(move || compose(handle.clone())) as crate::NodeContent
        });
        DialogContents {
            handle,
            leading_icon: self.leading_icon.clone(),
            header_padding: self.header_padding,
            actions_alignment: self.actions_alignment,
            height,
            title: self.title.clone(),
            text: self.text.clone(),
            title_content: self.title_content.clone(),
            content: self.content.clone(),
            actions,
            stack_actions: self.stack_actions.clone(),
            show_close: self.show_close.clone(),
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

impl MinecraftDialog {
    /** 取得当前会话的操作句柄，隔离旧回调。 */
    fn session(&self, context: &mut ComponentContext<'_>) -> MinecraftDialogActions {
        let state = context.state(DialogState::default);
        let current = &mut state.current;
        if current
            .as_ref()
            .is_some_and(|session| !session.open.same_source(&self.open) || !session.active())
        {
            *current = None;
        }
        if current.is_none() {
            state.serial = state.serial.wrapping_add(1);
        }
        let serial = state.serial;
        let session = current
            .get_or_insert_with(|| {
                Rc::new(DialogSession {
                    serial,
                    open: self.open.clone(),
                    revision: self.open.revision(),
                    reason: Default::default(),
                    request: Default::default(),
                    dismiss: Default::default(),
                    close: Default::default(),
                    closed: Default::default(),
                })
            })
            .clone();
        /* 属性重声明可以替换回调，不应因此重置表单或触发一次关闭。 */
        session.request.replace(self.request.clone());
        session.dismiss.replace(self.on_dismiss.clone());
        session.close.replace(self.on_close.clone());
        session.closed.replace(self.on_closed.clone());
        let actions = MinecraftDialogActions {
            session: Rc::downgrade(&session),
        };
        context.effect("dialog/session", session.serial, move || {
            move || session.finish()
        });
        actions
    }

    /** 为模态内容配置实际宽度和布局约束。 */
    fn surface(
        &self,
        context: &ComponentContext<'_>,
        size: (f32, f32),
        actions: MinecraftDialogActions,
    ) -> Node {
        let (width, height) = size;
        let Some(body) = &self.custom else {
            return self
                .contents(height, actions.clone())
                .into_node(width, context.layout())
                .with_context(Rc::new(actions));
        };
        let mut padding = self.body_padding;
        padding.top = padding.top.min(height * 0.2);
        padding.bottom = padding.bottom.min(height * 0.2);
        padding.left = padding.left.min(width * 0.2);
        padding.right = padding.right.min(width * 0.2);
        let view = Node::component(
            "editor",
            Layout::default(),
            CustomBody {
                content: body.clone(),
                gap: self.body_gap,
            },
        );
        let layout = Layout {
            width: Some(width),
            max_height: Some(height),
            padding: Some(padding),
            ..Layout::default()
        };
        let node = if self.scroll_mode == MinecraftDialogScrollMode::Disabled {
            Node::column("dialog", layout.with_height(height), 0., vec![view])
        } else {
            let mut scroll = MinecraftScrollView::new(Vec::new())
                .with_children()
                .frame(true)
                .scrollbar_placement(crate::MinecraftScrollbarPlacement::Overlay);
            if let Some(offset) = &self.body_offset {
                scroll = scroll.bind_offset(offset.clone());
            }
            Node::component_with_children(
                "dialog",
                layout.with_height(Length::Auto),
                scroll,
                0.,
                vec![view],
            )
        };
        node.with_context(Rc::new(actions))
    }
}

/** 为整棵自定义对话框内容提供关闭句柄。 */
struct CustomBody {
    /** 负责构建内部内容的声明。 */
    content: crate::NodeContent,
    /** 相邻内容之间的逻辑间距。 */
    gap: f32,
}

impl Component for CustomBody {
    /** 按声明间距排列自定义对话框的内容。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(Rect::new(0.)).with_children(self.gap, (self.content)())
    }
}

impl Component for MinecraftDialog {
    /** 判断此节点是否脱离普通文档流布局。 */
    fn outside_flow(&self) -> bool {
        self.base.is_none()
    }

    /** 将对话框的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let (viewport_width, viewport_height) = self.viewport_size(context);
        let mut children = Vec::new();
        if let Some(compose) = &self.base {
            children.push(Node::column(
                "base",
                Layout::default().with_height(viewport_height),
                0.,
                compose(),
            ));
        }
        let base_height = if self.base.is_some() {
            viewport_height
        } else {
            0.
        };
        if !self.open.get() {
            context.state(DialogState::default).current = None;
            return Element::new(Rect::new(base_height)).with_children(0., children);
        }

        let actions = self.session(context);
        let scrim = context
            .inherited::<MinecraftTheme>()
            .map_or(ORE_COLORS.scrim, |theme| theme.scrim);
        let escape = actions.clone();
        let allow_escape = self.close_on_escape && !self.persistent;
        let mut floating = Floating::new(FloatingPosition::new(
            FloatingSide::Bottom,
            FloatingAlign::Center,
            0.,
        ))
        .modal(scrim)
        .modal_margin(0.)
        .on_key(move |key| {
            if key != Key::Escape {
                return (false, None);
            }
            if allow_escape {
                escape.try_close(MinecraftDialogCloseReason::Escape);
            }
            (true, None)
        });
        if self.close_on_overlay && !self.persistent {
            let outside = actions.clone();
            floating = floating.on_outside(move || {
                outside.try_close(MinecraftDialogCloseReason::Overlay);
            });
        }
        let preferred_width = if self.outside_flow() {
            context.layout().width.unwrap_or(self.width)
        } else {
            self.width
        };
        let preferred_height = if self.outside_flow() {
            context.layout().height.unwrap_or(self.height)
        } else {
            self.height
        };
        let height =
            if self.custom.is_some() && !self.fixed_height && context.layout().height.is_none() {
                viewport_height
            } else {
                preferred_height
            };
        let size = if self.fullscreen.get() {
            (viewport_width.max(0.), viewport_height.max(0.))
        } else {
            (
                dialog_extent(preferred_width, viewport_width),
                dialog_extent(height, viewport_height),
            )
        };
        let surface = self.surface(context, size, actions);
        /* 新打开的会话拥有独立编辑草稿。缩放、横竖屏切换和重声明复用同一会话。 */
        let identity = format!("modal-{}", context.state(DialogState::default).serial);
        children.push(Node::floating(
            identity,
            Layout::default(),
            floating,
            None,
            Some(surface),
        ));
        Element::new(Rect::new(base_height)).with_children(0., children)
    }
}

/** 组合标准对话框的标题、正文和操作区。 */
#[derive(Clone)]
struct DialogContents {
    /** 当前表单的操作句柄。 */
    handle: MinecraftDialogActions,
    /** 内容起始侧的图标。 */
    leading_icon: Option<Binding<String>>,
    /** 标题区内边距。 */
    header_padding: Insets,
    /** 操作按钮的对齐方式。 */
    actions_alignment: MainAxisAlignment,
    /** 逻辑高度，供测量与绘制使用。 */
    height: f32,
    /** 标题文案。 */
    title: Binding<String>,
    /** 当前显示的文字。 */
    text: Option<Binding<String>>,
    /** 替换默认标题的组合内容。 */
    title_content: Option<crate::NodeContent>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 构建操作区域的内容。 */
    actions: Option<crate::NodeContent>,
    /** 是否将操作按钮改为纵向排列。 */
    stack_actions: Option<Binding<bool>>,
    /** 是否显示关闭按钮。 */
    show_close: Binding<bool>,
    /** 正文区域内边距。 */
    body_padding: Insets,
    /** 正文子项之间的逻辑间距。 */
    body_gap: f32,
    /** 短屏下的滚动范围配置。 */
    scroll_mode: MinecraftDialogScrollMode,
    /** 正文区域的滚动偏移。 */
    body_offset: Option<Signal<f32>>,
    /** 操作区域的逻辑高度。 */
    action_height: f32,
    /** 操作区域内边距。 */
    action_padding: Insets,
    /** 是否绘制底部区域的分隔线。 */
    footer_divider: bool,
    /** 是否绘制底部区域的立体边缘。 */
    footer_bevel: bool,
    /** 表面的立体边缘高度。 */
    elevation: u8,
}

impl Component for DialogContents {
    /** 结合继承的主题生成对话框内部布局。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let theme = context.inherited::<MinecraftTheme>();
        let theme = theme.as_deref().unwrap_or(&ORE_COLORS);
        let title = self.title.get();
        let frame = context.layout().border_edges.insets(FRAME_WIDTH);
        let available = (self.height - frame.top - frame.bottom).max(0.0);
        let width = context.available_width();
        let mut children = Vec::with_capacity(3);
        let header_height =
            if !title.is_empty() || self.title_content.is_some() || self.leading_icon.is_some() {
                let size = context.font_size(20.0);
                let title_width = (width
                    - self.header_padding.left
                    - self.header_padding.right
                    - if self.leading_icon.is_some() { 36. } else { 0. }
                    - if self.show_close.get() {
                        CLOSE_SIZE + 12.0
                    } else {
                        0.0
                    })
                .max(0.0);
                let label = Label::new(title.clone(), size, theme.text)
                    .with_metrics(context.inherited::<TextMetrics>())
                    .wrap(true);
                let lines = label
                    .height_for_width(title_width)
                    .min(2.0 * label.height());
                let height = HEADER_HEIGHT
                    .max(lines + self.header_padding.top + self.header_padding.bottom)
                    .min(available * 0.45);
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
                    let minimum = context.font_size(104.0);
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
        let mut action_height = context.font_size(17.0).max(17.0) + 23.0;
        if actions.len() == 1 {
            /* 显式声明的行、列或自定义操作面板沿用调用方提供的可用高度。 */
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
        /* 软键盘挤压窗口时，正文与过高的操作区分别滚动，保留可聚焦的按钮。 */
        let remaining = available - header_height;
        let body_min = if self.content.is_some() || self.text.is_some() {
            (context.font_size(16.0) + 24.0).min(remaining * 0.45)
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
                Node::row(
                    "buttons",
                    Layout {
                        justify: self.actions_alignment,
                        ..Layout::default()
                    },
                    ACTION_GAP,
                    actions,
                )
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
    /** 计算标题、正文和底部操作区的布局。 */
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

    /** 创建对话框标题与关闭入口。 */
    fn header(&self, title: String, height: f32, size: f32, color: u32) -> Node {
        let budget = (height - size - 7.).max(0.);
        let scale =
            (budget / (self.header_padding.top + self.header_padding.bottom).max(1.)).min(1.);
        let mut padding = self.header_padding;
        padding.top *= scale;
        padding.bottom *= scale;
        let content_height = (height - padding.top - padding.bottom).max(0.);
        let layout = Layout {
            height: Some(height),
            padding: Some(padding),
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
        if let Some(icon) = &self.leading_icon {
            row.insert(0, crate::media::icon_node::named_icon(icon));
        }
        if self.show_close.get() {
            let size = Layout {
                width: Some(CLOSE_SIZE.min(content_height)),
                height: Some(CLOSE_SIZE.min(content_height)),
                ..Layout::default()
            };
            row.push(Node::component(
                "close",
                size,
                DialogClose(self.handle.clone()),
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

    /** 生成短屏下可滚动的正文。 */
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
        /* 普通列将剩余高度传递给子布局，避免外层滚动视口按自然高度测量它。 */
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

    /** 构造底部操作区并应用分隔线样式。 */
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

/** 标准对话框顶部的标题与关闭入口。 */
#[derive(Clone, Copy)]
struct Header(/** 对话框标题栏使用的背景色。 */ u32);

impl Component for Header {
    /** 把对话框标题栏的外观转为绘制元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(*self)
    }
}

impl ElementExt for Header {
    /** 为标题栏预留标准高度。 */
    fn height(&self) -> f32 {
        HEADER_HEIGHT
    }

    /** 绘制标题栏的色带与立体边框。 */
    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        /* 标题已位于外框内，矩阵的底边同时分隔正文。 */
        paint_dialog_band(out, bounds, self.0);
    }
}

/** 在给定边界内绘制对话框色带。 */
fn paint_dialog_band(out: &mut Vec<Command>, bounds: Bounds, color: u32) {
    paint_matrix(out, bounds, Bevel::highlighted(color, 20, 10));
}

/** 绘制操作区背景、分隔线和底部边缘。 */
#[derive(Clone, Copy)]
struct FooterBackground {
    /** 分隔线的绘制配置。 */
    divider: Option<u32>,
    /** 是否绘制底部立体边缘。 */
    bevel: Option<u32>,
}

impl Component for FooterBackground {
    /** 生成对话框底部操作区的背景元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(*self)
    }
}

impl ElementExt for FooterBackground {
    /** 操作区背景跟随子内容确定高度。 */
    fn height(&self) -> f32 {
        0.0
    }

    /** 填充对话框底部区域并绘制分隔色带。 */
    fn paint(&self, mut bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        if let Some(color) = self.divider {
            let line_height = FRAME_WIDTH.min(bounds.height);
            rect(out, bounds.x, bounds.y, bounds.width, line_height, color);
            /* 分割线占用独立一行，使矩阵上沿的亮边保持完整。 */
            bounds.y += line_height;
            bounds.height -= line_height;
        }
        if let Some(color) = self.bevel {
            paint_dialog_band(out, bounds, color);
        }
    }
}

/** 对话框表面的尺寸和边框绘制。 */
struct DialogFrame {
    /** 前景或表面的颜色覆盖值。 */
    color: u32,
    /** 外框颜色。 */
    border: u32,
    /** 表面的立体边缘高度。 */
    elevation: Elevation,
}

impl ElementExt for DialogFrame {
    /** 提供参与相邻边框合并的边缘信息。 */
    fn border_frame(&self) -> Option<BorderFrame> {
        Some(BorderFrame::new(self.border, BorderEdges::ALL).with_insets())
    }

    /** 对话框外框由内容布局决定高度。 */
    fn height(&self) -> f32 {
        0.0
    }

    /** 按边线配置绘制对话框外框。 */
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

/** 处理可独立聚焦的关闭按钮。 */
struct DialogClose(/** 向所属对话框发送关闭请求的操作句柄。 */ MinecraftDialogActions);

impl Component for DialogClose {
    /** 连接关闭图标的激活事件与对话框关闭请求。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let dialog = self.0.clone();
        Element::new(CloseIcon).with_activation(Activation::button(false.into(), move |_| {
            dialog.try_close(MinecraftDialogCloseReason::CloseButton);
            None
        }))
    }
}

/** 绘制对话框的关闭图标。 */
struct CloseIcon;

impl ElementExt for CloseIcon {
    /** 为对话框关闭按钮预留方形空间。 */
    fn height(&self) -> f32 {
        CLOSE_SIZE
    }

    /** 绘制对话框关闭图标及交互反馈。 */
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

/** 调用已注册的对话框通知函数。 */
fn invoke(callback: Option<&crate::NotificationHandler>) {
    if let Some(callback) = callback {
        callback.borrow_mut()();
    }
}

/** 直接从构造器取值，防止文档按布尔类型猜测默认值。 */
#[cfg(test)]
#[test]
fn documented_default_show_close_button() {
    let control = MinecraftDialog::unbound();
    crate::verify_default(
        "MinecraftDialog.show_close_button",
        control.show_close.get(),
    );
    assert!(!control.show_close_button(false).show_close.get());
}
