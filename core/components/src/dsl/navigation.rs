/*! 导航、列表与分页的声明式入口。 */
use super::*;

impl Ui {
    /** 只挂载当前页，返回时恢复该条目显式保存的数据。根页面只在初始化时使用。 */
    #[track_caller]
    pub fn navigation<P: Clone + PartialEq + 'static>(
        &mut self,
        root: P,
        content: impl Fn(&mut Ui, P, Navigator<P>) + 'static,
    ) -> Builder<'_, impl Component> {
        let nav = self.remember(|| Navigator::new(root));
        self.navigation_with(&nav, content)
    }

    /** 使用应用持有的栈，适合标题栏、侧栏和页面共用一个导航句柄。 */
    #[track_caller]
    pub fn navigation_with<
        P: Clone + PartialEq + 'static,
        F: Fn(&mut Ui, P, Navigator<P>) + 'static,
    >(
        &mut self,
        navigator: &Navigator<P>,
        content: F,
    ) -> Builder<'_, impl Component + use<P, F>> {
        let nav = navigator.clone();
        let content = Rc::new(content);
        self.component(Navigation(move || {
            let content = content.clone();
            nav.page(move |route, nav| {
                let mut ui = Ui::new();
                content(&mut ui, route, nav);
                ui.into_nodes()
            })
        }))
    }

    /** 声明列表。纵向排列条目，可按需使用单选或多选。 */
    #[track_caller]
    pub fn list(&mut self) -> Builder<'_, MinecraftList> {
        let id = self.identity("list");
        self.component_with_identity(id, MinecraftList::new(Vec::new()))
    }

    /** 声明侧边栏。分组展示导航项，支持展开、紧凑图文、纯图标和独立滚动。 */
    #[track_caller]
    pub fn sidebar(&mut self) -> Builder<'_, MinecraftSidebar> {
        let id = self.identity("sidebar");
        self.component_with_identity(id, MinecraftSidebar::new())
    }

    /** 声明列表项。以文本及可选图标表示一个可导航或选择的列表行。 */
    #[track_caller]
    pub fn list_item(&mut self, value: impl Into<String>) -> Builder<'_, MinecraftListItem> {
        let id = self.identity("list_item");
        self.component_with_identity(id, MinecraftListItem::new(value, ""))
    }

    /** 声明面包屑。按上级位置到当前位置的顺序显示导航路径。 */
    #[track_caller]
    pub fn breadcrumbs(&mut self) -> Builder<'_, MinecraftBreadcrumbs> {
        let id = self.identity("breadcrumbs");
        self.component_with_identity(id, MinecraftBreadcrumbs::new(Vec::new()))
    }

    /** 声明分页。在页面序列中切换，并保持当前页号可见。 */
    #[track_caller]
    pub fn pagination(&mut self) -> Builder<'_, MinecraftPagination> {
        let id = self.identity("pagination");
        self.component_with_identity(id, MinecraftPagination::new())
    }

    /** 声明选项卡。通过水平或垂直选项卡栏在相关视图之间切换。 */
    #[track_caller]
    pub fn tabs(&mut self) -> Builder<'_, MinecraftTabs> {
        let id = self.identity("tabs");
        self.component_with_identity(id, MinecraftTabs::new(Vec::new()))
    }

    /** 声明按钮选项卡。使用 Ore UI 按钮样式的选项卡切换视图。 */
    #[track_caller]
    pub fn button_tabs(&mut self) -> Builder<'_, MinecraftButtonTabs> {
        let id = self.identity("button_tabs");
        self.component_with_identity(id, MinecraftButtonTabs::new(Vec::new()))
    }

    /** 声明步骤导航。展示表单或引导流程的各个步骤。 */
    #[track_caller]
    pub fn stepper(&mut self) -> Builder<'_, MinecraftStepper> {
        let id = self.identity("stepper");
        self.component_with_identity(id, MinecraftStepper::new())
    }
}

/** 栈顶变化只重建本边界，旧页的生命周期随子树结束。 */
struct Navigation<F>(/** 构造当前页面。 */ F);

