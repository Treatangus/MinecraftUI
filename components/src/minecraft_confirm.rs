//! 使用模态对话框承载确认、取消和危险操作。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets, Layout,
    Node, Signal, TextMetrics, VisualState,
};

use crate::{
    minecraft_button::{MinecraftButton, MinecraftButtonStyle},
    minecraft_dialog::{DEFAULT_WIDTH, MinecraftDialog, dialog_extent},
    ore_ui::rect,
    oreui_colors::{BACKGROUND, SURFACE_LIGHT},
};

const ACTION_HEIGHT: f32 = 40.0;
const ACTION_GAP: f32 = 8.0;
const ACTION_INSET: f32 = 16.0;
const ACTION_BORDER: f32 = 2.0;
type Callback = Rc<RefCell<dyn FnMut()>>;
type Slot = Rc<dyn Fn() -> Vec<Node>>;

/// 确认框。点击确认或取消后关闭，点击背景保留当前决策。
pub struct MinecraftConfirm {
    open: Signal<bool>,
    viewport: Binding<(f32, f32)>,
    title: Option<Binding<String>>,
    confirm_text: Option<Binding<String>>,
    cancel_text: Option<Binding<String>>,
    danger: Binding<bool>,
    show_close: Binding<bool>,
    stack_actions: Option<Binding<bool>>,
    width: Option<f32>,
    height: Option<f32>,
    elevation: u8,
    base: Option<Slot>,
    content: Option<Slot>,
    on_confirm: Option<Callback>,
    on_cancel: Option<Callback>,
    on_close: Option<Callback>,
}

impl MinecraftConfirm {
    /// 创建与应用的可见性和逻辑视口尺寸绑定的确认框。
    pub fn new(open: Signal<bool>, viewport: impl Into<Binding<(f32, f32)>>) -> Self {
        Self {
            open,
            viewport: viewport.into(),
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

    /// 设置窗口标题，支持语言绑定。
    pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// 设置确认按钮文案。
    pub fn confirm_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.confirm_text = Some(text.into());
        self
    }

    /// 设置取消按钮文案。
    pub fn cancel_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.cancel_text = Some(text.into());
        self
    }

    /// 危险操作使用红色确认按钮。
    pub fn danger(mut self, danger: impl Into<Binding<bool>>) -> Self {
        self.danger = danger.into();
        self
    }

    /// 显示标题栏右侧的关闭按钮。该按钮会取消操作。
    pub fn show_close(mut self, show: impl Into<Binding<bool>>) -> Self {
        self.show_close = show.into();
        self
    }

    /// 强制纵排或横排。未指定时根据两段按钮文案的实际宽度自动排列。
    pub fn stack_actions(mut self, stack: impl Into<Binding<bool>>) -> Self {
        self.stack_actions = Some(stack.into());
        self
    }

    /// 设置窗口首选宽度，单位为逻辑像素。
    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.width = Some(width);
        }
        self
    }

    /// 设置窗口首选高度，单位为逻辑像素。
    pub fn height(mut self, height: f32) -> Self {
        if height.is_finite() && height > 0.0 {
            self.height = Some(height);
        }
        self
    }

    /// 设置确认框外投影级别。默认为 0，最大为 24。
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }

    /// 声明确认框后方的页面内容。
    pub fn base(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.base = Some(Rc::new(compose));
        self
    }

    /// 声明说明和预览等正文内容。
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /// 在用户选择确认时触发。
    pub fn on_confirm(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_confirm = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /// 用户点击取消、标题栏关闭或按 Escape 时触发一次。
    pub fn on_cancel(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_cancel = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /// 用户按 Escape 关闭时触发对话框的关闭事件。
    pub fn on_close(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_close = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

impl Component for MinecraftConfirm {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let cancel = self.on_cancel.clone();
        let close = self.on_close.clone();
        let cancel_text = caption(self.cancel_text.clone(), "Cancel");
        let confirm_text = caption(self.confirm_text.clone(), "Confirm");
        let font_size = cx.font_size(17.0);
        let stacked = self.stack_actions.as_ref().map_or_else(
            || {
                let metrics = cx.inherited::<TextMetrics>();
                let width =
                    dialog_extent(self.width.unwrap_or(DEFAULT_WIDTH), self.viewport.get().0);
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
            open: self.open.clone(),
            cancel_text,
            confirm_text,
            danger: self.danger.clone(),
            stacked,
            button_height,
            cancel: cancel.clone(),
            confirm: self.on_confirm.clone(),
        };
        let mut dialog = MinecraftDialog::new(self.open.clone(), self.viewport.clone())
            .title(caption(self.title.clone(), "Confirm"))
            .elevation(self.elevation)
            .show_close(self.show_close.clone())
            .close_on_overlay(false)
            .close_on_escape(true)
            .action_height(footer_height)
            .action_padding(0.0.into())
            .actions(move |_| {
                vec![Node::component(
                    "confirm_actions",
                    Layout::default().with_height(footer_height),
                    actions.clone(),
                )]
            })
            .on_dismiss(move || invoke(cancel.as_ref()))
            .on_close(move || invoke(close.as_ref()));
        if let Some(width) = self.width {
            dialog = dialog.width(width);
        }
        if let Some(height) = self.height {
            // 为自适应新增的按钮行保留空间，尽量保住正文原有可视高度。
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
        dialog.render(cx)
    }
}

fn action_height(stacked: bool, button_height: f32) -> f32 {
    let extra_row = if stacked {
        button_height + ACTION_GAP
    } else {
        0.0
    };
    ACTION_INSET * 2.0 + ACTION_BORDER + button_height + extra_row
}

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

fn invoke(callback: Option<&Callback>) {
    if let Some(callback) = callback {
        callback.borrow_mut()();
    }
}

#[derive(Clone)]
struct ConfirmActions {
    open: Signal<bool>,
    cancel_text: Binding<String>,
    confirm_text: Binding<String>,
    danger: Binding<bool>,
    stacked: bool,
    button_height: f32,
    cancel: Option<Callback>,
    confirm: Option<Callback>,
}

impl Component for ConfirmActions {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let confirm_style = if self.danger.get() {
            MinecraftButtonStyle::Red
        } else {
            MinecraftButtonStyle::Green
        };
        let children = vec![
            self.button(
                "cancel",
                self.cancel_text.clone(),
                MinecraftButtonStyle::Gray,
                self.cancel.clone(),
            ),
            self.button(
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
        // 方向变化时结构仍使用同一 ID，保留操作按钮的焦点。
        let body = if self.stacked {
            Node::column("buttons", layout, ACTION_GAP, children)
        } else {
            Node::row("buttons", layout, ACTION_GAP, children)
        };
        Element::new(ActionBackground).with_children(0.0, vec![body])
    }
}

impl ConfirmActions {
    fn button(
        &self,
        id: &str,
        text: Binding<String>,
        style: MinecraftButtonStyle,
        callback: Option<Callback>,
    ) -> Node {
        let open = self.open.clone();
        let button = MinecraftButton::with_text(text)
            .style(style)
            .on_activate(move |_| {
                if open.get() {
                    invoke(callback.as_ref());
                    open.set(false);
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

struct ActionBackground;

impl ElementExt for ActionBackground {
    fn height(&self) -> f32 {
        0.0
    }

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
