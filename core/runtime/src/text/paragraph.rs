/*! 平台无关的富文本描述、排版结果及字素级光标几何。所有偏移使用原文 UTF-8 字节位置。 */
use crate::{Bounds, FontWeight, LabelAlign, LayoutDirection, TextOverflow, UnicodeSegmentation};
use std::{ops::Range, sync::Arc};

/** 一个可在多个窗口之间共享的字体。不同版本使用不同字节对象。 */
#[derive(Clone)]
pub struct FontFamily {
    /** 注册字体时使用的家族名。 */
    name: Arc<str>,
    /** 可共享的字体文件内容。 */
    bytes: Arc<[u8]>,
}

impl FontFamily {
    /** 显式命名字体，不会覆盖其他应用或其他窗口的同名字体。 */
    pub fn new(name: impl Into<Arc<str>>, bytes: impl Into<Arc<[u8]>>) -> Self {
        Self {
            name: name.into(),
            bytes: bytes.into(),
        }
    }

    /** 应用注册时使用的族名。 */
    pub fn name(&self) -> &str {
        &self.name
    }
    /** 字体文件原始字节，只由渲染后端解释。 */
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

impl std::fmt::Debug for FontFamily {
    /** 输出家族名和字节数，省略字体原始内容。 */
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FontFamily")
            .field("name", &self.name)
            .field("bytes", &self.bytes.len())
            .finish()
    }
}
impl PartialEq for FontFamily {
    /** 按名称和字体资源身份判断两次注册是否相同。 */
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && Arc::ptr_eq(&self.bytes, &other.bytes)
    }
}

/** 普通文本片段。未设置的属性继承自所在段落。 */
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextSpan {
    /** 本段连续使用同一组样式的文字。 */
    pub text: String,
    /** 覆盖段落默认字色。 */
    pub color: Option<u32>,
    /** 覆盖段落默认字号。 */
    pub size: Option<f32>,
    /** 覆盖段落默认字重。 */
    pub weight: Option<FontWeight>,
    /** 启用斜体。 */
    pub italic: bool,
    /** 在字形下方绘制横线。 */
    pub underline: bool,
    /** 在字形中间绘制删除线。 */
    pub strikethrough: bool,
}

impl TextSpan {
    /** 普通文字无需解析控制码。 */
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }
    /** 覆盖片段颜色。 */
    pub fn color(mut self, color: u32) -> Self {
        self.color = Some(color);
        self
    }
    /** 局部字号，单位为逻辑像素。 */
    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0. {
            self.size = Some(size)
        }
        self
    }
    /** 覆盖局部字重。 */
    pub fn bold(mut self, value: bool) -> Self {
        self.weight = Some(if value {
            FontWeight::Bold
        } else {
            FontWeight::Normal
        });
        self
    }
    /** 设置斜体。 */
    pub fn italic(mut self, value: bool) -> Self {
        self.italic = value;
        self
    }
    /** 设置下划线。 */
    pub fn underline(mut self, value: bool) -> Self {
        self.underline = value;
        self
    }
    /** 设置删除线。 */
    pub fn strikethrough(mut self, value: bool) -> Self {
        self.strikethrough = value;
        self
    }
}

/** 可交给任意排版服务测量和绘制的同一份文本。 */
#[derive(Clone, Debug, PartialEq)]
pub struct TextBlock {
    /** 按逻辑顺序排列的样式片段。 */
    pub spans: Arc<[TextSpan]>,
    /** 段落首选字体，未指定时使用宿主默认字体。 */
    pub family: Option<FontFamily>,
    /** 片段未覆盖时的逻辑字号。 */
    pub size: f32,
    /** 可选的统一行高。 */
    pub line_height: f32,
    /** 片段未覆盖时的默认字色。 */
    pub color: u32,
    /** 片段未覆盖时的默认字重。 */
    pub weight: FontWeight,
    /** 决定段落起点与双向排版的基础方向。 */
    pub direction: LayoutDirection,
    /** 整段文字相对于可用宽度的对齐方式。 */
    pub align: LabelAlign,
    /** 允许排版的最大行数。 */
    pub max_lines: usize,
    /** 超过行数或宽度时的展示策略。 */
    pub overflow: TextOverflow,
}

impl TextBlock {
    /** 默认允许自然换行。 */
    pub fn new(spans: impl Into<Arc<[TextSpan]>>, size: f32) -> Self {
        let size = if size.is_finite() && size > 0. {
            size
        } else {
            17.
        };
        Self {
            spans: spans.into(),
            family: None,
            size,
            line_height: size + 7.,
            color: 0xfff4f4f1,
            weight: FontWeight::Normal,
            direction: LayoutDirection::Ltr,
            align: LabelAlign::Start,
            max_lines: usize::MAX,
            overflow: TextOverflow::Ellipsis,
        }
    }

