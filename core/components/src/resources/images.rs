/*! 图片请求、后台解码与共享缓存。控件只提供目标规格和展示方式。 */
use image::{ImageFormat, ImageReader, Limits, imageops::FilterType};
use minecraftui_runtime::{Delivery, Dispatcher, RasterImage, Reply, Signal};
use std::{
    collections::VecDeque,
    fs::File,
    io::{Cursor, Read},
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc, Mutex, OnceLock,
        mpsc::{SyncSender, TrySendError, sync_channel},
    },
    time::SystemTime,
};
/** 单个图片请求允许读取的最大编码字节数。 */
pub(crate) const MAX_ENCODED_BYTES: usize = 72 * 1024 * 1024;

/** 内嵌资源、共享内存或本地文件。文件路径由宿主进程解析，不执行网络请求。 */
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageSource {
    /** 应用自带的静态编码数据。 */
    Embedded(/** 编译时嵌入的图片编码数据。 */ &'static [u8]),
    /** 调用方提供的内存字节。 */
    Bytes(/** 由调用方共享的图片编码字节。 */ Arc<[u8]>),
    /** 按路径加载本地文件。 */
    File(/** 异步读取的本地图片路径。 */ PathBuf),
    /** 从当前资源目录中解析的命名图片。 */
    Named(/** 在应用资源目录中解析的图片名。 */ Arc<str>),
}
impl ImageSource {
    /** 引用资源目录中的命名图片。 */
    pub fn named(name: impl Into<Arc<str>>) -> Self {
        Self::Named(name.into())
    }
    /** 从给定文件路径获取图片。 */
    pub fn file(path: impl Into<PathBuf>) -> Self {
        Self::File(path.into())
    }
    /** 从内存中的编码字节创建图片来源。 */
    pub fn bytes(data: impl Into<Arc<[u8]>>) -> Self {
        Self::Bytes(data.into())
    }
}
impl From<&'static [u8]> for ImageSource {
    /** 将输入转换为 ImageSource，保留原值的类型语义。 */
    fn from(value: &'static [u8]) -> Self {
        Self::Embedded(value)
    }
}
impl<const N: usize> From<&'static [u8; N]> for ImageSource {
    /** 将输入转换为 ImageSource，保留原值的类型语义。 */
    fn from(value: &'static [u8; N]) -> Self {
        Self::Embedded(value)
    }
}
impl From<Arc<[u8]>> for ImageSource {
    /** 将输入转换为 ImageSource，保留原值的类型语义。 */
    fn from(value: Arc<[u8]>) -> Self {
        Self::Bytes(value)
    }
}
impl From<Vec<u8>> for ImageSource {
    /** 将输入转换为 ImageSource，保留原值的类型语义。 */
    fn from(value: Vec<u8>) -> Self {
        Self::Bytes(value.into())
    }
}
impl From<PathBuf> for ImageSource {
    /** 将输入转换为 ImageSource，保留原值的类型语义。 */
    fn from(value: PathBuf) -> Self {
        Self::File(value)
    }
}

/** 图片原始尺寸与容器比例不一致时采用的适配策略。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageFit {
    /** 等比缩放，保证完整显示。 */
    #[default]
    Contain,
    /** 等比填满，超出部分裁切。 */
    Cover,
    /** 分别缩放宽高以填满目标区域。 */
    Stretch,
    /** 保留原始尺寸。 */
    Original,
}
/** 缩放图片时的像素采样方式。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageSampling {
    /** 放大保留像素边缘，缩小采用线性采样。 */
    #[default]
    Auto,
    /** 最近邻采样，保留像素边缘。 */
    Nearest,
    /** 线性插值采样。 */
    Linear,
}
/** 图片解码完成后的共享缓存策略。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageCachePolicy {
    /** 在同一进程内共享缩略图。文件按修改时间和长度区分版本。 */
    #[default]
    Memory,
    /** 只保留当前控件使用的像素，卸载时不保留共享缓存。 */
    None,
}

