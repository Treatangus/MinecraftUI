/*! 卡片、分区与展开面板。 */
/** 承载单条内容的 Ore UI 卡片，可声明为静态、按钮或链接。 */
pub(crate) mod minecraft_card;
/** 按参考内边距横向排列独立的卡片操作控件。 */
pub(crate) mod minecraft_card_actions;
/** 组合卡片项的前置区、主内容和尾部区。 */
pub(crate) mod minecraft_card_item;
/** 使用弱强调颜色和顶部留白的卡片副标题。 */
pub(crate) mod minecraft_card_subtitle;
/** 卡片正文的行高、内边距与子内容布局。 */
pub(crate) mod minecraft_card_text;
/** 卡片的标题文案和标题内容区。 */
pub(crate) mod minecraft_card_title;
/** 可独立使用或由面板组管理的展开区域。 */
pub(crate) mod minecraft_expansion_panel;
/** 用稳定业务值协调多个展开面板的单选、多选和必选状态。 */
pub(crate) mod minecraft_expansion_panels;
/** 浅色标题栏，包含左右操作区和独立居中的标题。 */
pub(crate) mod minecraft_header;
/** 带标题、操作区、正文和底部区域的静态 Ore UI 面板。 */
pub(crate) mod minecraft_panel;
/** 分区统一管理内容的密度与相邻分隔线。自定义内容保留自己的布局。 */
pub(crate) mod minecraft_section;

pub use minecraft_card::MinecraftCard;
pub use minecraft_card::MinecraftCardVariant;
pub use minecraft_card_actions::MinecraftCardActions;
pub use minecraft_card_item::MinecraftCardItem;
pub use minecraft_card_subtitle::MinecraftCardSubtitle;
pub use minecraft_card_text::MinecraftCardText;
pub use minecraft_card_title::MinecraftCardTitle;
pub use minecraft_expansion_panel::{MinecraftExpansionPanel, MinecraftExpansionValue};
pub use minecraft_expansion_panels::MinecraftExpansionPanels;
pub use minecraft_header::MinecraftHeader;
pub use minecraft_panel::MinecraftPanel;
pub use minecraft_section::MinecraftSection;
