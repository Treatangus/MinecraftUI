//! 方角徽标支持数字、短文字和状态点。

use std::rc::Rc;

use minecraftui_core::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets, Label,
    LabelAlign, Layout, Node, Rect, TextMeasurement, TextMetrics, VisualState,
};

use crate::ore_ui::{Bevel, Elevation, label, paint_framed};
use crate::oreui_colors::{DISABLED_EDGE, DISABLED_FACE, DISABLED_TEXT};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};

const DOT_SIZE: f32 = 10.0;
const BADGE_SIZE: f32 = 18.0;
const LABEL_INSET: f32 = 6.0;
const ANCHOR_GAP: f32 = 6.0;
const TEXT_CORNER_OVERLAP_X: f32 = 3.0;

// 按钮和文字都将角标中心放在锚点的上缘。
fn corner_rise(badge_height: f32) -> f32 {
    badge_height * 0.5
}

/// 可独立展示，也可显示在文字旁边或右上角。
pub struct MinecraftBadge {
    text: Binding<String>,
    anchor: Binding<String>,
    anchor_content: Option<Rc<dyn Fn() -> Vec<Node>>>,
    disabled: Binding<bool>,
    color: Option<u32>,
    font_size: f32,
    dot: bool,
    inline: bool,
    elevation: u8,
}

impl MinecraftBadge {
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

    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = text.into();
        self
    }

    /// 声明徽标所标记的文字。留空时只展示徽标。
    pub fn anchor(mut self, anchor: impl Into<Binding<String>>) -> Self {
        self.anchor = anchor.into();
        self
    }

    /// 将徽标附着在自定义内容上。按钮等子控件保留原有输入行为。
    pub fn anchor_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.anchor_content = Some(Rc::new(compose));
        self
    }

    pub fn color(mut self, color: u32) -> Self {
        self.color = Some(color);
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    pub fn dot(mut self, dot: bool) -> Self {
        self.dot = dot;
        self
    }

    pub fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
        self
    }

    /// 设置外投影级别。默认为 0，最大为 24。
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }
}

impl Component for MinecraftBadge {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let theme = cx.inherited::<MinecraftTheme>();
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
            font_size: cx.font_size(self.font_size),
            dot: self.dot,
            inline: self.inline,
            top_right: false,
            elevation: Elevation::new(self.elevation, theme.shadow).dimmed(),
            metrics: cx.inherited::<TextMetrics>(),
        };
        let Some(compose) = &self.anchor_content else {
            return Element::new(badge);
        };
        badge.anchor.clear();
        badge.top_right = !self.inline;
        let width = self.inline.then(|| badge.badge_width());
        // 角标在锚点上方预留半个高度，避免压住按钮正文。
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

#[derive(Clone)]
struct BadgeFace {
    text: String,
    anchor: String,
    disabled: bool,
    color: u32,
    text_color: u32,
    border: u32,
    font_size: f32,
    dot: bool,
    inline: bool,
    top_right: bool,
    elevation: Elevation,
    metrics: Option<Rc<TextMetrics>>,
}

impl BadgeFace {
    fn badge_height(&self) -> f32 {
        if self.dot {
            DOT_SIZE
        } else {
            (self.font_size + 6.0).max(BADGE_SIZE)
        }
    }

    fn measure(&self, text: &str, width: f32) -> TextMeasurement {
        TextMetrics::measure_with(self.metrics.as_deref(), text, self.font_size, width)
    }

    fn badge_width(&self) -> f32 {
        if self.dot {
            DOT_SIZE
        } else {
            (self.measure(&self.text, f32::INFINITY).width().ceil() + LABEL_INSET * 2.0)
                .max(BADGE_SIZE)
        }
    }

    fn text_color(&self) -> u32 {
        if self.disabled {
            DISABLED_TEXT
        } else {
            self.text_color
        }
    }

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
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(self.clone())
    }
}

impl ElementExt for BadgeFace {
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
            // 用实际可见字形定位角标，字间距和右侧留白不会削弱重叠。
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
                // 卡片等较高插槽将文字和角标一起居中，保持相同的压角比例。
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
