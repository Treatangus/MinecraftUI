/*! 应用窗口与导航栏。 */
/** 提供 Ore UI 应用背景和最外层的声明式内容。 */
pub(crate) mod minecraft_app;
/** 支持页面顶部和底部停靠的应用栏。 */
pub(crate) mod minecraft_app_bar;
/** 浅色工具栏中的文字按钮，可同时显示内置图标。 */
pub(crate) mod minecraft_app_bar_button;
/** 浅色工具栏中的方形图标操作。 */
pub(crate) mod minecraft_app_bar_icon;
/** 抽屉模式、停靠位置和头尾内容。 */
pub(crate) mod minecraft_drawer;
/** 在同一个场景中停靠应用栏、侧区和页面主体。 */
pub(crate) mod minecraft_layout;
/** 放置页面主要内容，并为固定区域保留布局空间。 */
pub(crate) mod minecraft_main;

pub use minecraft_app::MinecraftApp;
pub use minecraft_app_bar::{MinecraftAppBar, MinecraftAppBarPosition};
pub use minecraft_app_bar_button::MinecraftAppBarButton;
pub use minecraft_app_bar_icon::MinecraftAppBarIcon;
pub use minecraft_drawer::{MinecraftDrawer, MinecraftDrawerMode};
pub use minecraft_layout::MinecraftLayout;
pub use minecraft_main::{MinecraftLayoutOffsets, MinecraftMain};
