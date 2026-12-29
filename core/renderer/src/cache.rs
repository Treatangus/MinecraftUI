/*! 每个渲染器按资源身份复用图片。设备缓存和可重建的 CPU 图片分开计量。 */
use crate::Renderer;
use skia_safe::{Image, Path};
use std::{collections::HashMap, sync::Weak};

/** 一兆二进制字节，用于表达缓存预算。 */
const MIB: usize = 1024 * 1024;
/** 同一渲染器可同时持有的图像缓存条目上限。 */
const MAX_ENTRIES: usize = 512;

/** 单个渲染器的缓存预算，单位为字节。零表示不保留可释放的缓存。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderCacheBudget {
    /** 静态图、共享像素、纹理及图标遮罩的统一预算。 */
    pub images: usize,
    /** Skia 设备资源预算。正在绘制的目标、在途资源可能临时超出。 */
    pub gpu: usize,
}

impl Default for RenderCacheBudget {
    /** 默认分别保留四十 MiB 图片资源和六十四 MiB 设备资源预算。 */
    fn default() -> Self {
        Self {
            images: 40 * MIB,
            gpu: 64 * MIB,
        }
    }
}

/** 预算口径的占用快照。独立的解码服务、宿主帧缓冲、字体和路径不计入图片字节。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenderCacheStats {
    /** 最近一次配置的预算。 */
    pub budget: RenderCacheBudget,
    /** 缓存的 RGBA 字节，延迟解码的图标额外计入编码数据。 */
    pub image_bytes: usize,
    /** 含失败记录的条目数。 */
    pub image_entries: usize,
    /** 命中已缓存的标识次数，清理时保留累计值。 */
    pub image_hits: u64,
    /** 真正创建或尝试创建图像的次数。 */
    pub image_misses: u64,
    /** 当前设备上 Skia 报告的资源字节。没有设备时为零。 */
    pub gpu_bytes: usize,
    /** 当前设备上 Skia 报告的资源数量。 */
    pub gpu_entries: usize,
}

impl Renderer {
    /** 即时执行新的上限。收紧预算只淘汰最久未访问的条目。 */
    pub fn set_cache_budget(&mut self, budget: RenderCacheBudget) {
        self.cache.stats.budget = budget;
        self.cache.reserve(0, 0);
        if let Some(device) = self.execution.device.as_mut() {
            device.set_cache_budget(budget.gpu);
        }
    }
    /** 获取本渲染器的计费数据，无需创建 GPU 设备。 */
    pub fn cache_stats(&self) -> RenderCacheStats {
        let mut stats = self.cache.stats;
        if let Some(device) = &self.execution.device {
            (stats.gpu_bytes, stats.gpu_entries) = device.cache_usage();
        }
        stats.image_entries = self.cache.entries.len();
        stats
    }
}

/** 区分解码规则，裁剪、缩放、染色和九宫格只改变采样方式。 */
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum ImageKey {
    /** 按原始数据身份缓存居中裁切图片。 */
    Cover(
        /** 稳定资源的起始地址标识。 */ usize,
        /** 原始数据的字节长度。 */ usize,
    ),
    /** 单独索引内置 PNG 图标。 */
    Icon(
        /** 稳定资源的起始地址标识。 */ usize,
        /** 原始数据的字节长度。 */ usize,
    ),
    /** 按路径、坐标系和采样尺寸区分像素遮罩。 */
    Mask(
        /** 稳定资源的起始地址标识。 */ usize,
        /** 原始取景范围四个坐标的位表示。 */ [u32; 4],
        /** 方形遮罩每边的像素数。 */ u16,
    ),
    /** 按共享像素地址和图像尺寸标识位图。 */
    Raster(
        /** 稳定资源的起始地址标识。 */ usize,
        /** 源图的像素宽度和高度。 */ (u32, u32),
    ),
    /** 按原始样本地址和纹理尺寸标识像素纹理。 */
    Texture(
        /** 稳定资源的起始地址标识。 */ usize,
        /** 源图的像素宽度和高度。 */ (u32, u32),
    ),
}

