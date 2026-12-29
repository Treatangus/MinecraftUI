/*! Ore UI 单行输入框及多行输入框共用的编辑逻辑。 */

use std::{cell::RefCell, ops::Range, rc::Rc};

use minecraftui_runtime::{
    Binding, Bounds, Command, Component, ComponentContext, EditBuffer, EditCommand, Element,
    ElementExt, InputSource, Insets, Key, KeyboardType, Layout, Length, Node, Rect, Signal,
    TextInput, TextInputState, TextMetrics, TextUnit, UnicodeSegmentation, ValueChange,
    VisualState, grapheme_floor, surrounding_range, wrap_text,
};

use crate::minecraft_form_field::FieldScope;
use crate::minecraft_locale_provider::control_message;
use crate::ore_ui::{
    Bevel, DISABLED_EDGE, DISABLED_FACE, DISABLED_SHADOW, DISABLED_TEXT, INK, TEXT, inset, label,
    paint_framed, rect,
};

/** 文本编辑区的默认内边距。 */
const DEFAULT_PADDING: Insets = Insets {
    left: 10.0,
    top: 7.0,
    right: 10.0,
    bottom: 4.0,
};
/** 插入光标和输入法预编辑下划线的颜色。 */
const CARET_COLOR: u32 = 0xff6cc349;
/** 插入光标的绘制宽度。 */
const CARET_WIDTH: f32 = 2.0;
/** 插入光标切换可见性所用的毫秒间隔。 */
const CARET_INTERVAL_MS: u64 = 500;

/** 文本编辑框的边缘与背景样式。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftTextFieldVariant {
    /** 使用内凹式边缘。 */
    #[default]
    Inset,
    /** 突出边缘轮廓。 */
    Outlined,
    /** 无额外装饰的表面。 */
    Plain,
}

/** 输入框两侧的图标、前后缀和自定义内容。 */
#[derive(Clone, Default)]
struct Decorations {
    /** 当前选用的外观预设。 */
    variant: MinecraftTextFieldVariant,
    /** 起始侧自定义内容。 */
    leading: Option<crate::NodeContent>,
    /** 末尾的自定义内容。 */
    trailing: Option<crate::NodeContent>,
    /** 内容起始位置的前缀。 */
    prefix: Option<Binding<String>>,
    /** 显示在值后面的单位或文字。 */
    suffix: Option<Binding<String>>,
    /** 标题文案。 */
    title: Option<Binding<String>>,
    /** 标题或字段下的补充说明。 */
    description: Option<Binding<String>>,
    /** 当前的错误信息。 */
    error: Option<Binding<String>>,
    /** 内容起始侧的图标。 */
    leading_icon: Option<Binding<String>>,
    /** 内容末尾的图标。 */
    trailing_icon: Option<Binding<String>>,
    /** 是否允许用户主动清空内容。 */
    clearable: bool,
    /** 是否允许用户切换密码可见性。 */
    password_toggle: bool,
    /** 是否显示输入长度计数。 */
    counter: bool,
    /** 用户主动清空时的回调。 */
    on_clear: Option<crate::NotificationHandler>,
}

/** 单行输入允许的字符类型。过滤仅应用于用户提交的输入。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftTextFilter {
    /** 接受普通文本，换行仍受编辑器行数限制。 */
    #[default]
    Text,
    /** 仅接受 ASCII 数字。 */
    Number,
    /** 仅接受 ASCII 字母。 */
    Letter,
    /** 仅接受预定义的 ASCII 运算符和标点。 */
    Operator,
    /** 接受 ASCII 字母、数字、空格及预定义符号。 */
    Base,
    /** 拒绝输入任何字符。 */
    None,
}

impl MinecraftTextFilter {
    /** 判断单个字符是否符合当前过滤规则。 */
    fn allows(self, character: char) -> bool {
        let operator = "`!@#$%^&*()-_=+[]{};':\"\\|,.<>/?~".contains(character);
        match self {
            Self::Text => true,
            Self::Number => character.is_ascii_digit(),
            Self::Letter => character.is_ascii_alphabetic(),
            Self::Operator => operator,
            Self::Base => character.is_ascii_alphanumeric() || character == ' ' || operator,
            Self::None => false,
        }
    }
}

/** 单行编辑器通过闪烁的插入光标提示焦点，外框保持所选样式。 */
#[derive(Clone, Default)]
pub struct MinecraftTextField {
    /** 与当前控件关联的配置。 */
    options: EditorOptions,
}

impl MinecraftTextField {
    /** 指定软键盘布局。数字过滤器默认请求纯数字键盘，显式提示不改变字符过滤规则。 */
    pub fn keyboard_type(mut self, keyboard: KeyboardType) -> Self {
        self.options.keyboard = Some(keyboard);
        self
    }

    /** 限制文本长度。 */
    pub fn max_length(mut self, chars: usize) -> Self {
        self.options.limit = chars;
        self
    }

