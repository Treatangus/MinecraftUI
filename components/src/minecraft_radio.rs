//! 单选项的响应式值、事件和矩阵绘制。

use std::cell::RefCell;
use std::f32::consts::SQRT_2;
use std::rc::Rc;

use minecraftui_core::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets,
    SemanticRole, Signal, Sound, ValueChange, VisualState,
};

use crate::ore_ui::{
    DISABLED_TEXT, inset, label, paint_selection_indicator, rect, selection_content,
};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};

pub(crate) type RadioChangeHandler = Rc<RefCell<dyn FnMut(ValueChange<usize>)>>;

/// 共享选择信号的单选项。每个选项具有独立的值和标签。
pub struct MinecraftRadio {
    disabled: Binding<bool>,
    readonly: Binding<bool>,
    text: Binding<String>,
    font_size: f32,
    color: Option<u32>,
    rotate: bool,
    option: usize,
    selection: Option<Signal<usize>>,
    indicator: Option<bool>,
    on_change: Option<RadioChangeHandler>,
}

impl MinecraftRadio {
    /// 创建单选项，并设置固定或绑定文案。
    pub fn with_text(text: impl Into<Binding<String>>) -> Self {
        Self {
            disabled: false.into(),
            readonly: false.into(),
            text: text.into(),
            font_size: 17.0,
            color: None,
            rotate: false,
            option: 0,
            selection: None,
            indicator: None,
            on_change: None,
        }
    }

    /// 组合控件负责订阅和激活，指示器只显示本次渲染的状态。
    pub(crate) fn indicator(selected: bool, disabled: bool) -> Self {
        Self {
            indicator: Some(selected),
            disabled: disabled.into(),
            ..Self::with_text("")
        }
    }

    /// 设置标签文案。
    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = text.into();
        self
    }

    /// 设置逻辑字号，仅接受有限正值。
    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
        self
    }

    /// 禁用时使用禁用配色，并停止接收焦点和激活。
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// 只读时保留视觉和焦点反馈，忽略用户选择。
    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.readonly = readonly.into();
        self
    }

    /// 设置选中底色，格式为 ARGB。
    pub fn color(mut self, color: u32) -> Self {
        self.color = Some(color);
        self
    }

    /// 将指示器及其选中标记旋转 45 度，形成菱形。
    pub fn rotate(mut self, rotate: bool) -> Self {
        self.rotate = rotate;
        self
    }

    /// 设置选项值。未绑定时 `usize::MAX` 用于表示尚未选择。
    pub fn option(mut self, option: usize) -> Self {
        self.option = option;
        self
    }

    /// 多个选项共享同一个信号时保持互斥。
    pub fn bind_selection(mut self, selection: Signal<usize>) -> Self {
        self.selection = Some(selection);
        self
    }

    /// 用户选中不同值时先写入选择，再调用回调。
    pub fn on_change(self, callback: impl FnMut(ValueChange<usize>) + 'static) -> Self {
        self.with_change_handler(Some(Rc::new(RefCell::new(callback))))
    }

    /// 单选组将同一个回调句柄交给各选项。
    pub(crate) fn with_change_handler(mut self, callback: Option<RadioChangeHandler>) -> Self {
        self.on_change = callback;
        self
    }

    fn face(&self, cx: &ComponentContext<'_>, selected: Binding<bool>) -> Element {
        Element::new(RadioElement {
            theme: cx.inherited::<MinecraftTheme>(),
            text: self.text.clone(),
            disabled: self.disabled.clone(),
            selected,
            font_size: cx.font_size(self.font_size),
            color: self.color,
            rotate: self.rotate,
        })
    }
}

impl Component for MinecraftRadio {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        if let Some(selected) = self.indicator {
            return self.face(cx, selected.into());
        }
        let selection = self
            .selection
            .clone()
            .unwrap_or_else(|| cx.state(|| Signal::new(usize::MAX)).clone());
        let option = self.option;
        let readonly = self.readonly.clone();
        let on_change = self.on_change.clone();
        let selected = Binding::from_reader({
            let selection = selection.clone();
            move || selection.get() == option
        });
        self.face(cx, selected.clone())
            .with_activation(Activation::new(
                SemanticRole::Radio,
                self.disabled.clone(),
                move |source| {
                    if readonly.get() {
                        return None;
                    }
                    let old_value = selection.get();
                    if !selection.set(option) {
                        return None;
                    }
                    if let Some(callback) = &on_change {
                        callback.borrow_mut()(ValueChange {
                            old_value,
                            new_value: option,
                            source,
                        });
                    }
                    Some(Sound::Click)
                },
            ))
            .with_accessibility_label(self.text.clone())
            .with_accessibility_checked(Binding::from_reader(move || Some(selected.get())))
    }
}

struct RadioElement {
    theme: Option<Rc<MinecraftTheme>>,
    text: Binding<String>,
    disabled: Binding<bool>,
    selected: Binding<bool>,
    font_size: f32,
    color: Option<u32>,
    rotate: bool,
}

impl ElementExt for RadioElement {
    fn height(&self) -> f32 {
        let minimum: f32 = if self.rotate { 48.0 } else { 40.0 };
        minimum.max(self.font_size + 12.0)
    }

    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        let indicator_size = if self.rotate { 24.0 * SQRT_2 } else { 24.0 };
        let Some((mut indicator, text)) = selection_content(bounds, padding, indicator_size) else {
            return;
        };
        if self.rotate {
            // 标签按旋转后的外接边界排列，绘制仍复用同一个方形矩阵。
            let half = indicator.width * 0.5;
            out.push(Command::PushRotation {
                center: (indicator.x + half, indicator.y + half),
                degrees: 45.0,
            });
            indicator = inset(indicator, half * (1.0 - SQRT_2.recip()));
        }
        let disabled = self.disabled.get();
        let selected = self.selected.get();
        let theme = self.theme.as_deref().unwrap_or(&ORE_COLORS);
        paint_selection_indicator(
            out,
            indicator,
            disabled,
            selected.then_some(self.color.unwrap_or(theme.primary)),
            state,
            theme,
        );
        if selected {
            paint_selected_mark(out, indicator, disabled);
        }
        if self.rotate {
            out.push(Command::PopTransform);
        }
        label(
            out,
            &self.text.get(),
            text,
            self.font_size,
            if disabled { DISABLED_TEXT } else { theme.text },
            false,
        );
    }
}

fn paint_selected_mark(out: &mut Vec<Command>, bounds: Bounds, disabled: bool) {
    let side = bounds.width * (10.0 / 24.0);
    let inset = (bounds.width - side) * 0.5;
    let x = bounds.x + inset;
    let y = bounds.y + inset;
    let base = if disabled { DISABLED_TEXT } else { 0xffe6e8eb };
    rect(out, x, y, side, side, base);
    if !disabled {
        // 左上和右下分别叠高光和暗色。旋转后它们位于菱形的上方和下方。
        let half = side * 0.5;
        rect(out, x, y, half, half, 0xffffffff);
        rect(out, x + half, y + half, half, half, 0xffd0d1d4);
    }
}
