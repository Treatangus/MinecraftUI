/*! 图像、图标与媒体。 */

/** 保留 1.1 的媒体资源导入路径，新项目也可以直接从 resources 导入。 */
pub use crate::resources::{
    AssetError, AssetRegistry, IconAsset, ImageCachePolicy, ImageCacheStats, ImageFit,
    ImageManager, ImageSampling, ImageSource, MinecraftIconName, MinecraftIcons,
};

/** 用户头像、命名图标和文字占位。 */
pub(crate) mod minecraft_avatar;
/** 按名称查找内置图标，也可将自定义 SVG 路径转成像素图标。 */
pub(crate) mod minecraft_icon;
/** 命名图标及沿素材边缘移动的选中白线。 */
pub(crate) mod minecraft_icon_frame;
/** Ore UI 静态图片。占位、失败和内容复用同一布局，解码由图片服务处理。 */
pub(crate) mod minecraft_image;
/** 显示由皮肤纹理展开图折叠的角色，支持拖动视角和原生动画。 */
pub(crate) mod minecraft_skin_viewer;

pub use minecraft_avatar::{MinecraftAvatar, MinecraftAvatarSize, MinecraftAvatarVariant};
pub use minecraft_icon::{MinecraftIcon, MinecraftIconSet};
pub use minecraft_icon_frame::MinecraftIconFrame;
pub use minecraft_image::{ImageAlignment, MinecraftImage};
pub use minecraft_skin_viewer::{
    MinecraftSkinError, MinecraftSkinPose, MinecraftSkinTexture, MinecraftSkinViewer,
};

/** 构造与常规行高匹配的图标节点。 */
pub(crate) mod icon_node;
