/*! 菜单、提示和模态层的声明式入口。 */
use super::*;

impl Ui {
    /** 声明菜单。在触发控件旁打开与当前场景相关的操作列表。 */
    #[track_caller]
    pub fn menu(&mut self) -> Builder<'_, MinecraftMenu> {
        let id = self.identity("menu");
        self.component_with_identity(id, MinecraftMenu::default())
    }

    /** 声明悬停提示。在鼠标悬停或键盘聚焦时，在目标附近显示简短说明。 */
    #[track_caller]
    pub fn tooltip(
        &mut self,
        content: impl Into<Binding<String>>,
    ) -> Builder<'_, MinecraftTooltip> {
        let id = self.identity("tooltip");
        self.component_with_identity(id, MinecraftTooltip::new(content))
    }

    /** 声明浮层。在当前界面上方显示浮动区域，同时可添加遮罩。 */
    #[track_caller]
    pub fn overlay(&mut self) -> Builder<'_, MinecraftOverlay> {
        let id = self.identity("overlay");
        self.component_with_identity(id, MinecraftOverlay::unbound())
    }

    /** 声明对话框。用模态界面显示提示或承载简短任务。 */
    #[track_caller]
    pub fn dialog(&mut self) -> Builder<'_, MinecraftDialog> {
        let id = self.identity("dialog");
        self.component_with_identity(id, MinecraftDialog::unbound())
    }

    /** 声明确认对话框。在执行操作前要求用户明确确认。 */
    #[track_caller]
    pub fn confirm(&mut self) -> Builder<'_, MinecraftConfirm> {
        let id = self.identity("confirm");
        self.component_with_identity(id, MinecraftConfirm::unbound())
    }
}

control_properties!(MinecraftMenu {
    /** 将可见状态与调用者提供的布尔信号双向绑定。 */
    bind_open: impl Into<Signal<bool>>,
    /** 设置菜单项图标的默认边长。 */
    icon_size: f32,
    /** 设置面向用户的标签文案。 */
    label: impl Into<Binding<String>>,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 追加一个菜单项。 */
    item: MinecraftMenuItem,
    /** 提供按显示顺序排列的条目。 */
    items: Vec<MinecraftMenuItem>,
    /** 指定菜单打开时的位置。 */
    location: FloatingPosition,
    /** 设置菜单外投影级别。 */
    elevation: u8,
    /** 点击菜单内容后关闭菜单。 */
    close_on_content_click: bool,
});

impl Builder<'_, MinecraftMenu> {
    /** 指定菜单弹出区域的宽度。 */
    pub fn menu_width(self, width: f32) -> Self {
        self.configure(|menu| menu.width(width))
    }

    /** 声明负责触发和定位浮层的控件。 */
    pub fn trigger_content(self, compose: impl Fn(&mut Ui, Signal<bool>) + 'static) -> Self {
        self.configure(|menu| {
            menu.trigger(move |open| {
                let mut ui = Ui::new();
                compose(&mut ui, open);
                Node::column("trigger", Layout::default(), 0.0, ui.into_nodes())
            })
        })
    }
}

control_properties!(MinecraftTooltip {
    /** 允许指针悬停触发提示。 */
    show_on_hover: bool,
    /** 允许键盘焦点触发提示。 */
    show_on_focus: bool,
    /** 传入 None 禁用触摸长按，默认阈值为 500 ms。 */
    long_press_delay: Option<u64>,
    /** 禁用后保留布局，阻止用户操作。 */
    disabled: impl Into<Binding<bool>>,
    /** 指定提示相对锚点的首选方向。 */
    placement: MinecraftTooltipPlacement,
    /** 延迟单位为毫秒，指针在等待期间离开时取消。 */
    delay: u64,
    /** 设置提示浮层外投影级别。 */
    elevation: u8,
});

