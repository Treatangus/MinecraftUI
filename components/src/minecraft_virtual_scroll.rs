//! 使用固定行高和可见范围建立大型滚动列表。

use minecraftui_core::{Binding, Component, ComponentContext, Element, Layout, Node, Signal};

use crate::{
    MinecraftScrollView, MinecraftScrollbarMode, MinecraftScrollbarPlacement, MinecraftSpacer,
};

const DEFAULT_OVERSCAN: usize = 4;

/// 只挂载可见行及视口两侧少量预加载行的滚动列表。
pub struct MinecraftVirtualScroll {
    count: Binding<usize>,
    item_height: f32,
    overscan: usize,
    offset: Option<Signal<f32>>,
    disabled: Binding<bool>,
    scrollbar: MinecraftScrollbarMode,
    placement: MinecraftScrollbarPlacement,
    key: Option<Box<dyn Fn(usize) -> String>>,
    row: Box<dyn Fn(usize) -> Node>,
}

impl MinecraftVirtualScroll {
    /// `row` 接收从零开始的索引。行高以逻辑像素表示，视口大小由布局分配。
    pub fn new(
        count: impl Into<Binding<usize>>,
        item_height: f32,
        row: impl Fn(usize) -> Node + 'static,
    ) -> Self {
        Self {
            count: count.into(),
            item_height: positive_length(item_height),
            overscan: DEFAULT_OVERSCAN,
            offset: None,
            disabled: false.into(),
            scrollbar: MinecraftScrollbarMode::Auto,
            placement: MinecraftScrollbarPlacement::Reserved,
            key: None,
            row: Box::new(row),
        }
    }

    /// 设置视口前后额外挂载的行数。
    pub fn overscan(mut self, rows: usize) -> Self {
        self.overscan = rows;
        self
    }

    /// 数据会排序或插入时，使用业务 ID 保持可见行的实例身份。
    pub fn item_key(mut self, key: impl Fn(usize) -> String + 'static) -> Self {
        self.key = Some(Box::new(key));
        self
    }

    /// 绑定从列表头开始量的滚动距离，单位为逻辑像素。
    pub fn bind_offset(mut self, offset: Signal<f32>) -> Self {
        self.offset = Some(offset);
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    pub fn scrollbar(mut self, mode: MinecraftScrollbarMode) -> Self {
        self.scrollbar = mode;
        self
    }

    /// 与普通滚动视图共用滚动条的宽度、绘制和命中策略。
    pub fn scrollbar_placement(mut self, placement: MinecraftScrollbarPlacement) -> Self {
        self.placement = placement;
        self
    }

    fn visible_rows(&self, viewport: f32, offset: f32) -> Vec<Node> {
        let count = self.count.get();
        let max_offset = (row_extent(count, self.item_height) - viewport).max(0.0);
        let clamped = offset.clamp(0.0, max_offset);

        let start = ((clamped / self.item_height).floor() as usize)
            .saturating_sub(self.overscan)
            .min(count);
        let end = (((clamped + viewport) / self.item_height).ceil() as usize)
            .saturating_add(self.overscan)
            .min(count);
        let mut children = Vec::with_capacity(end - start + 2);
        children.push(spacer("before", row_extent(start, self.item_height)));
        for index in start..end {
            let key = self
                .key
                .as_ref()
                .map_or_else(|| index.to_string(), |key| key(index));
            children.push(Node::column(
                format!("row:{key}"),
                Layout {
                    height: Some(self.item_height),
                    ..Layout::default()
                },
                0.0,
                vec![(self.row)(index)],
            ));
        }
        children.push(spacer("after", row_extent(count - end, self.item_height)));

        children
    }
}

impl Component for MinecraftVirtualScroll {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let mut scroll = MinecraftScrollView::new(Vec::new())
            .with_children()
            .scrollbar(self.scrollbar)
            .scrollbar_placement(self.placement)
            .disabled(self.disabled.clone());
        if let Some(offset) = &self.offset {
            scroll = scroll.bind_offset(offset.clone());
        }
        scroll.render_virtual(cx, |height, offset| self.visible_rows(height, offset))
    }
}

fn spacer(id: &str, height: f32) -> Node {
    Node::component(
        id,
        Layout {
            height: Some(height),
            ..Layout::default()
        },
        MinecraftSpacer::new(),
    )
}

fn positive_length(value: f32) -> f32 {
    if value.is_finite() {
        value.max(1.0)
    } else {
        1.0
    }
}

fn row_extent(count: usize, row_height: f32) -> f32 {
    // 先用双精度乘法，再限制在布局能表示的有限坐标内。
    ((count as f64 * f64::from(row_height)).min(f64::from(f32::MAX) / 2.0)) as f32
}