/** 唯一确定源图、解码尺寸和采样策略的请求。 */
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Request {
    /** 未解码的图像来源。 */
    pub(crate) src: ImageSource,
    /** 所需图像的物理像素宽高。 */
    pub(crate) target: (u32, u32),
    /** 图像在目标区域内的适配方式。 */
    pub(crate) fit: ImageFit,
    /** 图像缩放的采样策略。 */
    pub(crate) sampling: ImageSampling,
    /** 本次请求的解码缓存策略。 */
    pub(crate) policy: ImageCachePolicy,
}
/** 解码完成的图片及其原始尺寸。 */
#[derive(Clone, PartialEq)]
pub(crate) struct Loaded {
    /** 解码缩放前的像素宽高。 */
    pub(crate) original: (u32, u32),
    /** 可供渲染器使用的栅格像素。 */
    pub(crate) image: RasterImage,
}
/** 标记解码尚未完成、失败或像素可用。 */
#[derive(Clone, PartialEq)]
pub(crate) enum Status {
    /** 等待资源读取或解码完成。 */
    Pending,
    /** 本轮资源装载失败。 */
    Failed,
    /** 已有可供绘制的图片。 */
    Ready(/** 通过尺寸与格式校验的解码结果。 */ Loaded),
}

/** 解码服务的快照。内存用量包含解码结果和服务实际持有的动态编码数据。 */
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct ImageCacheStats {
    /** 缓存中的条目数量。 */
    pub entries: usize,
    /** 当前计入缓存预算的字节数。 */
    pub bytes: usize,
    /** 缓存允许占用的字节数。 */
    pub budget: usize,
    /** 尚未完成的请求数量。 */
    pub in_flight: usize,
    /** 累计解码次数。 */
    pub decoded: u64,
    /** 直接命中缓存的次数。 */
    pub hits: u64,
    /** 合并到已有请求的次数。 */
    pub joined: u64,
}

/** 可以按应用共享或按窗口隔离的图片解码服务。通过 Ui::provide 覆盖默认服务。 */
#[derive(Clone)]
pub struct ImageManager(/** 由同一资源目录下的视图共享的受限缓存与请求表。 */ Arc<Mutex<Storage>>);

/** 默认图片缓存预算，单位为字节。 */
const DEFAULT_BUDGET: usize = 24 * 1024 * 1024;
/** 图片缓存允许保留的最大条目数。 */
const CACHE_COUNT: usize = 128;

/** 受内存预算限制的解码缓存和进行中任务。 */
struct Storage {
    /** 是否复用共享图像缓存。 */
    cache: VecDeque<Entry>,
    /** 尚未完成的图像任务。 */
    jobs: Vec<Flight>,
    /** 下一个请求编号或使用次序的来源。 */
    next: u64,
    /** 资源更新后用于排除旧请求的代次。 */
    generation: u64,
    /** 解码、命中与请求合并的累计计数。 */
    counters: ImageCacheStats,
}

/** 并发等价图片请求共享的工作和回传目标。 */
struct Flight {
    /** 当前作用域内的稳定标识。 */
    id: u64,
    /** 资源更新后用于排除旧请求的代次。 */
    generation: u64,
    /** 当前请求及其有效性检查所需的数据。 */
    request: Request,
    /** 等待同一解码结果的回传目标。 */
    replies: Vec<Reply<Status>>,
}

/** 缓存图片、内存成本和最近使用次序。 */
struct Entry {
    /** 当前请求及其有效性检查所需的数据。 */
    request: Request,
    /** 用于回收最久未使用条目的访问序号。 */
    stamp: Option<(SystemTime, u64)>,
    /** 当前缓存持有的解码结果。 */
    value: Loaded,
}

impl Storage {
    /** 同一个编码缓冲区可能生成多个规格的缩略图，只为缓冲区本身计费一次。 */
    fn used(&self) -> usize {
        let mut encoded = std::collections::HashSet::new();
        self.cache
            .iter()
            .map(|entry| {
                let data = match &entry.request.src {
                    ImageSource::Bytes(bytes) if encoded.insert(bytes.as_ptr()) => bytes.len(),
                    _ => 0,
                };
                data + entry.value.image.pixels().len()
            })
            .sum()
    }

