/*! 标签的文本边界、截断和绘制命令。 */

use std::{cell::RefCell, rc::Rc};

use crate::UnicodeSegmentation;
use crate::{
    Binding, Bounds, Command, Element, ElementExt, Insets, LabelAlign, TextMetrics, VisualState,
};

/** 根据字号、可用宽度和换行策略确定自然高度的标签。 */
pub struct Label {
    /** 标签要排版的动态文字。 */
    text: Binding<String>,
    /** 用于测量和绘制的逻辑字号。 */
    size: f32,
    /** 随绑定变化的 ARGB 字色。 */
    color: Binding<u32>,
    /** 文字在内容区域内的对齐方式。 */
    align: LabelAlign,
    /** 请求的字体粗细。 */
    weight: crate::FontWeight,
    /** 换行时允许显示的最多行数。 */
    max_lines: usize,
    /** 内容超出可见宽度时的截断规则。 */
    overflow: crate::TextOverflow,
    /** 由宿主提供的文字测量服务。 */
    metrics: Option<Rc<TextMetrics>>,
    /** 启用换行后缓存最近一次测量的行内容。 */
    lines: Option<Box<RefCell<Vec<String>>>>,
}

impl Label {
    /** 按文字、字号和颜色创建起点对齐的标签。 */
    pub fn new(
        text: impl Into<Binding<String>>,
        size: f32,
        color: impl Into<Binding<u32>>,
    ) -> Self {
        Self {
            text: text.into(),
            size,
            color: color.into(),
            align: LabelAlign::Start,
            weight: crate::FontWeight::Normal,
            max_lines: usize::MAX,
            overflow: crate::TextOverflow::Ellipsis,
            metrics: None,
            lines: None,
        }
    }

    /** 使文字在标签的内容区域内居中。 */
    pub fn centered(mut self) -> Self {
        self.align = LabelAlign::Center;
        self
    }

    /** 设置文字在标签中的对齐方式。 */
    pub fn text_align(mut self, align: LabelAlign) -> Self {
        self.align = align;
        self
    }

    /** 设置字体粗细。 */
    pub fn font_weight(mut self, weight: crate::FontWeight) -> Self {
        self.weight = weight;
        self
    }

    /** 限制可以显示的行数。 */
    pub fn max_lines(mut self, count: usize) -> Self {
        self.max_lines = count.max(1);
        self
    }

    /** 设置宽度不足时的处理方式。 */
    pub fn overflow(mut self, overflow: crate::TextOverflow) -> Self {
        self.overflow = overflow;
        self
    }

    /** 为排版注入宿主使用的字形度量。 */
    pub fn with_metrics(mut self, metrics: Option<Rc<TextMetrics>>) -> Self {
        self.metrics = metrics;
        self
    }

    /** 换行与单行省略共享文字度量。只为开启换行的节点保存断行结果。 */
    pub fn wrap(mut self, enabled: bool) -> Self {
        self.lines = enabled.then(Box::default);
        self
    }

    /** 测量本行实际占用的宽度。 */
    fn line_width(&self, text: &str) -> f32 {
        TextMetrics::measure_with(self.metrics.as_deref(), text, self.size, f32::INFINITY).width()
    }

    /** 返回字符的近似宽度与字号的比值。 */
    pub fn estimate(letter: char) -> f32 {
        match letter {
            ' ' | 'i' | 'I' | 'l' | '.' | ',' | ':' | '!' | '|' => 0.35,
            'M' | 'W' | 'm' | 'w' | '@' => 0.85,
            letter if letter.is_ascii() => 0.63,
            _ => 1.05,
        }
    }

    /** 在已有布局边界内绘制单行文本，空间不足时使用省略号。 */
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

    /** 按指定对齐方式定位并绘制单行文字。 */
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
            weight: crate::FontWeight::Normal,
        });
    }

    /** 根据当前字号和溢出策略绘制一行。 */
    fn paint_line(&self, text: &str, mut bounds: Bounds, color: u32, out: &mut Vec<Command>) {
        if text.is_empty() || bounds.width <= 0.0 || bounds.height < self.size {
            return;
        }
        let clipped =
            self.overflow == crate::TextOverflow::Clip && self.line_width(text) > bounds.width;
        let text = if clipped {
            out.push(Command::PushClip(bounds));
            let full = self.line_width(text).ceil();
            bounds.x -= match self.align {
                LabelAlign::Center => (full - bounds.width) * 0.5,
                LabelAlign::End => full - bounds.width,
                _ => 0.0,
            };
            bounds.width = full;
            text.to_owned()
        } else if self.overflow == crate::TextOverflow::MiddleEllipsis
            && self.line_width(text) > bounds.width
        {
            /* 按 Unicode 字符保留两端，奇数个可见字符时优先保留扩展名。 */
            let boundaries: Vec<_> = text
                .grapheme_indices(true)
                .map(|(i, _)| i)
                .chain([text.len()])
                .collect();
            let candidate = |n: usize| {
                format!(
                    "{}…{}",
                    &text[..boundaries[n / 2]],
                    &text[boundaries[boundaries.len() - 1 - n.div_ceil(2)]..]
                )
            };
            let mut lo = 0;
            let mut hi = boundaries.len() - 1;
            while hi > lo + 1 {
                let mid = (lo + hi) / 2;
                if self.line_width(&candidate(mid)) <= bounds.width {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            candidate(lo)
        } else {
            text.to_owned()
        };
        out.push(Command::LabelText {
            bounds,
            text,
            size: self.size,
            color,
            align: self.align,
            weight: self.weight,
        });
        if clipped {
            out.push(Command::PopClip);
        }
    }
}

impl From<Label> for Element {
    /** 保留图元的测量和绘制行为，将它包装为可组合元素。 */
    fn from(label: Label) -> Self {
        Self::new(label)
    }
}

impl ElementExt for Label {
    /** 在指定宽度内安排换行并缓存实际行数。 */
    fn height_for_width(&self, width: f32) -> f32 {
        let Some(lines) = &self.lines else {
            return self.height();
        };
        let mut lines = lines.borrow_mut();
        lines.clear();
        let text = self.text.get();
        let ranges = crate::wrap_text(&text, width, |line| self.line_width(line));
        for range in ranges.into_iter().take(self.max_lines.saturating_add(1)) {
            lines.push(text[range].trim_end().to_owned());
        }
        if lines.len() > self.max_lines {
            lines.truncate(self.max_lines);
            if self.overflow != crate::TextOverflow::Clip
                && let Some(last) = lines.last_mut()
            {
                last.push('…');
            }
        }
        self.height() * lines.len() as f32
    }

    /** 测量标签不受宽度约束时的首选宽度。 */
    fn intrinsic_width(&self) -> Option<f32> {
        Some(self.line_width(&self.text.get()).ceil())
    }

    /** 按字号计算单行自然高度。 */
    fn height(&self) -> f32 {
        self.size + 7.0
    }

    /** 在扣除留白后的区域内绘制测量得到的各行。 */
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
                self.paint_line(
                    line,
                    Bounds {
                        y,
                        height,
                        ..bounds
                    },
                    color,
                    out,
                );
                y += height;
            }
            return;
        }
        self.paint_line(&self.text.get(), bounds, self.color.get(), out);
    }
}
