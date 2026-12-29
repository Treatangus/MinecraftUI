/*! 基础资源注册、图片加载与缓存。 */

/** 管理应用注册的资源与图标名称。 */
mod assets;
/** 按显示需求加载图片并复用解码结果。 */
pub(crate) mod images;

pub use assets::{AssetError, AssetRegistry, IconAsset, MinecraftIconName, MinecraftIcons};
pub use images::{
    ImageCachePolicy, ImageCacheStats, ImageFit, ImageManager, ImageSampling, ImageSource,
};