    /** 按最近使用次序回收超出预算的解码缓存。 */
    fn enforce_budget(&mut self) {
        let mut used = self.used();
        while self.cache.len() > CACHE_COUNT || used > self.counters.budget {
            self.cache.pop_front();
            used = self.used();
        }
        self.counters.bytes = used;
        self.counters.entries = self.cache.len();
    }
}

impl Default for ImageManager {
    /** 返回首次声明使用的默认配置。 */
    fn default() -> Self {
        Self::new(DEFAULT_BUDGET)
    }
}

impl ImageManager {
    /** 创建独立缓存。零预算仍允许当前视图持有图片，离开后没有缓存引用。 */
    pub fn new(budget: usize) -> Self {
        Self(Arc::new(Mutex::new(Storage {
            cache: VecDeque::new(),
            jobs: Vec::new(),
            next: 0,
            generation: 0,
            counters: ImageCacheStats {
                budget,
                ..Default::default()
            },
        })))
    }

    /** 未通过上下文指定服务时共享的默认管理器。 */
    pub fn shared() -> Self {
        /** 按需初始化、供多个调用方复用的图片管理器。 */
        static IMAGES: OnceLock<ImageManager> = OnceLock::new();
        IMAGES.get_or_init(Self::default).clone()
    }

    /** 返回当前缓存占用、命中和进行中请求的统计值。 */
    pub fn stats(&self) -> ImageCacheStats {
        let storage = self.0.lock().unwrap();
        ImageCacheStats {
            in_flight: storage.jobs.len(),
            ..storage.counters
        }
    }

    /** 修改图片解码缓存预算并按需回收。 */
    pub fn set_budget(&self, bytes: usize) {
        let mut storage = self.0.lock().unwrap();
        storage.counters.budget = bytes;
        storage.enforce_budget();
    }

    /** 卸载缓存但保留已挂载视图。清理之前的任务结束时仍可显示结果，不能填回旧缓存。 */
    pub fn trim(&self) {
        let mut storage = self.0.lock().unwrap();
        storage.generation = storage.generation.wrapping_add(1);
        storage.cache.clear();
        storage.enforce_budget();
    }

    /** 只有任务队列已满时才返回投递权用于重试。解码中的任务由完成通知唤醒 UI。 */
    fn submit(&self, request: &Request, reply: Reply<Status>) -> Option<Reply<Status>> {
        let mut storage = self.0.lock().unwrap();
        let generation = storage.generation;
        if request.policy == ImageCachePolicy::Memory
            && let Some(task) = storage
                .jobs
                .iter_mut()
                .find(|task| task.generation == generation && task.request == *request)
        {
            task.replies.push(reply);
            storage.counters.joined += 1;
            return None;
        }
        let id = storage.next;
        storage.next = storage.next.wrapping_add(1);
        let job = Job {
            manager: self.clone(),
            id,
        };
        match worker().map(|queue| queue.try_send(job)) {
            Some(Ok(())) => {
                storage.jobs.push(Flight {
                    id,
                    generation,
                    request: request.clone(),
                    replies: vec![reply],
                });
                None
            }
            Some(Err(TrySendError::Full(_))) => Some(reply),
            _ => {
                drop(storage);
                reply.send(Status::Failed);
                None
            }
        }
    }
}

/** 交给工作线程执行的一次图像解码。 */
struct Job {
    /** 管理图像加载和缓存的共享服务。 */
    manager: ImageManager,
    /** 当前作用域内的稳定标识。 */
    id: u64,
}

impl Job {
    /** 文件 IO 和解码期间不占用共享锁。只要仍有一个订阅者存活就继续任务。 */
    fn run(self) {
        let (request, generation) = {
            let mut storage = self.manager.0.lock().unwrap();
            let Some(index) = storage.jobs.iter().position(|task| task.id == self.id) else {
                return;
            };
            let task = &storage.jobs[index];
            if !task.replies.iter().any(Reply::is_pending) {
                storage.jobs.swap_remove(index);
                return;
            }
            (task.request.clone(), task.generation)
        };
        let value = std::panic::catch_unwind(|| request.load_with(&self.manager, generation))
            .ok()
            .flatten()
            .map_or(Status::Failed, Status::Ready);
        let recipients = {
            let mut storage = self.manager.0.lock().unwrap();
            let Some(index) = storage.jobs.iter().position(|task| task.id == self.id) else {
                return;
            };
            storage.jobs.swap_remove(index).replies
        };
        for reply in recipients {
            reply.send(value.clone());
        }
    }
}

