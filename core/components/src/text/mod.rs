/*! 文本与本地化。 */
/** 独立消息描述。构造时不绑定语言，传给控件时使用其最近的语言环境。 */
mod message;
pub use message::{Message, MessageKey, tr};
/** 解析 Minecraft 分节符格式，并用同一基线绘制多个格式片段。 */
pub(crate) mod minecraft_formatted_text;
/** 通过声明树继承界面语言与文案目录。 */
pub(crate) mod minecraft_locale_provider;

pub use minecraft_formatted_text::{MinecraftFormatEdition, MinecraftFormattedText};
pub use minecraft_locale_provider::{MinecraftLocaleProvider, MinecraftLocaleSettings};
