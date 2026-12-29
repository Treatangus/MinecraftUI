/*! 面板、卡片和分区的声明式入口。 */
use super::*;

impl Ui {
    /** 声明卡片。将相关信息和操作聚合为紧凑卡片。 */
    #[track_caller]
    pub fn card(&mut self) -> Builder<'_, MinecraftCard> {
        let id = self.identity("card");
        self.component_with_identity(id, MinecraftCard::new())
    }

    /** 声明设置分区。把一组设置放在共享标题与说明下。 */
    #[track_caller]
    pub fn section(&mut self) -> Builder<'_, MinecraftSection> {
        let id = self.identity("section");
        self.component_with_identity(id, MinecraftSection::new())
    }

    /** 声明标题栏。居中排列标题，并为左右两侧保留尺寸一致的操作区域。 */
    #[track_caller]
    pub fn header(&mut self) -> Builder<'_, MinecraftHeader> {
        let id = self.identity("header");
        self.builder(id, MinecraftHeader::new(), |id, layout, control, _| {
            control.into_node(id, layout)
        })
    }

    /** 声明折叠面板。从简短标题行展开相关详情。 */
    #[track_caller]
    pub fn expansion_panel(&mut self) -> Builder<'_, MinecraftExpansionPanel> {
        let id = self.identity("expansion_panel");
        self.component_with_identity(id, MinecraftExpansionPanel::new())
    }

    /** 声明折叠面板组。统一控制一组折叠面板的展开与收起规则。 */
    #[track_caller]
    pub fn expansion_panels(&mut self) -> Builder<'_, MinecraftExpansionPanels> {
        let id = self.identity("expansion_panels");
        self.component_with_identity(id, MinecraftExpansionPanels::new())
    }

    /** 声明卡片条目。在同一行组织标题、副标题和两侧的可选内容。 */
    #[track_caller]
    pub fn card_item(&mut self) -> Builder<'_, MinecraftCardItem> {
        let id = self.identity("card_item");
        self.component_with_identity(id, MinecraftCardItem::new())
    }

    /** 声明卡片标题。显示卡片或卡片条目的主标题。 */
    #[track_caller]
    pub fn card_title(&mut self) -> Builder<'_, MinecraftCardTitle> {
        let id = self.identity("card_title");
        self.component_with_identity(id, MinecraftCardTitle::new())
    }

    /** 声明卡片副标题。在卡片标题下方显示次要信息。 */
    #[track_caller]
    pub fn card_subtitle(&mut self) -> Builder<'_, MinecraftCardSubtitle> {
        let id = self.identity("card_subtitle");
        self.component_with_identity(id, MinecraftCardSubtitle::new())
    }

    /** 声明卡片正文。按卡片正文的间距展示说明文字或自定义内容。 */
    #[track_caller]
    pub fn card_text(&mut self) -> Builder<'_, MinecraftCardText> {
        let id = self.identity("card_text");
        self.component_with_identity(id, MinecraftCardText::new())
    }

    /** 声明卡片操作区。在独立的按钮行中排列卡片操作。 */
    #[track_caller]
    pub fn card_actions(&mut self) -> Builder<'_, MinecraftCardActions> {
        let id = self.identity("card_actions");
        self.component_with_identity(id, MinecraftCardActions::new())
    }

    /** 声明面板。将设置、内容和操作组合到带边框的 Ore UI 区域。 */
    #[track_caller]
    pub fn panel(&mut self) -> Builder<'_, MinecraftPanel> {
        let id = self.identity("panel");
        self.builder(id, MinecraftPanel::new(), |id, layout, panel, _| {
            panel.into_node(id, layout)
        })
    }
}

control_properties!(MinecraftSection {
    /** 设置标题文案。 */
    title: impl Into<Binding<String>>,
    /** 设置补充说明文案。 */
    description: impl Into<Binding<String>>,
    /** 设置相邻内容之间的逻辑间距。 */
    gap: f32,
    /** 设置控件内部的布局密度。 */
    density: crate::Density,
    /** 配置内容之间的分隔线。 */
    divider: crate::MinecraftListDivider,
    /** 设置标题区域内边距。 */
    header_padding: impl Into<Insets>,
    /** 设置正文区域的内边距。 */
    content_padding: impl Into<Insets>,
    /** 配置外框的绘制方式。 */
    frame: impl Into<crate::FrameMode>,
    /** 在内容起始端显示指定图标。 */
    leading_icon: impl Into<Binding<String>>,
});