/** 取得后台图片处理线程的任务发送端。 */
fn worker() -> Option<&'static SyncSender<Job>> {
    /** 缓存图片工作线程的启动结果。 */
    static WORKER: OnceLock<Option<SyncSender<Job>>> = OnceLock::new();
    WORKER
        .get_or_init(|| {
            let (sender, receiver) = sync_channel::<Job>(16);
            std::thread::Builder::new()
                .name("minecraftui-images".into())
                .spawn(move || {
                    while let Ok(job) = receiver.recv() {
                        job.run();
                    }
                })
                .ok()?;
            Some(sender)
        })
        .as_ref()
}

/** 只在 UI 线程持有投递目标。更换图源或卸载时自动断开旧投递。 */
pub(crate) struct Loader {
    /** 管理图像加载和缓存的共享服务。 */
    manager: ImageManager,
    /** 当前请求及其有效性检查所需的数据。 */
    request: Request,
    /** 将解码结果送回当前挂载的通道。 */
    delivery: Rc<Delivery<Status>>,
    /** 当前图片的加载结果。 */
    status: Signal<Status>,
    /** 是否仍在等待工作线程返回。 */
    waiting: Option<Reply<Status>>,
}

impl Loader {
    /** 把本次图像请求关联到宿主的回传通道。 */
    pub(crate) fn new(manager: ImageManager, request: Request, dispatcher: &Dispatcher) -> Self {
        let status = Signal::new(Status::Pending);
        let delivery = dispatcher.register(&status);
        let waiting = delivery.requests().begin();
        Self {
            manager,
            request,
            delivery,
            status,
            waiting,
        }
    }
    /** 检查图源、目标尺寸与管理器是否允许沿用现有请求。 */
    pub(crate) fn matches(&self, request: &Request, manager: &ImageManager) -> bool {
        self.request == *request && Arc::ptr_eq(&self.manager.0, &manager.0)
    }
    /** 读取进行中、失败或已解码的图像结果。 */
    pub(crate) fn status(&self) -> Status {
        debug_assert!(self.delivery.matches(&self.status));
        self.status.get()
    }
    /** 启动加载任务或复用同一请求的在途结果。 */
    pub(crate) fn start(&mut self) -> Option<u64> {
        let reply = self.waiting.take()?;
        self.waiting = self.manager.submit(&self.request, reply);
        self.waiting.as_ref().map(|_| 24)
    }
}

impl Request {
    /** 按图源类型取得数据并生成绘制用的像素。 */
    #[cfg(test)]
    fn load(&self) -> Option<Loaded> {
        let manager = ImageManager::shared();
        let generation = manager.0.lock().unwrap().generation;
        self.load_with(&manager, generation)
    }

