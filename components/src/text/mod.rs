/*! 文本与本地化。 */
mod message;
pub use message::{Message, MessageKey, tr};
pub(crate) mod minecraft_formatted_text;
pub(crate) mod minecraft_locale_provider;

pub use minecraft_formatted_text::{MinecraftFormatEdition, MinecraftFormattedText};
pub use minecraft_locale_provider::{MinecraftLocaleProvider, MinecraftLocaleSettings};