content_methods!(MinecraftSection {
    /** 用普通组合函数声明内部内容。 */
    content,
    /** 自定义头部布局。 */
    header_content,
    /** 在操作区域声明按钮或其他控件。 */
    actions,
});

control_properties!(MinecraftHeader {
    /** 设置居中的响应式标题文案。 */
    title: impl Into<Binding<String>>,
    /** 同时设置两侧区域的宽度，保留标题居中。 */
    side_width: f32,
});

content_methods!(MinecraftHeader {
    /** 使用声明式节点代替默认标题。 */
    title_content,
    /** 声明左侧内容。 */
    left,
    /** 声明右侧内容。 */
    right,
});

control_properties!(MinecraftExpansionPanel {
    /** 设置固定或响应式标题文案。 */
    title: impl Into<Binding<String>>,
    /** 设置相邻正文子节点间的逻辑像素间距。 */
    gap: f32,
    /** 禁用面板标题的焦点和切换操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 保留标题焦点但禁止用户改变展开状态。 */
    readonly: impl Into<Binding<bool>>,
    /** 设置独立面板首次挂载时的展开值。 */
    default_open: bool,
    /** 绑定独立面板的展开值。 */
    bind_open: impl Into<Signal<bool>>,
    /** 用户成功切换展开状态后触发。 */
    on_change: impl FnMut(ValueChange<bool>) + 'static,
    /** 设置控件内部的布局密度。 */
    density: crate::Density,
    /** 配置外框的绘制方式。 */
    frame: impl Into<crate::FrameMode>,
    /** 设置标题区域的逻辑高度。 */
    header_height: f32,
    /** 设置正文区域的内边距。 */
    content_padding: impl Into<Insets>,
    /** 配置内容之间的分隔线。 */
    divider: bool,
    /** 设置补充说明文案。 */
    description: impl Into<Binding<String>>,
    /** 设置面板的简要说明。 */
    summary: impl Into<Binding<String>>,
    /** 在内容起始端显示指定图标。 */
    leading_icon: impl Into<Binding<String>>,
    /** 指定展开状态指示图标。 */
    expand_icon: impl Into<Binding<String>>,
    /** 从外部读取展开状态，展开请求由调用方处理。 */
    open: impl Into<Binding<bool>>,
});

content_methods!(MinecraftExpansionPanel {
    /** 用声明式显示内容替代默认标题。 */
    title_content,
    /** 声明展开时挂载的正文节点。 */
    content,
    /** 自定义内容起始端的布局。 */
    leading_content,
    /** 自定义内容末尾的布局。 */
    trailing_content,
    /** 在操作区域声明按钮或其他控件。 */
    actions,
});

impl Builder<'_, MinecraftExpansionPanel> {
    /** 便捷尾部图标操作。 */
    pub fn action_icon(
        self,
        icon: impl Into<Binding<String>>,
        handler: impl FnMut(minecraftui_runtime::InputSource) + 'static,
    ) -> Self {
        self.configure(|panel| panel.action_icon(icon, handler))
    }
}

control_properties!(MinecraftExpansionPanels {
    /** 控制未绑定面板组是否允许同时展开多个面板。 */
    multiple: bool,
    /** 保留至少一个展开项。 */
    mandatory: bool,
    /** 禁用全部面板标题，保留展开内容。 */
    disabled: impl Into<Binding<bool>>,
    /** 保持标题可获得焦点，禁止用户切换展开状态。 */
    readonly: impl Into<Binding<bool>>,
    /** 单选绑定。 */
    bind_open: impl Into<Signal<Option<MinecraftExpansionValue>>>,
    /** 多选绑定。 */
    bind_opens: impl Into<Signal<Vec<MinecraftExpansionValue>>>,
    /** 设置相邻面板的纵向间距，默认 4 逻辑像素。 */
    gap: f32,
    /** 在用户切换后通知应用展开值。 */
    on_change: impl FnMut(ValueChange<Vec<MinecraftExpansionValue>>) + 'static,
});

impl Builder<'_, MinecraftExpansionPanels> {
    /** 用唯一的业务值加入面板，切换时回传同一类型的值。 */
    pub fn panel(
        self,
        value: impl Into<MinecraftExpansionValue>,
        panel: MinecraftExpansionPanel,
    ) -> Self {
        self.configure(|group| group.panel(value, panel))
    }
}

