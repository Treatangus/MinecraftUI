/*! 弹层和对话框。 */
/** 使用模态对话框承载确认、取消和危险操作。 */
pub(crate) mod minecraft_confirm;
/** 带标题、正文、操作区和关闭规则的模态对话框。 */
pub(crate) mod minecraft_dialog;
/** 连接触发控件的命令菜单。 */
pub(crate) mod minecraft_menu;
/** 叠放内容、点击遮罩及 Escape 关闭的组件。 */
pub(crate) mod minecraft_overlay;
/** 锚点悬浮和键盘聚焦时显示的解释文案。 */
pub(crate) mod minecraft_tooltip;

pub use minecraft_confirm::MinecraftConfirm;
pub use minecraft_dialog::MinecraftDialogCloseReason;
pub use minecraft_dialog::{MinecraftDialog, MinecraftDialogActions, MinecraftDialogScrollMode};
pub use minecraft_menu::{MinecraftMenu, MinecraftMenuItem};
pub use minecraft_overlay::{MinecraftOverlay, MinecraftOverlayLocation};
pub use minecraft_tooltip::{MinecraftTooltip, MinecraftTooltipPlacement};

/** 模态控件共用的打开信号与视口入口。局部预览保留显式尺寸，普通页面直接使用窗口。 */
macro_rules! window_bindings {
    () => {
        /** 在指定逻辑区域内构建，适用于局部预览与自定义宿主。 */
        pub fn new(open: Signal<bool>, viewport: impl Into<Binding<(f32, f32)>>) -> Self {
            Self::configured(open, Some(viewport.into()))
        }

        /** 由窗口提供可见范围，在声明时通过 bind_open 绑定打开状态。 */
        pub fn unbound() -> Self {
            Self::configured(Signal::new(false), None)
        }

        /** 直接关联打开状态，显示和关闭都使用同一份信号。 */
        pub fn bind_open(mut self, open: impl Into<Signal<bool>>) -> Self {
            self.open = open.into();
            self
        }

        /** 覆盖可见区域的逻辑宽高，适用于页面中的局部预览。 */
        pub fn viewport(mut self, viewport: impl Into<Binding<(f32, f32)>>) -> Self {
            self.viewport = Some(viewport.into());
            self
        }

        /** 仅使用宿主视口的声明才跟踪窗口尺寸。 */
        fn viewport_size(&self, context: &ComponentContext<'_>) -> (f32, f32) {
            self.viewport.as_ref().map_or_else(
                || {
                    let host = context.viewport();
                    (host.width, host.height)
                },
                Binding::get,
            )
        }
    };
}
pub(crate) use window_bindings;
