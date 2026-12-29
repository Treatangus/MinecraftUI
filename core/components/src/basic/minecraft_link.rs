/*! 可由指针或键盘激活的文字链接。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Control, Element,
    ElementExt, Insets, Sound, TextMetrics, VisualState,
};

use crate::ore_ui::{self, DISABLED_SHADOW, label, rect};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};

/** 显示可聚焦的文字链接，激活时由应用决定导航行为。 */
#[derive(Clone)]
pub struct MinecraftLink {
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 当前显示的文字。 */
    text: Binding<String>,
    /** 一次有效激活调用的处理函数。 */
    on_activate: Option<crate::ActivationHandler>,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 当前子树继承的主题颜色。 */
    theme: Option<Rc<MinecraftTheme>>,
    /** 与绘制使用相同字体的文字度量服务。 */
    metrics: Option<Rc<TextMetrics>>,
}

impl MinecraftLink {
    /** 用可绑定的显示文本创建链接。 */
    pub fn new(text: impl Into<Binding<String>>) -> Self {
        Self {
            disabled: false.into(),
            text: text.into(),
            on_activate: None,
            font_size: 16.0,
            theme: None,
            metrics: None,
        }
    }

    /** 设置显示文案，可传入响应式绑定。 */
    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = text.into();
        self
    }

    /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 链接目的地由应用的回调决定。 */
    pub fn on_activate(
        mut self,
        callback: impl FnMut(minecraftui_runtime::InputSource) + 'static,
    ) -> Self {
        self.on_activate = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

impl Component for MinecraftLink {
    /** 将链接的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let face = Self {
            font_size: context.font_size(self.font_size),
            metrics: context.inherited::<TextMetrics>(),
            theme: context.inherited::<MinecraftTheme>(),
            ..self.clone()
        };
        let element = Element::new(face).with_accessibility_label(self.text.clone());
        if let Some(callback) = self.on_activate.clone() {
            return element.with_activation(Activation::button(
                self.disabled.clone(),
                move |source| {
                    (callback.borrow_mut())(source);
                    Some(Sound::Click)
                },
            ));
        }
        element
    }
}

impl ElementExt for MinecraftLink {
    /** 测量不受父级宽度限制时的自然宽度。 */
    fn intrinsic_width(&self) -> Option<f32> {
        Some(
            TextMetrics::measure_with(
                self.metrics.as_deref(),
                &self.text.get(),
                self.font_size,
                f32::INFINITY,
            )
            .width()
            .ceil(),
        )
    }

    /** 计算链接所需的逻辑高度。 */
    fn height(&self) -> f32 {
        Control::height(self)
    }

    /** 按实际边界与交互状态绘制链接。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        Control::paint(self, padding.unwrap_or_default().apply(bounds), state, out);
    }
}

impl Control for MinecraftLink {
    /** 用新声明更新属性与事件，保留仍有效的挂载状态。 */
    fn update_from(&mut self, new: &mut dyn Control) -> bool {
        crate::replace_props(self, new)
    }

    /** 计算链接所需的逻辑高度。 */
    fn height(&self) -> f32 {
        self.font_size + 10.0
    }

    /** 判断此节点能否作为独立焦点目标。 */
    fn focusable(&self) -> bool {
        self.on_activate.is_some()
    }

    /** 返回当前是否禁止交互。 */
    fn disabled(&self) -> bool {
        self.disabled.get()
    }

    /** 按实际边界与交互状态绘制链接。 */
    fn paint(&self, bounds: Bounds, state: VisualState, out: &mut Vec<Command>) {
        let text = self.text.get();
        let theme = self.theme.as_deref().unwrap_or(&ORE_COLORS);
        let color = if self.disabled.get() {
            DISABLED_SHADOW
        } else if state.hovered || state.focused {
            if theme.info == ORE_COLORS.info {
                0xff8cb3ff
            } else {
                theme.info
            }
        } else {
            theme.text
        };
        label(out, &text, bounds, self.font_size, color, false);
        /* 下划线跟随实际绘制的字形和末尾省略号。 */
        let underline =
            TextMetrics::measure_with(self.metrics.as_deref(), &text, self.font_size, bounds.width)
                .width();
        rect(
            out,
            bounds.x,
            bounds.y + ((bounds.height + self.font_size) * 0.5).min((bounds.height - 2.0).max(0.0)),
            underline.min(bounds.width),
            2.0_f32.min(bounds.height),
            color,
        );
    }

    /** 根据分配的边界和内边距记录绘制命令。 */
    fn paint_with_padding(
        &self,
        bounds: Bounds,
        padding: Insets,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        Control::paint(self, padding.apply(bounds), state, out);
    }

    /** 处理一次激活并返回需要播放的反馈音。 */
    fn activate(&mut self) -> Option<Sound> {
        self.activate_from(minecraftui_runtime::InputSource::Mouse)
    }
    /** 处理指定输入来源的激活并返回反馈音。 */
    fn activate_from(&mut self, source: minecraftui_runtime::InputSource) -> Option<Sound> {
        let cue = ore_ui::activation_sound(self.disabled.get(), Sound::Click)?;
        (self.on_activate.as_ref()?.borrow_mut())(source);
        Some(cue)
    }
}
