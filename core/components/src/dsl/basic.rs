/*! 基础交互、标签和分隔线的声明式入口。 */
use super::*;

impl Ui {
    /** 声明按钮。触发一次操作，带有 Ore UI 按压反馈，也可展示自定义内容。 */
    #[track_caller]
    pub fn button(&mut self, label: impl Into<Binding<String>>) -> Builder<'_, MinecraftButton> {
        let id = self.identity("button");
        self.builder(
            id,
            MinecraftButton::new(label),
            |id, mut layout, button, composition| {
                if let Some((gap, children)) = composition.and_then(ChildContent::into_nodes) {
                    layout.padding.get_or_insert(6.0.into());
                    Node::component_with_children(id, layout, button.with_children(), gap, children)
                } else {
                    Node::component(id, layout, button)
                }
            },
        )
    }

    /** 声明一个可绑定布尔状态的开关。 */
    #[track_caller]
    pub fn switch(&mut self) -> Builder<'_, MinecraftSwitch> {
        let id = self.identity("switch");
        self.component_with_identity(id, MinecraftSwitch::new(""))
    }

    /** 声明滑块。默认范围为 0 到 100，未提供值时从最终范围下界开始。 */
    #[track_caller]
    pub fn slider(&mut self) -> Builder<'_, MinecraftSlider> {
        let id = self.identity("slider");
        self.component_with_identity(id, MinecraftSlider::new(0..=100))
    }

    /** 声明文本。显示纯文本，支持响应式文案、自动换行和自定义颜色。 */
    #[track_caller]
    pub fn text(&mut self, label: impl Into<Binding<String>>) -> Builder<'_, MinecraftText> {
        let id = self.identity("text");
        self.component_with_identity(id, MinecraftText::new(label))
    }

    /** 按片段声明富文本。普通字符串不会解析游戏控制码。 */
    #[track_caller]
    pub fn rich_text(
        &mut self,
        spans: impl Into<std::sync::Arc<[minecraftui_runtime::TextSpan]>>,
    ) -> Builder<'_, MinecraftText> {
        let id = self.identity("rich-text");
        self.component_with_identity(id, MinecraftText::rich(spans))
    }

    /** 声明徽标。在邻近内容旁显示数量、短状态或圆点。 */
    #[track_caller]
    pub fn badge(&mut self) -> Builder<'_, MinecraftBadge> {
        let id = self.identity("badge");
        self.component_with_identity(id, MinecraftBadge::new(""))
    }

    /** 声明标签块。表示可选中或移除的短标签和筛选条件。 */
    #[track_caller]
    pub fn chip(&mut self, label: impl Into<Binding<String>>) -> Builder<'_, MinecraftChip> {
        let id = self.identity("chip");
        self.component_with_identity(id, MinecraftChip::new(label))
    }

    /** 声明分隔线。在相邻界面区域之间绘制横向或纵向分隔线。 */
    #[track_caller]
    pub fn divider(&mut self) -> Builder<'_, MinecraftDivider> {
        let id = self.identity("divider");
        self.builder(id, MinecraftDivider::new(), |id, layout, divider, _| {
            divider.into_node(id, layout)
        })
    }

    /** 声明链接。用下划线文本表示导航、打开帮助等操作。 */
    #[track_caller]
    pub fn link(&mut self, label: impl Into<Binding<String>>) -> Builder<'_, MinecraftLink> {
        let id = self.identity("link");
        self.component_with_identity(id, MinecraftLink::new(label))
    }

    /** 一个图标构成的独立操作区域，默认使用轻量文本外观。 */
    #[track_caller]
    pub fn icon_button(&mut self) -> Builder<'_, crate::MinecraftIconButton> {
        let id = self.identity("icon_button");
        self.component_with_identity(id, crate::MinecraftIconButton::new())
            .size((40., 40.))
    }
}

control_properties!(MinecraftButton {
    /** 设置默认标签。 */
    text: impl Into<Binding<String>>,
    /** 设置默认标签的逻辑字号。 */
    font_size: f32,
    /** 用自定义 ARGB 面色生成悬停和按下颜色。 */
    color: impl Into<crate::Color>,
    /** 禁用时保留布局，停止接收焦点和激活。 */
    disabled: impl Into<Binding<bool>>,
    /** 选择按钮外观，普通按钮默认使用 Secondary。 */
    variant: crate::MinecraftButtonVariant,
    /** 设置文本在可用宽度内的对齐方式。 */
    text_align: minecraftui_runtime::LabelAlign,
    /** 在内容末尾显示指定图标。 */
    trailing_icon: impl Into<Binding<String>>,
    /** 设置图标和文字之间的间距。 */
    icon_gap: f32,
    /** 覆盖图标颜色。 */
    icon_color: impl Into<crate::Color>,
    /** 覆盖标签文字颜色。 */
    text_color: impl Into<crate::Color>,
    /** 设置加载状态。 */
    loading: impl Into<Binding<bool>>,
    /** 设置加载时显示的文案。 */
    loading_text: impl Into<Binding<String>>,
    /** 控制持续按住时是否重复触发。 */
    repeat: bool,
});

