/*! 以独立的数值编辑、校验与步进逻辑组合输入框。 */

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use minecraftui_runtime::{
    Binding, Component, ComponentContext, Element, InputSource, Key, Layout, Node, Rect, Signal,
    ValueChange,
};

use crate::{
    MinecraftText, minecraft_button::MinecraftButton, minecraft_form_field::MinecraftFormField,
    minecraft_text_field::MinecraftTextField,
};

/** Basic 只显示编辑框，Horizontal 在编辑框两端放置减号和加号。 */
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum MinecraftNumberInputLayout {
    /** 基础数值输入布局。 */
    Basic,
    /** 沿水平方向排列。 */
    #[default]
    Horizontal,
}

/** 数值编辑器的值来源，区分可写、允许空值与外部受控模式。 */
#[derive(Clone)]
pub enum MinecraftNumberBinding {
    /** 浮点数值。 */
    Number(/** 始终包含有效数值的可写来源。 */ Signal<f64>),
    /** 可清空的可写数值。 */
    Optional(/** 允许清空输入的可写数值。 */ Signal<Option<f64>>),
    /** 由外部只读绑定提供当前值。 */
    Controlled(/** 由调用者决定是否接受候选值的只读来源。 */ Binding<f64>),
    /** 共享步长和端点规则，输入草稿不会直接覆盖已确认值。 */
    Field(/** 与滑块等控件共用的整数编辑模型。 */ crate::IntField),
}

impl<T> From<&Signal<T>> for MinecraftNumberBinding
where
    Self: From<Signal<T>>,
{
    /** 从借用信号建立双向绑定，不复制当前值。 */
    fn from(source: &Signal<T>) -> Self {
        Self::from(Signal::from(source))
    }
}

impl From<Signal<f64>> for MinecraftNumberBinding {
    /** 将输入转换为 MinecraftNumberBinding，保留原值的类型语义。 */
    fn from(value: Signal<f64>) -> Self {
        Self::Number(value)
    }
}
impl From<Signal<Option<f64>>> for MinecraftNumberBinding {
    /** 将输入转换为 MinecraftNumberBinding，保留原值的类型语义。 */
    fn from(value: Signal<Option<f64>>) -> Self {
        Self::Optional(value)
    }
}
impl MinecraftNumberBinding {
    /** 更换来源时撤销未提交的草稿，同一来源的布局更新继续编辑。 */
    fn same_source(&self, next: &Self) -> bool {
        match (self, next) {
            (Self::Number(a), Self::Number(b)) => a.same_source(b),
            (Self::Optional(a), Self::Optional(b)) => a.same_source(b),
            (Self::Controlled(a), Self::Controlled(b)) => !a.source_changed(b),
            (Self::Field(a), Self::Field(b)) => a.same_source(b),
            _ => false,
        }
    }
    /** 读取可选数值，空输入仍保留为空。 */
    fn get(&self) -> Option<f64> {
        match self {
            Self::Number(v) => Some(v.get()),
            Self::Optional(v) => v.get(),
            Self::Controlled(v) => Some(v.get()),
            Self::Field(field) => Some(field.get().into()),
        }
    }

    /** 保存已校验的输入。整数模型返回实际接收的刻度，受控模式保留候选值交给调用方。 */
    fn write(&self, value: Option<f64>, min: f64, max: f64) -> Option<f64> {
        let clamp = |number: f64| number.clamp(min, max);
        match self {
            Self::Field(field) => {
                field.accept(value?);
                Some(field.get().into())
            }
            Self::Number(signal) => {
                let next = clamp(value?);
                signal.set(next);
                Some(next)
            }
            Self::Optional(signal) => {
                let next = value.map(clamp);
                signal.set(next);
                next
            }
            Self::Controlled(_) => value.map(clamp),
        }
    }
}

/** 支持键入、步进、边界、空值与只读的数值输入框。 */
#[derive(Clone)]
pub struct MinecraftNumberInput {
    /** 控件当前的业务值。 */
    value: Option<MinecraftNumberBinding>,
    /** 首次挂载时使用的初始值。 */
    initial: f64,
    /** 子内容的布局配置。 */
    layout: MinecraftNumberInputLayout,
    /** 是否允许直接编辑数值文本。 */
    editable: bool,
    /** 显示在值后面的单位或文字。 */
    suffix: String,
    /** 持续按住时是否重复触发。 */
    repeat: bool,
    /** 允许的最小值。 */
    min: f64,
    /** 允许的最大值。 */
    max: f64,
    /** 相邻数值的步长。 */
    step: f64,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 是否阻止用户改写当前值。 */
    readonly: Binding<bool>,
    /** 尚无值时显示的提示。 */
    placeholder: Binding<String>,
    /** 展示给用户的标签。 */
    label: Binding<String>,
    /** 标题或字段下的补充说明。 */
    description: Binding<String>,
    /** 输入或校验提示。 */
    hint: Binding<String>,
    /** 是否要求存在有效值。 */
    required: Binding<bool>,
    /** 值变化时接收旧值、新值与输入来源的回调。 */
    on_change: Option<crate::ChangeHandler<f64>>,
    /** 一次调整结束后接收最终值的回调。 */
    on_commit: Option<crate::ChangeHandler<f64>>,
    /** 允许清空时通知空值或有效数字的回调。 */
    on_optional_change: Option<crate::ChangeHandler<Option<f64>>>,
}

