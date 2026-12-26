/*! 进度、消息和反馈的声明式入口。 */
use super::*;

impl Ui {
    /** 声明通知宿主。在界面顶部集中显示通知队列中的消息。 */
    #[track_caller]
    pub fn pop_host(&mut self, queue: MinecraftPopQueue) -> Builder<'_, MinecraftPopHost> {
        let id = self.identity("pop_host");
        self.component_with_identity(id, MinecraftPopHost::new(queue))
    }

    /** 声明临时消息条。显示短暂的状态消息，可附带撤销等操作。 */
    #[track_caller]
    pub fn snackbar(&mut self, text: impl Into<Binding<String>>) -> Builder<'_, MinecraftSnackbar> {
        let id = self.identity("snackbar");
        self.component_with_identity(id, MinecraftSnackbar::notice(text))
    }

    /** 声明加载遮罩。操作进行期间在当前界面上叠加遮罩，并阻止背景交互。 */
    #[track_caller]
    pub fn loading_mask(&mut self) -> Builder<'_, MinecraftLoadingMask> {
        let id = self.identity("loading_mask");
        self.component_with_identity(id, MinecraftLoadingMask::unbound())
    }

    /** 声明进度条。显示已完成工作的比例，也可表示总量未知的加载状态。 */
    #[track_caller]
    pub fn progress(&mut self) -> Builder<'_, MinecraftProgress> {
        let id = self.identity("progress");
        self.component_with_identity(id, MinecraftProgress::new())
    }

    /** 声明加载指示器。用小型动画图标表示正在进行的操作。 */
    #[track_caller]
    pub fn spinner(&mut self) -> Builder<'_, MinecraftSpinner> {
        let id = self.identity("spinner");
        self.component_with_identity(id, MinecraftSpinner::new())
    }

    /** 声明骨架屏。数据加载时保留内容占位区域。 */
    #[track_caller]
    pub fn skeleton(&mut self) -> Builder<'_, MinecraftSkeleton> {
        let id = self.identity("skeleton");
        self.component_with_identity(id, MinecraftSkeleton::new())
    }

    /** 声明提示条。在页面内显示信息、成功、警告或错误消息。 */
    #[track_caller]
    pub fn alert(&mut self, label: impl Into<Binding<String>>) -> Builder<'_, MinecraftAlert> {
        let id = self.identity("alert");
        self.component_with_identity(id, MinecraftAlert::new(label))
    }
}

control_properties!(MinecraftSnackbar {
    /** 将可见状态与调用者提供的布尔信号双向绑定。 */
    bind_open: impl Into<Signal<bool>>,
    /** 控制是否显示关闭入口。 */
    closable: bool,
    /** 通过结果区分按钮操作、超时和其他关闭原因。 */
    on_result: impl FnMut(crate::MinecraftSnackbarCloseReason) + 'static,
    /** 自动关闭时间以毫秒为单位，零表示由调用者或操作按钮关闭。 */
    timeout: u64,
    /** 设置相对父容器的停靠位置。 */
    location: MinecraftSnackbarLocation,
    /** 选择控件的视觉样式。 */
    variant: MinecraftSnackbarVariant,
    /** 设置消息条外投影级别。 */
    elevation: u8,
    /** 接收关闭通知。 */
    on_close: impl FnMut() + 'static,
});

impl Builder<'_, MinecraftSnackbar> {
    /** 配置可以由用户主动触发的操作。 */
    pub fn action(self, label: impl Into<Binding<String>>, action: impl FnMut() + 'static) -> Self {
        self.configure(|snackbar| snackbar.action(label, action))
    }
}

control_properties!(MinecraftPopHost {
    /** 限制同时显示的通知数量。 */
    max_visible: usize,
    /** 选择重复通知的合并或排队策略。 */
    duplicate_policy: crate::MinecraftDuplicatePolicy,
    /** 设置通知条外投影级别。 */
    elevation: u8,
});

impl Builder<'_, MinecraftPopHost> {
    /** 设置通知内容表面的宽度。 */
    pub fn surface_width(self, width: f32) -> Self {
        self.configure(|host| host.width(width))
    }
}

