/*! 带操作按钮和自动关闭的视口消息条。 */

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use minecraftui_runtime::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt,
    Floating, FloatingAlign, FloatingPosition, FloatingSide, Insets, Layout, Node, Rect, Signal,
    Sound, VisualState,
};

use crate::{
    ore_ui::{Bevel, Elevation, animation_progress, label, paint_framed, rect},
    oreui_colors::{ERROR, INK, POPUP_INFO, POPUP_WARNING, PRIMARY, SURFACE, TEXT},
};

/** 短消息条与视口边缘之间的距离。 */
const EDGE: f32 = 24.0;
/** 短消息条的最大宽度。 */
const MAX_WIDTH: f32 = 560.0;
/** 短消息条的标准高度。 */
const HEIGHT: f32 = 56.0;
/** 短消息入场与退场的动画时长，单位为毫秒。 */
const MOTION_MS: u64 = 160;

/** 由用户操作或超时引起的关闭。外部代码直接修改 open 不触发用户事件。 */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinecraftSnackbarCloseReason {
    /** 用户触发内容区操作。 */
    Action,
    /** 用户或宿主主动关闭。 */
    Dismissed,
    /** 到达自动关闭时间。 */
    Timeout,
}

/** 消息条在视口内的停靠边。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftSnackbarLocation {
    /** 位于上方。 */
    Top,
    /** 位于下方。 */
    #[default]
    Bottom,
}

/** 消息条按提示级别采用的颜色预设。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftSnackbarVariant {
    /** 采用默认样式。 */
    #[default]
    Default,
    /** 成功提示。 */
    Success,
    /** 错误提示。 */
    Error,
    /** 警告提示。 */
    Warning,
    /** 一般信息提示。 */
    Info,
}

impl MinecraftSnackbarVariant {
    /** 解析当前变体所需的主题颜色。 */
    fn colors(self) -> (u32, u32) {
        match self {
            Self::Default => (SURFACE, TEXT),
            Self::Success => (PRIMARY, TEXT),
            Self::Error => (ERROR, TEXT),
            Self::Warning => (POPUP_WARNING, INK),
            Self::Info => (POPUP_INFO, TEXT),
        }
    }
}

/** 消息条停靠于窗口顶部或底部，不占内容布局空间。 */
pub struct MinecraftSnackbar {
    /** 当前是否展开或显示。 */
    open: Option<Signal<bool>>,
    /** 当前显示的文字。 */
    text: Binding<String>,
    /** 自动消失前的停留时长，单位为毫秒。 */
    timeout: u64,
    /** 内容区域的停靠位置。 */
    location: MinecraftSnackbarLocation,
    /** 当前选用的外观预设。 */
    variant: MinecraftSnackbarVariant,
    /** 用户可触发的操作。 */
    action: Option<(Binding<String>, crate::NotificationHandler)>,
    /** 界面关闭时的通知。 */
    on_close: Option<crate::NotificationHandler>,
    /** 是否显示关闭入口。 */
    closable: bool,
    /** 消息完成时通知调用方的关闭原因。 */
    on_result: Option<crate::EventHandler<MinecraftSnackbarCloseReason>>,
    /** 表面的立体边缘高度。 */
    elevation: u8,
}

impl MinecraftSnackbar {
    /** 通过外部开关信号创建临时消息条。 */
    pub fn new(open: Signal<bool>, text: impl Into<Binding<String>>) -> Self {
        Self::notice(text).bind_open(open)
    }

    /** 创建挂载时展示一次的消息。重声明保留已经关闭的状态。 */
    pub fn notice(text: impl Into<Binding<String>>) -> Self {
        Self {
            open: None,
            text: text.into(),
            timeout: 4000,
            location: MinecraftSnackbarLocation::Bottom,
            variant: MinecraftSnackbarVariant::Default,
            action: None,
            on_close: None,
            closable: false,
            on_result: None,
            elevation: 0,
        }
    }

    /** 绑定外部打开信号，便于重复展示同一个消息条。 */
    pub fn bind_open(mut self, open: impl Into<Signal<bool>>) -> Self {
        self.open = Some(open.into());
        self
    }

    /** 自动关闭时间以毫秒为单位，零表示由调用者或操作按钮关闭。 */
    pub fn timeout(mut self, milliseconds: u64) -> Self {
        self.timeout = milliseconds;
        self
    }

