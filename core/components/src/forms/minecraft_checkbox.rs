/*! 复选框的勾选、混合状态和像素指示器。 */

use std::cell::RefCell;
use std::rc::Rc;

use minecraftui_runtime::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets,
    SemanticRole, Signal, Sound, ValueChange, VisualState,
};

use crate::ore_ui::{DISABLED_TEXT, label, paint_selection_indicator, rect};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};
use crate::{Color, FrameMode, MinecraftControlLabelPosition, forms::choice::ChoiceLabel};

/** 带文本和响应式勾选状态的复选框。 */
pub struct MinecraftCheckbox {
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 是否阻止用户改写当前值。 */
    readonly: Binding<bool>,
    /** 是否处于未确定进度状态。 */
    indeterminate: Binding<bool>,
    /** 当前显示的文字。 */
    text: Binding<String>,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 前景或表面的颜色覆盖值。 */
    color: Option<Color>,
    /** 标签相对指示器的位置、间距和尺寸。 */
    label: ChoiceLabel,
    /** 替换默认文字的自定义标签。 */
    label_content: Option<crate::NodeContent>,
    /** 外框的绘制规则。 */
    frame: FrameMode,
    /** 首次挂载时使用的初始值。 */
    initial: bool,
    /** 由外部提供的受控值。 */
    controlled: Option<Binding<bool>>,
    /** 当前标记的选中状态。 */
    checked: Option<Signal<bool>>,
    /** 仅作为组合行的选择标记时，使用外层传入的选中状态。 */
    indicator: Option<bool>,
    /** 值变化时接收旧值、新值与输入来源的回调。 */
    on_change: Option<crate::ChangeHandler<bool>>,
}

impl MinecraftCheckbox {
    /** 创建未勾选的复选框，并设置固定或绑定文案。 */
    pub fn new(text: impl Into<Binding<String>>) -> Self {
        Self {
            disabled: false.into(),
            readonly: false.into(),
            indeterminate: false.into(),
            text: text.into(),
            font_size: 17.0,
            color: None,
            label: ChoiceLabel::default(),
            label_content: None,
            frame: FrameMode::Auto,
            initial: false,
            controlled: None,
            checked: None,
            indicator: None,
            on_change: None,
        }
    }

    /** 组合控件负责订阅和激活，指示器只显示本次渲染的状态。 */
    pub(crate) fn indicator(checked: bool, disabled: bool) -> Self {
        Self {
            indicator: Some(checked),
            disabled: disabled.into(),
            ..Self::new("")
        }
    }

    super::choice::choice_properties!();

    /** 显示混合标记。应用可在变更回调中更新混合状态。 */
    pub fn indeterminate(mut self, indeterminate: impl Into<Binding<bool>>) -> Self {
        self.indeterminate = indeterminate.into();
        self
    }

    /** 指定非受控实例首次挂载时是否选中。 */
    pub fn default_checked(mut self, value: bool) -> Self {
        self.checked = None;
        self.controlled = None;
        self.initial = value;
        self
    }
    /** 从外部读取选中状态，用户提出的更改交由 on_change 处理。 */
    pub fn checked(mut self, value: impl Into<Binding<bool>>) -> Self {
        self.checked = None;
        self.controlled = Some(value.into());
        self
    }

    /** 双向绑定勾选状态。无绑定时由组件实例保存状态。 */
    pub fn bind_checked(mut self, checked: impl Into<Signal<bool>>) -> Self {
        self.checked = Some(checked.into());
        self.controlled = None;
        self
    }

    /** 用户修改时先写入勾选值，再调用回调。 */
    pub fn on_change(mut self, callback: impl FnMut(ValueChange<bool>) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 根据选中、禁用和焦点状态确定标记外观。 */
    fn face(
        &self,
        context: &ComponentContext<'_>,
        checked: Binding<bool>,
        disabled: Binding<bool>,
    ) -> Element {
        let el = Element::new(CheckboxElement {
            theme: context.inherited::<MinecraftTheme>(),
            label: self.label,
            frame: self.frame.resolve(false),
            text: if self.label_content.is_some() {
                String::new().into()
            } else {
                self.text.clone()
            },
            disabled,
            indeterminate: self.indeterminate.clone(),
            checked,
            font_size: context.font_size(self.font_size),
            color: self.color,
        });
        self.label.attach(el, self.label_content.as_ref(), false)
    }
}

impl Component for MinecraftCheckbox {
    /** 将复选框的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let disabled = crate::minecraft_form_field::field_disabled(context, &self.disabled);
        if let Some(checked) = self.indicator {
            return self.face(context, checked.into(), disabled);
        }
        let checked = self
            .checked
            .clone()
            .unwrap_or_else(|| context.state(|| Signal::new(self.initial)).clone());
        let readonly = self.readonly.clone();
        let on_change = self.on_change.clone();
        let mixed = self.indeterminate.clone();
        let controlled = self.controlled.is_some();
        let selected = self
            .controlled
            .clone()
            .unwrap_or_else(|| Binding::from(&checked));
        let read = selected.clone();
        self.face(context, selected.clone(), disabled.clone())
            .with_activation(Activation::new(
                SemanticRole::Checkbox,
                disabled,
                move |source| {
                    if readonly.get() {
                        return None;
                    }
                    let old_value = read.get();
                    let new_value = !old_value;
                    if !controlled {
                        checked.set(new_value);
                    }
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
            .with_accessibility_label(self.text.clone())
            .with_accessibility_checked(Binding::from_reader(move || {
                (!mixed.get()).then(|| selected.get())
            }))
    }
}

/** 绘制复选框的选中、未选中和部分选中状态。 */
struct CheckboxElement {
    /** 当前子树继承的主题颜色。 */
    theme: Option<Rc<MinecraftTheme>>,
    /** 当前显示的文字。 */
    text: Binding<String>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 是否处于未确定进度状态。 */
    indeterminate: Binding<bool>,
    /** 当前标记的选中状态。 */
    checked: Binding<bool>,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 前景或表面的颜色覆盖值。 */
    color: Option<Color>,
    /** 标签相对指示器的位置、间距和尺寸。 */
    label: ChoiceLabel,
    /** 当前是否绘制外框。 */
    frame: bool,
}

impl ElementExt for CheckboxElement {
    /** 结合勾选框、标签字号和最小高度分配空间。 */
    fn height(&self) -> f32 {
        40.0_f32
            .max(self.font_size + 12.0)
            .max(self.label.size + 4.0)
    }

    /** 绘制复选框的边框、选中标记和标签。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        let Some((indicator, text)) = self.label.bounds(bounds, padding, false) else {
            return;
        };
        let disabled = self.disabled.get();
        let mixed = self.indeterminate.get();
        let marked = mixed || self.checked.get();
        let theme = self.theme.as_deref().unwrap_or(&ORE_COLORS);
        if self.frame {
            crate::ore_ui::paint_panel(out, crate::ore_ui::inset(bounds, 2.0), theme);
        }
        paint_selection_indicator(
            out,
            indicator,
            disabled,
            marked.then_some(self.color.map_or(theme.primary, |c| c.resolve(theme))),
            state,
            theme,
        );
        if marked {
            let color = if disabled {
                DISABLED_TEXT
            } else {
                theme.on_primary
            };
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
                /* 用六个像素块组成勾号，位置与 16 像素画布一致。 */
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
            if disabled { DISABLED_TEXT } else { theme.text },
            false,
        );
    }
}