control_properties!(MinecraftLoadingMask {
    /** 将可见状态与调用者提供的布尔信号双向绑定。 */
    bind_open: impl Into<Signal<bool>>,
    /** 局部预览使用显式逻辑尺寸。普通页面自动跟随窗口。 */
    viewport: impl Into<Binding<(f32, f32)>>,
    /** 设置遮罩的不透明度。 */
    scrim_opacity: f32,
    /** 设置显示文案，可直接绑定应用语言。 */
    text: impl Into<Binding<String>>,
    /** 设置加载环是否转动，静止时保留像素环。 */
    animated: impl Into<Binding<bool>>,
});

content_methods!(MinecraftLoadingMask {
    /** 声明被遮罩覆盖的应用内容。 */
    base,
});

impl Builder<'_, MinecraftLoadingMask> {
    /** 由应用决定何时终止任务，收到取消请求后不直接隐藏遮罩。 */
    pub fn cancel_action(
        self,
        label: impl Into<Binding<String>>,
        callback: impl FnMut() + 'static,
    ) -> Self {
        self.configure(|mask| mask.cancel_action(label, callback))
    }
}

control_properties!(MinecraftProgress {
    /** 设置数值范围。 */
    range: std::ops::RangeInclusive<f32>,
    /** 设置轨道的逻辑高度。 */
    track_height: f32,
    /** 控制装饰动画，不改变值更新逻辑。 */
    animated: impl Into<Binding<bool>>,
    /** 将已限制到范围内的实际数值格式化为读数。 */
    value_format: impl Fn(f32) -> String + 'static,
    /** 设置响应式进度值。 */
    value: impl Into<Binding<f32>>,
    /** 设置最大值，忽略无效上界。 */
    max: f32,
    /** 设置进度说明文字。 */
    label: impl Into<Binding<String>>,
    /** 控制是否展示当前数值。 */
    show_value: bool,
    /** 以未知进度方式展示正在进行的任务。 */
    indeterminate: impl Into<Binding<bool>>,
    /** 选择进度指示器的显示形态。 */
    variant: MinecraftProgressVariant,
    /** 选择外观预设。 */
    style: MinecraftProgressStyle,
    /** 提供覆盖语义配色的 ARGB 颜色。 */
    color: impl Into<crate::Color>,
});

control_properties!(MinecraftSpinner {
    /** 设置旋转指示器的动画速度。 */
    speed: f32,
    /** 修改像素环的逻辑直径。 */
    diameter: f32,
    /** 设置控件的颜色。 */
    color: impl Into<MinecraftSpinnerColor>,
    /** 控制装饰动画，不改变值更新逻辑。 */
    animated: impl Into<Binding<bool>>,
});

control_properties!(MinecraftSkeleton {
    /** 用绑定关闭呼吸动画时，保留完全不透明的占位背景。 */
    animated: impl Into<Binding<bool>>,
});

control_properties!(MinecraftAlert {
    /** 设置控件内部的布局密度。 */
    density: crate::Density,
    /** 在内容起始端显示指定图标。 */
    leading_icon: impl Into<Binding<String>>,
    /** 使用绑定文案替换正文。 */
    text: impl Into<Binding<String>>,
    /** 使用绑定文案替换标题。 */
    title: impl Into<Binding<String>>,
    /** 设置内置标题和正文的逻辑字号，仅接受有限正值。 */
    font_size: f32,
    /** 切换提示框的语义配色。 */
    variant: MinecraftAlertVariant,
    /** 设置是否显示独立的关闭按钮。 */
    closable: impl Into<Binding<bool>>,
    /** 设置外投影级别。 */
    elevation: u8,
    /** 注册关闭请求。 */
    on_close: impl FnMut() + 'static,
});

content_methods!(MinecraftAlert {
    /** 在操作区域声明按钮或其他控件。 */
    actions,
    /** 声明自定义正文。 */
    content,
    /** 声明自定义标题，子节点可自行配置文字样式。 */
    title_content,
});