    /** 设置相对父容器的停靠位置。 */
    pub fn location(mut self, location: MinecraftSnackbarLocation) -> Self {
        self.location = location;
        self
    }

    /** 选择控件的视觉样式。 */
    pub fn variant(mut self, variant: MinecraftSnackbarVariant) -> Self {
        self.variant = variant;
        self
    }

    /** 设置消息条外投影级别。默认为 0，最大为 24。 */
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }

    /** 配置可以由用户主动触发的操作。 */
    pub fn action(
        mut self,
        label: impl Into<Binding<String>>,
        action: impl FnMut() + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(RefCell::new(action))));
        self
    }

    /** 控制是否显示关闭入口。 */
    pub fn closable(mut self, enabled: bool) -> Self {
        self.closable = enabled;
        self
    }
    /** 通过结果区分按钮操作、超时和其他关闭原因。 */
    pub fn on_result(
        mut self,
        callback: impl FnMut(MinecraftSnackbarCloseReason) + 'static,
    ) -> Self {
        self.on_result = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 接收关闭通知。 */
    pub fn on_close(mut self, close: impl FnMut() + 'static) -> Self {
        self.on_close = Some(Rc::new(RefCell::new(close)));
        self
    }
}

impl Component for MinecraftSnackbar {
    /** 将临时消息条的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let (retained, local) = context
            .state(|| (Signal::new(false), Signal::new(true)))
            .clone();
        let visible = self.open.as_ref().unwrap_or(&local);
        let open = visible.get();
        if open {
            retained.set(true);
        }
        let close: Rc<dyn Fn(MinecraftSnackbarCloseReason)> = {
            let open = visible.clone();
            let callback = self.on_close.clone();
            let result = self.on_result.clone();
            Rc::new(move |reason| {
                if open.set(false) {
                    if let Some(callback) = &result {
                        (callback.borrow_mut())(reason);
                    }
                    if let Some(callback) = &callback {
                        (callback.borrow_mut())();
                    }
                }
            })
        };
        let side = match self.location {
            MinecraftSnackbarLocation::Top => FloatingSide::Top,
            MinecraftSnackbarLocation::Bottom => FloatingSide::Bottom,
        };
        let popup = (open || retained.get()).then(|| {
            let action = self.action.as_ref().map(|(label, action)| {
                let action = action.clone();
                let close = close.clone();
                let callback: Rc<dyn Fn()> = Rc::new(move || {
                    close(MinecraftSnackbarCloseReason::Action);
                    (action.borrow_mut())();
                });
                (label.clone(), callback)
            });
            Node::component(
                "notice",
                Layout {
                    width: Some(MAX_WIDTH),
                    ..Layout::default()
                },
                Notice {
                    text: self.text.clone(),
                    variant: self.variant,
                    visible: visible.clone(),
                    timeout: self.timeout,
                    action,
                    dismiss: self.closable.then(|| {
                        let close = close.clone();
                        Rc::new(move || close(MinecraftSnackbarCloseReason::Dismissed))
                            as Rc<dyn Fn()>
                    }),
                    on_expire: Rc::new(move || close(MinecraftSnackbarCloseReason::Timeout)),
                    on_finished: Rc::new(move || {
                        retained.set(false);
                    }),
                    top: side == FloatingSide::Top,
                    compact: false,
                    elevation: self.elevation,
                },
            )
        });
        Element::from(Rect::new(0.0)).with_children(
            0.0,
            vec![Node::floating(
                "snackbar",
                Layout::default(),
                Floating::new(FloatingPosition::new(side, FloatingAlign::Center, EDGE)),
                None,
                popup,
            )],
        )
    }
}

/** 提示条中的操作文案和对应回调。 */
type NoticeAction = (Binding<String>, Rc<dyn Fn()>);

/** 临时消息的展示数据、动作及关闭通知。 */
pub(crate) struct Notice {
    /** 用于展示的文本。 */
    pub text: Binding<String>,
    /** 消息的视觉样式。 */
    pub variant: MinecraftSnackbarVariant,
    /** 当前是否显示。 */
    pub visible: Signal<bool>,
    /** 消息保留的毫秒数。 */
    pub timeout: u64,
    /** 用户可主动执行的附加操作。 */
    pub action: Option<NoticeAction>,
    /** 主动关闭消息的入口。 */
    pub dismiss: Option<Rc<dyn Fn()>>,
    /** 消息超时后的通知。 */
    pub on_expire: Rc<dyn Fn()>,
    /** 消息完成退出后的通知。 */
    pub on_finished: Rc<dyn Fn()>,
    /** 是否将消息停靠在视口上方。 */
    pub top: bool,
    /** 是否使用紧凑布局。 */
    pub compact: bool,
    /** 立体边缘的厚度。 */
    pub elevation: u8,
}

/** 保存消息出现、停留和退出过程中的时间状态。 */
#[derive(Default)]
struct NoticeMotion {
    /** 内容排列方向。 */
    direction: Cell<bool>,
    /** 过渡开始时的位置。 */
    from: Cell<f32>,
    /** 消息进出过渡当前的可见比例。 */
    level: Cell<f32>,
    /** 动画的起始时刻。 */
    started: Cell<u64>,
}

impl NoticeMotion {
    /** 按单调时钟推进当前动画并报告是否需要后续帧。 */
    fn advance(
        &self,
        now: u64,
        visible: bool,
        timeout: u64,
        duration: u64,
        expire: &dyn Fn(),
        finish: &dyn Fn(),
    ) -> bool {
        if self.direction.replace(visible) != visible {
            self.from.set(self.level.get());
            self.started.set(now);
        }
        let elapsed = now.saturating_sub(self.started.get());
        let progress = animation_progress(elapsed, duration);
        let level = self.from.get() * (1.0 - progress) + f32::from(visible) * progress;
        self.level.set(level);
        if visible {
            if timeout != 0 && elapsed >= timeout {
                expire();
            }
            progress < 1.0 || timeout != 0
        } else if progress < 1.0 {
            true
        } else {
            finish();
            false
        }
    }
}

impl Component for Notice {
    /** 为短消息保留入场和退场的动画状态。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let motion = context.state(|| Rc::new(NoticeMotion::default())).clone();
        let visible = self.visible.clone();
        let expire = self.on_expire.clone();
        let finish = self.on_finished.clone();
        let timeout = self.timeout;
        let settings = context.interaction_settings();
        let duration = if settings.animations_enabled {
            (MOTION_MS as f32 * settings.animation_scale) as u64
        } else {
            0
        };
        let play_sound = context.sound_player();
        let height = if self.compact { HEIGHT - 8.0 } else { HEIGHT };
        let element = Element::new(NoticePaint {
            text: self.text.clone(),
            variant: self.variant,
            motion: motion.clone(),
            controls_width: if self.action.is_some() { 112. } else { 0. }
                + if self.dismiss.is_some() { 40. } else { 0. },
            height,
            top: self.top,
            elevation: Elevation::inherited(context, self.elevation),
        });
        let element = if self.action.is_some() || self.dismiss.is_some() {
            let mut controls = vec![Node::column("message", Layout::default(), 0.0, Vec::new())];
            let mut add =
                |id: &'static str, width: f32, label: Binding<String>, activate: Rc<dyn Fn()>| {
                    controls.push(Node::component(
                        id,
                        Layout {
                            width: Some(width),
                            ..Layout::default()
                        },
                        NoticeButton {
                            label,
                            height,
                            color: self.variant.colors().1,
                            visible: self.visible.clone(),
                            activate,
                            motion: motion.clone(),
                        },
                    ));
                };
            if let Some((label, activate)) = &self.action {
                add("action", 112., label.clone(), activate.clone());
            }
            if let Some(dismiss) = &self.dismiss {
                add("dismiss", 40., "×".into(), dismiss.clone());
            }
            element.with_children(
                0.0,
                vec![Node::row(
                    "content",
                    Layout {
                        margin: Insets::new(0.0, 0.0, 8.0, 0.0),
                        ..Layout::default()
                    },
                    0.0,
                    controls,
                )],
            )
        } else {
            element
        };
        element.with_animation(move |now| {
            let visible = visible.get();
            /* 进入动画启动时播放一次，重绘和关闭时保持静音。 */
            if visible && !motion.direction.get() {
                play_sound(Sound::Toast);
            }
            motion.advance(
                now,
                visible,
                timeout,
                duration,
                expire.as_ref(),
                finish.as_ref(),
            )
        })
    }
}