impl<F: Fn() -> Node + 'static> Component for Navigation<F> {
    /** 让当前条目获得独立键和作用域。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(Rect::new(0.)).with_children(0., vec![(self.0)()])
    }
}

control_properties!(MinecraftList {
    /** 在指定高度的列表内按需挂载。 */
    virtualized: &minecraftui_runtime::ScrollController,
    /** 列表项左右图标的默认边长，条目可单独覆盖。 */
    icon_size: f32,
    /** 选择外观预设。 */
    style: crate::MinecraftListStyle,
    /** 配置内容之间的分隔线。 */
    divider: crate::MinecraftListDivider,
    /** 提供按显示顺序排列的条目。 */
    items: Vec<MinecraftListItem>,
    /** 指定列表的选择模式。 */
    mode: MinecraftListMode,
    /** 只显示有主图标的列表项图标，并在悬停或键盘聚焦时显示名称。 */
    compact: bool,
    /** 设置选中项的视觉反馈方式。 */
    selection_style: MinecraftListSelectionStyle,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 普通列表和重复选择不会产生值变化。 */
    on_change: impl FnMut(MinecraftListEvent) + 'static,
    /** 设置控件内部的布局密度。 */
    density: crate::Density,
    /** 设置列表项的逻辑高度。 */
    item_height: f32,
    /** 配置单个条目的内边距。 */
    item_padding: impl Into<Insets>,
    /** 设置相邻条目之间的间距。 */
    item_gap: f32,
    /** 选择单选或多选标记的位置。 */
    indicator_position: crate::MinecraftIndicatorPosition,
    /** 单选模式下控制左侧指示器是否显示。 */
    show_indicator: bool,
    /** 双向绑定选中值，写入时保留原信号身份。 */
    bind_selection: impl Into<crate::MinecraftListSelectionBinding>,
    /** 指定非受控实例首次挂载时的选中值。 */
    default_selection: Option<String>,
    /** 从外部读取当前选择，用户操作不会改写传入值。 */
    selection: impl Into<Binding<Option<String>>>,
    /** 接收激活项的业务值和输入来源。 */
    on_activate: impl FnMut(MinecraftListEvent) + 'static,
});

control_properties!(MinecraftSidebar {
    /** 同时约束展开和折叠状态的导航图标及选中轨迹。 */
    icon_size: f32,
    /** 选择外观预设。 */
    style: crate::MinecraftListStyle,
    /** 声明位于各分组之前的导航项。 */
    items: Vec<MinecraftListItem>,
    /** 分组键、条目选择值均需在侧栏内唯一。 */
    groups: Vec<MinecraftSidebarGroup>,
    /** 切换选中项时，在主图标边缘播放白色轨迹。 */
    icon_selection_trail: bool,
    /** 紧凑模式使用固定方形条目，并通过提示浮层显示名称。 */
    compact: impl Into<Binding<bool>>,
    /** 收起时在图标下方显示单行名称，完整名称仍用于悬停提示与无障碍朗读。 */
    compact_labels: impl Into<Binding<bool>>,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 设置选中项的视觉样式。 */
    selection_style: MinecraftListSelectionStyle,
    /** 双向绑定选中值，写入时保留原信号身份。 */
    bind_selection: impl Into<Signal<String>>,
    /** 限制侧栏高度并启用独立滚动。 */
    viewport_height: impl Into<Binding<f32>>,
    /** 将滚动偏移与外部信号同步。 */
    bind_scroll_offset: impl Into<Signal<f32>>,
    /** 仅在选择实际改变时通知应用。 */
    on_change: impl FnMut(MinecraftListEvent) + 'static,
    /** 重复激活同一页面时仍通知应用，适合收起移动端的临时导航。 */
    on_activate: impl FnMut(MinecraftListEvent) + 'static,
    /** 设置控件内部的布局密度。 */
    density: crate::Density,
    /** 选择侧栏项目的展示模式。 */
    display_mode: impl Into<Binding<crate::MinecraftSidebarDisplayMode>>,
});

content_methods!(MinecraftSidebar {
    /** 自定义头部布局。 */
    header_content,
    /** 自定义底部布局。 */
    footer_content,
});

control_properties!(MinecraftListItem {
    /** 左右图标共用该边长，独立声明优先于所属列表或侧栏。 */
    icon_size: f32,
    /** 单独指定行表面时覆盖列表的默认值。 */
    style: crate::MinecraftListStyle,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 仅控制悬浮、按下和焦点视觉反馈。 */
    interactive: bool,
    /** 将主图标或左侧内容居中显示。 */
    compact: bool,
    /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
    font_size: f32,
    /** 设置列表项的主标题。 */
    title: impl Into<Binding<String>>,
    /** 设置补充说明文案。 */
    description: impl Into<Binding<String>>,
    /** 设置展开行的初始状态，默认收起。 */
    default_expanded: bool,
    /** 双向绑定展开状态。 */
    bind_expanded: impl Into<Signal<bool>>,
    /** 在内容起始端显示指定图标。 */
    leading_icon: impl Into<Binding<String>>,
    /** 在内容末尾显示指定图标。 */
    trailing_icon: impl Into<Binding<String>>,
    /** 设置控件内部的布局密度。 */
    density: crate::Density,
    /** 处理一次有效激活，回调携带输入来源。 */
    on_activate: impl FnMut(minecraftui_runtime::InputSource) + 'static,
});

