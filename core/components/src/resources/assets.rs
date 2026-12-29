/*! 应用资源目录。使用“命名空间:名称”避免控件库之间的命名冲突。 */
use super::{ImageManager, ImageSource};
use minecraftui_runtime::{Binding, Bounds, FontFamily, Sound};
use std::{collections::HashMap, sync::Arc};

/** 内置资源的受检名称。运行时配置依然可以传普通字符串。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MinecraftIconName(/** 指向内置图标目录的静态资源名。 */ &'static str);

impl MinecraftIconName {
    /** 返回动态名称入口所接受的同一个键。 */
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}
impl From<MinecraftIconName> for String {
    /** 将输入转换为 String，保留原值的类型语义。 */
    fn from(value: MinecraftIconName) -> Self {
        value.0.to_owned()
    }
}
impl From<MinecraftIconName> for Binding<String> {
    /** 将输入转换为 Binding，保留原值的类型语义。 */
    fn from(value: MinecraftIconName) -> Self {
        value.0.into()
    }
}
impl AsRef<str> for MinecraftIconName {
    /** 借用底层数据，不复制其内容。 */
    fn as_ref(&self) -> &str {
        self.0
    }
}

/** 提供键盘、普通和彩色图标的补全。 */
pub struct MinecraftIcons;
include!(concat!(env!("OUT_DIR"), "/icon_names.rs"));

/** 应用矢量路径。图标控件、按钮、菜单与列表共享同一像素化参数。 */
#[derive(Clone, Debug)]
pub struct IconAsset {
    /** 图标的路径数据。 */
    pub path: Arc<str>,
    /** 图标路径使用的原始坐标范围。 */
    pub view_box: Bounds,
    /** 图标的像素尺寸。 */
    pub pixel_size: u16,
}

impl IconAsset {
    /** 默认以 24 × 24 的坐标系渲染。 */
    pub fn new(path: impl Into<Arc<str>>) -> Self {
        Self {
            path: path.into(),
            view_box: Bounds {
                width: 24.,
                height: 24.,
                ..Default::default()
            },
            pixel_size: 24,
        }
    }
}

/** 注册失败保留原资源。单个键在图片、图标、字体和反馈音效中独立查找。 */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetError {
    /** 资源名称不符合约定。 */
    InvalidName,
    /** 资源内容不合法。 */
    InvalidData,
    /** 相同类型的名称已注册。 */
    Duplicate,
}

impl std::fmt::Display for AssetError {
    /** 将当前值写入格式化输出。 */
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(match self {
            Self::InvalidName => "资源需要命名空间和名称",
            Self::InvalidData => "无效的资源描述",
            Self::Duplicate => "资源名重复",
        })
    }
}
impl std::error::Error for AssetError {}

/** 在宿主创建时装配，多个窗口可共享同一个只读目录或各自持有独立目录。 */
#[derive(Default)]
pub struct AssetRegistry {
    /** 以资源名索引的图像来源。 */
    images: HashMap<String, ImageSource>,
    /** 以资源名索引的图标条目。 */
    icons: HashMap<String, IconAsset>,
    /** 以资源名索引的字体资源。 */
    fonts: HashMap<String, FontFamily>,
    /** 以资源名索引的短音效。 */
    sounds: HashMap<Sound, Arc<[u8]>>,
    /** 管理图像加载和缓存的共享服务。 */
    manager: ImageManager,
}

/** 检查资源标识是否由非空命名空间和名称组成且不含空白。 */
fn valid(key: &str) -> bool {
    key.split_once(':').is_some_and(|(namespace, name)| {
        !namespace.is_empty()
            && !name.is_empty()
            && !name.contains(':')
            && !key.contains(char::is_whitespace)
    })
}
/** 向资源表加入新条目，拒绝无效名称和重复注册。 */
fn insert<T>(items: &mut HashMap<String, T>, name: &str, item: T) -> Result<(), AssetError> {
    if !valid(name) {
        return Err(AssetError::InvalidName);
    }
    if items.contains_key(name) {
        return Err(AssetError::Duplicate);
    }
    items.insert(name.to_owned(), item);
    Ok(())
}

impl AssetRegistry {
    /** 创建资源目录。 */
    pub fn new() -> Self {
        Self::default()
    }
    /** 直接注册图源。禁止二次别名，避免循环解析。 */
    pub fn register_image(
        &mut self,
        name: &str,
        source: impl Into<ImageSource>,
    ) -> Result<(), AssetError> {
        let source = source.into();
        if matches!(source, ImageSource::Named(_)) {
            return Err(AssetError::InvalidData);
        }
        insert(&mut self.images, name, source)
    }
    /** 按资源名称注册图标。 */
    pub fn register_icon(&mut self, name: &str, icon: IconAsset) -> Result<(), AssetError> {
        let b = icon.view_box;
        if icon.path.trim().is_empty()
            || ![b.x, b.y, b.width, b.height]
                .into_iter()
                .all(f32::is_finite)
            || b.width <= 0.
            || b.height <= 0.
            || !(1..=256).contains(&icon.pixel_size)
        {
            return Err(AssetError::InvalidData);
        }
        insert(&mut self.icons, name, icon)
    }
    /** 按资源名称注册字体。 */
    pub fn register_font(
        &mut self,
        name: &str,
        bytes: impl Into<Arc<[u8]>>,
    ) -> Result<(), AssetError> {
        let bytes = bytes.into();
        if bytes.is_empty() {
            return Err(AssetError::InvalidData);
        }
        insert(&mut self.fonts, name, FontFamily::new(name, bytes))
    }
    /** 自定义音效需要命名空间，内置音效允许在当前应用内覆盖。 */
    pub fn set_sound(&mut self, sound: Sound, ogg: impl Into<Arc<[u8]>>) -> Result<(), AssetError> {
        if let Sound::Named(name) = sound
            && !valid(name)
        {
            return Err(AssetError::InvalidName);
        }
        let bytes = ogg.into();
        if !bytes.starts_with(b"OggS") {
            return Err(AssetError::InvalidData);
        }
        self.sounds.insert(sound, bytes);
        Ok(())
    }
    /** 根据资源名称查询已注册的图片。 */
    pub fn image(&self, name: &str) -> Option<ImageSource> {
        self.images.get(name).cloned()
    }
    /** 设置显示的图标。 */
    pub fn icon(&self, name: &str) -> Option<&IconAsset> {
        self.icons.get(name)
    }
    /** 根据资源名称查询已注册的字体。 */
    pub fn font(&self, name: &str) -> Option<FontFamily> {
        self.fonts.get(name).cloned()
    }
    /** 根据资源名称查询已注册的音效。 */
    pub fn sound(&self, sound: Sound) -> Option<Arc<[u8]>> {
        self.sounds.get(&sound).cloned()
    }
    /** 复制共享引用，交给每个窗口的播放会话。 */
    pub fn sounds(&self) -> Vec<(Sound, Arc<[u8]>)> {
        let mut sounds: Vec<_> = self
            .sounds
            .iter()
            .map(|(cue, bytes)| (*cue, bytes.clone()))
            .collect();
        sounds.sort_by_key(|(cue, _)| {
            if let Sound::Named(name) = cue {
                *name
            } else {
                ""
            }
        });
        sounds
    }
    /** 返回该资源目录使用的图片管理器。 */
    pub fn image_manager(&self) -> &ImageManager {
        &self.manager
    }
}