impl Builder<'_, MinecraftTooltip> {
    /** 声明负责触发和定位浮层的控件。 */
    pub fn trigger_content(self, compose: impl Fn(&mut Ui) + 'static) -> Self {
        let children = named_content(compose);
        self.configure(|tooltip| {
            tooltip.trigger(move || Node::column("trigger", Layout::default(), 0.0, children()))
        })
    }

    /** 使用自定义子节点代替提示文字。 */
    pub fn popup_content(self, width: f32, compose: impl Fn(&mut Ui) + 'static) -> Self {
        self.configure(|tooltip| tooltip.popup_content(width, named_content(compose)))
    }
}

control_properties!(MinecraftOverlay {
    /** 将可见状态与调用者提供的布尔信号双向绑定。 */
    bind_open: impl Into<Signal<bool>>,
    /** 局部预览使用显式逻辑尺寸。普通页面自动跟随窗口。 */
    viewport: impl Into<Binding<(f32, f32)>>,
    /** 设置相对父容器的停靠位置。 */
    location: MinecraftOverlayLocation,
    /** 设置遮罩外观。 */
    scrim: u32,
    /** 阻止覆盖范围内的输入穿透至底层界面。 */
    modal: bool,
    /** 点击遮罩时发起关闭请求。 */
    close_on_overlay: bool,
    /** 按下 Escape 时发起关闭请求。 */
    close_on_escape: bool,
    /** 接收关闭通知。 */
    on_close: impl FnMut() + 'static,
});

content_methods!(MinecraftOverlay {
    /** 声明覆盖层下方的页面内容。 */
    base,
    /** 用普通组合函数声明内部内容。 */
    content,
});

impl Builder<'_, MinecraftOverlay> {
    /** 限定内容表面的宽高，遮罩仍覆盖宿主范围。 */
    pub fn surface_size(self, width: f32, height: f32) -> Self {
        self.configure(|overlay| overlay.surface_size(width, height))
    }
}

control_properties!(MinecraftDialog {
    /** 直接绑定外部打开状态，不复制当前值。 */
    bind_open: impl Into<Signal<bool>>,
    /** 本轮编辑会话实际离开后通知一次。 */
    on_closed: impl FnMut(crate::MinecraftDialogCloseReason) + 'static,
    /** 为预览等局部宿主显式覆盖视口。 */
    viewport: impl Into<Binding<(f32, f32)>>,
    /** 正文默认自动滚动。 */
    scroll_mode: crate::MinecraftDialogScrollMode,
    /** 控制操作区直接子项的排列。 */
    stack_actions: impl Into<Binding<bool>>,
    /** 设置标题栏文字。 */
    title: impl Into<Binding<String>>,
    /** 设置默认正文，存在自定义正文时优先使用子组件。 */
    text: impl Into<Binding<String>>,
    /** 持久对话框忽略遮罩点击和 Escape。 */
    persistent: bool,
    /** 允许点击遮罩关闭。 */
    close_on_overlay: bool,
    /** 允许按 Escape 关闭。 */
    close_on_escape: bool,
    /** 设置正文中相邻组件的纵向间距。 */
    body_gap: f32,
    /** 在 `Auto` 模式下共享正文滚动位置，例如在再次打开前将其重置。 */
    bind_body_offset: impl Into<Signal<f32>>,
    /** 设置操作区高度。 */
    action_height: f32,
    /** 在正文和操作区之间绘制分割线。 */
    footer_divider: bool,
    /** 让操作区使用与标题栏相同的底色和矩阵边线。 */
    footer_bevel: bool,
    /** 设置对话框外投影级别。 */
    elevation: u8,
    /** 用户使用标题关闭按钮、操作区关闭句柄、遮罩或 Escape 关闭时调用。 */
    on_dismiss: impl FnMut() + 'static,
    /** 遮罩点击或 Escape 关闭时，在通用关闭回调之后调用。 */
    on_close: impl FnMut() + 'static,
    /** 使用整个可用视口布局弹窗。 */
    fullscreen: impl Into<Binding<bool>>,
    /** 在内容起始端显示指定图标。 */
    leading_icon: impl Into<Binding<String>>,
    /** 控制标题栏关闭按钮。 */
    show_close_button: impl Into<Binding<bool>>,
    /** 设置标题区域内边距。 */
    header_padding: impl Into<Insets>,
    /** 设置正文与对话框内缘之间的距离。 */
    content_padding: impl Into<Insets>,
    /** 自定义操作区内边距，默认四边均为 16 逻辑像素。 */
    actions_padding: impl Into<Insets>,
    /** 设置操作按钮在操作区域内的对齐方式。 */
    actions_alignment: minecraftui_runtime::MainAxisAlignment,
    /** 返回 false 时保留对话框和当前焦点，不执行关闭回调。 */
    on_close_request: impl FnMut(crate::MinecraftDialogCloseReason)->bool + 'static,
});

