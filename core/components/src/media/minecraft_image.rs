/*! Ore UI 静态图片。占位、失败和内容复用同一布局，解码由图片服务处理。 */
use crate::resources::images::{
    ImageCachePolicy, ImageFit, ImageManager, ImageSampling, ImageSource, Loaded, Loader, Request,
    Status,
};
use crate::{
    Color,
    oreui_theme::{MinecraftTheme, ORE_COLORS},
};
use minecraftui_runtime::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets, Node,
    RasterImage, VisualState,
};
use std::rc::Rc;

/** 图片与显示区域的水平和垂直对齐位置。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageAlignment {
    /** 左上对齐。 */
    TopLeft,
    /** 顶部居中。 */
    TopCenter,
    /** 右上对齐。 */
    TopRight,
    /** 靠左垂直居中。 */
    CenterLeft,
    /** 水平或垂直居中。 */
    #[default]
    Center,
    /** 靠右垂直居中。 */
    CenterRight,
    /** 左下对齐。 */
    BottomLeft,
    /** 底部居中。 */
    BottomCenter,
    /** 右下对齐。 */
    BottomRight,
}
impl ImageAlignment {
    /** 将水平和垂直对齐方式换算为剩余空间的分配比例。 */
    fn factors(self) -> (f32, f32) {
        use ImageAlignment::*;
        let x = match self {
            TopLeft | CenterLeft | BottomLeft => 0.,
            TopRight | CenterRight | BottomRight => 1.,
            _ => 0.5,
        };
        let y = match self {
            TopLeft | TopCenter | TopRight => 0.,
            BottomLeft | BottomCenter | BottomRight => 1.,
            _ => 0.5,
        };
        (x, y)
    }
}
/** 按目标尺寸获取并显示栅格图片。 */
#[derive(Default)]
pub struct MinecraftImage {
    /** 未解码的图像来源。 */
    src: Option<ImageSource>,
    /** 图像在目标区域内的适配方式。 */
    fit: ImageFit,
    /** 图像缩放的采样策略。 */
    sampling: ImageSampling,
    /** 图像在目标矩形内的对齐方式。 */
    alignment: ImageAlignment,
    /** 叠加到原图的颜色。 */
    tint: Option<Color>,
    /** 是否复用共享图像缓存。 */
    cache: ImageCachePolicy,
    /** 九宫格四边的保留区域。 */
    slices: Option<Insets>,
    /** 图像加载完成前的自定义占位内容。 */
    placeholder: Option<crate::NodeContent>,
    /** 图像加载失败时显示的替代内容。 */
    fallback: Option<crate::NodeContent>,
    /** 图片尚未显示时使用的替代文本。 */
    alt: Option<Binding<String>>,
}
impl MinecraftImage {
    /** 显示自定义占位内容或替代文本。 */
    fn message(content: Option<&crate::NodeContent>, alt: Binding<String>) -> Element {
        let children = content.map_or_else(Vec::new, |build| build());
        Element::new(minecraftui_runtime::Rect::new(32.))
            .with_children(0., children)
            .with_accessibility_label(alt)
    }

    /** 单张解码图片任一边允许的最大像素数。 */
    pub const MAX_DIMENSION: u32 = RasterImage::MAX_SIDE;
    /** 限制单个文件或内存源的编码长度，容纳 4096² RGBA8 无压缩 PNG 及其块头。 */
    pub const MAX_ENCODED_BYTES: usize = crate::resources::images::MAX_ENCODED_BYTES;
    /** 创建图片。 */
    pub fn new() -> Self {
        Self::default()
    }
    /** 指定图片来源。 */
    pub fn src(mut self, data: impl Into<ImageSource>) -> Self {
        self.src = Some(data.into());
        self
    }
    /** 选择图像在目标区域内的缩放与裁切方式。 */
    pub fn fit(mut self, fit: ImageFit) -> Self {
        self.slices = None;
        self.fit = fit;
        self
    }
    /** 图片按四个固定角和可伸缩中心铺满区域。源图边距单位为像素，目标角尺寸使用逻辑像素。 */
    pub fn nine_slice(mut self, insets: impl Into<Insets>) -> Self {
        let edges = insets.into();
        self.slices = Some(Insets::new(
            edges.left,
            edges.top,
            edges.right,
            edges.bottom,
        ));
        self.fit = ImageFit::Stretch;
        self
    }

