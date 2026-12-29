/*! 使用模态对话框承载确认、取消和危险操作。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets, Layout,
    Node, Signal, TextMetrics, VisualState,
};

use crate::{
    MinecraftDialogActions, MinecraftDialogCloseReason,
    minecraft_button::{MinecraftButton, MinecraftButtonVariant},
    minecraft_dialog::{DEFAULT_WIDTH, MinecraftDialog, dialog_extent},
    ore_ui::rect,
    oreui_colors::{BACKGROUND, SURFACE_LIGHT},
};

/** 确认和取消按钮的标准高度。 */
const ACTION_HEIGHT: f32 = 40.0;
/** 相邻操作按钮的间隔。 */
const ACTION_GAP: f32 = 8.0;
/** 确认操作区内部留白。 */
const ACTION_INSET: f32 = 16.0;
/** 确认操作区的边线宽度。 */
const ACTION_BORDER: f32 = 2.0;

/** 确认框。点击确认或取消后关闭，点击背景保留当前决策。 */
pub struct MinecraftConfirm {
    /** 当前是否展开或显示。 */
    open: Signal<bool>,
    /** 宿主提供的可用逻辑视口。 */
    viewport: Option<Binding<(f32, f32)>>,
    /** 允许拒绝关闭的检查函数。 */
    guard: Option<crate::EventHandler<MinecraftDialogCloseReason, bool>>,
    /** 关闭流程结束后发送的通知。 */
    closed: Option<crate::EventHandler<MinecraftDialogCloseReason>>,
    /** 标题文案。 */
    title: Option<Binding<String>>,
    /** 确认按钮文案。 */
    confirm_text: Option<Binding<String>>,
    /** 取消按钮文案。 */
    cancel_text: Option<Binding<String>>,
    /** 是否使用高风险操作配色。 */
    danger: Binding<bool>,
    /** 是否显示关闭按钮。 */
    show_close: Binding<bool>,
    /** 是否将操作按钮改为纵向排列。 */
    stack_actions: Option<Binding<bool>>,
    /** 布局使用的逻辑宽度。 */
    width: Option<f32>,
    /** 逻辑高度，供测量与绘制使用。 */
    height: Option<f32>,
    /** 表面的立体边缘高度。 */
    elevation: u8,
    /** 覆盖区域下方的内容。 */
    base: Option<crate::NodeContent>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 确认操作被接受后的回调。 */
    on_confirm: Option<crate::NotificationHandler>,
    /** 取消操作被接受后的回调。 */
    on_cancel: Option<crate::NotificationHandler>,
    /** 界面关闭时的通知。 */
    on_close: Option<crate::NotificationHandler>,
}

impl MinecraftConfirm {
    /** 所有用户请求先检查，拒绝后不会执行确认或取消回调。 */
    pub fn on_close_request(
        mut self,
        guard: impl FnMut(MinecraftDialogCloseReason) -> bool + 'static,
    ) -> Self {
        self.guard = Some(Rc::new(RefCell::new(guard)));
        self
    }

    /** 只在本轮确认会话退出时发送一次。 */
    pub fn on_closed(mut self, closed: impl FnMut(MinecraftDialogCloseReason) + 'static) -> Self {
        self.closed = Some(Rc::new(RefCell::new(closed)));
        self
    }

    crate::layers::window_bindings!();

    /** 组装打开状态、可选局部区域和当前控件的初始配置。 */
    fn configured(open: Signal<bool>, viewport: Option<Binding<(f32, f32)>>) -> Self {
        Self {
            open,
            viewport,
            guard: None,
            closed: None,
            title: None,
            confirm_text: None,
            cancel_text: None,
            danger: false.into(),
            show_close: false.into(),
            stack_actions: None,
            width: None,
            height: None,
            elevation: 0,
            base: None,
            content: None,
            on_confirm: None,
            on_cancel: None,
            on_close: None,
        }
    }

