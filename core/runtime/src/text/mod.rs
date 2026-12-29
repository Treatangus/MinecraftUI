/*! 供布局与渲染后端共享的单行文字度量。 */

/** 文本编辑缓冲区、输入法命令、剪贴板和字素边界处理。 */
mod editing;
/** 平台无关的富文本描述、排版结果及字素级光标几何。所有偏移使用原文 UTF-8 字节位置。 */
mod paragraph;
pub use editing::{
    Clipboard, ClipboardAction, EditBuffer, EditCommand, EditingText, KeyboardType, TextInputState,
    TextUnit, grapheme_floor, surrounding_range, utf16_to_byte, wrap_text,
};
pub use paragraph::{ClusterBox, FontFamily, LineBox, ParagraphMetrics, TextBlock, TextSpan};

use crate::{Bounds, Label};

/** 单行标签在给定边界中的定位方式。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelAlign {
    /** 从行起点排布并在垂直方向居中。 */
    Start,
    /** 在横向和纵向都居中。 */
    Center,
    /** 在起点侧贴上边缘排布。 */
    TopStart,
    /** 向行末对齐并在垂直方向居中。 */
    End,
}

/** 文本使用的字形粗细。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FontWeight {
    /** 常规字重。 */
    #[default]
    Normal,
    /** 粗体字重。 */
    Bold,
}

/** 文字超过可用空间时的处理方式。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextOverflow {
    /** 保留开头并在末尾添加省略号。 */
    #[default]
    Ellipsis,
    /** 保留两端并在中间插入省略号。 */
    MiddleEllipsis,
    /** 直接裁剪超出边界的内容。 */
    Clip,
}

/** 单行文字的前进距离和实际字形边界。 */
#[derive(Clone, Copy, Debug, Default)]
pub struct TextMeasurement {
    /** 放置下一个字形前应沿基线移动的距离。 */
    pub advance: f32,
    /** 字形相对文字原点与基线的实际外接矩形。 */
    pub ink: Bounds,
}

impl TextMeasurement {
    /** 将伸到文字原点左侧的字形部分计入起点。 */
    pub fn left(self) -> f32 {
        self.ink.x.min(0.0)
    }

    /** 同时容纳前进距离和字形外伸的实际宽度。 */
    pub fn width(self) -> f32 {
        self.advance.max(self.ink.x + self.ink.width) - self.left()
    }
}

/** 宿主提供的单行文字测量回调。 */
type Measure = dyn Fn(&str, f32, f32) -> TextMeasurement;
/** 按段落样式和可用宽度返回字形布局的回调。 */
type MeasureBlock = dyn Fn(&crate::TextBlock, f32) -> crate::ParagraphMetrics;

/** 后端提供的度量函数。`max_width` 为逻辑像素，允许使用正无穷获取固有宽度。 */
#[derive(Default)]
pub struct TextMetrics(
    /** 可选的单行文字测量服务。 */ Option<Box<Measure>>,
    /** 可选的完整段落排版服务。 */ Option<Box<MeasureBlock>>,
);

impl TextMetrics {
    /** 使用宿主的单行测量服务，段落按默认规则估算。 */
    pub fn new(measure: impl Fn(&str, f32, f32) -> TextMeasurement + 'static) -> Self {
        Self(Some(Box::new(measure)), None)
    }

    /** 注册与绘制路径配套的段落服务。 */
    pub fn with_paragraphs(
        mut self,
        measure: impl Fn(&crate::TextBlock, f32) -> crate::ParagraphMetrics + 'static,
    ) -> Self {
        self.1 = Some(Box::new(measure));
        self
    }

    /** 返回布局表。没有后端时仍提供按字素对齐的近似结果。 */
    pub fn paragraph(&self, block: &crate::TextBlock, width: f32) -> crate::ParagraphMetrics {
        self.1
            .as_ref()
            .map_or_else(|| block.approximate(width), |measure| measure(block, width))
    }

    /** 在给定字号和最大宽度内测量单行文字。 */
    pub fn measure(&self, text: &str, size: f32, max_width: f32) -> TextMeasurement {
        Self::measure_with(Some(self), text, size, max_width)
    }

    /** 未注册后端时保留单行文字的估算能力。 */
    pub fn measure_with(
        metrics: Option<&Self>,
        text: &str,
        size: f32,
        max_width: f32,
    ) -> TextMeasurement {
        if text.is_empty()
            || !size.is_finite()
            || size <= 0.0
            || max_width.is_nan()
            || max_width <= 0.0
        {
            return TextMeasurement::default();
        }
        if let Some(measure) = metrics.and_then(|metrics| metrics.0.as_deref()) {
            return measure(text, size, max_width);
        }
        let advance = (text.chars().map(Label::estimate).sum::<f32>() * size).min(max_width);
        TextMeasurement {
            advance,
            ink: Bounds {
                y: -size * 0.75,
                width: advance,
                height: size,
                ..Bounds::default()
            },
        }
    }
}
