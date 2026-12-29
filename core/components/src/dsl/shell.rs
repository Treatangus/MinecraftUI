/*! 应用外壳、抽屉和工具栏的声明式入口。 */
use super::*;

impl Ui {
    /** 为子树声明可继承的 Ore UI 主题。 */
    #[track_caller]
    pub fn oreui_theme(&mut self) -> Builder<'_, OreUiTheme> {
        let id = self.identity("oreui_theme");
        self.component_with_identity(id, OreUiTheme::new())
    }

    /** 声明应用容器。为应用提供外层背景和统一的内容范围。 */
    #[track_caller]
    pub fn app(&mut self) -> Builder<'_, MinecraftApp> {
        let id = self.identity("app");
        self.component_with_identity(id, MinecraftApp::new())
    }

    /** 声明应用布局。统筹应用栏、侧栏区域和可滚动的主区域。 */
    #[track_caller]
    pub fn layout(&mut self) -> Builder<'_, MinecraftLayout> {
        let id = self.identity("layout");
        self.component_with_identity(id, MinecraftLayout::new())
    }

    /** 声明主体区域。将主内容放到统一的边距或可滚动视口中。 */
    #[track_caller]
    pub fn main(&mut self) -> Builder<'_, MinecraftMain> {
        let id = self.identity("main");
        self.component_with_identity(id, MinecraftMain::new())
    }

    /** 声明应用栏。在应用顶部或底部展示标题和操作。 */
    #[track_caller]
    pub fn app_bar(&mut self) -> Builder<'_, MinecraftAppBar> {
        let id = self.identity("app_bar");
        self.builder(id, MinecraftAppBar::new(), |id, layout, control, _| {
            control.into_node(id, layout)
        })
    }

    /** 声明顶栏按钮。在顶栏展示带文字标题的紧凑操作，也可附加图标。 */
    #[track_caller]
    pub fn app_bar_button(&mut self) -> Builder<'_, MinecraftAppBarButton> {
        let id = self.identity("app_bar_button");
        self.builder(
            id,
            MinecraftAppBarButton::new(),
            |id, layout, control, _| control.into_node(id, layout),
        )
    }

    /** 声明顶栏图标按钮。在顶栏展示仅含图标的紧凑操作。 */
    #[track_caller]
    pub fn app_bar_icon(&mut self) -> Builder<'_, MinecraftAppBarIcon> {
        let id = self.identity("app_bar_icon");
        self.builder(id, MinecraftAppBarIcon::new(), |id, layout, control, _| {
            control.into_node(id, layout)
        })
    }

    /** 声明抽屉。在内容旁边或上方显示侧边区域，支持配置区域尺寸。 */
    #[track_caller]
    pub fn drawer(&mut self) -> Builder<'_, MinecraftDrawer> {
        let id = self.identity("drawer");
        self.component_with_identity(id, MinecraftDrawer::unbound())
    }
}

control_properties!(OreUiTheme {
    /** 标明当前主题的名称。 */
    name: impl Into<Binding<String>>,
    /** 局部覆盖主题颜色，未指定的角色继承外层值。 */
    colors: impl Into<Binding<MinecraftThemeColors>>,
});

content_methods!(OreUiTheme {
    /** 用普通组合函数声明内部内容。 */
    content,
});

control_properties!(MinecraftApp {
    /** 将应用背景设为固定颜色或响应式配色。 */
    background: impl Into<Binding<u32>>,
    /** 设置直接子节点的纵向间距。 */
    gap: f32,
});

content_methods!(MinecraftApp {
    /** 声明应用容器内的页面。 */
    content,
});

control_properties!(MinecraftLayout {
    /** 配置主内容的滚动条位置，侧区使用各自的滚动策略。 */
    scrollbar_placement: crate::MinecraftScrollbarPlacement,
    /** 设置左侧区域宽度，默认 220 逻辑像素。 */
    start_width: f32,
    /** 设置右侧区域宽度，默认 220 逻辑像素。 */
    end_width: f32,
    /** 固定顶部高度，未设置时采用子内容的自然高度。 */
    top_height: f32,
    /** 固定底部高度，未设置时采用子内容的自然高度。 */
    bottom_height: f32,
    /** 设置当前视口高度，主体使用扣除停靠区域后的空间独立滚动。 */
    viewport_height: impl Into<Binding<f32>>,
    /** 控制主内容滚动位置，侧区的滚动位置独立。 */
    bind_scroll_offset: impl Into<Signal<f32>>,
});

content_methods!(MinecraftLayout {
    /** 声明布局顶部的额外区域。 */
    top,
    /** 声明布局底部的额外区域。 */
    bottom,
    /** 声明主内容左侧的区域。 */
    start,
    /** 声明主内容右侧的区域。 */
    end,
    /** 声明中间主内容。 */
    content,
});

impl Builder<'_, MinecraftLayout> {
    /** 追加一条由布局管理的应用栏，多个应用栏按位置和顺序排列。 */
    #[track_caller]
    pub fn app_bar(mut self, bar: MinecraftAppBar) -> Self {
        self.properties().push_bar(bar);
        self
    }
}

control_properties!(MinecraftMain {
    /** 选择为滚动条保留位置，或让它覆盖在正文边缘。 */
    scrollbar_placement: crate::MinecraftScrollbarPlacement,
    /** 设置为覆盖式区域留出的边距。 */
    offsets: MinecraftLayoutOffsets,
    /** 设置正文的纵向间距。 */
    gap: f32,
    /** 将正文限制为独立滚动的视口。 */
    scroll_height: f32,
    /** 与外部导航共享主内容滚动位置。 */
    bind_scroll_offset: impl Into<Signal<f32>>,
});

