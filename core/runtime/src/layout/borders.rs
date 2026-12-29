/*! 在布局坐标中判断相邻外框，滚动和按压直接复用上次布局的结果。 */

use super::{Axis, MountedContent, MountedNode, Placement};
use crate::component::mounted_controls::MountedControls;
use crate::{BorderCollapse, BorderEdges, BorderFrame, Bounds, Insets};

/** 依次参与外框匹配的四个物理方向。 */
const SIDES: [BorderEdges; 4] = [
    BorderEdges::LEFT,
    BorderEdges::TOP,
    BorderEdges::RIGHT,
    BorderEdges::BOTTOM,
];

/* 只容忍布局浮点运算带来的舍入误差，保留有意设置的间距。 */
/** 判断边线重合时允许的坐标舍入误差。 */
const EPSILON: f32 = 0.001;

/** 外框一侧的位置、覆盖区间和颜色。 */
#[derive(Clone, Copy)]
struct Line {
    /** 判断两条轮廓能否共享的颜色。 */
    color: u32,
    /** 当前边线所在轴的固定坐标。 */
    position: f32,
    /** 沿线段方向的起始位置。 */
    start: f32,
    /** 沿线段方向的结束位置。 */
    end: f32,
}

impl Line {
    /** 从完整矩形提取指定一侧的有效线段。 */
    fn new(bounds: Bounds, side: BorderEdges, color: u32) -> Self {
        let right = bounds.x + bounds.width;
        let bottom = bounds.y + bounds.height;
        let (position, start, end) = match side {
            BorderEdges::LEFT => (bounds.x, bounds.y, bottom),
            BorderEdges::RIGHT => (right, bounds.y, bottom),
            BorderEdges::TOP => (bounds.y, bounds.x, right),
            BorderEdges::BOTTOM => (bottom, bounds.x, right),
            _ => unreachable!("只处理单侧边线"),
        };
        Self {
            color,
            position,
            start,
            end,
        }
    }

    /** 比较颜色、坐标和区间，检查相邻边是否完整覆盖目标。 */
    fn covers(self, other: Self) -> bool {
        self.color == other.color
            && (self.position - other.position).abs() <= EPSILON
            && self.start <= other.start + EPSILON
            && self.end + EPSILON >= other.end
    }
}

/* 每个方向最多继承一条可共享的边线，透明布局层原样向下传递。 */
/** 按边的位置和方向登记可参与合并的线段。 */
type Boundaries = [Option<Line>; 4];

impl MountedNode {
    /** 在测量前读取本次声明允许合并的边线信息。 */
    pub(super) fn prepare_borders(&mut self, controls: &MountedControls, remeasure_all: bool) {
        if self.reuse_measurement && !remeasure_all {
            return;
        }
        let frame = self
            .content
            .index()
            .and_then(|id| controls.get(id).border_frame());
        if self.frame != frame {
            self.frame = frame;
            self.border_edges =
                frame.map_or(BorderEdges::ALL, |f| f.edges & self.layout.border_edges);
            self.reuse_measurement = false;
        }
        if let Some(frame) = frame {
            self.border_edges = self.border_edges & frame.edges & self.layout.border_edges;
        }
        self.contains_frames = frame.is_some();
        for child in &mut self.children {
            child.prepare_borders(controls, remeasure_all);
            self.contains_frames |= child.contains_frames;
        }
    }

    /** 按实际保留的边线修正传给控件的内边距。 */
    pub(super) fn effective_padding(&self) -> Option<Insets> {
        if !self.frame.is_some_and(|frame| frame.add_insets) {
            return self.layout.padding;
        }
        let space = self.layout.padding.unwrap_or_default();
        let edges = self.border_edges.insets(BorderFrame::WIDTH);
        Some(Insets::new(
            space.left + edges.left,
            space.top + edges.top,
            space.right + edges.right,
            space.bottom + edges.bottom,
        ))
    }

    /** 结合自身与父级规则确定当前边框策略。 */
    fn border_mode(&self, parent: BorderCollapse) -> BorderCollapse {
        match self.layout.border_collapse {
            BorderCollapse::Auto => parent,
            mode => mode,
        }
    }

    /** 检查外框是否允许在当前模式下与相邻节点共享。 */
    fn shareable_frame(&self, mode: BorderCollapse) -> Option<BorderFrame> {
        let frame = self.frame?;
        /* 透明描边叠加会改变色值，窄到无法绘制完整外框时也保留原样。 */
        if mode == BorderCollapse::Separate
            || (frame.explicit_only && mode != BorderCollapse::Collapse)
            || frame.color >> 24 != 255
            || self.bounds.width < 2.0 * BorderFrame::WIDTH
            || self.bounds.height < 2.0 * BorderFrame::WIDTH
        {
            return None;
        }
        Some(frame)
    }

