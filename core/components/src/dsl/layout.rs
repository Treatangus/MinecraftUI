/*! 容器、网格和滚动视口的声明式入口。 */
use super::lazy::item_nodes;
use super::*;

impl Ui {
    /** 声明滚动视图。在指定高度内滚动静态文本或可交互控件。 */
    #[track_caller]
    pub fn scroll_view(&mut self) -> Builder<'_, MinecraftScrollView> {
        let id = self.identity("scroll_view");
        self.builder(
            id,
            MinecraftScrollView::new(Vec::new()),
            |id, mut layout, scroll, composition| {
                if let Some((gap, children)) = composition.and_then(ChildContent::into_nodes) {
                    layout
                        .padding
                        .get_or_insert(Insets::new(4.0, 2.0, 0.0, 2.0));
                    Node::component_with_children(id, layout, scroll.with_children(), gap, children)
                } else {
                    Node::component(id, layout, scroll)
                }
            },
        )
    }

    /** 声明虚拟滚动。长列表仅挂载可见及临近条目。 */
    #[track_caller]
    pub fn virtual_scroll(
        &mut self,
        item_count: impl Into<Binding<usize>>,
        item_height: f32,
        row: impl Fn(&mut Ui, usize) + 'static,
    ) -> Builder<'_, MinecraftVirtualScroll> {
        let id = self.identity("virtual_scroll");
        self.component_with_identity(
            id,
            MinecraftVirtualScroll::from_items(
                VirtualItems::new(item_count, item_nodes(row)).item_size(item_height),
            ),
        )
    }

    /** 声明留白。在相邻控件之间保留指定的空白区域。 */
    #[track_caller]
    pub fn spacer(&mut self) -> Builder<'_, MinecraftSpacer> {
        let id = self.identity("spacer");
        self.component_with_identity(id, MinecraftSpacer::new())
    }

    /** 声明容器。提供带内边距的内容区域，并根据窗口宽度调整尺寸。 */
    #[track_caller]
    pub fn container(&mut self) -> Builder<'_, MinecraftContainer> {
        let id = self.identity("container");
        self.component_with_identity(id, MinecraftContainer::new())
    }

    /** 声明栅格行。按响应式 12 栅格单位排列子列。 */
    #[track_caller]
    pub fn grid_row(&mut self) -> Builder<'_, MinecraftGridRow> {
        let id = self.identity("grid_row");
        self.component_with_identity(id, MinecraftGridRow::new())
    }

    /** 声明栅格列。针对不同窗口宽度设置列宽、偏移和顺序。 */
    #[track_caller]
    pub fn grid_column(&mut self) -> Builder<'_, MinecraftGridColumn> {
        let id = self.identity("grid_column");
        self.component_with_identity(id, MinecraftGridColumn::new())
    }
}

control_properties!(MinecraftScrollView {
    /** 设置滚动条的可见策略。 */
    scrollbar: crate::MinecraftScrollbarMode,
    /** 设置滚动条叠放或预留空间的方式。 */
    scrollbar_placement: crate::MinecraftScrollbarPlacement,
    /** 提供按显示顺序排列的条目。 */
    items: Vec<Binding<String>>,
    /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
    font_size: f32,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 绑定从列表顶部量起的滚动距离，单位为逻辑像素。 */
    bind_offset: impl Into<Signal<f32>>,
    /** 设置是否绘制外框，适合相邻视口共用一条分隔线。 */
    frame: bool,
});

impl Builder<'_, MinecraftScrollView> {
    /** 设置滚动子控件间的纵向间距，单位为逻辑像素。 */
    pub fn gap(mut self, gap: f32) -> Self {
        self.child_content().gap = gap;
        self
    }

    /** 滚动真实子控件。子内容取代文字行，保留各自的焦点和事件。 */
    pub fn content(mut self, compose: impl FnOnce(&mut Ui)) -> Self {
        compose(self.child_content().ui.get_or_insert_with(Ui::new));
        self
    }
}