    /** 使用指定读取方式加载编码数据。 */
    fn load_with(&self, manager: &ImageManager, generation: u64) -> Option<Loaded> {
        let stamp = if let ImageSource::File(path) = &self.src {
            let meta = std::fs::metadata(path).ok()?;
            if !meta.is_file() || meta.len() > MAX_ENCODED_BYTES as u64 {
                return None;
            }
            meta.modified().ok().map(|date| (date, meta.len()))
        } else {
            None
        };
        let cacheable = self.policy == ImageCachePolicy::Memory
            && (stamp.is_some() || !matches!(self.src, ImageSource::File(_)));
        if cacheable
            && let Ok(mut storage) = manager.0.lock()
            && generation == storage.generation
            && let Some(index) = storage
                .cache
                .iter()
                .position(|entry| entry.stamp == stamp && &entry.request == self)
        {
            let entry = storage.cache.remove(index)?;
            let image = entry.value.clone();
            storage.cache.push_back(entry);
            storage.counters.hits += 1;
            return Some(image);
        }
        let mut storage = Vec::new();
        let bytes: &[u8] = match &self.src {
            ImageSource::Named(_) => return None,
            ImageSource::Embedded(data) => data,
            ImageSource::Bytes(data) => data,
            ImageSource::File(path) => {
                File::open(path)
                    .ok()?
                    .take(MAX_ENCODED_BYTES as u64 + 1)
                    .read_to_end(&mut storage)
                    .ok()?;
                &storage
            }
        };
        if bytes.len() > MAX_ENCODED_BYTES {
            return None;
        }
        let loaded = self.decode(bytes)?;
        let mut storage = manager.0.lock().ok()?;
        storage.counters.decoded += 1;
        if cacheable
            && generation == storage.generation
            && loaded.image.pixels().len() <= storage.counters.budget
        {
            storage.cache.retain(|entry| entry.request != *self);
            storage.cache.push_back(Entry {
                request: self.clone(),
                stamp,
                value: loaded.clone(),
            });
            storage.enforce_budget();
        }
        Some(loaded)
    }
    /** 校验尺寸和编码格式后解码图片。 */
    fn decode(&self, data: &[u8]) -> Option<Loaded> {
        let mut reader = ImageReader::new(Cursor::new(data))
            .with_guessed_format()
            .ok()?;
        if !matches!(
            reader.format(),
            Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
        ) {
            return None;
        }
        /* 常见非隔行 PNG 直接从逐行数据生成缩略图，不分配 4096² 中间整图。 */
        if reader.format() == Some(ImageFormat::Png) && data.get(28) == Some(&0) {
            let width = u32::from_be_bytes(data.get(16..20)?.try_into().ok()?);
            let height = u32::from_be_bytes(data.get(20..24)?.try_into().ok()?);
            if !(1..=RasterImage::MAX_SIDE).contains(&width)
                || !(1..=RasterImage::MAX_SIDE).contains(&height)
            {
                return None;
            }
            let size = self.thumbnail_size((width, height));
            if size != (width, height) && size.0 * size.1 <= 4 * 1024 * 1024 {
                return self.png_thumbnail(data, (width, height), size);
            }
        }
        let mut limits = Limits::default();
        limits.max_image_width = Some(RasterImage::MAX_SIDE);
        limits.max_image_height = Some(RasterImage::MAX_SIDE);
        limits.max_alloc = Some(192 * 1024 * 1024);
        reader.limits(limits);
        let image = reader.decode().ok()?;
        let original = (image.width(), image.height());
        let size = self.thumbnail_size(original);
        let image = if size == original {
            image
        } else {
            let filter = if self.sampling == ImageSampling::Nearest {
                FilterType::Nearest
            } else {
                FilterType::Triangle
            };
            image.resize_exact(size.0, size.1, filter)
        };
        let image = RasterImage::from_rgba(size.0, size.1, image.into_rgba8().into_raw())?;
        Some(Loaded { original, image })
    }
    /** 在解码过程中按目标尺寸生成 PNG 缩略图。 */
    fn png_thumbnail(&self, data: &[u8], original: (u32, u32), size: (u32, u32)) -> Option<Loaded> {
        let mut decoder = png::Decoder::new_with_limits(
            Cursor::new(data),
            png::Limits {
                bytes: 16 * 1024 * 1024,
            },
        );
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().ok()?;
        if (reader.info().width, reader.info().height) != original || reader.info().interlaced {
            return None;
        }
        let (kind, depth) = reader.output_color_type();
        if depth != png::BitDepth::Eight {
            return None;
        }
        let channels = kind.samples();
        let rgba = |pixel: &[u8]| match pixel {
            [l] => [*l, *l, *l, 255],
            [l, a] => [*l, *l, *l, *a],
            [r, g, b] => [*r, *g, *b, 255],
            [r, g, b, a] => [*r, *g, *b, *a],
            _ => unreachable!(),
        };
        let (width, height) = (original.0 as usize, original.1 as usize);
        let (tw, th) = (size.0 as usize, size.1 as usize);
        let mut pixels = Vec::with_capacity(tw * th * 4);
        let mut sums = vec![[0u64; 5]; tw];
        let mut out_y = 0;
        for y in 0..height {
            let row = reader.next_row().ok()??;
            let bytes = row.data();
            if bytes.len() != width * channels {
                return None;
            }
            if self.sampling == ImageSampling::Nearest {
                if out_y < th && y == (2 * out_y + 1) * height / (2 * th) {
                    for x in 0..tw {
                        let start = ((2 * x + 1) * width / (2 * tw)) * channels;
                        pixels.extend_from_slice(&rgba(&bytes[start..start + channels]));
                    }
                    out_y += 1;
                }
            } else {
                /* 以预乘透明度累计每个目标像素的覆盖区间，避免透明边缘出现杂色。 */
                for (x, pixel) in bytes.chunks_exact(channels).enumerate() {
                    let sum = &mut sums[x * tw / width];
                    let [r, g, b, a] = rgba(pixel).map(u64::from);
                    sum[0] += r * a;
                    sum[1] += g * a;
                    sum[2] += b * a;
                    sum[3] += a;
                    sum[4] += 1;
                }
                if (y + 1) * th / height != out_y {
                    for sum in &mut sums {
                        let [r, g, b, a, count] = *sum;
                        let channel = |v: u64| ((v + a / 2) / a.max(1)) as u8;
                        pixels.extend_from_slice(&[
                            channel(r),
                            channel(g),
                            channel(b),
                            ((a + count / 2) / count.max(1)) as u8,
                        ]);
                        *sum = [0; 5];
                    }
                    out_y += 1;
                }
            }
        }
        reader.finish().ok()?;
        Some(Loaded {
            original,
            image: RasterImage::from_rgba(size.0, size.1, pixels)?,
        })
    }