content_methods!(MinecraftMain {
    /** 声明具有独立输入与焦点的页面内容。 */
    content,
});

control_properties!(MinecraftAppBar {
    /** 设置左侧响应式标题。 */
    title: impl Into<Binding<String>>,
    /** 设置由 `MinecraftLayout` 处理的停靠边。 */
    position: MinecraftAppBarPosition,
    /** 将该栏标记为固定停靠。 */
    fixed: bool,
    /** 设置多条应用栏在同一边的排序。 */
    order: i32,
    /** 设置前置操作区的宽度，默认等于应用栏的可用高度。 */
    leading_width: f32,
    /** 设置左侧额外操作区宽度，标题独立测量。 */
    left_width: f32,
    /** 设置右侧操作区宽度，默认 84 逻辑像素。 */
    right_width: f32,
    /** 设置标题在应用栏中的对齐方式。 */
    title_alignment: minecraftui_runtime::MainAxisAlignment,
    /** 指定导航按钮的图标。 */
    navigation_icon: impl Into<Binding<String>>,
    /** 响应导航按钮的激活。 */
    on_navigation: impl FnMut() + 'static,
    /** 配置内容之间的分隔线。 */
    divider: bool,
});

content_methods!(MinecraftAppBar {
    /** 在标题之后放置左侧操作。 */
    left,
    /** 声明应用栏中央内容。 */
    content,
    /** 在标题之前放置导航等前置操作。 */
    leading_content,
    /** 以自定义布局替换标题文本。 */
    title_content,
    /** 声明应用栏右侧操作。 */
    actions,
});

impl Builder<'_, MinecraftAppBar> {
    /** 有语义标签的次要操作在窄屏收进更多菜单，无需复制业务闭包。 */
    pub fn secondary_action(
        self,
        label: impl Into<Binding<String>>,
        icon: impl Into<Binding<String>>,
        handler: impl FnMut(minecraftui_runtime::InputSource) + 'static,
    ) -> Self {
        self.configure(|bar| bar.secondary_action(label, icon, handler))
    }
}

control_properties!(MinecraftAppBarButton {
    /** 设置图标边长，工具栏的首选宽度也按该尺寸计算。 */
    icon_size: f32,
    /** 设置按钮文字。 */
    text: impl Into<Binding<String>>,
    /** 按资源名称设置按钮前方的图标。 */
    icon: impl Into<Binding<String>>,
    /** 禁用后保留布局并停止输入和声音。 */
    disabled: impl Into<Binding<bool>>,
    /** 自定义按钮表面配色。 */
    color: impl Into<Binding<u32>>,
    /** 指针悬停或键盘聚焦时显示的提示。 */
    tip: impl Into<Binding<String>>,
    /** 注册成功激活后执行的回调。 */
    on_activate: impl FnMut(minecraftui_runtime::InputSource) + 'static,
});

content_methods!(MinecraftAppBarButton {
    /** 在按钮中声明额外的显示节点。 */
    content,
});

control_properties!(MinecraftAppBarIcon {
    /** 图标在工具栏操作区内等比居中，默认边长为 24。 */
    icon_size: f32,
    /** 按资源名设置图标。 */
    icon: impl Into<Binding<String>>,
    /** 禁用输入和点击音效。 */
    disabled: impl Into<Binding<bool>>,
    /** 指针悬停或键盘聚焦时显示的提示。 */
    tip: impl Into<Binding<String>>,
    /** 注册成功激活后执行的回调。 */
    on_activate: impl FnMut(minecraftui_runtime::InputSource) + 'static,
});

control_properties!(MinecraftDrawer {
    /** 将可见状态与调用者提供的布尔信号双向绑定。 */
    bind_open: impl Into<Signal<bool>>,
    /** 局部预览使用显式逻辑尺寸。普通页面自动跟随窗口。 */
    viewport: impl Into<Binding<(f32, f32)>>,
    /** 设置标题文案。 */
    title: impl Into<Binding<String>>,
    /** 设置关闭按钮的标签。 */
    close_label: impl Into<Binding<String>>,
    /** 设置抽屉沿展开方向占用的尺寸。 */
    drawer_size: f32,
    /** 设置相对父容器的停靠位置。 */
    location: MinecraftOverlayLocation,
    /** 选择临时覆盖、常驻或永久显示的抽屉。 */
    mode: MinecraftDrawerMode,
    /** 自定义持久抽屉改用模态布局的宽度阈值。 */
    collapse_below: f32,
    /** 点击遮罩时发起关闭请求。 */
    close_on_overlay: bool,
    /** 按下 Escape 时发起关闭请求。 */
    close_on_escape: bool,
    /** 绑定内容区滚动位置，关闭或改变抽屉样式后可以继续使用。 */
    bind_scroll_offset: impl Into<Signal<f32>>,
    /** 接收关闭通知。 */
    on_close: impl FnMut() + 'static,
});

content_methods!(MinecraftDrawer {
    /** 声明覆盖层下方的页面内容。 */
    base,
    /** 声明头部内容。 */
    header,
    /** 用普通组合函数声明内部内容。 */
    content,
    /** 声明底部内容。 */
    footer,
});
