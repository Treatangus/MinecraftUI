//! 为输入控件组合标签、说明与校验消息。

use std::rc::Rc;

use minecraftui_core::{Binding, Component, ComponentContext, Element, Layout, Node, Rect};

use crate::{
    minecraft_app::ShellSlot, minecraft_form::MinecraftFormHandle, minecraft_text::MinecraftText,
    oreui_colors, oreui_theme::MinecraftTheme,
};

/// 包装输入控件。错误优先于成功消息和提示。
#[derive(Default)]
pub struct MinecraftFormField {
    name: Option<String>,
    label: Option<Binding<String>>,
    description: Option<Binding<String>>,
    hint: Option<Binding<String>>,
    error: Option<Binding<String>>,
    success: Option<Binding<String>>,
    required: Option<Binding<bool>>,
    disabled: Option<Binding<bool>>,
    content: Option<ShellSlot>,
}

impl MinecraftFormField {
    pub fn new() -> Self {
        Self::default()
    }

    /// 读取外层表单中同名字段的校验结果。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn label(mut self, text: impl Into<Binding<String>>) -> Self {
        self.label = Some(text.into());
        self
    }

    pub fn description(mut self, text: impl Into<Binding<String>>) -> Self {
        self.description = Some(text.into());
        self
    }

    pub fn hint(mut self, text: impl Into<Binding<String>>) -> Self {
        self.hint = Some(text.into());
        self
    }

    pub fn error(mut self, text: impl Into<Binding<String>>) -> Self {
        self.error = Some(text.into());
        self
    }

    pub fn success(mut self, text: impl Into<Binding<String>>) -> Self {
        self.success = Some(text.into());
        self
    }

    pub fn required(mut self, required: impl Into<Binding<bool>>) -> Self {
        self.required = Some(required.into());
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = Some(disabled.into());
        self
    }

    pub fn content(mut self, content: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(content));
        self
    }
}

impl Component for MinecraftFormField {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let disabled = self.disabled.as_ref().is_some_and(Binding::get);
        let theme = cx.inherited::<MinecraftTheme>();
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
            children.push(Node::column("control", Layout::default(), 4.0, content()));
        }
        let error = text(&self.error).or_else(|| {
            let name = self.name.as_ref()?;
            cx.inherited::<MinecraftFormHandle>()?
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

fn text(value: &Option<Binding<String>>) -> Option<String> {
    value
        .as_ref()
        .map(Binding::get)
        .filter(|text| !text.is_empty())
}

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
