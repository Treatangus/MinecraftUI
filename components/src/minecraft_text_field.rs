//! Ore UI 单行输入框及多行输入框共用的编辑逻辑。

use std::{cell::RefCell, ops::Range, rc::Rc};

use minecraftui_core::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, InputSource,
    Insets, Key, Signal, TextInput, TextMetrics, ValueChange, VisualState,
};

use crate::ore_ui::{
    Bevel, DISABLED_EDGE, DISABLED_FACE, DISABLED_SHADOW, DISABLED_TEXT, INK, TEXT, inset, label,
    paint_framed, rect,
};

const DEFAULT_PADDING: Insets = Insets {
    left: 10.0,
    top: 7.0,
    right: 10.0,
    bottom: 4.0,
};
const FOCUS_GREEN: u32 = 0xff6cc349;
const CARET_WIDTH: f32 = 2.0;
const CARET_INTERVAL_MS: u64 = 500;

type Callback<T> = Rc<RefCell<dyn FnMut(T)>>;
type Notify = Rc<RefCell<dyn FnMut()>>;
type KeyHandler = Rc<RefCell<dyn FnMut(Key) -> bool>>;

/// 单行输入允许的字符类型。过滤仅应用于用户提交的输入。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftTextFilter {
    #[default]
    Text,
    All,
    Number,
    Letter,
    Operator,
    Base,
    None,
}

impl MinecraftTextFilter {
    fn allows(self, character: char) -> bool {
        let operator = "`!@#$%^&*()-_=+[]{};':\"\\|,.<>/?~".contains(character);
        match self {
            Self::Text | Self::All => true,
            Self::Number => character.is_ascii_digit(),
            Self::Letter => character.is_ascii_alphabetic(),
            Self::Operator => operator,
            Self::Base => character.is_ascii_alphanumeric() || character == ' ' || operator,
            Self::None => false,
        }
    }
}

/// 响应式单行编辑器，支持宿主提交的文本、光标和字符过滤。
#[derive(Clone, Default)]
pub struct MinecraftTextField {
    options: EditorOptions,
}

impl MinecraftTextField {
    pub fn new() -> Self {
        Self::default()
    }

    /// 与应用双向同步文本。无绑定时由组件持有本地文本。
    pub fn bind_text(mut self, text: Signal<String>) -> Self {
        self.options.text = Some(text);
        self
    }

    /// 设置编辑器为空时显示的提示文案。
    pub fn placeholder(mut self, placeholder: impl Into<Binding<String>>) -> Self {
        self.options.placeholder = placeholder.into();
        self
    }

    /// 设置逻辑字号，仅接受有限正值。
    pub fn font_size(mut self, size: f32) -> Self {
        self.options.set_font_size(size);
        self
    }

