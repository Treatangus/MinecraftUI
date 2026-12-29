/*! 解析 Minecraft 分节符格式，并用同一基线绘制多个格式片段。 */

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use minecraftui_runtime::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, FormattedTextRun,
    FormattedTextStyle, Insets, VisualState,
};

/** 选择 `§m` 和 `§n` 的解析规则。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftFormatEdition {
    /** 采用 Java 版格式代码。 */
    #[default]
    Java,
    /** 采用基岩版格式代码。 */
    Bedrock,
}

/** 绘制带 Minecraft `§` 格式代码的文字。 */
pub struct MinecraftFormattedText {
    /** 当前显示的文字。 */
    text: Binding<String>,
    /** 与当前控件关联的配置。 */
    options: FormatOptions,
}

impl MinecraftFormattedText {
    /** 创建格式化文字，默认使用 Java 解析模式。 */
    pub fn new(text: impl Into<Binding<String>>) -> Self {
        Self {
            text: text.into(),
            options: FormatOptions::default(),
        }
    }

    /** 更新固定或绑定文字。 */
    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = text.into();
        self
    }

    /** 选择 Java 或基岩版的格式代码模式。 */
    pub fn edition(mut self, edition: MinecraftFormatEdition) -> Self {
        self.options.edition = edition;
        self
    }

    /** 设置逻辑字号，仅接受有限正值。 */
    pub fn font_size(mut self, font_size: f32) -> Self {
        self.options.set_font_size(font_size);
        self
    }

    /** 设置初始颜色和执行 `§r` 后的颜色，格式为 ARGB。 */
    pub fn color(mut self, color: u32) -> Self {
        self.options.color = color;
        self
    }

    /** 停止 `§k` 的动态变化，保留静态混淆效果。 */
    pub fn reduced_motion(mut self, reduced: impl Into<Binding<bool>>) -> Self {
        self.options.reduced_motion = reduced.into();
        self
    }
}

impl Component for MinecraftFormattedText {
    /** 将格式文本的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        self.options.render_text(&self.text, context)
    }
}

/** 控制格式码的解析、绘制及动画。 */
struct FormatOptions {
    /** 解释格式代码时选择的版本。 */
    edition: MinecraftFormatEdition,
    /** 前景或表面的颜色覆盖值。 */
    color: u32,
    /** 是否停用文字的装饰性动效。 */
    reduced_motion: Binding<bool>,
    /** 文字的逻辑字号。 */
    font_size: f32,
}

impl Default for FormatOptions {
    /** 返回首次声明使用的默认配置。 */
    fn default() -> Self {
        Self {
            edition: MinecraftFormatEdition::default(),
            color: 0xffffffff,
            reduced_motion: false.into(),
            font_size: 17.0,
        }
    }
}

impl FormatOptions {
    /** 只接收有效的逻辑字号。 */
    fn set_font_size(&mut self, font_size: f32) {
        if font_size.is_finite() && font_size > 0.0 {
            self.font_size = font_size;
        }
    }

    /** 将格式代码解析为带样式的可见文本。 */
    fn render_text(&self, text: &Binding<String>, context: &mut ComponentContext<'_>) -> Element {
        let lines = parse_lines(&text.get(), self.edition, self.color);
        let animated = lines
            .iter()
            .flat_map(|line| line.iter())
            .any(|run| run.style.obfuscated)
            && !self.reduced_motion.get();
        let phase = animated.then(|| context.state(|| Rc::new(Cell::new(0))).clone());
        let element = Element::new(FormattedLines {
            lines,
            size: context.font_size(self.font_size),
            phase: phase.clone(),
        });
        if let Some(phase) = phase {
            element.with_animation(move |time| {
                phase.set(((time % 850) * 4 / 850) as u8);
                true
            })
        } else {
            element
        }
    }
}

/** 同一行中共享的格式化文字片段。 */
type TextLine = Arc<[FormattedTextRun]>;

/** 按行保存已解析的格式化文本段。 */
struct FormattedLines {
    /** 已按可用区域划分的文本行。 */
    lines: Vec<TextLine>,
    /** 文本测量与绘制共用的逻辑字号。 */
    size: f32,
    /** 用于确定当前帧外观的动画相位。 */
    phase: Option<Rc<Cell<u8>>>,
}

impl ElementExt for FormattedLines {
    /** 按格式化文本的行数、字号和行距计算总高度。 */
    fn height(&self) -> f32 {
        self.lines.len() as f32 * self.size * 1.35
    }

