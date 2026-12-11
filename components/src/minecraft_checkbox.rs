//! 复选框的勾选、混合状态和像素指示器。

use std::cell::RefCell;
use std::rc::Rc;

use minecraftui_core::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets,
    SemanticRole, Signal, Sound, ValueChange, VisualState,
};

use crate::ore_ui::{
    DISABLED_TEXT, TEXT, label, paint_selection_indicator, rect, selection_content,
};
use crate::oreui_colors::PRIMARY;

type ChangeHandler = Rc<RefCell<dyn FnMut(ValueChange<bool>)>>;

/// 带文本和响应式勾选状态的复选框。
pub struct MinecraftCheckbox {
    disabled: Binding<bool>,
    readonly: Binding<bool>,
    indeterminate: Binding<bool>,
    text: Binding<String>,
    font_size: f32,
    color: u32,
    checked: Option<Signal<bool>>,
    on_change: Option<ChangeHandler>,
}

impl MinecraftCheckbox {
    /// 创建未勾选的复选框，并设置固定或绑定文案。
    pub fn with_text(text: impl Into<Binding<String>>) -> Self {
        Self {
            disabled: false.into(),
            readonly: false.into(),
            indeterminate: false.into(),
            text: text.into(),
            font_size: 17.0,
            color: PRIMARY,
            checked: None,
            on_change: None,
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

    /// 只读时保留视觉和焦点反馈，忽略用户对值的修改。
    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.readonly = readonly.into();
        self
    }

    /// 显示混合标记。应用可在变更回调中更新混合状态。
    pub fn indeterminate(mut self, indeterminate: impl Into<Binding<bool>>) -> Self {
        self.indeterminate = indeterminate.into();
        self
    }

    /// 设置选中和混合时的底色，格式为 ARGB。
    pub fn color(mut self, color: u32) -> Self {
        self.color = color;
        self
    }

    /// 双向绑定勾选状态。无绑定时由组件实例保存状态。
    pub fn bind_checked(mut self, checked: Signal<bool>) -> Self {
        self.checked = Some(checked);
        self
    }

    /// 用户修改时先写入勾选值，再调用回调。
    pub fn on_change(mut self, callback: impl FnMut(ValueChange<bool>) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

impl Component for MinecraftCheckbox {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let checked = self
            .checked
            .clone()
            .unwrap_or_else(|| cx.state(|| Signal::new(false)).clone());
        let marker = CheckboxElement {
            text: self.text.clone(),
            disabled: self.disabled.clone(),
            indeterminate: self.indeterminate.clone(),
            checked: checked.clone(),
            font_size: self.font_size,
            color: self.color,
        };
        let readonly = self.readonly.clone();
        let on_change = self.on_change.clone();
        Element::new(marker).with_activation(Activation::new(
            SemanticRole::Checkbox,
            self.disabled.clone(),
            move |source| {
                if readonly.get() {
                    return None;
                }
                let old_value = checked.get();
                let new_value = !old_value;
                checked.set(new_value);
                if let Some(callback) = &on_change {
                    callback.borrow_mut()(ValueChange {
                        old_value,
                        new_value,
                        source,
                    });
                }
                Some(Sound::Click)
            },
        ))
    }
}

struct CheckboxElement {
    text: Binding<String>,
    disabled: Binding<bool>,
    indeterminate: Binding<bool>,
    checked: Signal<bool>,
    font_size: f32,
    color: u32,
}

impl ElementExt for CheckboxElement {
    fn height(&self) -> f32 {
        40.0_f32.max(self.font_size + 12.0)
    }

    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        let Some((indicator, text)) = selection_content(bounds, padding, 24.0) else {
            return;
        };
        let disabled = self.disabled.get();
        let mixed = self.indeterminate.get();
        let marked = mixed || self.checked.get();
        paint_selection_indicator(
            out,
            indicator,
            disabled,
            marked.then_some(self.color),
            state,
        );
        if marked {
            let color = if disabled { DISABLED_TEXT } else { 0xffffffff };
            let scale = indicator.width / 24.0;
            let x = indicator.x + indicator.width * 0.5;
            let y = indicator.y + indicator.height * 0.5;
            if mixed {
                rect(
                    out,
                    x - 6.0 * scale,
                    y - 1.5 * scale,
                    12.0 * scale,
                    3.0 * scale,
                    color,
                );
            } else {
                // 用六个像素块组成勾号，位置与 16 像素画布一致。
                let edge = 2.0 * scale;
                for (column, row) in [
                    (2.0, 7.0),
                    (4.0, 9.0),
                    (6.0, 11.0),
                    (8.0, 9.0),
                    (10.0, 7.0),
                    (12.0, 5.0),
                ] {
                    rect(
                        out,
                        x + (column - 8.0) * scale,
                        y + (row - 8.0) * scale,
                        edge,
                        edge,
                        color,
                    );
                }
            }
        }
        label(
            out,
            &self.text.get(),
            text,
            self.font_size,
            if disabled { DISABLED_TEXT } else { TEXT },
            false,
        );
    }
}

/// 在下拉列表中用矩形栅格绘制选中标记。
pub(crate) fn paint_checkmark(out: &mut Vec<Command>, bounds: Bounds, color: u32) {
    let pixel = 2.0_f32.min(bounds.width / 10.0).min(bounds.height / 8.0);
    let x = bounds.x + (bounds.width - pixel * 8.0) * 0.5;
    let y = bounds.y + (bounds.height - pixel * 6.0) * 0.5;
    for (column, (top, length)) in [
        (3, 2),
        (4, 2),
        (4, 2),
        (3, 3),
        (2, 3),
        (1, 3),
        (0, 3),
        (0, 2),
    ]
    .into_iter()
    .enumerate()
    {
        rect(
            out,
            x + column as f32 * pixel,
            y + top as f32 * pixel,
            pixel,
            length as f32 * pixel,
            color,
        );
    }
}