    /// 禁用后停止处理输入，并释放焦点。
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.options.disabled = disabled.into();
        self
    }

    /// 只读编辑器可获得焦点及移动光标，拒绝编辑。
    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.options.readonly = readonly.into();
        self
    }

    /// 设置用户输入过滤器。
    pub fn filter(mut self, filter: MinecraftTextFilter) -> Self {
        self.options.filter = filter;
        self
    }

    /// 用遮罩字符展示内容，绑定与事件仍携带原文。
    pub fn password(mut self, password: impl Into<Binding<bool>>) -> Self {
        self.options.password = password.into();
        self
    }

    /// 用户编辑时先提交新文本，再发送改动。
    pub fn on_change(mut self, callback: impl FnMut(ValueChange<String>) + 'static) -> Self {
        self.options.set_on_change(callback);
        self
    }

    /// 用户输入被字符过滤器拒绝时触发。
    pub fn on_invalid_input(mut self, callback: impl FnMut() + 'static) -> Self {
        self.options.on_invalid_input = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /// 编辑前处理按键。返回 true 时停止常规编辑和场景导航。
    pub fn on_key(mut self, callback: impl FnMut(Key) -> bool + 'static) -> Self {
        self.options.on_key = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /// 每次焦点变化时通知调用方。
    pub fn on_focus(mut self, callback: impl FnMut(bool) + 'static) -> Self {
        self.options.on_focus = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /// 失去焦点时通知调用方。
    pub fn on_blur(mut self, callback: impl FnMut() + 'static) -> Self {
        self.options.on_blur = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

impl Component for MinecraftTextField {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        self.options.render(cx, EditorMode::Single)
    }
}

#[derive(Clone)]
pub(crate) struct EditorOptions {
    pub(crate) disabled: Binding<bool>,
    pub(crate) readonly: Binding<bool>,
    pub(crate) text: Option<Signal<String>>,
    pub(crate) placeholder: Binding<String>,
    font_size: f32,
    filter: MinecraftTextFilter,
    password: Binding<bool>,
    on_change: Option<Callback<ValueChange<String>>>,
    on_invalid_input: Option<Notify>,
    on_key: Option<KeyHandler>,
    on_focus: Option<Callback<bool>>,
    on_blur: Option<Notify>,
}

impl Default for EditorOptions {
    fn default() -> Self {
        Self {
            disabled: false.into(),
            readonly: false.into(),
            text: None,
            placeholder: "".into(),
            font_size: 17.0,
            filter: MinecraftTextFilter::default(),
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
    pub(crate) fn set_font_size(&mut self, size: f32) {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
    }

    pub(crate) fn set_on_change(&mut self, callback: impl FnMut(ValueChange<String>) + 'static) {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
    }

    pub(crate) fn render(&self, cx: &mut ComponentContext<'_>, mode: EditorMode) -> Element {
        let state = cx
            .state(|| Rc::new(RefCell::new(Editor::new(self.clone(), mode.clone()))))
            .clone();
        {
            let mut editor = state.borrow_mut();
            editor.update(self, mode);
            editor.options.font_size = cx.font_size(self.font_size);
            editor.metrics = cx.inherited::<TextMetrics>();
            editor.default_padding = cx.layout().padding.is_none();
        }
        // 只公开提示词，密码框和普通输入框都不把用户输入作为名称。
        Element::new(EditorPaint(state.clone()))
            .with_text_input(EditorInput(state))
            .with_accessibility_label(self.placeholder.clone())
    }
}

#[derive(Clone)]
pub(crate) enum EditorMode {
    Single,
    Multi {
        rows: usize,
        auto_grow: Binding<bool>,
        max_length: usize,
    },
}

impl EditorMode {
    fn multiline(&self) -> bool {
        matches!(self, Self::Multi { .. })
    }

    fn max_length(&self) -> Option<usize> {
        match self {
            Self::Multi { max_length, .. } if *max_length != 0 => Some(*max_length),
            _ => None,
        }
    }
}

struct Editor {
    options: EditorOptions,
    mode: EditorMode,
    local_text: Signal<String>,
    metrics: Option<Rc<TextMetrics>>,
    default_padding: bool,
    cursor: Option<usize>,
    first_byte: usize,
    preferred_x: Option<f32>,
    view_width: f32,
    focused: bool,
    caret_started: Option<u64>,
    caret_visible: bool,
}

impl Editor {
    fn new(options: EditorOptions, mode: EditorMode) -> Self {
        Self {
            options,
            mode,
            local_text: Signal::new(String::new()),
            metrics: None,
            default_padding: true,
            cursor: None,
            first_byte: 0,
            preferred_x: None,
            view_width: 0.0,
            focused: false,
            caret_started: None,
            caret_visible: true,
        }
    }

    fn update(&mut self, options: &EditorOptions, mode: EditorMode) {
        let same_source = match (&self.options.text, &options.text) {
            (Some(current), Some(next)) => current.same_source(next),
            (None, None) => true,
            _ => false,
        };
        if !same_source {
            // 绑定替换时从新文本末尾继续，同一实例重排则保留光标。
            if options.text.is_none() {
                self.local_text = Signal::new(self.value());
            }
            self.cursor = None;
            self.first_byte = 0;
            self.preferred_x = None;
            self.reset_caret();
        }
        self.options = options.clone();
        self.mode = mode;
    }

    fn value(&self) -> String {
        self.options.text.as_ref().unwrap_or(&self.local_text).get()
    }

    fn value_signal(&self) -> Signal<String> {
        self.options
            .text
            .as_ref()
            .unwrap_or(&self.local_text)
            .clone()
    }

    fn cursor_in(&self, text: &str) -> usize {
        let mut cursor = self.cursor.unwrap_or(text.len()).min(text.len());
        // 绑定文字由应用替换时，旧偏移可能落在 UTF-8 字符内部。
        while !text.is_char_boundary(cursor) {
            cursor -= 1;
        }
        cursor
    }

    fn relocate(&mut self, cursor: usize) {
        self.cursor = Some(cursor);
        self.preferred_x = None;
        self.reset_caret();
    }

    fn reset_caret(&mut self) {
        self.caret_started = None;
        self.caret_visible = true;
    }

    fn editable(&self) -> bool {
        !self.options.disabled.get() && !self.options.readonly.get()
    }

    fn font_size(&self) -> f32 {
        self.options.font_size
    }

    fn line_height(&self) -> f32 {
        self.font_size() * 1.35
    }

    fn natural_height(&self, width: Option<f32>) -> f32 {
        match &self.mode {
            EditorMode::Single => 40.0_f32.max(self.font_size() + 18.0),
            EditorMode::Multi {
                rows, auto_grow, ..
            } => {
                // 运行时已扣除显式内边距，默认内边距和边框由编辑器自己扣除。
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
                80.0_f32.max(count as f32 * self.line_height() + padding.top + padding.bottom + 4.0)
            }
        }
    }

    fn advance(&self, character: char, obscured: bool) -> f32 {
        // StyledText 使用固定 UI 字体族。用同一字体回退链的前进量，保留空格的宽度。
        let glyph = if obscured { '•' } else { character };
        let mut bytes = [0; 4];
        TextMetrics::measure_with(
            self.metrics.as_deref(),
            glyph.encode_utf8(&mut bytes),
            self.font_size(),
            f32::INFINITY,
        )
        .advance
    }

    fn wrapped_lines(&self, text: &str, width: f32) -> Vec<Range<usize>> {
        wrap_lines(text, width, |character| self.advance(character, false))
    }

    fn visible_line(&self, text: &str, cursor: usize, width: f32, obscured: bool) -> Range<usize> {
        let mut start = 0;
        if self.focused {
            // 仅在光标离开视口时移动左边界，点击已显示的字符时保留当前位置。
            start = text.floor_char_boundary(self.first_byte.min(cursor));
            let mut occupied = CARET_WIDTH;
            for (index, character) in text[start..cursor].char_indices().rev() {
                occupied += self.advance(character, obscured);
                if occupied > width {
                    start += index + character.len_utf8();
                    break;
                }
            }
        }
        // 保留最右侧部分可见的字符，裁剪之后的内容无需发送给渲染器。
        let mut occupied = 0.0;
        for (index, character) in text[start..].char_indices() {
            occupied += self.advance(character, obscured);
            if occupied > width {
                return start..start + index + character.len_utf8();
            }
        }
        // 删除字符或窗口变宽后，尽量将左侧内容补回可见区域。
        for (index, character) in text[..start].char_indices().rev() {
            occupied += self.advance(character, obscured);
            if occupied + CARET_WIDTH > width {
                break;
            }
            start = index;
        }
        start..text.len()
    }

    fn content_bounds(&self, bounds: Bounds, padding: Option<Insets>) -> Bounds {
        padding.unwrap_or(DEFAULT_PADDING).apply(inset(bounds, 2.0))
    }

    fn view(&self, text: &str, width: f32, height: f32) -> View {
        let cursor = self.cursor_in(text);
        let obscured = self.options.password.get();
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

    fn place(&mut self, bounds: Bounds, padding: Option<Insets>, x: f32, y: f32) {
        let content = self.content_bounds(bounds, padding);
        let value = self.value();
        let view = self.view(&value, content.width, content.height);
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

struct View {
    lines: Vec<Range<usize>>,
    first: usize,
    shown: usize,
    cursor: usize,
    obscured: bool,
}

fn line_at(lines: &[Range<usize>], cursor: usize) -> usize {
    // 在软折行边界优先显示下一行开头，硬换行仍保留前一行末尾。
    lines
        .partition_point(|line| line.start <= cursor)
        .saturating_sub(1)
}

fn wrap_lines(text: &str, width: f32, advance: impl Fn(char) -> f32) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let (mut start, mut occupied) = (0, 0.0);
    for (index, character) in text.char_indices() {
        if character == '\n' {
            let end = if text[..index].ends_with('\r') {
                index - 1
            } else {
                index
            };
            lines.push(start..end);
            start = index + 1;
            occupied = 0.0;
            continue;
        }
        let step = advance(character);
        if occupied + step + CARET_WIDTH > width && index > start {
            lines.push(start..index);
            start = index;
            occupied = 0.0;
        }
        occupied += step;
    }
    lines.push(start..text.len());
    lines
}

fn find_caret(text: &str, line: Range<usize>, target: f32, advance: impl Fn(char) -> f32) -> usize {
    let mut x = 0.0;
    for (index, character) in text[line.clone()].char_indices() {
        let step = advance(character);
        if target < x + step * 0.5 {
            return line.start + index;
        }
        x += step;
    }
    line.end
}

struct EditorPaint(Rc<RefCell<Editor>>);

impl ElementExt for EditorPaint {
    fn height(&self) -> f32 {
        self.0.borrow().natural_height(None)
    }

    fn height_for_width(&self, width: f32) -> f32 {
        self.0.borrow().natural_height(Some(width))
    }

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
        paint_framed(out, bounds, Bevel::flat(face), border, (0.0, border));
        let inside = inset(bounds, 2.0);
        rect(
            out,
            inside.x,
            inside.y,
            inside.width,
            inside.height.min(4.0),
            shadow,
        );
        let content = editor.content_bounds(bounds, padding);
        editor.view_width = content.width;
        if content.width < CARET_WIDTH || content.height < editor.font_size() {
            return;
        }
        let value = editor.value();
        let view = editor.view(&value, content.width, content.height);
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
                    "•".repeat(text.chars().count())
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
            if focused && editor.caret_visible && row == caret_row {
                let caret_width: f32 = value[range.start..view.cursor.min(range.end)]
                    .chars()
                    .map(|character| editor.advance(character, view.obscured))
                    .sum();
                rect(
                    out,
                    row_bounds.x + caret_width.min((row_bounds.width - CARET_WIDTH).max(0.0)),
                    row_bounds.y + (line_height - editor.font_size()) * 0.5,
                    CARET_WIDTH,
                    editor.font_size(),
                    FOCUS_GREEN,
                );
            }
        }
        out.push(Command::PopClip);
    }
}

struct EditorInput(Rc<RefCell<Editor>>);

impl EditorInput {
    fn commit(&self, old_value: String, new_value: String) -> bool {
        if old_value == new_value {
            return false;
        }
        let (signal, callback) = {
            let state = self.0.borrow();
            (state.value_signal(), state.options.on_change.clone())
        };
        let event = callback.as_ref().map(|_| ValueChange {
            old_value,
            new_value: new_value.clone(),
            source: InputSource::Keyboard,
        });
        signal.set(new_value);
        if let (Some(callback), Some(event)) = (callback, event) {
            callback.borrow_mut()(event);
        }
        true
    }
}

impl TextInput for EditorInput {
    fn disabled(&self) -> bool {
        self.0.borrow().options.disabled.get()
    }

    fn accepts_text(&self) -> bool {
        self.0.borrow().editable()
    }

    fn multiline(&self) -> bool {
        self.0.borrow().mode.multiline()
    }

    fn text(&mut self, text: &str) -> bool {
        let (old_value, new_value, invalid) = {
            let mut editor = self.0.borrow_mut();
            if !editor.editable() {
                return false;
            }
            let old_value = editor.value();
            let remaining = editor.mode.max_length().map_or(usize::MAX, |limit| {
                limit.saturating_sub(old_value.chars().count())
            });
            let mut invalid = false;
            let mut characters = text.chars().peekable();
            let mut accepted = String::new();
            let mut count = 0;
            while let Some(character) = characters.next() {
                let character = if character == '\r' && editor.mode.multiline() {
                    characters.next_if_eq(&'\n');
                    '\n'
                } else {
                    character
                };
                if character.is_control() && !(character == '\n' && editor.mode.multiline()) {
                    continue;
                }
                if !editor.options.filter.allows(character) || count == remaining {
                    invalid = true;
                    continue;
                }
                accepted.push(character);
                count += 1;
            }
            let mut new_value = old_value.clone();
            let cursor = editor.cursor_in(&old_value);
            new_value.insert_str(cursor, &accepted);
            if !accepted.is_empty() {
                editor.relocate(cursor + accepted.len());
            }
            let invalid = invalid
                .then(|| editor.options.on_invalid_input.clone())
                .flatten();
            (old_value, new_value, invalid)
        };
        let changed = self.commit(old_value, new_value);
        if let Some(invalid) = invalid {
            invalid.borrow_mut()();
        }
        changed
    }

    fn key(&mut self, key: Key) -> bool {
        let callback = self.0.borrow().options.on_key.clone();
        if callback.is_some_and(|callback| callback.borrow_mut()(key)) {
            return true;
        }
        match key {
            Key::Space => return true,
            Key::Enter => {
                return if self.multiline() && self.accepts_text() {
                    // 宿主以文字事件提交空格，以按键或 IME 文本提交换行。
                    self.text("\n")
                } else {
                    true
                };
            }
            _ => {}
        }
        let mut editor = self.0.borrow_mut();
        let value = editor.value();
        let cursor = editor.cursor_in(&value);
        let previous = || {
            value[..cursor]
                .char_indices()
                .next_back()
                .map_or(cursor, |(index, _)| index)
        };
        let following = || {
            value[cursor..]
                .chars()
                .next()
                .map_or(cursor, |letter| cursor + letter.len_utf8())
        };
        let next = match key {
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
                            .chars()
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
                let range = if key == Key::Backspace {
                    previous()..cursor
                } else {
                    cursor..following()
                };
                if range.is_empty() {
                    return false;
                }
                editor.relocate(range.start);
                let mut new_value = value.clone();
                new_value.replace_range(range, "");
                drop(editor);
                return self.commit(value, new_value);
            }
            _ => return false,
        };
        if cursor != next {
            editor.relocate(next);
            true
        } else {
            false
        }
    }

    fn focus_changed(&mut self, focused: bool) {
        let (focus, blur) = {
            let mut editor = self.0.borrow_mut();
            if editor.focused == focused {
                return;
            }
            editor.focused = focused;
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

    fn place_cursor(&mut self, bounds: Bounds, padding: Option<Insets>, x: f32, y: f32) {
        self.0.borrow_mut().place(bounds, padding, x, y);
    }

    fn advance_caret(&mut self, now: u64) -> Option<u64> {
        let mut editor = self.0.borrow_mut();
        let start = *editor.caret_started.get_or_insert(now);
        let elapsed = now.saturating_sub(start);
        editor.caret_visible = elapsed / CARET_INTERVAL_MS % 2 == 0;
        // 等到下一次光标变化才请求重绘，不按显示刷新率绘制空闲编辑器。
        Some(CARET_INTERVAL_MS - elapsed % CARET_INTERVAL_MS)
    }
}
