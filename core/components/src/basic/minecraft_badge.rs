/*! 方角徽标支持数字、短文字和状态点。 */

use std::rc::Rc;

use minecraftui_runtime::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets, Label,
    LabelAlign, Layout, Node, Rect, TextMeasurement, TextMetrics, VisualState,
};

use crate::ore_ui::{Bevel, Elevation, label, paint_framed};
use crate::oreui_colors::{DISABLED_EDGE, DISABLED_FACE, DISABLED_TEXT};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};

/** 圆点徽标的直径。 */
const DOT_SIZE: f32 = 10.0;
/** 带文字徽标的基本尺寸。 */
const BADGE_SIZE: f32 = 18.0;
/** 徽标中文字与边界的留白。 */
const LABEL_INSET: f32 = 6.0;
/** 徽标与被标记内容之间的间距。 */
const ANCHOR_GAP: f32 = 6.0;
/** 角标横向覆盖正文的距离。 */
const TEXT_CORNER_OVERLAP_X: f32 = 3.0;

/** 让角标中心对齐按钮或文字顶边所需的上移量。 */
fn corner_rise(badge_height: f32) -> f32 {
    badge_height * 0.5
}

/** 可独立展示，也可显示在文字旁边或右上角。 */
pub struct MinecraftBadge {
    /** 当前显示的文字。 */
    text: Binding<String>,
    /** 徽标附着的文字内容。 */
    anchor: Binding<String>,
    /** 替代默认文字的锚定内容。 */
    anchor_content: Option<crate::NodeContent>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 前景或表面的颜色覆盖值。 */
    color: Option<u32>,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 是否使用不带文字的圆点标记。 */
    dot: bool,
    /** 是否在布局流中排列标记。 */
    inline: bool,
    /** 表面的立体边缘高度。 */
    elevation: u8,
}

impl MinecraftBadge {
    /** 用可绑定的显示文本创建徽标。 */
    pub fn new(text: impl Into<Binding<String>>) -> Self {
        Self {
            text: text.into(),
            anchor: "".into(),
            anchor_content: None,
            disabled: false.into(),
            color: None,
            font_size: 11.0,
            dot: false,
            inline: false,
            elevation: 0,
        }
    }

    /** 设置显示文案，可传入响应式绑定。 */
    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = text.into();
        self
    }

    /** 声明徽标所标记的文字。留空时只展示徽标。 */
    pub fn anchor(mut self, anchor: impl Into<Binding<String>>) -> Self {
        self.anchor = anchor.into();
        self
    }

    /** 将徽标附着在自定义内容上。按钮等子控件保留原有输入行为。 */
    pub fn anchor_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.anchor_content = Some(Rc::new(compose));
        self
    }

    /** 设置控件的颜色。 */
    pub fn color(mut self, color: u32) -> Self {
        self.color = Some(color);
        self
    }

    /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
        self
    }

    /** 采用禁用状态的标记配色。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 仅显示圆点提示，省略数字或文案。 */
    pub fn dot(mut self, dot: bool) -> Self {
        self.dot = dot;
        self
    }

    /** 将标记作为行内元素排列。 */
    pub fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
        self
    }

    /** 设置外投影级别。默认为 0，最大为 24。 */
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }
}

impl Component for MinecraftBadge {
    /** 将徽标的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let theme = context.inherited::<MinecraftTheme>();
        let theme = theme.as_deref().unwrap_or(&ORE_COLORS);
        let mut badge = BadgeFace {
            text: if self.dot {
                String::new()
            } else {
                self.text.get()
            },
            anchor: self.anchor.get(),
            disabled: self.disabled.get(),
            color: self.color.unwrap_or(theme.error),
            text_color: theme.text,
            border: theme.border,
            font_size: context.font_size(self.font_size),
            dot: self.dot,
            inline: self.inline,
            top_right: false,
            elevation: Elevation::new(self.elevation, theme.shadow).dimmed(),
            metrics: context.inherited::<TextMetrics>(),
        };
        let Some(compose) = &self.anchor_content else {
            return Element::new(badge);
        };
        badge.anchor.clear();
        badge.top_right = !self.inline;
        let width = self.inline.then(|| badge.badge_width());
        /* 角标在锚点上方预留半个高度，避免压住按钮正文。 */
        let top = if self.inline {
            0.0
        } else {
            corner_rise(badge.badge_height())
        };
        let children = vec![
            Node::column(
                "anchor",
                Layout {
                    margin: Insets::new(0.0, top, 0.0, 0.0),
                    ..Layout::default()
                },
                0.0,
                compose(),
            ),
            Node::component(
                "indicator",
                Layout {
                    width,
                    ..Layout::default()
                },
                badge,
            ),
        ];
        let placement = if self.inline {
            Node::row("position", Layout::default(), ANCHOR_GAP, children)
        } else {
            Node::layers("position", Layout::default(), children)
        };
        Element::from(Rect::new(0.0)).with_children(0.0, vec![placement])
    }
}

