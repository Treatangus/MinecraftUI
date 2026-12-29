/*! 按需读取挂载树。检查结果不含句柄、文本值、用户对象或回调。 */
use super::{Axis, MountedContent, MountedNode, Placement};
use crate::{
    Bounds, Insets, LayoutStats, PaintStats, SemanticRole,
    component::mounted_controls::MountedControls,
};
use std::cell::Cell;

/** 节点最近一次已知的声明或约束变化。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateReason {
    /** 首次进入挂载树。 */
    Mount,
    /** 父级传入新声明，或运行时无法证明输入等价。 */
    Declaration,
    /** 本地读取的响应式来源通知了更新。 */
    Dependency,
    /** 本次实际测量宽度发生变化。 */
    Width,
}

/** 仅检查构建在每个节点上保留身份和最后一次确认的更新信息。 */
pub(super) struct Tracking {
    /** 同一界面线程内不重复的挂载序号。 */
    id: u64,
    /** 最近一次测量宽度，首次为空。 */
    width: Option<f32>,
    /** 能确定的最近一次更新类型。 */
    change: UpdateReason,
}

impl Tracking {
    /** 同路径重新挂载也产生新的检查标识。 */
    pub(super) fn new() -> Self {
        thread_local! {
            /** 分配当前线程的检查器节点标识。 */
            static NEXT: Cell<u64> = const { Cell::new(0) };
        }
        let id = NEXT.with(|next| {
            let id = next.get().wrapping_add(1);
            next.set(id);
            id
        });
        Self {
            id,
            width: None,
            change: UpdateReason::Mount,
        }
    }

    /** 不把父级重声明误报为绑定失效。 */
    pub(crate) fn declared(&mut self, parent: bool) {
        self.change = if parent {
            UpdateReason::Declaration
        } else {
            UpdateReason::Dependency
        };
    }

    /** 沿用已有宽度时保留此前记录，不猜测新的更新原因。 */
    pub(crate) fn measured(&mut self, width: f32) {
        if self.width.replace(width).is_some_and(|last| width != last) {
            self.change = UpdateReason::Width;
        }
    }
}

/** 已完成布局的单个节点。所有尺寸均为界面逻辑单位。 */
#[derive(Clone, Debug, PartialEq)]
pub struct InspectNode {
    /** 仅本次挂载有效，不能作为业务键或持久化标识。 */
    pub id: u64,
    /** 父节点在同一份快照中的位置。 */
    pub parent: Option<usize>,
    /** 根节点深度为零。 */
    pub depth: usize,
    /** 组件、容器或基础控件的静态类型名称。 */
    pub name: &'static str,
    /** 应用显式提供的测试标签，不包含界面正文。 */
    pub test_tag: Option<String>,
    /** 摆放完成后的外框。 */
    pub bounds: Bounds,
    /** 实际通过祖先及视口裁剪的部分。 */
    pub visible: Bounds,
    /** 参与布局的实际内边距，含占位边框。 */
    pub padding: Insets,
    /** 节点外边距。 */
    pub margin: Insets,
    /** 容器显式背景的填充色及边线色，图元自绘部分不推断。 */
    pub backdrop: Option<(u32, u32)>,
    /** 是否处于纯装饰的子树。 */
    pub decorative: bool,
    /** 当前控件是否明确禁用。 */
    pub disabled: bool,
    /** 是否具有实际输入焦点。 */
    pub focused: bool,
    /** 开关或可选控件报告的选中值。 */
    pub checked: Option<bool>,
    /** 控件自己声明的语义角色。 */
    pub role: Option<SemanticRole>,
    /** 最近一次实际观察到的更新，不代表当前帧发生了变化。 */
    pub last_update: UpdateReason,
}