    /** 综合适配方式和目标区域计算解码尺寸。 */
    fn thumbnail_size(&self, (width, height): (u32, u32)) -> (u32, u32) {
        let (w, h) = self.target;
        if self.fit == ImageFit::Original || w == 0 && h == 0 {
            return (width, height);
        }
        if self.fit == ImageFit::Stretch {
            return (
                if w == 0 { width } else { w.min(width) },
                if h == 0 { height } else { h.min(height) },
            );
        }
        let sx = w as f32 / width as f32;
        let sy = h as f32 / height as f32;
        let factor = if w == 0 || h == 0 || self.fit == ImageFit::Cover {
            sx.max(sy)
        } else {
            sx.min(sy)
        }
        .min(1.);
        (
            ((width as f32 * factor).ceil() as u32).max(1),
            ((height as f32 * factor).ceil() as u32).max(1),
        )
    }
}

/** 检查图片解码、缩放、缓存和异步请求的生命周期。 */
#[cfg(test)]
mod tests {
    use super::*;
    use minecraftui_runtime::{Bounds, Command, Layout, Node};

    /** 创建固定目标尺寸和采样方式的图片请求。 */
    fn request(src: impl Into<ImageSource>) -> Request {
        Request {
            src: src.into(),
            target: (64, 64),
            fit: ImageFit::Contain,
            sampling: ImageSampling::Nearest,
            policy: ImageCachePolicy::None,
        }
    }

