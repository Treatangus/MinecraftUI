/*! 常用控件。 */
/** 方角徽标支持数字、短文字和状态点。 */
pub(crate) mod minecraft_badge;
/** 用基础矩形和标签组合 Minecraft 按钮，并提供预设配色和激活反馈。 */
pub(crate) mod minecraft_button;
/** 方角筛选标签，可分别激活主体与移除按钮。 */
pub(crate) mod minecraft_chip;
/** 在控件之间绘制 Ore UI 的水平或垂直分隔线。 */
pub(crate) mod minecraft_divider;
/** 可由指针或键盘激活的文字链接。 */
pub(crate) mod minecraft_link;
/** 连续与分段滑块，包括绘制、轨道几何和停靠动效。 */
pub(crate) mod minecraft_slider;
/** 开关的声明、滑块绘制和横向回摆。 */
pub(crate) mod minecraft_switch;
/** 支持响应式文案和禁用配色的 Minecraft 文本。 */
pub(crate) mod minecraft_text;

pub use crate::forms::choice::MinecraftControlLabelPosition;
pub use minecraft_badge::MinecraftBadge;
pub use minecraft_button::{MinecraftButton, MinecraftButtonVariant, MinecraftIconButton};
pub use minecraft_chip::MinecraftChip;
pub use minecraft_divider::MinecraftDivider;
pub use minecraft_link::MinecraftLink;
pub use minecraft_slider::MinecraftSlider;
pub use minecraft_slider::MinecraftSliderValue;
pub use minecraft_switch::MinecraftSwitch;
pub use minecraft_text::MinecraftText;