    /** 按摆放后的邻接关系确定边线，报告是否需要重新测量。 */
    pub(crate) fn resolve_borders(&mut self, placements: &[Placement], allow_merge: bool) -> bool {
        self.resolve_edges([None; 4], BorderCollapse::Auto, placements, allow_merge)
    }

    /** 递归处理相邻边界并同步子树实际保留的边线。 */
    fn resolve_edges(
        &mut self,
        mut boundaries: Boundaries,
        parent_mode: BorderCollapse,
        placements: &[Placement],
        allow_merge: bool,
    ) -> bool {
        if !self.contains_frames {
            return false;
        }
        let mode = self.border_mode(parent_mode);
        let mut changed = false;
        if let Some(frame) = self.frame {
            let mut edges = frame.edges & self.layout.border_edges;
            if self.shareable_frame(mode).is_some() {
                for (side, boundary) in SIDES.into_iter().zip(&mut boundaries) {
                    if !edges.contains(side) {
                        continue;
                    }
                    let mut line = Line::new(self.bounds, side, frame.color);
                    if (allow_merge || !self.border_edges.contains(side))
                        && boundary.is_some_and(|owner| owner.covers(line))
                    {
                        edges = edges.without(side);
                    } else {
                        /* 外框由父级持有，内容区从边线内缘开始。 */
                        line.position += if side == BorderEdges::LEFT || side == BorderEdges::TOP {
                            BorderFrame::WIDTH
                        } else {
                            -BorderFrame::WIDTH
                        };
                        *boundary = Some(line);
                    }
                }
            } else {
                boundaries = [None; 4];
            }
            changed = self.border_edges != edges;
            self.border_edges = edges;
        }

        let layered = matches!(
            self.content,
            MountedContent::Container(Axis::Layered | Axis::Modal, _)
        );
        let scroll = self
            .content
            .index()
            .is_some_and(|id| placements[id].scroll_viewport.is_some());
        if layered || scroll || self.backdrop.is_some() || mode == BorderCollapse::Separate {
            /* 独立图层、滚动内容和自绘底板不能借用视口外或背后的边线。 */
            boundaries = [None; 4];
        }
        let count = self.main_children_count();
        let horizontal = matches!(self.content, MountedContent::Container(Axis::Horizontal, _));
        let leading = if horizontal { 0 } else { 1 };
        let trailing = leading + 2;
        for index in 0..self.children.len() {
            if !self.children[index].contains_frames {
                continue;
            }
            let mut inherited = boundaries;
            let mut child_mode = mode;
            if layered || index >= count {
                inherited = [None; 4];
                child_mode = BorderCollapse::Auto;
            } else if self.gap == 0.0 && mode != BorderCollapse::Separate {
                /* 同长时前一个控件持有分割线。长度不等时只隐藏被完整覆盖的短边。 */
                if index > 0 && !(horizontal && self.children[index].line_start) {
                    inherited[leading] = self.children[index - 1]
                        .adjacent_line(SIDES[trailing], mode)
                        .or(inherited[leading]);
                }
                if index + 1 < count
                    && !(horizontal && self.children[index + 1].line_start)
                    && let Some(next) = self.children[index + 1].adjacent_line(SIDES[leading], mode)
                    && let Some(current) = self.children[index].adjacent_line(SIDES[trailing], mode)
                    && next.covers(current)
                    && !current.covers(next)
                {
                    inherited[trailing] = Some(next);
                }
            }
            changed |=
                self.children[index].resolve_edges(inherited, child_mode, placements, allow_merge);
        }
        if changed {
            self.reuse_measurement = false;
        }
        changed
    }

    /** 提取给定方向上可以参与匹配的一条边界。 */
    fn adjacent_line(&self, side: BorderEdges, parent_mode: BorderCollapse) -> Option<Line> {
        let mode = self.border_mode(parent_mode);
        /* 单子节点的行、列和响应式作用域不改变边线归属，仍以实际框体的坐标判断。 */
        if mode != BorderCollapse::Separate
            && self.backdrop.is_none()
            && self.floating.is_none()
            && matches!(
                self.content,
                MountedContent::Scope(_)
                    | MountedContent::Container(
                        Axis::Vertical | Axis::Horizontal | Axis::CenteredVertical,
                        _
                    )
            )
            && let [child] = self.children.as_slice()
        {
            return child.adjacent_line(side, mode);
        }
        let frame = self.shareable_frame(mode)?;
        (frame.edges & self.layout.border_edges)
            .contains(side)
            .then(|| Line::new(self.bounds, side, frame.color))
    }
}