impl Builder<'_, MinecraftButton> {
    /** 用声明式视觉内容替代文字标签。焦点和激活都由按钮处理。 */
    pub fn content(mut self, compose: impl FnOnce(&mut Ui)) -> Self {
        compose(self.child_content().ui.get_or_insert_with(Ui::new));
        self
    }

    /** 声明与按钮文字一起居中的内置图标。 */
    pub fn icon(self, name: impl Into<Binding<String>>) -> Self {
        self.configure(|button| button.icon(name))
    }

    /** 设置按钮图标的逻辑边长。 */
    pub fn icon_size(self, size: f32) -> Self {
        self.configure(|button| button.icon_size(size))
    }

    /** 监听按钮激活并读取输入来源。 */
    pub fn on_activate(
        self,
        callback: impl FnMut(minecraftui_runtime::InputSource) + 'static,
    ) -> Self {
        self.configure(|button| button.on_activate(callback))
    }
}

impl Builder<'_, MinecraftSwitch> {
    /** 将原生开关作为整行操作的状态指示器。保留滑块、轨道标记和动画，只由外层处理输入及语义。 */
    pub fn indicator(self, checked: impl Into<Binding<bool>>) -> Self {
        self.checked(checked)
            .width(Length::Auto)
            .flex_shrink(0.)
            .frame(false)
            .decorative(true)
    }
}

control_properties!(MinecraftSwitch {
    /** 设置行内部可以隐藏面框，开关本身的图标和动画仍由控件绘制。 */
    frame: impl Into<crate::FrameMode>,
    /** 设置显示文案，可传入响应式绑定。 */
    text: impl Into<Binding<String>>,
    /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
    font_size: f32,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 只读时保留开关的显示状态，并阻止激活翻转。 */
    readonly: impl Into<Binding<bool>>,
    /** 双向绑定选中状态，可直接传入信号引用。 */
    bind_checked: impl Into<Signal<bool>>,
    /** 先写入绑定值，再通知应用开关已改变。 */
    on_change: impl FnMut(ValueChange<bool>) + 'static,
    /** 指定非受控实例首次挂载时是否选中。 */
    default_checked: bool,
    /** 从外部读取选中状态，用户提出的更改交由 on_change 处理。 */
    checked: impl Into<Binding<bool>>,
    /** 覆盖开关开启时的轨道配色。 */
    color: impl Into<crate::Color>,
    /** 替换轨道左半边的开启标记，滑块移至右侧时可见。 */
    checked_icon: impl Into<String>,
    /** 替换轨道右半边的关闭标记，滑块移至左侧时可见。 */
    unchecked_icon: impl Into<String>,
    /** 设置标签与指示器之间的逻辑间距。 */
    label_gap: f32,
    /** 指定标签显示在指示器的哪一侧。 */
    label_position: crate::MinecraftControlLabelPosition,
});

content_methods!(MinecraftSwitch {
    /** 用自定义内容替换默认标签，保留原控件的交互逻辑。 */
    label_content,
});

control_properties!(MinecraftSlider {
    /** 嵌入设置项时可只画轨道和滑块，沿用父级背景。 */
    frame: impl Into<crate::FrameMode>,
    /** 将值域分成等长区间，松手时吸附到最近的档位。 */
    segments: u8,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 只读时显示当前值，保持正常配色且禁止用户修改。 */
    readonly: impl Into<Binding<bool>>,
    /** 轨道竖直显示，最低值位于底部。 */
    vertical: bool,
    /** 设置填充段颜色，保留轨道的矩阵边缘。 */
    color: impl Into<crate::Color>,
    /** 普通信号只共享数值，整数信号按可表示范围和整点写回。 */
    bind_value: impl Into<crate::MinecraftSliderValue>,
    /** 指定非受控实例首次挂载时的初始值。 */
    default_value: f64,
    /** 由外部控制当前值，变更候选通过 on_change 交给调用方。 */
    value: impl Into<Binding<f64>>,
    /** 设置数值下界。 */
    min: f64,
    /** 设置数值上界。 */
    max: f64,
    /** 数值步长与 segments 互斥，以最后一次显式配置为准。 */
    step: f64,
    /** 设置轨道的逻辑高度。 */
    track_height: f32,
    /** 设置滑块的逻辑宽度和高度。 */
    thumb_size: (f32, f32),
    /** 额外的参考刻度只影响绘制，不限制可选值。 */
    tick_interval: f64,
    /** 在参考刻度或分段位置下方显示数值，默认隐藏。 */
    show_tick_labels: bool,
    /** 控制是否展示当前数值。 */
    show_value: bool,
    /** 在显示值末尾附加单位或说明。 */
    suffix: impl Into<String>,
    /** 限制显示的小数位数。 */
    precision: usize,
    /** 自定义数值到显示文本的转换。 */
    format_value: impl Fn(f64) -> String + 'static,
    /** 监听用户提出的值变更，受控模式由调用方决定是否采纳。 */
    on_change: impl FnMut(ValueChange<f64>) + 'static,
});

