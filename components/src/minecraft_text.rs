//! 支持响应式文案和禁用配色的 Minecraft 文本。

use minecraftui_core::{
    Binding, Bounds, Command, Component, ComponentContext, Control, Element, Insets, Label,
    TextMetrics, VisualState,
};

use crate::{ore_ui::TEXT, oreui_theme::MinecraftTheme};

const DISABLED_TEXT: u32 = 0xffa0a1a3;

pub struct MinecraftText {
    value: Binding<String>,
    size: f32,
    color: Option<u32>,
    disabled: Binding<bool>,
    wrap: bool,
}

impl MinecraftText {
    pub fn new(value: impl Into<Binding<String>>) -> Self {
        Self {
            value: value.into(),
            size: 17.0,
            color: None,
            disabled: false.into(),
            wrap: false,
        }
    }

    pub fn text(mut self, value: impl Into<Binding<String>>) -> Self {
        self.value = value.into();
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.size = size;
        }
        self
    }

    pub fn color(mut self, color: u32) -> Self {
        self.color = Some(color);
        self
    }

    /// 使用父布局分配的宽度自动断行，高度随内容增加。
    pub fn wrap(mut self, enabled: bool) -> Self {
        self.wrap = enabled;
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
}

impl Component for MinecraftText {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let disabled = self.disabled.clone();
        let color = self.color.unwrap_or_else(|| {
            cx.inherited::<MinecraftTheme>()
                .map_or(TEXT, |theme| theme.text)
        });
        let label = Label::new(
            self.value.clone(),
            cx.font_size(self.size),
            Binding::derive(move || if disabled.get() { DISABLED_TEXT } else { color }),
        )
        .with_metrics(cx.inherited::<TextMetrics>())
        .wrap(self.wrap);
        Element::from(label).with_accessibility_label(self.value.clone())
    }
}

impl Control for MinecraftText {
    fn update_from(&mut self, new: &mut dyn Control) -> bool {
        crate::replace_props(self, new)
    }

    fn height(&self) -> f32 {
        self.size + 7.0
    }

    fn disabled(&self) -> bool {
        self.disabled.get()
    }

    fn paint(&self, bounds: Bounds, _: VisualState, out: &mut Vec<Command>) {
        let color = if self.disabled() {
            DISABLED_TEXT
        } else {
            self.color.unwrap_or(TEXT)
        };
        Label::paint_text(out, &self.value.get(), bounds, self.size, color, false);
    }

    fn paint_with_padding(
        &self,
        bounds: Bounds,
        padding: Insets,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        self.paint(padding.apply(bounds), state, out);
    }
}