content_methods!(MinecraftDialog {
    /** 使用整棵自定义布局，默认自动测量并在超过视口时滚动。 */
    show,
    /** 声明用于替换标题文字的子树。 */
    title_content,
    /** 声明对话框后方的页面。 */
    base,
    /** 声明自定义正文。 */
    content,
});

impl Builder<'_, MinecraftDialog> {
    /** 设置对话框面板的首选尺寸，浮层视口仍由构造时的绑定决定。 */
    pub fn surface_size(self, width: f32, height: f32) -> Self {
        self.configure(|dialog| dialog.width(width).height(height))
    }

    /** 声明底部动作，并向动作提供关闭当前对话框的句柄。 */
    pub fn actions(self, compose: impl Fn(MinecraftDialogActions, &mut Ui) + 'static) -> Self {
        self.configure(|dialog| {
            dialog.actions(move |actions| {
                let mut ui = Ui::new();
                compose(actions, &mut ui);
                ui.into_nodes()
            })
        })
    }
}

control_properties!(MinecraftConfirm {
    /** 显示标题栏右侧的关闭按钮。 */
    show_close_button: impl Into<Binding<bool>>,
    /** 关联当前确认会话的打开信号。 */
    bind_open: impl Into<Signal<bool>>,
    /** 局部预览可使用显式尺寸。 */
    viewport: impl Into<Binding<(f32, f32)>>,
    /** 所有用户请求先检查，拒绝后不会执行确认或取消回调。 */
    on_close_request: impl FnMut(crate::MinecraftDialogCloseReason) -> bool + 'static,
    /** 只在本轮确认会话退出时发送一次。 */
    on_closed: impl FnMut(crate::MinecraftDialogCloseReason) + 'static,
    /** 设置窗口标题，支持语言绑定。 */
    title: impl Into<Binding<String>>,
    /** 设置确认按钮文案。 */
    confirm_text: impl Into<Binding<String>>,
    /** 设置取消按钮文案。 */
    cancel_text: impl Into<Binding<String>>,
    /** 危险操作使用红色确认按钮。 */
    danger: impl Into<Binding<bool>>,
    /** 强制纵排或横排。 */
    stack_actions: impl Into<Binding<bool>>,
    /** 设置确认框外投影级别。 */
    elevation: u8,
    /** 在用户选择确认时触发。 */
    on_confirm: impl FnMut() + 'static,
    /** 用户点击取消、标题栏关闭或按 Escape 时触发一次。 */
    on_cancel: impl FnMut() + 'static,
    /** 用户按 Escape 关闭时触发对话框的关闭事件。 */
    on_close: impl FnMut() + 'static,
});

content_methods!(MinecraftConfirm {
    /** 声明确认框后方的页面内容。 */
    base,
    /** 声明说明和预览等正文内容。 */
    content,
});

impl Builder<'_, MinecraftConfirm> {
    /** 限定内容表面的宽高，遮罩仍覆盖宿主范围。 */
    pub fn surface_size(self, width: f32, height: f32) -> Self {
        self.configure(|confirm| confirm.width(width).height(height))
    }
}
