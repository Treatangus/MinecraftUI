/*! 把多个单选项组合在同一条选择状态下。 */

use std::cell::RefCell;
use std::rc::Rc;

use minecraftui_runtime::{
    Binding, Component, ComponentContext, Element, Layout, Node, Rect, Signal, ValueChange,
};

use crate::{MinecraftRadio, MinecraftText};

/** 单选组的排列方向，默认横向。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftRadioGroupDirection {
    /** 沿水平方向排列。 */
    #[default]
    Horizontal,
    /** 沿垂直方向排列。 */
    Vertical,
}

/** 一个含稳定值、绑定标签和独立禁用状态的选项。 */
#[derive(Clone)]
pub struct MinecraftRadioOption {
    /** 控件当前的业务值。 */
    value: usize,
    /** 展示给用户的标签。 */
    label: Binding<String>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
}

impl MinecraftRadioOption {
    /** 创建选项。同组值须唯一，未绑定时为未选择状态保留 `usize::MAX`。 */
    pub fn new(value: usize, label: impl Into<Binding<String>>) -> Self {
        Self {
            value,
            label: label.into(),
            disabled: false.into(),
        }
    }

    /** 设置此选项的禁用状态。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
}

/** 带响应式选择值的横向或纵向单选组。 */
pub struct MinecraftRadioGroup {
    /** 与当前控件关联的配置。 */
    options: Vec<MinecraftRadioOption>,
    /** 展示给用户的标签。 */
    label: Option<Binding<String>>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 是否阻止用户改写当前值。 */
    readonly: Binding<bool>,
    /** 当前选中的业务项。 */
    selection: Option<Signal<usize>>,
    /** 首次挂载时使用的初始值。 */
    initial: usize,
    /** 由外部提供的受控值。 */
    controlled: Option<Binding<usize>>,
    /** 内容排列方向。 */
    direction: MinecraftRadioGroupDirection,
    /** 相邻内容之间的逻辑间距。 */
    gap: f32,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 值变化时接收旧值、新值与输入来源的回调。 */
    on_change: Option<crate::ChangeHandler<usize>>,
}

impl MinecraftRadioGroup {
    /** 创建单选组。未绑定时用 `usize::MAX` 表示尚未选择。 */
    pub fn new(options: Vec<MinecraftRadioOption>) -> Self {
        Self {
            options,
            label: None,
            disabled: false.into(),
            readonly: false.into(),
            selection: None,
            initial: usize::MAX,
            controlled: None,
            direction: MinecraftRadioGroupDirection::default(),
            gap: 10.0,
            font_size: 17.0,
            on_change: None,
        }
    }

    /** 替换选项。值决定重新排列时各选项的身份。 */
    pub fn options(mut self, options: Vec<MinecraftRadioOption>) -> Self {
        self.options = options;
        self
    }

    /** 设置选项上方的组标题。 */
    pub fn label(mut self, label: impl Into<Binding<String>>) -> Self {
        self.label = Some(label.into());
        self
    }

    /** 设置所有选项及组标题的逻辑字号。 */
    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
        self
    }

    /** 设置选项排列方向。 */
    pub fn direction(mut self, direction: MinecraftRadioGroupDirection) -> Self {
        self.direction = direction;
        self
    }

    /** 设置选项之间的逻辑像素间距。 */
    pub fn gap(mut self, gap: f32) -> Self {
        if gap.is_finite() && gap >= 0.0 {
            self.gap = gap;
        }
        self
    }

    /** 禁用组内全部选项，保留已选择的值。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 组内选项可获得焦点，但用户不能更改选择。 */
    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.readonly = readonly.into();
        self
    }

    /** 绑定整组共用的选择信号。 */
    pub fn bind_selection(mut self, selection: impl Into<Signal<usize>>) -> Self {
        self.selection = Some(selection.into());
        self.controlled = None;
        self
    }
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

    /** 用户选中不同值时在提交后调用一次。 */
    pub fn on_change(mut self, callback: impl FnMut(ValueChange<usize>) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

impl Component for MinecraftRadioGroup {
    /** 将单选组的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let selection = self
            .selection
            .clone()
            .unwrap_or_else(|| context.state(|| Signal::new(self.initial)).clone());
        let options = self
            .options
            .iter()
            .map(|option| {
                let group_disabled = self.disabled.clone();
                let option_disabled = option.disabled.clone();
                let disabled =
                    Binding::derive(move || group_disabled.get() || option_disabled.get());
                let radio = MinecraftRadio::new(option.label.clone())
                    .font_size(self.font_size)
                    .option(option.value)
                    .disabled(disabled)
                    .readonly(self.readonly.clone())
                    .bind_selection(selection.clone())
                    .with_change_handler(self.on_change.clone());
                let radio = if let Some(external) = &self.controlled {
                    radio.selection(external.clone())
                } else {
                    radio
                };
                Node::component(option.value.to_string(), Layout::default(), radio)
            })
            .collect();
        let layout = Layout::default();
        let options = match self.direction {
            MinecraftRadioGroupDirection::Horizontal => {
                Node::row("options", layout, self.gap, options)
            }
            MinecraftRadioGroupDirection::Vertical => {
                Node::column("options", layout, self.gap, options)
            }
        };
        let mut content = Vec::with_capacity(self.label.is_some() as usize + 1);
        if let Some(label) = &self.label {
            let heading = MinecraftText::new(label.clone())
                .font_size(self.font_size)
                .disabled(self.disabled.clone());
            content.push(Node::component("label", layout, heading));
        }
        content.push(options);
        Element::from(Rect::new(0.0)).with_children(6.0, content)
    }
}