/** 绘制临时消息的背景和文字。 */
struct NoticePaint {
    /** 当前显示的文字。 */
    text: Binding<String>,
    /** 当前选用的外观预设。 */
    variant: MinecraftSnackbarVariant,
    /** 在相邻帧之间保留的运动状态。 */
    motion: Rc<NoticeMotion>,
    /** 供数值调节按钮使用的宽度。 */
    controls_width: f32,
    /** 逻辑高度，供测量与绘制使用。 */
    height: f32,
    /** 是否位于上边缘。 */
    top: bool,
    /** 表面的立体边缘高度。 */
    elevation: Elevation,
}

impl ElementExt for NoticePaint {
    /** 使用短消息配置的行高。 */
    fn height(&self) -> f32 {
        self.height
    }

    /** 在裁剪区域中绘制短消息表面和正文。 */
    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        let level = self.motion.level.get();
        if level <= 0.0 {
            return;
        }
        let movement = ((1.0 - level) * 4.0).floor() * 2.0;
        let surface = Bounds {
            y: bounds.y + if self.top { -movement } else { movement },
            ..bounds
        };
        let (face, text) = self.variant.colors();
        self.elevation
            .with_opacity(alpha(level))
            .paint(out, surface);
        out.push(Command::PushRoundedClip {
            bounds,
            radius: 0.0,
            opacity: alpha(level),
        });
        paint_framed(
            out,
            surface,
            Bevel::highlighted(face, 20, 12),
            INK,
            (0.0, INK),
        );
        let content = Insets::new(16.0, 0.0, self.controls_width + 16., 0.0).apply(surface);
        label(out, &self.text.get(), content, 16.0, text, false);
        out.push(Command::PopClip);
    }
}