/** 徽标的尺寸计算与背景绘制。 */
#[derive(Clone)]
struct BadgeFace {
    /** 当前显示的文字。 */
    text: String,
    /** 用来计算徽标位置的标签。 */
    anchor: String,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: bool,
    /** 前景或表面的颜色覆盖值。 */
    color: u32,
    /** 文案的前景颜色。 */
    text_color: u32,
    /** 外框颜色。 */
    border: u32,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 是否使用不带文字的圆点标记。 */
    dot: bool,
    /** 是否在布局流中排列标记。 */
    inline: bool,
    /** 标记是否与锚点右上角对齐。 */
    top_right: bool,
    /** 表面的立体边缘高度。 */
    elevation: Elevation,
    /** 与绘制使用相同字体的文字度量服务。 */
    metrics: Option<Rc<TextMetrics>>,
}

impl BadgeFace {
    /** 根据徽标样式和字号计算高度。 */
    fn badge_height(&self) -> f32 {
        if self.dot {
            DOT_SIZE
        } else {
            (self.font_size + 6.0).max(BADGE_SIZE)
        }
    }

    /** 测量徽标文字和留白。 */
    fn measure(&self, text: &str, width: f32) -> TextMeasurement {
        TextMetrics::measure_with(self.metrics.as_deref(), text, self.font_size, width)
    }

    /** 根据点状或文字模式决定宽度。 */
    fn badge_width(&self) -> f32 {
        if self.dot {
            DOT_SIZE
        } else {
            (self.measure(&self.text, f32::INFINITY).width().ceil() + LABEL_INSET * 2.0)
                .max(BADGE_SIZE)
        }
    }

    /** 根据表面颜色选择可辨识的文字色。 */
    fn text_color(&self) -> u32 {
        if self.disabled {
            DISABLED_TEXT
        } else {
            self.text_color
        }
    }

    /** 记录徽标背景和标签的绘制命令。 */
    fn paint_badge(&self, bounds: Bounds, out: &mut Vec<Command>) {
        self.elevation.paint(out, bounds);
        if self.disabled {
            paint_framed(
                out,
                bounds,
                Bevel::flat(DISABLED_FACE),
                DISABLED_EDGE,
                (0.0, DISABLED_EDGE),
            );
        } else {
            paint_framed(
                out,
                bounds,
                Bevel::highlighted(self.color, 20, 12),
                self.border,
                (0.0, 0),
            );
        }
        if !self.text.is_empty() {
            label(
                out,
                &self.text,
                Insets::new(LABEL_INSET, 2.0, LABEL_INSET, 2.0).apply(bounds),
                self.font_size,
                self.text_color(),
                true,
            );
        }
    }
}

impl Component for BadgeFace {
    /** 将徽标外观转换成可测量的绘制元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(self.clone())
    }
}

impl ElementExt for BadgeFace {
    /** 按徽标高度和角标锚点确定所需空间。 */
    fn height(&self) -> f32 {
        let height = self.badge_height();
        if self.anchor.is_empty() || self.inline {
            return height.max(if self.anchor.is_empty() {
                0.0
            } else {
                self.font_size
            });
        }
        let ink_height = self.measure(&self.anchor, f32::INFINITY).ink.height;
        height.max(corner_rise(height) + self.font_size.max(ink_height))
    }

    /** 绘制锚点文字、圆点或带文字的徽标。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        let bounds = padding.unwrap_or_default().apply(bounds);
        let height = self.badge_height().min(bounds.height);
        let width = self.badge_width().min(bounds.width);
        let width = if self.dot { width.min(height) } else { width };
        let height = if self.dot { width } else { height };
        if width < 4.0 || height < 4.0 {
            return;
        }

        let mut x = bounds.x;
        let mut y = bounds.y + (bounds.height - height) * 0.5;
        if self.top_right {
            x += bounds.width - width;
            y = bounds.y;
        } else if !self.anchor.is_empty() {
            /* 用实际可见字形定位角标，字间距和右侧留白不会削弱重叠。 */
            let gap = if self.inline {
                ANCHOR_GAP
            } else {
                -(self.font_size * 0.3).min(TEXT_CORNER_OVERLAP_X)
            };
            let available = (bounds.width - width - gap).max(0.0);
            let text = self.measure(&self.anchor, available);
            let rise = corner_rise(height);
            let text_height = self.font_size.max(text.ink.height);
            let top = if self.inline {
                0.0
            } else {
                /* 卡片等较高子内容将文字和角标一起居中，保持相同的压角比例。 */
                let group_height = height.max(rise + text_height);
                let group_top = (bounds.height - group_height).max(0.0) * 0.5;
                y = bounds.y + group_top;
                (group_top + rise).min((bounds.height - text_height).max(0.0))
            };
            Label::paint_aligned(
                out,
                &self.anchor,
                Bounds {
                    y: bounds.y + top,
                    width: available,
                    height: bounds.height - top,
                    ..bounds
                },
                self.font_size,
                self.text_color(),
                if self.inline {
                    LabelAlign::Start
                } else {
                    LabelAlign::TopStart
                },
            );
            if self.inline {
                x += if text.width() > 0.0 {
                    text.width() + gap
                } else {
                    0.0
                };
            } else {
                let ink_right = text.ink.x + text.ink.width - text.left();
                x += (ink_right + gap).clamp(0.0, bounds.width - width);
            }
        }
        self.paint_badge(
            Bounds {
                x,
                y,
                width,
                height,
            },
            out,
        );
    }
}