/** 当前窗口只读快照。节点采用父节点在前的遍历顺序，浮层在点选时优先。 */
#[derive(Clone, Debug)]
pub struct Inspection {
    /** 当前挂载树，包含装饰节点。 */
    pub nodes: Vec<InspectNode>,
    /** 命中点上方的最深可见节点的挂载序号。 */
    pub picked: Option<u64>,
    /** 相同坐标和输入来源下，实际命中算法返回的控件序号。 */
    pub target: Option<u64>,
    /** 业务场景自挂载以来的累计计数。 */
    pub layout: LayoutStats,
    /** 最近一次绘制的缓存计数。 */
    pub paint: PaintStats,
    /** 场景的逻辑视口。 */
    pub viewport: Bounds,
    /** 界面缩放系数，用于换算宿主输入。 */
    pub ui_scale: f32,
    /** 每个宿主单位的设备像素数。 */
    pub device_scale: f32,
    /** 场景使用的安全边距。 */
    pub safe_area: Insets,
}

/** 构建一次快照的借用数据，离开查询即释放。 */
pub(crate) struct Query<'a> {
    /** 当前已挂载控件。 */
    pub controls: &'a MountedControls,
    /** 命中与绘制使用的布局结果。 */
    pub placements: &'a [Placement],
    /** 当前实际焦点。 */
    pub focus: Option<usize>,
    /** 指定来源下实际命中结果。 */
    pub target: Option<usize>,
    /** 逻辑坐标中的点选位置。 */
    pub point: Option<(f32, f32)>,
    /** 最高可见浮层排位，普通节点为零。 */
    pub order: usize,
    /** 本次查询的输出。 */
    pub out: &'a mut Inspection,
}

/** 裁剪 Rust 模块前缀及泛型中的闭包位置，避免暴露本机路径。 */
fn short_name(name: &'static str) -> &'static str {
    name.split('<')
        .next()
        .unwrap_or_default()
        .rsplit("::")
        .next()
        .unwrap_or_default()
}

impl MountedNode {
    /** 独立于辅助功能遍历，保留不可交互的原生指示器、行列与包装节点。 */
    pub(crate) fn inspect(
        &self,
        query: &mut Query<'_>,
        parent: Option<usize>,
        clip: Bounds,
        layer: usize,
    ) {
        let index = self.content.index();
        let placement = index.map(|i| query.placements[i]);
        let control = index.map(|i| query.controls.get(i));
        let name = match &self.content {
            MountedContent::Control(i) => short_name(query.controls.get(*i).inspection_name()),
            MountedContent::Component(scope) => short_name(scope.component.inspection_name()),
            MountedContent::Scope(_) => "Scope",
            MountedContent::Container(axis, _) => match axis {
                Axis::Vertical => "Column",
                Axis::CenteredVertical => "CenteredColumn",
                Axis::Horizontal => "Row",
                Axis::Layered => "Layers",
                Axis::Stack => "Stack",
                Axis::Modal => "Modal",
            },
        };
        let id = self.inspection.id;
        let layer = placement.and_then(|p| p.layer).map_or(layer, |i| i + 1);
        let visible = if self.options.visibility() != crate::Visibility::Visible {
            Bounds::default()
        } else {
            placement.map_or_else(|| self.bounds.intersect(clip), |p| p.visible)
        };
        if query.point.is_some_and(|(x, y)| visible.contains(x, y)) && layer >= query.order {
            query.order = layer;
            query.out.picked = Some(id);
        }
        if index.is_some() && index == query.target {
            query.out.target = Some(id);
        }
        let nodes = &mut query.out.nodes;
        let position = nodes.len();
        nodes.push(InspectNode {
            id,
            name,
            parent,
            depth: parent.map_or(0, |p| nodes[p].depth + 1),
            test_tag: self.options.test_tag.clone(),
            bounds: self.bounds,
            visible,
            padding: self.content_padding(),
            margin: self.layout.margin,
            backdrop: self.backdrop.as_ref().map(|binding| binding.get()),
            decorative: self.options.decorative || parent.is_some_and(|p| nodes[p].decorative),
            disabled: control.is_some_and(|c| c.disabled()),
            focused: index.is_some() && index == query.focus,
            checked: control.and_then(|c| c.accessibility_checked()),
            role: control.and_then(|c| c.semantic_role()),
            last_update: self.inspection.change,
        });
        let (children, floating) = self.split_layers();
        for child in children {
            child.inspect(query, Some(position), self.content_clip, layer);
        }
        if let Some(floating) = floating {
            floating.inspect(query, Some(position), query.out.viewport, layer);
        }
    }
}
