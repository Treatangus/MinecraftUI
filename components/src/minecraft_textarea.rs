//! 复用原生编辑器的多行输入控件。

use minecraftui_core::{Binding, Component, ComponentContext, Element, Signal, ValueChange};

use crate::minecraft_text_field::{EditorMode, EditorOptions};

/// 支持换行、软折行、选取光标位置和纵向键盘导航的输入框。
pub struct MinecraftTextarea {
    options: EditorOptions,
    rows: usize,
    auto_grow: Binding<bool>,
    max_length: usize,
}

impl Default for MinecraftTextarea {
    fn default() -> Self {
        Self {
            options: EditorOptions::default(),
            rows: 3,
            auto_grow: false.into(),
            max_length: 0,
        }
    }
}

impl MinecraftTextarea {
    pub fn new() -> Self {
        Self::default()
    }

    /// 绑定输入值，内含换行符的文字按多行显示。
    pub fn bind_text(mut self, text: Signal<String>) -> Self {
        self.options.text = Some(text);
        self
    }

    /// 设置为空时的提示。
    pub fn placeholder(mut self, placeholder: impl Into<Binding<String>>) -> Self {
        self.options.placeholder = placeholder.into();
        self
    }

    /// 设置逻辑字号，仅接受有限正值。
    pub fn font_size(mut self, font_size: f32) -> Self {
        self.options.set_font_size(font_size);
        self
    }

    /// 禁用后拒绝焦点和用户输入。
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.options.disabled = disabled.into();
        self
    }

    /// 在保留键盘导航的同时停止编辑。
    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.options.readonly = readonly.into();
        self
    }

    /// 设置初始可见行数，至少保留一行。
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }

    /// 根据文本中的换行扩展到至少所需行数。
    pub fn auto_grow(mut self, auto_grow: impl Into<Binding<bool>>) -> Self {
        self.auto_grow = auto_grow.into();
        self
    }

    /// 限制用户输入中的 Unicode 字符数。0 表示不限制。
    pub fn max_length(mut self, max_length: usize) -> Self {
        self.max_length = max_length;
        self
    }

    /// 用户编辑提交后调用，携带编辑前后的完整文本。
    pub fn on_change(mut self, callback: impl FnMut(ValueChange<String>) + 'static) -> Self {
        self.options.set_on_change(callback);
        self
    }
}

impl Component for MinecraftTextarea {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        self.options.render(
            cx,
            EditorMode::Multi {
                rows: self.rows,
                auto_grow: self.auto_grow.clone(),
                max_length: self.max_length,
            },
        )
    }
}