    /** 设置图像缩放时的采样方式。 */
    pub fn sampling(mut self, mode: ImageSampling) -> Self {
        self.sampling = mode;
        self
    }
    /** 设置图像在目标区域内的对齐方式。 */
    pub fn alignment(mut self, align: ImageAlignment) -> Self {
        self.alignment = align;
        self
    }
    /** 指定图片着色。 */
    pub fn tint(mut self, color: impl Into<Color>) -> Self {
        self.tint = Some(color.into());
        self
    }
    /** 控制图像缓存策略。 */
    pub fn cache(mut self, policy: ImageCachePolicy) -> Self {
        self.cache = policy;
        self
    }
    /** 内容为空时显示占位提示。 */
    pub fn placeholder(mut self, content: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.placeholder = Some(Rc::new(content));
        self
    }
    /** 指定找不到当前语言文案时的回退语言。 */
    pub fn fallback(mut self, content: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.fallback = Some(Rc::new(content));
        self
    }
    /** 提供图像未显示时的替代文案。 */
    pub fn alt(mut self, text: impl Into<Binding<String>>) -> Self {
        self.alt = Some(text.into());
        self
    }
    /** 释放共享缩略图，不影响正在显示的图片。 */
    pub fn clear_cache() {
        ImageManager::shared().trim();
    }
}