impl Default for MinecraftNumberInput {
    /** 返回数值输入框的默认配置。 */
    fn default() -> Self {
        Self {
            value: None,
            initial: 0.0,
            layout: MinecraftNumberInputLayout::Horizontal,
            editable: true,
            suffix: String::new(),
            repeat: false,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            step: 1.0,
            disabled: false.into(),
            readonly: false.into(),
            placeholder: "".into(),
            label: "".into(),
            description: "".into(),
            hint: "".into(),
            required: false.into(),
            on_change: None,
            on_commit: None,
            on_optional_change: None,
        }
    }
}

impl MinecraftNumberInput {
    /** 创建数值输入框。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 普通信号只共享数值。显式绑定整数模型时，范围和步长以模型为准。 */
    pub fn bind_value(mut self, value: impl Into<MinecraftNumberBinding>) -> Self {
        self.value = Some(value.into());
        self
    }

    /** 指定非受控实例首次挂载时的初始值。 */
    pub fn default_value(mut self, value: f64) -> Self {
        if value.is_finite() {
            self.initial = value;
        }
        self.value = None;
        self
    }

    /** 由外部控制当前值，变更候选通过 on_change 交给调用方。 */
    pub fn value(mut self, value: impl Into<Binding<f64>>) -> Self {
        self.value = Some(MinecraftNumberBinding::Controlled(value.into()));
        self
    }

    /** 选择输入区与增减按钮的排列方式。 */
    pub fn layout(mut self, layout: MinecraftNumberInputLayout) -> Self {
        self.layout = layout;
        self
    }