    /** 无样式的完整文案，供辅助功能、复制和编辑映射使用。 */
    pub fn plain_text(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }

    /** 为没有原生段落服务的宿主估算行和字素的位置。 */
    pub(crate) fn approximate(&self, width: f32) -> ParagraphMetrics {
        let plain = self.plain_text();
        let measure = |s: &str| s.chars().map(crate::Label::estimate).sum::<f32>() * self.size;
        let ranges = crate::wrap_text(&plain, width, measure);
        let height = self.line_height.max(self.size);
        let mut result = ParagraphMetrics {
            intrinsic_width: plain.lines().map(measure).fold(0., f32::max),
            ..Default::default()
        };
        for (index, range) in ranges.into_iter().take(self.max_lines).enumerate() {
            let line = &plain[range.clone()];
            let top = height * index as f32;
            let mut x = 0.;
            for (offset, cluster) in line.grapheme_indices(true) {
                let size = measure(cluster);
                let start = range.start + offset;
                result.clusters.push(ClusterBox {
                    range: start..start + cluster.len(),
                    bounds: Bounds {
                        x,
                        y: top,
                        width: size,
                        height,
                    },
                    rtl: false,
                });
                x += size;
            }
            result.lines.push(LineBox {
                range,
                bounds: Bounds {
                    x: 0.,
                    y: top,
                    width: x,
                    height,
                },
                baseline: top + self.size,
            });
            result.height += height;
        }
        result
    }
}

/** 一行在当前段落内的逻辑范围和基线。 */
#[derive(Clone, Debug, PartialEq)]
pub struct LineBox {
    /** 该行在原始段落中的 UTF-8 字节范围。 */
    pub range: Range<usize>,
    /** 该行相对于段落原点的逻辑边界。 */
    pub bounds: Bounds,
    /** 相对段落顶部的基线高度。 */
    pub baseline: f32,
}

/** 一个完整扩展字素的逻辑范围与可视矩形。 */
#[derive(Clone, Debug, PartialEq)]
pub struct ClusterBox {
    /** 该字素簇在原始文本中的字节范围。 */
    pub range: Range<usize>,
    /** 字素簇在段落内的实际位置。 */
    pub bounds: Bounds,
    /** 从右向左排列时反转光标的逻辑前后端。 */
    pub rtl: bool,
}

/** 测量、选择和点击共享的布局信息。 */
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParagraphMetrics {
    /** 不受给定行宽限制时的首选宽度。 */
    pub intrinsic_width: f32,
    /** 实际排版后所有可见行的总高度。 */
    pub height: f32,
    /** 按排版次序排列的行信息。 */
    pub lines: Vec<LineBox>,
    /** 命中、光标和选区共用的字素位置信息。 */
    pub clusters: Vec<ClusterBox>,
}

impl ParagraphMetrics {
    /** 返回所选字素的可视范围，不会切断组合音符或带连接符的表情。 */
    pub fn selection(&self, range: Range<usize>) -> Vec<Bounds> {
        if range.is_empty() {
            return Vec::new();
        }
        self.clusters
            .iter()
            .filter(|item| item.range.end > range.start && item.range.start < range.end)
            .map(|item| item.bounds)
            .collect()
    }

    /** 取离输入点最近的光标位置。双向文字按每个字素的实际方向决定首尾。 */
    pub fn hit_test(&self, x: f32, y: f32) -> usize {
        let mut best = (f32::INFINITY, 0usize);
        for item in &self.clusters {
            let area = item.bounds;
            let dy = (area.y - y).max(y - area.y - area.height).max(0.);
            let (left, right) = if item.rtl {
                (item.range.end, item.range.start)
            } else {
                (item.range.start, item.range.end)
            };
            for (edge, index) in [(area.x, left), (area.x + area.width, right)] {
                let score = dy * 10000. + (x - edge).abs();
                if score < best.0 {
                    best = (score, index);
                }
            }
        }
        best.1
    }

    /** 把逻辑偏移映射到视觉光标，不在字素内部放置光标。 */
    pub fn caret(&self, offset: usize) -> Bounds {
        let item = self
            .clusters
            .iter()
            .find(|item| item.range.end > offset)
            .or(self.clusters.last());
        if let Some(item) = item {
            let mut bounds = item.bounds;
            if item.rtl ^ (offset >= item.range.end) {
                bounds.x += bounds.width
            }
            bounds.width = 1.;
            return bounds;
        }
        Bounds {
            width: 1.,
            height: self.lines.first().map_or(0., |line| line.bounds.height),
            ..Default::default()
        }
    }
}