impl Component for MinecraftImage {
    /** 将图片的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let alt = self.alt.clone().unwrap_or_else(|| "".into());
        let assets = context.inherited::<crate::AssetRegistry>();
        let source = match &self.src {
            Some(ImageSource::Named(key)) => assets.as_ref().and_then(|catalog| catalog.image(key)),
            literal => literal.clone(),
        };
        let Some(src) = source else {
            return Self::message(self.fallback.as_ref(), alt);
        };
        let scale = context.pixel_scale();
        let side = |v: f32| {
            if v.is_finite() {
                (v * scale).ceil().clamp(0., RasterImage::MAX_SIDE as f32) as u32
            } else {
                0
            }
        };
        let layout = context.layout();
        let target = (
            side(context.available_width()),
            side(layout.height.unwrap_or(0.)),
        );
        let request = Request {
            src,
            target: if self.slices.is_some() || self.fit == ImageFit::Original {
                (0, 0)
            } else {
                target
            },
            fit: if self.slices.is_some() {
                ImageFit::Original
            } else {
                self.fit
            },
            sampling: self.sampling,
            policy: self.cache,
        };
        let manager = context
            .inherited::<ImageManager>()
            .as_deref()
            .cloned()
            .or_else(|| {
                assets
                    .as_ref()
                    .map(|catalog| catalog.image_manager().clone())
            })
            .unwrap_or_else(ImageManager::shared);
        let dispatcher = context.require::<minecraftui_runtime::Dispatcher>();
        let new_loader = || {
            Rc::new(std::cell::RefCell::new(Loader::new(
                manager.clone(),
                request.clone(),
                &dispatcher,
            )))
        };
        let loader = context.state(new_loader);
        if !loader.borrow().matches(&request, &manager) {
            *loader = new_loader();
        }
        let loader = loader.clone();
        let status = loader.borrow().status();
        match status {
            Status::Pending => Self::message(self.placeholder.as_ref(), alt)
                .with_timed_animation(move |_| loader.borrow_mut().start()),
            Status::Failed => Self::message(self.fallback.as_ref(), alt),
            Status::Ready(data) => {
                let theme = context.inherited::<MinecraftTheme>();
                let tint = self
                    .tint
                    .map(|color| color.resolve(theme.as_deref().unwrap_or(&ORE_COLORS)));
                Element::new(Face {
                    data,
                    slices: self.slices,
                    alignment: self.alignment,
                    sampling: self.sampling,
                    fit: self.fit,
                    tint,
                })
                .with_accessibility_label(alt)
            }
        }
    }
}
/** 绘制图片及其占位、缩放和裁切效果。 */
struct Face {
    /** 纹理像素或关联的数据。 */
    data: Loaded,
    /** 九宫格四边的保留区域。 */
    slices: Option<Insets>,
    /** 图像在目标矩形内的对齐方式。 */
    alignment: ImageAlignment,
    /** 图像缩放的采样策略。 */
    sampling: ImageSampling,
    /** 图像在目标区域内的适配方式。 */
    fit: ImageFit,
    /** 叠加到原图的颜色。 */
    tint: Option<u32>,
}
impl ElementExt for Face {
    /** 按原始图片高度确定默认尺寸。 */
    fn height(&self) -> f32 {
        self.data.original.1 as f32
    }
    /** 根据给定宽度测量排版后的逻辑高度。 */
    fn height_for_width(&self, width: f32) -> f32 {
        if self.fit == ImageFit::Original || !width.is_finite() || width <= 0. {
            return self.height();
        }
        width * self.height() / self.data.original.0 as f32
    }
    /** 测量不受父级宽度限制时的自然宽度。 */
    fn intrinsic_width(&self) -> Option<f32> {
        Some(self.data.original.0 as f32)
    }
    /** 根据切片设置绘制完整图片或九宫格。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        let b = padding.unwrap_or_default().apply(bounds);
        if b.width <= 0. || b.height <= 0. {
            return;
        }
        if let Some(slices) = self.slices {
            self.paint_slices(b, slices, out);
            return;
        }
        let (iw, ih) = (self.data.original.0 as f32, self.data.original.1 as f32);
        let (w, h) = match self.fit {
            ImageFit::Stretch => (b.width, b.height),
            ImageFit::Original => (iw, ih),
            ImageFit::Contain | ImageFit::Cover => {
                let (sx, sy) = (b.width / iw, b.height / ih);
                let scale = if self.fit == ImageFit::Cover {
                    sx.max(sy)
                } else {
                    sx.min(sy)
                };
                (iw * scale, ih * scale)
            }
        };
        let (ax, ay) = self.alignment.factors();
        let bounds = Bounds {
            x: b.x + (b.width - w).max(0.) * ax,
            y: b.y + (b.height - h).max(0.) * ay,
            width: w.min(b.width),
            height: h.min(b.height),
        };
        let (pw, ph) = self.data.image.size();
        let (sw, sh) = (bounds.width / w * pw as f32, bounds.height / h * ph as f32);
        let source = Bounds {
            x: (pw as f32 - sw) * ax,
            y: (ph as f32 - sh) * ay,
            width: sw,
            height: sh,
        };
        let linear = match self.sampling {
            ImageSampling::Linear => true,
            ImageSampling::Nearest => false,
            ImageSampling::Auto => w < iw || h < ih,
        };
        out.push(Command::Image {
            bounds,
            source,
            image: self.data.image.clone(),
            linear,
            tint: self.tint,
        });
    }
}

impl Face {
    /** 两个相邻区域引用同一个切点。目标过小时等比缩小两端，保留的区域不会反向或重叠。 */
    fn paint_slices(&self, target: Bounds, insets: Insets, out: &mut Vec<Command>) {
        let (width, height) = self.data.image.size();
        let axis = |source: f32, offset: f32, length: f32, before: f32, after: f32| {
            let factor = ((source - 1.).max(0.) / (before + after).max(1.)).min(1.);
            let before = before * factor;
            let after = after * factor;
            let factor = if before + after > length {
                length / (before + after)
            } else {
                1.
            };
            let start = offset + before * factor;
            let end = (offset + length - after * factor).max(start);
            (
                [0., before, source - after, source],
                [offset, start, end, offset + length],
            )
        };
        let (sx, x) = axis(
            width as f32,
            target.x,
            target.width,
            insets.left,
            insets.right,
        );
        let (sy, y) = axis(
            height as f32,
            target.y,
            target.height,
            insets.top,
            insets.bottom,
        );
        for row in 0..3 {
            for column in 0..3 {
                let area = |xs: [f32; 4], ys: [f32; 4]| Bounds {
                    x: xs[column],
                    y: ys[row],
                    width: xs[column + 1] - xs[column],
                    height: ys[row + 1] - ys[row],
                };
                let source = area(sx, sy);
                let bounds = area(x, y);
                if source.width > 0.
                    && source.height > 0.
                    && bounds.width > 0.
                    && bounds.height > 0.
                {
                    out.push(Command::Image {
                        bounds,
                        source,
                        image: self.data.image.clone(),
                        linear: self.sampling == ImageSampling::Linear,
                        tint: self.tint,
                    });
                }
            }
        }
    }
}
