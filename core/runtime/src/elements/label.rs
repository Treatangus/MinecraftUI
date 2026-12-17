//! 标签的文本边界、截断和绘制命令。

use std::{cell::RefCell, rc::Rc};

use crate::{
    Binding, Bounds, Command, Element, ElementExt, Insets, LabelAlign, TextMetrics, VisualState,
};

/// 根据字号、可用宽度和换行策略确定自然高度的标签。
pub struct Label {
    text: Binding<String>,
    size: f32,
    color: Binding<u32>,
    centered: bool,
    metrics: Option<Rc<TextMetrics>>,
    lines: Option<Box<RefCell<Vec<String>>>>,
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
            metrics: None,
            lines: None,
        }
    }

    pub fn centered(mut self) -> Self {
        self.centered = true;
        self
    }

    pub fn with_metrics(mut self, metrics: Option<Rc<TextMetrics>>) -> Self {
        self.metrics = metrics;
        self
    }

    /// 换行与单行省略共享文字度量。只为开启换行的节点保存断行结果。
    pub fn wrap(mut self, enabled: bool) -> Self {
        self.lines = enabled.then(Box::default);
        self
    }

    fn line_width(&self, text: &str) -> f32 {
        TextMetrics::measure_with(self.metrics.as_deref(), text, self.size, f32::INFINITY).width()
    }

    fn wrap_paragraph(&self, mut text: &str, width: f32, lines: &mut Vec<String>) {
        if text.is_empty() || width <= 0.0 {
            lines.push(String::new());
            return;
        }
        while !text.is_empty() {
            // 先倍增试探，再按字符边界二分，长文本无需逐字重复度量整行。
            let mut end = text.ceil_char_boundary(1);
            let mut limit = end;
            while limit < text.len() {
                limit = text.ceil_char_boundary(limit.saturating_mul(2).min(text.len()));
                if self.line_width(&text[..limit]) > width {
                    break;
                }
                end = limit;
            }
            while end < limit {
                let next = text.ceil_char_boundary(end + 1);
                let mid = text.floor_char_boundary(end + (limit - end) / 2).max(next);
                if mid >= limit {
                    break;
                }
                if self.line_width(&text[..mid]) <= width {
                    end = mid;
                } else {
                    limit = mid;
                }
            }
            if end < text.len()
                && !text[end..].starts_with(char::is_whitespace)
                && let Some(space) = text[..end].rfind(char::is_whitespace)
                && space > 0
            {
                end = space;
            }
            lines.push(text[..end].trim_end().to_owned());
            text = text[end..].trim_start();
        }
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
    fn height_for_width(&self, width: f32) -> f32 {
        let Some(lines) = &self.lines else {
            return self.height();
        };
        let mut lines = lines.borrow_mut();
        lines.clear();
        for paragraph in self.text.get().split('\n') {
            if self.line_width(paragraph) <= width {
                lines.push(paragraph.to_owned());
            } else {
                self.wrap_paragraph(paragraph, width, &mut lines);
            }
        }
        self.height() * lines.len() as f32
    }

    fn intrinsic_width(&self) -> Option<f32> {
        Some(self.line_width(&self.text.get()).ceil())
    }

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
        let bounds = padding.unwrap_or_default().apply(bounds);
        if let Some(lines) = &self.lines {
            let lines = lines.borrow();
            let height = self.height();
            let mut y = bounds.y + (bounds.height - height * lines.len() as f32).max(0.0) * 0.5;
            let color = self.color.get();
            for line in lines.iter() {
                if y + height > bounds.y + bounds.height + 0.01 {
                    break;
                }
                Self::paint_text(
                    out,
                    line,
                    Bounds {
                        y,
                        height,
                        ..bounds
                    },
                    self.size,
                    color,
                    self.centered,
                );
                y += height;
            }
            return;
        }
        Self::paint_text(
            out,
            &self.text.get(),
            bounds,
            self.size,
            self.color.get(),
            self.centered,
        );
    }
}
