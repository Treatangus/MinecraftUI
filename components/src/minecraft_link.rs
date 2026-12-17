//! 可由指针或键盘激活的文字链接。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Control, Element,
    ElementExt, Insets, Sound, TextMetrics, VisualState,
};

use crate::ore_ui::{self, DISABLED_SHADOW, label, rect};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};

#[derive(Clone)]
pub struct MinecraftLink {
    disabled: Binding<bool>,
    text: Binding<String>,
    on_click: Option<Rc<RefCell<dyn FnMut()>>>,
    font_size: f32,
    theme: Option<Rc<MinecraftTheme>>,
    metrics: Option<Rc<TextMetrics>>,
}

impl MinecraftLink {
    pub fn new(text: impl Into<Binding<String>>) -> Self {
        Self {
            disabled: false.into(),
            text: text.into(),
            on_click: None,
            font_size: 16.0,
            theme: None,
            metrics: None,
        }
    }

    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = text.into();
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// 链接目的地由应用的回调决定。
    pub fn on_click(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_click = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

impl Component for MinecraftLink {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let face = Self {
            font_size: cx.font_size(self.font_size),
            metrics: cx.inherited::<TextMetrics>(),
            theme: cx.inherited::<MinecraftTheme>(),
            ..self.clone()
        };
        let element = Element::new(face).with_accessibility_label(self.text.clone());
        if let Some(callback) = self.on_click.clone() {
            return element.with_activation(Activation::button(self.disabled.clone(), move |_| {
                (callback.borrow_mut())();
                Some(Sound::Click)
            }));
        }
        element
    }
}

impl ElementExt for MinecraftLink {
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

    fn height(&self) -> f32 {
        Control::height(self)
    }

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
    fn update_from(&mut self, new: &mut dyn Control) -> bool {
        crate::replace_props(self, new)
    }

    fn height(&self) -> f32 {
        self.font_size + 10.0
    }

    fn focusable(&self) -> bool {
        self.on_click.is_some()
    }

    fn disabled(&self) -> bool {
        self.disabled.get()
    }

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
        // 下划线跟随实际绘制的字形和末尾省略号。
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

    fn paint_with_padding(
        &self,
        bounds: Bounds,
        padding: Insets,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        Control::paint(self, padding.apply(bounds), state, out);
    }

    fn activate(&mut self) -> Option<Sound> {
        let cue = ore_ui::activation_sound(self.disabled.get(), Sound::Click)?;
        (self.on_click.as_ref()?.borrow_mut())();
        Some(cue)
    }
}