    /** 设置窗口标题，支持语言绑定。 */
    pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
        self.title = Some(title.into());
        self
    }

    /** 设置确认按钮文案。 */
    pub fn confirm_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.confirm_text = Some(text.into());
        self
    }

    /** 设置取消按钮文案。 */
    pub fn cancel_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.cancel_text = Some(text.into());
        self
    }

    /** 危险操作使用红色确认按钮。 */
    pub fn danger(mut self, danger: impl Into<Binding<bool>>) -> Self {
        self.danger = danger.into();
        self
    }

    /** 显示标题栏右侧的关闭按钮。该按钮会取消操作。 */
    pub fn show_close_button(mut self, show: impl Into<Binding<bool>>) -> Self {
        self.show_close = show.into();
        self
    }

    /** 强制纵排或横排。未指定时根据两段按钮文案的实际宽度自动排列。 */
    pub fn stack_actions(mut self, stack: impl Into<Binding<bool>>) -> Self {
        self.stack_actions = Some(stack.into());
        self
    }

    /** 设置窗口首选宽度，单位为逻辑像素。 */
    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.width = Some(width);
        }
        self
    }

    /** 设置窗口首选高度，单位为逻辑像素。 */
    pub fn height(mut self, height: f32) -> Self {
        if height.is_finite() && height > 0.0 {
            self.height = Some(height);
        }
        self
    }

    /** 设置确认框外投影级别。默认为 0，最大为 24。 */
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }

    /** 声明确认框后方的页面内容。 */
    pub fn base(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.base = Some(Rc::new(compose));
        self
    }

    /** 声明说明和预览等正文内容。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /** 在用户选择确认时触发。 */
    pub fn on_confirm(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_confirm = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 用户点击取消、标题栏关闭或按 Escape 时触发一次。 */
    pub fn on_cancel(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_cancel = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 用户按 Escape 关闭时触发对话框的关闭事件。 */
    pub fn on_close(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_close = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

impl Component for MinecraftConfirm {
    /** 判断此节点是否脱离普通文档流布局。 */
    fn outside_flow(&self) -> bool {
        self.base.is_none()
    }
    /** 将确认对话框的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let viewport = self.viewport_size(context);
        let cancel = self.on_cancel.clone();
        let close = self.on_close.clone();
        let cancel_text = caption(self.cancel_text.clone(), "Cancel");
        let confirm_text = caption(self.confirm_text.clone(), "Confirm");
        let font_size = context.font_size(17.0);
        let stacked = self.stack_actions.as_ref().map_or_else(
            || {
                let metrics = context.inherited::<TextMetrics>();
                let width = dialog_extent(self.width.unwrap_or(DEFAULT_WIDTH), viewport.0);
                let available = (width - 2.0 * (ACTION_BORDER + ACTION_INSET) - ACTION_GAP) * 0.5;
                [cancel_text.get(), confirm_text.get()].iter().any(|label| {
                    let measured = TextMetrics::measure_with(
                        metrics.as_deref(),
                        label,
                        font_size,
                        f32::INFINITY,
                    );
                    measured.width().ceil() + 24.0 > available || available < 96.0
                })
            },
            Binding::get,
        );
        let button_height = ACTION_HEIGHT.max(font_size + 20.0);
        let footer_height = action_height(stacked, button_height);
        let actions = ConfirmActions {
            cancel_text,
            confirm_text,
            danger: self.danger.clone(),
            stacked,
            button_height,
            cancel: cancel.clone(),
            confirm: self.on_confirm.clone(),
        };
        let mut dialog = MinecraftDialog::new(self.open.clone(), viewport)
            .title(caption(self.title.clone(), "Confirm"))
            .elevation(self.elevation)
            .show_close_button(self.show_close.clone())
            .close_on_overlay(false)
            .close_on_escape(true)
            .action_height(footer_height)
            .actions_padding(0.0)
            .actions(move |_| {
                vec![Node::component(
                    "confirm_actions",
                    Layout::default().with_height(footer_height),
                    actions.clone(),
                )]
            })
            .on_dismiss(move || invoke(cancel.as_ref()))
            .on_close(move || invoke(close.as_ref()));
        if let Some(guard) = self.guard.clone() {
            dialog = dialog.on_close_request(move |reason| (guard.borrow_mut())(reason));
        }
        if let Some(closed) = self.closed.clone() {
            dialog = dialog.on_closed(move |reason| (closed.borrow_mut())(reason));
        }
        if let Some(width) = self.width {
            dialog = dialog.width(width);
        }
        if let Some(height) = self.height {
            /* 为自适应新增的按钮行保留空间，尽量保住正文原有可视高度。 */
            let extra = if self.stack_actions.is_none() {
                footer_height - action_height(false, ACTION_HEIGHT)
            } else {
                0.0
            };
            dialog = dialog.height(height + extra);
        }
        if let Some(base) = &self.base {
            let base = base.clone();
            dialog = dialog.base(move || base());
        }
        if let Some(content) = &self.content {
            let content = content.clone();
            dialog = dialog.content(move || content());
        }
        dialog.render(context)
    }
}

/** 计算确认对话框中操作区所需高度。 */
fn action_height(stacked: bool, button_height: f32) -> f32 {
    let extra_row = if stacked {
        button_height + ACTION_GAP
    } else {
        0.0
    };
    ACTION_INSET * 2.0 + ACTION_BORDER + button_height + extra_row
}

/** 取得确认操作实际显示的标题。 */
fn caption(text: Option<Binding<String>>, fallback: &'static str) -> Binding<String> {
    match text {
        Some(text) => Binding::derive(move || {
            let text = text.get();
            if text.is_empty() {
                fallback.into()
            } else {
                text
            }
        }),
        None => fallback.into(),
    }
}

/** 调用已注册的确认对话框通知函数。 */
fn invoke(callback: Option<&crate::NotificationHandler>) {
    if let Some(callback) = callback {
        callback.borrow_mut()();
    }
}

/** 复用对话框关闭流程的确认与取消操作。 */
#[derive(Clone)]
struct ConfirmActions {
    /** 取消按钮文案。 */
    cancel_text: Binding<String>,
    /** 确认按钮文案。 */
    confirm_text: Binding<String>,
    /** 是否使用高风险操作配色。 */
    danger: Binding<bool>,
    /** 是否纵向排列操作按钮。 */
    stacked: bool,
    /** 操作按钮的逻辑高度。 */
    button_height: f32,
    /** 取消操作及其回调。 */
    cancel: Option<crate::NotificationHandler>,
    /** 确认操作的回调。 */
    confirm: Option<crate::NotificationHandler>,
}

impl Component for ConfirmActions {
    /** 从所属对话框取得关闭操作并构造确认按钮区。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let actions = context.require::<MinecraftDialogActions>();
        let confirm_style = if self.danger.get() {
            MinecraftButtonVariant::Danger
        } else {
            MinecraftButtonVariant::Primary
        };
        let children = vec![
            self.button(
                &actions,
                "cancel",
                self.cancel_text.clone(),
                MinecraftButtonVariant::Secondary,
                self.cancel.clone(),
            ),
            self.button(
                &actions,
                "confirm",
                self.confirm_text.clone(),
                confirm_style,
                self.confirm.clone(),
            ),
        ];
        let layout = Layout {
            padding: Some(Insets::new(
                ACTION_INSET,
                ACTION_INSET + ACTION_BORDER,
                ACTION_INSET,
                ACTION_INSET,
            )),
            ..Layout::default()
        };
        /* 方向变化时结构仍使用同一 ID，保留操作按钮的焦点。 */
        let body = if self.stacked {
            Node::column("buttons", layout, ACTION_GAP, children)
        } else {
            Node::row("buttons", layout, ACTION_GAP, children)
        };
        Element::new(ActionBackground).with_children(0.0, vec![body])
    }
}