/** 根据过渡进度调整短消息颜色的透明度。 */
fn alpha(level: f32) -> u8 {
    (level * 255.0).round() as u8
}

/** 消息条中可独立激活的操作按钮。 */
#[derive(Clone)]
struct NoticeButton {
    /** 展示给用户的标签。 */
    label: Binding<String>,
    /** 逻辑高度，供测量与绘制使用。 */
    height: f32,
    /** 前景或表面的颜色覆盖值。 */
    color: u32,
    /** 是否显示当前内容。 */
    visible: Signal<bool>,
    /** 发起一次有效操作的回调。 */
    activate: Rc<dyn Fn()>,
    /** 在相邻帧之间保留的运动状态。 */
    motion: Rc<NoticeMotion>,
}

impl Component for NoticeButton {
    /** 将短消息操作绑定到当前可见的消息。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let activate = self.activate.clone();
        let visible = self.visible.clone();
        Element::new(self.clone()).with_activation(Activation::button(
            Binding::from_reader(move || !visible.get()),
            move |_| {
                activate();
                Some(minecraftui_runtime::Sound::Click)
            },
        ))
    }
}

impl ElementExt for NoticeButton {
    /** 使操作按钮与短消息条保持相同高度。 */
    fn height(&self) -> f32 {
        self.height
    }

    /** 绘制短消息操作区的反馈底色与标签。 */
    fn paint(&self, bounds: Bounds, _: Option<Insets>, state: VisualState, out: &mut Vec<Command>) {
        let level = self.motion.level.get();
        if level <= 0.0 {
            return;
        }
        out.push(Command::PushRoundedClip {
            bounds,
            radius: 0.0,
            opacity: alpha(level),
        });
        let body = Insets::new(0.0, 10.0, 0.0, 13.0).apply(bounds);
        if state.hovered || state.focused {
            rect(out, body.x, body.y, body.width, body.height, 0x26ffffff);
        }
        label(out, &self.label.get(), body, 15.0, self.color, true);
        out.push(Command::PopClip);
    }
}

/** 验证短消息的关闭通知来源和次数。 */
#[cfg(test)]
mod tests {
    use super::*;
    /** 检查超时与手动操作分别上报且各自只通知一次。 */
    #[test]
    fn snack_timeout_is_distinct_from_user_action_and_sent_once() {
        let open = Signal::new(true);
        let results = Rc::new(RefCell::new(Vec::new()));
        let saved = results.clone();
        let snack = MinecraftSnackbar::new(open.clone(), "info")
            .timeout(500)
            .closable(true)
            .on_result(move |v| saved.borrow_mut().push(v));
        let mut scene = Node::component("notice", Layout::default(), snack).mount();
        scene.layout(Bounds {
            width: 480.,
            height: 250.,
            ..Default::default()
        });
        for ms in [0, 200, 501, 540, 800] {
            scene.tick(ms);
        }
        assert!(!open.get());
        assert_eq!(
            results.borrow().as_slice(),
            &[MinecraftSnackbarCloseReason::Timeout]
        );
    }
}
