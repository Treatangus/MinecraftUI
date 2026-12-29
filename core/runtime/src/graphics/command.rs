/*! 图形资源及独立于绘制后端的命令序列。 */
use crate::Bounds;
use std::sync::Arc;
/** 单个格式化文字片段的颜色和装饰。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormattedTextStyle {
    /** 片段的 ARGB 字色。 */
    pub color: u32,
    /** 是否使用粗体。 */
    pub bold: bool,
    /** 是否倾斜字形。 */
    pub italic: bool,
    /** 是否绘制下划线。 */
    pub underline: bool,
    /** 是否绘制删除线。 */
    pub strikethrough: bool,
    /** 是否按绘制阶段替换为混淆字形。 */
    pub obfuscated: bool,
}

/** 共用同一组格式的连续文字。 */
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormattedTextRun {
    /** 具有同一种样式的连续文本。 */
    pub text: Box<str>,
    /** 解析格式码后应用于本片段的样式。 */
    pub style: FormattedTextStyle,
}

/** 共享的 RGBA8 像素，颜色通道不预乘透明度。 */
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PixelTexture {
    /** 纹理的像素宽度。 */
    width: u32,
    /** 纹理的像素高度。 */
    height: u32,
    /** 按行排列、可以跨帧共享的 RGBA8 像素。 */
    pixels: Arc<[u8]>,
}

impl PixelTexture {
    /** 校验像素数及尺寸。每边允许最多 1024 像素。 */
    pub fn from_rgba(width: u32, height: u32, pixels: impl Into<Arc<[u8]>>) -> Option<Self> {
        if !(1..=1024).contains(&width) || !(1..=1024).contains(&height) {
            return None;
        }
        let pixels = pixels.into();
        (pixels.len() == (width * height * 4) as usize).then_some(Self {
            width,
            height,
            pixels,
        })
    }

    /** 返回原始像素宽度和高度。 */
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /** 借用共享的只读像素，避免每帧复制。 */
    pub fn pixels(&self) -> &Arc<[u8]> {
        &self.pixels
    }
}

/** 从纹理取矩形像素，映射到按左上、右上、右下、左下排列的四点。 */
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TexturedQuad {
    /** 取样区域的左上角坐标、宽度和高度，单位为纹理像素。 */
    pub source: [u16; 4],
    /** 从左上角开始顺时针排列的四个目标顶点。 */
    pub corners: [(f32, f32); 4],
}

/** 为图片控件持有已解码的 RGBA8。像素只读，共享帧比较不遍历图像内容。 */
#[derive(Clone)]
pub struct RasterImage {
    /** 经校验的图像像素尺寸。 */
    size: (u32, u32),
    /** 按行排列、可以跨帧共享的 RGBA8 像素。 */
    pixels: Arc<Vec<u8>>,
}

impl RasterImage {
    /** 通用图片解码后单边允许的最大像素数。 */
    pub const MAX_SIDE: u32 = 4096;

    /** 核对每边长度与四通道数据总长度，拒绝非法图像。 */
    pub fn from_rgba(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        if !(1..=Self::MAX_SIDE).contains(&width)
            || !(1..=Self::MAX_SIDE).contains(&height)
            || pixels.len() != (width * height * 4) as usize
        {
            return None;
        }
        Some(Self {
            size: (width, height),
            pixels: Arc::new(pixels),
        })
    }

    /** 返回原始像素宽度和高度。 */
    pub fn size(&self) -> (u32, u32) {
        self.size
    }
    /** 借用共享的只读像素，避免每帧复制。 */
    pub fn pixels(&self) -> &Arc<Vec<u8>> {
        &self.pixels
    }
}

impl PartialEq for RasterImage {
    /** 比较尺寸和像素存储身份，避免逐像素遍历。 */
    fn eq(&self, other: &Self) -> bool {
        self.size == other.size && Arc::ptr_eq(&self.pixels, &other.pixels)
    }
}