impl Builder<'_, MinecraftListItem> {
    /** 设置显示的图标。 */
    pub fn icon(self, set: MinecraftIconSet, name: impl Into<Binding<String>>) -> Self {
        self.configure(|item| item.icon(set, name))
    }

    /** 在列表项末尾显示图标。 */
    pub fn icon_right(self, set: MinecraftIconSet, name: impl Into<Binding<String>>) -> Self {
        self.configure(|item| item.icon_right(set, name))
    }

    /** 自定义内容起始端的布局。 */
    pub fn leading_content(self, width: f32, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.configure(|item| item.leading_content(width, compose))
    }

    /** 自定义内容末尾的布局。 */
    pub fn trailing_content(self, width: f32, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.configure(|item| item.trailing_content(width, compose))
    }

    /** 自定义主内容，label 仍作为列表项的语义名称。 */
    pub fn content(self, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.configure(|item| item.content(compose))
    }

    /** 在主行下方放置通栏控件。 */
    pub fn footer_content(self, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.configure(|item| item.footer_content(compose))
    }

    /** 将这一行用作可展开的标题，下方内容独立响应交互。 */
    pub fn expanded_content(self, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.configure(|item| item.expanded_content(compose))
    }
}

/** 传入列表的条目和独立条目使用相同的组合写法。 */
impl MinecraftListItem {
    /** 自定义内容起始端的布局。 */
    pub fn leading_content(self, width: f32, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.leading_nodes(width, list_content(compose))
    }

    /** 自定义内容末尾的布局。 */
    pub fn trailing_content(self, width: f32, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.trailing_nodes(width, list_content(compose))
    }

    /** 用普通组合函数声明内部内容。 */
    pub fn content(self, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.main_nodes(list_content(compose))
    }

    /** 自定义底部布局。 */
    pub fn footer_content(self, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.footer_nodes(list_content(compose))
    }

    /** 声明列表项展开时显示的内容。 */
    pub fn expanded_content(self, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.expanded_nodes(list_content(compose))
    }
}

/** 将列表的声明式内容组织成纵向节点。 */
fn list_content(compose: impl Fn(&mut Ui)) -> impl Fn() -> Node {
    let children = named_content(compose);
    move || Node::column("content", Layout::default(), 0.0, children())
}

control_properties!(MinecraftBreadcrumbs {
    /** 提供按显示顺序排列的条目。 */
    items: Vec<MinecraftBreadcrumbItem>,
    /** 配置内容之间的分隔线。 */
    divider: impl Into<Binding<String>>,
    /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
    font_size: f32,
    /** 设置相邻内容之间的逻辑间距。 */
    gap: f32,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
});

control_properties!(MinecraftTabs {
    /** 设置本组选项的默认图标边长。 */
    icon_size: f32,
    /** 提供按显示顺序排列的条目。 */
    items: Vec<MinecraftTabItem>,
    /** 选择标签栏的排列方向。 */
    direction: MinecraftTabsDirection,
    /** 选择焦点移到新标签时是否立即切换。 */
    activation: MinecraftTabActivation,
    /** 设置纵向选项栏宽度。 */
    nav_width: f32,
    /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
    font_size: f32,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 双向绑定选中值，写入时保留原信号身份。 */
    bind_selection: impl Into<Signal<String>>,
    /** 监听用户提出的值变更，受控模式由调用方决定是否采纳。 */
    on_change: impl FnMut(ValueChange<String>) + 'static,
    /** 设置标签宽度分配策略。 */
    width_mode: crate::MinecraftTabWidthMode,
    /** 设置标签图标相对文字的位置。 */
    icon_position: crate::MinecraftTabIconPosition,
    /** 设置相邻条目之间的间距。 */
    item_gap: f32,
    /** 配置单个条目的内边距。 */
    item_padding: f32,
    /** 允许标签过多时沿主轴滚动。 */
    scrollable: bool,
    /** 请求关闭对应标签，是否移除由调用方决定。 */
    on_close_request: impl FnMut(String) + 'static,
});