    /** 在显示值末尾附加单位或说明。 */
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = suffix.into();
        self
    }

    /** 允许直接输入数字，关闭时保留增减操作。 */
    pub fn editable(mut self, editable: bool) -> Self {
        self.editable = editable;
        self
    }

    /** 控制持续按住增减按钮时是否重复调整。 */
    pub fn repeat(mut self, repeat: bool) -> Self {
        self.repeat = repeat;
        self
    }

    /** 设置数值下界。 */
    pub fn min(mut self, value: f64) -> Self {
        if value.is_finite() {
            self.min = value;
        }
        self
    }

    /** 设置数值上界。 */
    pub fn max(mut self, value: f64) -> Self {
        if value.is_finite() {
            self.max = value;
        }
        self
    }

    /** 设置按钮和方向键的步长。手动输入的数值仅受上下界约束，绑定整数模型时遵循模型刻度。 */
    pub fn step(mut self, step: f64) -> Self {
        if step.is_finite() && step > 0.0 {
            self.step = step;
        }
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, value: impl Into<Binding<bool>>) -> Self {
        self.disabled = value.into();
        self
    }

    /** 允许查看当前值，阻止用户修改。 */
    pub fn readonly(mut self, value: impl Into<Binding<bool>>) -> Self {
        self.readonly = value.into();
        self
    }

    /** 内容为空时显示占位提示。 */
    pub fn placeholder(mut self, value: impl Into<Binding<String>>) -> Self {
        self.placeholder = value.into();
        self
    }

    /** 设置面向用户的标签文案。 */
    pub fn label(mut self, value: impl Into<Binding<String>>) -> Self {
        self.label = value.into();
        self
    }

    /** 设置补充说明文案。 */
    pub fn description(mut self, value: impl Into<Binding<String>>) -> Self {
        self.description = value.into();
        self
    }

    /** 设置输入提示。 */
    pub fn hint(mut self, value: impl Into<Binding<String>>) -> Self {
        self.hint = value.into();
        self
    }

    /** 标记是否必填。 */
    pub fn required(mut self, value: impl Into<Binding<bool>>) -> Self {
        self.required = value.into();
        self
    }

    /** 监听用户提出的值变更，受控模式由调用方决定是否采纳。 */
    pub fn on_change(mut self, callback: impl FnMut(ValueChange<f64>) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }
    /** 在一次编辑或调整结束后通知调用方。 */
    pub fn on_commit(mut self, callback: impl FnMut(ValueChange<f64>) + 'static) -> Self {
        self.on_commit = Some(Rc::new(RefCell::new(callback)));
        self
    }
    /** 接收包含空值在内的数值变更。 */
    pub fn on_optional_change(
        mut self,
        callback: impl FnMut(ValueChange<Option<f64>>) + 'static,
    ) -> Self {
        self.on_optional_change = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

/** 保存数值编辑的草稿和上次已提交值。 */
#[derive(Clone)]
struct NumberState {
    /** 未提供外部绑定时保存的本地值。 */
    local: Signal<f64>,
    /** 尚未确认的编辑文本。 */
    draft: Signal<String>,
    /** 当前是否持有输入焦点，离开时提交本次编辑。 */
    editing: Rc<Cell<bool>>,
}

/** 把文本草稿与合法数值、空值和提交事件同步。 */
#[derive(Clone)]
struct Editor {
    /** 挂载期间保留的交互状态。 */
    state: NumberState,
    /** 控件当前的业务值。 */
    value: MinecraftNumberBinding,
    /** 与当前控件关联的配置。 */
    options: Rc<MinecraftNumberInput>,
}

impl Editor {
    /** 把数值格式化为可编辑的字符串。 */
    fn text(&self) -> MinecraftTextField {
        let keyboard = self.clone();
        let focus = self.clone();
        MinecraftTextField::new()
            .keyboard_type(minecraftui_runtime::KeyboardType::Number {
                signed: self.options.min < 0.,
                decimal: !matches!(self.value, MinecraftNumberBinding::Field(_)),
            })
            .bind_text(self.state.draft.clone())
            .placeholder(self.options.placeholder.clone())
            .disabled(self.options.disabled.clone())
            .readonly(if self.options.editable {
                self.options.readonly.clone()
            } else {
                true.into()
            })
            .on_focus(move |focused| {
                if focus.state.editing.replace(focused) && !focused && !focus.blocked() {
                    focus.commit(InputSource::Keyboard);
                }
            })
            .on_key(move |key| keyboard.key(key))
    }

    /** 创建采用当前步进规则的增减按钮。 */
    fn stepper(&self, increment: bool) -> MinecraftButton {
        let editor = self.clone();
        let is_blocked = self.clone();
        let disabled = Binding::derive(move || {
            let at_limit = is_blocked.value.get().is_some_and(|value| {
                if increment {
                    value >= is_blocked.options.max
                } else {
                    value <= is_blocked.options.min
                }
            });
            at_limit || is_blocked.blocked()
        });
        MinecraftButton::new(if increment { "+" } else { "−" })
            .repeat(self.options.repeat)
            .disabled(disabled)
            .on_activate(move |source| editor.step(increment, source))
    }

    /** 校验是否允许本次数值调整。 */
    fn blocked(&self) -> bool {
        self.options.disabled.get() || self.options.readonly.get()
    }

    /** 按键盘输入提交草稿或执行步进。 */
    fn key(&self, key: Key) -> bool {
        if self.blocked() {
            return false;
        }
        match key {
            Key::Up => self.step(true, InputSource::Keyboard),
            Key::Down => self.step(false, InputSource::Keyboard),
            Key::Enter => self.commit(InputSource::Keyboard),
            Key::Escape => {
                self.state.draft.set(format_value(self.value.get()));
            }
            _ => return false,
        }
        true
    }

    /** 将数值草稿校验并提交到绑定。 */
    fn commit(&self, source: InputSource) {
        if self.options.editable {
            let text = self.state.draft.peek();
            let trim = text.trim();
            match trim.parse::<f64>() {
                Ok(value) if value.is_finite() => self.publish(Some(value), source),
                _ if trim.is_empty()
                    && matches!(&self.value, MinecraftNumberBinding::Optional(_)) =>
                {
                    self.publish(None, source)
                }
                _ => {
                    self.state.draft.set(format_value(self.value.get()));
                }
            }
        }
    }

    /** 按指定方向增减一个步长。 */
    fn step(&self, increment: bool, source: InputSource) {
        let base = match self.value.get() {
            Some(number) if number.is_finite() => number,
            _ if self.options.min.is_finite() => self.options.min,
            _ => 0.0,
        };
        let value = if increment {
            base + self.options.step
        } else {
            base - self.options.step
        };
        if value.is_finite() {
            /* 限制有效位数，避免浮点步进误差显示在输入框里。 */
            let next = if value.fract() == 0.0 {
                value
            } else {
                format!("{value:.14e}").parse().unwrap_or(value)
            };
            self.publish(Some(next), source);
        }
    }

    /** 把通过校验的数值和输入来源交给回调。 */
    fn publish(&self, value: Option<f64>, source: InputSource) {
        let old_value = self.value.get();
        let new_value = self.value.write(value, self.options.min, self.options.max);
        if old_value != new_value {
            if let Some(callback) = &self.options.on_optional_change {
                (callback.borrow_mut())(ValueChange {
                    old_value,
                    new_value,
                    source,
                });
            }
            if let (Some(old_value), Some(new_value)) = (old_value, new_value) {
                for handler in [&self.options.on_change, &self.options.on_commit]
                    .into_iter()
                    .flatten()
                {
                    (handler.borrow_mut())(ValueChange {
                        old_value,
                        new_value,
                        source,
                    });
                }
            }
        }
        self.state.draft.set(format_value(self.value.get()));
    }

    /** 组合输入区域与增减按钮。 */
    fn row(&self) -> Node {
        let step_size = Layout {
            width: Some(40.0),
            height: Some(42.0),
            ..Layout::default()
        };
        let mut children = Vec::new();
        if self.options.layout == MinecraftNumberInputLayout::Horizontal {
            children.push(Node::component("decrease", step_size, self.stepper(false)));
        }
        children.push(Node::component(
            "editor",
            Layout {
                height: Some(42.0),
                ..Layout::default()
            },
            self.text(),
        ));
        if !self.options.suffix.is_empty() {
            children.push(Node::component(
                "unit",
                Layout::default().with_width(minecraftui_runtime::Length::Auto),
                MinecraftText::new(self.options.suffix.clone()),
            ));
        }
        if self.options.layout == MinecraftNumberInputLayout::Horizontal {
            children.push(Node::component("increase", step_size, self.stepper(true)));
        }
        Node::row(
            "number",
            Layout {
                align: minecraftui_runtime::CrossAxisAlignment::Center,
                ..Layout::default()
            },
            0.0,
            children,
        )
    }
}

impl Component for MinecraftNumberInput {
    /** 将数值输入框的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let mut options = self.clone();
        if let Some(MinecraftNumberBinding::Field(field)) = &options.value {
            let scale = field.scale();
            let (min, max) = scale.bounds().into_inner();
            options.min = min.into();
            options.max = max.into();
            options.step = scale.step_size().into();
        } else {
            options.max = options.max.max(options.min);
        }
        let (state, previous) = context.state(|| {
            (
                NumberState {
                    local: Signal::new(options.initial.clamp(options.min, options.max)),
                    draft: Signal::new(String::new()),
                    editing: Rc::new(Cell::new(false)),
                },
                None::<MinecraftNumberBinding>,
            )
        });
        let value = options
            .value
            .take()
            .unwrap_or_else(|| MinecraftNumberBinding::Number(state.local.clone()));
        let current = value.get();
        if previous
            .as_ref()
            .is_some_and(|source| !source.same_source(&value))
        {
            /* 改用新的草稿信号，让内部输入框同时丢弃旧选区、撤销历史与候选文字。 */
            state.draft = Signal::new(format_value(current));
        } else if !state.editing.get() {
            state.draft.set(format_value(current));
        }
        *previous = Some(value.clone());
        let state = state.clone();
        options.disabled = crate::minecraft_form_field::field_disabled(context, &self.disabled);
        let editor = Editor {
            state,
            value,
            options: Rc::new(options),
        };
        /* 外层已提供标签和辅助信息，避免再次包裹 FieldScope，保留父级无障碍名称。 */
        if context
            .inherited::<crate::minecraft_form_field::FieldScope>()
            .is_some()
        {
            return Element::new(Rect::new(0.0)).with_children(0.0, vec![editor.row()]);
        }
        let field = MinecraftFormField::new()
            .label(self.label.clone())
            .description(self.description.clone())
            .hint(self.hint.clone())
            .required(self.required.clone())
            .disabled(self.disabled.clone())
            .content(move || vec![editor.row()]);
        Element::new(Rect::new(0.0)).with_children(
            0.0,
            vec![Node::component("field", Layout::default(), field)],
        )
    }
}

/** 让空值和无效的外部数值保持空白。 */
fn format_value(value: Option<f64>) -> String {
    value
        .filter(|number| number.is_finite())
        .map_or_else(String::new, |number| number.to_string())
}

/** 直接从构造器取值，防止文档按布尔类型猜测默认值。 */
#[cfg(test)]
#[test]
fn documented_default_editable() {
    let control = MinecraftNumberInput::new();
    crate::verify_default("MinecraftNumberInput.editable", control.editable);
    assert!(!control.editable(false).editable);
}