    /** 允许用户通过清空按钮移除当前内容。 */
    pub fn clearable(mut self, enabled: bool) -> Self {
        self.options.decor.clearable = enabled;
        self
    }
    /** 显示切换密码可见性的操作。 */
    pub fn password_toggle(mut self, enabled: bool) -> Self {
        self.options.decor.password_toggle = enabled;
        self
    }
    /** 在用户主动清空时通知调用方。 */
    pub fn on_clear(mut self, callback: impl FnMut() + 'static) -> Self {
        self.options.decor.on_clear = Some(Rc::new(RefCell::new(callback)));
        self
    }
    /** 自定义内容起始端的布局。 */
    pub fn leading_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.options.decor.leading = Some(Rc::new(compose));
        self
    }
    /** 自定义内容末尾的布局。 */
    pub fn trailing_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.options.decor.trailing = Some(Rc::new(compose));
        self
    }
    /** 在输入内容前显示固定文案。 */
    pub fn prefix(mut self, text: impl Into<Binding<String>>) -> Self {
        self.options.decor.prefix = Some(text.into());
        self
    }
    /** 在显示值末尾附加单位或说明。 */
    pub fn suffix(mut self, text: impl Into<Binding<String>>) -> Self {
        self.options.decor.suffix = Some(text.into());
        self
    }
    /** 在内容起始端显示指定图标。 */
    pub fn leading_icon(mut self, name: impl Into<Binding<String>>) -> Self {
        self.options.decor.leading_icon = Some(name.into());
        self
    }
    /** 在内容末尾显示指定图标。 */
    pub fn trailing_icon(mut self, name: impl Into<Binding<String>>) -> Self {
        self.options.decor.trailing_icon = Some(name.into());
        self
    }
    /** 创建单行输入框。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 与应用双向同步文本。无绑定时由组件持有本地文本。 */
    pub fn bind_text(mut self, text: impl Into<Signal<String>>) -> Self {
        self.options.controlled = None;
        self.options.text = Some(text.into());
        self
    }

    /** 设置编辑器为空时显示的提示文案。 */
    pub fn placeholder(mut self, placeholder: impl Into<Binding<String>>) -> Self {
        self.options.placeholder = placeholder.into();
        self
    }

    /** 设置逻辑字号，仅接受有限正值。 */
    pub fn font_size(mut self, size: f32) -> Self {
        self.options.set_font_size(size);
        self
    }

    /** 禁用后停止处理输入，并释放焦点。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.options.disabled = disabled.into();
        self
    }

    /** 只读编辑器可获得焦点及移动光标，拒绝编辑。 */
    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.options.readonly = readonly.into();
        self
    }

    /** 设置用户输入过滤器。 */
    pub fn filter(mut self, filter: MinecraftTextFilter) -> Self {
        self.options.filter = filter;
        self
    }

    /** 用遮罩字符展示内容，绑定与事件仍携带原文。 */
    pub fn password(mut self, password: impl Into<Binding<bool>>) -> Self {
        self.options.password = password.into();
        self
    }

    /** 用户编辑时先提交新文本，再发送改动。 */
    pub fn on_change(mut self, callback: impl FnMut(ValueChange<String>) + 'static) -> Self {
        self.options.set_on_change(callback);
        self
    }

    /** 用户输入被字符过滤器拒绝时触发。 */
    pub fn on_invalid_input(mut self, callback: impl FnMut() + 'static) -> Self {
        self.options.on_invalid_input = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 编辑前处理按键。返回 true 时停止常规编辑和场景导航。 */
    pub fn on_key(mut self, callback: impl FnMut(Key) -> bool + 'static) -> Self {
        self.options.on_key = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 每次焦点变化时通知调用方。 */
    pub fn on_focus(mut self, callback: impl FnMut(bool) + 'static) -> Self {
        self.options.on_focus = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 失去焦点时通知调用方。 */
    pub fn on_blur(mut self, callback: impl FnMut() + 'static) -> Self {
        self.options.on_blur = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

impl Component for MinecraftTextField {
    /** 将单行输入框的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        self.options.render(context, EditorMode::Single)
    }
}

/** 单行和多行编辑器共用的声明属性。 */
#[derive(Clone)]
pub(crate) struct EditorOptions {
    /** 输入框两侧的装饰配置。 */
    decor: Decorations,
    /** 首次挂载且没有外部值时显示的内容。 */
    default_text: String,
    /** 由外部提供的受控值。 */
    pub(crate) controlled: Option<Binding<String>>,
    /** 允许输入的字符长度上限。 */
    limit: usize,
    /** 多行输入框允许增高到的最大行数。 */
    pub(crate) max_rows: usize,
    /** 确认提交时调用的处理函数。 */
    on_submit: Option<crate::EventHandler<String>>,
    /** 禁用条件，生效时拦截控件操作。 */
    pub(crate) disabled: Binding<bool>,
    /** 是否阻止用户改写当前值。 */
    pub(crate) readonly: Binding<bool>,
    /** 双向绑定的文本源。 */
    pub(crate) text: Option<Signal<String>>,
    /** 尚无值时显示的提示。 */
    pub(crate) placeholder: Binding<String>,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 对提交字符执行的过滤规则。 */
    filter: MinecraftTextFilter,
    /** 向宿主请求的软键盘类型。 */
    keyboard: Option<KeyboardType>,
    /** 是否隐藏用户输入的实际字符。 */
    password: Binding<bool>,
    /** 值变化时接收旧值、新值与输入来源的回调。 */
    on_change: Option<crate::ChangeHandler<String>>,
    /** 输入未通过过滤规则时的通知。 */
    on_invalid_input: Option<crate::NotificationHandler>,
    /** 由应用优先处理的键盘事件。 */
    on_key: Option<crate::EventHandler<Key, bool>>,
    /** 输入焦点变化时的回调。 */
    pub(crate) on_focus: Option<crate::EventHandler<bool>>,
    /** 编辑器失去焦点后的回调。 */
    pub(crate) on_blur: Option<crate::NotificationHandler>,
}

impl Default for EditorOptions {
    /** 返回首次声明使用的默认配置。 */
    fn default() -> Self {
        Self {
            decor: Decorations::default(),
            default_text: String::new(),
            controlled: None,
            limit: 0,
            max_rows: usize::MAX,
            on_submit: None,
            disabled: false.into(),
            readonly: false.into(),
            text: None,
            placeholder: "".into(),
            font_size: 17.0,
            filter: MinecraftTextFilter::default(),
            keyboard: None,
            password: false.into(),
            on_change: None,
            on_invalid_input: None,
            on_key: None,
            on_focus: None,
            on_blur: None,
        }
    }
}

impl EditorOptions {
    /** 只接收有效的逻辑字号。 */
    pub(crate) fn set_font_size(&mut self, size: f32) {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
    }

    /** 替换内容变化时调用的处理函数。 */
    pub(crate) fn set_on_change(&mut self, callback: impl FnMut(ValueChange<String>) + 'static) {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
    }

    /** 将编辑选项应用到当前挂载状态并构建显示元素。 */
    pub(crate) fn render(&self, context: &mut ComponentContext<'_>, mode: EditorMode) -> Element {
        let field = context.inherited::<FieldScope>();
        let mut options = self.clone();
        if field.as_ref().is_some_and(|s| s.disabled) {
            options.disabled = true.into();
        }
        let state = context
            .state(|| Rc::new(RefCell::new(Editor::new(options.clone(), mode.clone()))))
            .clone();
        {
            let mut editor = state.borrow_mut();
            editor.update(&options, mode);
            editor.options.font_size = context.font_size(self.font_size);
            editor.metrics = context.inherited::<TextMetrics>();
            editor.default_padding = context.layout().padding.is_none();
        }
        let decor = &self.decor;
        let title = field
            .as_ref()
            .and_then(|s| s.label.clone())
            .or_else(|| decor.title.clone());
        let name = title.clone().unwrap_or_else(|| self.placeholder.clone());
        let show_title = field.is_none() && title.is_some();
        let show_details = !field.as_ref().is_some_and(|f| f.has_message)
            && (decor.description.is_some() || decor.error.is_some());
        let extras = decor.leading.is_some()
            || decor.trailing.is_some()
            || decor.leading_icon.is_some()
            || decor.trailing_icon.is_some()
            || decor.prefix.is_some()
            || decor.suffix.is_some()
            || decor.clearable
            || decor.password_toggle;
        let body = EditorBody(state.clone(), name);
        if !extras && !show_title && !show_details && !decor.counter {
            return body.render(context);
        }
        let mut children = Vec::new();
        if let Some(title) = title.filter(|_| show_title) {
            children.push(Node::component(
                "title",
                Layout::default(),
                crate::MinecraftText::new(title).font_size(16.0).wrap(true),
            ));
        }
        let mut row = vec![];
        let unit = |id, value: &Binding<String>| {
            Node::component(
                id,
                Layout::default().with_width(Length::Auto),
                crate::MinecraftText::new(value.clone()).font_size(14.0),
            )
        };
        let edge = |id,
                    slot: &Option<crate::NodeContent>,
                    icon: &Option<Binding<String>>,
                    row: &mut Vec<Node>| {
            if let Some(slot) = slot {
                row.push(Node::column(
                    id,
                    Layout::default().with_width(Length::Auto),
                    0.0,
                    slot(),
                ));
            } else if let Some(icon) = icon {
                row.push(Node::component(
                    id,
                    Layout::default().with_width(24.0).with_height(24.0),
                    crate::MinecraftIcon::named(icon.clone()).size(20.0),
                ));
            }
        };
        edge("leading", &decor.leading, &decor.leading_icon, &mut row);
        if let Some(prefix) = &decor.prefix {
            row.push(unit("prefix", prefix));
        }
        row.push(Node::component(
            "editor",
            Layout {
                min_width: Some(28.0),
                ..Default::default()
            },
            body,
        ));
        if let Some(suffix) = &decor.suffix {
            row.push(unit("suffix", suffix));
        }
        let button_layout = Layout::default().with_width(34.0).with_height(34.0);
        if decor.clearable && !state.borrow().value().is_empty() {
            let editor = state.clone();
            let clear = decor.on_clear.clone();
            let disabled = !editor.borrow().editable();
            let button = crate::MinecraftButton::new("×")
                .variant(crate::MinecraftButtonVariant::Text)
                .disabled(disabled)
                .on_activate(move |source| {
                    let old = editor.borrow().value();
                    if !editor.borrow().editable() || old.is_empty() {
                        return;
                    }
                    {
                        let mut state = editor.borrow_mut();
                        state.record(&old, "", 0);
                    }
                    if EditorInput(editor.clone()).commit_from(old, String::new(), source)
                        && let Some(clear) = &clear
                    {
                        clear.borrow_mut()();
                    }
                });
            row.push(
                Node::component("clear", button_layout, button).with_accessibility_label(
                    control_message(context, None, "oreui.input.clear", "clear"),
                ),
            );
        }
        if decor.password_toggle && self.password.get() {
            let revealed = state.borrow().revealed.clone();
            let button = crate::MinecraftButton::new(if revealed.get() { "●" } else { "◉" })
                .variant(crate::MinecraftButtonVariant::Text)
                .disabled(options.disabled.clone())
                .on_activate(move |_| {
                    revealed.set(!revealed.peek());
                });
            row.push(
                Node::component("reveal", button_layout, button).with_accessibility_label(
                    control_message(context, None, "oreui.input.password", "togglePassword"),
                ),
            );
        }
        edge("trailing", &decor.trailing, &decor.trailing_icon, &mut row);
        children.push(Node::row(
            "input",
            Layout {
                align: minecraftui_runtime::CrossAxisAlignment::Center,
                ..Default::default()
            },
            5.0,
            row,
        ));
        let mut footer = Vec::new();
        if show_details {
            let error = decor
                .error
                .as_ref()
                .map(Binding::get)
                .filter(|s| !s.is_empty());
            let color = if error.is_some() {
                crate::oreui_colors::TEXT_ERROR
            } else {
                crate::oreui_colors::TEXT_MUTED
            };
            let text = error
                .or_else(|| decor.description.as_ref().map(Binding::get))
                .unwrap_or_default();
            footer.push(Node::component(
                "message",
                Layout::default(),
                crate::MinecraftText::new(text)
                    .font_size(13.0)
                    .color(color)
                    .wrap(true),
            ));
        }
        if decor.counter {
            let editor = state.borrow();
            let n = editor.value().graphemes(true).count();
            let text = editor
                .mode
                .max_length()
                .or((self.limit > 0).then_some(self.limit))
                .map_or_else(|| n.to_string(), |max| format!("{n}/{max}"));
            footer.push(Node::component(
                "count",
                Layout::default().with_width(Length::Auto),
                crate::MinecraftText::new(text).font_size(13.0),
            ));
        }
        if !footer.is_empty() {
            children.push(Node::row(
                "footer",
                Layout {
                    justify: minecraftui_runtime::MainAxisAlignment::End,
                    ..Default::default()
                },
                6.0,
                footer,
            ));
        }
        Element::new(Rect::new(0.0)).with_children(4.0, children)
    }
}

/** 包含输入区域及其装饰和校验提示的主体。 */
struct EditorBody(
    /** 输入与绘制共用的编辑状态。 */ Rc<RefCell<Editor>>,
    /** 辅助服务使用的输入框名称。 */ Binding<String>,
);
impl Component for EditorBody {
    /** 将编辑状态连接到文本输入会话和绘制元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(EditorPaint(self.0.clone()))
            .with_text_input(EditorInput(self.0.clone()))
            .with_accessibility_label(self.1.clone())
    }
}

/** 生成单行与多行编辑框共用的属性方法。 */
macro_rules! shared_editor_api {
    ($editor:ty) => {
        impl $editor {
            /** 选择控件的视觉样式。 */
            pub fn variant(mut self, variant: MinecraftTextFieldVariant) -> Self {
                self.options.decor.variant = variant;
                self
            }
            /** 显示当前文本长度。 */
            pub fn show_counter(mut self, enabled: bool) -> Self {
                self.options.decor.counter = enabled;
                self
            }
            /** 设置标题文案。 */
            pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
                self.options.decor.title = Some(title.into());
                self
            }
            /** 设置补充说明文案。 */
            pub fn description(mut self, text: impl Into<Binding<String>>) -> Self {
                self.options.decor.description = Some(text.into());
                self
            }
            /** 设置校验失败时的提示。 */
            pub fn error(mut self, text: impl Into<Binding<String>>) -> Self {
                self.options.decor.error = Some(text.into());
                self
            }
            /** 指定非受控编辑器首次挂载时的内容。 */
            pub fn default_text(mut self, text: impl Into<String>) -> Self {
                self.options.default_text = text.into();
                self.options.controlled = None;
                self.options.text = None;
                self
            }
            /** 由外部控制编辑内容，通过 on_change 接收用户输入。 */
            pub fn text(mut self, value: impl Into<Binding<String>>) -> Self {
                self.options.controlled = Some(value.into());
                self.options.text = None;
                self
            }
            /** 在用户提交编辑时返回当前文本。 */
            pub fn on_submit(mut self, callback: impl FnMut(String) + 'static) -> Self {
                self.options.on_submit = Some(Rc::new(RefCell::new(callback)));
                self
            }
        }
    };
}
shared_editor_api!(MinecraftTextField);
shared_editor_api!(crate::MinecraftTextArea);

/** 决定换行、行高及提交按键的编辑模式。 */
#[derive(Clone)]
pub(crate) enum EditorMode {
    /** 单行输入，确认键提交当前值。 */
    Single,
    /** 多行输入，允许在内容中插入换行。 */
    Multi {
        /** 表格或列表的行数据。 */
        rows: usize,
        /** 是否随行数自动增加高度。 */
        auto_grow: Binding<bool>,
        /** 输入长度上限。 */
        max_length: usize,
    },
}

impl EditorMode {
    /** 判断当前模式是否允许多行输入。 */
    fn multiline(&self) -> bool {
        matches!(self, Self::Multi { .. })
    }

    /** 取得当前行模式允许的输入长度。 */
    fn max_length(&self) -> Option<usize> {
        match self {
            Self::Multi { max_length, .. } if *max_length != 0 => Some(*max_length),
            _ => None,
        }
    }
}

/** 保存文本、选区、预编辑、视口和输入回调。 */
struct Editor {
    /** 密码是否暂时以明文显示。 */
    revealed: Signal<bool>,
    /** 与当前控件关联的配置。 */
    options: EditorOptions,
    /** 当前使用的行为模式。 */
    mode: EditorMode,
    /** 未绑定外部信号时保留的编辑文本。 */
    local_text: Signal<String>,
    /** 仅在编辑目标改变时更新，重新排版保留输入法连接。 */
    source_revision: u64,
    /** 与绘制使用相同字体的文字度量服务。 */
    metrics: Option<Rc<TextMetrics>>,
    /** 未显式配置时使用的内边距。 */
    default_padding: bool,
    /** 当前文本、选区与编辑历史。 */
    editing: EditBuffer,
    /** 光标当前的逻辑矩形。 */
    caret_bounds: Option<Bounds>,
    /** 首个可见字符在原字符串中的字节偏移。 */
    first_byte: usize,
    /** 纵向移动光标时尽可能保持的水平位置。 */
    preferred_x: Option<f32>,
    /** 文本可使用的逻辑宽度。 */
    view_width: f32,
    /** 当前是否拥有输入焦点。 */
    focused: bool,
    /** 本次光标闪烁周期的起始时刻。 */
    caret_started: Option<u64>,
    /** 当前闪烁阶段是否绘制光标。 */
    caret_visible: bool,
}

impl Editor {
    /** 根据编辑选项和行模式建立编辑状态。 */
    fn new(options: EditorOptions, mode: EditorMode) -> Self {
        Self {
            local_text: Signal::new(options.default_text.clone()),
            source_revision: 0,
            revealed: Signal::new(false),
            options,
            mode,
            metrics: None,
            default_padding: true,
            editing: EditBuffer::default(),
            caret_bounds: None,
            first_byte: 0,
            preferred_x: None,
            view_width: 0.0,
            focused: false,
            caret_started: None,
            caret_visible: true,
        }
    }

    /** 更新外部配置，保留仍适用的内容与选区。 */
    fn update(&mut self, options: &EditorOptions, mode: EditorMode) {
        let same_source = match (&self.options.text, &options.text) {
            (Some(current), Some(next)) => current.same_source(next),
            (None, None) => match (&self.options.controlled, &options.controlled) {
                (Some(current), Some(next)) => !current.source_changed(next),
                (None, None) => true,
                _ => false,
            },
            _ => false,
        };
        if !same_source {
            self.source_revision = self.source_revision.wrapping_add(1);
            self.revealed.set(false);
            /* 绑定替换时从新文本末尾继续，同一实例重排则保留光标。 */
            if options.text.is_none() && options.controlled.is_none() {
                self.local_text = Signal::new(self.value());
            }
            self.editing = EditBuffer::default();
            self.caret_bounds = None;
            self.first_byte = 0;
            self.preferred_x = None;
            self.reset_caret();
        }
        if options.password.get() {
            self.editing.clear_history();
        }
        self.options = options.clone();
        self.mode = mode;
    }

    /** 读取当前显示的文本。 */
    fn value(&self) -> String {
        if let Some(value) = &self.options.controlled {
            return value.get();
        }
        self.options.text.as_ref().unwrap_or(&self.local_text).get()
    }

    /** 选择用于读写当前文本的信号。 */
    fn value_signal(&self) -> Signal<String> {
        self.options
            .text
            .as_ref()
            .unwrap_or(&self.local_text)
            .clone()
    }

    /** 将光标限制到文本中有效的字素边界。 */
    fn cursor_in(&self, text: &str) -> usize {
        self.editing.caret(text)
    }
    /** 调整选区和可见偏移以跟随新文本。 */
    fn relocate(&mut self, cursor: usize) {
        self.editing.relocate(cursor);
        self.preferred_x = None;
        self.reset_caret();
    }

    /** 同步编辑历史与光标，密码模式不保留可撤销的明文。 */
    fn record(&mut self, old: &str, new: &str, caret: usize) {
        self.editing
            .replace(old, new, caret, self.options.password.get());
        self.preferred_x = None;
        self.reset_caret();
    }

    /** 光标移动后重新开始闪烁周期。 */
    fn reset_caret(&mut self) {
        self.caret_started = None;
        self.caret_visible = true;
    }

    /** 判断当前是否可以修改文本。 */
    fn editable(&self) -> bool {
        !self.options.disabled.get() && !self.options.readonly.get()
    }

    /** 取得当前测量和绘制共同使用的字号。 */
    fn font_size(&self) -> f32 {
        self.options.font_size
    }

    /** 计算单行所需的逻辑高度。 */
    fn line_height(&self) -> f32 {
        self.font_size() * 1.35
    }

    /** 根据内容和留白计算自然高度。 */
    fn natural_height(&self, width: Option<f32>) -> f32 {
        match &self.mode {
            EditorMode::Single => 40.0_f32.max(self.font_size() + 18.0),
            EditorMode::Multi {
                rows, auto_grow, ..
            } => {
                /* 运行时已扣除显式内边距，默认内边距和边框由编辑器自己扣除。 */
                let padding = if self.default_padding {
                    DEFAULT_PADDING
                } else {
                    Insets::default()
                };
                let mut count = *rows;
                if auto_grow.get() {
                    let available =
                        width.unwrap_or(f32::INFINITY) - padding.left - padding.right - 4.0;
                    if available > 0.0 {
                        count = count.max(self.wrapped_lines(&self.value(), available).len());
                    }
                }
                count = count.min(self.options.max_rows.max(*rows));
                count as f32 * self.line_height() + padding.top + padding.bottom + 4.0
            }
        }
    }

    /** 按单调时钟推进当前动画并报告是否需要后续帧。 */
    fn advance(&self, cluster: &str, obscured: bool) -> f32 {
        TextMetrics::measure_with(
            self.metrics.as_deref(),
            if obscured { "•" } else { cluster },
            self.font_size(),
            f32::INFINITY,
        )
        .advance
    }

    /** 测量当前文本片段的显示宽度。 */
    fn run_width(&self, text: &str, obscured: bool) -> f32 {
        text.graphemes(true)
            .map(|cluster| self.advance(cluster, obscured))
            .sum()
    }

    /** 按可用宽度划分编辑器中的可见行。 */
    fn wrapped_lines(&self, text: &str, width: f32) -> Vec<Range<usize>> {
        let obscured = self.options.password.get() && !self.revealed.get();
        wrap_text(text, width, |run| {
            let masked;
            let visible = if obscured {
                masked = "•".repeat(run.graphemes(true).count());
                masked.as_str()
            } else {
                run
            };
            TextMetrics::measure_with(
                self.metrics.as_deref(),
                visible,
                self.font_size(),
                f32::INFINITY,
            )
            .width()
        })
    }

    /** 取得考虑水平滚动后的行内容。 */
    fn visible_line(&self, text: &str, cursor: usize, width: f32, obscured: bool) -> Range<usize> {
        let mut start = 0;
        if self.focused {
            /* 仅在光标离开视口时移动左边界，点击已显示的字符时保留当前位置。 */
            start = grapheme_floor(text, self.first_byte.min(cursor));
            let mut occupied = CARET_WIDTH;
            for (index, character) in text[start..cursor].grapheme_indices(true).rev() {
                occupied += self.advance(character, obscured);
                if occupied > width {
                    start += index + character.len();
                    break;
                }
            }
        }
        /* 保留最右侧部分可见的字符，裁剪之后的内容无需发送给渲染器。 */
        let mut occupied = 0.0;
        for (index, character) in text[start..].grapheme_indices(true) {
            occupied += self.advance(character, obscured);
            if occupied > width {
                return start..start + index + character.len();
            }
        }
        /* 删除字符或窗口变宽后，尽量将左侧内容补回可见区域。 */
        for (index, character) in text[..start].grapheme_indices(true).rev() {
            occupied += self.advance(character, obscured);
            if occupied + CARET_WIDTH > width {
                break;
            }
            start = index;
        }
        start..text.len()
    }

    /** 扣除内边距和两侧操作区后确定编辑区域。 */
    fn content_bounds(bounds: Bounds, padding: Option<Insets>) -> Bounds {
        padding.unwrap_or(DEFAULT_PADDING).apply(inset(bounds, 2.0))
    }

    /** 按行和滚动位置计算编辑视口。 */
    fn view(&self, text: &str, cursor: usize, width: f32, height: f32) -> View {
        let obscured = self.options.password.get() && !self.revealed.get();
        let (lines, first, shown) = if self.mode.multiline() {
            let lines = self.wrapped_lines(text, width);
            let caret_row = line_at(&lines, cursor);
            let shown = (height / self.line_height()).floor().max(1.0) as usize;
            let first = if self.focused {
                line_at(&lines, self.first_byte)
                    .min(caret_row)
                    .max(caret_row.saturating_sub(shown - 1))
                    .min(lines.len().saturating_sub(shown))
            } else {
                0
            };
            (lines, first, shown)
        } else {
            (vec![self.visible_line(text, cursor, width, obscured)], 0, 1)
        };
        View {
            lines,
            first,
            shown,
            cursor,
            obscured,
        }
    }

    /** 根据指针位置移动光标或扩展选区。 */
    fn place(&mut self, bounds: Bounds, padding: Option<Insets>, x: f32, y: f32) {
        let content = Self::content_bounds(bounds, padding);
        let value = self.value();
        let view = self.view(
            &value,
            self.cursor_in(&value),
            content.width,
            content.height,
        );
        let row = ((y - content.y) / self.line_height()).max(0.0) as usize;
        let row = view
            .first
            .saturating_add(row)
            .min(view.first.saturating_add(view.shown - 1))
            .min(view.lines.len() - 1);
        let cursor = find_caret(
            &value,
            view.lines[row].clone(),
            x - content.x,
            |character| self.advance(character, view.obscured),
        );
        self.relocate(cursor);
    }
}

/** 将编辑区可见行、滚动偏移和光标位置统一到同一坐标系。 */
struct View {
    /** 已按可用区域划分的文本行。 */
    lines: Vec<Range<usize>>,
    /** 可见区域的首行索引。 */
    first: usize,
    /** 当前视口可容纳的文本行数。 */
    shown: usize,
    /** 当前编辑或导航位置。 */
    cursor: usize,
    /** 当前文本是否以密码符号代替。 */
    obscured: bool,
}

/** 按文本位置定位对应的显示行。 */
fn line_at(lines: &[Range<usize>], cursor: usize) -> usize {
    /* 在软折行边界优先显示下一行开头，硬换行仍保留前一行末尾。 */
    lines
        .partition_point(|line| line.start <= cursor)
        .saturating_sub(1)
}

/** 根据指针位置查找最近的插入点。 */
fn find_caret(text: &str, line: Range<usize>, target: f32, advance: impl Fn(&str) -> f32) -> usize {
    let mut x = 0.0;
    for (index, character) in text[line.clone()].grapheme_indices(true) {
        let step = advance(character);
        if target < x + step * 0.5 {
            return line.start + index;
        }
        x += step;
    }
    line.end
}

/** 绘制编辑器的表面、选区、文本和光标。 */
struct EditorPaint(/** 用于绘制文字、光标和选区的共享编辑状态。 */ Rc<RefCell<Editor>>);

impl ElementExt for EditorPaint {
    /** 在未限定行宽时测量编辑框的自然高度。 */
    fn height(&self) -> f32 {
        self.0.borrow().natural_height(None)
    }

    /** 根据给定宽度测量排版后的逻辑高度。 */
    fn height_for_width(&self, width: f32) -> f32 {
        self.0.borrow().natural_height(Some(width))
    }

    /** 绘制编辑框内容、选区和插入光标。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        let mut editor = self.0.borrow_mut();
        let disabled = editor.options.disabled.get();
        let focused = editor.focused && !disabled;
        let (face, border, shadow, foreground) = if disabled {
            (DISABLED_FACE, DISABLED_EDGE, DISABLED_SHADOW, DISABLED_TEXT)
        } else {
            (0xff313233, INK, 0xff242425, TEXT)
        };
        let variant = editor.options.decor.variant;
        if variant != MinecraftTextFieldVariant::Plain {
            paint_framed(out, bounds, Bevel::flat(face), border, (0.0, border));
        }
        let inside = inset(bounds, 2.0);
        if variant == MinecraftTextFieldVariant::Inset {
            rect(
                out,
                inside.x,
                inside.y,
                inside.width,
                inside.height.min(4.0),
                shadow,
            );
        }
        let content = Editor::content_bounds(bounds, padding);
        editor.view_width = content.width;
        editor.caret_bounds = None;
        if content.width < CARET_WIDTH || content.height < editor.font_size() {
            return;
        }
        let visible = editor.editing.presentation(editor.value());
        let value = &visible.text;
        let view = editor.view(value, visible.caret, content.width, content.height);
        let selection = visible.selection();
        editor.first_byte = view.lines[view.first].start;
        let caret_row = line_at(&view.lines, view.cursor);
        let line_height = if editor.mode.multiline() {
            editor.line_height()
        } else {
            content.height
        };
        out.push(Command::PushClip(content));
        for (row, range) in view
            .lines
            .iter()
            .enumerate()
            .skip(view.first)
            .take(view.shown)
        {
            let row_bounds = Bounds {
                y: content.y + (row - view.first) as f32 * line_height,
                height: line_height,
                ..content
            };
            if focused {
                for (segment, composing) in std::iter::once((&selection, false))
                    .chain(visible.composing.iter().map(|range| (range, true)))
                {
                    let start = segment.start.max(range.start);
                    let end = segment.end.min(range.end);
                    if start < end {
                        let left = editor.run_width(&value[range.start..start], view.obscured);
                        let width = editor.run_width(&value[start..end], view.obscured);
                        if composing {
                            rect(
                                out,
                                row_bounds.x + left,
                                row_bounds.y + line_height - 2.,
                                width,
                                1.,
                                CARET_COLOR,
                            );
                        } else {
                            rect(
                                out,
                                row_bounds.x + left,
                                row_bounds.y,
                                width,
                                line_height,
                                0xff365f42,
                            );
                        }
                    }
                }
            }
            if value.is_empty() {
                let color = if disabled { DISABLED_TEXT } else { 0xffb1b2b5 };
                label(
                    out,
                    &editor.options.placeholder.get(),
                    row_bounds,
                    editor.font_size(),
                    color,
                    false,
                );
            } else if !range.is_empty() {
                let text = &value[range.clone()];
                let text = if view.obscured {
                    "•".repeat(text.graphemes(true).count())
                } else {
                    text.to_owned()
                };
                out.push(Command::StyledText {
                    x: row_bounds.x,
                    y: row_bounds.y + (line_height + editor.font_size() * 0.65) * 0.5,
                    text,
                    size: editor.font_size(),
                    color: foreground,
                });
            }
            if focused && row == caret_row {
                let width = editor.run_width(
                    &value[range.start..view.cursor.min(range.end)],
                    view.obscured,
                );
                let caret = Bounds {
                    x: row_bounds.x + width.min((row_bounds.width - CARET_WIDTH).max(0.)),
                    y: row_bounds.y + (line_height - editor.font_size()) * 0.5,
                    width: CARET_WIDTH,
                    height: editor.font_size(),
                };
                editor.caret_bounds = Some(caret);
                if editor.caret_visible {
                    rect(
                        out,
                        caret.x,
                        caret.y,
                        caret.width,
                        caret.height,
                        CARET_COLOR,
                    );
                }
            }
        }
        out.push(Command::PopClip);
    }
}

/** 把宿主文本操作和按键转交给当前编辑器。 */
struct EditorInput(/** 输入事件更新的共享编辑缓冲与选区。 */ Rc<RefCell<Editor>>);

impl EditorInput {
    /** 剪切选区与键盘删除共用同一条撤销记录，回调前释放编辑器借用。 */
    fn delete_range(&self, old: String, range: std::ops::Range<usize>) -> bool {
        if range.is_empty() {
            return false;
        }
        let caret = range.start;
        let mut next = old.clone();
        next.replace_range(range, "");
        self.0.borrow_mut().record(&old, &next, caret);
        self.commit(old, next)
    }

    /** 按编辑器当前状态提交文本。 */
    fn commit(&self, old_value: String, new_value: String) -> bool {
        self.commit_from(old_value, new_value, InputSource::Keyboard)
    }
    /** 按输入来源提交一次有效编辑。 */
    fn commit_from(&self, old_value: String, new_value: String, source: InputSource) -> bool {
        if old_value == new_value {
            return false;
        }
        let (target, callback) = {
            let state = self.0.borrow();
            let target = state
                .options
                .controlled
                .is_none()
                .then(|| state.value_signal());
            (target, state.options.on_change.clone())
        };
        let event = callback.as_ref().map(|_| ValueChange {
            old_value,
            new_value: new_value.clone(),
            source,
        });
        if let Some(target) = target {
            target.set(new_value);
        }
        if let (Some(callback), Some(event)) = (callback, event) {
            callback.borrow_mut()(event);
        }
        true
    }
}

impl TextInput for EditorInput {
    /** 返回当前是否禁止交互。 */
    fn disabled(&self) -> bool {
        self.0.borrow().options.disabled.get()
    }

    /** 判断当前焦点是否可以接收文本输入。 */
    fn accepts_text(&self) -> bool {
        self.0.borrow().editable()
    }

    /** 判断编辑器是否允许换行。 */
    fn multiline(&self) -> bool {
        self.0.borrow().mode.multiline()
    }

    /** 获取供宿主同步的编辑状态。 */
    fn state(&self) -> Option<TextInputState> {
        let editor = self.0.borrow();
        let visible = editor.editing.presentation(editor.value());
        let mut state = visible.platform_state(editor.options.password.get(), editor.caret_bounds);
        state.session = editor.source_revision;
        state.keyboard = editor
            .options
            .keyboard
            .unwrap_or(match editor.options.filter {
                MinecraftTextFilter::Number => KeyboardType::Number {
                    signed: false,
                    decimal: false,
                },
                _ => KeyboardType::Text,
            });
        Some(state)
    }

    /** 执行来自宿主的编辑命令。 */
    fn edit(&mut self, command: EditCommand<'_>) -> bool {
        let mut editor = self.0.borrow_mut();
        if !editor.editable() {
            return false;
        }
        let old = editor.value();
        let private = editor.options.password.get();
        editor.reset_caret();
        match command {
            EditCommand::Submit => {
                drop(editor);
                self.edit(EditCommand::FinishPreedit);
                self.key(Key::Enter)
            }
            EditCommand::Preedit { text, cursor } => editor.editing.set_preedit(old, text, cursor),
            EditCommand::CancelPreedit => editor.editing.cancel_preedit(),
            EditCommand::FinishPreedit => {
                let Some(text) = editor.editing.take_preedit(&old) else {
                    return false;
                };
                drop(editor);
                self.text(&text);
                true
            }
            EditCommand::Select { anchor, caret } => {
                editor.editing.select_platform(&old, anchor, caret, private);
                true
            }
            EditCommand::DeleteSelection => {
                let selected = editor.editing.selection(&old);
                drop(editor);
                self.delete_range(old, selected)
            }
            EditCommand::SelectAll => {
                editor.editing.select(0, old.len());
                true
            }
            EditCommand::Extend(key) => {
                if !matches!(
                    key,
                    Key::Left | Key::Right | Key::Home | Key::End | Key::Up | Key::Down
                ) {
                    return false;
                }
                let anchor = editor.editing.anchor(&old);
                let caret = editor.cursor_in(&old);
                editor.editing.relocate(caret);
                drop(editor);
                self.key(key);
                let mut editor = self.0.borrow_mut();
                let caret = editor.cursor_in(&old);
                editor.editing.select(anchor, caret);
                true
            }
            EditCommand::DeleteSurrounding {
                before,
                after,
                unit,
            } => {
                if before == 0 && after == 0 {
                    return false;
                }
                if editor.editing.delete_preedit(&old, before, after, unit) {
                    return true;
                }
                let selected = editor.editing.selection(&old);
                let range = surrounding_range(&old, selected.clone(), before, after, unit);
                if range == selected {
                    return false;
                }
                let mut new = old.clone();
                new.replace_range(selected.end..range.end, "");
                new.replace_range(range.start..selected.start, "");
                let caret = range.start + selected.len();
                editor.record(&old, &new, caret);
                if !selected.is_empty() {
                    editor.editing.select(range.start, caret)
                }
                drop(editor);
                self.commit(old, new)
            }
            EditCommand::Undo | EditCommand::Redo => {
                if private {
                    return false;
                }
                let Some(next) = editor
                    .editing
                    .restore(&old, matches!(command, EditCommand::Redo))
                else {
                    return false;
                };
                drop(editor);
                self.commit(old, next)
            }
        }
    }

    /** 将输入文字提交到当前位置。 */
    fn text(&mut self, text: &str) -> bool {
        let (old, new, invalid, had_preedit) = {
            let mut editor = self.0.borrow_mut();
            if !editor.editable() {
                return false;
            }
            let old = editor.value();
            let had_preedit = editor.editing.cancel_preedit();
            let selected = editor.editing.selection(&old);
            let limit = editor
                .mode
                .max_length()
                .or((editor.options.limit > 0).then_some(editor.options.limit));
            let mut remaining = limit.map_or(usize::MAX, |limit| {
                limit.saturating_sub(
                    old.graphemes(true).count() - old[selected.clone()].graphemes(true).count(),
                )
            });
            let mut invalid = false;
            let mut accepted = String::new();
            for cluster in text.graphemes(true) {
                let cluster = if matches!(cluster, "\r" | "\r\n") && editor.mode.multiline() {
                    "\n"
                } else {
                    cluster
                };
                if cluster.chars().any(char::is_control)
                    && !(cluster == "\n" && editor.mode.multiline())
                {
                    continue;
                }
                if remaining == 0
                    || !cluster
                        .chars()
                        .all(|character| editor.options.filter.allows(character))
                {
                    invalid = true;
                    continue;
                }
                accepted.push_str(cluster);
                remaining -= 1;
            }
            let mut new = old.clone();
            if !accepted.is_empty() {
                let caret = selected.start + accepted.len();
                new.replace_range(selected, &accepted);
                editor.record(&old, &new, caret);
            }
            let invalid = invalid
                .then(|| editor.options.on_invalid_input.clone())
                .flatten();
            (old, new, invalid, had_preedit)
        };
        let changed = self.commit(old, new);
        if let Some(invalid) = invalid {
            invalid.borrow_mut()();
        }
        changed || had_preedit
    }

    /** 处理键盘输入，返回事件是否被消费。 */
    fn key(&mut self, key: Key) -> bool {
        let callback = self.0.borrow().options.on_key.clone();
        if callback.is_some_and(|callback| callback.borrow_mut()(key)) {
            return true;
        }
        match key {
            Key::Space => return true,
            Key::Enter | Key::ControlEnter => {
                return if key == Key::Enter && self.multiline() && self.accepts_text() {
                    /* 宿主以文字事件提交空格，以按键或 IME 文本提交换行。 */
                    self.text("\n")
                } else {
                    let callback = self.0.borrow().options.on_submit.clone();
                    if let Some(callback) = callback {
                        let value = self.0.borrow().value();
                        callback.borrow_mut()(value);
                    }
                    true
                };
            }
            _ => {}
        }
        let mut editor = self.0.borrow_mut();
        let value = editor.value();
        let cursor = editor.cursor_in(&value);
        if matches!(key, Key::Backspace | Key::Delete)
            && editor.editing.delete_preedit(
                &value,
                usize::from(key == Key::Backspace),
                usize::from(key == Key::Delete),
                TextUnit::Graphemes,
            )
        {
            return true;
        }
        let selected = editor.editing.selection(&value);
        let previous = || {
            value[..cursor]
                .grapheme_indices(true)
                .next_back()
                .map_or(cursor, |(index, _)| index)
        };
        let following = || {
            value[cursor..]
                .graphemes(true)
                .next()
                .map_or(cursor, |cluster| cursor + cluster.len())
        };
        let next = match key {
            Key::Left if !selected.is_empty() => selected.start,
            Key::Right if !selected.is_empty() => selected.end,
            Key::Left => previous(),
            Key::Right => following(),
            Key::Home | Key::End | Key::Up | Key::Down if editor.mode.multiline() => {
                let lines = editor.wrapped_lines(&value, editor.view_width.max(CARET_WIDTH));
                let current = line_at(&lines, cursor);
                if matches!(key, Key::Up | Key::Down) {
                    let target = if key == Key::Up {
                        current.saturating_sub(1)
                    } else {
                        (current + 1).min(lines.len() - 1)
                    };
                    let caret = editor.preferred_x.unwrap_or_else(|| {
                        value[lines[current].start..cursor.min(lines[current].end)]
                            .graphemes(true)
                            .map(|letter| editor.advance(letter, false))
                            .sum()
                    });
                    let next = if current == target {
                        cursor
                    } else {
                        find_caret(&value, lines[target].clone(), caret, |character| {
                            editor.advance(character, false)
                        })
                    };
                    if next != cursor {
                        editor.relocate(next);
                        editor.preferred_x = Some(caret);
                    }
                    return next != cursor;
                }
                if key == Key::Home {
                    lines[current].start
                } else {
                    lines[current].end
                }
            }
            Key::Home => 0,
            Key::End => value.len(),
            Key::Backspace | Key::Delete if editor.editable() => {
                let range = if !selected.is_empty() {
                    selected
                } else if key == Key::Backspace {
                    previous()..cursor
                } else {
                    cursor..following()
                };
                drop(editor);
                return self.delete_range(value, range);
            }
            _ => return false,
        };
        if cursor != next || !selected.is_empty() {
            editor.relocate(next);
            true
        } else {
            false
        }
    }

    /** 在焦点变化时同步编辑器状态。 */
    fn focus_changed(&mut self, focused: bool) {
        let (focus, blur) = {
            let mut editor = self.0.borrow_mut();
            if editor.focused == focused {
                return;
            }
            editor.focused = focused;
            if !focused {
                editor.editing.cancel_preedit();
                editor.caret_bounds = None;
                editor.revealed.set(false);
            }
            editor.reset_caret();
            (
                editor.options.on_focus.clone(),
                editor.options.on_blur.clone(),
            )
        };
        if let Some(focus) = focus {
            focus.borrow_mut()(focused);
        }
        if !focused && let Some(blur) = blur {
            blur.borrow_mut()();
        }
    }

    /** 将指针位置映射为合法的文本插入点。 */
    fn place_cursor(&mut self, bounds: Bounds, padding: Option<Insets>, x: f32, y: f32) {
        self.0.borrow_mut().place(bounds, padding, x, y);
    }

    /** 根据宿主时钟推进光标闪烁。 */
    fn advance_caret(&mut self, now: u64) -> Option<u64> {
        let mut editor = self.0.borrow_mut();
        let start = *editor.caret_started.get_or_insert(now);
        let elapsed = now.saturating_sub(start);
        editor.caret_visible = (elapsed / CARET_INTERVAL_MS).is_multiple_of(2);
        /* 等到下一次光标变化才请求重绘，不按显示刷新率绘制空闲编辑器。 */
        Some(CARET_INTERVAL_MS - elapsed % CARET_INTERVAL_MS)
    }
}
