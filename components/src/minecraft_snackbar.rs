//! 带操作按钮和自动关闭的视口消息条。

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use minecraftui_core::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt,
    Floating, FloatingAlign, FloatingPosition, FloatingSide, Insets, Layout, Node, Rect, Signal,
    Sound, VisualState,
};

use crate::{
    ore_ui::{Bevel, Elevation, animation_progress, label, paint_framed, rect},
    oreui_colors::{ERROR, INK, POPUP_INFO, POPUP_WARNING, PRIMARY, SURFACE, TEXT},
};

const EDGE: f32 = 24.0;
const MAX_WIDTH: f32 = 560.0;
const HEIGHT: f32 = 56.0;
const MOTION_MS: u64 = 160;
type Callback = Rc<RefCell<dyn FnMut()>>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftSnackbarLocation {
    Top,
    #[default]
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftSnackbarVariant {
    #[default]
    Default,
    Success,
    Error,
    Warning,
    Info,
}

impl MinecraftSnackbarVariant {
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

/// 消息条停靠于窗口顶部或底部，不占内容布局空间。
pub struct MinecraftSnackbar {
    open: Signal<bool>,
    text: Binding<String>,
    timeout: u64,
    location: MinecraftSnackbarLocation,
    variant: MinecraftSnackbarVariant,
    action: Option<(Binding<String>, Callback)>,
    on_close: Option<Callback>,
    elevation: u8,
}

impl MinecraftSnackbar {
    pub fn new(open: Signal<bool>, text: impl Into<Binding<String>>) -> Self {
        Self {
            open,
            text: text.into(),
            timeout: 4000,
            location: MinecraftSnackbarLocation::Bottom,
            variant: MinecraftSnackbarVariant::Default,
            action: None,
            on_close: None,
            elevation: 0,
        }
    }

    /// 自动关闭时间以毫秒为单位，零表示由调用者或操作按钮关闭。
    pub fn timeout(mut self, milliseconds: u64) -> Self {
        self.timeout = milliseconds;
        self
    }

    pub fn location(mut self, location: MinecraftSnackbarLocation) -> Self {
        self.location = location;
        self
    }

    pub fn variant(mut self, variant: MinecraftSnackbarVariant) -> Self {
        self.variant = variant;
        self
    }

    /// 设置消息条外投影级别。默认为 0，最大为 24。
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }

    pub fn action(
        mut self,
        label: impl Into<Binding<String>>,
        action: impl FnMut() + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(RefCell::new(action))));
        self
    }

    pub fn on_close(mut self, close: impl FnMut() + 'static) -> Self {
        self.on_close = Some(Rc::new(RefCell::new(close)));
        self
    }
}

impl Component for MinecraftSnackbar {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let retained = cx.state(|| Signal::new(false)).clone();
        let open = self.open.get();
        if open {
            retained.set(true);
        }
        let close: Rc<dyn Fn()> = {
            let open = self.open.clone();
            let callback = self.on_close.clone();
            Rc::new(move || {
                if open.set(false)
                    && let Some(callback) = &callback
                {
                    (callback.borrow_mut())();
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
                    (action.borrow_mut())();
                    close();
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
                    visible: self.open.clone(),
                    timeout: self.timeout,
                    action,
                    on_expire: close,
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

type NoticeAction = (Binding<String>, Rc<dyn Fn()>);

pub(crate) struct Notice {
    pub text: Binding<String>,
    pub variant: MinecraftSnackbarVariant,
    pub visible: Signal<bool>,
    pub timeout: u64,
    pub action: Option<NoticeAction>,
    pub on_expire: Rc<dyn Fn()>,
    pub on_finished: Rc<dyn Fn()>,
    pub top: bool,
    pub compact: bool,
    pub elevation: u8,
}

#[derive(Default)]
struct NoticeMotion {
    direction: Cell<bool>,
    from: Cell<f32>,
    level: Cell<f32>,
    started: Cell<u64>,
}

impl NoticeMotion {
    fn advance(
        &self,
        now: u64,
        visible: bool,
        timeout: u64,
        expire: &dyn Fn(),
        finish: &dyn Fn(),
    ) -> bool {
        if self.direction.replace(visible) != visible {
            self.from.set(self.level.get());
            self.started.set(now);
        }
        let elapsed = now.saturating_sub(self.started.get());
        let progress = animation_progress(elapsed, MOTION_MS);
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
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let motion = cx.state(|| Rc::new(NoticeMotion::default())).clone();
        let visible = self.visible.clone();
        let expire = self.on_expire.clone();
        let finish = self.on_finished.clone();
        let timeout = self.timeout;
        let play_sound = cx.sound_player();
        let height = if self.compact { HEIGHT - 8.0 } else { HEIGHT };
        let element = Element::new(NoticePaint {
            text: self.text.clone(),
            variant: self.variant,
            motion: motion.clone(),
            has_action: self.action.is_some(),
            height,
            top: self.top,
            elevation: Elevation::inherited(cx, self.elevation),
        });
        let element = if let Some((label, activate)) = &self.action {
            let action = Node::component(
                "action",
                Layout {
                    width: Some(112.0),
                    ..Layout::default()
                },
                NoticeButton {
                    label: label.clone(),
                    height,
                    color: self.variant.colors().1,
                    visible: self.visible.clone(),
                    activate: activate.clone(),
                    motion: motion.clone(),
                },
            );
            let spacer = Node::column("message", Layout::default(), 0.0, Vec::new());
            element.with_children(
                0.0,
                vec![Node::row(
                    "content",
                    Layout {
                        margin: Insets::new(0.0, 0.0, 8.0, 0.0),
                        ..Layout::default()
                    },
                    0.0,
                    vec![spacer, action],
                )],
            )
        } else {
            element
        };
        element.with_animation(move |now| {
            let visible = visible.get();
            // 进入动画启动时播放一次，重绘和关闭时保持静音。
            if visible && !motion.direction.get() {
                play_sound(Sound::Toast);
            }
            motion.advance(now, visible, timeout, expire.as_ref(), finish.as_ref())
        })
    }
}

struct NoticePaint {
    text: Binding<String>,
    variant: MinecraftSnackbarVariant,
    motion: Rc<NoticeMotion>,
    has_action: bool,
    height: f32,
    top: bool,
    elevation: Elevation,
}

impl ElementExt for NoticePaint {
    fn height(&self) -> f32 {
        self.height
    }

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
        let content =
            Insets::new(16.0, 0.0, if self.has_action { 128.0 } else { 16.0 }, 0.0).apply(surface);
        label(out, &self.text.get(), content, 16.0, text, false);
        out.push(Command::PopClip);
    }
}

fn alpha(level: f32) -> u8 {
    (level * 255.0).round() as u8
}

#[derive(Clone)]
struct NoticeButton {
    label: Binding<String>,
    height: f32,
    color: u32,
    visible: Signal<bool>,
    activate: Rc<dyn Fn()>,
    motion: Rc<NoticeMotion>,
}

impl Component for NoticeButton {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let activate = self.activate.clone();
        let visible = self.visible.clone();
        Element::new(self.clone()).with_activation(Activation::button(
            Binding::from_reader(move || !visible.get()),
            move |_| {
                activate();
                Some(minecraftui_core::Sound::Click)
            },
        ))
    }
}

impl ElementExt for NoticeButton {
    fn height(&self) -> f32 {
        self.height
    }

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
