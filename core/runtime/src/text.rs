//! 供布局与渲染后端共享的单行文字度量。

use crate::{Bounds, Label};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelAlign {
    Start,
    Center,
    TopStart,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TextMeasurement {
    pub advance: f32,
    /// 字形相对文字原点与基线的实际外接矩形。
    pub ink: Bounds,
}

impl TextMeasurement {
    pub fn left(self) -> f32 {
        self.ink.x.min(0.0)
    }

    pub fn width(self) -> f32 {
        self.advance.max(self.ink.x + self.ink.width) - self.left()
    }
}

type Measure = dyn Fn(&str, f32, f32) -> TextMeasurement;

/// 后端提供的度量函数。`max_width` 为逻辑像素，允许使用正无穷获取固有宽度。
#[derive(Default)]
pub struct TextMetrics(Option<Box<Measure>>);

impl TextMetrics {
    pub fn new(measure: impl Fn(&str, f32, f32) -> TextMeasurement + 'static) -> Self {
        Self(Some(Box::new(measure)))
    }

    pub fn measure(&self, text: &str, size: f32, max_width: f32) -> TextMeasurement {
        Self::measure_with(Some(self), text, size, max_width)
    }

    /// 未注册后端时保留单行文字的估算能力。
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
