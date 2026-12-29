/*! 单选项的响应式值、事件和矩阵绘制。 */

use std::cell::RefCell;
use std::f32::consts::SQRT_2;
use std::rc::Rc;

use minecraftui_runtime::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets,
    SemanticRole, Signal, Sound, ValueChange, VisualState,
};

use crate::ore_ui::{DISABLED_TEXT, inset, label, paint_selection_indicator, rect};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};
use crate::{Color, FrameMode, MinecraftControlLabelPosition, forms::choice::ChoiceLabel};

/** 共享选择信号的单选项。每个选项具有独立的值和标签。 */
pub struct MinecraftRadio {
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 是否阻止用户改写当前值。 */
    readonly: Binding<bool>,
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
    initial: usize,
    /** 由外部提供的受控值。 */
    controlled: Option<Binding<usize>>,
    /** 是否交换绘制和命中使用的坐标轴。 */
    rotate: bool,
    /** 单选项或候选条目的业务数据。 */
    option: usize,
    /** 当前选中的业务项。 */
    selection: Option<Signal<usize>>,
    /** 仅作为组合行的选择标记时，使用外层传入的选中状态。 */
    indicator: Option<bool>,
    /** 值变化时接收旧值、新值与输入来源的回调。 */
    on_change: Option<crate::ChangeHandler<usize>>,
}

impl MinecraftRadio {
    /** 创建单选项，并设置固定或绑定文案。 */
    pub fn new(text: impl Into<Binding<String>>) -> Self {
        Self {
            disabled: false.into(),
            readonly: false.into(),
            text: text.into(),
            font_size: 17.0,
            color: None,
            label: ChoiceLabel::default(),
            label_content: None,
            frame: FrameMode::Auto,
            initial: usize::MAX,
            controlled: None,
            rotate: false,
            option: 0,
            selection: None,
            indicator: None,
            on_change: None,
        }
    }

    /** 组合控件负责订阅和激活，指示器只显示本次渲染的状态。 */
    pub(crate) fn indicator(selected: bool, disabled: bool) -> Self {
        Self {
            indicator: Some(selected),
            disabled: disabled.into(),
            ..Self::new("")
        }
    }

    super::choice::choice_properties!();

    /** 指定非受控实例首次挂载时的选中值。 */
    pub fn default_selection(mut self, value: usize) -> Self {
        self.selection = None;
        self.controlled = None;
        self.initial = value;
        self
    }
    /** 从外部读取当前选择，用户操作不会改写传入值。 */
    pub fn selection(mut self, value: impl Into<Binding<usize>>) -> Self {
        self.selection = None;
        self.controlled = Some(value.into());
        self
    }

    /** 将指示器及其选中标记旋转 45 度，形成菱形。 */
    pub fn rotate(mut self, rotate: bool) -> Self {
        self.rotate = rotate;
        self
    }

    /** 设置选项值。未绑定时 `usize::MAX` 用于表示尚未选择。 */
    pub fn option(mut self, option: usize) -> Self {
        self.option = option;
        self
    }

    /** 多个选项共享同一个信号时保持互斥。 */
    pub fn bind_selection(mut self, selection: impl Into<Signal<usize>>) -> Self {
        self.selection = Some(selection.into());
        self.controlled = None;
        self
    }

    /** 用户选中不同值时先写入选择，再调用回调。 */
    pub fn on_change(self, callback: impl FnMut(ValueChange<usize>) + 'static) -> Self {
        self.with_change_handler(Some(Rc::new(RefCell::new(callback))))
    }

    /** 单选组将同一个回调句柄交给各选项。 */
    pub(crate) fn with_change_handler(
        mut self,
        callback: Option<crate::ChangeHandler<usize>>,
    ) -> Self {
        self.on_change = callback;
        self
    }