control_properties!(MinecraftVirtualScroll {
    /** 可选保存最近若干行的轻量值，默认卸载后即释放。 */
    retain_state:usize,
    /** 共享滚动位置，支持按键或行号定位。 */
    controller: &minecraftui_runtime::ScrollController,
    /** 以实测值修正未知高度。 */
    estimated_item_size: f32,
    /** 使用预先已知的每项高度。 */
    item_size_by: impl Fn(usize)->f32+'static,
    /** 控制滚动条显示方式。 */
    scrollbar: crate::MinecraftScrollbarMode,
    /** 覆盖内容或预留滚动条宽度。 */
    scrollbar_placement: crate::MinecraftScrollbarPlacement,
    /** 视口两侧额外挂载的条目数。 */
    overscan: usize,
    /** 业务键在本列表中必须唯一，排序和插入后可保留锚点。 */
    item_key: impl Fn(usize) -> String + 'static,
    /** 只需要像素偏移时，可直接绑定信号。 */
    bind_offset: impl Into<Signal<f32>>,
    /** 禁用来自用户的滚动输入。 */
    disabled: impl Into<Binding<bool>>,
});

control_properties!(MinecraftSpacer {
    /** 设置多个子节点之间的纵向间距。 */
    gap: f32,
});

content_methods!(MinecraftSpacer {
    /** 向空白区域中声明可选子控件。 */
    content,
});

control_properties!(MinecraftContainer {
    /** 使用父容器分配的全部宽度。 */
    fluid: bool,
    /** 绑定视口逻辑宽度，供非全宽容器选择断点。 */
    viewport_width: impl Into<Binding<f32>>,
    /** 设置容器内相邻子节点的垂直间距。 */
    gap: f32,
});

content_methods!(MinecraftContainer {
    /** 声明在容器内容区垂直排列的子节点。 */
    content,
});

control_properties!(MinecraftGridRow {
    /** 将列内容之间的间距从 24 缩减到 8 逻辑像素。 */
    dense: bool,
    /** 移除列内的栅格间距，优先于紧凑模式。 */
    no_gutters: bool,
    /** 设置选取断点的视口宽度，默认也用作整行分配宽度。 */
    viewport_width: impl Into<Binding<f32>>,
    /** 设置行所在区域的实际逻辑宽度。 */
    available_width: impl Into<Binding<f32>>,
    /** 设置基础主轴排列方式。 */
    justify: MinecraftGridJustify,
});

content_methods!(MinecraftGridRow {
    /** 追加一行普通节点。 */
    content,
});

impl Builder<'_, MinecraftGridRow> {
    /** 设置指定断点的主轴排列方式。 */
    pub fn justify_at(
        self,
        breakpoint: MinecraftGridBreakpoint,
        justify: MinecraftGridJustify,
    ) -> Self {
        self.configure(|row| row.justify_at(breakpoint, justify))
    }

    /** 追加响应式栅格列，闭包中可直接复用现有的组合函数。 */
    #[track_caller]
    pub fn column(
        mut self,
        column: MinecraftGridColumn,
        compose: impl Fn(&mut Ui) + 'static,
    ) -> Self {
        self.properties()
            .push_column(column.content(named_content(compose)));
        self
    }
}

control_properties!(MinecraftGridColumn {
    /** 设置基础列宽，取值为 1 至 12。 */
    cols: u8,
    /** 设置基础左偏移的列数。 */
    offset: u8,
    /** 设置基础排列顺序。 */
    order: i8,
    /** 设置列内子节点间距，单位为逻辑像素。 */
    gap: f32,
    /** 从指定断点开始与其他等宽列均分剩余空间。 */
    equal_width_at: MinecraftGridBreakpoint,
});

content_methods!(MinecraftGridColumn {
    /** 声明列内按纵向排列的子内容。 */
    content,
});

impl Builder<'_, MinecraftGridColumn> {
    /** 设置指定断点及以上的列宽，直到更高断点覆盖。 */
    pub fn cols_at(self, breakpoint: MinecraftGridBreakpoint, cols: u8) -> Self {
        self.configure(|column| column.cols_at(breakpoint, cols))
    }

    /** 设置断点左偏移。 */
    pub fn offset_at(self, breakpoint: MinecraftGridBreakpoint, cols: u8) -> Self {
        self.configure(|column| column.offset_at(breakpoint, cols))
    }

    /** 设置指定断点的排列顺序。 */
    pub fn order_at(self, breakpoint: MinecraftGridBreakpoint, order: i8) -> Self {
        self.configure(|column| column.order_at(breakpoint, order))
    }
}
