/*! 多个控件共用的区域度量与交互表面。 */
use crate::ore_ui::rect;
use minecraftui_runtime::{
    Bounds, Command, CrossAxisAlignment, ElementExt, Insets, Layout, Node, VisualState,
};

/** 累加各节点的宽度与间距，未声明宽度时采用给定默认值。 */
pub(crate) fn region_width(nodes: &[Node], fallback: f32, gap: f32) -> f32 {
    nodes
        .iter()
        .map(|n| {
            let layout = n.layout();
            layout.width.or(layout.min_width).unwrap_or(fallback)
                + layout.margin.left
                + layout.margin.right
        })
        .sum::<f32>()
        + gap * nodes.len().saturating_sub(1) as f32
}
/** 将一组节点排列成指定宽度、垂直居中的内容行。 */
pub(crate) fn content_region(id: &str, nodes: Vec<Node>, width: f32, gap: f32) -> Node {
    Node::row(
        id,
        Layout {
            align: CrossAxisAlignment::Center,
            ..Layout::default().with_width(width)
        },
        gap,
        nodes,
    )
}

/** 可交互父容器必须允许子控件独立接收命中与键盘焦点。 */
pub(crate) struct CompositeFace {
    /** 悬停时使用的表面颜色。 */
    pub hover: Option<u32>,
    /** 可选的外框颜色。 */
    pub frame: Option<u32>,
}
impl ElementExt for CompositeFace {
    /** 判断当前交互状态是否允许子控件处理输入。 */
    fn allows_child_input(&self) -> bool {
        true
    }
    /** 组合容器的高度由其内容决定。 */
    fn height(&self) -> f32 {
        0.
    }
    /** 绘制组合区域的背景与边线。 */
    fn paint(&self, b: Bounds, _: Option<Insets>, s: VisualState, out: &mut Vec<Command>) {
        if let Some(color) = self.hover {
            /* 安静状态不画底色，轻量的按压和悬停蒙层与任意父级表面混合。 */
            if s.press > 0. {
                let alpha = (s.press.clamp(0., 1.) * 52.).round() as u32;
                rect(out, b.x, b.y, b.width, b.height, alpha << 24);
            } else if s.hovered {
                rect(out, b.x, b.y, b.width, b.height, color)
            }
        }
        if let Some(c) = if s.focused {
            Some(0xfff4f4f1)
        } else {
            self.frame
        } {
            let w = 2f32.min(b.width * 0.5).min(b.height * 0.5);
            rect(out, b.x, b.y, b.width, w, c);
            rect(out, b.x, b.y + b.height - w, b.width, w, c);
            rect(out, b.x, b.y, w, b.height, c);
            rect(out, b.x + b.width - w, b.y, w, b.height, c);
        }
    }
}