impl std::fmt::Debug for RasterImage {
    /** 仅报告尺寸，避免将整幅图片写入日志。 */
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RasterImage")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

/** 与渲染后端无关的绘制指令。裁剪和变换必须按栈顺序恢复。 */
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /** 结构化段落。排版服务和绘制后端使用相同的样式及可用宽度。 */
    Paragraph {
        /** 排版和绘制共用的目标区域。 */
        bounds: Bounds,
        /** 共享的文本片段及段落样式。 */
        block: Arc<crate::TextBlock>,
    },
    /** 绘制单色矩形。 */
    Rect {
        /** 矩形左边界。 */
        x: f32,
        /** 矩形上边界。 */
        y: f32,
        /** 矩形的逻辑宽度。 */
        width: f32,
        /** 矩形的逻辑高度。 */
        height: f32,
        /** 当前绘制使用的 ARGB 颜色。 */
        color: u32,
    },
    /** 圆角矩形。描边位于给定边界内，零宽度表示填充。 */
    RoundedRect {
        /** 包含描边的目标矩形。 */
        bounds: Bounds,
        /** 圆角半径，单位为逻辑像素。 */
        radius: f32,
        /** 当前绘制使用的 ARGB 颜色。 */
        color: u32,
        /** 内描边宽度，零表示填充。 */
        stroke: f32,
    },
    /** 由九个矩形组成的控件表面，相邻矩形共用逻辑坐标边界。 */
    RectMatrix {
        /** 三列共享的四条纵向分界线。 */
        x: [f32; 4],
        /** 三行共享的四条横向分界线。 */
        y: [f32; 4],
        /** 按行、列索引的九个色块。 */
        colors: [[u32; 3]; 3],
    },
    /** 使用图标原始坐标绘制像素风格的 SVG 路径。 */
    IconPath {
        /** 绘制目标在当前坐标系中的逻辑矩形。 */
        bounds: Bounds,
        /** 图标原始坐标系的宽度与高度。 */
        view_size: (u16, u16),
        /** 原始 SVG 路径数据。 */
        path: &'static str,
        /** 当前绘制使用的 ARGB 颜色。 */
        color: u32,
    },
    /** 将 SVG 路径光栅化至正方形网格，再用最近邻采样放大。 */
    IconPixels {
        /** 绘制目标在当前坐标系中的逻辑矩形。 */
        bounds: Bounds,
        /** 原始路径在图标坐标系中的取景范围。 */
        view_box: Bounds,
        /** 原始 SVG 路径数据。 */
        path: Arc<str>,
        /** 正方形像素网格每边的采样数。 */
        pixel_size: u16,
        /** 当前绘制使用的 ARGB 颜色。 */
        color: u32,
    },
    /** 使用最近邻采样绘制内置图标的原色 PNG。 */
    IconPng {
        /** 绘制目标在当前坐标系中的逻辑矩形。 */
        bounds: Bounds,
        /** 可直接交给后端解码的 PNG 字节。 */
        png: &'static [u8],
    },
    /** 居中裁切图片。解码成功时跳过紧随其后的备用绘制命令。 */
    PngImage {
        /** 绘制目标在当前坐标系中的逻辑矩形。 */
        bounds: Bounds,
        /** 可直接交给后端解码的 PNG 字节。 */
        png: &'static [u8],
        /** 解码成功时跳过的后续备用命令数量。 */
        fallback_commands: usize,
    },
    /** 已解码的通用图片，source 使用像素坐标，bounds 为目标逻辑坐标。 */
    Image {
        /** 绘制目标在当前坐标系中的逻辑矩形。 */
        bounds: Bounds,
        /** 在原始图片上截取的像素矩形。 */
        source: Bounds,
        /** 已经解码并可跨帧共享的图像。 */
        image: RasterImage,
        /** 采用线性插值，关闭后按最近像素取样。 */
        linear: bool,
        /** 可选的 ARGB 着色值。 */
        tint: Option<u32>,
    },
    /** 把同一个纹理的多块区域按顺序绘制到四边形上。 */
    TexturedQuads {
        /** 本批四边形共享的源纹理。 */
        texture: PixelTexture,
        /** 按照绘制顺序排列的取样和投影区域。 */
        quads: Box<[TexturedQuad]>,
    },
    /** 在指定文字原点绘制普通文本。 */
    Text {
        /** 文字起点的横坐标。 */
        x: f32,
        /** 文字原点的纵坐标。 */
        y: f32,
        /** 本次绘制的文字内容。 */
        text: String,
        /** 绘制时采用的逻辑字号。 */
        size: f32,
        /** 当前绘制使用的 ARGB 颜色。 */
        color: u32,
    },
    /** 使用固定字体族的文本。改变字号时保留字体选择。 */
    StyledText {
        /** 文字起点的横坐标。 */
        x: f32,
        /** 文字原点的纵坐标。 */
        y: f32,
        /** 本次绘制的文字内容。 */
        text: String,
        /** 绘制时采用的逻辑字号。 */
        size: f32,
        /** 当前绘制使用的 ARGB 颜色。 */
        color: u32,
    },
    /** 以实际字形的外接矩形为准，将单行界面文字置于给定中心。 */
    CenteredText {
        /** 文字定位使用的区域中心。 */
        center: (f32, f32),
        /** 本次绘制的文字内容。 */
        text: String,
        /** 绘制时采用的逻辑字号。 */
        size: f32,
        /** 当前绘制使用的 ARGB 颜色。 */
        color: u32,
    },
    /** 按后端的真实文字度量排版，宽度不足时显示省略号。 */
    LabelText {
        /** 绘制目标在当前坐标系中的逻辑矩形。 */
        bounds: Bounds,
        /** 本次绘制的文字内容。 */
        text: String,
        /** 绘制时采用的逻辑字号。 */
        size: f32,
        /** 当前绘制使用的 ARGB 颜色。 */
        color: u32,
        /** 标签在目标区域内的对齐方式。 */
        align: crate::LabelAlign,
        /** 字体粗细。 */
        weight: crate::FontWeight,
    },
    /** 在同一基线上顺序绘制格式不同的片段，复用已经解析的文字。 */
    FormattedText {
        /** 文字起点的横坐标。 */
        x: f32,
        /** 各片段共用的基线纵坐标。 */
        baseline: f32,
        /** 该行可使用的最大宽度。 */
        width: f32,
        /** 绘制时采用的逻辑字号。 */
        size: f32,
        /** 按文本顺序解析好的样式片段。 */
        runs: Arc<[FormattedTextRun]>,
        /** 混淆字形的当前变化阶段，空值表示静态。 */
        obfuscation_phase: Option<u8>,
    },
    /** 以矩形裁剪后续绘制。 */
    PushClip(/** 与当前可见区域相交的裁剪矩形。 */ Bounds),
    /** 裁剪后续绘制，可将该组内容作为整体应用不透明度。 */
    PushRoundedClip {
        /** 圆角裁剪区域的外接矩形。 */
        bounds: Bounds,
        /** 圆角半径，单位为逻辑像素。 */
        radius: f32,
        /** 裁剪组整体的不透明度，最大值为完全不透明。 */
        opacity: u8,
    },
    /** 结束最近一层裁剪及该层透明度处理。 */
    PopClip,
    /** 以逻辑坐标为中心旋转后续绘制，直到 `PopTransform`。 */
    PushRotation {
        /** 旋转中心的逻辑坐标。 */
        center: (f32, f32),
        /** 按角度表示的旋转量。 */
        degrees: f32,
    },
    /** 以逻辑坐标 center_x 为中线反转后续绘制，不改变布局或点击范围。 */
    PushMirrorX {
        /** 垂直镜像轴的横坐标。 */
        center_x: f32,
    },
    /** 平移后续绘制，保持原来的布局和输入边界。 */
    PushTranslation {
        /** 水平方向的逻辑位移。 */
        x: f32,
        /** 垂直方向的逻辑位移。 */
        y: f32,
    },
    /** 相对于画布原点等比缩放后续命令，使用 PopTransform 恢复。 */
    PushScale {
        /** 相对当前坐标系的等比缩放倍率。 */
        scale: f32,
    },
    /** 恢复最近一次变换之前的画布坐标。 */
    PopTransform,
}

/** 场景根据指针、焦点和按压进度为绘制准备的状态。 */
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VisualState {
    /** 布局完成后实际需要绘制的外框边。 */
    pub border_edges: crate::BorderEdges,
    /** 手动选边后的原始轮廓，供悬停或焦点变色时使用。 */
    pub border_mask: crate::BorderEdges,
    /** 指针是否悬停在有效区域。 */
    pub hovered: bool,
    /** 当前是否应绘制焦点提示。 */
    pub focused: bool,
    /** 按压效果的归一化进度。 */
    pub press: f32,
    /** 指针位于控件可见区域内时的逻辑坐标。 */
    pub pointer: Option<(f32, f32)>,
}

impl VisualState {
    /** 交互轮廓变色时只恢复合并的边，手动隐藏的边继续隐藏。 */
    pub fn frame_edges(self, normal: u32, current: u32) -> crate::BorderEdges {
        if normal == current {
            self.border_edges
        } else {
            self.border_mask
        }
    }
}