/** 动态资源保留弱引用以固定标识，最后一个使用者离开后即可清理。 */
pub(super) enum Source {
    /** 资源在程序存续期间始终有效。 */
    Static,
    /** 弱跟踪已解码的位图数据。 */
    Raster(/** 不延长原始位图生命周期的像素引用。 */ Weak<Vec<u8>>),
    /** 弱跟踪共享像素纹理。 */
    Texture(/** 不延长原始纹理生命周期的样本引用。 */ Weak<[u8]>),
    /** 弱跟踪动态路径内容。 */
    Mask(/** 不延长图标声明生命周期的路径引用。 */ Weak<str>),
}

impl Source {
    /** 判断缓存对应的源数据是否仍被业务或绘制命令持有。 */
    fn alive(&self) -> bool {
        match self {
            Self::Static => true,
            Self::Raster(pixels) => pixels.strong_count() > 0,
            Self::Texture(pixels) => pixels.strong_count() > 0,
            Self::Mask(path) => path.strong_count() > 0,
        }
    }
}

/** 可按来源存活情况和使用次序清理的图片缓存项。 */
struct Entry {
    /** 用于判断资源是否失效的来源标识。 */
    source: Source,
    /** 成功创建的 Skia 图像，失败结果也可暂存。 */
    image: Option<Image>,
    /** 该记录占用的图片预算字节数。 */
    bytes: usize,
    /** 最近使用次序，用于超额时优先回收较早的记录。 */
    used: u64,
}

/** 按资源实际身份和用途复用矢量路径、图标遮罩与位图。 */
#[derive(Default)]
pub(super) struct ImageCache {
    /** 矢量路径按条目限制。没有生成位图的路径无需计入像素预算。 */
    pub paths: HashMap<(usize, usize), Option<Path>>,
    /** 按图像键定位位图缓存及其预算记录。 */
    entries: HashMap<ImageKey, Entry>,
    /** 当前占用、预算和累计命中计数。 */
    stats: RenderCacheStats,
}

impl ImageCache {
    /** 释放位图与路径，同时保留累计命中统计。 */
    pub(super) fn clear(&mut self) {
        self.entries.clear();
        self.paths.clear();
        self.stats.image_bytes = 0;
    }

    /** 回收业务和保留帧都不再持有的动态资源。 */
    pub(super) fn purge_dead(&mut self) {
        self.entries.retain(|_, entry| {
            let alive = entry.source.alive();
            if !alive {
                self.stats.image_bytes -= entry.bytes;
            }
            alive
        });
    }

    /** 使用差值判断剩余容量，避免预算接近 usize 上限时加法溢出。 */
    fn reserve(&mut self, bytes: usize, slots: usize) {
        while self.stats.image_bytes > self.stats.budget.images.saturating_sub(bytes)
            || self.entries.len() + slots > MAX_ENTRIES
            || (self.stats.budget.images == 0 && !self.entries.is_empty())
        {
            let Some(&key) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.used)
                .map(|(key, _)| key)
            else {
                break;
            };
            if let Some(entry) = self.entries.remove(&key) {
                self.stats.image_bytes -= entry.bytes;
            }
        }
    }

    /** 零预算或单图越界时照常绘制本次内容，不驱逐仍可复用的小图。 */
    pub(super) fn resolve(
        &mut self,
        key: ImageKey,
        source: Source,
        encoded: usize,
        create: impl FnOnce() -> Option<Image>,
    ) -> Option<Image> {
        let used = self.stats.image_hits.wrapping_add(self.stats.image_misses);
        if let Some(entry) = self.entries.get_mut(&key) {
            self.stats.image_hits = self.stats.image_hits.wrapping_add(1);
            entry.used = used;
            return entry.image.clone();
        }
        self.stats.image_misses = self.stats.image_misses.wrapping_add(1);
        let image = create();
        let bytes = image.as_ref().map_or(0, |image| {
            (image.width() as usize)
                .saturating_mul(image.height() as usize)
                .saturating_mul(4)
                .saturating_add(encoded)
        });
        if self.stats.budget.images != 0 && bytes <= self.stats.budget.images {
            self.reserve(bytes, 1);
            self.stats.image_bytes += bytes;
            self.entries.insert(
                key,
                Entry {
                    source,
                    image: image.clone(),
                    bytes,
                    used,
                },
            );
        }
        image
    }
}
