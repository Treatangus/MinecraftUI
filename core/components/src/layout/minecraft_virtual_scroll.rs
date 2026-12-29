/*! Ore UI 的按需滚动面板。与普通滚动面板共享滚动条、边距和惯性手势。 */
use minecraftui_runtime::{
    Binding, Component, ComponentContext, Composition, Element, Node, ScrollController, Signal,
    VirtualItems,
};

use crate::{MinecraftScrollView, MinecraftScrollbarMode, MinecraftScrollbarPlacement};

/** 只为视口和预取区构建子树。默认固定行高，内容高度变化时可启用测量。 */
pub struct MinecraftVirtualScroll {
    /** 按声明顺序排列的项目。 */
    items: VirtualItems,
    /** 用于定位条目和读取滚动状态的控制器。 */
    controller: Option<ScrollController>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 滚动条的可见性设置。 */
    scrollbar: MinecraftScrollbarMode,
    /** 相对锚点的首选位置。 */
    placement: MinecraftScrollbarPlacement,
}

impl MinecraftVirtualScroll {
    /** 行号从零开始，行高使用逻辑像素。 */
    pub fn new(
        count: impl Into<Binding<usize>>,
        item_height: f32,
        row: impl Fn(usize) -> Node + 'static,
    ) -> Self {
        Self::from_items(
            VirtualItems::new(count, move |index| vec![row(index)]).item_size(item_height),
        )
    }

    /** 接入由组合函数或列表创建的多节点条目。 */
    pub fn from_items(items: VirtualItems) -> Self {
        Self {
            items: items.overscan(4),
            controller: None,
            disabled: false.into(),
            scrollbar: MinecraftScrollbarMode::Auto,
            placement: MinecraftScrollbarPlacement::Reserved,
        }
    }

    /** 可选保存最近若干行的轻量值，默认卸载后即释放。 */
    pub fn retain_state(mut self, count: usize) -> Self {
        self.items = self.items.retain_state(count);
        self
    }

    /** 视口两侧额外挂载的条目数。 */
    pub fn overscan(mut self, rows: usize) -> Self {
        self.items = self.items.overscan(rows);
        self
    }

    /** 业务键在本列表中必须唯一，排序和插入后可保留锚点。 */
    pub fn item_key(mut self, key: impl Fn(usize) -> String + 'static) -> Self {
        self.items = self.items.item_key(key);
        self
    }

    /** 以实测值修正未知高度。 */
    pub fn estimated_item_size(mut self, height: f32) -> Self {
        self.items = self.items.estimated_item_size(height);
        self
    }

    /** 使用预先已知的每项高度。 */
    pub fn item_size_by(mut self, size: impl Fn(usize) -> f32 + 'static) -> Self {
        self.items = self.items.item_size_by(size);
        self
    }

    /** 共享滚动位置，支持按键或行号定位。 */
    pub fn controller(mut self, controller: &ScrollController) -> Self {
        self.controller = Some(controller.clone());
        self
    }

    /** 只需要像素偏移时，可直接绑定信号。 */
    pub fn bind_offset(self, offset: impl Into<Signal<f32>>) -> Self {
        self.controller(&ScrollController::from_offset(offset.into()))
    }

    /** 禁用来自用户的滚动输入。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 控制滚动条显示方式。 */
    pub fn scrollbar(mut self, mode: MinecraftScrollbarMode) -> Self {
        self.scrollbar = mode;
        self
    }

    /** 覆盖内容或预留滚动条宽度。 */
    pub fn scrollbar_placement(mut self, placement: MinecraftScrollbarPlacement) -> Self {
        self.placement = placement;
        self
    }
}

impl Component for MinecraftVirtualScroll {
    /** 将虚拟滚动的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let controller = self.controller.clone().unwrap_or_else(|| {
            Composition::current().remember(
                "scroll-controller".into(),
                |_| true,
                ScrollController::new,
            )
        });
        let scroll = MinecraftScrollView::new(Vec::new())
            .with_children()
            .scrollbar(self.scrollbar)
            .scrollbar_placement(self.placement)
            .disabled(self.disabled.clone())
            .bind_offset(controller.offset_signal());
        scroll.render_virtual(context, |height| {
            self.items.window(height, &controller, false).nodes
        })
    }
}