control_properties!(MinecraftCard {
    /** 让整张卡片处理指针与键盘激活。 */
    clickable: bool,
    /** 阻止卡片激活，并切换卡片表面的禁用配色。 */
    disabled: impl Into<Binding<bool>>,
    /** 设置交给应用处理的链接目标。 */
    href: impl Into<Binding<String>>,
    /** 设置应用内的导航目标。 */
    to: impl Into<Binding<String>>,
    /** 成功激活卡片时触发一次。 */
    on_activate: impl FnMut(minecraftui_runtime::InputSource) + 'static,
    /** 链接卡片激活时，将声明的目标交给应用。 */
    on_navigate: impl FnMut(&str) + 'static,
    /** 使用标准标题样式显示固定或响应式文案。 */
    title_text: impl Into<Binding<String>>,
    /** 使用标准正文样式显示文字。 */
    body_text: impl Into<Binding<String>>,
    /** 设置相邻区域的纵向间距，单位为逻辑像素。 */
    gap: f32,
    /** 选择控件的视觉样式。 */
    variant: crate::MinecraftCardVariant,
    /** 配置外框的绘制方式。 */
    frame: impl Into<crate::FrameMode>,
    /** 使用标准副标题样式显示固定或响应式文案。 */
    description: impl Into<Binding<String>>,
});

content_methods!(MinecraftCard {
    /** 在卡片项的中央区域补充内容。 */
    item,
    /** 声明使用卡片正文内边距的内容区。 */
    text,
    /** 声明卡片底部的横向操作区。 */
    actions,
    /** 直接组合内容和独立的交互控件。 */
    content,
    /** 声明卡片项最左侧的内容。 */
    leading_content,
    /** 声明卡片项最右侧的内容。 */
    trailing_content,
    /** 声明卡片项的标题。 */
    title_content,
    /** 声明卡片项的副标题。 */
    supporting_content,
});

control_properties!(MinecraftCardItem {
    /** 显示使用默认样式的标题文案。 */
    title_text: impl Into<Binding<String>>,
    /** 显示使用默认样式的副标题文案。 */
    description: impl Into<Binding<String>>,
    /** 指定最左侧内容的布局宽度。 */
    prepend_width: f32,
    /** 指定最右侧内容的布局宽度。 */
    append_width: f32,
});

content_methods!(MinecraftCardItem {
    /** 向最左侧放置图标或其他内容，默认宽 32 逻辑像素。 */
    leading_content,
    /** 按标题样式组织中间列的标题内容。 */
    title_content,
    /** 按副标题样式组织中间列的副标题内容。 */
    supporting_content,
    /** 向最右侧放置角标或其他内容，默认宽 64 逻辑像素。 */
    trailing_content,
    /** 在标题和副标题之后排列额外内容。 */
    content,
});

control_properties!(MinecraftCardTitle {
    /** 设置固定或响应式标题文案。 */
    text: impl Into<Binding<String>>,
    /** 指定标题字号。 */
    font_size: f32,
});

content_methods!(MinecraftCardTitle {
    /** 使用声明式子内容替代默认文案。 */
    content,
});

control_properties!(MinecraftCardSubtitle {
    /** 设置固定或响应式副标题文案。 */
    text: impl Into<Binding<String>>,
    /** 指定副标题字号。 */
    font_size: f32,
});

content_methods!(MinecraftCardSubtitle {
    /** 使用声明式子内容替代默认文案。 */
    content,
});

control_properties!(MinecraftCardText {
    /** 设置固定或响应式正文。 */
    text: impl Into<Binding<String>>,
    /** 指定正文字号。 */
    font_size: f32,
    /** 正文是卡片的首个区域时，保留顶部内边距。 */
    leading: bool,
});

content_methods!(MinecraftCardText {
    /** 使用声明式子内容替代默认文案。 */
    content,
});

control_properties!(MinecraftCardActions {
    /** 操作区是卡片的首个区域时，保留顶部内边距。 */
    leading: bool,
});

content_methods!(MinecraftCardActions {
    /** 声明水平排列的操作控件。 */
    content,
});

control_properties!(MinecraftPanel {
    /** 声明默认头部标题。 */
    title: impl Into<Binding<String>>,
    /** 声明默认头部副标题。 */
    subtitle: impl Into<Binding<String>>,
    /** 为操作区指定逻辑像素宽度。 */
    actions_width: f32,
    /** 设置正文子节点间距，单位为逻辑像素。 */
    gap: f32,
    /** 设置独立滚动正文的高度，头部和底部保持在正文视口之外。 */
    body_height: f32,
});

content_methods!(MinecraftPanel {
    /** 自定义头部左侧的声明内容。 */
    header,
    /** 在头部右侧声明可交互的操作内容。 */
    actions,
    /** 声明正文子节点。 */
    content,
    /** 声明底部区域，可用于放置独立的操作控件。 */
    footer,
});
