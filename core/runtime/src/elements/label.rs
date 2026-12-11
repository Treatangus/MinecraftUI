//! 标签的文本边界、截断和绘制命令。

use crate::{Binding, Bounds, Command, Element, ElementExt, Insets, LabelAlign, VisualState};

/// 按字体大小确定固有高度的单行标签。
pub struct Label {
    text: Binding<String>,
    size: f32,
    color: Binding<u32>,
    centered: bool,
}

impl Label {
    pub fn new(
        text: impl Into<Binding<String>>,
        size: f32,
        color: impl Into<Binding<u32>>,
    ) -> Self {
        Self {
            text: text.into(),
            size,
            color: color.into(),
            centered: false,
        }
    }

    pub fn centered(mut self) -> Self {
        self.centered = true;
        self
    }

    /// 返回字符的近似宽度与字号的比值。
    pub fn estimate(letter: char) -> f32 {
        match letter {
            ' ' | 'i' | 'I' | 'l' | '.' | ',' | ':' | '!' | '|' => 0.35,
            'M' | 'W' | 'm' | 'w' | '@' => 0.85,
            letter if letter.is_ascii() => 0.63,
            _ => 1.05,
        }
    }

    /// 在已有布局边界内绘制单行文本，空间不足时使用省略号。
    pub fn paint_text(
        out: &mut Vec<Command>,
        value: &str,
        bounds: Bounds,
        size: f32,
        color: u32,
        centered: bool,
    ) {
        let align = if centered {
            LabelAlign::Center
        } else {
            LabelAlign::Start
        };
        Self::paint_aligned(out, value, bounds, size, color, align);
    }

    pub fn paint_aligned(
        out: &mut Vec<Command>,
        value: &str,
        bounds: Bounds,
        size: f32,
        color: u32,
        align: LabelAlign,
    ) {
        if value.is_empty() || bounds.width <= 0.0 || bounds.height < size {
            return;
        }
        out.push(Command::LabelText {
            bounds,
            text: value.to_owned(),
            size,
            color,
            align,
        });
    }
}

impl From<Label> for Element {
    fn from(label: Label) -> Self {
        Self::new(label)
    }
}

impl ElementExt for Label {
    fn height(&self) -> f32 {
        self.size + 7.0
    }

    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        Self::paint_text(
            out,
            &self.text.get(),
            padding.unwrap_or_default().apply(bounds),
            self.size,
            self.color.get(),
            self.centered,
        );
    }
}