impl Builder<'_, MinecraftSlider> {
    /** 显式共享范围、步长和已提交值。绑定期间字段刻度始终优先于滑块的范围、步长及分段。 */
    pub fn bind_field(self, field: &IntField) -> Self {
        self.bind_value(MinecraftSliderValue::Field(field.clone()))
    }

    /** 设置数值闭区间。整数信号在可用整点不足两个时停用调节。 */
    pub fn range<T: Into<f64> + Copy>(self, range: RangeInclusive<T>) -> Self {
        self.configure(|slider| slider.range(range))
    }

    /** 注册滑块值提交回调。分段滑块在松手前只更新预览。 */
    pub fn on_commit(self, callback: impl FnMut(ValueChange<f64>) + 'static) -> Self {
        self.configure(|slider| slider.on_commit(callback))
    }
}

control_properties!(MinecraftText {
    /** 局部字体优先于上级通过 Ui::provide 提供的字体。 */
    font_family: minecraftui_runtime::FontFamily,
    /** 按语义预设字号、字重和颜色。 */
    typography: crate::Typography,
    /** 限制可见行数，溢出时应用指定的截断策略。 */
    max_lines: usize,
    /** 指定文字超出可用区域时的处理方式。 */
    overflow: minecraftui_runtime::TextOverflow,
    /** 设置文本在可用宽度内的对齐方式。 */
    text_align: minecraftui_runtime::LabelAlign,
    /** 指定文本字重。 */
    font_weight: minecraftui_runtime::FontWeight,
    /** 使用父布局分配的宽度自动断行，高度随内容增加。 */
    wrap: bool,
    /** 设置显示文案，可传入响应式绑定。 */
    text: impl Into<Binding<String>>,
    /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
    font_size: f32,
    /** 设置控件的颜色。 */
    color: impl Into<crate::Color>,
    /** 控制是否使用禁用状态的文字颜色。 */
    disabled: impl Into<Binding<bool>>,
});

control_properties!(MinecraftBadge {
    /** 设置显示文案，可传入响应式绑定。 */
    text: impl Into<Binding<String>>,
    /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
    font_size: f32,
    /** 设置控件的颜色。 */
    color: u32,
    /** 采用禁用状态的标记配色。 */
    disabled: impl Into<Binding<bool>>,
    /** 声明徽标所标记的文字。 */
    anchor: impl Into<Binding<String>>,
    /** 仅显示圆点提示，省略数字或文案。 */
    dot: bool,
    /** 将标记作为行内元素排列。 */
    inline: bool,
    /** 设置外投影级别。 */
    elevation: u8,
});

content_methods!(MinecraftBadge {
    /** 将徽标附着在自定义内容上。 */
    anchor_content,
});

control_properties!(MinecraftChip {
    /** 设置显示文案，可传入响应式绑定。 */
    text: impl Into<Binding<String>>,
    /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
    font_size: f32,
    /** 设置控件的颜色。 */
    color: u32,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 设置是否采用选中外观。 */
    selected: impl Into<Binding<bool>>,
    /** 控制是否显示关闭入口。 */
    closable: bool,
    /** 处理一次有效激活，回调携带输入来源。 */
    on_activate: impl FnMut(minecraftui_runtime::InputSource) + 'static,
    /** 登记移除回调并显示独立的移除按钮。 */
    on_close: impl FnMut() + 'static,
    /** 缩减内容使用的间距。 */
    compact: bool,
    /** 状态标签不抢占父行的指针和键盘操作，也不生成关闭按钮。 */
    display_only: bool,
});

control_properties!(MinecraftDivider {
    /** 设置启用时的分隔线颜色。 */
    color: u32,
    /** 按响应式状态切换禁用色。 */
    disabled: impl Into<Binding<bool>>,
    /** 启用竖线，在横向容器中分隔相邻控件。 */
    vertical: bool,
});

control_properties!(MinecraftLink {
    /** 设置显示文案，可传入响应式绑定。 */
    text: impl Into<Binding<String>>,
    /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
    font_size: f32,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 链接目的地由应用的回调决定。 */
    on_activate: impl FnMut(minecraftui_runtime::InputSource) + 'static,
});

control_properties!(MinecraftIconButton {
    /** 设置显示的图标。 */
    icon: impl Into<Binding<String>>,
    /** 设置图标的逻辑尺寸。 */
    icon_size: f32,
    /** 设置控件的颜色。 */
    color: impl Into<crate::Color>,
    /** 覆盖图标颜色。 */
    icon_color: impl Into<crate::Color>,
    /** 选择控件的视觉样式。 */
    variant: crate::MinecraftButtonVariant,
    /** 设置加载状态。 */
    loading: impl Into<Binding<bool>>,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 控制持续按住时是否重复触发。 */
    repeat: bool,
    /** 处理一次有效激活，回调携带输入来源。 */
    on_activate: impl FnMut(minecraftui_runtime::InputSource) + 'static,
});