    /** 按指定格式和尺寸编码用于解码测试的图片。 */
    fn encode(w: u32, h: u32, format: ImageFormat) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        let image = image::DynamicImage::new_rgb8(w, h);
        image.write_to(&mut bytes, format).unwrap();
        bytes.into_inner()
    }

    /** 检查真实的 PNG、JPEG 和 WebP 数据可成功解码。 */
    #[test]
    fn backed_by_actual_png_jpeg_and_webp_decoders() {
        for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
            let loaded = request(encode(128, 64, format)).load().unwrap();
            assert_eq!(loaded.original, (128, 64));
            assert_eq!(loaded.image.size(), (64, 32));
        }
        assert!(request(vec![7, 0, 99, 12]).load().is_none());
    }

    /** 验证大图按目标缩小且过大输入被拒绝。 */
    #[test]
    fn largest_source_becomes_a_thumbnail_and_oversize_is_rejected() {
        let loaded = request(encode(4096, 4096, ImageFormat::Png))
            .load()
            .unwrap();
        assert_eq!(loaded.original, (4096, 4096));
        assert_eq!(loaded.image.pixels().len(), 64 * 64 * 4);
        assert!(request(encode(4097, 1, ImageFormat::Png)).load().is_none());
        assert!(request(encode(1, 4097, ImageFormat::Png)).load().is_none());
        assert!(minecraftui_runtime::PixelTexture::from_rgba(1025, 1, vec![0; 4100]).is_none());
    }

    /** 检查下采样不会混入透明像素携带的颜色。 */
    #[test]
    fn downsampling_ignores_color_of_transparent_pixels() {
        let original =
            image::RgbaImage::from_raw(2, 1, vec![255, 0, 0, 255, 0, 255, 0, 0]).unwrap();
        let mut data = Cursor::new(Vec::new());
        original.write_to(&mut data, ImageFormat::Png).unwrap();
        let mut job = request(data.into_inner());
        job.sampling = ImageSampling::Linear;
        job.target = (1, 1);
        let loaded = job.load().unwrap();
        assert_eq!(loaded.image.pixels().as_slice(), [255, 0, 0, 128]);
    }
    /** 验证缓存共享和主动退出共享时使用不同像素数据。 */
    #[test]
    fn sharing_and_opt_out_use_separate_rasters() {
        let mut job = request(encode(64, 32, ImageFormat::Png));
        job.policy = ImageCachePolicy::Memory;
        let first = job.load().unwrap();
        assert_eq!(first.image, job.load().unwrap().image);
        job.policy = ImageCachePolicy::None;
        assert_ne!(first.image, job.load().unwrap().image);
    }

    /** 检查异步加载完成后替换占位图并停止请求新帧。 */
    #[test]
    fn async_file_replaces_placeholder_and_stops_scheduling_frames() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/gallery/ui/src/showcase/images/avatar-demo.png");
        let layout = Layout {
            width: Some(64.),
            height: Some(64.),
            ..Default::default()
        };
        let mut scene = Node::component(
            "photo",
            layout,
            crate::MinecraftImage::new().src(ImageSource::file(path)),
        )
        .mount();
        scene.layout(Bounds {
            width: 200.,
            height: 200.,
            ..Default::default()
        });
        let mut out = vec![];
        for frame in 0..200 {
            scene.tick(frame * 20);
            out.clear();
            scene.paint(&mut out);
            if out
                .iter()
                .any(|command| matches!(command, Command::Image { .. }))
            {
                scene.tick(frame * 20 + 20);
                assert_eq!(scene.frame_delay(), None);
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("asynchronous image never became ready");
    }

    /** 注册窗口唤醒器后只在收到消息时继续推进帧。等待解码期间没有动画轮询。 */
    fn settle(scene: &mut minecraftui_runtime::Scene, expected: usize) -> Vec<Command> {
        let (sender, receiver) = std::sync::mpsc::channel();
        scene.set_dispatch_waker(Some(Arc::new(move || {
            let _ = sender.send(());
        })));
        for frame in 0..5 {
            scene.tick(frame * 16);
            let mut out = vec![];
            scene.paint(&mut out);
            if out
                .iter()
                .filter(|c| matches!(c, Command::Image { .. }))
                .count()
                == expected
            {
                return out;
            }
            assert_eq!(scene.frame_delay(), None, "不应该通过动画轮询后台图片");
            receiver
                .recv_timeout(std::time::Duration::from_secs(3))
                .expect("图片完成应该主动唤醒宿主");
        }
        panic!("图片没有在消息到达后显示");
    }

    /** 核对并发请求复用像素结果且编码数据只计入一次预算。 */
    #[test]
    fn concurrent_requests_share_one_raster_and_budget_counts_encoded_data_once() {
        let cache = ImageManager::new(2 * 1024 * 1024);
        let data: Arc<[u8]> = encode(256, 256, ImageFormat::Png).into();
        let mut ui = crate::Ui::new();
        ui.provide(cache.clone(), |ui| {
            for side in [32., 32., 64.] {
                ui.image(data.clone()).size((side, side));
            }
        });
        let mut scene = ui.mount();
        scene.layout(Bounds {
            width: 240.,
            height: 200.,
            ..Default::default()
        });
        let out = settle(&mut scene, 3);
        let images = out
            .iter()
            .filter_map(|c| {
                if let Command::Image { image, .. } = c {
                    Some(image)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(images[0], images[1]);
        assert_ne!(images[1], images[2]);
        let stats = cache.stats();
        assert_eq!(stats.decoded, 2);
        assert_eq!(stats.joined + stats.hits, 1);
        assert_eq!(stats.entries, 2);
        assert_eq!(stats.bytes, (32 * 32 + 64 * 64) * 4 + data.len());
        cache.set_budget(0);
        assert_eq!(cache.stats().bytes, 0);
        assert_eq!(images[0].size(), (32, 32));
    }

    /** 检查设备密度及界面缩放影响解码尺寸并保留逻辑尺寸。 */
    #[test]
    fn device_density_and_ui_zoom_affect_decoding_without_changing_logical_size() {
        let mut ui = crate::Ui::new();
        ui.image(encode(180, 180, ImageFormat::Png))
            .size((20., 20.));
        let mut scene = ui.mount();
        scene.set_device_scale(2.);
        scene.layout(Bounds {
            width: 160.,
            height: 160.,
            ..Default::default()
        });
        for (zoom, pixels) in [(1., 40), (1.5, 60)] {
            scene.set_ui_scale(zoom);
            let out = settle(&mut scene, 1);
            let Some(Command::Image { bounds, image, .. }) =
                out.iter().find(|c| matches!(c, Command::Image { .. }))
            else {
                panic!()
            };
            assert_eq!(image.size(), (pixels, pixels));
            assert_eq!(bounds.width, 20.);
        }
    }

    /** 验证九宫格共用角点且小目标内各切片不重叠。 */
    #[test]
    fn nine_slices_share_corners_and_never_overlap_in_tiny_destinations() {
        for (width, pieces) in [(60., 9), (4., 6)] {
            let mut ui = crate::Ui::new();
            ui.image(encode(16, 16, ImageFormat::Png))
                .size((width, 45.))
                .nine_slice(4.);
            let mut scene = ui.mount();
            scene.layout(Bounds {
                width: 240.,
                height: 140.,
                ..Default::default()
            });
            let out = settle(&mut scene, pieces);
            let images = out
                .iter()
                .filter_map(|command| {
                    if let Command::Image {
                        source,
                        bounds,
                        image,
                        ..
                    } = command
                    {
                        Some((source, bounds, image))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            assert_eq!(images[0].0.width, 4.);
            assert_eq!(images[0].1.width, (width / 2.).min(4.));
            assert!(images.iter().all(|(_, _, image)| *image == images[0].2));
            assert_eq!(
                images
                    .iter()
                    .map(|(_, dest, _)| dest.width * dest.height)
                    .sum::<f32>(),
                width * 45.
            );
        }
    }

    /** 检查切换图片来源时丢弃已经送达的旧回复。 */
    #[test]
    fn changing_source_discards_a_reply_already_waiting_in_the_mailbox() {
        let first = ImageSource::bytes(encode(18, 18, ImageFormat::Png));
        let second = ImageSource::bytes(encode(27, 27, ImageFormat::Png));
        let source = Signal::new(first);
        let selected = source.clone();
        let mut ui = crate::Ui::new();
        ui.view(move |ui| {
            ui.image(selected.get()).size((42., 42.));
        });
        let mut scene = ui.mount();
        scene.layout(Bounds {
            width: 180.,
            height: 180.,
            ..Default::default()
        });
        scene.tick(0);
        source.set(second);
        scene.tick(1);
        let out = settle(&mut scene, 1);
        assert!(
            out.iter()
                .any(|c| matches!(c,Command::Image{image,..} if image.size()==(27,27)))
        );
    }
}