    /** 在裁剪区域内按各片段的独立样式绘制文字。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        let content = padding.unwrap_or_default().apply(bounds);
        if content.width <= 0.0 || content.height <= 0.0 || self.lines.is_empty() {
            return;
        }
        let limit = content.y + content.height;
        let line_height = self.size * 1.35;
        let phase = self.phase.as_ref().map(|phase| phase.get());
        out.push(Command::PushClip(content));
        for (index, runs) in self.lines.iter().enumerate() {
            let y = content.y + index as f32 * line_height;
            if y >= limit {
                break;
            }
            if !runs.is_empty() {
                out.push(Command::FormattedText {
                    x: content.x,
                    baseline: y + (line_height + self.size * 0.65) * 0.5,
                    width: content.width,
                    size: self.size,
                    runs: runs.clone(),
                    obfuscation_phase: phase,
                });
            }
        }
        out.push(Command::PopClip);
    }
}

/** 把带格式代码的文本按行解析为样式片段。 */
fn parse_lines(source: &str, edition: MinecraftFormatEdition, color: u32) -> Vec<TextLine> {
    let initial = FormattedTextStyle {
        color,
        bold: false,
        italic: false,
        underline: false,
        strikethrough: false,
        obfuscated: false,
    };
    let mut style = initial;
    let mut lines = Vec::new();
    let mut runs = Vec::new();
    let mut characters = source.char_indices().peekable();
    let mut start = 0;
    while let Some((index, character)) = characters.next() {
        match character {
            '§' if characters.peek().is_some() => {
                push_run(&mut runs, &source[start..index], style);
                let (index, code) = characters.next().expect("已确认存在格式代码");
                apply_code(&mut style, initial, code.to_ascii_lowercase(), edition);
                start = index + code.len_utf8();
            }
            '\r' | '\n' => {
                push_run(&mut runs, &source[start..index], style);
                lines.push(Arc::from(std::mem::take(&mut runs)));
                start = index + 1;
                /* Windows 换行符在显示时只占一行。 */
                if character == '\r' && characters.next_if(|&(_, next)| next == '\n').is_some() {
                    start += 1;
                }
            }
            _ => {}
        }
    }
    push_run(&mut runs, &source[start..], style);
    if !runs.is_empty() || !lines.is_empty() {
        lines.push(Arc::from(runs));
    }
    lines
}

/** 将非空文字和当前样式追加到片段列表。 */
fn push_run(runs: &mut Vec<FormattedTextRun>, text: &str, style: FormattedTextStyle) {
    if !text.is_empty() {
        runs.push(FormattedTextRun {
            text: text.into(),
            style,
        });
    }
}

/** 根据格式代码更新后续文字样式。 */
fn apply_code(
    style: &mut FormattedTextStyle,
    initial: FormattedTextStyle,
    code: char,
    edition: MinecraftFormatEdition,
) {
    match code {
        'r' => *style = initial,
        'k' => style.obfuscated = true,
        'l' => style.bold = true,
        'o' => style.italic = true,
        'm' if edition == MinecraftFormatEdition::Java => style.strikethrough = true,
        'n' if edition == MinecraftFormatEdition::Java => style.underline = true,
        _ => {
            /* 颜色代码保留已启用的字形效果，直到收到重置代码。 */
            if let Some(color) = format_color(code) {
                style.color = 0xff000000 | color;
            }
        }
    }
}

/** 把颜色代码映射为对应的 RGB 色值。 */
fn format_color(code: char) -> Option<u32> {
    Some(match code {
        '0' => 0x000000,
        '1' => 0x0000aa,
        '2' => 0x00aa00,
        '3' => 0x00aaaa,
        '4' => 0xaa0000,
        '5' => 0xaa00aa,
        '6' => 0xffaa00,
        '7' => 0xaaaaaa,
        '8' => 0x555555,
        '9' => 0x5555ff,
        'a' => 0x55ff55,
        'b' => 0x55ffff,
        'c' => 0xff5555,
        'd' => 0xff55ff,
        'e' => 0xffff55,
        'f' => 0xffffff,
        'g' => 0xddd605,
        'h' => 0xe3d4d1,
        'i' => 0xcecaca,
        'j' => 0x443a3b,
        'm' => 0x971607,
        'n' => 0xb4684d,
        'p' => 0xdeb12d,
        'q' => 0x47a036,
        's' => 0x2cbaa8,
        't' => 0x21497b,
        'u' => 0x9a5cc6,
        'v' => 0xeb7114,
        'w' => 0x8cb3ff,
        _ => return None,
    })
}