impl Builder<'_, MinecraftTabs> {
    /** 只为当前选中的值建立内容区，切换后旧面板随子树卸载。 */
    pub fn content(self, compose: impl Fn(&str, &mut Ui) + 'static) -> Self {
        self.configure(|tabs| tabs.content(tab_content(compose)))
    }
}

/** 根据当前选项值构建对应的标签页节点。 */
fn tab_content(compose: impl Fn(&str, &mut Ui)) -> impl Fn(&str) -> Vec<Node> {
    move |value| {
        let mut ui = Ui::new();
        compose(value, &mut ui);
        ui.into_nodes()
    }
}

control_properties!(MinecraftButtonTabs {
    /** 设置整组图标及其选中轨迹的默认边长。 */
    icon_size: f32,
    /** 提供按显示顺序排列的条目。 */
    items: Vec<MinecraftTabItem>,
    /** 设置标题文案。 */
    title: impl Into<Binding<String>>,
    /** 设置整组预设颜色。 */
    style: MinecraftButtonTabsStyle,
    /** 切换到带图标的选项时沿图标边缘播放白线动画，默认关闭。 */
    icon_selection_trail: bool,
    /** 选择焦点切换时的激活策略。 */
    activation: MinecraftTabActivation,
    /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
    font_size: f32,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 双向绑定选中值，写入时保留原信号身份。 */
    bind_selection: impl Into<Signal<String>>,
    /** 监听用户提出的值变更，受控模式由调用方决定是否采纳。 */
    on_change: impl FnMut(ValueChange<String>) + 'static,
});

impl Builder<'_, MinecraftButtonTabs> {
    /** 声明当前选项下方的内容，未绑定值时从第一个可用项开始。 */
    pub fn content(self, compose: impl Fn(&str, &mut Ui) + 'static) -> Self {
        self.configure(|tabs| tabs.content(tab_content(compose)))
    }
}

control_properties!(MinecraftPagination {
    /** 设置总页数。 */
    length: usize,
    /** 绑定从 1 开始的当前页。 */
    bind_page: impl Into<Signal<usize>>,
    /** 设置页码数量上限，省略号和翻页箭头不计入。 */
    total_visible: usize,
    /** 在上一页和下一页之外显示首页和末页按钮。 */
    show_first_last: bool,
    /** 禁用所有分页按钮及键盘操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 按从右向左的阅读顺序排列按钮并反转方向键。 */
    rtl: bool,
    /** 设置当前分配的逻辑宽度，用于窄区域中的按钮换行。 */
    available_width: impl Into<Binding<f32>>,
    /** 在用户选择不同页面后触发。 */
    on_change: impl FnMut(ValueChange<usize>) + 'static,
});

control_properties!(MinecraftStepper {
    /** 设置步骤及其显示顺序。 */
    items: Vec<MinecraftStepperItem>,
    /** 绑定选中步骤的业务 ID，`None` 表示没有选中项。 */
    bind_step: impl Into<Signal<Option<MinecraftStepperValue>>>,
    /** 限制用户跳转至当前步、已完成步或下一步。 */
    linear: bool,
    /** 禁用整个步骤条的选择与导航。 */
    disabled: impl Into<Binding<bool>>,
    /** 设置分配的宽度，步骤在狭窄区域按最小宽度换行。 */
    available_width: impl Into<Binding<f32>>,
    /** 配置可选步骤提示，支持语言绑定。 */
    optional_label: impl Into<Binding<String>>,
    /** 配置默认上一项按钮文案。 */
    previous_label: impl Into<Binding<String>>,
    /** 配置默认下一项按钮文案。 */
    next_label: impl Into<Binding<String>>,
    /** 注册用户选步后的事件。 */
    on_change: impl FnMut(ValueChange<Option<MinecraftStepperValue>>) + 'static,
});

impl Builder<'_, MinecraftStepper> {
    /** 按当前步骤声明正文，保留步骤自身的交互和样式。 */
    pub fn content(
        self,
        compose: impl Fn(&MinecraftStepperItem, usize, &mut Ui) + 'static,
    ) -> Self {
        self.configure(|stepper| {
            stepper.content(move |item, index| {
                let mut ui = Ui::new();
                compose(item, index, &mut ui);
                ui.into_nodes()
            })
        })
    }
}