    /** 根据选中、禁用和焦点状态确定标记外观。 */
    fn face(
        &self,
        context: &ComponentContext<'_>,
        selected: Binding<bool>,
        disabled: Binding<bool>,
    ) -> Element {
        let el = Element::new(RadioElement {
            theme: context.inherited::<MinecraftTheme>(),
            text: if self.label_content.is_some() {
                String::new().into()
            } else {
                self.text.clone()
            },
            label: self.label,
            frame: self.frame.resolve(false),
            disabled,
            selected,
            font_size: context.font_size(self.font_size),
            color: self.color,
            rotate: self.rotate,
        });
        self.label
            .attach(el, self.label_content.as_ref(), self.rotate)
    }
}

impl Component for MinecraftRadio {
    /** 将单选项的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let disabled = crate::minecraft_form_field::field_disabled(context, &self.disabled);
        if let Some(selected) = self.indicator {
            return self.face(context, selected.into(), disabled);
        }
        let selection = self
            .selection
            .clone()
            .unwrap_or_else(|| context.state(|| Signal::new(self.initial)).clone());
        let option = self.option;
        let readonly = self.readonly.clone();
        let on_change = self.on_change.clone();
        let controlled = self.controlled.is_some();
        let read = self
            .controlled
            .clone()
            .unwrap_or_else(|| Binding::from(&selection));
        let selected = Binding::from_reader({
            let read = read.clone();
            move || read.get() == option
        });
        self.face(context, selected.clone(), disabled.clone())
            .with_activation(Activation::new(
                SemanticRole::Radio,
                disabled,
                move |source| {
                    if readonly.get() {
                        return None;
                    }
                    let old_value = read.get();
                    if old_value == option {
                        return None;
                    }
                    if !controlled {
                        selection.set(option);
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

/** 绘制单选标记和焦点状态。 */
struct RadioElement {
    /** 当前子树继承的主题颜色。 */
    theme: Option<Rc<MinecraftTheme>>,
    /** 当前显示的文字。 */
    text: Binding<String>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 当前选中状态。 */
    selected: Binding<bool>,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 前景或表面的颜色覆盖值。 */
    color: Option<Color>,
    /** 标签相对指示器的位置、间距和尺寸。 */
    label: ChoiceLabel,
    /** 当前是否绘制外框。 */
    frame: bool,
    /** 是否交换绘制和命中使用的坐标轴。 */
    rotate: bool,
}

impl ElementExt for RadioElement {
    /** 根据指示器方向和标签大小计算单选项高度。 */
    fn height(&self) -> f32 {
        let minimum: f32 = if self.rotate { 48.0 } else { 40.0 };
        minimum
            .max(self.font_size + 12.0)
            .max(self.label.size * if self.rotate { SQRT_2 } else { 1.0 } + 4.0)
    }

    /** 绘制单选指示器及其标签。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        let Some((mut indicator, text)) = self.label.bounds(bounds, padding, self.rotate) else {
            return;
        };
        if self.frame {
            crate::ore_ui::paint_panel(
                out,
                inset(bounds, 2.0),
                self.theme.as_deref().unwrap_or(&ORE_COLORS),
            );
        }
        if self.rotate {
            /* 标签按旋转后的外接边界排列，绘制仍复用同一个方形矩阵。 */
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
            selected.then_some(self.color.map_or(theme.primary, |c| c.resolve(theme))),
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

/** 绘制单选项中心的选中标记。 */
fn paint_selected_mark(out: &mut Vec<Command>, bounds: Bounds, disabled: bool) {
    let side = bounds.width * (10.0 / 24.0);
    let inset = (bounds.width - side) * 0.5;
    let x = bounds.x + inset;
    let y = bounds.y + inset;
    let base = if disabled { DISABLED_TEXT } else { 0xffe6e8eb };
    rect(out, x, y, side, side, base);
    if !disabled {
        /* 左上和右下分别叠高光和暗色。旋转后它们位于菱形的上方和下方。 */
        let half = side * 0.5;
        rect(out, x, y, half, half, 0xffffffff);
        rect(out, x + half, y + half, half, half, 0xffd0d1d4);
    }
}
