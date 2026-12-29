/*! 复用原生编辑器的多行输入控件。 */

use minecraftui_runtime::{Binding, Component, ComponentContext, Element, Signal, ValueChange};

use crate::minecraft_text_field::{EditorMode, EditorOptions};

/** 支持换行、软折行、光标定位和纵向键盘导航。获得焦点时仅显示闪烁光标，边框保持原样。 */
pub struct MinecraftTextArea {
    /** 与当前控件关联的配置。 */
    pub(crate) options: EditorOptions,
    /** 表格或列表的行数据。 */
    rows: usize,
    /** 是否随行数自动增加高度。 */
    auto_grow: Binding<bool>,
    /** 输入长度上限。 */
    max_length: usize,
}

impl Default for MinecraftTextArea {
    /** 返回多行文本域的默认配置。 */
    fn default() -> Self {
        Self {
            options: EditorOptions::default(),
            rows: 3,
            auto_grow: false.into(),
            max_length: 0,
        }
    }
}

impl MinecraftTextArea {
    /** 创建多行文本域。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 绑定输入值，内含换行符的文字按多行显示。 */
    pub fn bind_text(mut self, text: impl Into<Signal<String>>) -> Self {
        self.options.controlled = None;
        self.options.text = Some(text.into());
        self
    }

    /** 设置为空时的提示。 */
    pub fn placeholder(mut self, placeholder: impl Into<Binding<String>>) -> Self {
        self.options.placeholder = placeholder.into();
        self
    }

    /** 设置逻辑字号，仅接受有限正值。 */
    pub fn font_size(mut self, font_size: f32) -> Self {
        self.options.set_font_size(font_size);
        self
    }

    /** 禁用后拒绝焦点和用户输入。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.options.disabled = disabled.into();
        self
    }

    /** 在保留键盘导航的同时停止编辑。 */
    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.options.readonly = readonly.into();
        self
    }

    /** 设置初始可见行数，至少保留一行。 */
    pub fn min_rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }

    /** 限制自动增高时的可见行数。 */
    pub fn max_rows(mut self, rows: usize) -> Self {
        self.options.max_rows = rows.max(1);
        self
    }
    /** 焦点发生变化时返回当前是否聚焦。 */
    pub fn on_focus(mut self, callback: impl FnMut(bool) + 'static) -> Self {
        self.options.on_focus = Some(std::rc::Rc::new(std::cell::RefCell::new(callback)));
        self
    }
    /** 在编辑器失去焦点时通知调用方。 */
    pub fn on_blur(mut self, callback: impl FnMut() + 'static) -> Self {
        self.options.on_blur = Some(std::rc::Rc::new(std::cell::RefCell::new(callback)));
        self
    }

    /** 根据文本中的换行扩展到至少所需行数。 */
    pub fn auto_grow(mut self, auto_grow: impl Into<Binding<bool>>) -> Self {
        self.auto_grow = auto_grow.into();
        self
    }

    /** 限制用户输入中的 Unicode 字符数。0 表示不限制。 */
    pub fn max_length(mut self, max_length: usize) -> Self {
        self.max_length = max_length;
        self
    }

    /** 用户编辑提交后调用，携带编辑前后的完整文本。 */
    pub fn on_change(mut self, callback: impl FnMut(ValueChange<String>) + 'static) -> Self {
        self.options.set_on_change(callback);
        self
    }
}

impl Component for MinecraftTextArea {
    /** 将多行文本域的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        self.options.render(
            context,
            EditorMode::Multi {
                rows: self.rows,
                auto_grow: self.auto_grow.clone(),
                max_length: self.max_length,
            },
        )
    }
}
