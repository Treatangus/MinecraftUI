/*! 为输入控件组合标签、说明与校验消息。 */

use std::rc::Rc;

use minecraftui_runtime::{Binding, Component, ComponentContext, Element, Layout, Node, Rect};

use crate::{
    minecraft_form::MinecraftFormHandle, minecraft_text::MinecraftText, oreui_colors,
    oreui_theme::MinecraftTheme,
};

/** 将字段标签、校验提示和禁用状态传递给内部编辑器。 */
pub(crate) struct FieldScope {
    /** 为真时阻止用户操作。 */
    pub disabled: bool,
    /** 提供给字段后代的标签文案。 */
    pub label: Option<Binding<String>>,
    /** 字段外层是否已经展示提示或错误。 */
    pub has_message: bool,
}

/** 表单字段禁用时，内部独立操作（包括数值步进器）与编辑区同步禁用。 */
pub(crate) fn field_disabled(context: &ComponentContext<'_>, own: &Binding<bool>) -> Binding<bool> {
    if context
        .inherited::<FieldScope>()
        .is_some_and(|field| field.disabled)
    {
        true.into()
    } else {
        own.clone()
    }
}

/** 包装输入控件。错误优先于成功消息和提示。 */
#[derive(Default)]
pub struct MinecraftFormField {
    /** 供查找或显示使用的名称。 */
    name: Option<String>,
    /** 展示给用户的标签。 */
    label: Option<Binding<String>>,
    /** 标题或字段下的补充说明。 */
    description: Option<Binding<String>>,
    /** 输入或校验提示。 */
    hint: Option<Binding<String>>,
    /** 当前的错误信息。 */
    error: Option<Binding<String>>,
    /** 字段校验成功后的提示。 */
    success: Option<Binding<String>>,
    /** 是否要求存在有效值。 */
    required: Option<Binding<bool>>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Option<Binding<bool>>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
}

impl MinecraftFormField {
    /** 创建表单字段。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 读取外层表单中同名字段的校验结果。 */
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /** 设置面向用户的标签文案。 */
    pub fn label(mut self, text: impl Into<Binding<String>>) -> Self {
        self.label = Some(text.into());
        self
    }

    /** 设置补充说明文案。 */
    pub fn description(mut self, text: impl Into<Binding<String>>) -> Self {
        self.description = Some(text.into());
        self
    }

    /** 设置输入提示。 */
    pub fn hint(mut self, text: impl Into<Binding<String>>) -> Self {
        self.hint = Some(text.into());
        self
    }

    /** 设置校验失败时的提示。 */
    pub fn error(mut self, text: impl Into<Binding<String>>) -> Self {
        self.error = Some(text.into());
        self
    }

    /** 设置校验成功时显示的提示。 */
    pub fn success(mut self, text: impl Into<Binding<String>>) -> Self {
        self.success = Some(text.into());
        self
    }

    /** 标记是否必填。 */
    pub fn required(mut self, required: impl Into<Binding<bool>>) -> Self {
        self.required = Some(required.into());
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = Some(disabled.into());
        self
    }

    /** 用普通组合函数声明内部内容。 */
    pub fn content(mut self, content: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(content));
        self
    }
}

impl Component for MinecraftFormField {
    /** 将表单字段的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let disabled = self.disabled.as_ref().is_some_and(Binding::get);
        let theme = context.inherited::<MinecraftTheme>();
        let muted = theme
            .as_ref()
            .map_or(oreui_colors::TEXT_MUTED, |theme| theme.muted);
        let primary = theme
            .as_ref()
            .map_or(oreui_colors::TEXT, |theme| theme.text);
        let mut children = Vec::new();
        if let Some(mut label) = text(&self.label) {
            if self.required.as_ref().is_some_and(Binding::get) {
                label.push_str(" *");
            }
            children.push(message("label", label, 16.0, primary, disabled));
        }
        if let Some(description) = text(&self.description) {
            children.push(message("description", description, 13.0, muted, disabled));
        }
        if let Some(content) = &self.content {
            children.push(
                Node::column("control", Layout::default(), 4.0, content()).with_context(Rc::new(
                    FieldScope {
                        disabled,
                        label: self.label.clone(),
                        has_message: self.error.is_some()
                            || self.hint.is_some()
                            || self.success.is_some()
                            || self.name.is_some(),
                    },
                )),
            );
        }
        let error = text(&self.error).or_else(|| {
            let name = self.name.as_ref()?;
            context
                .inherited::<MinecraftFormHandle>()?
                .result()
                .errors
                .remove(name)
        });
        if let Some((message_text, color)) = error
            .map(|error| (error, oreui_colors::TEXT_ERROR))
            .or_else(|| text(&self.success).map(|success| (success, oreui_colors::TEXT_SUCCESS)))
            .or_else(|| text(&self.hint).map(|hint| (hint, muted)))
        {
            children.push(message("message", message_text, 13.0, color, disabled));
        }
        Element::new(Rect::new(0.0)).with_children(4.0, children)
    }
}

/** 读取绑定值并过滤空字符串。 */
fn text(value: &Option<Binding<String>>) -> Option<String> {
    value
        .as_ref()
        .map(Binding::get)
        .filter(|text| !text.is_empty())
}

/** 为表单说明或校验消息构建文本节点。 */
fn message(id: &str, text: String, size: f32, color: u32, disabled: bool) -> Node {
    Node::component(
        id,
        Layout::default(),
        MinecraftText::new(text)
            .font_size(size)
            .color(color)
            .disabled(disabled),
    )
}