impl ConfirmActions {
    /** 为确认或取消操作创建按钮。 */
    fn button(
        &self,
        handle: &MinecraftDialogActions,
        id: &str,
        text: Binding<String>,
        style: MinecraftButtonVariant,
        callback: Option<crate::NotificationHandler>,
    ) -> Node {
        let handle = handle.clone();
        let reason = if id == "confirm" {
            MinecraftDialogCloseReason::Confirm
        } else {
            MinecraftDialogCloseReason::Cancel
        };
        let button = MinecraftButton::new(text)
            .variant(style)
            .on_activate(move |_| {
                if handle.try_close(reason) {
                    invoke(callback.as_ref());
                }
            });
        Node::component(
            id,
            Layout {
                height: Some(self.button_height),
                ..Layout::default()
            },
            button,
        )
    }
}

/** 确认操作区域的底色和边缘。 */
struct ActionBackground;

impl ElementExt for ActionBackground {
    /** 确认操作区的背景随按钮布局确定高度。 */
    fn height(&self) -> f32 {
        0.0
    }

    /** 绘制确认操作区的底色和边线。 */
    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        rect(
            out,
            bounds.x,
            bounds.y,
            bounds.width,
            bounds.height,
            BACKGROUND,
        );
        rect(
            out,
            bounds.x,
            bounds.y,
            bounds.width,
            ACTION_BORDER.min(bounds.height),
            SURFACE_LIGHT,
        );
    }
}
