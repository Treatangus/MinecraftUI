/*! 用原生像素环和文字覆盖应用视口。 */

use std::rc::Rc;

use minecraftui_runtime::{
    Binding, Component, ComponentContext, Element, Label, Layout, Node, Signal,
};

use crate::minecraft_overlay::MinecraftOverlay;
use crate::minecraft_spinner::MinecraftSpinner;
use crate::oreui_colors::BACKGROUND;

/** 加载遮罩中旋转指示器的直径。 */
const DIAMETER: f32 = 60.0;
/** 旋转指示器与加载说明之间的距离。 */
const GAP: f32 = 14.0;
/** 遮罩提示文字的字号。 */
const FONT_SIZE: f32 = 20.0;
/** 加载说明所在行的高度。 */
const LABEL_HEIGHT: f32 = 24.0;

/** 加载时阻止操作，遮罩关闭后继续显示原先的应用内容。 */
pub struct MinecraftLoadingMask {
    /** 当前是否展开或显示。 */
    open: Signal<bool>,
    /** 宿主提供的可用逻辑视口。 */
    viewport: Option<Binding<(f32, f32)>>,
    /** 当前显示的文字。 */
    text: Binding<String>,
    /** 是否启用视觉过渡。 */
    animated: Binding<bool>,
    /** 覆盖区域下方的内容。 */
    base: Option<crate::NodeContent>,
    /** 加载区域遮罩的不透明度。 */
    scrim_opacity: f32,
    /** 取消操作及其回调。 */
    cancel: Option<(Binding<String>, crate::NotificationHandler)>,
}

impl MinecraftLoadingMask {
    crate::layers::window_bindings!();

    /** 组装打开状态、可选局部区域和当前控件的初始配置。 */
    fn configured(open: Signal<bool>, viewport: Option<Binding<(f32, f32)>>) -> Self {
        Self {
            open,
            viewport,
            text: "Loading…".into(),
            animated: true.into(),
            base: None,
            scrim_opacity: 1.,
            cancel: None,
        }
    }

    /** 设置显示文案，可直接绑定应用语言。 */
    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = text.into();
        self
    }

    /** 设置加载环是否转动，静止时保留像素环。 */
    pub fn animated(mut self, animated: impl Into<Binding<bool>>) -> Self {
        self.animated = animated.into();
        self
    }

    /** 设置遮罩的不透明度。 */
    pub fn scrim_opacity(mut self, value: f32) -> Self {
        if value.is_finite() {
            self.scrim_opacity = value.clamp(0., 1.);
        }
        self
    }
    /** 由应用决定何时终止任务，收到取消请求后不直接隐藏遮罩。 */
    pub fn cancel_action(
        mut self,
        label: impl Into<Binding<String>>,
        callback: impl FnMut() + 'static,
    ) -> Self {
        self.cancel = Some((label.into(), Rc::new(std::cell::RefCell::new(callback))));
        self
    }

    /** 声明被遮罩覆盖的应用内容。 */
    pub fn base(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.base = Some(Rc::new(compose));
        self
    }
}

impl Component for MinecraftLoadingMask {
    /** 窗口级临时内容不占据背景布局的位置。 */
    fn outside_flow(&self) -> bool {
        self.base.is_none() && self.viewport.is_none()
    }

    /** 将加载遮罩的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let (width, _) = self.viewport_size(context);
        let animated = self.animated.clone();
        let text = self.text.clone();
        let base = self.base.clone();
        let cancel = self.cancel.clone();
        let extra = if cancel.is_some() { GAP + 40. } else { 0. };
        MinecraftOverlay::container(self.open.clone(), self.viewport.clone(), base)
            .surface_size(width, DIAMETER + GAP + LABEL_HEIGHT + extra)
            .close_on_overlay(false)
            .close_on_escape(false)
            .scrim((BACKGROUND & 0x00ffffff) | (((self.scrim_opacity * 255.).round() as u32) << 24))
            .content(move || {
                let spinner = MinecraftSpinner::new()
                    .diameter(DIAMETER)
                    .animated(animated.clone());
                let label = LoadingLabel(text.clone());
                let label_layout = Layout {
                    height: Some(LABEL_HEIGHT),
                    ..Layout::default()
                };
                let mut nodes = vec![
                    Node::component("spinner", Layout::default(), spinner),
                    Node::component("label", label_layout, label),
                ];
                if let Some((title, action)) = &cancel {
                    let action = action.clone();
                    let button = crate::MinecraftButton::new(title.clone())
                        .on_activate(move |_| (action.borrow_mut())());
                    let layout = Layout {
                        height: Some(40.),
                        width: Some(160.0_f32.min(width)),
                        ..Default::default()
                    };
                    nodes.push(Node::row(
                        "controls",
                        Layout {
                            justify: minecraftui_runtime::MainAxisAlignment::Center,
                            ..Default::default()
                        },
                        0.,
                        vec![Node::component("cancel", layout, button)],
                    ));
                }
                vec![Node::column("loading", Layout::default(), GAP, nodes)]
            })
            .render(context)
    }
}

/** 在加载遮罩内显示进度说明。 */
struct LoadingLabel(/** 加载提示的响应式文字。 */ Binding<String>);

impl Component for LoadingLabel {
    /** 把加载提示文字放在遮罩内容中央。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Label::new(self.0.clone(), FONT_SIZE, 0xffffffff)
            .centered()
            .into()
    }
}
